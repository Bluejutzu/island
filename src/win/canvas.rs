//! Draws the outline with Direct2D into memory, then hands it to a layered window.

use island::motion::Pose;
use island::outline::{Outline, Segment, grown, outline};
use windows::Win32::Foundation::{D2DERR_RECREATE_TARGET, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{
    ULW_ALPHA, UPDATELAYEREDWINDOWINFO, UpdateLayeredWindowIndirect,
};
use windows::core::{Error, Result};
use windows_numerics::{Matrix3x2, Vector2};

use super::ink::{Ink, Scene};
use super::screens::Screen;
use super::window::Windows;

/// Room for the open island, its bounce and its shadow, in units of 1/96 inch.
const ROOM: (f32, f32) = (600.0, 270.0);

/// The shadow is this many faint copies of the shape, each larger than the last.
const SHADOW_RINGS: i32 = 9;
const SHADOW_REACH: f32 = 20.0;
const SHADOW_DROP: f32 = 6.0;

/// A block of memory that both GDI and Direct2D can draw to.
struct Sheet {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    size: SIZE,
    /// Blue, green, red, opacity for each pixel, owned by `bitmap`.
    bits: *mut [u8; 4],
}

impl Sheet {
    fn new(size: SIZE) -> Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size.cx,
                biHeight: -size.cy, // top row first
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(None);
            if dc.is_invalid() {
                return Err(Error::from_thread());
            }
            let mut bits = std::ptr::null_mut();
            match CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) {
                Ok(bitmap) => {
                    let before = SelectObject(dc, bitmap.into());
                    Ok(Self { dc, bitmap, before, size, bits: bits as *mut _ })
                }
                Err(e) => {
                    let _ = DeleteDC(dc);
                    Err(e)
                }
            }
        }
    }

    fn pixels(&mut self) -> &mut [[u8; 4]] {
        unsafe {
            // drawing may still be queued up
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.size.cx * self.size.cy) as usize)
        }
    }

    /// Takes away whatever `other` covers, looking only inside `r`.
    fn cut_out(&mut self, other: &mut Sheet, r: RECT) {
        let across = self.size.cx as usize;
        let rows = r.top as usize..r.bottom as usize;
        let (mine, theirs) = (self.pixels(), other.pixels());
        for y in rows {
            let row = y * across + r.left as usize..y * across + r.right as usize;
            for (m, t) in mine[row.clone()].iter_mut().zip(&theirs[row]) {
                let keep = 255 - t[3] as u32;
                if keep < 255 {
                    *m = m.map(|v| (v as u32 * keep / 255) as u8);
                }
            }
        }
    }

    /// Only `changed` is copied, or everything when that's `None`.
    fn give_to(&self, window: HWND, at: POINT, changed: Option<RECT>) -> Result<()> {
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        let info = UPDATELAYEREDWINDOWINFO {
            cbSize: size_of::<UPDATELAYEREDWINDOWINFO>() as u32,
            pptDst: &at,
            psize: &self.size,
            hdcSrc: self.dc,
            pptSrc: &POINT::default(),
            pblend: &blend,
            dwFlags: ULW_ALPHA,
            prcDirty: changed.as_ref().map_or(std::ptr::null(), |r| r),
            ..Default::default()
        };
        unsafe { UpdateLayeredWindowIndirect(window, &info) }.ok()
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

pub struct Canvas {
    factory: ID2D1Factory,
    ink: Ink,
    target: Option<ID2D1DCRenderTarget>,
    island: Sheet,
    shadow: Sheet,
    screen: Screen,
    /// The shape that's on the sheets now, and the pixels it takes up.
    drawn: Option<(Pose, RECT)>,
    /// The windows haven't seen these sheets yet.
    fresh: bool,
}

impl Canvas {
    pub fn new(screen: Screen) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let size = Self::size(&screen);
            Ok(Self {
                ink: Ink::new(&factory)?,
                factory,
                target: None,
                island: Sheet::new(size)?,
                shadow: Sheet::new(size)?,
                screen,
                drawn: None,
                fresh: true,
            })
        }
    }

    fn size(screen: &Screen) -> SIZE {
        let px = |v: f32| (v * screen.scale).ceil() as i32;
        // the same parity as the screen, so the middle falls on the middle
        let odd = (screen.area[2] - screen.area[0]) & 1;
        SIZE { cx: (px(ROOM.0) & !1) + odd, cy: px(ROOM.1) }
    }

    /// The middle of the island, in units from the left of the window.
    pub fn middle(&self) -> f32 {
        self.island.size.cx as f32 / 2.0 / self.screen.scale
    }

    pub fn move_to(&mut self, screen: Screen) -> Result<()> {
        let size = Self::size(&screen);
        if size != self.island.size {
            self.island = Sheet::new(size)?;
            self.shadow = Sheet::new(size)?;
        }
        self.screen = screen;
        (self.drawn, self.fresh) = (None, true);
        Ok(())
    }

    pub fn paint(&mut self, scene: &Scene, windows: &Windows) -> Result<()> {
        let changed = match self.draw_both(scene) {
            // the graphics driver restarted: start over once
            Err(e) if e.code() == D2DERR_RECREATE_TARGET => {
                self.target = None;
                self.ink.forget();
                self.drawn = None;
                self.draw_both(scene)?
            }
            other => other?,
        };
        let (size, area) = (self.island.size, &self.screen.area);
        let at = POINT { x: (area[0] + area[2] - size.cx) / 2, y: area[1] };
        let everything = std::mem::take(&mut self.fresh);
        let only = |r: RECT| (!everything).then_some(r);
        if everything || changed.shadow {
            self.shadow.give_to(windows.shadow, at, only(changed.pixels))?;
        }
        self.island.give_to(windows.island, at, only(changed.pixels))
    }

    /// The pixels a pose can touch, shadow included. In rough steps, because
    /// Direct2D has to start over whenever the size changes.
    fn reach(&self, p: Pose) -> RECT {
        let (size, s) = (self.island.size, self.screen.scale);
        let half = p.width / 2.0 + p.shoulder.max(0.0) + SHADOW_REACH + 2.0;
        let bottom = p.gap + p.height + SHADOW_REACH + SHADOW_DROP + 2.0;
        let up = |v: f32| ((v * s).ceil() as i32 + 31) & !31;
        let left = (size.cx / 2 - up(half)).max(0);
        RECT { left, top: 0, right: size.cx - left, bottom: up(bottom).clamp(1, size.cy) }
    }

    fn draw_both(&mut self, scene: &Scene) -> Result<Changed> {
        let target = match &self.target {
            Some(t) => t.clone(),
            None => {
                let t = unsafe { self.factory.CreateDCRenderTarget(&properties())? };
                self.target.insert(t).clone()
            }
        };
        let pose = scene.pose;
        let middle = self.middle();
        let shape = self.geometry(&outline(pose, middle, 0.0))?;
        let reach = self.reach(pose);
        // what was there before has to be wiped too
        let pixels = match self.drawn {
            Some((_, r)) => RECT {
                left: r.left.min(reach.left),
                top: 0,
                right: r.right.max(reach.right),
                bottom: r.bottom.max(reach.bottom),
            },
            None => {
                RECT { left: 0, top: 0, right: self.island.size.cx, bottom: self.island.size.cy }
            }
        };
        let shadow = self.drawn.is_none_or(|(p, _)| p != pose);
        self.drawn = None; // until all of it worked
        let s = self.screen.scale;
        let world =
            Matrix3x2 { m11: s, m12: 0.0, m21: 0.0, m22: s, m31: -pixels.left as f32, m32: 0.0 };
        if shadow {
            draw(&target, &self.shadow, pixels, |t| unsafe {
                let faint = D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.032 };
                let ink = t.CreateSolidColorBrush(&faint, None)?;
                t.SetTransform(&world);
                // a thin island throws a shorter shadow
                let size = (pose.height / 40.0).clamp(0.35, 1.0);
                for ring in 1..=SHADOW_RINGS {
                    let by = size * SHADOW_REACH * ring as f32 / SHADOW_RINGS as f32;
                    let ring = outline(grown(pose, by, size * SHADOW_DROP), middle, 0.0);
                    t.FillGeometry(&self.geometry(&ring)?, &ink, None);
                }
                Ok(())
            })?;
        }
        let ink = &mut self.ink;
        draw(&target, &self.island, pixels, |t| ink.draw(t, &shape, scene, world, middle))?;
        if shadow {
            self.shadow.cut_out(&mut self.island, pixels);
        }
        self.drawn = Some((pose, reach));
        Ok(Changed { pixels, shadow })
    }

    fn geometry(&self, o: &Outline) -> Result<ID2D1PathGeometry> {
        let point = |x: f32, y: f32| Vector2 { x, y };
        unsafe {
            let path = self.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(point(o.start.0, o.start.1), D2D1_FIGURE_BEGIN_FILLED);
            let mut at = o.start;
            for s in o.segments {
                match s {
                    Segment::Line { x, y } => sink.AddLine(point(x, y)),
                    Segment::Arc { x, y, .. } => {
                        let [a, b] = s.controls(at);
                        sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                            point1: point(a.0, a.1),
                            point2: point(b.0, b.1),
                            point3: point(x, y),
                        });
                    }
                }
                at = s.end();
            }
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            Ok(path)
        }
    }
}

struct Changed {
    pixels: RECT,
    shadow: bool,
}

/// Wipes `part` of the sheet and draws on it, counted from its top left corner.
fn draw(
    target: &ID2D1DCRenderTarget,
    sheet: &Sheet,
    part: RECT,
    with: impl FnOnce(&ID2D1RenderTarget) -> Result<()>,
) -> Result<()> {
    unsafe {
        target.BindDC(sheet.dc, &part)?;
        target.BeginDraw();
        target.Clear(Some(&D2D1_COLOR_F::default()));
        let drawn = with(target);
        target.EndDraw(None, None)?;
        drawn
    }
}

fn properties() -> D2D1_RENDER_TARGET_PROPERTIES {
    D2D1_RENDER_TARGET_PROPERTIES {
        r#type: D2D1_RENDER_TARGET_TYPE_DEFAULT,
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        // one unit is one pixel; scaling is done by the transform
        dpiX: 96.0,
        dpiY: 96.0,
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::win::ink::Playing;
    use crate::win::sound::Volume;
    use island::brain::{Brain, Notice, Signals, View, art};
    use island::player::{Button, Hit, Layout};
    use island::power::Power;
    use island::settings::Look;
    use island::song::{Cover, Song, Timeline, bars};
    use island::timer::Timer;
    use std::sync::Arc;

    const OPEN: Pose = Pose { width: 360.0, height: 120.0, radius: 34.0, shoulder: 22.0, gap: 0.0 };
    const LIP: Pose = Pose { width: 104.0, height: 12.0, radius: 7.0, shoulder: 5.0, gap: 0.0 };

    fn empty(pose: Pose) -> Scene {
        let art = art(View::Rest, pose);
        Scene {
            pose,
            art,
            moving: false,
            seen: [0.0; View::COUNT],
            beside: 0.0,
            playing: None,
            timer: None,
            volume: None,
            power: None,
            hover: None,
            pressed: false,
        }
    }

    fn canvas(scale: f32) -> Canvas {
        let area = [0, 0, 1920, 1080];
        Canvas::new(Screen { name: String::new(), area, scale, main: true }).unwrap()
    }

    fn drawn(scale: f32, pose: Pose) -> Canvas {
        let mut c = canvas(scale);
        c.draw_both(&empty(pose)).unwrap();
        c
    }

    /// A cover with a sun over the sea, 300 pixels square.
    fn cover() -> Arc<Cover> {
        let pixel = |i: usize| {
            let (x, y) = ((i % 300) as f32, (i / 300) as f32);
            let wave = |top: f32| y > top + 14.0 * (x / 40.0).sin();
            let sun = (x - 190.0).hypot(y - 140.0) < 70.0;
            let [r, g, b] = if wave(240.0) {
                [18, 56, 63]
            } else if wave(185.0) {
                [31, 118, 128]
            } else if sun {
                [255, 138, 92]
            } else {
                [255, 196, 154]
            };
            [b, g, r, 255]
        };
        let pixels: Vec<_> = (0..90000).map(pixel).collect();
        Arc::new(Cover::new(300, 300, &pixels, false).unwrap())
    }

    fn playing(title: &str, cover: Option<Arc<Cover>>, length: Option<f32>) -> Playing {
        let timeline = length.map(|length| Timeline {
            position: 0.,
            at: 0.,
            length,
            rate: 1.,
            seekable: true,
        });
        let accent = cover.as_ref().map_or(island::song::PEACH, |c| c.accent());
        Playing {
            what: Song {
                title: title.into(),
                artist: "Harbour Lights".into(),
                playing: true,
                previous: true,
                toggle: true,
                next: true,
                timeline,
                cover,
                accent,
            },
            position: 74.0,
            part: 74.0 / 214.0,
            bars: bars(0.4, 1.0),
            fresh: 1.0,
        }
    }

    fn scene(look: Look, open: bool, playing: Option<Playing>) -> Scene {
        let song = empty(LIP);
        settle(look, open, None, Scene { playing, ..song })
    }

    /// The view that belongs to what's in the scene, once everything stands still.
    fn settle(look: Look, open: bool, notice: Option<Notice>, scene: Scene) -> Scene {
        let mut brain = Brain::default();
        if open {
            brain.click();
        }
        let p = scene.playing.as_ref();
        let view = brain.view(Signals {
            player: p.map(|p| Layout { length: p.what.timeline.map(|t| t.length) }),
            show_song: true,
            timer: scene.timer.is_some(),
            rang: scene.timer.as_ref().is_some_and(|t| t.rang),
            notice,
        });
        let pose = brain.pose(look, view);
        let mut seen = [0.0; View::COUNT];
        seen[view.slot()] = if view == View::Rest { 0.0 } else { 1.0 };
        let beside = if scene.timer.is_some() { 1.0 } else { 0.0 };
        Scene { pose, art: art(view, pose), seen, beside, ..scene }
    }

    /// Opacity at a point given in units, measured from the middle of the top edge.
    fn opacity(c: &Canvas, sheet: &Sheet, x: f32, y: f32) -> u8 {
        pixel(c, sheet, x, y)[3]
    }

    fn pixel(c: &Canvas, sheet: &Sheet, x: f32, y: f32) -> [u8; 4] {
        let s = c.screen.scale;
        let (x, y) = (sheet.size.cx / 2 + (x * s) as i32, (y * s) as i32);
        assert!(x >= 0 && x < sheet.size.cx && y >= 0 && y < sheet.size.cy);
        unsafe { *sheet.bits.add((y * sheet.size.cx + x) as usize) }
    }

    fn all(sheet: &mut Sheet) -> Vec<[u8; 4]> {
        sheet.pixels().to_vec()
    }

    #[test]
    fn the_player_shows_its_parts() {
        for scale in [1.0, 1.5] {
            let mut c = canvas(scale);
            let p = playing("Low Tide", Some(cover()), Some(214.0));
            c.draw_both(&scene(Look::Edge, true, Some(p))).unwrap();
            let at = |x, y| pixel(&c, &c.island, x, y);
            let near = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 6);
            // the cover: sky at its top left, sea at its bottom
            assert!(near(at(-170.0, 32.0), [154, 196, 255, 255]), "{:?}", at(-170.0, 32.0));
            assert!(near(at(-144.0, 86.0), [63, 56, 18, 255]), "{:?}", at(-144.0, 86.0));
            // the bar: filled with the accent, then empty
            assert!(at(-120.0, 112.0)[2] > 200 && at(100.0, 112.0)[2] < 60);
            // the pause button's two bars and the gap between them
            assert!(at(-5.0, 152.0)[0] > 240 && at(5.0, 152.0)[0] > 240 && at(0.0, 152.0)[0] < 20);
            // still solid everywhere, so no click falls through the text
            let hole = all(&mut c.island).iter().filter(|p| p[3] > 0 && p[3] < 255).count();
            assert!(hole < 500, "{hole} half-clear pixels");
            assert_eq!(opacity(&c, &c.island, -180.0, 90.0), 255);
        }
    }

    /// Redrawing only the part that changed must give the same picture as
    /// starting from scratch.
    #[test]
    fn small_updates_leave_nothing_behind() {
        let song = |open| scene(Look::Edge, open, Some(playing("Low Tide", Some(cover()), None)));
        let steps = [empty(LIP), song(false), song(true), song(false), empty(LIP), empty(OPEN)];
        let mut kept = canvas(1.5);
        for step in &steps {
            kept.draw_both(step).unwrap();
            let mut new = canvas(1.5);
            new.draw_both(step).unwrap();
            assert!(all(&mut kept.island) == all(&mut new.island), "island {:?}", step.pose);
            assert!(all(&mut kept.shadow) == all(&mut new.shadow), "shadow {:?}", step.pose);
        }
    }

    #[test]
    fn content_never_leaves_a_moving_shape() {
        let mut c = canvas(1.0);
        let mut s = scene(Look::Edge, true, Some(playing("Low Tide", Some(cover()), Some(214.0))));
        c.draw_both(&s).unwrap();
        (s.pose, s.moving) = (Pose { width: 150.0, height: 30.0, ..LIP }, true);
        c.draw_both(&s).unwrap();
        for (x, y) in [(-90.0, 15.0), (0.0, 60.0), (0.0, 152.0), (100.0, 5.0)] {
            assert_eq!(opacity(&c, &c.island, x, y), 0, "at {x},{y}");
        }
        c.draw_both(&empty(LIP)).unwrap();
        assert!(all(&mut c.island) == all(&mut drawn(1.0, LIP).island), "something stayed behind");
    }

    /// Pictures of every view: cargo test pictures -- --ignored
    #[test]
    #[ignore]
    fn pictures() {
        let long = "A Very Long Song Title That Can’t Possibly Fit in Here (Remastered)";
        let mut paused = playing(long, None, Some(4000.0));
        (paused.what.playing, paused.what.next, paused.bars) = (false, false, bars(0.0, 0.0));
        let live = playing("夜に駆ける 🎧", Some(cover()), None);
        let song = playing("Low Tide", Some(cover()), Some(214.0));
        let (edge, float) = (Look::Edge, Look::Floating);
        let over = |b| Some(Hit::Button(b));
        let over_next = Scene {
            hover: over(Button::Next),
            pressed: true,
            ..scene(edge, true, Some(song.clone()))
        };
        let face = |at: f64| {
            let mut t = Timer::start(5, 0.0);
            t.ring(at);
            t.face(at)
        };
        let with_timer = |open, playing| {
            settle(edge, open, None, Scene { playing, timer: Some(face(48.0)), ..empty(LIP) })
        };
        let rang = face(300.0);
        let volume = |percent, muted| {
            let volume = Some(Volume { percent, muted });
            settle(edge, false, Some(Notice::Volume), Scene { volume, ..empty(LIP) })
        };
        let power = |percent, plugged| {
            let power = Some(Power { percent, plugged });
            settle(edge, false, Some(Notice::Power), Scene { power, ..empty(LIP) })
        };
        let views = [
            ("compact", scene(edge, false, Some(song.clone()))),
            ("compact-long", scene(edge, false, Some(paused.clone()))),
            ("player", scene(edge, true, Some(song.clone()))),
            ("player-hover", over_next),
            ("song-timer", with_timer(false, Some(song.clone()))),
            ("timer", with_timer(false, None)),
            ("timer-open", Scene { hover: over(Button::AddMinute), ..with_timer(true, None) }),
            ("timer-rang", settle(edge, false, None, Scene { timer: Some(rang), ..empty(LIP) })),
            ("volume", volume(62, false)),
            ("volume-low", volume(3, false)),
            ("volume-off", volume(62, true)),
            ("power-plugged", power(64, true)),
            ("power-low", power(9, false)),
            ("player-paused", scene(edge, true, Some(paused))),
            ("player-live", scene(edge, true, Some(live))),
            ("nothing", scene(edge, true, None)),
            ("float-compact", scene(float, false, Some(song.clone()))),
            ("float-player", scene(float, true, Some(song))),
        ];
        std::fs::create_dir_all("pictures").unwrap();
        for (name, scene) in views {
            let mut c = canvas(2.0);
            c.draw_both(&scene).unwrap();
            let (w, h) = (c.island.size.cx, c.island.size.cy);
            // over a light wallpaper, shadow first, as the screen would show it
            let mut out = b"BM\0\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0".to_vec();
            out.extend(w.to_le_bytes());
            out.extend((-h).to_le_bytes());
            out.extend([1, 0, 32, 0]);
            out.extend([0; 24]);
            for (i, s) in all(&mut c.island).iter().zip(all(&mut c.shadow)) {
                let over = |top: u8, a: u8, under: u8| {
                    (top as u32 + under as u32 * (255 - a as u32) / 255).min(255) as u8
                };
                for (n, wall) in [216u8, 200, 190].into_iter().enumerate() {
                    out.push(over(i[n], i[3], over(s[n], s[3], wall)));
                }
                out.push(255);
            }
            std::fs::write(format!("pictures/view-{name}.bmp"), out).unwrap();
        }
    }

    /// Windows only lets a click through where the opacity is exactly 0.
    #[test]
    fn clicks_pass_everywhere_but_the_shape() {
        for scale in [1.0, 1.5, 2.0] {
            let c = drawn(scale, OPEN);
            let at = |x, y| opacity(&c, &c.island, x, y);
            assert_eq!(at(0.0, 60.0), 255);
            assert_eq!(at(-170.0, 40.0), 255);
            for (x, y) in [
                (-190.0, 60.0),
                (190.0, 60.0),
                (0.0, 125.0),
                (-270.0, 2.0),
                (270.0, 210.0),
                (-177.0, 117.0),
            ] {
                assert_eq!(at(x, y), 0, "at {x},{y} scaled {scale}");
            }
            // the hollow shoulder: filled against the edge, empty below it
            assert_eq!(at(-184.0, 1.0), 255);
            assert_eq!(at(-196.0, 14.0), 0);
        }
    }

    #[test]
    fn the_shadow_fades_out() {
        let c = drawn(1.0, OPEN);
        let at = |y| opacity(&c, &c.shadow, 0.0, y);
        assert!(at(128.0) > at(135.0) && at(135.0) > at(142.0) && at(142.0) > 0);
        // darkest right against the island, with no pale line between them
        assert!(at(121.0) >= at(128.0) && at(121.0) < 90);
        // and not smudged past the shoulders
        assert_eq!(opacity(&c, &c.shadow, -206.0, 2.0), 0);
        assert_eq!(at(160.0), 0);
        // never darkens the island, whichever window is in front
        assert_eq!((at(5.0), at(60.0), at(115.0)), (0, 0, 0));
    }

    #[test]
    fn drawing_again_leaves_nothing_behind() {
        let mut c = drawn(1.0, OPEN);
        c.draw_both(&empty(LIP)).unwrap();
        assert_eq!(opacity(&c, &c.island, 0.0, 60.0), 0);
        assert_eq!(opacity(&c, &c.shadow, 0.0, 128.0), 0);
    }

    /// How long a frame takes: cargo test --release frame_time -- --ignored --nocapture
    #[test]
    #[ignore]
    fn frame_time() {
        let song = || Some(playing("Low Tide", Some(cover()), Some(214.0)));
        for scale in [1.0, 1.5, 2.0] {
            let mut c = canvas(scale);
            let mut time = |mut s: Scene, change: fn(&mut Scene, f32)| {
                let start = std::time::Instant::now();
                for i in 0..200 {
                    change(&mut s, i as f32);
                    c.draw_both(&s).unwrap();
                }
                start.elapsed().as_secs_f32() * 5.0
            };
            let opening = time(scene(Look::Edge, true, song()), |s, i| {
                (s.moving, s.pose.width) = (true, 300.0 + i / 2.0);
            });
            let dancing = time(scene(Look::Edge, false, song()), |s, i| {
                s.playing.as_mut().unwrap().bars = bars(i as f64 / 30.0, 1.0);
            });
            println!("scaled {scale}: {opening:.2} ms opening, {dancing:.2} ms dancing");
        }
    }
}
