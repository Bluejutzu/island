//! How busy the PC is, on cards with graphs or like in a terminal.

use island::pc::load::{Close, LOOKS, Past, Trace, lasting, part, room, share};
use island::setup::settings::Gauges;
use island::shape::places::Monitor;

use super::*;

/// What stands for each of them, easy to tell apart also for the colour-blind.
const CPU: Paint = [0.2, 0.549, 0.929, 1.0];
const RAM: Paint = [0.906, 0.4, 0.141, 1.0];
const DISK: Paint = [0.0, 0.659, 0.533, 1.0];
const NET: Paint = [0.824, 0.557, 0.02, 1.0];

/// The terminal's own: behind everything, from little to a lot, and the two ways of the
/// network.
const SCREEN: Paint = [0.035, 0.037, 0.047, 1.0];
const HEAT: [Colour; 3] = [[0.36, 0.82, 0.5], [0.95, 0.83, 0.36], [0.96, 0.38, 0.38]];
const DOWNWARD: Paint = [0.62, 0.55, 0.98, 1.0];
const UPWARD: Paint = [0.95, 0.5, 0.74, 1.0];
/// Around the processor, the memory, the network and the programs.
const BOXES: [Paint; 4] = [
    [0.36, 0.6, 0.45, 1.0],
    [0.62, 0.58, 0.34, 1.0],
    [0.45, 0.42, 0.7, 1.0],
    [0.66, 0.38, 0.38, 1.0],
];
/// From one dot of a graph to the next.
const DOT: f32 = 4.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BusyFace {
    pub size: Monitor,
    pub load: Load,
    pub past: Past,
    pub close: Close,
}

impl BusyFace {
    fn disk(&self) -> Option<u8> {
        self.close.disk.map(|(taken, all)| (taken as f64 / all as f64 * 100.0).round() as u8)
    }
}

/// The colour of a part, from 0 to 1.
fn heat(part: f32) -> Paint {
    let at = part.clamp(0.0, 1.0) * 2.0;
    let i = (at as usize).min(1);
    full(mix(HEAT[i], HEAT[i + 1], at - i as f32))
}

impl Pen<'_> {
    pub(super) fn busy(&mut self, f: &BusyFace, scene: &Scene) -> Result<()> {
        match f.size.style {
            Gauges::Windows => self.cards(f, scene)?,
            Gauges::Terminal => self.terminal(f, scene),
        }
        self.settle();
        Ok(())
    }

    fn cards(&mut self, f: &BusyFace, scene: &Scene) -> Result<()> {
        let large = f.size.large;
        let a = f.size.processor();
        self.arrive(0);
        self.rounded(TILE, of(a), 14.0);
        self.head(a, sign::PROCESSOR, CPU, "Processor");
        let texts = &self.ink.texts;
        let line = |top: f32| rect(a.left + 14.0, a.top + top, a.left + 142.0, a.top + top + 20.0);
        let value = rect(a.left + 14.0, a.top + 26.0, a.left + 142.0, a.top + 62.0);
        self.text(&percent(f.load.cpu), &texts.title, busy(f.load.cpu), value);
        if let Some(most) = f.past.most() {
            self.text(&format!("Up to {most}%"), &texts.time, GREY, line(56.0));
        }
        let graph = if large {
            let count = f.close.cores.len();
            if count > 0 {
                self.text(&format!("{count} cores"), &texts.time, GREY, line(76.0));
                let on = format!("On for {}", lasting(f.close.on));
                self.text(&on, &texts.time, GREY, line(96.0));
            }
            let r = rect(a.left + 14.0, a.top + 128.0, a.right - 14.0, a.bottom - 14.0);
            self.cores(&f.close.cores, r);
            rect(a.left + 152.0, a.top + 14.0, a.right - 14.0, a.top + 116.0)
        } else {
            let r = rect(a.left + 14.0, a.bottom - 26.0, a.left + 124.0, a.bottom - 12.0);
            self.cores(&f.close.cores, r);
            rect(a.left + 140.0, a.top + 12.0, a.right - 12.0, a.bottom - 12.0)
        };
        self.graph(graph, &f.past.cpu(), CPU, true)?;

        let [memory, disk, net] = f.size.others();
        let ram = f.load.ram.map(part).unwrap_or_default();
        let space = f.close.disk;
        for (i, (a, sign, c, name, much, about)) in [
            (memory, sign::MEMORY, RAM, "Memory", f.load.memory, ram),
            (disk, sign::DISK, DISK, "Drive", f.disk(), space.map(part).unwrap_or_default()),
        ]
        .into_iter()
        .enumerate()
        {
            self.arrive(i + 1);
            self.rounded(TILE, of(a), 14.0);
            self.head(a, sign, c, name);
            let texts = &self.ink.texts;
            let (left, right) = (a.left + 14.0, a.right - 12.0);
            if !large {
                let r = rect(left, a.top + 7.0, right, a.top + 27.0);
                self.text(&percent(much), &texts.time_right, busy(much), r);
                let r = rect(left, a.top + 27.0, right, a.top + 45.0);
                self.text(&about, &texts.time, GREY, r);
                self.gauge(rect(left, a.bottom - 15.0, right, a.bottom - 10.0), much, c);
                continue;
            }
            let r = rect(left, a.top + 26.0, right, a.top + 56.0);
            self.text(&percent(much), &texts.title, busy(much), r);
            self.text(&about, &texts.time, GREY, rect(left, a.top + 54.0, right, a.top + 74.0));
            let r = rect(left, a.top + 88.0, right, a.bottom - 14.0);
            if i == 0 {
                self.graph(r, &f.past.memory(), c, true)?;
                continue;
            }
            let (x, y) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
            let (round, all) = (33.0, std::f32::consts::TAU);
            self.arc(x, y, round, 0.0, all - 0.001, 9.0, GROOVE)?;
            if let Some(p) = much.filter(|p| *p > 0) {
                self.arc(x, y, round, 0.0, (all * p as f32 / 100.0).min(all - 0.001), 9.0, c)?;
            }
            if let Some((taken, all)) = space {
                let r = rect(x - 28.0, y - 16.0, x + 28.0, y + 1.0);
                self.text(&room(all - taken), &texts.time_middle, WHITE, r);
                let r = rect(x - 28.0, y - 1.0, x + 28.0, y + 15.0);
                self.text("free", &texts.time_middle, GREY, r);
            }
        }

        self.arrive(3);
        self.rounded(TILE, of(net), 14.0);
        self.head(net, sign::NETWORK, NET, "Network");
        let texts = &self.ink.texts;
        let (down, up) = f.load.net.unzip();
        let ways = [("↓", down, WHITE), ("↑", up, thin(WHITE, 0.72))];
        let (left, right) = (net.left + 14.0, net.right - 12.0);
        for (i, (way, much, c)) in ways.into_iter().enumerate() {
            let (first, high) = if large { (32.0, 21.0) } else { (26.0, 17.0) };
            let top = net.top + first + high * i as f32;
            let end = if large { right } else { left + 74.0 };
            let words = format!("{way} {}", speed(much));
            let format = if large && i == 0 { &texts.small_title } else { &texts.time };
            self.text(&words, format, c, rect(left, top, end, top + 20.0));
        }
        let r = if large {
            rect(left, net.top + 88.0, right, net.bottom - 14.0)
        } else {
            rect(left + 78.0, net.top + 30.0, right, net.bottom - 12.0)
        };
        let [down, up] = f.past.net(false);
        self.graph(r, &down, NET, true)?;
        if large {
            self.graph(r, &up, thin(WHITE, 0.6), false)?;
        }

        self.arrive(4);
        self.listed(f, scene);
        Ok(())
    }

    /// What a card is about.
    fn head(&self, a: Area, sign: char, c: Paint, name: &str) {
        self.sign(sign, false, c, a.left + 20.0, a.top + 17.0);
        let r = rect(a.left + 33.0, a.top + 7.0, a.right - 40.0, a.top + 27.0);
        self.text(name, &self.ink.texts.time, thin(WHITE, 0.8), r);
    }

    /// The programs, the busiest first.
    fn listed(&self, f: &BusyFace, scene: &Scene) {
        let (a, large, texts) = (f.size.apps(), f.size.large, &self.ink.texts);
        let view = View::Open(Page::Busy(f.size));
        self.rounded(TILE, of(a), 14.0);
        let r = rect(a.left + 14.0, a.top + 4.0, a.right - 40.0, a.top + 26.0);
        self.text("Busiest apps", &texts.small_title, WHITE, r);
        let (cpu, memory) = if large { (a.right - 84.0, 70.0) } else { (a.right - 80.0, 66.0) };
        if large {
            self.button(Button::Tasks, "Task Manager", TILE, WHITE, view, scene);
            let line = |left: f32, right: f32| rect(left, a.top + 30.0, right, a.top + 48.0);
            self.text("Processor", &texts.end_right, GREY, line(a.left + 130.0, cpu));
            self.text("Memory", &texts.end_right, GREY, line(cpu, cpu + memory));
        } else if let Some(b) = area(view, Button::Tasks) {
            let c = if scene.over(Button::Tasks) { WHITE } else { GREY };
            let r = rect(b.left, b.top, b.right - 8.0, b.bottom);
            self.text("Task Manager", &texts.time_right, c, r);
        }
        let most = f.close.apps.iter().filter_map(|a| a.cpu).fold(5.0, f32::max);
        for (i, app) in f.close.apps.iter().take(f.size.count()).enumerate() {
            let r = f.size.app(i);
            let y = (r.top + r.bottom) / 2.0 - if large { 2.0 } else { 0.0 };
            let line = |left: f32, right: f32| rect(left, y - 10.0, right, y + 10.0);
            let (left, name) = (r.left + 14.0, r.left + if large { 156.0 } else { 136.0 });
            self.text(&app.name, &texts.time, thin(WHITE, 0.9), line(left, name));
            // below the name if there's a line for it, else beside it
            let (from, end, y) = if large {
                (left, r.right - 14.0, r.bottom - 3.5)
            } else {
                (name + 10.0, cpu - 46.0, y)
            };
            let half = if large { 1.25 } else { 2.0 };
            let bar = |to: f32| rect(from, y - half, to, y + half);
            self.rounded(if large { TILE } else { GROOVE }, bar(end), half);
            if let Some(p) = app.cpu.filter(|p| *p > 0.0) {
                self.rounded(CPU, bar(from + ((end - from) * p / most).max(4.0)), half);
            }
            self.text(&share(app.cpu), &texts.time_right, WHITE, line(cpu - 46.0, cpu));
            let r = line(cpu, cpu + memory);
            self.text(&room(app.memory), &texts.time_right, GREY, r);
        }
    }

    /// How full something is.
    fn gauge(&self, r: D2D_RECT_F, much: Option<u8>, c: Paint) {
        let round = (r.bottom - r.top) / 2.0;
        self.rounded(GROOVE, r, round);
        if let Some(p) = much.filter(|p| *p > 0) {
            let wide = ((r.right - r.left) * p.min(100) as f32 / 100.0).max(round * 2.0);
            self.rounded(c, rect(r.left, r.top, r.left + wide, r.bottom), round);
        }
    }

    /// A bar for each core.
    fn cores(&self, cores: &[u8], r: D2D_RECT_F) {
        let count = cores.len().max(1) as f32;
        let apart = if count > 32.0 { 1.0 } else { 2.0 };
        let wide = (r.right - r.left + apart) / count;
        let round = ((wide - apart) / 2.0).clamp(0.5, 3.0);
        for (i, p) in cores.iter().enumerate() {
            let left = r.left + wide * i as f32;
            let right = left + wide - apart;
            self.rounded(TILE, rect(left, r.top, right, r.bottom), round);
            let high = ((r.bottom - r.top) * *p as f32 / 100.0).max(2.0);
            self.rounded(CPU, rect(left, r.bottom - high, right, r.bottom), round);
        }
    }

    /// The last two minutes, with nothing where nobody looked.
    fn graph(&self, r: D2D_RECT_F, line: &Trace, c: Paint, filled: bool) -> Result<()> {
        let (wide, high) = (r.right - r.left, r.bottom - r.top - 2.0);
        self.line((r.left, r.bottom), (r.right, r.bottom), 1.0, thin(WHITE, 0.08));
        let at = |(i, v): (usize, &Option<f32>)| {
            let x = r.left + wide * i as f32 / (LOOKS - 1) as f32;
            v.map(|v| Vector2 { x, y: r.bottom - 1.0 - high * v.clamp(0.0, 1.0) })
        };
        let points: Vec<_> = line.iter().enumerate().map(at).collect();
        for run in points.split(Option::is_none) {
            let run: Vec<_> = run.iter().flatten().copied().collect();
            let Some(first) = run.first() else { continue };
            if run.len() == 1 {
                self.dot(c, first.x, first.y, 1.2);
                continue;
            }
            if filled {
                self.below(&run, r, c)?;
            }
            self.curve(&run, 1.8, c)?;
        }
        Ok(())
    }

    /// What's under a line, fading towards the bottom.
    fn below(&self, points: &[Vector2], r: D2D_RECT_F, c: Paint) -> Result<()> {
        let stop = |position, much: f32| D2D1_GRADIENT_STOP {
            position,
            color: solid(thin(c, much * self.see)),
        };
        let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2 { x: 0.0, y: r.top },
            endPoint: Vector2 { x: 0.0, y: r.bottom },
        };
        let (Some(first), Some(last)) = (points.first(), points.last()) else { return Ok(()) };
        unsafe {
            let path = self.ink.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(Vector2 { x: first.x, y: r.bottom }, D2D1_FIGURE_BEGIN_FILLED);
            sink.AddLine(*first);
            for w in points.windows(2) {
                let middle = (w[0].x + w[1].x) / 2.0;
                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: Vector2 { x: middle, y: w[0].y },
                    point2: Vector2 { x: middle, y: w[1].y },
                    point3: w[1],
                });
            }
            sink.AddLine(Vector2 { x: last.x, y: r.bottom });
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            let (gamma, clamp) = (D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP);
            let stops = [stop(0.0, 0.55), stop(1.0, 0.04)];
            let stops = self.t.CreateGradientStopCollection(&stops, gamma, clamp)?;
            let brush = self.t.CreateLinearGradientBrush(&ends, None, &stops)?;
            self.t.FillGeometry(&path, &brush, None);
        }
        Ok(())
    }

    fn terminal(&mut self, f: &BusyFace, scene: &Scene) {
        let (size, large, letter) = (f.size, f.size.large, self.ink.letter);
        let high = Page::Busy(size).height();
        let out = if large { Hub::OUT } else { 0.0 };
        self.rounded(SCREEN, rect(8.0 - out, 8.0, WIDTH - 8.0 + out, high - 8.0), 12.0);
        let on = format!("up {}", lasting(f.close.on));
        if large {
            self.typed("> top", GREY, 22.0 - out, 28.0, false);
        }

        self.arrive(0);
        let a = size.processor();
        self.boxed(a, "cpu", &percent(f.load.cpu), BOXES[0]);
        self.tagged(a, &on, GREY);
        let cores = &f.close.cores;
        let (top, bottom) = (a.top + 13.0, a.bottom - 9.0);
        let start = if large { a.left + 484.0 } else { a.left + 276.0 };
        self.dotted(rect(a.left + 12.0, top, start - 14.0, bottom), &f.past.cpu(), heat, false);
        let end = a.right - 12.0;
        if large && cores.len() <= 16 {
            // each has a line of its own
            let wide = (end - start + 14.0) / 2.0;
            for (i, p) in cores.iter().enumerate() {
                let (x, y) = (start + wide * (i / 8) as f32, top + 7.0 + 14.4 * (i % 8) as f32);
                self.typed(&format!("c{i}"), GREY, x, y, false);
                let last = x + wide - 14.0;
                let r = rect(x + letter * 4.0, y - 3.0, last - letter * 5.0, y + 3.0);
                self.cells(r, Some(*p));
                self.typed(&format!("{p}%"), heat(*p as f32 / 100.0), last, y, true);
            }
        } else {
            let most = percent(f.past.most());
            for (i, (name, much)) in
                [("now", percent(f.load.cpu)), ("max", most)].iter().enumerate()
            {
                let y = top + 6.0 + 15.0 * i as f32;
                self.typed(name, GREY, start, y, false);
                self.typed(much, WHITE, end, y, true);
            }
            let r = rect(start, top + 34.0, end, bottom);
            let wide = (end - start) / cores.len().max(1) as f32;
            for (i, p) in cores.iter().enumerate() {
                let (left, part) = (r.left + wide * i as f32, *p as f32 / 100.0);
                let high = ((r.bottom - r.top) * part).max(2.0);
                let right = left + (wide - 1.5).max(1.0);
                self.flat(thin(WHITE, 0.07), rect(left, r.top, right, r.bottom));
                self.flat(heat(part), rect(left, r.bottom - high, right, r.bottom));
            }
        }

        self.arrive(1);
        let [a, _, net] = size.others();
        self.boxed(a, "mem", "", BOXES[1]);
        let space = f.close.disk;
        let rows = [("ram", f.load.memory, f.load.ram), ("disk", f.disk(), space)];
        for (i, (name, much, of)) in rows.into_iter().enumerate() {
            let (y, end) = (a.top + 16.0 + 29.0 * i as f32, a.right - 12.0);
            self.typed(name, GREY, a.left + 12.0, y, false);
            let words = of.map(part).unwrap_or_default();
            self.typed(&words, WHITE, a.left + 12.0 + letter * 5.0, y, false);
            let c = heat(much.unwrap_or(0) as f32 / 100.0);
            self.typed(&percent(much), c, end, y, true);
            self.cells(rect(a.left + 12.0, y + 9.0, end, y + 15.0), much);
        }

        self.arrive(2);
        self.boxed(net, "net", "", BOXES[2]);
        let (down, up) = f.load.net.unzip();
        let end = net.right - 10.0 - letter * 11.0;
        let (top, bottom) = (net.top + 11.0, net.bottom - 8.0);
        let middle = (top + bottom) / 2.0;
        let [came, went] = f.past.net(true);
        // what goes out hangs from the middle
        self.dotted(rect(net.left + 12.0, top, end, middle - 1.0), &came, |_| DOWNWARD, false);
        self.dotted(rect(net.left + 12.0, middle + 1.0, end, bottom), &went, |_| UPWARD, true);
        for (way, much, c, y) in
            [("↓", down, DOWNWARD, middle - 9.0), ("↑", up, UPWARD, middle + 9.0)]
        {
            self.typed(way, c, end + 8.0, y, false);
            self.typed(&speed(much), WHITE, net.right - 10.0, y, true);
        }

        self.arrive(3);
        let a = size.apps();
        self.boxed(a, "proc", "", BOXES[3]);
        let over = scene.over(Button::Tasks);
        self.tagged(a, "Task Manager", if over { WHITE } else { DOWNWARD });
        let (memory, cpu) = (a.right - 12.0, a.right - 12.0 - letter * 10.0);
        let y = a.top + 15.0;
        self.typed("name", GREY, a.left + 12.0, y, false);
        self.typed("cpu", GREY, cpu, y, true);
        self.typed("mem", GREY, memory, y, true);
        for (i, app) in f.close.apps.iter().take(size.count()).enumerate() {
            let r = size.app(i);
            let y = (r.top + r.bottom) / 2.0;
            let (from, to) = (r.left + 12.0, cpu - letter * 7.0);
            let name = rect(from, y - 9.0, to, y + 9.0);
            self.text(&app.name, &self.ink.texts.small_code, thin(WHITE, 0.9), name);
            // half of the processor is a lot for one of them
            let c = app.cpu.map_or(GREY, |p| heat(p / 50.0));
            self.typed(&share(app.cpu), c, cpu, y, true);
            self.typed(&room(app.memory), thin(WHITE, 0.8), memory, y, true);
        }
    }

    /// A line in the terminal that starts or ends there.
    fn typed(&self, words: &str, c: Paint, x: f32, y: f32, ends: bool) {
        let wide = self.ink.letter * words.chars().count() as f32 + 2.0;
        let left = if ends { x - wide + 2.0 } else { x };
        self.text(words, &self.ink.texts.small_code, c, rect(left, y - 9.0, left + wide, y + 9.0));
    }

    /// A frame with its name on the line, and a value next to that.
    fn boxed(&self, a: Area, name: &str, value: &str, c: Paint) {
        let shape = D2D1_ROUNDED_RECT { rect: of(a), radiusX: 6.0, radiusY: 6.0 };
        unsafe { self.t.DrawRoundedRectangle(&shape, self.colour(thin(c, 0.8)), 1.0, None) };
        let (letter, x) = (self.ink.letter, a.left + 16.0);
        let count = name.chars().count() + value.chars().count() + !value.is_empty() as usize;
        let wide = letter * count as f32;
        self.flat(SCREEN, rect(x - 5.0, a.top - 2.0, x + wide + 5.0, a.top + 2.0));
        self.typed(name, WHITE, x, a.top, false);
        let after = x + letter * (name.chars().count() + 1) as f32;
        self.typed(value, GREY, after, a.top, false);
    }

    /// Something at the other end of that line.
    fn tagged(&self, a: Area, words: &str, c: Paint) {
        let wide = self.ink.letter * words.chars().count() as f32;
        let end = a.right - 16.0;
        self.flat(SCREEN, rect(end - wide - 5.0, a.top - 2.0, end + 5.0, a.top + 2.0));
        self.typed(words, c, end, a.top, true);
    }

    /// A row of blocks, filled as far as it goes.
    fn cells(&self, r: D2D_RECT_F, much: Option<u8>) {
        let count = ((r.right - r.left + 2.0) / 7.0).floor().max(1.0);
        let wide = (r.right - r.left + 2.0) / count;
        let lit = much.map_or(0.0, |p| (count * p as f32 / 100.0).round());
        for i in 0..count as usize {
            let (left, i) = (r.left + wide * i as f32, i as f32);
            let c = if i < lit { heat(i / count) } else { thin(WHITE, 0.1) };
            self.flat(c, rect(left, r.top, left + wide - 2.0, r.bottom));
        }
    }

    /// A graph of dots, the way terminals draw them, from the bottom or from the top.
    fn dotted(&self, r: D2D_RECT_F, line: &Trace, c: impl Fn(f32) -> Paint, hangs: bool) {
        let across = ((r.right - r.left) / DOT).floor() as usize;
        let rows = ((r.bottom - r.top) / DOT).floor().max(1.0);
        for i in 0..across {
            let Some(v) = line[i * LOOKS / across] else { continue };
            let left = r.left + DOT * i as f32;
            // the lowest one says that somebody looked
            for row in 0..((v.clamp(0.0, 1.0) * rows).round() as usize).max(1) {
                let up = DOT * row as f32;
                let top = if hangs { r.top + up } else { r.bottom - up - 2.5 };
                self.flat(c(row as f32 / rows), rect(left, top, left + 2.5, top + 2.5));
            }
        }
    }
}
