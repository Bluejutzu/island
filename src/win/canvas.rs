//! Draws the outline with Direct2D into memory, then hands it to a layered window.

use island::motion::Pose;
use island::outline::{Outline, Segment, outline};
use windows::Win32::Foundation::{COLORREF, D2DERR_RECREATE_TARGET, HWND, POINT, RECT, SIZE};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow};
use windows::core::{Error, Result};
use windows_numerics::{Matrix3x2, Vector2};

use super::screens::Screen;
use super::window::Windows;

/// Room for the open island, its bounce and its shadow, in units of 1/96 inch.
const ROOM: (f32, f32) = (560.0, 220.0);
const INK: D2D1_COLOR_F = D2D1_COLOR_F { r: 0.04, g: 0.04, b: 0.043, a: 1.0 };

/// The shadow is this many faint outlines, each wider than the last.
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

    /// Takes away whatever `other` covers.
    fn cut_out(&mut self, other: &mut Sheet) {
        for (mine, theirs) in self.pixels().iter_mut().zip(other.pixels()) {
            let keep = 255 - theirs[3] as u32;
            if keep < 255 {
                *mine = mine.map(|v| (v as u32 * keep / 255) as u8);
            }
        }
    }

    fn give_to(&self, window: HWND, at: POINT) -> Result<()> {
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
            ..Default::default()
        };
        unsafe {
            UpdateLayeredWindow(
                window,
                None,
                Some(&at),
                Some(&self.size),
                Some(self.dc),
                Some(&POINT::default()),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
        }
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
    target: Option<ID2D1DCRenderTarget>,
    round: ID2D1StrokeStyle,
    island: Sheet,
    shadow: Sheet,
    screen: Screen,
}

impl Canvas {
    pub fn new(screen: Screen) -> Result<Self> {
        unsafe {
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let round = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    ..Default::default()
                },
                None,
            )?;
            let size = Self::size(&screen);
            let (island, shadow) = (Sheet::new(size)?, Sheet::new(size)?);
            Ok(Self { factory, target: None, round, island, shadow, screen })
        }
    }

    fn size(screen: &Screen) -> SIZE {
        let px = |v: f32| (v * screen.scale).ceil() as i32;
        // the same parity as the screen, so the middle falls on the middle
        let odd = (screen.area[2] - screen.area[0]) & 1;
        SIZE { cx: (px(ROOM.0) & !1) + odd, cy: px(ROOM.1) }
    }

    pub fn move_to(&mut self, screen: Screen) -> Result<()> {
        let size = Self::size(&screen);
        if size != self.island.size {
            self.island = Sheet::new(size)?;
            self.shadow = Sheet::new(size)?;
        }
        self.screen = screen;
        Ok(())
    }

    pub fn paint(&mut self, pose: Pose, windows: &Windows) -> Result<()> {
        match self.try_paint(pose, windows) {
            // the graphics driver restarted: start over once
            Err(e) if e.code() == D2DERR_RECREATE_TARGET => {
                self.target = None;
                self.try_paint(pose, windows)
            }
            other => other,
        }
    }

    fn try_paint(&mut self, pose: Pose, windows: &Windows) -> Result<()> {
        self.draw_both(pose)?;
        let (size, area) = (self.island.size, &self.screen.area);
        let at = POINT { x: (area[0] + area[2] - size.cx) / 2, y: area[1] };
        self.shadow.give_to(windows.shadow, at)?;
        self.island.give_to(windows.island, at)
    }

    fn draw_both(&mut self, pose: Pose) -> Result<()> {
        let target = match &self.target {
            Some(t) => t.clone(),
            None => {
                let t = unsafe { self.factory.CreateDCRenderTarget(&properties())? };
                self.target.insert(t).clone()
            }
        };
        let size = self.island.size;
        let middle = size.cx as f32 / 2.0 / self.screen.scale;
        let shape = self.geometry(&outline(pose, middle, 0.0))?;
        self.draw(&target, &self.shadow, |t| unsafe {
            let ink =
                t.CreateSolidColorBrush(&D2D1_COLOR_F { r: 0.0, g: 0.0, b: 0.0, a: 0.032 }, None)?;
            t.SetTransform(&self.placed(SHADOW_DROP));
            // a thin island throws a shorter shadow
            let reach = SHADOW_REACH * (pose.height / 40.0).clamp(0.35, 1.0);
            for ring in 1..=SHADOW_RINGS {
                let width = 2.0 * reach * ring as f32 / SHADOW_RINGS as f32;
                t.DrawGeometry(&shape, &ink, width, &self.round);
            }
            Ok(())
        })?;
        self.draw(&target, &self.island, |t| unsafe {
            let ink = t.CreateSolidColorBrush(&INK, None)?;
            t.SetTransform(&self.placed(0.0));
            t.FillGeometry(&shape, &ink, None);
            Ok(())
        })?;
        self.shadow.cut_out(&mut self.island);
        Ok(())
    }

    fn placed(&self, down: f32) -> Matrix3x2 {
        let s = self.screen.scale;
        Matrix3x2 { m11: s, m12: 0.0, m21: 0.0, m22: s, m31: 0.0, m32: down * s }
    }

    fn draw(
        &self,
        target: &ID2D1DCRenderTarget,
        sheet: &Sheet,
        with: impl FnOnce(&ID2D1DCRenderTarget) -> Result<()>,
    ) -> Result<()> {
        unsafe {
            target.BindDC(
                sheet.dc,
                &RECT { left: 0, top: 0, right: sheet.size.cx, bottom: sheet.size.cy },
            )?;
            target.BeginDraw();
            target.Clear(Some(&D2D1_COLOR_F::default()));
            let drawn = with(target);
            target.EndDraw(None, None)?;
            drawn
        }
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

    const OPEN: Pose = Pose { width: 360.0, height: 120.0, radius: 34.0, shoulder: 22.0, gap: 0.0 };

    fn drawn(scale: f32, pose: Pose) -> Canvas {
        let area = [0, 0, 1920, 1080];
        let mut c = Canvas::new(Screen { name: String::new(), area, scale, main: true }).unwrap();
        c.draw_both(pose).unwrap();
        c
    }

    /// Opacity at a point given in units, measured from the middle of the top edge.
    fn opacity(c: &Canvas, sheet: &Sheet, x: f32, y: f32) -> u8 {
        let s = c.screen.scale;
        let (x, y) = (sheet.size.cx / 2 + (x * s) as i32, (y * s) as i32);
        assert!(x >= 0 && x < sheet.size.cx && y >= 0 && y < sheet.size.cy);
        unsafe { (*sheet.bits.add((y * sheet.size.cx + x) as usize))[3] }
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
        assert!(at(128.0) < 90);
        assert_eq!(at(160.0), 0);
        // never darkens the island, whichever window is in front
        assert_eq!((at(5.0), at(60.0), at(115.0)), (0, 0, 0));
    }

    #[test]
    fn drawing_again_leaves_nothing_behind() {
        let mut c = drawn(1.0, OPEN);
        c.draw_both(Pose { width: 104.0, height: 12.0, radius: 7.0, shoulder: 5.0, gap: 0.0 })
            .unwrap();
        assert_eq!(opacity(&c, &c.island, 0.0, 60.0), 0);
        assert_eq!(opacity(&c, &c.shadow, 0.0, 128.0), 0);
    }

    /// How long a frame takes: cargo test --release -- --ignored --nocapture
    #[test]
    #[ignore]
    fn frame_time() {
        for scale in [1.0, 1.5, 2.0] {
            let mut c = drawn(scale, OPEN);
            let start = std::time::Instant::now();
            for i in 0..200 {
                c.draw_both(Pose { width: 300.0 + i as f32 / 4.0, ..OPEN }).unwrap();
            }
            println!("scaled {scale}: {:.2} ms a frame", start.elapsed().as_secs_f32() * 5.0);
        }
    }
}
