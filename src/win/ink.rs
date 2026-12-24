//! What's written and drawn on the island. Its background is one solid colour,
//! so anything faded is simply a colour closer to that.

use std::mem::ManuallyDrop;

use island::brain::View;
use island::motion::{Art, Pose};
use island::player::{Button, Hit, Layout, VOLUME_BAR, WIDTH, timer_button};
use island::power::Power;
use island::song::{Colour, Song, clock};
use island::timer::Face;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::{BOOL, HSTRING, Interface, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use super::sound::Volume;

pub const BLACK: Colour = [0.04, 0.04, 0.043];
const WHITE: Colour = [1.0, 1.0, 1.0];
const GREY: Colour = [0.663, 0.663, 0.69];
const GROOVE: Colour = [0.173, 0.173, 0.188];
const TILE: Colour = [0.122, 0.122, 0.133];
const AMBER: Colour = [1.0, 0.694, 0.29];
const DARK_AMBER: Colour = [0.227, 0.165, 0.071];
const GREEN: Colour = [0.42, 0.85, 0.55];
const RED: Colour = [1.0, 0.49, 0.455];

/// Everything there is to see. When it's the same as before, nothing is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub pose: Pose,
    pub art: Art,
    /// The shape is moving, so its content may stick out.
    pub moving: bool,
    /// How visible each view is, from 0 to 1, by its slot.
    pub seen: [f32; View::COUNT],
    /// The same for the timer next to the song.
    pub beside: f32,
    pub playing: Option<Playing>,
    pub timer: Option<Face>,
    pub volume: Option<Volume>,
    pub power: Option<Power>,
    /// What the pointer is on, and whether the button is down on it.
    pub hover: Option<Hit>,
    pub pressed: bool,
}

impl Scene {
    fn over(&self, b: Button) -> bool {
        self.hover == Some(Hit::Button(b))
    }

    fn over_bar(&self) -> bool {
        matches!(self.hover, Some(Hit::Bar(_)))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Playing {
    pub what: Song,
    /// Seconds into the song and the part of the bar that's filled, 0 to 1.
    pub position: f32,
    pub part: f32,
    pub bars: [f32; 5],
    /// Fades in the title and cover of a new song.
    pub fresh: f32,
}

struct Texts {
    title: IDWriteTextFormat,
    small_title: IDWriteTextFormat,
    artist: IDWriteTextFormat,
    time: IDWriteTextFormat,
    time_right: IDWriteTextFormat,
    note: IDWriteTextFormat,
    hint: IDWriteTextFormat,
    big: IDWriteTextFormat,
    label: IDWriteTextFormat,
    number: IDWriteTextFormat,
}

/// The cover at the size it's drawn, so it stays sharp.
struct Print {
    cover: u64,
    side: usize,
    bitmap: ID2D1Bitmap,
}

pub struct Ink {
    factory: ID2D1Factory,
    /// What a moving shape's content is cut to. Has to outlive the drawing.
    mask: Option<(ID2D1Layer, Option<ID2D1Geometry>)>,
    prints: [Option<Print>; 2],
    round: ID2D1StrokeStyle,
    texts: Texts,
}

/// Paints with one brush in one place.
struct Pen<'a> {
    ink: &'a Ink,
    t: &'a ID2D1RenderTarget,
    brush: ID2D1SolidColorBrush,
    see: f32,
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F { left, top, right, bottom }
}

fn mix(from: Colour, to: Colour, part: f32) -> Colour {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * part)
}

fn solid(c: Colour) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: 1.0 }
}

/// First `inner`, then `outer`.
fn then(inner: Matrix3x2, o: Matrix3x2) -> Matrix3x2 {
    Matrix3x2 {
        m11: inner.m11 * o.m11,
        m12: 0.0,
        m21: 0.0,
        m22: inner.m22 * o.m22,
        m31: inner.m31 * o.m11 + o.m31,
        m32: inner.m32 * o.m22 + o.m32,
    }
}

fn stretch(by: f32, x: f32, y: f32) -> Matrix3x2 {
    Matrix3x2 { m11: by, m12: 0.0, m21: 0.0, m22: by, m31: x, m32: y }
}

impl Ink {
    pub fn new(factory: &ID2D1Factory) -> Result<Self> {
        unsafe {
            let round = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    miterLimit: 1.0,
                    ..Default::default()
                },
                None,
            )?;
            Ok(Self {
                factory: factory.clone(),
                mask: None,
                prints: [None, None],
                round,
                texts: Texts::new()?,
            })
        }
    }

    /// The graphics driver restarted, and took the pictures with it.
    pub fn forget(&mut self) {
        self.mask = None;
        self.prints = [None, None];
    }

    /// `world` places units on the screen's pixels, `scale` of them to a unit.
    /// `middle` is the middle of the island in units.
    pub fn draw(
        &mut self,
        t: &ID2D1RenderTarget,
        shape: &ID2D1PathGeometry,
        scene: &Scene,
        world: Matrix3x2,
        middle: f32,
    ) -> Result<()> {
        unsafe {
            let brush = t.CreateSolidColorBrush(&solid(BLACK), None)?;
            t.SetTransform(&world);
            t.FillGeometry(shape, &brush, None);
            if scene.seen.iter().all(|s| *s <= 0.0) {
                return Ok(());
            }
            if let Some(p) = &scene.playing {
                self.print(t, p, world.m11)?;
            }
            t.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            // only what's inside these bounds gets wiped the next time
            let Pose { width, height, gap, .. } = scene.pose;
            let bounds = rect(middle - width / 2.0, gap, middle + width / 2.0, gap + height);
            t.PushAxisAlignedClip(&bounds, D2D1_ANTIALIAS_MODE_ALIASED);
            self.mask = None;
            if scene.moving {
                let layer = t.CreateLayer(None)?;
                let mask = D2D1_LAYER_PARAMETERS {
                    contentBounds: rect(-1e6, -1e6, 1e6, 1e6),
                    geometricMask: ManuallyDrop::new(Some(shape.cast()?)),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: stretch(1.0, 0.0, 0.0),
                    opacity: 1.0,
                    ..Default::default()
                };
                t.PushLayer(&mask, &layer);
                self.mask = Some((layer, ManuallyDrop::into_inner(mask.geometricMask)));
            }
            let mut pen = Pen { ink: self, t, brush, see: 1.0 };
            let done = pen.contents(scene, world, middle);
            if self.mask.is_some() {
                t.PopLayer();
            }
            t.PopAxisAlignedClip();
            done
        }
    }

    /// Makes sure both sizes of the cover are ready.
    fn print(&mut self, t: &ID2D1RenderTarget, playing: &Playing, scale: f32) -> Result<()> {
        let Some(cover) = &playing.what.cover else { return Ok(()) };
        for (slot, units) in self.prints.iter_mut().zip([28.0, 72.0]) {
            let side = ((units * scale).round() as usize).clamp(1, cover.side);
            if slot.as_ref().is_some_and(|p| p.cover == cover.id && p.side == side) {
                continue;
            }
            let (_, pixels) = cover.shrunk(side);
            let size = D2D_SIZE_U { width: side as u32, height: side as u32 };
            let kind = D2D1_BITMAP_PROPERTIES {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.0,
                dpiY: 96.0,
            };
            let data = Some(pixels.as_ptr().cast());
            let bitmap = unsafe { t.CreateBitmap(size, data, side as u32 * 4, &kind)? };
            *slot = Some(Print { cover: cover.id, side, bitmap });
        }
        Ok(())
    }
}

impl Pen<'_> {
    fn contents(&mut self, scene: &Scene, world: Matrix3x2, middle: f32) -> Result<()> {
        let Pose { width, height, gap, .. } = scene.pose;
        // each view keeps its own size in the middle of the changing shape, and
        // arrives slightly smaller
        let place = |w: f32, h: f32, top: f32, seen: f32| {
            let zoom = 0.92 + 0.08 * seen;
            let x = middle - w / 2.0 + w / 2.0 * (1.0 - zoom);
            then(stretch(zoom, x, top + h / 2.0 * (1.0 - zoom)), world)
        };
        let texts = &self.ink.texts;
        let seen = |v: View| scene.seen[v.slot()];
        let world_at = |m: Matrix3x2| unsafe { self.t.SetTransform(&m) };
        if seen(View::Nothing) > 0.0 {
            self.see = seen(View::Nothing);
            world_at(place(270.0, 76.0, gap, self.see));
            self.text("Nothing playing", &texts.note, WHITE, rect(0.0, 15.0, 270.0, 39.0));
            let hint = "Start something in any app";
            self.text(hint, &texts.hint, GREY, rect(0.0, 38.0, 270.0, 58.0));
        }
        if let (Some(v), true) = (&scene.volume, seen(View::Volume) > 0.0) {
            self.see = seen(View::Volume);
            world_at(place(304.0, 46.0, gap, self.see));
            self.volume(v, scene.over_bar())?;
        }
        if let (Some(p), true) = (&scene.power, seen(View::Power) > 0.0) {
            self.see = seen(View::Power);
            world_at(place(222.0, 40.0, gap, self.see));
            self.power(p);
        }
        if let Some(face) = &scene.timer {
            if seen(View::Timer) > 0.0 {
                self.see = seen(View::Timer);
                world_at(place(124.0, 40.0, gap + (height - 40.0) / 2.0, self.see));
                self.ring(face, 22.0, 20.0)?;
                self.text(&face.text, &texts.number, AMBER, rect(38.0, 0.0, 108.0, 40.0));
            }
            if seen(View::TimerOpen) > 0.0 {
                self.see = seen(View::TimerOpen);
                world_at(place(350.0, 92.0, gap, self.see));
                self.open_timer(face, scene);
            }
        }
        let Some(p) = &scene.playing else { return Ok(()) };
        let (song, player) = (seen(View::Song { timer: false }), scene.seen[2]);
        if song > 0.0 {
            // keeps to the left edge, so it doesn't jump when the timer joins it
            let zoom = 0.92 + 0.08 * song;
            let (left, top) = (middle - width / 2.0, gap + height / 2.0 - 20.0 * zoom);
            world_at(then(stretch(zoom, left, top), world));
            self.see = song;
            self.song(p);
            if let Some(face) = &scene.timer {
                self.see = song * scene.beside;
                self.pill(GROOVE, rect(268.0, 12.0, 269.0, 28.0));
                self.ring(face, 288.0, 20.0)?;
                self.text(&face.text, &texts.number, AMBER, rect(298.0, 0.0, 340.0, 40.0));
            }
        }
        if player > 0.0 {
            let layout = Layout { length: p.what.timeline.map(|t| t.length) };
            world_at(place(WIDTH, layout.height(), gap, player));
            self.see = player;
            self.player(p, layout, scene)?;
        }
        world_at(world);
        self.see = song.max(player);
        let art = scene.art;
        if self.see > 0.0 {
            self.cover(p, middle - width / 2.0 + art.x, gap + art.y, art.side)?;
        }
        Ok(())
    }

    fn volume(&self, v: &Volume, over: bool) -> Result<()> {
        let level = if v.muted { 0.0 } else { v.percent as f32 / 100.0 };
        let line = |x1: f32, y1: f32, x2: f32, y2: f32| unsafe {
            let (from, to) = (Vector2 { x: x1, y: y1 }, Vector2 { x: x2, y: y2 });
            self.t.DrawLine(from, to, self.colour(WHITE), 1.7, &self.ink.round);
        };
        // the speaker, then its waves or a cross
        let edge =
            [(20.0, 20.5), (23.0, 20.5), (27.0, 17.0), (27.0, 29.0), (23.0, 25.5), (20.0, 25.5)];
        self.shape(&edge, 1.6, WHITE)?;
        if level <= 0.0 {
            line(31.5, 20.5, 36.5, 25.5);
            line(36.5, 20.5, 31.5, 25.5);
        } else {
            let side = std::f32::consts::FRAC_PI_2;
            for (r, from) in [(4.5, 0.0), (9.0, 0.45)] {
                if level > from {
                    self.arc(27.0, 23.0, r, side - 0.8, side + 0.8, 1.7, WHITE)?;
                }
            }
        }
        let (left, right, y) = VOLUME_BAR;
        let half = if over { 5.0 } else { 4.0 };
        self.pill(GROOVE, rect(left, y - half, right, y + half));
        if level > 0.0 {
            let to = (left + (right - left) * level).max(left + 2.0 * half);
            self.pill(WHITE, rect(left, y - half, to, y + half));
        }
        let number = if v.muted { "Off".into() } else { v.percent.to_string() };
        self.text(&number, &self.ink.texts.number, WHITE, rect(250.0, 0.0, 286.0, 46.0));
        Ok(())
    }

    /// A shape with corners, softened by an outline of the same colour.
    fn shape(&self, corners: &[(f32, f32)], soft: f32, c: Colour) -> Result<()> {
        let at = |i: usize| Vector2 { x: corners[i].0, y: corners[i].1 };
        unsafe {
            let path = self.ink.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(at(0), D2D1_FIGURE_BEGIN_FILLED);
            (1..corners.len()).for_each(|i| sink.AddLine(at(i)));
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            let brush = self.colour(c);
            self.t.FillGeometry(&path, brush, None);
            self.t.DrawGeometry(&path, brush, soft, &self.ink.round);
        }
        Ok(())
    }

    fn power(&self, p: &Power) {
        let c = if p.plugged {
            GREEN
        } else if p.low() {
            RED
        } else {
            WHITE
        };
        self.rounded(mix(BLACK, c, 0.45), rect(16.0, 13.0, 42.0, 27.0), 4.0);
        self.rounded(BLACK, rect(17.5, 14.5, 40.5, 25.5), 2.8);
        self.rounded(mix(BLACK, c, 0.45), rect(43.0, 17.5, 45.0, 22.5), 1.0);
        let to = 19.0 + 20.0 * (p.percent as f32 / 100.0).max(0.1);
        self.rounded(c, rect(19.0, 16.0, to, 24.0), 1.6);
        self.text(&p.words(), &self.ink.texts.small_title, WHITE, rect(56.0, 0.0, 216.0, 40.0));
    }

    /// Part of a circle, in radians clockwise from the top.
    #[allow(clippy::too_many_arguments)]
    fn arc(&self, x: f32, y: f32, r: f32, from: f32, to: f32, wide: f32, c: Colour) -> Result<()> {
        // curves of at most a quarter each, which can't be told from the real thing
        let parts = ((to - from) / std::f32::consts::FRAC_PI_2).ceil().max(1.0);
        let step = (to - from) / parts;
        let reach = r * 4.0 / 3.0 * (step / 4.0).tan();
        let at = |angle: f32, along: f32| Vector2 {
            x: x + r * angle.sin() + along * angle.cos(),
            y: y - r * angle.cos() + along * angle.sin(),
        };
        unsafe {
            let path = self.ink.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(at(from, 0.0), D2D1_FIGURE_BEGIN_HOLLOW);
            for i in 0..parts as i32 {
                let (a, b) = (from + step * i as f32, from + step * (i + 1) as f32);
                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: at(a, reach),
                    point2: at(b, -reach),
                    point3: at(b, 0.0),
                });
            }
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            self.t.DrawGeometry(&path, self.colour(c), wide, &self.ink.round);
        }
        Ok(())
    }

    /// What's left of the time, as part of a circle.
    fn ring(&self, face: &Face, x: f32, y: f32) -> Result<()> {
        const R: f32 = 8.0;
        let whole = D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: R, radiusY: R };
        unsafe {
            self.t.DrawEllipse(&whole, self.colour(mix(BLACK, AMBER, 0.27)), 2.8, None);
            let part = face.part.clamp(0.0, 0.9999);
            if part <= 0.0 {
                return Ok(());
            }
            self.arc(x, y, R, 0.0, part * std::f32::consts::TAU, 2.8, AMBER)?;
        }
        Ok(())
    }

    fn open_timer(&self, face: &Face, scene: &Scene) {
        let texts = &self.ink.texts;
        let label =
            if face.rang { "Time’s up".into() } else { format!("{} minute timer", face.minutes) };
        self.text(&label, &texts.artist, GREY, rect(20.0, 16.0, 160.0, 36.0));
        self.text(&face.text, &texts.big, AMBER, rect(20.0, 35.0, 164.0, 77.0));
        for (b, words, back, ink) in [
            (Button::AddMinute, "+1 min", DARK_AMBER, [1.0, 0.78, 0.486]),
            (Button::StopTimer, "Stop", GROOVE, WHITE),
        ] {
            let (left, right) = timer_button(b);
            let lift = if scene.over(b) { 0.1 } else { 0.0 };
            let give = if scene.over(b) && scene.pressed { 2.0 } else { 0.0 };
            let place = rect(left + give, 24.0 + give, right - give, 68.0 - give);
            self.pill(mix(back, WHITE, lift), place);
            self.text(words, &texts.label, ink, place);
        }
    }

    fn colour(&self, c: Colour) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&solid(mix(BLACK, c, self.see))) };
        &self.brush
    }

    fn text(&self, words: &str, format: &IDWriteTextFormat, c: Colour, r: D2D_RECT_F) {
        let words: Vec<u16> = words.encode_utf16().collect();
        let options = D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
        let measure = DWRITE_MEASURING_MODE_NATURAL;
        unsafe { self.t.DrawText(&words, format, &r, self.colour(c), options, measure) };
    }

    fn pill(&self, c: Colour, r: D2D_RECT_F) {
        let radius = ((r.right - r.left) / 2.0).min((r.bottom - r.top) / 2.0);
        self.rounded(c, r, radius);
    }

    fn rounded(&self, c: Colour, rect: D2D_RECT_F, radius: f32) {
        let r = D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius };
        unsafe { self.t.FillRoundedRectangle(&r, self.colour(c)) };
    }

    fn song(&mut self, p: &Playing) {
        let seen = self.see;
        self.see = seen * p.fresh;
        self.text(&p.what.title, &self.ink.texts.small_title, WHITE, rect(46., 0., 217., 40.));
        self.see = seen;
        for (i, bar) in p.bars.iter().enumerate() {
            let (x, half) = (229.0 + 6.0 * i as f32, 9.0 * bar);
            self.pill(p.what.accent, rect(x, 20.0 - half, x + 3.0, 20.0 + half));
        }
    }

    fn player(&mut self, p: &Playing, layout: Layout, scene: &Scene) -> Result<()> {
        let texts = &self.ink.texts;
        let seen = self.see;
        self.see = seen * p.fresh;
        if p.what.artist.is_empty() {
            self.text(&p.what.title, &texts.title, WHITE, rect(108.0, 20.0, 380.0, 92.0));
        } else {
            self.text(&p.what.title, &texts.title, WHITE, rect(108.0, 31.0, 380.0, 57.0));
            self.text(&p.what.artist, &texts.artist, GREY, rect(108.0, 57.0, 380.0, 79.0));
        }
        self.see = seen;
        if let Some((left, right, y)) = layout.bar() {
            let half = if scene.over_bar() { 4.0 } else { 3.0 };
            self.pill(GROOVE, rect(left, y - half, right, y + half));
            let to = left + (right - left) * p.part;
            // the round end needs some length to be round
            self.pill(p.what.accent, rect(left, y - half, to.max(left + 2.0 * half), y + half));
            let length = clock(layout.length.unwrap_or(0.0));
            self.text(&clock(p.position), &texts.time, GREY, rect(20., y - 10., left, y + 10.));
            let end = rect(right, y - 10.0, WIDTH - 20.0, y + 10.0);
            self.text(&length, &texts.time_right, GREY, end);
        }
        for (button, can) in [
            (Button::Previous, p.what.previous),
            (Button::Toggle, p.what.toggle),
            (Button::Next, p.what.next),
        ] {
            let (x, y, r) = layout.button(button);
            let over = can && scene.over(button);
            if over {
                self.rounded(TILE, rect(x - r, y - r, x + r, y + r), r);
            }
            let c = if can { WHITE } else { mix(BLACK, WHITE, 0.3) };
            let press = if over && scene.pressed { 0.86 } else { 1.0 };
            self.icon(button, p.what.playing, c, x, y, press)?;
        }
        Ok(())
    }

    fn icon(&self, b: Button, playing: bool, c: Colour, x: f32, y: f32, by: f32) -> Result<()> {
        // a triangle from its flat side to its tip, with softened corners
        let triangle = |flat: f32, tip: f32, half: f32| {
            let corner = |dx: f32, dy: f32| (x + dx * by, y + dy * by);
            let corners = [corner(flat, -half), corner(tip, 0.0), corner(flat, half)];
            self.shape(&corners, 2.2 * by, c)
        };
        match b {
            Button::Toggle if playing => {
                for dx in [-8.0, 2.0] {
                    let (l, t) = (x + dx * by, y - 10.0 * by);
                    self.rounded(c, rect(l, t, l + 6.0 * by, t + 20.0 * by), 1.6 * by);
                }
                Ok(())
            }
            Button::Toggle => triangle(-5.6, 8.4, 8.2),
            Button::Next => triangle(-8.6, -0.8, 5.4).and_then(|()| triangle(1.4, 9.2, 5.4)),
            _ => triangle(8.6, 0.8, 5.4).and_then(|()| triangle(-1.4, -9.2, 5.4)),
        }
    }

    fn cover(&mut self, p: &Playing, x: f32, y: f32, side: f32) -> Result<()> {
        let place = rect(x, y, x + side, y + side);
        let radius = side * 0.22;
        // the largest side is the open one; anything on the way down uses it too
        let print = &self.ink.prints[(side > 36.0) as usize];
        let print = print.as_ref().filter(|b| Some(b.cover) == p.what.cover.as_ref().map(|c| c.id));
        if print.is_none() || p.fresh < 1.0 {
            self.rounded(GROOVE, place, radius);
            let u = side / 28.0;
            let (cx, cy) = (x + side / 2.0, y + side / 2.0);
            let at = |dx: f32, dy: f32| Vector2 { x: cx + dx * u, y: cy + dy * u };
            unsafe {
                let brush = self.colour(p.what.accent);
                let head =
                    D2D1_ELLIPSE { point: at(-1.6, 4.4), radiusX: 3.0 * u, radiusY: 2.5 * u };
                self.t.FillEllipse(&head, brush);
                self.t.DrawLine(at(0.7, 4.2), at(0.7, -6.2), brush, 1.5 * u, &self.ink.round);
                self.t.DrawLine(at(0.7, -6.2), at(4.6, -3.6), brush, 1.5 * u, &self.ink.round);
            }
        }
        let Some(print) = print else { return Ok(()) };
        unsafe {
            let by = side / print.side as f32;
            let brush = self.t.CreateBitmapBrush(
                &print.bitmap,
                Some(&D2D1_BITMAP_BRUSH_PROPERTIES {
                    extendModeX: D2D1_EXTEND_MODE_CLAMP,
                    extendModeY: D2D1_EXTEND_MODE_CLAMP,
                    interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                }),
                Some(&D2D1_BRUSH_PROPERTIES {
                    opacity: self.see * p.fresh,
                    transform: stretch(by, x, y),
                }),
            )?;
            let r = D2D1_ROUNDED_RECT { rect: place, radiusX: radius, radiusY: radius };
            self.t.FillRoundedRectangle(&r, &brush);
        }
        Ok(())
    }
}

impl Texts {
    fn new() -> Result<Self> {
        unsafe {
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            // Windows 11 has a newer cut of its font
            let mut fonts = None;
            write.GetSystemFontCollection(&mut fonts, false)?;
            let (mut at, mut there) = (0, BOOL(0));
            if let Some(f) = &fonts {
                f.FindFamilyName(w!("Segoe UI Variable Text"), &mut at, &mut there)?;
            }
            let family =
                HSTRING::from(if there.as_bool() { "Segoe UI Variable Text" } else { "Segoe UI" });
            let make = |size: f32, weight, align| -> Result<IDWriteTextFormat> {
                let normal = (DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
                let f = write.CreateTextFormat(
                    &family,
                    None,
                    weight,
                    normal.0,
                    normal.1,
                    size,
                    w!(""),
                )?;
                f.SetTextAlignment(align)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                let dots = write.CreateEllipsisTrimmingSign(&f)?;
                let trim = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                };
                f.SetTrimming(&trim, &dots)?;
                Ok(f)
            };
            let (left, middle, right) = (
                DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            );
            Ok(Self {
                title: make(17.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, left)?,
                small_title: make(14.0, DWRITE_FONT_WEIGHT_MEDIUM, left)?,
                artist: make(14.0, DWRITE_FONT_WEIGHT_NORMAL, left)?,
                time: make(12.0, DWRITE_FONT_WEIGHT_NORMAL, left)?,
                time_right: make(12.0, DWRITE_FONT_WEIGHT_NORMAL, right)?,
                note: make(15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, middle)?,
                hint: make(13.0, DWRITE_FONT_WEIGHT_NORMAL, middle)?,
                big: make(32.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, left)?,
                label: make(14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, middle)?,
                number: make(14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, right)?,
            })
        }
    }
}
