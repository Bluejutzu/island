//! The calendar: a day, a week, a month or a map of it, and the page of something on it.

use island::day::agenda::Block;
use island::day::calendar::Comes;
use island::desk::typed::Typed;
use island::shape::places::{Agenda, Chart, Event, Sight};

use super::*;

/// Of what's only a reminder.
pub const REMINDER: Paint = [0.75, 0.75, 0.75, 1.0];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AgendaFace {
    pub size: Agenda,
    /// The days in sight, and the one that's picked.
    pub title: String,
    pub day: String,
    /// Whether there's time.
    pub caption: String,
    /// What's being written, and what comes of that.
    pub typed: Option<Typed>,
    pub wrong: bool,
    pub comes: String,
    pub days: Vec<DayFace>,
    pub rows: Vec<EntryFace>,
    pub empty: [&'static str; 2],
    pub calendars: Vec<(String, Paint, bool)>,
    pub blocks: Vec<PieceFace>,
    /// The first hour in sight, what each is called, and how many lines are above them.
    pub from: f32,
    pub hours: Vec<String>,
    pub long: usize,
    /// How many days are next to each other, which one is today, and how late it is.
    pub count: usize,
    pub now: Option<(usize, f32)>,
    pub map: ChartFace,
    pub opens: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DayFace {
    pub name: String,
    pub number: String,
    pub today: bool,
    pub picked: bool,
    /// It's from the month before or after.
    pub other: bool,
    /// What's on: a name for as many as there's room for, and how many more there are.
    pub on: Vec<(String, Paint)>,
    pub more: usize,
}

/// Something that's on that day.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EntryFace {
    pub time: String,
    pub until: String,
    pub title: String,
    pub about: String,
    pub colour: Paint,
    pub soon: bool,
    pub past: bool,
    /// Something else is on at the same time.
    pub clash: bool,
    /// The number of its pin.
    pub pin: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PieceFace {
    /// Which of all of them it is.
    pub i: usize,
    pub block: Block,
    pub title: String,
    pub time: String,
    pub colour: Paint,
    pub past: bool,
    pub reminder: bool,
}

#[derive(Clone, Debug, Default)]
pub struct ChartFace {
    pub picture: Option<Arc<Picture>>,
    pub pins: Vec<Pin>,
    /// What it says as long as there's no picture.
    pub why: &'static str,
}

impl PartialEq for ChartFace {
    fn eq(&self, other: &Self) -> bool {
        let same = match (&self.picture, &other.picture) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        same && self.pins == other.pins && self.why == other.why
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pin {
    /// From the upper left corner of the map.
    pub at: (f32, f32),
    pub colour: Paint,
    pub number: Option<usize>,
    /// It's right there, and not only somewhere around.
    pub exact: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EventFace {
    pub size: Event,
    pub title: String,
    pub when: String,
    /// The calendar it's from.
    pub from: String,
    pub colour: Paint,
    pub address: String,
    pub people: Vec<(Comes, String)>,
    pub notes: String,
    /// How many lines of them were scrolled by.
    pub scrolled: f32,
    pub map: ChartFace,
    pub opens: &'static str,
    /// The next click deletes it.
    pub sure: bool,
}

impl Ink {
    /// How many lines someone's notes take in a place this wide.
    pub fn measure_notes(&self, words: &str, wide: f32) -> usize {
        let lines = |l: IDWriteTextLayout| unsafe {
            l.SetMaxWidth(wide)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            Ok(m.lineCount as usize)
        };
        if words.is_empty() {
            return 0;
        }
        self.texts.layout(words, &self.texts.about).and_then(lines).unwrap_or(1)
    }
}

impl Pen<'_> {
    pub(super) fn agenda(&mut self, f: &AgendaFace, scene: &Scene) {
        let (size, view) = (f.size, View::Open(Page::Agenda(f.size)));
        let texts = &self.ink.texts;
        let start = area(view, Button::Today).or_else(|| area(view, Button::Turn(false)));
        let end = start.map_or(0.0, |a| a.left - 6.0);
        if size.large {
            for s in Sight::ALL {
                let Some(a) = area(view, Button::Sight(*s)) else { continue };
                let (now, over) = (*s == size.sight, scene.over(Button::Sight(*s)));
                let back = if now { GROOVE } else { thin(TILE, over as u8 as f32) };
                self.pill(back, of(a));
                let c = if now || over { WHITE } else { GREY };
                self.text(Sight::NAMES[*s as usize], &texts.hint, c, of(a));
            }
            self.text(&f.title, &texts.said, WHITE, rect(90.0, 10.0, end, 34.0));
            self.rounded(thin(TILE, 0.7), of(Agenda::SIDE), 14.0);
            self.text(&f.day, &texts.small_title, WHITE, rect(368.0, 10.0, 526.0, 34.0));
        } else {
            self.text(&f.title, &texts.small_title, WHITE, rect(20.0, 9.0, end, 33.0));
        }
        self.button(Button::Today, "Today", TILE, WHITE, view, scene);
        for on in [false, true] {
            self.turns(Button::Turn(on), on, view, scene);
        }
        if let Some(a) = area(view, Button::Write) {
            let over = scene.over(Button::Write);
            if over {
                self.back(Button::Write, a, thin(TILE, 0.0), scene);
            }
            let c = if f.typed.is_some() || over { self.tint() } else { WHITE };
            self.sign(sign::PLUS, false, c, a.middle().0, a.middle().1);
        }
        match size.sight {
            _ if !size.large => self.seven(f, scene),
            Sight::Day | Sight::Week => {
                self.seven(f, scene);
                self.hours(f, scene);
            }
            Sight::Month => self.month(f, scene),
            Sight::Map => {
                self.chart(&f.map, Agenda::MAP, size.chart, view, scene);
                if size.chart == Chart::Shown {
                    self.opens(f.opens, view, scene);
                }
            }
        }
        if f.typed.is_some() {
            self.writes(f);
        } else {
            let a = size.caption();
            let end = area(view, Button::Focus).map_or(a.right, |b| b.left - 6.0);
            let r = rect(a.left, a.top, end, a.bottom);
            self.text(&f.caption, &self.ink.texts.time, GREY, r);
            self.button(Button::Focus, "Focus", TILE, WHITE, view, scene);
        }
        if f.rows.is_empty() {
            let a = size.row(0);
            let r = rect(size.caption().left, a.top, a.right, a.top + 22.0);
            self.text(f.empty[0], &self.ink.texts.small_title, WHITE, r);
            let r = rect(r.left, r.bottom, r.right, r.bottom + 20.0);
            self.text(f.empty[1], &self.ink.texts.time, GREY, r);
        }
        for (i, row) in f.rows.iter().enumerate() {
            self.arrive(i + 1);
            self.entry(i, row, view, size, scene);
        }
        self.settle();
        for (i, (name, c, on)) in f.calendars.iter().enumerate() {
            let a = size.calendar(i);
            if scene.over(Button::Calendar(i)) {
                self.back(Button::Calendar(i), a, thin(TILE, 0.0), scene);
            }
            let (x, y) = (a.left + 11.0, a.middle().1);
            if *on {
                self.dot(*c, x, y, 4.5);
            } else {
                self.circle(*c, (x, y), 4.5, 1.4);
            }
            let r = rect(a.left + 22.0, a.top, a.right - 4.0, a.bottom);
            self.text(name, &self.ink.texts.time, if *on { WHITE } else { FAINT }, r);
        }
    }

    pub(super) fn turns(&self, b: Button, on: bool, view: View, scene: &Scene) {
        let Some(a) = area(view, b) else { return };
        let over = scene.over(b);
        if over {
            self.back(b, a, thin(TILE, 0.0), scene);
        }
        let ((x, y), by) = (a.middle(), if on { 2.2 } else { -2.2 });
        let c = if over { WHITE } else { GREY };
        self.line((x - by, y - 4.8), (x + by, y), 1.7, c);
        self.line((x + by, y), (x - by, y + 4.8), 1.7, c);
    }

    fn opens(&self, name: &str, view: View, scene: &Scene) {
        let Some(a) = area(view, Button::Place) else { return };
        let r = self.back(Button::Place, a, TILE, scene);
        self.text(&format!("Open in {name}"), &self.ink.texts.label, WHITE, r);
    }

    /// Where something new is typed, with when that is at its end.
    fn writes(&self, f: &AgendaFace) {
        let r = of(f.size.field());
        self.rounded(TILE, r, 12.0);
        self.line_box(r, 12.0, 1.4, if f.wrong { RED } else { self.tint() });
        let texts = &self.ink.texts;
        let mut end = r.right;
        if !f.comes.is_empty() {
            if f.size.large {
                self.text(&f.comes, &texts.time, self.tint(), of(f.size.caption()));
            } else {
                let wide = self.ink.wide(&f.comes).min(200.0);
                let at = rect(r.right - 12.0 - wide, r.top, r.right - 12.0, r.bottom);
                self.text(&f.comes, &texts.small_title, self.tint(), at);
                end = at.left - 2.0;
            }
        }
        self.field(f.typed.as_ref(), "Lunch tomorrow at 1", rect(r.left, r.top, end, r.bottom));
    }

    /// The days of a week.
    fn seven(&self, f: &AgendaFace, scene: &Scene) {
        let texts = &self.ink.texts;
        for (i, d) in f.days.iter().enumerate() {
            let a = f.size.day(i);
            let over = scene.over(Button::Day(i));
            if d.picked || over {
                let c = if d.picked { GROOVE } else { TILE };
                self.rounded(c, of(a), if f.size.large { 8.0 } else { 12.0 });
            }
            let c = if d.today { self.tint() } else { WHITE };
            if f.size.large {
                let words = format!("{} {}", d.name, d.number);
                let c = if d.today || d.picked || over { c } else { GREY };
                self.text(&words, &texts.time_middle, c, of(a));
                continue;
            }
            let r = rect(a.left, a.top + 3.0, a.right, a.top + 19.0);
            self.text(&d.name, &texts.time_middle, if d.today { c } else { GREY }, r);
            let r = rect(a.left, a.top + 18.0, a.right, a.top + 38.0);
            self.text(&d.number, &texts.label, c, r);
            let (x, many) = (a.middle().0, d.on.len());
            for (n, (_, c)) in d.on.iter().enumerate() {
                let x = x + 7.0 * (n as f32 - (many as f32 - 1.0) / 2.0);
                self.dot(*c, x, a.top + 42.0, 2.2);
            }
        }
    }

    fn hours(&mut self, f: &AgendaFace, scene: &Scene) {
        let a = Agenda::hours(f.long);
        let wide = (a.right - a.left) / f.count.max(1) as f32;
        let y = |hour: f32| a.top + (hour - f.from) * Agenda::HOUR;
        self.clip(rect(Agenda::MONTH.left, a.top - 6.0, a.right, a.bottom));
        for (h, name) in f.hours.iter().enumerate() {
            let y = y(h as f32);
            if y < a.top - 1.0 || y > a.bottom - 1.0 {
                continue;
            }
            self.line((a.left, y), (a.right, y), 1.0, thin(TILE, 0.8));
            if y < a.bottom - 8.0 {
                let r = rect(Agenda::MONTH.left, y - 8.0, a.left - 7.0, y + 8.0);
                self.text(name, &self.ink.texts.end_right, thin(WHITE, 0.55), r);
            }
        }
        for i in 1..f.count {
            let x = a.left + wide * i as f32;
            self.line((x, a.top), (x, a.bottom), 1.0, thin(TILE, 0.6));
        }
        self.unclip();
        for b in f.blocks.iter().filter(|b| b.block.area.top < a.top - 4.0) {
            self.piece(b, scene);
        }
        self.clip(rect(a.left, a.top, a.right, a.bottom));
        for b in f.blocks.iter().filter(|b| b.block.area.top >= a.top - 4.0) {
            self.piece(b, scene);
        }
        if let Some((i, hour)) = f.now {
            let (x, y) = (a.left + wide * i as f32, y(hour));
            self.line((x + 3.0, y), (x + wide - 2.0, y), 1.6, RED);
            self.dot(RED, x + 3.0, y, 3.2);
        }
        self.unclip();
    }

    /// Something between the hours.
    fn piece(&mut self, b: &PieceFace, scene: &Scene) {
        let r = of(b.block.area);
        let over = scene.over(Button::Event(b.i));
        let high = r.bottom - r.top;
        let round = (high / 2.0).min(5.0);
        // the lines of the hours don't go through it
        self.rounded(full(BLACK), r, round);
        self.see = self.seen * if b.past && !over { 0.6 } else { 1.0 };
        self.rounded(thin(b.colour, if over { 0.5 } else { 0.32 }), r, round);
        if b.reminder {
            self.line_box(r, round, 1.0, thin(b.colour, 0.7));
        } else if !b.block.from_before && high > 8.0 {
            let bar = rect(r.left + 2.5, r.top + 3.0, r.left + 5.0, r.bottom - 3.0);
            self.pill(b.colour, bar);
        }
        let texts = &self.ink.texts;
        let left = r.left + 8.5;
        if high > 11.0 && r.right - left > 14.0 {
            let low = if high < 28.0 { r.bottom } else { r.top + 17.0 };
            self.text(&b.title, &texts.end, WHITE, rect(left, r.top, r.right - 2.0, low));
            if high >= 30.0 && r.right - left > 40.0 {
                let r = rect(left, r.top + 14.0, r.right - 2.0, r.top + 29.0);
                self.text(&b.time, &texts.end, GREY, r);
            }
        }
        self.see = self.seen;
    }

    fn month(&mut self, f: &AgendaFace, scene: &Scene) {
        for (i, d) in f.days.iter().enumerate() {
            let a = f.size.day(i);
            let texts = &self.ink.texts;
            if i < 7 {
                let r = rect(a.left, a.top - 17.0, a.right, a.top - 1.0);
                self.text(&d.name, &texts.time_middle, GREY, r);
            }
            let over = scene.over(Button::Day(i));
            let back = if d.picked { GROOVE } else { thin(TILE, if over { 1.0 } else { 0.45 }) };
            self.rounded(back, of(a), 7.0);
            self.see = self.seen * if d.other { 0.45 } else { 1.0 };
            let r = rect(a.left + 6.0, a.top + 2.0, a.right - 4.0, a.top + 17.0);
            let c = if d.today { self.tint() } else { WHITE };
            self.text(&d.number, if d.today { &texts.said } else { &texts.end }, c, r);
            let line = |n: usize| {
                let y = a.top + 17.0 + 14.0 * n as f32;
                rect(a.left + 5.0, y, a.right - 2.0, y + 14.0)
            };
            for (n, (name, c)) in d.on.iter().enumerate() {
                let r = line(n);
                self.pill(*c, rect(r.left, r.top + 2.5, r.left + 2.5, r.bottom - 2.5));
                let r = rect(r.left + 5.5, r.top, r.right, r.bottom);
                self.text(name, &texts.end, WHITE, r);
            }
            if d.more > 0 {
                self.text(&format!("+{}", d.more), &texts.end, GREY, line(d.on.len()));
            }
            self.see = self.seen;
        }
    }

    /// Something that's on that day.
    fn entry(&mut self, i: usize, e: &EntryFace, view: View, size: Agenda, scene: &Scene) {
        let a = size.row(i);
        if scene.over(Button::Row(i)) {
            self.back(Button::Row(i), a, thin(TILE, 0.4), scene);
        }
        if e.past {
            self.see *= 0.55;
        }
        let texts = &self.ink.texts;
        let y = a.middle().1;
        let mut left = a.left + 8.0;
        if !size.large {
            let c = if e.soon { self.tint() } else { WHITE };
            let (low, end) = if e.until.is_empty() { (10.5, 82.0) } else { (1.0, 82.0) };
            let r = rect(left, y - 20.0 + (low - 1.0), left + end, y + low);
            self.text(&e.time, &texts.small_title, c, r);
            let r = rect(left, y - 1.0, left + end, y + 19.0);
            self.text(&e.until, &texts.time, GREY, r);
            left += 86.0;
        }
        match e.pin {
            Some(n) => {
                self.dot(e.colour, left + 6.0, y, 9.0);
                let r = rect(left - 6.0, y - 9.0, left + 18.0, y + 9.0);
                self.text(&n.to_string(), &texts.time_middle, DARK, r);
                left += 22.0;
            }
            None => {
                self.pill(e.colour, rect(left, a.top + 7.0, left + 3.0, a.bottom - 7.0));
                left += 12.0;
            }
        }
        let (high, end) = (if size.large { 18.0 } else { 20.0 }, a.right - 6.0);
        if e.about.is_empty() {
            self.text(&e.title, &texts.small_title, WHITE, rect(left, a.top, end, a.bottom));
        } else {
            let r = rect(left, y - high, end, y + 1.0);
            self.text(&e.title, &texts.small_title, WHITE, r);
            let c = if e.clash { AMBER } else { GREY };
            self.text(&e.about, &texts.time, c, rect(left, y - 1.0, end, y + high - 1.0));
        }
        let b = Button::RowEnd(i);
        if size.large {
            if let Some(a) = area(view, b) {
                self.back(b, a, TILE, scene);
                self.sign(sign::LINK, false, WHITE, a.middle().0, a.middle().1);
            }
        } else {
            let (back, ink) = if e.soon { (self.tint(), DARK) } else { (TILE, WHITE) };
            self.button(b, "Join", back, ink, view, scene);
        }
    }

    /// A map, or what's there instead of one.
    fn chart(&mut self, m: &ChartFace, a: Area, chart: Chart, view: View, scene: &Scene) {
        let ((x, y), r) = (a.middle(), of(a));
        let says = |pen: &Self, words: &str, format, c, low: f32| {
            pen.text(words, format, c, rect(r.left, y + low, r.right, y + low + 22.0));
        };
        self.rounded(TILE, r, 12.0);
        let texts = &self.ink.texts;
        match (chart, &m.picture) {
            (Chart::None, _) => return says(self, m.why, &texts.hint, GREY, -11.0),
            (Chart::Off, _) => {
                self.sign(sign::PIN, true, GREY, x, y - 34.0);
                says(self, "A map shows where that is", &texts.hint, WHITE, -20.0);
                self.button(Button::Allow, "Show maps", GROOVE, WHITE, view, scene);
                return says(self, "They come from OpenStreetMap", &texts.time_middle, GREY, 50.0);
            }
            (_, None) => says(self, m.why, &texts.hint, GREY, -11.0),
            (_, Some(p)) => self.portrait(p, r, 12.0, 0.0, 1.0),
        }
        if m.picture.is_some() {
            self.clip(r);
            for p in &m.pins {
                let (x, y) = (a.left + p.at.0, a.top + p.at.1);
                if !p.exact {
                    self.dot(thin(p.colour, 0.22), x, y, 26.0);
                    self.circle(thin(p.colour, 0.6), (x, y), 26.0, 1.2);
                }
                let round = if p.number.is_some() { 10.0 } else { 7.0 };
                self.dot(full(BLACK), x, y, round + 2.0);
                self.dot(p.colour, x, y, round);
                if let Some(n) = p.number {
                    let r = rect(x - 14.0, y - 10.0, x + 14.0, y + 10.0);
                    self.text(&n.to_string(), &self.ink.texts.time_middle, DARK, r);
                }
            }
            self.unclip();
        }
        if let Some(a) = area(view, Button::Site) {
            self.rounded(thin(full(BLACK), 0.72), of(a), 6.0);
            let c = if scene.over(Button::Site) { WHITE } else { QUIET };
            let r = rect(a.left, a.top, a.right - 6.0, a.bottom);
            self.text("© OpenStreetMap contributors", &self.ink.texts.end_right, c, r);
        }
    }

    pub(super) fn event(&mut self, f: &EventFace, scene: &Scene) {
        let (size, view) = (f.size, View::Open(Page::Event(f.size)));
        let (left, right) = size.sides();
        self.turns(Button::Before, false, view, scene);
        let texts = &self.ink.texts;
        let end = size.end() - 6.0;
        self.pill(f.colour, rect(left + 38.0, 12.0, left + 41.0, 42.0));
        let words = left + 50.0;
        self.text(&f.title, &texts.small_title, WHITE, rect(words, 8.0, end, 28.0));
        if f.sure {
            let r = rect(words, 26.0, end, 45.0);
            self.text("Click again to delete it", &texts.time, RED, r);
        } else {
            let about = match f.from.is_empty() {
                true => f.when.clone(),
                false => format!("{} · {}", f.when, f.from),
            };
            self.text(&about, &texts.time, GREY, rect(words, 26.0, end, 45.0));
        }
        if let Some(a) = area(view, Button::Delete) {
            let over = scene.over(Button::Delete);
            if over || f.sure {
                self.back(Button::Delete, a, thin(RED, if f.sure { 0.3 } else { 0.0 }), scene);
            }
            self.sign(sign::BIN, false, RED, a.middle().0, a.middle().1);
        }
        if let Some(a) = area(view, Button::Write) {
            let over = scene.over(Button::Write);
            if over {
                self.back(Button::Write, a, thin(TILE, 0.0), scene);
            }
            self.sign(
                sign::PEN,
                false,
                if over { WHITE } else { GREY },
                a.middle().0,
                a.middle().1,
            );
        }
        self.button(Button::Join, "Join", self.tint(), DARK, view, scene);
        if let Some(a) = size.map() {
            self.chart(&f.map, a, size.chart, view, scene);
        }
        let texts = &self.ink.texts;
        let mut icons = left + 20.0;
        if size.place {
            let y = size.place_at();
            self.sign(sign::PIN, false, GREY, icons, y + 10.0);
            self.text(&f.address, &texts.said, WHITE, rect(left + 36.0, y, right, y + 20.0));
            self.opens(f.opens, view, scene);
            if !size.large {
                self.button(Button::Allow, "Show on a map", TILE, WHITE, view, scene);
            }
        }
        icons -= 0.5;
        for (i, (comes, name)) in f.people.iter().enumerate() {
            let y = size.people_at() + Event::PERSON * i as f32;
            let (sign, c) = match comes {
                Comes::Yes => (sign::TICK, GREEN),
                Comes::No => (sign::CROSS, RED),
                Comes::Maybe => (sign::HELPER, AMBER),
                Comes::Unsaid => (sign::HELPER, GREY),
            };
            self.sign(sign, false, c, icons, y + 10.0);
            let c = if *comes == Comes::No { GREY } else { WHITE };
            self.text(name, &texts.said, c, rect(left + 36.0, y, right, y + 20.0));
        }
        if size.notes > 0 {
            let top = size.notes_at();
            let high = SMALL * size.notes as f32;
            self.clip(rect(left, top, right, top + high));
            let from = top - SMALL * f.scrolled;
            let r = rect(left + 10.0, from, right - 4.0, from + 100_000.0);
            self.text(&f.notes, &self.ink.texts.about, QUIET, r);
            self.unclip();
        }
    }
}

impl AgendaFace {
    pub(super) fn picture(&self) -> Option<&Arc<Picture>> {
        self.map.picture.as_ref()
    }
}

impl EventFace {
    pub(super) fn picture(&self) -> Option<&Arc<Picture>> {
        self.map.picture.as_ref()
    }
}
