//! Draws the outline with Direct2D into memory, then hands it to a layered window.

use island::chats::turn::TurnFace;
use island::connect::post::Block;
use island::music::adlibs::Shown;
use island::program::tasks::TaskFace;
use island::setup::settings::{Beside, Edge, Pair};
use island::shape::brain::solid;
use island::shape::large::Verses;
use island::shape::motion::{Pose, Side};
use island::shape::outline::{Neck, Outline, Segment, grown, neck, outline};
use island::shape::places::Area;
use island::shape::slime::Splash;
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

use super::ink::{Ink, Note, Scene, Shapes};
use super::screens::Screen;
use super::window::Windows;
use crate::win::program::rounds;

/// Room for the open island, its bounce and its shadow, in units of 1/96 inch.
const ROOM: (f32, f32) = (1240.0, 452.0);
/// As much on the left and right of the screen, where it's the other way round.
const SIDEWAYS: f32 = 540.0;
/// How far to each side it may spread, and how far up and down.
pub const SPREAD: [f32; 2] = [480.0, 230.0];

/// The shadow is this many faint copies of the shape, each larger than the last.
const SHADOW_RINGS: i32 = 9;
const SHADOW_REACH: f32 = 20.0;
const SHADOW_DROP: f32 = 6.0;

/// A block of memory that both GDI and Direct2D can draw to.
pub struct Sheet {
    pub dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    pub size: SIZE,
    /// Blue, green, red, opacity for each pixel, owned by `bitmap`.
    bits: *mut [u8; 4],
}

impl Sheet {
    pub fn new(size: SIZE) -> Result<Self> {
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

    /// Another one that looks the same.
    pub fn copy(&self) -> Result<Self> {
        let new = Self::new(self.size)?;
        unsafe { BitBlt(new.dc, 0, 0, self.size.cx, self.size.cy, Some(self.dc), 0, 0, SRCCOPY)? };
        Ok(new)
    }

    /// Puts `part` of another one over this, right of and below `from`.
    pub fn keep(&mut self, other: &Self, from: (i32, i32), part: f32) {
        let (x, y) = from;
        let (wide, high) = (self.size.cx - x, self.size.cy - y);
        let how = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: (part.clamp(0.0, 1.0) * 255.0).round() as u8,
            ..Default::default()
        };
        if wide > 0 && high > 0 && self.size == other.size {
            let _ =
                unsafe { AlphaBlend(self.dc, x, y, wide, high, other.dc, x, y, wide, high, how) };
        }
    }

    fn pixels(&mut self) -> &mut [[u8; 4]] {
        unsafe {
            // drawing may still be queued up
            let _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits, (self.size.cx * self.size.cy) as usize)
        }
    }

    /// Windows leaves holes wherever a picture of the screen has exactly this
    /// colour, and the song's colours pass through it on their way out of black.
    pub fn avoid_holes(&mut self, r: RECT) {
        let across = self.size.cx as usize;
        let pixels = self.pixels();
        for y in r.top as usize..r.bottom as usize {
            for p in &mut pixels[y * across + r.left as usize..y * across + r.right as usize] {
                if *p == [0x0C, 0x0B, 0x0D, 255] {
                    p[0] += 1;
                }
            }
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
    pub fn give_to(
        &self,
        window: HWND,
        at: POINT,
        changed: Option<RECT>,
        opacity: u8,
    ) -> Result<()> {
        rounds::does("hands a picture to Windows");
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: opacity,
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

/// All that makes the outline: the first island, those beside it and how they're
/// joined, and what bends them.
type Drawn = (Pose, [Option<Side>; 2], Pair, Option<Splash>);

pub struct Canvas {
    factory: ID2D1Factory,
    ink: Ink,
    target: Option<ID2D1DCRenderTarget>,
    island: Sheet,
    shadow: Sheet,
    screen: Screen,
    /// The shape that's on the sheets now, and the pixels it takes up.
    drawn: Option<(Drawn, RECT)>,
    /// How solid the windows are.
    opacity: u8,
    /// How many pixels they were moved aside.
    shift: i32,
    /// The windows haven't seen these sheets yet.
    fresh: bool,
    /// The processor draws instead of the graphics card.
    software: bool,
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
                opacity: 0,
                shift: 0,
                fresh: true,
                software: false,
            })
        }
    }

    fn size(screen: &Screen) -> SIZE {
        let px = |v: f32| (v * screen.scale).ceil() as i32;
        // the same parity as the screen, so the middle falls on the middle
        let odd = screen.along().1 & 1;
        if screen.edge.sideways() {
            return SIZE { cx: px(ROOM.0), cy: (px(SIDEWAYS) & !1) + odd };
        }
        SIZE { cx: (px(ROOM.0) & !1) + odd, cy: px(ROOM.1) }
    }

    /// The middle of the island, in units from the left of the window.
    fn middle(&self) -> f32 {
        self.island.size.cx as f32 / 2.0 / self.screen.scale
    }

    /// A pixel of the window, in units: along the edge from the middle of the island, and away
    /// from that edge.
    pub fn hung(&self, x: i32, y: i32) -> (f32, f32) {
        let (SIZE { cx, cy }, edge) = (self.island.size, self.screen.edge);
        let (along, long) = if edge.sideways() { (y, cy) } else { (x, cx) };
        let deep = match edge {
            Edge::Top => y,
            Edge::Bottom => cy - 1 - y,
            Edge::Left => x,
            Edge::Right => cx - 1 - x,
        };
        let units = |px: f32| px / self.screen.scale;
        (units(along as f32 - long as f32 / 2.0), units(deep as f32))
    }

    /// How wide a note is, in units.
    pub fn measure_note(&self, n: &Note) -> f32 {
        self.ink.measure_note(n)
    }

    pub fn verses(&self, s: &Shown, size: f32) -> Verses {
        self.ink.verses(s, size)
    }

    pub fn measure_song(&self, title: &str, artist: &str) -> [f32; 3] {
        self.ink.measure_song(title, artist)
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

    pub fn in_software(&mut self, on: bool) {
        if on != self.software {
            self.software = on;
            self.target = None;
            self.ink.forget();
        }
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
        let (size, edge) = (self.island.size, self.screen.edge);
        let shift = (scene.shift * self.screen.scale).round() as i32;
        let long = if edge.sideways() { size.cy } else { size.cx };
        let along = self.screen.along().0 + (self.screen.middle_twice() - long) / 2 + shift;
        let (area, work) = (self.screen.area, self.screen.work);
        let at = match edge {
            Edge::Top => POINT { x: along, y: area[1] },
            Edge::Bottom => POINT { x: along, y: work[3] - size.cy },
            Edge::Left => POINT { x: work[0], y: along },
            Edge::Right => POINT { x: work[2] - size.cx, y: along },
        };
        let everything = std::mem::take(&mut self.fresh);
        let only = |r: RECT| (!everything).then_some(r);
        let opacity = (solid(edge.hung(scene.pose)) * 255.0).round() as u8;
        let faded = std::mem::replace(&mut self.opacity, opacity) != opacity;
        let moved = std::mem::replace(&mut self.shift, shift) != shift;
        if everything || changed.shadow || faded || moved {
            self.shadow.give_to(windows.shadow, at, only(changed.pixels), opacity)?;
        }
        self.island.give_to(windows.island, at, only(changed.pixels), opacity)
    }

    pub fn measure_task(&self, task: &TaskFace) -> f32 {
        self.ink.measure_task(task)
    }

    pub fn measure_chat(&self, turn: &TurnFace, large: bool) -> [usize; 3] {
        self.ink.measure_chat(turn, large)
    }

    pub fn measure_block(&self, b: &Block, wide: f32) -> f32 {
        self.ink.measure_block(b, wide)
    }

    pub fn places(&self, wide: f32, digits: usize, beside: Beside) -> usize {
        self.ink.places(wide, digits, beside)
    }

    pub fn measure_notes(&self, words: &str, wide: f32) -> usize {
        self.ink.measure_notes(words, wide)
    }

    pub fn measure_words(&self, words: &str) -> usize {
        self.ink.measure_words(words)
    }

    pub fn measure_typed(&self, words: &str) -> usize {
        self.ink.measure_typed(words)
    }

    pub fn measure_lines(&self, words: &str) -> usize {
        self.ink.measure_lines(words)
    }

    /// The pixels a pose can touch, shadow included. In rough steps, because
    /// Direct2D has to start over whenever the size changes.
    fn reach(
        &self,
        p: Pose,
        sides: [Option<Side>; 2],
        bent: Option<Splash>,
        tour: Option<Area>,
    ) -> RECT {
        let (SIZE { cx, cy }, s, edge) = (self.island.size, self.screen.scale, self.screen.edge);
        let hung = edge.hung(p);
        let past = |s: &Side| s.x + edge.hung(s.pose(p)).width / 2.0;
        let past = sides.iter().flatten().map(past).fold(0.0, f32::max);
        let half = past.max(hung.width / 2.0) + p.shoulder.max(0.0) + SHADOW_REACH + 2.0;
        let deep = hung.gap + hung.height + SHADOW_REACH + SHADOW_DROP + 2.0;
        let (half, deep) = match bent {
            Some(b) => (b.at(half, 0.0).0.max(half), deep * b.size().1.max(1.0) + 12.0),
            None => (half, deep),
        };
        let tour = tour.map(|a| edge.back_area(p, a));
        let (wide, far) = tour.map_or((0.0, 0.0), |a| (a.right.max(-a.left), a.bottom));
        let up = |v: f32| ((v * s).ceil() as i32 + 31) & !31;
        let (half, deep) = (up(half.max(wide)), up(deep.max(far)));
        let long = if edge.sideways() { cy } else { cx };
        let (from, to) = ((long / 2 - half).max(0), long - (long / 2 - half).max(0));
        match edge {
            Edge::Top => RECT { left: from, top: 0, right: to, bottom: deep.clamp(1, cy) },
            Edge::Bottom => RECT { left: from, top: (cy - deep).max(0), right: to, bottom: cy },
            Edge::Left => RECT { left: 0, top: from, right: deep.clamp(1, cx), bottom: to },
            Edge::Right => RECT { left: (cx - deep).max(0), top: from, right: cx, bottom: to },
        }
    }

    fn draw_both(&mut self, scene: &Scene) -> Result<Changed> {
        let target = match &self.target {
            Some(t) => t.clone(),
            None => {
                let how = properties(self.software);
                let t = unsafe { self.factory.CreateDCRenderTarget(&how)? };
                self.target.insert(t).clone()
            }
        };
        let pose = scene.pose;
        let drawn = self.drawn.take(); // until all of it worked
        let edge = self.screen.edge;
        // what's on it is counted from here, and its shape as well until that's turned
        let middle = if edge.sideways() { 0.0 } else { self.middle() };
        let hung = edge.hung(pose);
        let sides = scene.sides.map(|s| Some(s).filter(|s| s.out()));
        let bent = Turned { edge, pose, middle, bent: scene.bent };
        let shape = self.geometry(&outline(hung, middle, 0.0), &Turned { bent: None, ..bent })?;
        let first = match scene.bent {
            Some(_) => self.geometry(&outline(hung, middle, 0.0), &bent)?,
            None => shape.clone(),
        };
        // joined, all have the same corners
        let joins = scene.pair == Pair::Joined;
        let beside = |i: usize, sign: f32| {
            let s = sides[i]?;
            let p = if joins { s.joined(pose) } else { s.pose(pose) };
            Some((edge.hung(p), middle + sign * s.x))
        };
        let [right, left] = [beside(0, 1.0), beside(1, -1.0)];
        let shaped = |(p, x): (Pose, f32)| self.geometry(&outline(p, x, 0.0), &bent);
        let beside = [right.map(shaped).transpose()?, left.map(shaped).transpose()?];
        // in the order they stand
        let row: Vec<_> = left.into_iter().chain([(hung, middle)]).chain(right).collect();
        // one shape of all, `by` larger and `drop` lower
        let all = |by: f32, drop: f32| {
            let each = row.iter().map(|(p, x)| {
                let p = if by > 0.0 { grown(*p, by, drop) } else { *p };
                outline(p, *x, 0.0)
            });
            let necks =
                row.windows(2).filter_map(|w| neck(w[0].0, w[0].1, w[1].0, w[1].1, by, drop));
            self.figures(&each.collect::<Vec<_>>(), &necks.collect::<Vec<_>>(), &bent)
        };
        let joins = joins && row.len() > 1;
        let joined = joins.then(|| all(0.0, 0.0)).transpose()?;
        let reach = self.reach(pose, sides, scene.bent, scene.tour.as_ref().map(|t| t.reach()));
        // what was there before has to be wiped too
        let pixels = match drawn {
            Some((_, r)) => RECT {
                left: r.left.min(reach.left),
                top: r.top.min(reach.top),
                right: r.right.max(reach.right),
                bottom: r.bottom.max(reach.bottom),
            },
            None => {
                RECT { left: 0, top: 0, right: self.island.size.cx, bottom: self.island.size.cy }
            }
        };
        let now = (pose, sides, scene.pair, scene.bent);
        let shadow = drawn.is_none_or(|(d, _)| d != now);
        let s = self.screen.scale;
        let (SIZE { cx, cy }, far) = (self.island.size, (hung.gap + hung.height) * s);
        let along = cy as f32 / 2.0 - (pose.gap + pose.height / 2.0) * s;
        // `far` is from that edge to the other side, and its middle is the one to go by sideways
        let half = pose.width / 2.0 * s;
        let (x, y) = match edge {
            Edge::Top => (0.0, 0.0),
            Edge::Bottom => (0.0, cy as f32 - far - pose.gap * s),
            Edge::Left => (far - half, along),
            Edge::Right => (cx as f32 - far + half, along),
        };
        // on whole pixels once it's still, and never away from the edge
        let (x, y) = match edge {
            _ if scene.moving => (x, y),
            Edge::Left => (x.floor(), y.round()),
            _ => (x.ceil(), if edge.sideways() { y.round() } else { y.ceil() }),
        };
        let world = Matrix3x2 {
            m11: s,
            m12: 0.0,
            m21: 0.0,
            m22: s,
            m31: x - pixels.left as f32,
            m32: y - pixels.top as f32,
        };
        if shadow {
            draw(&target, &self.shadow, pixels, |t| unsafe {
                let faint = D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.032 };
                let ink = t.CreateSolidColorBrush(&faint, None)?;
                t.SetTransform(&world);
                // a thin island throws a shorter shadow
                let size = (hung.height / 40.0).clamp(0.35, 1.0);
                for ring in 1..=SHADOW_RINGS {
                    let by = size * SHADOW_REACH * ring as f32 / SHADOW_RINGS as f32;
                    if joins {
                        t.FillGeometry(&all(by, size * SHADOW_DROP)?, &ink, None);
                        continue;
                    }
                    for (i, (p, x)) in row.iter().enumerate() {
                        let shape = outline(grown(*p, by, size * SHADOW_DROP), *x, 0.0);
                        let shape = self.geometry(&shape, &bent)?;
                        // each up to halfway, so it isn't darker where two of them meet
                        let half = |a: (Pose, f32), b: (Pose, f32)| {
                            (a.1 + a.0.width / 2.0 + b.1 - b.0.width / 2.0) / 2.0
                        };
                        let before = i.checked_sub(1).map(|i| half(row[i], (*p, *x)));
                        let after = row.get(i + 1).map(|next| half((*p, *x), *next));
                        let clips = scene.bent.is_none() && (before.is_some() || after.is_some());
                        if clips {
                            let (from, to) = (before.unwrap_or(-1e4), after.unwrap_or(1e4));
                            let part = bent.area(Area::new(from, 0.0, to, 1e4));
                            t.PushAxisAlignedClip(&part, D2D1_ANTIALIAS_MODE_ALIASED);
                        }
                        t.FillGeometry(&shape, &ink, None);
                        if clips {
                            t.PopAxisAlignedClip();
                        }
                    }
                }
                Ok(())
            })?;
        }
        let ink = &mut self.ink;
        let shapes = Shapes { edge, mask: shape, first, sides: beside, joined };
        draw(&target, &self.island, pixels, |t| ink.draw(t, &shapes, scene, world, middle))?;
        if scene.tint > 0.0 {
            self.island.avoid_holes(pixels);
        }
        if shadow {
            self.shadow.cut_out(&mut self.island, pixels);
        }
        self.drawn = Some((now, reach));
        Ok(Changed { pixels, shadow })
    }

    fn geometry(&self, o: &Outline, to: &Turned) -> Result<ID2D1PathGeometry> {
        self.figures(std::slice::from_ref(o), &[], to)
    }

    /// Everything that's in at least one of these.
    fn figures(&self, all: &[Outline], necks: &[Neck], to: &Turned) -> Result<ID2D1PathGeometry> {
        let point = |x: f32, y: f32| to.at(x, y);
        unsafe {
            let path = self.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.SetFillMode(D2D1_FILL_MODE_WINDING);
            if to.bent.is_some() {
                let lines = all.iter().map(Outline::points).chain(necks.iter().map(Neck::points));
                for line in lines {
                    let line: Vec<_> = line.into_iter().map(|(x, y)| point(x, y)).collect();
                    sink.BeginFigure(line[0], D2D1_FIGURE_BEGIN_FILLED);
                    sink.AddLines(&line[1..]);
                    sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                }
                sink.Close()?;
                return Ok(path);
            }
            for o in all {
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
            }
            for n in necks {
                // the same way round as the others: down on the left, up on the right
                let line: Vec<_> = n.points().iter().map(|p| point(p.0, p.1)).collect();
                sink.BeginFigure(line[0], D2D1_FIGURE_BEGIN_FILLED);
                sink.AddLines(&line[1..]);
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            }
            sink.Close()?;
            Ok(path)
        }
    }
}

/// From a shape as it hangs from the top to where it is: bent first, and then turned to its edge.
struct Turned {
    edge: Edge,
    pose: Pose,
    middle: f32,
    bent: Option<Splash>,
}

impl Turned {
    fn at(&self, x: f32, y: f32) -> Vector2 {
        let x = x - self.middle;
        let (x, y) = self.edge.turn(self.pose, self.bent.map_or((x, y), |b| b.at(x, y)));
        Vector2 { x: x + self.middle, y }
    }

    fn area(&self, a: Area) -> D2D_RECT_F {
        let (left, right) = (a.left - self.middle, a.right - self.middle);
        let a = self.edge.turn_area(self.pose, Area { left, right, ..a });
        let (left, right) = (a.left + self.middle, a.right + self.middle);
        D2D_RECT_F { left, top: a.top, right, bottom: a.bottom }
    }
}

struct Changed {
    pixels: RECT,
    shadow: bool,
}

/// Wipes `part` of the sheet and draws on it, counted from its top left corner.
pub fn draw(
    target: &ID2D1DCRenderTarget,
    sheet: &Sheet,
    part: RECT,
    with: impl FnOnce(&ID2D1RenderTarget) -> Result<()>,
) -> Result<()> {
    rounds::does("draws");
    unsafe {
        target.BindDC(sheet.dc, &part)?;
        target.BeginDraw();
        target.Clear(Some(&D2D1_COLOR_F::default()));
        let drawn = with(target);
        target.EndDraw(None, None)?;
        drawn
    }
}

pub fn properties(software: bool) -> D2D1_RENDER_TARGET_PROPERTIES {
    D2D1_RENDER_TARGET_PROPERTIES {
        r#type: if software {
            D2D1_RENDER_TARGET_TYPE_SOFTWARE
        } else {
            D2D1_RENDER_TARGET_TYPE_DEFAULT
        },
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

/// A picture file of sheets on top of each other, over one colour.
#[cfg(test)]
pub fn as_file(sheets: &mut [&mut Sheet], wall: [u8; 3]) -> Vec<u8> {
    let SIZE { cx, cy } = sheets[0].size;
    let mut out = b"BM\0\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0".to_vec();
    out.extend(cx.to_le_bytes());
    out.extend((-cy).to_le_bytes());
    out.extend([1, 0, 32, 0]);
    out.extend([0; 24]);
    // once for each sheet, as this waits for everything that's still being drawn
    let layers: Vec<_> = sheets.iter_mut().map(|s| s.pixels()).collect();
    for i in 0..(cx * cy) as usize {
        let mut under = wall;
        for layer in &layers {
            let p = layer[i];
            for (u, top) in under.iter_mut().zip(p) {
                *u = (top as u32 + *u as u32 * (255 - p[3] as u32) / 255).min(255) as u8;
            }
        }
        out.extend(under);
        out.push(255);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win::app::FELL;

    use crate::win::desk::carry::Picture;
    use crate::win::draw::ink::*;
    use crate::win::music::faces::Face;
    use crate::win::music::sound::Volume;
    use island::chats::offer::{About, Offer, Pull};
    use island::chats::turn::{Change, Detail, Kind, Stand as Far, Turn as Doings};
    use island::connect::diff::{self, Fate};
    use island::connect::github::{Person, Run, Stand};
    use island::connect::post;
    use island::day::timer::Timer;
    use island::day::weather::Forecast;
    use island::desk::typed::Typed;
    use island::music::adlibs::Heard;
    use island::music::lyrics::{Beat, Line, Lyrics};
    use island::music::next::Heart;
    use island::music::outputs::Kind as Out;
    use island::music::song::{Cover, PEACH, Repeat, Song, Timeline, bars, clock, shades, wave};
    use island::music::spectrum::spread;
    use island::music::stats::{Kind as Sort, Sheet as Known};
    use island::pc::load::{App, Close, LOOKS, Load, Past};
    use island::pc::marks::{Logo, Mark};
    use island::pc::power::Power;
    use island::program::talk::Question;
    use island::program::tasks::{News, State, Tasks};
    use island::setup::keys::Shortcut;
    use island::setup::settings::{Adlibs, Censor, Dye, Extras, Gauges, Look, Settings, Tabs};
    use island::setup::tour::Stop;
    use island::shape::brain::{
        Big, Brain, IDLE, MORE, Main, Notice, SKY, Signals, View, art, side,
    };
    use island::shape::flow::Flow;
    use island::shape::places::{
        self, Area, Board, Button, Cards, Chat, End, Hit, Inner, Inside, Knows, Layout, Monitor,
        Pane, Panel, Panes, Slider, Small, Step, Tab,
    };
    use island::shape::title::Slide;
    use std::sync::Arc;

    const OPEN: Pose = Pose { width: 360.0, height: 120.0, radius: 34.0, shoulder: 22.0, gap: 0.0 };
    const LIP: Pose = Pose { width: 104.0, height: 12.0, radius: 7.0, shoulder: 5.0, gap: 0.0 };

    /// What's in a text box after all of that was typed, also with Ctrl.
    fn writes(words: &str) -> Typed {
        let mut t = Typed::default();
        words.chars().for_each(|c| _ = t.write(c, 500));
        t
    }

    fn empty(pose: Pose) -> Scene {
        Scene::empty(pose)
    }

    fn canvas(scale: f32) -> Canvas {
        canvas_at(Edge::Top, scale)
    }

    fn canvas_at(edge: Edge, scale: f32) -> Canvas {
        let (area, name) = ([0, 0, 1920, 1080], String::new());
        Canvas::new(Screen { name, area, work: area, scale, main: true, edge, place: 0.5 }).unwrap()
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
        let accent = cover.as_ref().map_or(PEACH, |c| c.accent());
        Playing {
            name: title.into(),
            shape: island::setup::settings::Shape::Rounded,
            turned: 0.0,
            what: Song {
                video: false,
                title: title.into(),
                artist: "Harbour Lights".into(),
                playing: true,
                previous: true,
                toggle: true,
                next: true,
                timeline,
                palette: cover.as_ref().map_or(shades(accent), |c| c.palette()),
                cover,
                accent,
                shuffle: Some(true),
                repeat: Some(Repeat::Off),
                app: "Player.exe".into(),
                spot: Default::default(),
            },
            position: 74.0,
            left: "−2:20".into(),
            end: length.map_or(String::new(), clock),
            part: 74.0 / 214.0,
            bars: bars(0.4, 1.0).to_vec(),
            wave: wave(0.4, 1.0).to_vec(),
            slides: [None; 3],
            fresh: 1.0,
            badge: Some(badge()),
        }
    }

    /// A green disc with three waves on it.
    fn badge() -> Badge {
        let side = 48;
        let pixel = |i: i32| {
            let (x, y) = ((i % side) as f32 + 0.5 - 24.0, (i / side) as f32 + 0.5 - 24.0);
            let wave = |at: f32, half: f32| (y - at - x * x / 60.0).abs() < 2.2 && x.abs() < half;
            let edge = (24.0 - x.hypot(y)).clamp(0.0, 1.0);
            let dark = wave(-10.0, 15.0) || wave(-2.0, 13.0) || wave(6.0, 10.0);
            let c = if dark { [20.0, 20.0, 20.0] } else { [96.0, 215.0, 30.0] };
            [c[0] * edge, c[1] * edge, c[2] * edge, 255.0 * edge].map(|v| v as u8)
        };
        let pixels = (0..side * side).map(pixel).collect();
        let picture = Picture { path: "Player.exe".into(), width: 48, height: 48, pixels };
        Badge { picture: Arc::new(picture), seen: 1.0 }
    }

    fn scene(look: Look, open: bool, playing: Option<Playing>) -> Scene {
        settle(look, open.then_some(Tab::Music), None, Scene { playing, ..empty(LIP) })
    }

    fn place(view: View, b: Button) -> Option<Area> {
        island::shape::places::area(view, b)
    }

    /// The view that belongs to what's in the scene, once everything stands still.
    fn settle(look: Look, open: Option<Tab>, notice: Option<Notice>, scene: Scene) -> Scene {
        let mut brain = Brain::default();
        brain.small = scene.small;
        brain.big = scene.bigs;
        if let Some(tab) = open {
            brain.open(tab);
            if scene.strip > 0.0 {
                brain.hint = Tabs::Always;
            } else if scene.bare {
                brain.hint = Tabs::Hidden;
            }
            brain.reach_for_tabs(0.0, 0.0);
        }
        let p = scene.playing.as_ref();
        let volume = scene.volume.is_some();
        let view = brain.view(Signals {
            player: p.map(|p| scene.layout(p)),
            large: scene.large.is_some(),
            main: if p.is_some() {
                Some(Main::Song)
            } else if scene.timer.is_some() {
                Some(Main::Timer)
            } else {
                let call = scene.call.as_ref().map(|c| {
                    let joins = c.muted.is_none();
                    let more = if joins { places::JOIN } else { places::MUTE }
                        + if c.stops { places::SPOKEN } else { 0.0 };
                    Main::Call(canvas(1.0).measure_task(&c.task) + more, joins)
                });
                let task = || scene.task.as_ref();
                call.or_else(|| task().map(|t| Main::Task(canvas(1.0).measure_task(t))))
            },
            going: scene.going.len(),
            closed: scene.closed.is_some(),
            misses: scene.misses,
            missed: scene.board.as_ref().map(|b| b.board).filter(|b| b.pane.tab() == Tab::Going),
            chat: scene.chat.as_ref().map(|c| c.size),
            stats: scene.stats.as_ref().map(|s| s.size),
            timer: scene.timer.as_ref().map(|t| t.stopwatch).or(scene
                .clock
                .as_ref()
                .filter(|c| c.back)
                .map(|_| false)),
            timers: scene.timers.len(),
            adds: scene.clock.is_some(),
            rang: scene.timer.as_ref().is_some_and(|t| t.rang),
            notice,
            guide: scene.guide.as_ref().map(|g| g.step),
            asks: scene.asked.as_ref().map(Asked::size),
            quick: scene.quick.as_ref().map(|q| q.size),
            shelf: scene.shelf.as_ref().map_or(0, |s| s.files.len()),
            board: scene.board.as_ref().map(|b| b.board).filter(|b| b.pane.tab() == Tab::Shelf),
            week: scene.board.as_ref().map(|b| b.board).filter(|b| b.pane.tab() == Tab::Music),
            wrap: scene.wrap.as_ref().map(|w| w.size),
            hub: scene.hub.as_ref().map(|h| h.size).unwrap_or_default(),
            inside: scene.inside.as_ref().map(|i| i.size),
            agenda: scene.agenda.as_ref().map(|a| a.size).unwrap_or_default(),
            monitor: scene.busy.as_ref().map(|b| b.size).unwrap_or_default(),
            event: scene.event.as_ref().map(|e| e.size),
            peek: scene.peek.as_ref().map(|p| p.others),
            panes: scene.shelf.as_ref().map(|s| s.panes).unwrap_or_default(),
            dropping: scene.shelf.as_ref().is_some_and(|s| s.dropping),
            presets: scene.clock.as_ref().map_or(0, |c| c.presets.len()),
            cards: scene.home.as_ref().map(|h| h.cards).unwrap_or_default(),
            slip: scene.slip.as_ref().map(|s| s.size).unwrap_or_default(),
            home: false,
            light: scene.light.is_some(),
            volume,
            outputs: scene.controls.as_ref().map_or(0, |c| c.outputs.len()),
            apps: scene.controls.as_ref().map_or(0, |c| c.apps.len()),
            microphone: scene.controls.as_ref().is_some_and(|c| c.microphone.is_some()),
            gadgets: scene.controls.as_ref().is_some_and(|c| !c.batteries.is_empty()),
            idle: match (scene.now.is_some(), scene.sky.is_some()) {
                (true, true) => Some(IDLE + MORE),
                (true, false) => Some(IDLE),
                (false, true) => Some(SKY),
                (false, false) => None,
            },
            weather: scene.weather.as_ref().map(|w| w.size).unwrap_or_default(),
        });
        let pose = brain.pose(look, view);
        let mut seen = [0.0; View::COUNT];
        seen[view.slot()] = if view == View::Rest { 0.0 } else { 1.0 };
        let art = art(view, pose, scene.small);
        let sides = [&scene.second, &scene.left].map(|s| {
            let stays = matches!(s, Some(Second::Always(_)));
            side(
                pose,
                view,
                s.as_ref().map(|s| (scene.pair, s.wide())),
                scene.small,
                stays,
                Edge::Top,
            )
        });
        let tab = view.tab().map_or(0.0, |t| t.at() as f32);
        let level = if let View::Level(s) = view { s } else { scene.level };
        let ticks = scene.now.is_some();
        Scene { view, pose, art, sides, seen, tab, level, ticks, ..scene }
    }

    /// The same at another edge of the screen.
    fn moved_to(edge: Edge, scene: Scene) -> Scene {
        let pose = edge.rests(scene.view, scene.pose);
        let long = |p| edge.hung(p).width / 2.0;
        // as far apart as they are at the top
        let sides = scene.sides.map(|s| {
            let apart = s.x - (scene.pose.width + s.width) / 2.0;
            let x = if s.out() { long(pose) + apart + long(s.pose(pose)) } else { 0.0 };
            Side { x, ..s }
        });
        Scene { pose, sides, ..scene }
    }

    fn coloured(scene: Scene, palette: [island::music::song::Colour; 4]) -> Scene {
        let flow = Flow {
            colours: palette,
            time: 20.0,
            strength: 0.85,
            waves: 0.6,
            turned: 0.0,
            then: None,
        };
        Scene { flow: Some(flow), tint: 1.0, ..scene }
    }

    /// With the tour.
    fn toured(stop: Stop, scene: Scene) -> Scene {
        let s = island::setup::tour::spots(stop, scene.view, scene.pose, Edge::Top);
        let [title, words] = stop.words();
        let tour = TourFace {
            says: s.says,
            ring: s.ring,
            seen: 1.0,
            title: title.into(),
            words: words.replace("{}", &Shortcut::QUICK.write()),
            count: (stop as usize + 1, Stop::ALL.len()),
            last: stop == Stop::Done,
            over: None,
            age: 9.0,
        };
        Scene { tour: Some(tour), ..scene }
    }

    /// The same page on the big island.
    fn enlarged(scene: Scene) -> Scene {
        let look = if scene.pose.gap > 0.0 { Look::Floating } else { Look::Edge };
        settle(look, scene.view.tab(), None, Scene { big: 1.0, bigs: Big::Island, ..scene })
    }

    /// A week with a trip in it.
    fn calendar(edge: Look) -> Vec<(&'static str, Scene)> {
        use island::day::agenda::{SHADES, Span, clashes, lines, month, sight, week};
        use island::day::calendar::{Comes, days};
        use island::day::maps::{Frame, Spot, night};
        use island::day::weather::At;
        use island::shape::places::{Agenda, Chart, Event, Sight};

        let over = |b| Some(Hit::Button(b));
        let day = days(2026, 5, 14);
        let paint = |i: usize| full(SHADES[i].map(|v| v as f32 / 255.0));
        let at = |d: i64, h: f32| (day + d) * 86_400 + (h * 3600.0) as i64;
        // a title, the day, from when to when, its colour, the place and where that is
        type Some = (&'static str, i64, f32, f32, usize, &'static str, Option<(f32, f32)>);
        let porto = Some((41.146, -8.611));
        let all: Vec<Some> = vec![
            ("Trip to Porto", 0, 0.0, 72.0, 1, "Porto, Portugal", None),
            ("Standup", -3, 9.5, 9.75, 0, "", None),
            ("Review", -3, 11.0, 12.5, 0, "", None),
            ("Dentist", -2, 16.0, 17.0, 2, "Main Street 4", None),
            ("Standup", -1, 9.5, 9.75, 0, "", None),
            ("Lunch with Sam", -1, 12.5, 13.5, 4, "", None),
            ("Pack the bags", -1, 19.0, 19.0, 9, "", None),
            ("Train to Porto", 0, 8.0, 11.25, 1, "Campanhã Station", Some((41.149, -8.585))),
            ("Standup", 0, 9.5, 9.75, 0, "Google Meet", None),
            ("Harbour Hotel", 0, 13.0, 14.0, 1, "Harbour Hotel", porto),
            (
                "Boat tour on the river with a very long name",
                0,
                15.0,
                17.0,
                1,
                "Quay 1",
                Some((41.140, -8.615)),
            ),
            ("Dinner", 0, 19.5, 21.0, 4, "Garden Street 12", Some((41.155, -8.630))),
            ("Call Nora", 0, 18.0, 18.0, 9, "", None),
            ("Museum", 1, 10.0, 12.0, 1, "", None),
            ("Beach", 1, 14.0, 18.0, 1, "", None),
            ("Holiday", 4, 0.0, 24.0, 2, "", None),
        ];
        let span = |s: &Some| Span { start: at(s.1, s.2), end: at(s.1, s.3), whole: s.2 == 0.0 };
        let colour = |s: &Some| if s.4 == 9 { REMINDER } else { paint(s.4) };
        let clock = |h: f32| format!("{:02}:{:02}", h as i32, (h.fract() * 60.0) as i32);
        let spans: Vec<_> = all.iter().map(span).collect();
        let now = at(0, 12.4);

        // light like the real ones, with a river and streets
        let picture = |f: &Frame| {
            let (wide, high) = (f.wide, f.high);
            let pixel = |i: usize| {
                let (x, y) = ((i % wide) as f32, (i / wide) as f32);
                let river = y - high as f32 * 0.62 - 26.0 * (x / 60.0).sin();
                let street = |v: f32, by: f32| v.rem_euclid(by) < 3.0;
                night(match () {
                    _ if river.abs() < 22.0 => [223, 211, 170, 255],
                    _ if street(x + 0.3 * y, 170.0) => [162, 214, 252, 255],
                    _ if street(x - 0.6 * y, 61.0) || street(y + 0.4 * x, 47.0) => [255; 4],
                    _ if (x - 120.0).hypot(y - 70.0) < 50.0 => [204, 235, 200, 255],
                    _ => [233, 239, 242, 255],
                })
            };
            let pixels = (0..wide * high).map(pixel).collect();
            let (width, height) = (wide as u32, high as u32);
            Arc::new(Picture { path: Default::default(), width, height, pixels })
        };
        let chart = |some: &[&Some], a: Area, numbers: bool, exact: bool| {
            let at = |s: &&Some| s.6.map(|(lat, lon)| Spot { at: At { lat, lon }, exact });
            let spots: Vec<_> = some.iter().filter_map(at).collect();
            let f = Frame::of(&spots, a.right - a.left, a.bottom - a.top).unwrap();
            let pin = |(i, s): (usize, &Spot)| Pin {
                at: f.place(s.at),
                colour: colour(some[i]),
                number: numbers.then_some(i + 1),
                exact,
            };
            let pins = spots.iter().enumerate().map(pin).collect();
            ChartFace { picture: Some(picture(&f)), pins, why: "" }
        };

        let show = |s: Scene| {
            Tab::with(|t| t.is_usual() || t == Tab::Calendar);
            let s = settle(edge, Some(Tab::Calendar), None, s);
            Tab::with(Tab::is_usual);
            s
        };
        let page = |large: bool, sight_: Sight, on: i64, typed: Option<&str>, hover| {
            let picked = day + on;
            let mut here: Vec<_> = all.iter().filter(|s| span(s).on(picked)).collect();
            here.sort_by_key(|s| (!span(s).is_long(), span(s).start));
            let stops: Vec<_> = here.iter().filter(|s| s.6.is_some()).copied().collect();
            let mut size = Agenda {
                sight: sight_,
                large,
                calendars: if large { 3 } else { 0 },
                weeks: if large && sight_ == Sight::Month {
                    sight(sight_, picked, 0).1 / 7
                } else {
                    0
                },
                writes: typed.is_some(),
                focus: on == 0,
                away: on != 0,
                chart: match large && sight_ == Sight::Map {
                    true if stops.is_empty() => Chart::None,
                    true => Chart::Shown,
                    _ => Chart::None,
                },
                ..Agenda::default()
            };
            size.rows = here.len().min(size.most());
            let clash = clashes(&here.iter().map(|s| span(s)).collect::<Vec<_>>());
            let row = |(i, s): (usize, &&Some)| {
                let whole = span(s).whole;
                let long = |t: &str| match (large, whole, t.is_empty()) {
                    (false, ..) => t.to_owned(),
                    (_, true, true) => "All day".into(),
                    (_, true, _) => format!("All day, {t}"),
                    (.., true) => format!("{} – {}", clock(s.2), clock(s.3)),
                    _ => format!("{} – {}, {t}", clock(s.2), clock(s.3)),
                };
                EntryFace {
                    time: if whole { "All day".into() } else { clock(s.2) },
                    until: if whole || s.2 == s.3 { String::new() } else { clock(s.3) },
                    title: s.0.into(),
                    about: long(if clash[i] && !whole { "Overlaps" } else { s.5 }),
                    colour: colour(s),
                    soon: s.0 == "Harbour Hotel" && on == 0,
                    past: !whole && span(s).end < now,
                    clash: clash[i] && !whole,
                    pin: stops
                        .iter()
                        .position(|o| std::ptr::eq(*o, *s))
                        .filter(|_| large && sight_ == Sight::Map)
                        .map(|i| i + 1),
                }
            };
            for (i, s) in here.iter().take(size.rows).enumerate() {
                size.joins |= ((s.5 == "Google Meet") as u16) << i;
            }
            let shows = large && sight_ == Sight::Month;
            let (first, count) = sight(if shows { sight_ } else { Sight::Week }, picked, 0);
            let fits = match shows {
                true => ((size.day(0).bottom - size.day(0).top - 17.0) / 14.0) as usize,
                _ => 9,
            };
            let names = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
            let days = (first..first + count as i64).enumerate().map(|(i, d)| {
                let (some, more) = month(&spans, d, fits);
                let (_, m, number) = island::day::calendar::date(d);
                let on = |i: &usize| (all[*i].0.to_owned(), colour(&all[*i]));
                DayFace {
                    name: names[i % 7].into(),
                    number: number.to_string(),
                    today: d == day,
                    picked: d == picked,
                    other: shows && m != 5,
                    on: some.iter().take(if shows { fits } else { 3 }).map(on).collect(),
                    more,
                }
            });
            let mut face = AgendaFace {
                size,
                title: match sight_ {
                    Sight::Week if large => "11 – 17 May 2026",
                    Sight::Month => "May 2026",
                    _ => "Thu, 14 May",
                }
                .into(),
                day: "Thu, 14 May".into(),
                caption: if on == 0 { "Free until 13:00" } else { "" }.into(),
                typed: typed.map(writes),
                comes: typed.filter(|t| t.contains("at 1")).map_or("", |_| "Fri 15, 13:00").into(),
                days: days.collect(),
                rows: here.iter().take(size.rows).enumerate().map(row).collect(),
                empty: ["Nothing on this day", "Add something with the plus"],
                opens: "Google Maps",
                ..AgendaFace::default()
            };
            if large {
                let names = [("Work", 0, true), ("Trips", 1, true), ("Family", 2, false)];
                face.calendars = names.map(|(n, c, on)| (n.into(), paint(c), on)).into();
                let (from, count) = sight(sight_, picked, 0);
                let long = lines(&spans, from, count);
                (face.long, face.count, face.from) = (long, count, 7.5);
                face.hours = (0..24).map(|h| format!("{h:02}:00")).collect();
                face.now = Some(((day - from) as usize, 12.4)).filter(|(d, _)| *d < count);
                face.blocks = week(&spans, from, count, face.from, long)
                    .into_iter()
                    .map(|block| {
                        let s = &all[block.i];
                        PieceFace {
                            i: block.i,
                            block,
                            title: s.0.into(),
                            time: match s.2 == s.3 || count > 1 {
                                true => clock(s.2),
                                false => format!("{} – {}", clock(s.2), clock(s.3)),
                            },
                            colour: colour(s),
                            past: span(s).end < now,
                            reminder: s.4 == 9,
                        }
                    })
                    .collect();
            }
            if size.chart == Chart::Shown {
                face.map = chart(&stops, Agenda::MAP, true, true);
            } else {
                face.map.why = "Nothing on this day has a place";
            }
            show(Scene {
                agenda: Some(face),
                hover: over(hover),
                big: large as u8 as f32,
                bigs: if large { Big::Island } else { Big::default() },
                ..empty(LIP)
            })
        };
        let event = |large: bool, chart_: Chart, place: bool, own: bool, exact: bool| {
            let who = [
                (Comes::Yes, "Sam invites"),
                (Comes::Maybe, "Nora, maybe"),
                (Comes::No, "Kim can’t come"),
                (Comes::Unsaid, "Alex"),
            ];
            let notes = "The room is booked under Sam’s name.\n\nBring the tickets, they check \
                         them at the door. Breakfast is from 7 to 10, and the boat leaves right \
                         in front of the hotel.";
            let mut size = Event {
                large,
                joins: !place && !own,
                own,
                changes: true,
                here: own,
                place,
                chart: chart_,
                people: if own {
                    0
                } else if large {
                    4
                } else {
                    1
                },
                notes: 0,
            };
            let (left, right) = size.sides();
            let lines = canvas(1.0).measure_notes(notes, right - left - 14.0);
            size.notes = if own { 0 } else { lines.min(size.fits()) };
            let people = match (own, large) {
                (true, _) => Vec::new(),
                (_, true) => who.map(|(c, n)| (c, n.to_owned())).into(),
                _ => vec![(Comes::Unsaid, "Sam, Nora, Kim, Alex".into())],
            };
            let map = match size.map() {
                Some(a) if chart_ == Chart::Shown => chart(&[&all[9]], a, false, exact),
                _ => ChartFace::default(),
            };
            let face = EventFace {
                size,
                title: if place { "Harbour Hotel" } else { "Planning the next quarter" }.into(),
                when: "Thu, 14 May, 13:00 – 14:00".into(),
                from: if own { "" } else { "Trips" }.into(),
                colour: paint(1),
                address: "Harbour Hotel, Quay 1, 4050-120 Porto".into(),
                people,
                notes: if own { String::new() } else { notes.into() },
                scrolled: 0.0,
                map,
                opens: "Google Maps",
                sure: own && !large,
            };
            show(Scene {
                event: Some(face),
                hover: over(Button::Before),
                big: large as u8 as f32,
                bigs: if large { Big::Island } else { Big::default() },
                ..empty(LIP)
            })
        };
        let types = Some("Lunch with Sam tomorrow at 1");
        vec![
            ("agenda", page(false, Sight::Week, 0, None, Button::Row(1))),
            ("agenda-empty", page(false, Sight::Week, 2 + 1, None, Button::Turn(true))),
            ("agenda-typed", page(false, Sight::Week, 0, types, Button::Write)),
            ("agenda-types", page(false, Sight::Week, 1, Some(""), Button::Day(5))),
            ("big-agenda-day", page(true, Sight::Day, 0, None, Button::Sight(Sight::Week))),
            ("big-agenda-week", page(true, Sight::Week, 0, None, Button::Event(9))),
            ("big-agenda-week-typed", page(true, Sight::Week, 0, types, Button::Row(2))),
            ("big-agenda-month", page(true, Sight::Month, 0, None, Button::Day(20))),
            ("big-agenda-month-empty", page(true, Sight::Month, 3, None, Button::Calendar(1))),
            ("big-agenda-map", page(true, Sight::Map, 0, None, Button::Place)),
            ("big-agenda-map-empty", page(true, Sight::Map, 3, None, Button::Today)),
            ("event-map", event(false, Chart::Shown, true, false, true)),
            ("event-off", event(false, Chart::Off, true, false, true)),
            ("event-own", event(false, Chart::None, false, true, true)),
            ("event-joins", event(false, Chart::None, false, false, true)),
            ("big-event-map", event(true, Chart::Shown, true, false, true)),
            ("big-event-town", event(true, Chart::Shown, true, false, false)),
            ("big-event-off", event(true, Chart::Off, true, false, true)),
            ("big-event-joins", event(true, Chart::None, false, false, true)),
        ]
    }

    /// With the black at the bottom.
    fn turned(scene: Scene) -> Scene {
        Scene { flow: scene.flow.map(|f| Flow { turned: 1.0, ..f }), ..scene }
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

    /// The same picture. The edge of a cover may be rounded one step up or down, as it's
    /// drawn from another corner.
    fn alike(a: &mut Sheet, b: &mut Sheet) -> bool {
        let near = |(a, b): (&[u8; 4], &[u8; 4])| a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= 1);
        all(a).iter().zip(&all(b)).all(near)
    }

    #[test]
    fn the_player_shows_its_parts() {
        for scale in [1.0, 1.5] {
            let mut c = canvas(scale);
            let p = playing("Low Tide", Some(cover()), Some(214.0));
            let volume = Some(Volume { percent: 50, muted: false });
            let s = Scene { playing: Some(p), volume, ..empty(LIP) };
            c.draw_both(&settle(Look::Edge, Some(Tab::Music), None, s)).unwrap();
            let at = |x, y| pixel(&c, &c.island, x, y);
            let near = |a: [u8; 4], b: [u8; 4]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 6);
            // the cover: sky at its top left, sea at its bottom
            assert!(near(at(-190.0, 32.0), [154, 196, 255, 255]), "{:?}", at(-190.0, 32.0));
            assert!(near(at(-164.0, 86.0), [63, 56, 18, 255]), "{:?}", at(-164.0, 86.0));
            // the bar: filled with the accent, then empty
            assert!(at(-120.0, 112.0)[2] > 200 && at(100.0, 112.0)[2] < 60);
            // the volume: half full, half empty
            assert!(at(120.0, 79.0)[0] > 240 && at(190.0, 79.0)[0] < 60);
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
            assert!(alike(&mut kept.island, &mut new.island), "island {:?}", step.pose);
            assert!(all(&mut kept.shadow) == all(&mut new.shadow), "shadow {:?}", step.pose);
        }
    }

    /// The colours fill the island and nothing else, darkest at the top.
    #[test]
    fn colours_stay_inside() {
        let mut c = canvas(1.0);
        let s = coloured(empty(OPEN), [[0.2, 0.4, 1.0]; 4]);
        c.draw_both(&s).unwrap();
        let at = |x, y| pixel(&c, &c.island, x, y);
        assert!(at(0.0, 100.0)[0] > at(0.0, 3.0)[0] + 25, "{:?}", at(0.0, 100.0));
        assert_eq!((at(0.0, 60.0)[3], at(-190.0, 60.0)[3], at(0.0, 125.0)[3]), (255, 0, 0));
        assert_eq!(all(&mut c.shadow), all(&mut drawn(1.0, OPEN).shadow));
    }

    /// The timer next to the song: solid, with a gap a click falls through.
    #[test]
    fn a_second_island_splits_off() {
        let with_timer = |look| {
            let second = Some(Second::Timer(Timer::minutes(5, 0.0).face(48.0)));
            let playing = Some(playing("Low Tide", Some(cover()), None));
            settle(look, None, None, Scene { playing, second, ..empty(LIP) })
        };
        let mut c = canvas(1.0);
        let s = with_timer(Look::Floating);
        c.draw_both(&s).unwrap();
        let y = 30.0;
        let gap = (s.pose.width / 2.0 + s.sides[0].x - s.sides[0].width / 2.0) / 2.0;
        for (x, want) in [(0.0, 255), (gap, 0), (s.sides[0].x, 255)] {
            assert_eq!(opacity(&c, &c.island, x, y), want, "at {x}");
        }
        // both throw a shadow, and it isn't darker between them
        let below = |x| opacity(&c, &c.shadow, x, s.pose.gap + s.pose.height + 4.0);
        assert!(
            below(s.sides[0].x) > 20 && below(gap) <= below(0.0),
            "{} {}",
            below(s.sides[0].x),
            below(gap)
        );
        c.draw_both(&empty(LIP)).unwrap();
        assert!(all(&mut c.island) == all(&mut drawn(1.0, LIP).island), "something stayed behind");
        assert!(all(&mut c.shadow) == all(&mut drawn(1.0, LIP).shadow), "a shadow stayed behind");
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
        // all of them at once take more room than a test has
        let large = std::thread::Builder::new().stack_size(32 << 20);
        large.spawn(all_pictures).unwrap().join().unwrap();
    }

    fn all_pictures() {
        use island::music::wraps::{Plays, Sheet as Leaf, Span};
        use island::setup::settings::{
            Bars, CARDS, Card, Drawn, Hand, Paint as BarPaint, Shape, Spot, Sung, Thing, Tile,
            Times,
        };
        use island::shape::slime::Slime;
        let long = "A Very Long Song Title That Can’t Possibly Fit in Here (Remastered)";
        let mut paused = playing(long, None, Some(4000.0));
        (paused.what.playing, paused.what.next, paused.bars) = (false, false, vec![0.2; 5]);
        let live = playing("夜に駆ける 🎧", Some(cover()), None);
        let song = playing("Low Tide", Some(cover()), Some(214.0));
        let (edge, float) = (Look::Edge, Look::Floating);
        let over = |b| Some(Hit::Button(b));
        let volume = |percent, muted| Some(Volume { percent, muted });
        let player = |look, playing: Playing, volume| {
            let palette = playing.what.palette;
            let s = Scene { playing: Some(playing), volume, ..empty(LIP) };
            coloured(settle(look, Some(Tab::Music), None, s), palette)
        };
        let timed = |times, end: &str, look| {
            let p = Playing { end: end.into(), ..song.clone() };
            let palette = p.what.palette;
            let laid = Layout { times, ..Layout::default() };
            let s =
                Scene { playing: Some(p), volume: volume(62, false), player: laid, ..empty(LIP) };
            coloured(settle(look, Some(Tab::Music), None, s), palette)
        };
        let compact = |look, playing: Playing| {
            let palette = playing.what.palette;
            coloured(scene(look, false, Some(playing)), palette)
        };
        let bare = {
            let p = playing("Low Tide", Some(cover()), Some(214.0));
            let s = Scene { playing: Some(p), volume: volume(60, false), ..empty(LIP) };
            settle(edge, Some(Tab::Music), None, Scene { extras: Extras::NONE, ..s })
        };
        let tabs = {
            let p = playing("Low Tide", Some(cover()), Some(214.0));
            let s = Scene { playing: Some(p), volume: volume(60, false), ..empty(LIP) };
            settle(edge, Some(Tab::Music), None, Scene { strip: 1.0, ..s })
        };
        let over_next = Scene {
            hover: over(Button::Next),
            pressed: true,
            ..player(edge, song.clone(), volume(62, false))
        };
        let face = |at: f64| {
            let mut t = Timer::minutes(5, 0.0);
            t.ring(at);
            t.face(at)
        };
        let with_timer = |look, open, playing: Option<Playing>| {
            let second = playing.is_some().then(|| Second::Timer(face(48.0)));
            let timer = Some(face(48.0));
            settle(look, open, None, Scene { playing, timer, second, ..empty(LIP) })
        };
        let stopwatch = Scene { timer: Some(Timer::stopwatch(0.0).face(83.0)), ..empty(LIP) };
        let level = |slider, volume, light| {
            let s = Scene { volume, light, ..empty(LIP) };
            settle(edge, None, Some(Notice::Level(slider)), s)
        };
        let ink = Canvas::new(canvas(1.0).screen).unwrap();
        let note = |words: &str, icon| {
            let note = Note { words: words.into(), icon, by: None, from: None };
            let wide = ink.measure_note(&note);
            settle(edge, None, Some(Notice::Note(wide)), Scene { note: Some(note), ..empty(LIP) })
        };
        let by = |s: Scene, name: &str| {
            let by = Mark::named(name).map(Emblem::Mark);
            Scene { note: s.note.map(|n| Note { by, ..n }), ..s }
        };
        let from = |s: Scene, name: &str, mark: Option<&str>| {
            let from = Some(Source { name: name.into(), mark: mark.and_then(Mark::named) });
            let note = s.note.map(|n| Note { from, ..n }).unwrap();
            let wide = ink.measure_note(&note);
            settle(edge, None, Some(Notice::Note(wide)), Scene { note: Some(note), ..empty(LIP) })
        };
        let picture = |w: u32, h: u32| {
            let pixel = |i: u32| {
                let (x, y) = (i % w * 255 / w, i / w * 255 / h);
                [200 - (y / 2) as u8, 120 + (x / 3) as u8, x as u8, 255]
            };
            let pixels = (0..w * h).map(pixel).collect();
            Some(Arc::new(Picture { path: "a.png".into(), width: w, height: h, pixels }))
        };
        let file = |name: &str, picture| File { name: name.into(), picture };
        let files = [
            file("Screenshot 2026-12-24 101500.png", picture(128, 72)),
            file("logo.svg", None),
            file("portrait.jpg", picture(60, 128)),
            file("Invoice.pdf", None),
            file("beach.webp", picture(120, 120)),
        ];
        let shelf = |count: usize, dropping| {
            let shown = files[..count.min(5)].to_vec();
            let shelf = Some(ShelfFace { files: shown, count, dropping, panes: Panes::default() });
            settle(edge, Some(Tab::Shelf), None, Scene { shelf, ..empty(LIP) })
        };
        let peek = |name: &str, about: &str, shows, others| {
            let (name, about) = (name.into(), about.into());
            let peek = Some(PeekFace { name, about, others, shows });
            settle(edge, Some(Tab::Shelf), None, Scene { peek, ..empty(LIP) })
        };
        use crate::win::desk::carry::Shows;
        let near = |w, h| Shows::Picture(picture(w, h).unwrap());
        let tides = "# Harbour\n\nThe lamp turns once every ten seconds, also when there’s \
                     no wind.\n\n- high water is 25 minutes later behind the pier\n    - the \
                     first ship of the day tells by how much\n- low water isn’t\n\n\
                     fn tide(day: Day) -> Hour {\n    moon.height(day) + late\n}\n\n\
                     The tables are for the whole winter.\nThen there are new ones.\nThe end.";
        let tides = Shows::Text(Arc::new(island::desk::shelf::lines(tides.as_bytes()).unwrap()));
        let wordy = "A very long name of a file that nobody would ever type by hand.txt";
        let clock = |typed: Option<&str>, wrong| {
            let typed = typed.map(writes);
            let clock = Some(ClockFace { typed, wrong, presets: vec![1, 5, 10, 25], back: false });
            settle(edge, Some(Tab::Clock), None, Scene { clock, ..empty(LIP) })
        };
        let another = {
            let clock =
                ClockFace { typed: None, wrong: false, presets: vec![1, 5, 10], back: true };
            settle(edge, Some(Tab::Clock), None, Scene { clock: Some(clock), ..empty(LIP) })
        };
        let several = |texts: &[&str], hover| {
            let face = |t: &&str| Timer::read(t, [25, 5], 0.0).unwrap().face(48.0);
            let mut timers: Vec<_> = texts.iter().map(face).collect();
            timers.push(Timer::stopwatch(0.0).face(83.0));
            let timer = Some(timers.remove(0));
            settle(edge, Some(Tab::Clock), None, Scene { timer, timers, hover, ..empty(LIP) })
        };
        let controls = |microphone, awake, light, batteries: &[(&str, u8)]| {
            let batteries = batteries.iter().map(|(n, p)| (n.to_string(), *p)).collect();
            let (outputs, apps) = (Vec::new(), Vec::new());
            let controls = Some(Controls { microphone, awake, outputs, apps, batteries });
            let s = Scene { controls, light, volume: volume(40, false), ..empty(LIP) };
            settle(edge, Some(Tab::Controls), None, s)
        };
        let guide = |step: Step, colours, age| {
            let guide = Some(Guide {
                step,
                dot: step as usize as f32,
                look: edge,
                colours,
                levels: [0.85, 0.33, 0.6],
                switches: [1.0, 1.0, 1.0, 0.0],
                links: [
                    ("Claude Code", "Asks and tells you here", 1.0, true),
                    ("Codex", "Not on this PC", 0.0, false),
                    ("Browsers", "Their songs show up", 1.0, true),
                    ("Terminal", "Try: island run npm test", 0.45, true),
                ]
                .map(|(name, about, on, can)| LinkFace { name, about, on, can }),
                drift: 3.0,
            });
            let s = settle(edge, None, None, Scene { guide, age, ..empty(LIP) });
            coloured(s, song.what.palette)
        };
        let app = |name: &str, percent, muted| AppFace {
            name: name.into(),
            picture: (name != "Discord").then(|| badge().picture),
            volume: Volume { percent, muted },
        };
        let mixer = {
            let some = controls(Some((false, None)), false, Some(70), &[("WH-1000XM5", 80)]);
            let mut c = some.controls.clone().unwrap();
            let long = "Counter-Strike 2, the Game";
            c.apps = vec![
                app("Spotify", 80, false),
                app("Google Chrome", 35, false),
                app("Discord", 60, true),
                app(long, 100, false),
            ];
            settle(edge, Some(Tab::Controls), None, Scene { controls: Some(c), ..some })
        };
        let outputs = |many: usize| {
            let some = controls(Some((false, None)), false, Some(70), &[("WH-1000XM5", 80)]);
            let mut c = some.controls.clone().unwrap();
            c.outputs = [
                ("Headphones", Out::Headphones, true),
                ("Speakers", Out::Speakers, false),
                ("LG ULTRAGEAR+", Out::Screen, false),
            ]
            .map(|(name, kind, on)| (name.to_string(), kind, on))[..many]
                .to_vec();
            c.apps = vec![app("Spotify", 80, false)];
            settle(edge, Some(Tab::Controls), None, Scene { controls: Some(c), ..some })
        };
        let own = Scene {
            own: Some(app("Spotify", 45, false)),
            ..level(Slider::Own, volume(62, false), None)
        };
        // a title in the middle of its way
        let gliding = |open: bool, gone| {
            let mut p = playing(long, Some(cover()), Some(214.0));
            let wide = ink.measure_song(long, "Harbour Lights");
            p.slides = wide.map(|wide| (wide > 180.0).then_some(Slide { wide, gone }));
            if open { player(edge, p, volume(62, false)) } else { compact(edge, p) }
        };
        let bars_as = |open: bool, count: u8| {
            let mut p = song.clone();
            let (few, many) = Bars { count, ..Bars::default() }.counts();
            (p.bars, p.wave) = (spread(&p.wave, few), spread(&p.wave, many));
            let s = if open { player(edge, p, volume(62, false)) } else { compact(edge, p) };
            let below = count > 5;
            Scene { bars: Bars { below, ..s.bars }, ..s }
        };
        let task_face = |title: &str, state, about: &str, mark: Option<Mark>| {
            let mut all = Tasks::staying(60.0);
            let (chat, part) = (!about.is_empty(), about.is_empty().then_some(0.4));
            let (title, about) = (title.into(), about.into());
            let logo = mark.map(Logo::Mark);
            let news = News { id: "x".into(), title, about, chat, part, logo, ..News::default() };
            all.hear(news, 0.0);
            all.turn("x", state, 40.0);
            all.get("x").unwrap().face(83.0)
        };
        let beside = |state, mark: &str| {
            let (mark, about) = (Mark::named(mark), "Running npm test");
            Second::Task(task_face("shop", state, about, mark), mark.map(Emblem::Mark))
        };
        let task = |with_song: bool, mark: Option<Mark>| {
            let face = task_face("cargo build", State::Busy, "", mark);
            let by = mark.map(Emblem::Mark);
            if with_song {
                let (second, playing) = (Some(Second::Task(face, by)), Some(song.clone()));
                return settle(edge, None, None, Scene { playing, second, ..empty(LIP) });
            }
            let s = Scene { task: Some(face), task_by: by, ..empty(LIP) };
            settle(edge, None, None, s)
        };
        let chat = |state, mark: &str, second: Option<Second>| {
            let Second::Task(face, by) = beside(state, mark) else { unreachable!() };
            let s = Scene { task: Some(face), task_by: by, second, ..empty(LIP) };
            let s = settle(edge, None, None, s);
            // the song is only beside it
            Scene { playing: Some(song.clone()), acts: (3, 1.0, 1.0), ..s }
        };
        let sized = |state, mark: &str, answer: &str, steps: usize, hover, offer, large| {
            let Second::Task(task, by) = beside(state, mark) else { unreachable!() };
            let mut t = Doings::default();
            let (model, manner) = ("Opus 4.8".into(), "Edits freely".into());
            let asked = "The cart shows the wrong total when a coupon and free shipping \
                         come together. Find out why, fix it and add a test for that.";
            let runs = (state == State::Done) as u32;
            t.hear("", Detail { asked: asked.into(), model, manner, ..Detail::default() }, 0.0);
            for (i, (kind, words, file)) in [
                (Kind::Read, "Reading cart.ts", ""),
                (Kind::Look, "Looking for applyCoupon", ""),
                (Kind::Change, "Editing cart.ts", "src/cart.ts"),
                (Kind::Change, "Editing cart.test.ts", "tests/cart.test.ts"),
                (Kind::Run, "Run the tests of the cart and show what fails", ""),
                (Kind::Run, "Running a command", ""),
            ]
            .into_iter()
            .enumerate()
            .take(steps)
            {
                let file = Change { path: file.into(), added: 21, removed: 4 };
                let files = Some(file).filter(|f| !f.path.is_empty()).into_iter().collect();
                let d = Detail { step: Some(kind), files, ..Detail::default() };
                t.hear(words, d, 10.0 * i as f64);
            }
            if steps > 5 {
                let d = Detail { failed: true, step: Some(Kind::Run), ..Detail::default() };
                t.hear("Run the tests of the cart and show what fails", d, 48.0);
            }
            if steps > 2 {
                let plan = [
                    "Find out why the total is wrong",
                    "Work it out in one place",
                    "Test a coupon with and without free shipping",
                    "Look at the old orders",
                ];
                let stand = |i| match i {
                    0 | 1 => Far::Done,
                    2 if state != State::Done => Far::Busy,
                    2 => Far::Done,
                    _ => Far::Open,
                };
                let plan = plan.iter().enumerate().map(|(i, p)| (stand(i), p.to_string()));
                let d =
                    Detail { step: Some(Kind::Plan), plan: plan.collect(), ..Detail::default() };
                t.hear("Making a plan", d, 55.0);
            }
            t.hear("", Detail { answer: answer.into(), runs, ..Detail::default() }, 60.0);
            t.offer = offer;
            let turn = t.face(83.0, 62.0, state.is_over(), true, large);
            let lines = canvas(1.0).measure_chat(&turn, large);
            let window = state != State::Failed;
            let pull = Pull { number: 128, url: String::new(), state: "Merged" };
            let known = About {
                title: String::new(),
                branch: "fix-the-coupon".into(),
                pull: window.then_some(pull),
            };
            let size = Chat::of(&turn, lines, window, large, window);
            let scrolled = if lines[1] > size.answer { 1.0 } else { 0.0 };
            let home = window.then(|| "Windows Terminal".to_owned());
            let chat = Some(ChatFace { task, by, home, known, turn, size, lines, scrolled });
            let s = settle(edge, Some(Tab::Going), None, Scene { chat, hover, ..empty(LIP) });
            if large { enlarged(s) } else { s }
        };
        let offered = |state, mark: &str, answer: &str, steps, hover, offer| {
            sized(state, mark, answer, steps, hover, offer, false)
        };
        let turn = |state, mark: &str, answer: &str, steps, hover| {
            offered(state, mark, answer, steps, hover, None)
        };
        let below = |words: &str, answers: &[&str], there| {
            let answers = answers.iter().map(|a| a.to_string()).collect();
            Some(Offer { asks: words.into(), answers, there, ..Offer::default() })
        };
        let done = "Found it: applyCoupon ran before the shipping was taken off, so the coupon \
                    counted twice.\n• The total is now worked out in one place\n• Two tests cover \
                    a coupon with and without free shipping\nAll 48 tests pass. You may want to \
                    look at the old orders as well, because 12 of them could have been charged \
                    too little. Shall I write a script that lists them, or leave that to you?";
        let going = |n: usize, closed: Option<&str>| {
            let row = |what, title: &str, about: &str, text: &str| {
                let (title, about, text) = (title.into(), about.into(), text.into());
                Going { what, title, about, text }
            };
            let of = |state, mark: &str| {
                let what = beside(state, mark);
                let Second::Task(f, _) = &what else { unreachable!() };
                row(what.clone(), &f.title, &f.about, &f.text)
            };
            let mut going = vec![
                row(Second::Song, "Low Tide", "Harbour Lights", ""),
                of(State::Busy, "claude"),
                of(State::Waiting, "chatgpt"),
                row(Second::Timer(face(48.0)), "Tea", "Timer", "4:12"),
            ];
            going.truncate(n);
            let closed = closed.map(Into::into);
            let s = Scene { going, closed, count: 5, strip: 1.0, ..empty(LIP) };
            let hover = over(Button::Going(1));
            let s = settle(edge, Some(Tab::Going), None, Scene { hover, ..s });
            Scene { playing: Some(song.clone()), ..s }
        };
        let turning = |left| {
            let mut s = chat(State::Busy, "claude", None);
            (s.seen[1], s.seen[14]) = (0.6 * left, 1.0 - 0.4 * left);
            Scene { turn: Turn { from: 1.0, left }, moving: true, ..s }
        };
        let claude = Mark::named("claude");
        let command = "git push --force-with-lease origin main && gh release create v1.2.0 \
                       --title \"Island 1.2.0\" --notes-file notes.md dist/Island-Setup.exe";
        let picks = "Want me to push both branches and open a pull request for each?";
        let asks = |answers: &[&str], detail: &str, mark: Option<Mark>| {
            let title = match (detail, mark) {
                ("", _) => "Deploy?",
                (_, None) => "The island had to start again",
                _ if detail.ends_with('?') => "Claude has a question, in island",
                _ => "Claude wants to run, in island",
            };
            let question = Question {
                title: title.into(),
                detail: detail.into(),
                answers: answers.iter().map(|a| a.to_string()).collect(),
                whole: true,
                logo: mark.map(Logo::Mark),
            };
            let lines = canvas(1.0).measure_lines(detail);
            let waiting = if mark.is_some() { 1 } else { 0 };
            let asked = Some(Asked { question, lines, waiting });
            let asked_by = mark.map(Emblem::Mark);
            settle(
                edge,
                None,
                None,
                Scene { asked, asked_by, hover: over(Button::Answer(1)), ..empty(LIP) },
            )
        };
        let dots = Scene { dots: [1.0, 0.0, 1.0], ..empty(LIP) };
        let power = |percent, plugged| {
            let p = Power { percent, plugged };
            note(&p.words(), Icon::Battery(p))
        };
        let now = || {
            let (time, day) = ("14:05".into(), "Fri 25".into());
            Some(Now { time, date: "Friday, December 25, 2026".into(), day })
        };
        let joined = |s: Scene, look| {
            let s = settle(look, None, None, Scene { pair: Pair::Joined, ..s });
            coloured(s, cover().palette())
        };
        // thrown away, that long ago
        let thrown = |s: Scene, ago: f32, force: f32| {
            let mut slime = Slime::default();
            slime.splat(1.0, force);
            for _ in 0..(ago * 200.0) as usize {
                slime.step(0.005);
            }
            Scene { bent: slime.splash(s.pose, SPREAD[0]), ..s }
        };
        let held = |s: Scene, up: f32| {
            let mut slime = Slime::default();
            slime.hold(up);
            (0..200).for_each(|_| slime.step(0.005));
            Scene { bent: slime.splash(s.pose, SPREAD[0]), ..s }
        };
        let shaped = |shape, turned, drawn, paint| {
            let p = Playing { shape, turned, ..song.clone() };
            let s = compact(edge, p.clone());
            let bars = Bars { drawn, paint, ..s.bars };
            let open = Scene { bars, ..player(edge, p, volume(62, false)) };
            (Scene { bars, ..s }, open)
        };
        let loading = |s: Scene, part: f32| Scene { load: (part, 1.0), ..s };
        let waits = |look, playing: Option<Playing>| {
            settle(look, None, None, Scene { playing, second: Some(Second::Restart), ..empty(LIP) })
        };
        let grabbed = |s: Scene, on: f32| Scene { handle: (1.0, on), ..s };
        let bare_tabs = {
            let (playing, volume) = (Some(song.clone()), volume(62, false));
            let s = Scene { playing, volume, bare: true, ..empty(LIP) };
            coloured(settle(edge, Some(Tab::Music), None, s), cover().palette())
        };
        let record = shaped(Shape::Record, 40.0, Drawn::Line, BarPaint::Song);
        let round = shaped(Shape::Round, 0.0, Drawn::Dots, BarPaint::White);
        let lyrics = Lyrics::sample();
        let verse = |time: f64, how| {
            let set = Settings { sung: how, ..Settings::default() };
            Voices::at(&Heard::new(&lyrics, &set), time, &set, true)
        };
        let placed = |time: f64, how, corner, foot, hand| {
            let words = verse(time, how);
            let (playing, volume) = (Some(song.clone()), volume(62, false));
            let layout = Layout { corner, foot, hand, ..Layout::default() };
            let s = Scene { playing, volume, words, player: layout, ..empty(LIP) };
            coloured(settle(edge, Some(Tab::Music), None, s), cover().palette())
        };
        let sung = |time: f64, how| placed(time, how, Spot::Bars, Spot::Words, Hand::Left);
        let pill = |things, wide: f32, time: f64, how| {
            let (words, small) = (verse(time, how), Small { things, wide, ..Small::default() });
            let s = Scene { playing: Some(song.clone()), words, small, ..empty(LIP) };
            settle(edge, None, None, s)
        };
        let called = |time: f64, wide: f32, censor| {
            let things = [Thing::Cover, Thing::Words, Thing::Bars];
            let adlibs = Adlibs::Apart;
            let set = Settings { small: things, adlibs, censor, ..Settings::default() };
            let words = Voices::at(&Heard::new(&lyrics, &set), time, &set, true);
            let small = Small::new(&Settings { wide, ..set }, true, words.open);
            let s = Scene { playing: Some(song.clone()), words, small, ..empty(LIP) };
            settle(edge, None, None, s)
        };
        // sung right away, with its name beside it
        let named = |name: &str, gone: f32| {
            let wide = ink.measure_song(name, "")[0];
            let (words, things) =
                (verse(12.2, Sung::Word), [Thing::Cover, Thing::Words, Thing::Bars]);
            let small = Small { things, wide: 300.0, ..Small::default() };
            let second = Some(Second::Name(name.into(), wide, gone));
            let s = Scene { playing: Some(song.clone()), words, small, second, ..empty(LIP) };
            coloured(settle(edge, None, None, s), cover().palette())
        };
        let (cover_, title, words) = (Thing::Cover, Thing::Title, Thing::Words);
        let (bars_, time) = (Thing::Bars, Thing::Time);
        let ringed = |s: Scene, b: Button| Scene { ring: place(s.view, b), hover: over(b), ..s };
        let page = |sheet: Known, from: f32, hover: Option<Button>| {
            let mut lists = [0; 3];
            lists.iter_mut().zip(&sheet.lists).for_each(|(n, (_, l))| *n = l.len());
            let size = places::Stats {
                kind: sheet.kind,
                found: true,
                by: sheet.by.is_some(),
                streams: true,
                facts: sheet.facts.len(),
                lists,
                words: ink.measure_words(&sheet.words),
                sources: sheet.sources.len(),
                from,
            };
            let size = places::Stats { from: from.min(size.most()), ..size };
            let c = cover();
            let (_, pixels) = c.shrunk(c.side);
            let side = c.side as u32;
            let picture =
                Arc::new(Picture { path: Default::default(), width: side, height: side, pixels });
            let (looks, soft) = (false, Some(Arc::new(picture.soft())));
            let faded = Some(Arc::new(picture.faded()));
            let icons = sheet.entries().map(|e| (e.picture.clone(), picture.clone()));
            let icons = icons.filter(|(at, _)| !at.is_empty()).collect();
            let sheet = Some(Arc::new(sheet));
            let face = StatsFace { size, sheet, picture: Some(picture), soft, faded, icons, looks };
            let hover = hover.map(Hit::Button);
            Scene { stats: Some(face), hover, ..empty(LIP) }
        };
        let stats = |look, sheet: Known, from: f32, hover| {
            settle(look, Some(Tab::Music), None, page(sheet, from, hover))
        };
        let about = |look, kind, from| {
            coloured(stats(look, Known::sample(kind), from, None), cover().palette())
        };
        let artist = |look, from, big| {
            let s = about(look, Sort::Artist, from);
            if big { enlarged(s) } else { s }
        };
        let looks = |looks| {
            let size = places::Stats::default();
            let face = StatsFace {
                size,
                sheet: None,
                picture: None,
                soft: None,
                faded: None,
                icons: vec![],
                looks,
            };
            settle(edge, Some(Tab::Music), None, Scene { stats: Some(face), ..empty(LIP) })
        };
        let by_stats =
            Scene { hover: over(Button::Stats), ..player(edge, song.clone(), volume(62, false)) };
        let hearted = |heart, b| Scene {
            heart,
            hover: over(b),
            ..player(edge, song.clone(), volume(62, false))
        };
        let sky = || Some(SkyFace { code: 2, day: false, warm: "14°".into() });
        let weather = |knows, soon| {
            let forecast = Forecast { soon, ..Forecast::sample() };
            let face = WeatherFace {
                size: places::Weather { others: true, outside: true, knows },
                name: if knows == Knows::Nowhere {
                    "Windows doesn’t say where you are".to_owned()
                } else {
                    "Porto".into()
                },
                hours: forecast.hours.iter().map(|h| crate::win::day::now::hour(h.hour)).collect(),
                days: ["Today", "Sat", "Sun", "Mon", "Tue"].map(String::from).to_vec(),
                sun: "06:02 – 21:09".into(),
                forecast: (knows == Knows::Weather).then_some(forecast),
                fahrenheit: false,
            };
            Tab::with(|t| t.is_usual() || t == Tab::Weather);
            let hover = over(Button::Turn(true));
            let scene = Scene { weather: Some(face), hover, ..empty(LIP) };
            let scene = settle(edge, Some(Tab::Weather), None, scene);
            Tab::with(Tab::is_usual);
            scene
        };
        let some = |i: usize| {
            let t = i as f32 / 5.0;
            Some((0.3 + 0.16 * t.sin() + 0.12 * (t * 3.1).sin() + 0.05 * (t * 7.7).cos()).max(0.02))
        };
        let moments = |f: fn(usize) -> Option<f32>| std::array::from_fn(f);
        let monitor = |style, large, cores: usize, hover: Option<Button>| {
            let mut past = Past::default();
            for i in 0..LOOKS {
                // nobody looked for a while
                if (8..13).contains(&i) {
                    continue;
                }
                let v = some(i).unwrap_or_default();
                let load = Load {
                    cpu: Some((v * 100.0) as u8),
                    memory: Some(58 + (v * 10.0) as u8),
                    net: Some(((v * v * 9e6) as u64, (v * 4e5) as u64)),
                    ram: None,
                };
                past.add(10.0 + 2.0 * i as f64, load);
            }
            let app = |name: &str, cpu, memory: u64| App {
                name: name.into(),
                cpu: Some(cpu),
                memory: memory << 20,
            };
            let close = Close {
                cores: (0..cores)
                    .map(|i| (some(i * 3).unwrap_or_default() * 160.0) as u8)
                    .collect(),
                apps: vec![
                    app("chrome", 12.4, 2210),
                    app("Code", 6.1, 1480),
                    app("Spotify", 1.8, 390),
                    app("dwm", 1.2, 160),
                    app("explorer", 0.6, 210),
                    app("a program with a very long name", 0.4, 95),
                    app("Memory Compression", 0.1, 820),
                    app("SearchIndexer", 0.0, 64),
                    app("svchost", 0.0, 1130),
                    app("island", 0.0, 48),
                ],
                disk: Some((612 << 30, 931 << 30)),
                on: 4560,
            };
            let load = Load {
                cpu: Some(23),
                memory: Some(61),
                net: Some((1_240_000, 81_000)),
                ram: Some((9800 << 20, 16_200 << 20)),
            };
            let size = Monitor { style, large };
            let busy = Some(BusyFace { size, load, past, close });
            let hover = hover.map(Hit::Button);
            let s = settle(edge, Some(Tab::Busy), None, Scene { busy, hover, ..empty(LIP) });
            if large { enlarged(s) } else { s }
        };
        let many = |tab, strip| {
            Tab::with(|_| true);
            let s = Scene { playing: Some(song.clone()), strip, ..empty(LIP) };
            let s = settle(edge, Some(tab), None, s);
            Tab::with(Tab::is_usual);
            s
        };
        let slip_lines = [
            "Disk|91 %|91",
            "Memory|3.1 of 8 GB|39",
            "Visitors|1,204 today",
            "Last backup|last night at 3",
        ];
        let slip_lines = slip_lines.map(|l| island::program::slips::Line::read(l).unwrap());
        let mut slips = island::program::slips::Slips::default();
        slips.hear(
            island::program::slips::Slip { lines: slip_lines.to_vec(), ..Default::default() },
            0,
        );
        let slip = |lines: usize, others, hover| {
            Tab::with(|t| t.is_usual() || t == Tab::Yours);
            let face = SlipFace {
                size: places::Slip { lines, others, link: others },
                by: Mark::named("docker").map(Emblem::Mark).filter(|_| others),
                title: "Server".into(),
                about: "5 min ago".into(),
                lines: slip_lines.iter().take(lines).cloned().collect(),
            };
            let s = Scene { slip: Some(face), hover: over(hover), ..empty(LIP) };
            let s = settle(edge, Some(Tab::Yours), None, s);
            Tab::with(Tab::is_usual);
            s
        };
        let arranged = |cards: &[Tile],
                        lifted: Option<(usize, f32, f32)>,
                        timer: Option<island::day::timer::Face>,
                        hover| {
            let sky = weather(Knows::Weather, None).weather;
            let has = |card| cards.iter().any(|t| t.card == card);
            let all = Cards::new(cards, |_| false, has(Card::Song) && !has(Card::Timer));
            let moved = |i| match lifted {
                Some((n, x, y)) if n == i => {
                    let a = all.place(i);
                    Area::new(a.left + x, a.top + y, a.right + x, a.bottom + y)
                }
                _ => all.place(i),
            };
            let face = HomeFace {
                cards: all,
                at: all.all().map(|(i, _)| moved(i)).collect(),
                lifted: lifted.map(|l| l.0),
                weather: sky,
                going: (3, "Fix the login".into(), "Claude Code is working".to_owned()),
                files: (2, "Holiday photo.png".into()),
                yours: slips.short(3),
                title: "Server".into(),
                batteries: vec![("This PC".to_owned(), 82), ("Headphones".into(), 15)],
                clocks: [
                    ("Tokyo", "04:12", "Tomorrow", false),
                    ("Porto", "19:12", "", false),
                    ("New York City", "14:12", "", true),
                ]
                .map(|(name, time, day, light)| TownFace {
                    name: name.into(),
                    time: time.into(),
                    day,
                    light,
                })[..if has(Card::Shelf) { 1 } else { 3 }]
                    .to_vec(),
                timer,
                load: Load {
                    cpu: Some(23),
                    memory: Some(92),
                    net: Some((1_240_000, 81_000)),
                    ..Load::default()
                },
                more: [
                    ("Standup".into(), "in 12 min".to_owned()),
                    ("Water the plants".into(), "3 notes".to_owned()),
                    ("Nora Field".into(), "6 h 40 min this week".to_owned()),
                ],
            };
            let playing = Some(song.clone());
            let s = Scene { home: Some(face), now: now(), playing, hover, ..empty(LIP) };
            settle(edge, Some(Tab::Home), None, s)
        };
        let home = |cards: &[Card], timer: Option<island::day::timer::Face>, hover| {
            let cards: Vec<_> = cards.iter().copied().map(Tile::of).collect();
            arranged(&cards, None, timer, hover)
        };
        let wide = |card| Tile { card, wide: true };
        let pinned = |look, playing: Option<Playing>, left, right| {
            let (second, left) = (Some(Second::Always(right)), Some(Second::Always(left)));
            settle(look, None, None, Scene { playing, second, left, ..empty(LIP) })
        };
        let warm = || SkyFace { code: 2, day: true, warm: "12°".into() };
        let hour = || Pinned::Time("14:05".into());
        // the big player at some time of a song
        let large = |look, time: f64, size: f32, how: fn(&mut LargeFace)| {
            let line = |at: f64, words: &str| {
                let words = words.to_owned();
                let long = words.chars().count();
                let mut beats = Vec::new();
                let mut from = 0;
                for w in words.split(' ') {
                    let to = from + w.chars().count();
                    let start = at + 3.0 * from as f64 / long as f64;
                    let end = at + 3.0 * to as f64 / long as f64;
                    beats.push(Beat { from, to, start, end });
                    from = to + 1;
                }
                Line { at, words, beats }
            };
            let lines = vec![
                line(0.5, "The harbour lights go on one by one"),
                line(4.0, "Nobody’s counting them but me (me)"),
                line(8.0, "Salt on the window, a radio playing somebody else’s summer"),
                line(12.5, "And the tide comes in (low tide) and the tide goes out (oh)"),
                line(16.5, "Slow as a letter"),
                Line { at: 20.0, ..Line::default() },
                line(24.0, "I kept your number in a coat I never wear"),
                line(28.0, "One of these days it’s going to rain"),
            ];
            let set = Settings::default();
            let heard = Heard::new(&Lyrics { lines, echoes: Vec::new() }, &set);
            let verses = canvas(1.0).verses(&heard.large, size);
            let m = heard.large.words.moment(time);
            let calls = m.line().map(|i| (i, verses.called(i, time)));
            let mut face = LargeFace {
                layout: Layout::of(Some(214.0), true, &set, true),
                verses: Some(Arc::new(verses)),
                why: "Nobody wrote down the lyrics of this one",
                at: m.at,
                now: m.line(),
                sung: m.sung,
                calls: calls.into_iter().collect(),
                looks: 0.0,
                browses: false,
                over: None,
                then: None,
            };
            how(&mut face);
            let playing = Some(song.clone());
            let volume = Some(Volume { percent: 60, muted: false });
            let s = Scene { playing, volume, large: Some(face), ..empty(LIP) };
            coloured(settle(look, Some(Tab::Music), None, s), cover().palette())
        };
        let big_heart = |heart, b| Scene {
            heart,
            hover: over(b),
            ..large(edge, 5.0, 1.0, |f| f.layout.heart = true)
        };
        let next = |look, title: &str, own: bool| {
            // a picture with other colours
            let side = 60;
            let pixel = |i: usize| match (i % side, i / side) {
                (x, y) if (x as f32 - 40.0).hypot(y as f32 - 20.0) < 14.0 => [90, 220, 250, 255],
                (_, y) if y > 38 => [150, 40, 190, 255],
                (x, _) => [210, 60 + x as u8, 40, 255],
            };
            let pixels: Vec<_> = (0..side * side).map(pixel).collect();
            let print = Cover::new(side, side, &pixels, false).map(Arc::new).filter(|_| own);
            let palette = print.as_ref().map_or(shades([0.4, 0.6, 1.0]), |c| c.palette());
            let artist = "Night Bus".into();
            let c = crate::win::music::next::Coming {
                title: title.into(),
                artist,
                cover: print,
                palette,
            };
            let wide = canvas(1.0).measure_song(title, "")[0];
            let second = Some(Second::Next(c, wide));
            let s = Scene { playing: Some(song.clone()), second, ..empty(LIP) };
            coloured(settle(look, None, None, s), cover().palette())
        };
        let board = |pane: Pane, typed: Option<&str>, hover| {
            let row = |icon, title: &str, about: &str| {
                let (title, about) = (title.into(), about.into());
                RowFace { icon, title, about, ..RowFace::default() }
            };
            let rank = |i, name: &str, about: &str, text: &str| RowFace {
                text: text.into(),
                ..row(RowIcon::Rank(i), name, about)
            };
            let end = |end, r| RowFace { end, ..r };
            let size_of = |bytes: f64| island::desk::loads::sized(bytes as u64);
            let (rows, ends): (Vec<_>, Vec<_>) = match pane {
                Pane::Notes => vec![
                    (
                        RowFace {
                            text: "18:00".into(),
                            soon: true,
                            ..end("In 10 min", row(RowIcon::Tick(false), "Call Sam", ""))
                        },
                        End::Word,
                    ),
                    (
                        RowFace {
                            text: "Tomorrow, 09:30".into(),
                            ..row(RowIcon::Tick(false), "Water the plants in the kitchen", "")
                        },
                        End::Nothing,
                    ),
                    (
                        row(RowIcon::Tick(true), "Send Nora the photos of last weekend", ""),
                        End::Nothing,
                    ),
                    (
                        row(
                            RowIcon::Tick(false),
                            "Ask about the invoice from the company that fixed the roof in autumn",
                            "",
                        ),
                        End::Nothing,
                    ),
                ],
                Pane::Copied => vec![
                    RowFace {
                        pinned: true,
                        ..row(RowIcon::Photo(picture(128, 72)), "Picture", "1920 × 1080")
                    },
                    row(RowIcon::Link, "github.com", "https://github.com/Bluejutzu/island"),
                    row(RowIcon::Swatch([255, 138, 101]), "#FF8A65", "Colour"),
                    row(
                        RowIcon::Words,
                        "The harbour lights go on one by one, and nobody is counting",
                        "61 characters",
                    ),
                ]
                .into_iter()
                .map(|r| (r, End::Two))
                .collect(),
                Pane::Loads => vec![
                    (
                        end(
                            "Hide browser",
                            row(
                                RowIcon::Ring(0.4),
                                "ubuntu-24.04-desktop-amd64.iso",
                                &format!("{}, {}/s", size_of(1.2e9), size_of(34e6)),
                            ),
                        ),
                        End::Word,
                    ),
                    (
                        end(
                            "add",
                            row(
                                RowIcon::Photo(picture(128, 72)),
                                "beach.png",
                                &format!("{}, {}, example.com", size_of(2.4e6), "3 min ago"),
                            ),
                        ),
                        End::Sign,
                    ),
                    (
                        end("done", row(RowIcon::Photo(None), "Invoice.pdf", "180 KB, yesterday")),
                        End::Sign,
                    ),
                ],
                Pane::Missed => vec![
                    ("Chat", "Sam", "Lunch at one? I can bring the plans for the shed", "14:32"),
                    ("", "Nora Field", "Look at this", "14:05"),
                    ("Mail", "Your parcel is on its way", "It should be there tomorrow", "13:10"),
                    ("Backup", "Backup is done", "Backup", "Mon 28"),
                ]
                .into_iter()
                .map(|(app, title, about, text)| {
                    let text = text.into();
                    (
                        RowFace { text, ..row(RowIcon::App(None, app.into()), title, about) },
                        End::Two,
                    )
                })
                .collect(),
                Pane::Songs => vec![
                    (rank(1, "Harbour Lights", "Nora Field, 14 times", "52 min"), End::Nothing),
                    (rank(2, "Paper Planes", "Night Bus, 9 times", "31 min"), End::Nothing),
                    (
                        rank(
                            3,
                            "A Title That Goes On and On and On and On and On",
                            "Somebody, twice",
                            "9 min",
                        ),
                        End::Nothing,
                    ),
                    (rank(4, "Slow Letter", "Nora Field, once", "4 min"), End::Nothing),
                ],
                _ => Vec::new(),
            }
            .into_iter()
            .unzip();
            let all = |list: &[Pane]| list.iter().fold(Panes::default(), |a, p| a.with(*p, true));
            let panes = match pane {
                Pane::Songs | Pane::Artists => all(&Pane::WEEK),
                Pane::Missed => Panes::going(),
                _ => all(&Pane::SHELF),
            };
            let mut five = [End::Nothing; 5];
            five.iter_mut().zip(&ends).for_each(|(a, b): (_, &End)| *a = *b);
            let head = match pane {
                Pane::Songs | Pane::Artists => "6 h 40 min in 7 days",
                _ => "",
            };
            let face = BoardFace {
                board: Board { pane, panes, rows: rows.len(), ends: five, records: false },
                rows,
                typed: typed.map(writes),
                comes: match typed {
                    Some(t) if t.contains("at 9") => "Tomorrow, 09:00",
                    Some(t) if t.contains("tickets") => "There are too many notes",
                    _ => "",
                }
                .into(),
                head: head.into(),
                empty: ["Nothing counted yet", "A song counts once it played for half a minute"],
                hears: None,
            };
            Tab::with(|t| t.is_usual() || t == Tab::Weather);
            let s = settle(
                edge,
                Some(pane.tab()),
                None,
                Scene { board: Some(face), hover, ..empty(LIP) },
            );
            Tab::with(Tab::is_usual);
            s
        };
        // the icon of a repository, or someone's picture
        let likeness = |r: u8, g: u8, b: u8| {
            let pixel = |i: usize| {
                let (x, y) = ((i % 64) as f32 - 31.5, (i / 64) as f32 - 31.5);
                let light =
                    if x.hypot(y + 8.0) < 12.0 || x.hypot(y - 30.0) < 20.0 { 70 } else { 0 };
                [b, g, r, 255 - light].map(|c| c.saturating_add(light))
            };
            let pixels = (0..64 * 64).map(pixel).collect();
            Emblem::Picture(Arc::new(Picture {
                path: Default::default(),
                width: 64,
                height: 64,
                pixels,
            }))
        };
        let people = [(230, 120, 90), (90, 150, 220), (120, 180, 110)];
        let people = people.map(|(r, g, b)| likeness(r, g, b));
        let hub = |large: bool, only: Option<usize>, repos: usize, rows: usize, hover| {
            let icons = [(150, 90, 220), (40, 160, 150), (220, 150, 50)];
            let names = ["harbour", "lighthouse", "tide-tables"];
            let run = [Run::Busy, Run::Failed, Run::Passed, Run::None];
            let titles = [
                "Show the tide on the way to the harbour, also when there’s no wind",
                "Lamp turns the other way",
                "Better maps",
                "add the winter hours",
            ];
            let about = [
                "harbour #128 · Asks you to review",
                "lighthouse #41 · Checks failed",
                "harbour #126 · Can be merged",
                "tide-tables main · Pushed",
            ];
            let row = |i: usize| HubRow {
                what: if i % 4 == 3 { What::Commit } else { What::Pull(None, false) },
                by: (i != 3).then(|| people[i % 3].clone()),
                name: ["sam", "mira", "sam", "ola"][i % 4].into(),
                title: titles[i % 4].into(),
                about: about[i % 4].into(),
                yours: i < 2,
                run: run[i % 4],
                part: 0.6,
                count: ["6/10", "12 min", "3 h", "2 d"][i % 4].into(),
                lines: (large && i % 4 != 3).then_some((1240, 87)),
                people: people[..i % 3].to_vec(),
            };
            let branch = |i: usize| HubBranch {
                by: Some(people[i % 3].clone()),
                person: ["sam", "mira", "ola"][i % 3].into(),
                name: ["main", "winter-hours", "the-other-lamp-turns"][i % 3].into(),
                words: ["better maps", "add the winter hours", "turn it once"][i % 3].into(),
                run: run[(i + 2) % 4],
                when: ["12 min", "3 h", "2 d"][i % 3].into(),
            };
            let size = places::Hub {
                rows,
                repos,
                large,
                branches: if large && repos > 0 { 4 } else { 0 },
                version: large && repos > 0,
            };
            let icon = |i: usize| {
                let (r, g, b) = icons[i];
                (i != 2).then(|| likeness(r, g, b))
            };
            let face = HubFace {
                size,
                repos: (0..repos)
                    .map(|i| (icon(i), names[i].into(), only.map(|o| o == i)))
                    .collect(),
                head: if rows > 0 { "2 need you" } else { "Nothing waits for you" }.into(),
                rows: (0..rows).map(row).collect(),
                side: (large && repos > 0).then(|| HubSide {
                    icon: icon(0),
                    name: "harbour".into(),
                    whose: "quay".into(),
                    version: Some("v2.4.0".into()),
                    branches: (0..4).map(branch).collect(),
                    counts: [7, 23, 18400],
                }),
                empty: match repos {
                    0 => ["No repositories yet", "Choose the ones you want to hear of"],
                    _ => ["All quiet", "Pull requests and pushes show up here"],
                },
            };
            Tab::with(|t| t.is_usual() || t == Tab::Hub);
            let hover = over(hover);
            let s = Scene { hub: Some(face), hover, ..empty(LIP) };
            let s = settle(edge, Some(Tab::Hub), None, s);
            let s = if large { enlarged(s) } else { s };
            Tab::with(Tab::is_usual);
            s
        };
        // what people wrote about it
        let talked = |a: Area| {
            let who = |i: usize, does: &str| Block {
                by: Person { name: ["sam", "mira"][i].into(), ..Person::default() },
                ..Block::ours(post::Shape::Who, does)
            };
            let fact = |run, words: &str| Block::ours(post::Shape::Fact(run), words);
            let rule = || Block::new(post::Shape::Rule, "");
            let title = "Show the tide on the way to the harbour, also when there’s no wind";
            let ways = Block::new(post::Shape::Fact(Run::None), "winter-hours → main");
            let mut all = vec![
                Block::new(post::Shape::Title, title),
                who(0, "opened it"),
                Block { mark: "branch".into(), ..ways },
                fact(Run::Failed, "1 of 11 checks failed"),
                fact(Run::Busy, "Waits for a review"),
                rule(),
            ];
            all.extend(post::read(
                "Nobody knew **when to leave**. Now `tide()` says it.\n\n## What’s new\n- The hour \
                 of the *highest* water, a little later behind the pier\n- [x] Works without wind\n\
                 \n```\nharbour.tide(day)\n```",
            ));
            all.extend([rule(), who(1, "wants changes")]);
            all.extend(post::read("> Works without wind\n\nWhat about fog?"));
            let (canvas, wide) = (canvas(1.0), a.right - a.left);
            let (mut top, mut blocks) = (0.0, Vec::<BlockFace>::new());
            for block in all {
                top += blocks.last().map_or(0.0, |b| block.shape.below(b.block.shape));
                let high = canvas.measure_block(&block, wide);
                let is = |name: &str| block.by.name == name;
                let by = is("sam").then(|| people[0].clone());
                let by = by.or(is("mira").then(|| people[1].clone()));
                blocks.push(BlockFace { block, top, high, by, when: "3 h".into() });
                top += high;
            }
            blocks.retain(|b| b.top < a.bottom - a.top);
            TalkFace { blocks, at: Some((0.0, 0.8)) }
        };
        // what someone went into from there
        let patch = "@@ -118,9 +118,14 @@ impl Harbour {\n     /// When the water is highest.\n     \
                     pub fn tide(&self, day: Day) -> Hour {\n-        let hour = self.moon.rise();\n\
                     +        let hour = self.moon.height(day);\n+        // it's later behind the \
                     pier, and nobody knows by how much until the first ship of the day is in\n\
                     +        let late = 25;\n         let name = \"high water\";\n-        \
                     self.say(name, hour)\n+        self.say(name, hour + late)\n     }\n \n\
                     @@ -204,4 +209,3 @@\n     #[test]\n-    #[ignore]\n     fn rises() {\n         \
                     assert_eq!(tide(3), 0x1f);\n     }\n";
        let file = |name: &str, fate, lines, patch: &str| diff::File {
            name: name.into(),
            fate,
            lines,
            patch: patch.into(),
            ..diff::File::default()
        };
        let files = [
            file("src/harbour/tide.rs", Fate::Changed, (5, 3), patch),
            file("src/harbour/pier.rs", Fate::Added, (140, 0), ""),
            file("src/lamp.rs", Fate::Removed, (0, 1204), ""),
            file("assets/pictures/lighthouse-at-night-from-the-sea.png", Fate::Added, (0, 0), ""),
            file("docs/how-to-read-the-tables.md", Fate::Renamed, (2, 2), ""),
            file("README.md", Fate::Changed, (1, 1), ""),
        ];
        let within = |inner: Inner, large: bool, dye: Dye, beside: Beside, panel: Panel, hover| {
            let places = canvas(1.0);
            let leaves = diff::tree(&files);
            let person = panel != Panel::Open;
            let mut size = Inside { inner, large, person, panel, ..Inside::default() };
            let (rows, digits) = (files[0].open(), diff::digits(&files[0].open()));
            let wide = size.sheet().map_or(400.0, |a| a.right - a.left);
            let cuts = diff::cuts(&rows, places.places(wide, digits, beside));
            size.rows = match inner {
                Inner::Commits => Inside::most(inner, large),
                Inner::Files => leaves.len().min(Inside::most(inner, large)),
                Inner::Words | Inner::Steps => Inside::most(inner, large),
                Inner::Code => cuts.len().min(Inside::most(inner, large)),
                _ => 0,
            };
            size.checks = matches!(inner, Inner::Files | Inner::Code | Inner::Words);
            let folders = leaves.iter().take(size.rows).enumerate();
            let folders = folders.filter(|(_, l)| inner == Inner::Files && l.file.is_none());
            size.folders = folders.fold(0, |all, (i, _)| all | 1 << i);
            size.faces = if inner == Inner::Commits { u32::MAX } else { 0 };
            let words = [
                "Show the tide on the way to the harbour, also when there’s no wind",
                "better maps",
                "turn the lamp once",
            ];
            let commit = |i: usize| CommitFace {
                by: Some(people[i % 3].clone()),
                name: ["sam", "mira", "ola"][i % 3].into(),
                words: words[i % 3].into(),
                about: ["41f8a02 · sam", "b7d90c1 · mira", "09ce5f3 · ola"][i % 3].into(),
                when: ["now", "12 min", "3 h", "2 d"][i % 4].into(),
                run: [Run::Busy, Run::Passed, Run::Failed, Run::None][i % 4],
                foot: if i % 3 == 1 { "#126".into() } else { String::new() },
                pull: i % 3 == 1,
                ..CommitFace::default()
            };
            let leaf = |l: &diff::Leaf| {
                let f = l.file.map(|i| &files[i]);
                LeafFace {
                    deep: l.deep,
                    name: l.name.clone(),
                    fate: f.map(|f| f.fate),
                    lines: f.map_or((0, 0), |f| f.lines),
                    on: size.both() && l.file == Some(0),
                }
            };
            let sheet = size.lines().map(|(_, fits)| CodeFace {
                name: "tide.rs".into(),
                folders: "src/harbour".into(),
                lines: (5, 3),
                rows: cuts.iter().take(fits + 1).map(|c| CodeRow::of(&rows, c, true)).collect(),
                gone: 0.0,
                digits,
                at: (inner == Inner::Code).then_some((0.0, 0.7)),
                empty: "",
            });
            let person = (inner == Inner::Person).then(|| PersonFace {
                login: "mira".into(),
                about: "Keeps the lamp of the lighthouse, writes tables of the tides and \
                        sometimes goes out to sea with whoever is around."
                    .into(),
                counts: [42, 1830],
                since: "2019".into(),
            });
            let face = InsideFace {
                size,
                by: (inner != Inner::Waits).then(|| people[1].clone()),
                name: "mira".into(),
                title: match inner {
                    Inner::Person => "Mira of the Lamp",
                    Inner::Commits => "winter-hours",
                    _ => words[0],
                }
                .into(),
                what: match inner {
                    Inner::Person => What::Nothing,
                    Inner::Commits => What::Branch,
                    Inner::Words => What::Pull(Some(Stand::Open), false),
                    _ => What::Commit,
                },
                label: match inner {
                    Inner::Commits => "Branch".into(),
                    Inner::Words => "Open pull request #128".to_owned(),
                    _ if panel == Panel::None => "Commit b7d90c1".to_owned(),
                    _ => "Commit b7d90c1 in #128".to_owned(),
                },
                about: match inner {
                    Inner::Code if !large => "tide.rs",
                    Inner::Commits => "Latest commits · harbour",
                    Inner::Words => "Description",
                    _ => "mira · 12 min · 6 files · harbour",
                }
                .into(),
                lines: if matches!(inner, Inner::Files | Inner::Code) {
                    (148, 1210)
                } else {
                    (0, 0)
                },
                checks: Run::Failed,
                rows: match inner {
                    Inner::Commits => (0..size.rows).map(commit).collect(),
                    _ => Vec::new(),
                },
                leaves: match inner {
                    Inner::Files => leaves.iter().take(size.rows).map(leaf).collect(),
                    _ => Vec::new(),
                },
                at: (inner == Inner::Commits).then_some((0.2, 0.5)),
                pull: (What::Pull(Some(Stand::Open), false), "Open pull request #128".to_owned()),
                fold: (panel == Panel::Folded) as u8 as f32,
                talk: size.talk().map(talked),
                sheet,
                person,
                dye,
                beside,
                empty: ["Nothing came back", "It may be too large, or there’s no internet"],
                ..InsideFace::default()
            };
            Tab::with(|t| t.is_usual() || t == Tab::Hub);
            let s = Scene { inside: Some(face), hover: over(hover), ..empty(LIP) };
            let s = settle(edge, Some(Tab::Hub), None, s);
            let s = if large { enlarged(s) } else { s };
            Tab::with(Tab::is_usual);
            s
        };
        let inside = |inner, large, dye, beside, hover| {
            within(inner, large, dye, beside, Panel::None, hover)
        };
        let changes = |inner, large, hover| inside(inner, large, Dye::Pierre, Beside::Bars, hover);
        // a pull request, with what was said about it on the right if there's room
        let pull = |inner, large, panel, hover| {
            within(inner, large, Dye::Pierre, Beside::Bars, panel, hover)
        };
        let history = |large: bool, panel: Panel, hover| {
            let mut s = pull(Inner::Commits, large, panel, hover);
            let f = s.inside.as_mut().unwrap();
            let own = |what, words: &str, about: &str, lines| CommitFace {
                what,
                words: words.to_owned(),
                about: about.into(),
                lines,
                ..CommitFace::default()
            };
            let mut rows = vec![own(What::Changes, "All changes", "6 files", (148, 1210))];
            if !large {
                rows.insert(0, own(What::Words, "Description", "2 comments", (0, 0)));
            }
            rows.append(&mut f.rows);
            rows.truncate(f.size.rows);
            rows.iter_mut().for_each(|r| r.foot.clear());
            (f.rows, f.lines, f.size.checks) = (rows, (0, 0), true);
            (f.what, f.label, f.about) = (f.pull.0, f.pull.1.clone(), "harbour".into());
            f.title = "Show the tide on the way to the harbour".into();
            if panel == Panel::Open {
                (f.what, f.title) = (What::Nothing, "What changed".to_owned());
                f.about = "4 commits · 6 files".into();
            }
            s
        };
        let acts = |large: bool, hover| {
            let mut s = changes(Inner::Commits, large, hover);
            let f = s.inside.as_mut().unwrap();
            f.size.person = false;
            for (i, r) in f.rows.iter_mut().enumerate() {
                r.what = What::Actions;
                r.about = ["Build · winter-hours", "Release · main", "Build · lamp"][i % 3].into();
                r.foot = ["", "2:17 min", "48 s", "9:03 min"][i % 4].into();
                r.pull = false;
            }
            (f.what, f.title, f.about) = (What::Nothing, "Actions".to_owned(), "harbour".into());
            s
        };
        let steps = |large: bool, panel, hover| {
            let mut s = pull(Inner::Steps, large, panel, hover);
            let f = s.inside.as_mut().unwrap();
            let step = |name: &str, run, when: &str, open| StepFace {
                name: name.into(),
                run,
                when: when.into(),
                idle: run == Run::None,
                open,
            };
            let all = [
                step("tests", Run::Failed, "4:12 min", Some(true)),
                step("Set up job", Run::Passed, "2 s", None),
                step("Run actions/checkout@v4", Run::Passed, "5 s", None),
                step("cargo test --profile checks", Run::Failed, "3:58 min", None),
                step("Upload pictures", Run::None, "Skipped", None),
                step("installer", Run::Busy, "", Some(false)),
                step("store", Run::Passed, "2:17 min", Some(false)),
                step("site", Run::Passed, "48 s", Some(false)),
            ];
            f.size.rows = all.len().min(f.size.rows);
            (f.steps, f.size.folders, f.size.person) = (all.to_vec(), 0b11110, false);
            (f.what, f.label) = (What::Actions, "Run #166 of Actions".to_owned());
            (f.title, f.about) = ("Better maps".into(), "Build · main · 4:12 min · 12 min".into());
            s
        };
        let to_do = |mut s: Scene, all: &[(&'static str, Stage)]| {
            let f = s.inside.as_mut().unwrap();
            (f.size.acts, f.acts) = (all.len(), all.to_vec());
            let most = Inside::most(f.size.inner, f.size.large);
            f.size.rows = f.size.rows.min(most - Inside::less(f.size.inner, f.size.large));
            f.rows.truncate(f.size.rows);
            f.steps.truncate(f.size.rows);
            let large = f.size.large;
            let s = settle(edge, Some(Tab::Hub), None, s);
            if large { enlarged(s) } else { s }
        };
        let both = [("Approve", Stage::Usual), ("Squash and merge", Stage::Usual)];
        let sure = [("Approve", Stage::Usual), ("Really merge?", Stage::Sure)];
        let again = [("Run failed jobs again", Stage::Usual)];
        let violet = [[0.62, 0.38, 0.9], [0.35, 0.2, 0.62], [0.85, 0.45, 0.8], [0.22, 0.3, 0.7]];
        let shared = |count: usize| {
            let mut s = shelf(count, false);
            let all = Pane::SHELF.iter().fold(Panes::default(), |a, p| a.with(*p, true));
            let mut face = s.shelf.take().expect("the shelf");
            face.panes = all;
            settle(edge, Some(Tab::Shelf), None, Scene { shelf: Some(face), ..empty(LIP) })
        };
        // someone who takes a breath now and then
        let loud = |i: usize| {
            let (a, b) = ((i as f32 * 0.9).sin().abs(), (i as f32 * 0.37 + 1.0).sin().abs());
            if i % 17 < 4 { 0.0 } else { 0.15 + 0.85 * a * b }
        };
        let heard = |many: usize| Spoken { bars: (0..many).map(loud).collect(), on: 0.5 };
        let records = |hover| {
            let task = TaskFace {
                title: "Voice note".to_owned(),
                words: "Voice note".to_owned(),
                about: String::new(),
                state: State::Busy,
                text: "0:42".into(),
                part: 0.7,
                logo: None,
            };
            let hears = Some(heard(60));
            let call = Some(CallFace { task, by: None, muted: None, stops: true, hears });
            settle(edge, None, None, Scene { call, hover, ..empty(LIP) })
        };
        let voices = |records: Option<usize>| {
            let mut s = board(Pane::Notes, None, over(Button::Record));
            let b = s.board.as_mut().expect("the notes");
            let row = |text: &str, time: &str, part: f32, done| RowFace {
                icon: RowIcon::Tick(done),
                text: text.into(),
                done,
                voice: Some(VoiceFace {
                    bars: std::array::from_fn(|i| (loud(i) * 100.0) as u8),
                    part,
                    plays: part > 0.0,
                    counts: part > 0.0,
                    text: time.into(),
                    fast: "1.5×",
                }),
                ..RowFace::default()
            };
            b.rows[0] = row("14:32", "0:17", 0.4, false);
            b.rows[1] = row("14:32", "0:42", 0.0, false);
            b.rows[2] = row("Mon 28", "3:05", 0.0, true);
            (b.board.ends[0], b.board.ends[1], b.board.ends[2]) =
                (End::Plays, End::Voice, End::Voice);
            b.board.records = records.is_some();
            b.hears = records.map(heard);
            b.head = if records.is_some() { "0:42".into() } else { String::new() };
            s.view = View::Open(places::Page::Board(b.board));
            s
        };
        let call = |look, muted: Option<bool>, hover| {
            let task = TaskFace {
                title: if muted.is_some() { "Discord" } else { "Standup" }.into(),
                words: if muted.is_some() { "Discord" } else { "Standup" }.into(),
                about: String::new(),
                state: State::Busy,
                text: if muted.is_some() { "12:04" } else { "5 min" }.into(),
                part: if muted.is_none() { 0.5 } else { 0.0 },
                logo: None,
            };
            let call = Some(CallFace { task, by: None, muted, stops: false, hears: None });
            settle(look, None, None, Scene { call, hover, ..empty(LIP) })
        };
        let lip = |muted: bool, time: &str| {
            let mut c = call(edge, Some(muted), None).call.expect("a call");
            c.task.text = time.into();
            c.by = Mark::named("discord").map(Emblem::Mark);
            let (second, playing) = (Some(Second::Call(c)), Some(song.clone()));
            settle(edge, None, None, Scene { playing, second, ..empty(LIP) })
        };
        let quick = |typed: &str, large: bool, all: &[(ItemIcon, &str, &str, &str)], picked| {
            let item = |(icon, title, about, does): &(ItemIcon, &str, &str, &str)| ItemFace {
                icon: *icon,
                title: (*title).into(),
                about: (*about).into(),
                does: (*does).into(),
            };
            let typed = writes(typed);
            let lines = canvas(1.0).measure_typed(&typed);
            let size = places::Quick { lines, large, items: all.len() };
            let items = all.iter().map(item).collect();
            let face = QuickFace { size, typed, items, picked, hints: QuickFace::HINTS };
            settle(edge, None, None, Scene { quick: Some(face), ..empty(LIP) })
        };
        let lists = |typed: &str, all: &[&str], below| {
            let all: Vec<_> = all.iter().map(|n| (ItemIcon::List, *n, "", "Add")).collect();
            let mut s = quick(typed, false, &all, 0);
            if let Some(q) = &mut s.quick {
                q.hints = ["Which playlist?", below];
            }
            s
        };
        let played = |many: i64| {
            let songs = [
                ("Low Tide", "Marlow", "e8794ae8794a7a3b52f2c48d3a2a4a"),
                ("Paper Moons over the Harbour", "Ines Vale", "4a6fe84a6fe8c9d4f01d2b6b8a5ad0"),
                ("Glasshouse", "Marlow", "e8794a2f8f6be8794a1c4a4af0d9a0"),
                ("Night Bus", "The Kites", "9a4ae89a4ae8ff9a6b1f6f80431c7a"),
                ("Saltwater", "Oda", "2fb09a2fb09a1b5c8cd8e8c01a3f3f"),
                ("Halfway There", "Ines Vale", "e84a7a"),
                ("Cinder", "Juno Park", "e8c34ae8c34ab5452a3d1f1a8a8f6a"),
            ];
            // one after the other, more of them in the evening
            let lines = (0..many * 14).map(|i| {
                let (day, n) = (20_801 + 7 - many + i / 14, i % 14);
                let (title, artist, colour) = songs[((i * i + n) % 11 % 7) as usize];
                let at = day * 86_400 + (8 + n) * 3600;
                let long = if i % 6 == 5 { 12 } else { 170 + 13 * n };
                format!("{at}\t{long}\t{colour}\tSpotify.exe\t{title}\t{artist}\t{artist}\n")
            });
            Plays::parse(&lines.collect::<String>())
        };
        let wrapped = |sheet: Leaf, month: bool, hover| {
            let span = if month { Span::Month } else { Span::Week };
            let many = if month { 38 } else { 14 };
            let wrap = played(many).wrap(span, if month { 20_801 } else { 20_808 });
            let days = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
            let words = WrapWords {
                when: if month { "November 2026" } else { "14 Dec – 20 Dec" }.into(),
                hour: "21:00".into(),
                hours: ["00:00", "06:00", "12:00", "18:00"].map(String::from),
                day: if month { "Tue 24" } else { "Wednesday" }.into(),
                days: if month { Vec::new() } else { days.map(String::from).to_vec() },
                each: match month {
                    true => (1..=30).map(|d| format!("{d} Nov")).collect(),
                    false => days.map(String::from).to_vec(),
                },
            };
            let sheets = if wrap.is_some() { Leaf::ALL.len() } else { 0 };
            let size = places::Back { at: sheet as usize, sheets, month };
            let palette =
                wrap.as_ref().map_or([[0.4, 0.2, 0.6]; 4], |w| w.palette(sheet, |_, _| None));
            let wrap = wrap.map(Arc::new);
            let faces = Default::default();
            let old = None;
            let face = WrapFace { size, sheet, wrap, words, faces, old, on: true, time: 3.0 };
            let s = Scene { wrap: Some(face), hover, ..empty(LIP) };
            let s = coloured(settle(edge, Some(Tab::Music), None, s), palette);
            Scene { flow: s.flow.map(|f| Flow { strength: 1.0, ..f }), ..s }
        };
        // a while after it came up, on the way from the one before it
        let flips = |sheet: Leaf, age: f32, back: bool| {
            let mut s = wrapped(sheet, false, None);
            if let Some(f) = &mut s.wrap {
                let by = if back { 1 } else { -1 };
                f.old = Leaf::ALL.get((sheet as usize).wrapping_add_signed(by)).copied();
                f.on = !back;
            }
            Scene { age, ..s }
        };
        // the same with covers and artists, in other colours each; one is missing
        let pictured = |mut s: Scene, seen: f32| {
            let c = cover();
            let (_, pixels) = c.shrunk(c.side);
            let (width, height) = (c.side as u32, c.side as u32);
            let turned = |i: usize| {
                let mix = |p: &[u8; 4]| [p[i % 3], p[(i + 1 + i / 3) % 3], p[(i + 2) % 3], p[3]];
                let pixels = pixels.iter().map(mix).collect();
                Arc::new(Picture { path: Default::default(), width, height, pixels })
            };
            let faces = [0, 1].map(|singer| {
                let of = |i: usize| {
                    let small = turned(i + 2 * singer);
                    let large = if singer == 1 { Arc::new(small.faded()) } else { small.clone() };
                    let soft = (singer == 1).then(|| Arc::new(small.soft()));
                    let large = (i == 0).then_some(large);
                    (i != 3).then_some(Portrait {
                        face: Face { small, large, soft, palette: None },
                        seen,
                    })
                };
                (0..5).map(of).collect()
            });
            if let Some(f) = &mut s.wrap {
                f.faces = faces;
            }
            s
        };
        let keep = (ItemIcon::Note, "Keep it as a note", "", "Ctrl + Enter");
        let only = [(ItemIcon::Note, "Keep it as a note", "", "Enter")];
        let deed = |title, keys| (ItemIcon::Deed, title, "", keys);
        let next_keys = Shortcut::parse("Ctrl + Alt + N").unwrap().write();
        let save = format!("Save it as ;{}", "sign");
        let long = "Talked to Sam about the parcel: it goes to the post office on Friday, \
                    and the other one stays here until someone picks it up in the new year";
        // every sign there is
        let mut signs = weather(Knows::Weather, None);
        if let Some(f) = signs.weather.as_mut().and_then(|w| w.forecast.as_mut()) {
            let codes = [0, 1, 3, 45, 63, 73, 95];
            f.hours.iter_mut().zip(codes).for_each(|(h, c)| h.code = c);
            f.days.iter_mut().zip([73, 95, 0, 1, 61]).for_each(|(d, c)| d.code = c);
            (f.code, f.day) = (1, false);
        }
        let views = [
            ("hub", hub(false, None, 3, 4, Button::Row(1))),
            ("hub-one", coloured(hub(false, Some(0), 3, 2, Button::Repo(1)), violet)),
            ("hub-quiet", hub(false, None, 1, 0, Button::Repo(0))),
            ("hub-none", hub(false, None, 0, 0, Button::Repos)),
            ("inside-waits", changes(Inner::Waits, false, Button::Before)),
            ("inside-commits", changes(Inner::Commits, false, Button::Row(1))),
            ("inside-files", changes(Inner::Files, false, Button::Row(1))),
            ("inside-code", changes(Inner::Code, false, Button::Person)),
            ("inside-code-tones", coloured(changes(Inner::Code, false, Button::Site), violet)),
            (
                "inside-code-signs",
                inside(Inner::Code, false, Dye::Blue, Beside::Signs, Button::Site),
            ),
            (
                "inside-code-island",
                inside(Inner::Code, false, Dye::Island, Beside::Nothing, Button::Site),
            ),
            (
                "inside-code-quiet",
                inside(Inner::Code, false, Dye::Quiet, Beside::Signs, Button::Site),
            ),
            ("inside-pull", history(false, Panel::None, Button::Row(0))),
            ("inside-words", pull(Inner::Words, false, Panel::None, Button::Before)),
            ("inside-actions", acts(false, Button::Row(1))),
            ("do-pull", to_do(history(false, Panel::None, Button::Act(0)), &both)),
            ("do-pull-sure", to_do(history(false, Panel::None, Button::Act(1)), &sure)),
            ("do-steps", to_do(steps(false, Panel::None, Button::Row(0)), &again)),
            ("do-big-pull", to_do(history(true, Panel::Open, Button::Row(1)), &both)),
            ("do-big-steps", to_do(steps(true, Panel::None, Button::Row(0)), &again)),
            ("inside-steps", steps(false, Panel::None, Button::Row(0))),
            ("big-inside-pull", history(true, Panel::Open, Button::Row(1))),
            ("big-inside-pull-folded", history(true, Panel::Folded, Button::Fold)),
            ("big-inside-pull-files", pull(Inner::Files, true, Panel::Open, Button::Fold)),
            ("big-inside-pull-code", pull(Inner::Code, true, Panel::Open, Button::Checks)),
            ("big-inside-pull-both", pull(Inner::Files, true, Panel::Folded, Button::Row(2))),
            ("big-inside-actions", acts(true, Button::Row(2))),
            ("big-inside-steps", steps(true, Panel::Open, Button::Row(5))),
            ("inside-person", changes(Inner::Person, false, Button::Site)),
            ("big-inside-person", enlarged(changes(Inner::Person, false, Button::Site))),
            ("big-inside-waits", changes(Inner::Waits, true, Button::Site)),
            ("big-inside-commits", changes(Inner::Commits, true, Button::Face(2))),
            ("big-inside-files", changes(Inner::Files, true, Button::Row(4))),
            ("big-inside-tones", coloured(changes(Inner::Files, true, Button::Checks), violet)),
            ("big-hub", hub(true, None, 3, 7, Button::Branch(1))),
            ("big-hub-tones", coloured(hub(true, Some(0), 3, 4, Button::Version), violet)),
            ("big-hub-none", hub(true, None, 0, 0, Button::Repos)),
            ("board-notes", board(Pane::Notes, None, over(Button::Row(0)))),
            ("voice-notes", voices(None)),
            ("voice-notes-starts", voices(Some(9))),
            ("voice-notes-recording", voices(Some(90))),
            ("voice-small", records(None)),
            ("board-notes-typed", board(Pane::Notes, Some("Buy bread"), None)),
            (
                "board-notes-reminder",
                board(Pane::Notes, Some("take the parcel to the post office tomorrow at 9"), None),
            ),
            (
                "board-notes-full",
                board(Pane::Notes, Some("get tickets for the two of us before Friday"), None),
            ),
            ("board-copied", board(Pane::Copied, None, over(Button::RowEnd(1)))),
            ("board-copied-search", board(Pane::Copied, Some("harb"), None)),
            ("board-loads", board(Pane::Loads, None, over(Button::Row(1)))),
            ("board-songs", board(Pane::Songs, None, None)),
            ("board-artists", board(Pane::Artists, None, None)),
            ("shelf-shared", shared(3)),
            ("shelf-shared-empty", shared(0)),
            ("call-on", call(edge, Some(false), None)),
            ("call-muted", call(float, Some(true), None)),
            ("call-join", call(edge, None, None)),
            ("lip-call", lip(false, "12:04")),
            ("lip-call-muted", lip(true, "1:12:04")),
            ("quick", quick("", false, &[], 0)),
            ("wrap-opening", wrapped(Leaf::Opening, false, None)),
            ("wrap-sum", wrapped(Leaf::Sum, false, None)),
            ("wrap-moves-opening", flips(Leaf::Opening, 0.7, false)),
            ("wrap-moves-out", flips(Leaf::Song, 0.2, false)),
            ("wrap-moves-back", flips(Leaf::Song, 0.3, true)),
            ("wrap-moves-total", flips(Leaf::Total, 0.6, false)),
            ("wrap-moves-song", flips(Leaf::Song, 0.8, false)),
            ("wrap-moves-songs", flips(Leaf::Songs, 0.75, false)),
            ("wrap-moves-race", flips(Leaf::Artists, 1.5, false)),
            ("wrap-moves-race-on", flips(Leaf::Artists, 2.3, false)),
            ("wrap-moves-hours", flips(Leaf::Hours, 0.75, false)),
            ("wrap-moves-colours", flips(Leaf::Colours, 0.75, false)),
            ("wrap-moves-kind", flips(Leaf::Kind, 0.85, false)),
            ("wrap-moves-sum", flips(Leaf::Sum, 0.6, false)),
            ("wrap-total", wrapped(Leaf::Total, false, over(Button::Turn(true)))),
            ("wrap-song", wrapped(Leaf::Song, false, None)),
            ("wrap-songs", wrapped(Leaf::Songs, false, None)),
            ("wrap-artists", wrapped(Leaf::Artists, false, None)),
            ("wrap-hours", wrapped(Leaf::Hours, false, None)),
            ("wrap-facts", wrapped(Leaf::Facts, false, None)),
            ("wrap-colours", wrapped(Leaf::Colours, false, None)),
            ("wrap-kind", wrapped(Leaf::Kind, false, None)),
            ("wrap-month", wrapped(Leaf::Colours, true, None)),
            ("wrap-faces-opening", pictured(wrapped(Leaf::Opening, false, None), 1.0)),
            ("wrap-faces-song", pictured(wrapped(Leaf::Song, false, None), 1.0)),
            ("wrap-faces-song-half", pictured(wrapped(Leaf::Song, false, None), 0.5)),
            ("wrap-faces-song-out", pictured(flips(Leaf::Song, 0.75, false), 1.0)),
            ("wrap-faces-songs", pictured(wrapped(Leaf::Songs, false, None), 1.0)),
            ("wrap-faces-artists", pictured(wrapped(Leaf::Artists, false, None), 1.0)),
            ("wrap-faces-race", pictured(flips(Leaf::Artists, 1.5, false), 1.0)),
            ("wrap-faces-sum", pictured(wrapped(Leaf::Sum, false, None), 1.0)),
            ("wrap-faces-big", pictured(enlarged(wrapped(Leaf::Artists, false, None)), 1.0)),
            ("wrap-faces-big-song", pictured(enlarged(wrapped(Leaf::Song, false, None)), 1.0)),
            ("wrap-month-total", wrapped(Leaf::Total, true, None)),
            ("quick-sum", quick("12*8", true, &[(ItemIcon::Sum, "96", "12*8", "Copy"), keep], 0)),
            (
                "quick-units",
                quick(
                    "5 km in miles",
                    true,
                    &[(ItemIcon::Sum, "3.107 miles", "5 km in miles", "Copy"), keep],
                    1,
                ),
            ),
            (
                "quick-days",
                quick(
                    "days until 1 march",
                    true,
                    &[(ItemIcon::Day, "65 days", "Monday, 1 March 2027", "Copy"), keep],
                    0,
                ),
            ),
            (
                "quick-day",
                quick(
                    "in 9 months",
                    true,
                    &[(ItemIcon::Day, "Wednesday, 29 September 2027", "in 9 months", "Copy"), keep],
                    0,
                ),
            ),
            (
                "quick-money",
                quick(
                    "20 usd in eur",
                    true,
                    &[
                        (
                            ItemIcon::Sum,
                            "18.70 EUR",
                            "Rate of 24 Dec, European Central Bank",
                            "Copy",
                        ),
                        keep,
                    ],
                    0,
                ),
            ),
            (
                "quick-no-rates",
                quick(
                    "20 usd in eur",
                    true,
                    &[(ItemIcon::Sum, "No rates right now", "20 usd in eur", ""), keep],
                    0,
                ),
            ),
            (
                "quick-time",
                quick(
                    "time in tokyo",
                    true,
                    &[(ItemIcon::Sky(false), "Tomorrow, 04:12", "Tokyo", "Copy"), keep],
                    0,
                ),
            ),
            (
                "quick-colour",
                quick(
                    "#ff8a65",
                    true,
                    &[
                        (
                            ItemIcon::Swatch([255, 138, 101]),
                            "rgb(255, 138, 101)",
                            "#ff8a65",
                            "Copy",
                        ),
                        keep,
                    ],
                    0,
                ),
            ),
            (
                "quick-reminder",
                quick(
                    "call Sam at 6",
                    true,
                    &[(ItemIcon::Clock, "18:00", "call Sam", "Remind me"), keep],
                    0,
                ),
            ),
            (
                "quick-deeds",
                quick(
                    "song",
                    false,
                    &[
                        deed("Song page", ""),
                        deed("Next song", next_keys.as_str()),
                        deed("Previous song", ""),
                        keep,
                    ],
                    1,
                ),
            ),
            (
                "quick-finds",
                quick(
                    "cop",
                    false,
                    &[
                        deed("Copied", ""),
                        (ItemIcon::Snippet, ";copyright", "", "© 2026 Harbour Hotel"),
                        (ItemIcon::Setting, "Keep what you copied", "", "On"),
                        (
                            ItemIcon::Kept,
                            "Copy the keys for Nora before Friday, as she needs them there",
                            "",
                            "Notes",
                        ),
                        (ItemIcon::Copied, "12 copies, both sides", "", "Copied"),
                        keep,
                    ],
                    0,
                ),
            ),
            (
                "quick-snippet",
                quick(
                    ";mail",
                    true,
                    &[(ItemIcon::Snippet, "sam@example.com", ";mail", "Copy"), keep],
                    0,
                ),
            ),
            (
                "quick-snippets",
                quick(
                    ";",
                    false,
                    &[
                        (ItemIcon::Snippet, ";address", "", "Harbour Hotel, Quay 1"),
                        (ItemIcon::Snippet, ";mail", "", "sam@example.com"),
                        (ItemIcon::Snippet, ";sign", "", "Best wishes, Sam"),
                        keep,
                    ],
                    1,
                ),
            ),
            (
                "quick-save",
                quick(
                    ";sign",
                    true,
                    &[(ItemIcon::Save, save.as_str(), "What you copied last", "Save"), keep],
                    0,
                ),
            ),
            ("quick-lists", lists("", &["Harbour nights", "Music", "For the train"], "")),
            ("quick-lists-typed", lists("ni", &["Harbour nights"], "")),
            ("quick-lists-asks", lists("", &[], "Looking for your playlists")),
            ("quick-note", quick(long, false, &only, 0)),
            ("quick-note-marked", quick(&format!("{long}\u{1}"), false, &only, 0)),
            ("home-more", home(&[Card::Meeting, Card::Notes, Card::Week, Card::Song], None, None)),
            ("player-stats", by_stats),
            ("stats-looks", looks(true)),
            ("stats-nothing", looks(false)),
            ("stats-song", stats(edge, Known::sample(Sort::Song), 0.0, None)),
            (
                "stats-song-over",
                stats(edge, Known::sample(Sort::Song), 70.0, Some(Button::Entry(1))),
            ),
            (
                "stats-song-end",
                stats(edge, Known::sample(Sort::Song), 9e3, Some(Button::Source(1))),
            ),
            ("stats-album", stats(edge, Known::sample(Sort::Album), 0.0, Some(Button::By))),
            (
                "stats-album-on",
                stats(edge, Known::sample(Sort::Album), 220.0, Some(Button::Before)),
            ),
            ("stats-artist", stats(edge, Known::sample(Sort::Artist), 0.0, None)),
            ("stats-artist-half", stats(edge, Known::sample(Sort::Artist), 63.0, None)),
            ("stats-artist-on", stats(edge, Known::sample(Sort::Artist), 130.0, None)),
            ("big-artist", artist(edge, 0.0, true)),
            ("big-artist-half", artist(edge, 63.0, true)),
            ("big-artist-on", artist(edge, 130.0, true)),
            ("big-artist-float", artist(float, 0.0, true)),
            ("big-song", enlarged(about(edge, Sort::Song, 0.0))),
            ("big-home", enlarged(arranged(&CARDS, None, None, over(Button::Card(1))))),
            ("big-weather", enlarged(weather(Knows::Weather, None))),
            ("big-clock", {
                let s = enlarged(clock(None, false));
                Scene { strip: 1.0, ..s }
            }),
            ("big-wrap", enlarged(wrapped(Leaf::Songs, false, None))),
            ("tones-song", about(edge, Sort::Song, 0.0)),
            ("tones-song-on", about(edge, Sort::Song, 90.0)),
            ("tones-album", about(edge, Sort::Album, 0.0)),
            ("tones-artist", artist(edge, 0.0, false)),
            ("tones-artist-half", artist(edge, 63.0, false)),
            ("tones-artist-on", artist(edge, 130.0, false)),
            ("tones-artist-float", artist(float, 0.0, false)),
            ("stats-float", stats(float, Known::sample(Sort::Artist), 0.0, None)),
            ("large-turned", turned(large(edge, 14.6, 1.0, |_| {}))),
            (
                "player-turned",
                turned(coloured(player(edge, song.clone(), volume(62, false)), cover().palette())),
            ),
            (
                "song-turned",
                turned(coloured(scene(edge, false, Some(song.clone())), cover().palette())),
            ),
            ("large", large(edge, 14.6, 1.0, |f| f.then = Some("Paper Planes".into()))),
            ("large-float", large(float, 9.3, 1.3, |f| f.over = Some(4))),
            ("large-small-words", large(edge, 14.6, 0.75, |_| {})),
            ("large-music", large(edge, 21.0, 1.0, |_| {})),
            ("large-none", large(edge, 0.0, 1.0, |f| f.verses = None)),
            ("large-no-lyrics", large(edge, 0.0, 1.0, |f| (f.verses, f.why) = (None, ""))),
            ("next", next(edge, "Paper Planes", true)),
            ("next-float", next(float, "Go", true)),
            ("next-long", next(edge, "A Title That Goes On and On and On", false)),
            ("next-joined", joined(next(edge, "Paper Planes", true), edge)),
            ("next-joined-float", joined(next(float, "Paper Planes", true), float)),
            ("home", arranged(&CARDS, None, None, over(Button::Card(1)))),
            (
                "home-clocks",
                home(&[Card::Clocks, Card::Time, Card::Song, Card::Batteries], None, None),
            ),
            ("home-clock", home(&[Card::Shelf, Card::Clocks, Card::Time], None, None)),
            ("home-one", home(&[Card::Song], None, None)),
            ("home-three", home(&[Card::Time, Card::Song, Card::Batteries], None, None)),
            (
                "home-four",
                home(
                    &[Card::Weather, Card::Timer, Card::Going, Card::Shelf],
                    Some(face(48.0)),
                    None,
                ),
            ),
            ("home-eight", home(&Card::ALL[1..9], None, None)),
            (
                "home-wide",
                arranged(
                    &[
                        wide(Card::Weather),
                        Tile::of(Card::Time),
                        Tile::of(Card::Batteries),
                        wide(Card::Song),
                    ],
                    None,
                    None,
                    None,
                ),
            ),
            (
                "home-carried",
                arranged(
                    &[
                        wide(Card::Weather),
                        Tile::of(Card::Batteries),
                        Tile::of(Card::Going),
                        wide(Card::Song),
                    ],
                    Some((1, 60.0, 34.0)),
                    None,
                    None,
                ),
            ),
            ("home-yours", home(&[Card::Yours, Card::Time, Card::Busy, Card::Song], None, None)),
            ("slip", slip(4, true, Button::Turn(true))),
            ("slip-one", slip(2, false, Button::Forget)),
            ("slip-none", slip(0, false, Button::Forget)),
            ("big-slip", enlarged(slip(4, true, Button::Site))),
            ("home-off", home(&[Card::Song, Card::Timer, Card::Time, Card::Batteries], None, None)),
            ("home-busy", home(&[Card::Busy, Card::Time, Card::Batteries, Card::Song], None, None)),
            ("busy-windows", monitor(Gauges::Windows, false, 12, None)),
            ("busy-windows-big", monitor(Gauges::Windows, true, 16, None)),
            ("busy-terminal", monitor(Gauges::Terminal, false, 12, None)),
            ("busy-terminal-big", monitor(Gauges::Terminal, true, 16, None)),
            ("busy-terminal-many", monitor(Gauges::Terminal, true, 48, Some(Button::Tasks))),
            ("busy-windows-over", monitor(Gauges::Windows, false, 48, Some(Button::Tasks))),
            ("tabs-many-first", many(Tab::Home, 1.0)),
            ("tabs-many-middle", many(Tab::Clock, 1.0)),
            ("tabs-many-last", many(Tab::Hub, 1.0)),
            ("tabs-many-dots", many(Tab::Clock, 0.0)),
            (
                "pinned-busy",
                pinned(
                    edge,
                    Some(song.clone()),
                    Pinned::Processor(Some(23), moments(some)),
                    Pinned::Memory(Some(92)),
                ),
            ),
            (
                "pinned-network",
                pinned(
                    float,
                    Some(song.clone()),
                    Pinned::Processor(None, moments(|_| None)),
                    Pinned::Network(Some((1_240_000, 81_000))),
                ),
            ),
            ("pinned", pinned(edge, Some(song.clone()), hour(), Pinned::Weather(warm()))),
            (
                "pinned-float",
                pinned(
                    float,
                    Some(song.clone()),
                    Pinned::Day("Fri 25".into()),
                    Pinned::Battery(82, false),
                ),
            ),
            (
                "pinned-joined",
                joined(pinned(edge, Some(song.clone()), hour(), Pinned::Weather(warm())), edge),
            ),
            (
                "pinned-joined-float",
                joined(
                    pinned(float, Some(song.clone()), hour(), Pinned::Battery(14, false)),
                    float,
                ),
            ),
            ("pinned-lip", pinned(edge, None, hour(), Pinned::Battery(60, true))),
            (
                "pinned-lip-joined",
                Scene {
                    tint: 0.0,
                    flow: None,
                    ..joined(pinned(edge, None, hour(), Pinned::Weather(warm())), edge)
                },
            ),
            (
                "pinned-time-long",
                pinned(
                    edge,
                    Some(song.clone()),
                    Pinned::Time("12:05 PM".into()),
                    Pinned::Weather(warm()),
                ),
            ),
            ("weather", weather(Knows::Weather, None)),
            ("weather-american", {
                let mut s = weather(Knows::Weather, None);
                if let Some(w) = &mut s.weather {
                    (w.fahrenheit, w.sun) = (true, "6:02 AM – 9:09 PM".into());
                    let air = island::day::weather::Quality { europe: 55, america: 120 };
                    w.forecast.iter_mut().for_each(|f| f.air = Some(air));
                }
                s
            }),
            ("weather-few", {
                let mut s = weather(Knows::Weather, None);
                if let Some(w) = &mut s.weather {
                    w.sun = "Not today".into();
                    let none = |f: &mut Forecast| (f.sun, f.uv, f.air) = (None, None, None);
                    w.forecast.iter_mut().for_each(none);
                }
                s
            }),
            ("weather-warns", weather(Knows::Weather, Some(45))),
            ("weather-nowhere", weather(Knows::Nowhere, None)),
            ("weather-nothing", weather(Knows::Nothing, None)),
            ("weather-signs", signs),
            ("idle-sky", settle(edge, None, None, Scene { now: now(), sky: sky(), ..empty(LIP) })),
            ("idle-only-sky", settle(float, None, None, Scene { sky: sky(), ..empty(LIP) })),
            ("idle", settle(edge, None, None, Scene { now: now(), ..empty(LIP) })),
            ("idle-float", settle(float, None, None, Scene { now: now(), ..empty(LIP) })),
            ("large-heart", big_heart(Heart::Off, Button::Playlists)),
            ("large-heart-on", big_heart(Heart::On, Button::Toggle)),
            ("heart-on", hearted(Heart::On, Button::Toggle)),
            ("heart-off", hearted(Heart::Off, Button::Like)),
            ("heart-asks", hearted(Heart::Asks, Button::Like)),
            ("ring", ringed(player(edge, song.clone(), volume(62, false)), Button::Next)),
            ("ring-clock", ringed(clock(None, false), Button::Focus)),
            ("compact", compact(edge, song.clone())),
            ("joined", joined(with_timer(edge, None, Some(song.clone())), edge)),
            ("joined-float", joined(with_timer(float, None, Some(song.clone())), float)),
            ("joined-task", joined(task(true, Mark::named("docker")), edge)),
            ("compact-record", record.0),
            ("player-record", record.1),
            ("compact-round", round.0),
            ("player-round", round.1),
            ("player-words", sung(4.0, Sung::Word)),
            ("player-words-line", sung(4.0, Sung::Line)),
            ("player-words-one", sung(4.0, Sung::One)),
            ("player-words-next", sung(3.05, Sung::Word)),
            ("player-words-first", sung(-1.0, Sung::Word)),
            ("player-corner", placed(4.0, Sung::Word, Spot::Words, Spot::Nothing, Hand::Left)),
            ("player-swapped", placed(4.0, Sung::Word, Spot::Words, Spot::Bars, Hand::Right)),
            ("compact-words", pill([cover_, words, bars_], 340.0, 4.0, Sung::Word)),
            ("compact-words-end", pill([cover_, words, bars_], 270.0, 5.4, Sung::Word)),
            ("compact-words-line", pill([cover_, words, bars_], 340.0, 4.0, Sung::Line)),
            ("compact-words-one", pill([cover_, words, bars_], 270.0, 4.0, Sung::One)),
            ("compact-calls", called(1.0, 340.0, Censor::Off)),
            ("compact-wide", pill([cover_, words, bars_], 600.0, 4.6, Sung::Word)),
            ("compact-calls-opens", called(2.75, 460.0, Censor::Off)),
            ("compact-calls-wide", called(8.6, 600.0, Censor::Off)),
            ("compact-calls-waits", called(5.8, 340.0, Censor::Off)),
            ("compact-calls-sung", called(6.9, 340.0, Censor::Off)),
            ("compact-calls-narrow", called(7.7, 270.0, Censor::Off)),
            ("compact-both", pill([title, cover_, words], 420.0, 4.0, Sung::Word)),
            ("compact-time", pill([bars_, title, time], 270.0, 4.0, Sung::Word)),
            ("held", held(player(edge, song.clone(), volume(62, false)), 1.0)),
            ("pushed-1", thrown(player(edge, song.clone(), volume(62, false)), 0.15, 0.0)),
            ("pushed-2", thrown(player(edge, song.clone(), volume(62, false)), 0.4, 0.0)),
            ("handle", grabbed(player(edge, song.clone(), volume(62, false)), 0.0)),
            ("handle-tabs", grabbed(tabs.clone(), 1.0)),
            ("handle-small", grabbed(compact(edge, song.clone()), 1.0)),
            ("handle-float", grabbed(compact(float, song.clone()), 0.0)),
            ("handle-lip", grabbed(empty(LIP), 0.0)),
            ("player-no-dots", bare_tabs),
            ("thrown-1", thrown(player(edge, song.clone(), volume(62, false)), 0.05, 1.0)),
            ("thrown-2", thrown(player(edge, song.clone(), volume(62, false)), 0.12, 1.0)),
            ("thrown-3", thrown(player(edge, song.clone(), volume(62, false)), 0.22, 1.0)),
            ("thrown-4", thrown(player(edge, song.clone(), volume(62, false)), 0.4, 1.0)),
            (
                "thrown-small",
                thrown(joined(with_timer(edge, None, Some(song.clone())), edge), 0.12, 1.0),
            ),
            ("compact-long", compact(edge, paused.clone())),
            ("compact-off", scene(edge, false, Some(song.clone()))),
            ("player", player(edge, song.clone(), volume(62, false))),
            ("player-left", timed(Times::Left, "−2:20", edge)),
            ("player-until", timed(Times::Until, "until 11:36 PM", edge)),
            ("player-no-times", timed(Times::Nothing, "", edge)),
            ("player-hover", over_next),
            ("player-bare", bare),
            ("player-tabs", tabs),
            ("player-off", scene(edge, true, Some(song.clone()))),
            ("player-paused", player(edge, paused, volume(0, true))),
            ("player-live", player(edge, live, volume(30, false))),
            ("song-timer", with_timer(edge, None, Some(song.clone()))),
            ("float-song-timer", with_timer(float, None, Some(song.clone()))),
            ("timer", with_timer(edge, None, None)),
            ("timer-open", with_timer(edge, Some(Tab::Clock), None)),
            ("timers", several(&["tea 5", "pasta bake 12"], over(Button::Other(0)))),
            (
                "timers-many",
                several(
                    &["10:02:33", "the bread in the large oven downstairs 1h30", "focus", "eggs 7"],
                    over(Button::EndOther(1)),
                ),
            ),
            ("timers-another", another),
            ("stopwatch", settle(edge, Some(Tab::Clock), None, stopwatch)),
            (
                "timer-rang",
                settle(edge, None, None, Scene { timer: Some(face(300.0)), ..empty(LIP) }),
            ),
            ("clock", clock(None, false)),
            ("clock-typing", clock(Some("tea 5"), false)),
            ("clock-wrong", clock(Some("tea"), true)),
            ("clock-marked", clock(Some("tea 5\u{1}"), false)),
            ("volume", level(Slider::Volume, volume(62, false), None)),
            ("volume-off", level(Slider::Volume, volume(62, true), None)),
            ("light", level(Slider::Light, None, Some(70))),
            ("note-plugged", power(64, true)),
            ("note-low", power(9, false)),
            ("note-colour", note("#FF8A5C", Icon::Swatch([255, 138, 92]))),
            ("note-link", note("Open github.com", Icon::Link)),
            ("note-photo", note("Screenshot on the shelf", Icon::Photo(picture(128, 72)))),
            ("note-new", {
                let words = "Updated to 0.4.0, click for what’s new";
                note(&format!("{words} :)"), Icon::New)
            }),
            ("note-microphone", note("Discord is listening", Icon::Microphone)),
            ("note-camera", note("Zoom uses the camera", Icon::Camera)),
            ("note-headphones", note("WH-1000XM5, 80%", Icon::Headphones(80))),
            ("shelf-empty", shelf(0, false)),
            ("shelf-dropping", shelf(0, true)),
            ("shelf", Scene { hover: over(Button::Tile(2)), ..shelf(5, false) }),
            ("shelf-many", shelf(9, false)),
            ("peek", {
                let s = peek("beach.webp", "2.4 MB · 3 days ago", near(640, 400), true);
                Scene { hover: over(Button::Turn(true)), ..s }
            }),
            ("peek-tall", peek("portrait.jpg", "820 KB · yesterday", near(300, 640), true)),
            ("peek-small", peek("logo.png", "3 KB · just now", near(64, 64), false)),
            ("peek-text", peek(wordy, "1 KB · 12 min ago", tides.clone(), true)),
            ("peek-icon", peek("Winter", "Folder", Shows::Icon(picture(96, 96).unwrap()), false)),
            ("peek-nothing", peek("gone.bin", "", Shows::Nothing, false)),
            ("big-peek", {
                enlarged(peek("beach.webp", "2.4 MB · 3 days ago", near(640, 400), true))
            }),
            ("big-peek-text", enlarged(peek(wordy, "1 KB · 12 min ago", tides, true))),
            (
                "controls",
                controls(
                    Some((false, Some("Discord".into()))),
                    true,
                    Some(70),
                    &[("WH-1000XM5", 80), ("MX Master 3", 15)],
                ),
            ),
            ("controls-mixer", mixer),
            ("controls-outputs", outputs(3)),
            ("controls-outputs-two", outputs(2)),
            ("note-text", note("3 lines are copied", Icon::Text)),
            ("note-output", note("Sound from Headphones", Icon::Output(Out::Headphones))),
            ("volume-own", own),
            ("compact-gliding", gliding(false, 0.0)),
            ("compact-gliding-on", gliding(false, 90.0)),
            ("compact-gliding-round", gliding(false, 400.0)),
            ("player-gliding", gliding(true, 90.0)),
            ("compact-few", bars_as(false, 3)),
            ("compact-many", bars_as(false, 8)),
            ("player-few", bars_as(true, 3)),
            ("player-many", bars_as(true, 8)),
            ("note-caps", note("Caps Lock is on", Icon::Caps(true))),
            ("note-caps-off", note("Caps Lock is off", Icon::Caps(false))),
            ("controls-muted", controls(Some((true, None)), false, None, &[])),
            ("nothing", Scene { now: now(), ..scene(edge, true, None) }),
            ("dots", dots),
            ("float-compact", compact(float, song.clone())),
            ("float-player", player(float, song.clone(), volume(62, false))),
            ("task", task(false, None)),
            ("task-late", {
                let mut face = task_face("stretch", State::Done, "", None);
                face.text = "10:36 PM".into();
                settle(edge, None, None, Scene { task: Some(face), ..empty(LIP) })
            }),
            ("task-rust", task(false, Mark::named("rust"))),
            ("song-task", task(true, Mark::named("docker"))),
            ("lyrics-named", named("Low Tide", 0.0)),
            ("lyrics-named-long", named("The Long Way Round to the Harbour", 60.0)),
            ("chat-busy", chat(State::Busy, "claude", Some(Second::Song))),
            ("chat-waiting", chat(State::Waiting, "claude", Some(beside(State::Busy, "chatgpt")))),
            ("chat-done", chat(State::Done, "chatgpt", Some(Second::Timer(face(48.0))))),
            ("chat-failed", chat(State::Failed, "claude", None)),
            ("chat-turning", turning(0.5)),
            ("turn-busy", turn(State::Busy, "claude", "", 6, None)),
            ("turn-new", turn(State::Busy, "chatgpt", "", 0, None)),
            ("turn-done", turn(State::Done, "claude", done, 6, over(Button::Window))),
            ("turn-short", turn(State::Done, "chatgpt", "Done, all tests pass.", 5, None)),
            (
                "big-turn-busy",
                sized(State::Busy, "claude", "", 6, over(Button::Request), None, true),
            ),
            ("big-turn-done", sized(State::Done, "claude", done, 6, None, None, true)),
            (
                "big-turn-offer",
                sized(
                    State::Done,
                    "claude",
                    done,
                    5,
                    None,
                    below(
                        "Shall I write a script that lists them?",
                        &["Write it", "Not now"],
                        true,
                    ),
                    true,
                ),
            ),
            ("big-turn-little", sized(State::Failed, "claude", "", 1, None, None, true)),
            ("turn-asks", turn(State::Waiting, "claude", "Which one? Postgres / SQLite", 2, None)),
            (
                "turn-offer",
                offered(
                    State::Done,
                    "claude",
                    done,
                    6,
                    over(Button::Reply(1)),
                    below(
                        "Shall I write a script that lists them?",
                        &["Write it", "Not now"],
                        true,
                    ),
                ),
            ),
            (
                "turn-offer-long",
                offered(
                    State::Done,
                    "claude",
                    "The coupon counted twice. All 48 tests pass.",
                    0,
                    None,
                    below(
                        "Which of these should come next, now that the total is right and the \
                         tests for it pass?",
                        &["List the old orders", "Tidy up the cart", "Commit it"],
                        true,
                    ),
                ),
            ),
            (
                "turn-offer-away",
                offered(
                    State::Done,
                    "claude",
                    done,
                    6,
                    None,
                    below("Shall I list them?", &[], false),
                ),
            ),
            (
                "turn-failed",
                turn(State::Failed, "claude", "API Error: Rate limit reached", 3, None),
            ),
            ("going", going(4, None)),
            ("going-few", going(2, None)),
            ("going-closed", going(2, Some("Claude in island"))),
            (
                "going-missed",
                settle(edge, Some(Tab::Going), None, Scene { misses: true, ..going(3, None) }),
            ),
            ("missed", board(Pane::Missed, None, over(Button::Pin(1)))),
            ("going-none", going(0, None)),
            ("going-none-closed", going(0, Some("Claude in island"))),
            ("asks", asks(&["Yes", "No"], "", None)),
            ("asks-claude", asks(&["Allow", "Deny", "In the terminal"], command, claude)),
            ("asks-pick", asks(&["Not yet", "Push", "In the terminal"], picks, claude)),
            (
                "asks-below",
                asks(
                    &["Push both (Recommended)", "Only the first", "Not yet", "In the terminal"],
                    picks,
                    claude,
                ),
            ),
            (
                "asks-most",
                asks(
                    &[
                        "Merge all of them once every check is green",
                        "Only open the pull requests, merge nothing yet",
                        "Merge the first two and leave the rest for later",
                        "None of them",
                        "In the terminal",
                    ],
                    &format!("{0} {0} {0} {0} {0} {0}", picks),
                    claude,
                ),
            ),
            ("asks-link", {
                let question = island::connect::allies::Ally::Google.question();
                let detail = question.detail.to_owned();
                let lines = canvas(1.0).measure_lines(&detail);
                let question = Question { detail, ..question };
                let asked_by = Mark::named("googlecalendar").map(Emblem::Mark);
                let asked = Some(Asked { question, lines, waiting: 0 });
                settle(edge, None, None, Scene { asked, asked_by, ..empty(LIP) })
            }),
            ("asks-fell", asks(&FELL, &island::program::fell::why("0xC0000374"), None)),
            (
                "note-lost",
                by(
                    note("Spotify got disconnected, click to fix it", Icon::Ended(false)),
                    "spotify",
                ),
            ),
            (
                "note-not-connected",
                by(
                    note("Claude Code didn’t connect, click to see why", Icon::Ended(false)),
                    "claude",
                ),
            ),
            ("note-connected", by(note("Claude Code is connected", Icon::Ended(true)), "claude")),
            ("note-claude", by(note("Claude is done, in island", Icon::Words), "claude")),
            ("note-github", by(note("Open github.com", Icon::Link), "github")),
            ("note-npm-done", by(note("npm build is done", Icon::Ended(true)), "npm")),
            ("note-discord", by(note("Discord is listening", Icon::Microphone), "discord")),
            ("note-toast", {
                let s = from(note("Sam: Lunch at one?", Icon::Words), "Discord", None);
                by(s, "discord")
            }),
            ("note-push", {
                let s = note("Sam pushed to main · Winter hours", Icon::Words);
                let s = from(s, "harbour", Some("github"));
                let face = picture(64, 64).map(Emblem::Picture);
                Scene { note: s.note.map(|n| Note { by: face, ..n }), ..s }
            }),
            ("note-checks", {
                let long = "Checks failed on main · Say when the harbour opens in winter";
                let s = from(note(long, Icon::Ended(false)), "a-very-long-repository", None);
                by(s, "github")
            }),
            ("note-review", {
                let s = note("Waits for your review · Winter hours", Icon::Words);
                by(from(s, "harbour", None), "gitlab")
            }),
            ("note-toast-long", {
                let long =
                    "Sam: The train is late, so I’ll be there at half past one. Start without me";
                by(from(note(long, Icon::Words), "Discord", None), "discord")
            }),
            ("note-toast-who", by(note("Something new from Discord", Icon::Words), "discord")),
            ("note-done", note("Backup is done", Icon::Ended(true))),
            ("note-failed", note("cargo build failed", Icon::Ended(false))),
            ("note-words", note("Dinner is ready", Icon::Words)),
            ("load-lip", loading(empty(LIP), 0.4)),
            (
                "load-idle",
                loading(settle(edge, None, None, Scene { now: now(), ..empty(LIP) }), 0.65),
            ),
            ("load-song", loading(compact(edge, song.clone()), 0.3)),
            ("load-song-float", loading(compact(float, song.clone()), 0.8)),
            ("load-note", loading(note("Getting Island 1.3.0", Icon::Update), 0.08)),
            ("load-full", loading(compact(edge, song.clone()), 1.0)),
            ("restart", waits(edge, Some(song.clone()))),
            ("restart-joined", joined(waits(edge, Some(song.clone())), edge)),
            ("restart-lip", waits(edge, None)),
            ("restart-lip-float", waits(float, None)),
            ("note-restart", note("Island 1.3.0 is here, click to restart", Icon::Restart)),
            ("note-update", note("Island 1.3.0 is ready, click to install it", Icon::Update)),
            ("guide-1", guide(Step::Welcome, 0.0, 9.0)),
            ("guide-1-arriving", guide(Step::Welcome, 0.0, 0.3)),
            ("guide-2", guide(Step::Look, 0.0, 9.0)),
            ("guide-3", guide(Step::Colours, 0.0, 9.0)),
            ("guide-3-off", Scene { tint: 0.0, ..guide(Step::Colours, 2.0, 9.0) }),
            ("guide-4", guide(Step::Shows, 0.0, 9.0)),
            ("guide-4-arriving", guide(Step::Shows, 0.0, 0.35)),
            ("guide-5", guide(Step::Apps, 0.0, 9.0)),
            ("guide-5-arriving", guide(Step::Apps, 0.0, 0.5)),
            ("guide-6", guide(Step::Done, 0.0, 9.0)),
            ("tour-open", toured(Stop::Open, scene(edge, false, Some(song.clone())))),
            ("tour-tabs", {
                let playing = Some(song.clone());
                let page = Scene { playing, strip: 1.0, ..empty(LIP) };
                toured(Stop::Tabs, settle(edge, Some(Tab::Music), None, page))
            }),
            ("tour-shelf", toured(Stop::Shelf, shelf(0, false))),
            ("tour-quick", toured(Stop::Quick, scene(Look::Floating, false, None))),
            ("tour-done", toured(Stop::Done, scene(edge, false, None))),
        ];
        let mut edges = Vec::new();
        for &e in &Edge::ALL[1..] {
            let with = |open| with_timer(edge, open, Some(song.clone()));
            let page = player(edge, song.clone(), None);
            let far = Pose { gap: 0.0, ..e.hung(moved_to(e, page.clone()).pose) };
            let mut slime = Slime::default();
            slime.hold(18.0);
            (0..200).for_each(|_| slime.step(0.005));
            let bent = slime.splash(far, SPREAD[e.sideways() as usize]);
            let tour = {
                let s = moved_to(e, scene(edge, false, None));
                let to = island::setup::tour::spots(Stop::Open, s.view, s.pose, e);
                let mut s = toured(Stop::Open, s);
                let t = s.tour.as_mut().unwrap();
                (t.says, t.ring) = (to.says, to.ring);
                s
            };
            let handle = Scene { handle: (1.0, 1.0), ..page.clone() };
            let float = with_timer(float, None, Some(song.clone()));
            for (name, s) in [
                ("lip", scene(edge, false, None)),
                ("two", with(None)),
                ("joined", joined(with(None), edge)),
                ("float", float),
                ("open", handle),
                ("held", Scene { bent, ..page }),
            ] {
                edges.push((format!("edge-{}-{name}", e.word()), e, moved_to(e, s)));
            }
            edges.push((format!("edge-{}-tour", e.word()), e, tour));
        }
        std::fs::create_dir_all("pictures").unwrap();
        // PICS=compact draws only those with that in their name
        let only = std::env::var("PICS").unwrap_or_default();
        let views = views.into_iter().chain(calendar(edge));
        let views = views.map(|(name, s)| (name.to_string(), Edge::Top, s)).chain(edges);
        for (name, edge, scene) in views.filter(|(n, ..)| n.contains(&only)) {
            Tab::with(|t| t.is_usual() || name.starts_with("tabs-many"));
            let mut c = canvas_at(edge, 2.0);
            c.draw_both(&scene).unwrap();
            // over a light wallpaper, shadow first, as the screen would show it
            let out = as_file(&mut [&mut c.shadow, &mut c.island], [216, 200, 190]);
            std::fs::write(format!("pictures/view-{name}.bmp"), out).unwrap();
        }
    }

    /// Turned back, all of them look the same.
    #[test]
    fn it_hangs_from_every_edge() {
        let second = || Some(Second::Timer(Timer::minutes(5, 0.0).face(48.0)));
        let square = Pose { width: 40.0, height: 40.0, radius: 18.0, shoulder: 12.0, gap: 0.0 };
        let afloat = Pose { shoulder: -18.0, gap: 8.0, ..square };
        let own = Side { x: 66.0, width: 40.0, height: 40.0 };
        let two = Scene { sides: [own; 2], second: second(), seen: [0.0; 33], ..empty(square) };
        for scene in [empty(LIP), empty(afloat), two] {
            let mut top = canvas(1.0);
            // what's written on them isn't turned
            let plain = Scene { second: None, ..scene.clone() };
            top.draw_both(&plain).unwrap();
            for edge in [Edge::Bottom, Edge::Left, Edge::Right] {
                let mut c = canvas_at(edge, 1.0);
                c.draw_both(&moved_to(edge, plain.clone())).unwrap();
                let SIZE { cx, cy } = c.island.size;
                for (along, deep) in (-120..120).flat_map(|a| (0..70).map(move |d| (a, d))) {
                    let (x, y) = match edge {
                        Edge::Bottom => (cx / 2 + along, cy - 1 - deep),
                        Edge::Left => (deep, cy / 2 + along),
                        _ => (cx - 1 - deep, cy / 2 + along),
                    };
                    let at = |c: &Sheet, x: i32, y: i32| unsafe {
                        (*c.bits.add((y * c.size.cx + x) as usize))[3] as i32
                    };
                    let from = top.island.size.cx / 2 + along;
                    for (a, b) in [(&top.island, &c.island), (&top.shadow, &c.shadow)] {
                        let (a, b) = (at(a, from, deep), at(b, x, y));
                        // round corners aren't smoothed the same way from below
                        assert!((a - b).abs() < 40, "{edge:?} at {along}, {deep}: {a} and {b}");
                    }
                    // and a pixel is known for where it is
                    let (a, d) = c.hung(x, y);
                    assert!((a - along as f32).abs() <= 0.5 && d == deep as f32);
                }
            }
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

    #[test]
    fn it_looks_the_same_without_the_graphics_card() {
        let song = Some(playing("Low Tide", Some(cover()), Some(214.0)));
        let s = coloured(scene(Look::Edge, true, song), cover().palette());
        let mut c = canvas(1.5);
        let mut looks = |software| {
            c.in_software(software);
            c.draw_both(&s).unwrap();
            c.island.pixels().to_vec()
        };
        let (with, without, again) = (looks(false), looks(true), looks(false));
        let differ = |a: &[[u8; 4]], b: &[[u8; 4]]| {
            let far = |(a, b): (&[u8; 4], &[u8; 4])| (0..4).any(|i| a[i].abs_diff(b[i]) > 48);
            a.iter().zip(b).filter(|p| far(*p)).count()
        };
        let drawn = with.iter().filter(|p| p[3] > 0).count();
        // letters and edges may be a little softer or harder
        assert!(differ(&with, &without) * 100 < drawn, "{} of {drawn}", differ(&with, &without));
        assert_eq!(differ(&with, &again), 0);
    }

    /// How long a frame takes: cargo test --release frame_time -- --ignored --nocapture
    #[test]
    #[ignore]
    fn frame_hour() {
        let song = || Some(playing("Low Tide", Some(cover()), Some(214.0)));
        for (scale, software) in [1.0, 1.5, 2.0].into_iter().flat_map(|s| [(s, false), (s, true)]) {
            let mut c = canvas(scale);
            c.in_software(software);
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
                s.playing.as_mut().unwrap().bars = bars(i as f64 / 30.0, 1.0).to_vec();
            });
            let palette = cover().palette();
            let flowing = time(coloured(scene(Look::Edge, true, song()), palette), |s, i| {
                s.playing.as_mut().unwrap().wave = wave(i as f64 / 30.0, 1.0).to_vec();
                s.flow.as_mut().unwrap().time = i / 30.0;
            });
            println!(
                "scaled {scale}, software {software}: {opening:.2} ms opening, {dancing:.2} ms dancing, {flowing:.2} ms flowing"
            );
        }
    }
}
