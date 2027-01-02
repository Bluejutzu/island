//! The calendar: what's on each day, its page and the one of something on it, what
//! someone types into it, and maps.

use std::cell::RefCell;

use island::connect::feeds::Feed;
use island::day::agenda::{
    Block, GAP, Own, SHADES, Span, Time, clashes, first_hour, last_hour, lines, month, sight, time,
    turned, week,
};
use island::day::calendar::{Comes, Meeting, Person, changes, date, room_name, whose};
use island::day::maps::{Frame, RIGHTS, Spot, Stop};
use island::day::remind::{Plan, plan, sentence};
use island::day::weather::{At, within};
use island::desk::notes::LONGEST;
use island::shape::places::{Agenda, Area, Chart, Event as Page, Hub, Pane, Sight};

use super::super::connect::google;
use super::super::day::calendars::{Added, around, offset, stamp, wall};
use super::super::day::maps::Charts;
use super::super::draw::ink::{
    AgendaFace, ChartFace, DayFace, EntryFace, EventFace, Paint, PieceFace, Pin, REMINDER, full,
};
use super::more::{DAY, day_at, today, utc, when};
use super::*;

const AGENDA: usize = 28;
const EVENT: usize = 29;
const EVENTS: &str = "events.locked";
/// What counts as coming up.
const COMING: i64 = 14 * DAY;
/// So many maps are kept, as someone may go back.
const MAPS: usize = 6;
/// The hours and lines a turn of the wheel goes on by.
const HOURS: f32 = 1.5;
const LINES: usize = 3;

/// Where something is from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Of {
    /// One of the calendars.
    Link(usize),
    /// The one of whoever connected Google, or Outlook.
    Google,
    Outlook,
    Own,
    Note,
}

/// How something can be changed.
enum Way {
    /// By typing it again, which starts with this.
    Here(String),
    Browser(String),
}

/// What's being typed again, and how it was.
#[derive(Clone)]
struct Edit {
    id: String,
    of: Of,
    was: Plan,
}

#[derive(Clone, Debug)]
struct Entry {
    meeting: Meeting,
    /// When that is on the wall.
    span: Span,
    of: Of,
}

impl Entry {
    fn joins(&self) -> bool {
        self.meeting.link.is_some()
    }

    fn address(&self) -> &str {
        &self.meeting.about.address
    }

    /// The place in a few words, or what it's joined with.
    fn about(&self) -> &str {
        match (&self.meeting.link, self.meeting.place.as_str()) {
            _ if self.of == Of::Note => "Reminder",
            (Some(l), p) if p.is_empty() || p.contains("://") => room_name(l),
            (None, p) if p.contains("://") => "",
            // some calendars have the place as the name as well
            (_, p) if p == self.meeting.title => "",
            (_, p) => p,
        }
    }

    fn times(&self) -> [String; 2] {
        let Span { start, end, whole } = self.span;
        match (whole, self.of) {
            (true, _) => ["All day".into(), String::new()],
            (_, Of::Note) => [now::clock(&stamp(start)), String::new()],
            _ => [start, end].map(|t| now::clock(&stamp(t))),
        }
    }
}

pub(super) struct Days {
    own: Own,
    /// Everything that's known, the first one first.
    all: Vec<Entry>,
    /// The day someone picked, unless that's today, and what's in sight.
    day: Option<i64>,
    sight: Option<Sight>,
    /// The first line of the list, if someone scrolled.
    from: Option<usize>,
    /// What's looked at more closely, and its page until it's out of sight.
    open: Option<Entry>,
    left: Option<EventFace>,
    /// The lines of its notes, and the first one in sight.
    long: usize,
    line: usize,
    /// It goes with the next click.
    sure: bool,
    pub(super) writes: bool,
    edits: Option<Edit>,
    /// The first hour, and what that was for.
    hour: f32,
    shown: Option<Sight>,
    /// The day a week starts on, Monday being 0.
    first: i64,
    charts: Charts,
    maps: Vec<(Frame, Option<Arc<Picture>>)>,
    asked: Option<Frame>,
    /// The towns of addresses.
    towns: RefCell<HashMap<String, Option<At>>>,
}

impl Days {
    pub(super) fn new(window: HWND, store: &Store) -> Self {
        Self {
            own: Own::parse(&store.read(EVENTS)),
            all: Vec::new(),
            day: None,
            sight: None,
            from: None,
            open: None,
            left: None,
            long: 0,
            line: 0,
            sure: false,
            writes: false,
            edits: None,
            hour: 0.0,
            shown: None,
            first: now::first_weekday(),
            charts: Charts::new(window),
            maps: Vec::new(),
            asked: None,
            towns: RefCell::default(),
        }
    }

    fn day(&self) -> i64 {
        self.day.unwrap_or_else(today)
    }

    pub(super) fn has_own(&self) -> bool {
        !self.own.is_empty()
    }

    /// The meetings of the next days, and those that go on.
    pub(super) fn coming(&self, late: i64) -> impl Iterator<Item = &Meeting> {
        let now = utc();
        let all = self.all.iter().filter(|e| e.of != Of::Note).map(|e| &e.meeting);
        all.filter(move |m| m.end.max(m.start + late) > now && m.start < now + COMING)
    }

    /// What's on that day, the longer ones first.
    fn on(&self, day: i64) -> Vec<&Entry> {
        let mut all: Vec<_> = self.all.iter().filter(|e| e.span.on(day)).collect();
        all.sort_by_key(|e| (!e.span.is_long(), e.span.start));
        all
    }

    /// Where that is, or only the town if the calendar doesn't say more.
    fn spot(&self, e: &Entry) -> Option<Spot> {
        if let Some(at) = e.meeting.about.at {
            return Some(Spot { at, exact: true });
        }
        let address = e.address();
        if address.is_empty() {
            return None;
        }
        let mut towns = self.towns.borrow_mut();
        let look = || within(address).map(|t| t.at);
        let at = *towns.entry(address.to_owned()).or_insert_with(look);
        at.map(|at| Spot { at, exact: false })
    }

    /// The places of that day, one after the other, and which entries are there.
    fn stops(&self) -> Vec<&Entry> {
        let mut all = self.on(self.day());
        all.retain(|e| self.spot(e).is_some());
        all
    }
}

fn paint([r, g, b]: [u8; 3]) -> Paint {
    full(lifted([r, g, b].map(|v| v as f32 / 255.0)))
}

/// As if someone had typed it.
fn planned(e: &Entry) -> Plan {
    let (m, s) = (&e.meeting, e.span);
    let (what, place) = (m.title.clone(), m.about.address.clone());
    Plan { what, place, start: s.start, long: s.end - s.start, whole: s.whole, every: None }
}

/// `Fri 25, 13:00 – 14:00`, for what's being typed.
fn plan_words(p: &Plan) -> String {
    let end = p.start + p.long;
    match (p.whole, p.every) {
        (true, Some(e)) => e.says(p.start).into(),
        (true, _) if p.long > DAY => format!("{} – {}", day_at(p.start), day_at(end - DAY)),
        (true, _) => day_at(p.start),
        (_, Some(_)) => when(p.start, p.every),
        _ => format!("{}, {}", day_at(p.start), now::clock(&stamp(p.start))),
    }
}

/// The whole of it, for the page.
fn span_words(s: Span) -> String {
    let clock = |t| now::clock(&stamp(t));
    let (first, last) = s.days();
    let long = |d: i64| now::long_day(&stamp(d * DAY));
    match (s.whole, first == last) {
        (_, true) if s.whole => long(first),
        (true, _) => now::between(&stamp(first * DAY), &stamp(last * DAY), false),
        (_, true) if s.end > s.start => {
            format!("{}, {} – {}", long(first), clock(s.start), clock(s.end))
        }
        (_, true) => format!("{}, {}", long(first), clock(s.start)),
        _ => {
            let day = |t| now::day(&stamp(t));
            format!("{}, {} – {}, {}", day(s.start), clock(s.start), day(s.end), clock(s.end))
        }
    }
}

impl App {
    pub(super) fn has_calendars(&self) -> bool {
        self.settings.agenda
            || self.days.has_own()
            || !self.more.calendars.list.is_empty()
            || self.more.google.link == next::Link::On
            || self.more.feeds.link(Feed::Microsoft) == next::Link::On
    }

    /// Puts everything that's known in order, once some of it changed.
    pub(super) fn see_days(&mut self) {
        let entry = |meeting: Meeting, of| {
            let [start, end] = [meeting.start, meeting.end].map(wall);
            Entry { span: Span { start, end, whole: meeting.all_day }, meeting, of }
        };
        let google = &self.more.google.listed;
        let mut all: Vec<_> =
            google.events.iter().map(|e| entry(e.meeting.clone(), Of::Google)).collect();
        let outlook = &self.more.feeds.events;
        all.extend(outlook.iter().map(|e| entry(e.meeting.clone(), Of::Outlook)));
        // behind its link the same calendar is hours old
        let old = |address: &str| {
            !google.whose.is_empty() && whose(address) == Some(google.whose.clone())
        };
        let shown = |c: &Added| !c.hidden && !old(&c.address);
        for (i, c) in self.more.calendars.list.iter().enumerate().filter(|(_, c)| shown(c)) {
            let known = self.more.answers.iter().find(|a| a.address == c.address);
            let meetings = known.and_then(|a| a.meetings.as_ref()).into_iter().flatten();
            all.extend(meetings.map(|m| entry(m.clone(), Of::Link(i))));
        }
        all.sort_by(|a, b| (a.span.start, &a.meeting.title).cmp(&(b.span.start, &b.meeting.title)));
        // the same one can be in two calendars
        all.dedup_by(|a, b| {
            let (a, b) = (&a.meeting, &b.meeting);
            a.start == b.start && (a.id == b.id || a.title == b.title)
        });
        all.extend(around(&self.days.own.calendar()).into_iter().map(|m| entry(m, Of::Own)));
        if self.settings.notebook {
            let lines = self.more.notes.all().iter().filter(|l| !l.done);
            all.extend(lines.filter_map(|l| {
                // a task somewhere else has only a day
                let due = l.there.as_ref().and_then(|t| t.due);
                let (start, whole) = l.at.map(|at| (at, false)).or(due.map(|d| (d * DAY, true)))?;
                let end = if whole { start + DAY } else { start };
                let at = start - offset(start);
                let meeting = Meeting {
                    id: String::new(),
                    title: l.text.clone(),
                    place: String::new(),
                    start: at,
                    end: at + end - start,
                    all_day: whole,
                    link: None,
                    turn: String::new(),
                    about: Default::default(),
                };
                Some(Entry { meeting, span: Span { start, end, whole }, of: Of::Note })
            }));
        }
        all.sort_by_key(|e| e.span.start);
        self.days.all = all;
        self.see_meetings();
    }

    fn colour_of(&self, of: Of) -> Paint {
        match of {
            Of::Own => full(self.accent()),
            Of::Note => REMINDER,
            Of::Link(i) => self.calendar_colour(i),
            // the first ones nobody else has
            Of::Google => paint(SHADES[self.more.calendars.list.len() % SHADES.len()]),
            Of::Outlook => paint(SHADES[(self.more.calendars.list.len() + 1) % SHADES.len()]),
        }
    }

    pub(super) fn calendar_colour(&self, i: usize) -> Paint {
        let Some(c) = self.more.calendars.list.get(i) else { return REMINDER };
        let known = self.more.answers.iter().find(|a| a.address == c.address);
        let shade = |i: usize| paint(SHADES[i % SHADES.len()]);
        match (c.shade, known.and_then(|a| a.colour)) {
            (Some(s), _) => shade(s),
            (None, Some(own)) => paint(own),
            _ => shade(i),
        }
    }

    /// The next colour for one of them.
    pub(super) fn shade_calendar(&mut self, i: usize) {
        self.more.calendars.change(i, |c| {
            c.shade = Some(c.shade.map_or(0, |s| (s + 1) % SHADES.len()));
        });
    }

    fn sight(&self) -> Sight {
        if self.wide { self.days.sight.unwrap_or(self.settings.sight) } else { Sight::Week }
    }

    /// Whether there's time right now.
    fn free(&self) -> Time {
        let some = self.days.all.iter().filter(|e| e.of != Of::Note);
        time(&some.map(|e| e.span).collect::<Vec<_>>(), wall(utc()))
    }

    fn chart(&self, there: bool) -> Chart {
        match (there, self.settings.maps) {
            (false, _) => Chart::None,
            (_, false) => Chart::Off,
            _ => Chart::Shown,
        }
    }

    pub(super) fn agenda_size(&self) -> Agenda {
        let (large, sight, day) = (self.wide, self.sight(), self.days.day());
        let here = self.days.on(day);
        let links = &self.more.calendars.list;
        // one that's hidden can only come back from there
        let several = links.len() > 1 || self.days.has_own() || links.iter().any(|c| c.hidden);
        let is_today = day == today();
        let focus = is_today
            && !self.timers.has_focus()
            && match self.free() {
                Time::Free => true,
                Time::FreeUntil(t) => t - wall(utc()) >= GAP,
                Time::BusyUntil(_) => false,
            };
        let mut size = Agenda {
            sight,
            large,
            calendars: if large && several { links.len() } else { 0 },
            weeks: match sight {
                Sight::Month if large => {
                    island::day::agenda::sight(sight, day, self.days.first).1 / 7
                }
                _ => 0,
            },
            writes: self.days.writes && self.typing.is_some(),
            focus,
            away: !is_today,
            chart: if large && sight == Sight::Map {
                self.chart(!self.days.stops().is_empty())
            } else {
                Chart::None
            },
            ..Agenda::default()
        };
        let from = self.first_entry(&here, size.most());
        size.rows = (here.len() - from).min(size.most());
        for (i, e) in here.iter().skip(from).take(size.rows).enumerate() {
            size.joins |= (e.joins() as u16) << i;
        }
        size
    }

    /// What's over by now is above what's in sight.
    fn first_entry(&self, here: &[&Entry], most: usize) -> usize {
        let now = wall(utc());
        let next =
            || here.iter().position(|e| !e.span.is_long() && e.span.end.max(e.span.start) > now);
        let start = match self.days.from {
            Some(from) => from,
            None if self.days.day() == today() && here.len() > most => next().unwrap_or(0),
            None => 0,
        };
        start.min(here.len().saturating_sub(most))
    }

    pub(super) fn event_size(&self) -> Option<Page> {
        let e = self.days.open.as_ref()?;
        let (large, way) = (self.wide, self.way(e));
        let mut size = Page {
            large,
            joins: e.joins(),
            own: e.of == Of::Own || self.is_mine(e),
            changes: way.is_some(),
            here: matches!(way, Some(Way::Here(_))),
            place: !e.address().is_empty(),
            chart: self.chart(self.days.spot(e).is_some()),
            people: e.meeting.about.people.len().min(Page::most(large).0),
            notes: 0,
        };
        size.notes = self.days.long.min(size.fits());
        Some(size)
    }

    /// At Google, and nobody else has to hear of a change.
    fn is_mine(&self, e: &Entry) -> bool {
        e.of == Of::Google && self.more.google.event(&e.meeting.id).is_some_and(|g| g.mine)
    }

    fn way(&self, e: &Entry) -> Option<Way> {
        let typed = || sentence(&planned(e)).filter(|t| t.chars().count() <= LONGEST);
        match e.of {
            Of::Link(i) => {
                let from = self.more.calendars.list.get(i)?;
                let day = e.span.start.div_euclid(DAY);
                changes(&from.address, &e.meeting, day).map(Way::Browser)
            }
            Of::Own if e.meeting.turn.is_empty() => typed().map(Way::Here),
            Of::Google => {
                let here = if self.is_mine(e) { typed() } else { None };
                here.map(Way::Here).or_else(|| {
                    let page = self.more.google.event(&e.meeting.id).map(|g| g.page.clone());
                    page.filter(|p| !p.is_empty()).map(Way::Browser)
                })
            }
            Of::Outlook => {
                let mut all = self.more.feeds.events.iter();
                let page = all.find(|o| o.meeting.id == e.meeting.id).map(|o| o.page.clone());
                page.filter(|p| !p.is_empty()).map(Way::Browser)
            }
            _ => None,
        }
    }

    /// The days and everything on them, between the hours.
    fn blocks(&self) -> (i64, usize, usize, Vec<(usize, Block)>) {
        let (from, count) = sight(self.sight(), self.days.day(), self.days.first);
        let to = from + count as i64;
        let there = |e: &&(usize, &Entry)| {
            let (first, last) = e.1.span.days();
            first < to && last >= from
        };
        let some: Vec<_> = self.days.all.iter().enumerate().collect();
        let some: Vec<_> = some.iter().filter(there).copied().collect();
        let spans: Vec<_> = some.iter().map(|(_, e)| e.span).collect();
        let long = lines(&spans, from, count);
        let all = week(&spans, from, count, self.glides.hours.now(), long);
        (from, count, long, all.into_iter().map(|b| (some[b.i].0, b)).collect())
    }

    /// Something between the hours, or the day there.
    pub(super) fn find_block(&self, view: View, x: f32, y: f32) -> Option<Hit> {
        let View::Open(places::Page::Agenda(a)) = view else { return None };
        if !a.large || !matches!(a.sight, Sight::Day | Sight::Week) {
            return None;
        }
        let (_, count, long, all) = self.blocks();
        if let Some((i, _)) = all.iter().rev().find(|(_, b)| b.area.holds(x, y, 0.0)) {
            return Some(Hit::Button(Button::Event(*i)));
        }
        let hours = Agenda::hours(long);
        let col = (x - hours.left) / (hours.right - hours.left) * count as f32;
        let there = a.sight == Sight::Week && hours.holds(x, y, 0.0);
        there.then_some(Hit::Button(Button::Day((col as usize).min(count - 1))))
    }

    fn wanted_map(&self) -> Option<Frame> {
        if !self.settings.maps {
            return None;
        }
        let of = |spots: &[Spot], a: Area| Frame::of(spots, a.right - a.left, a.bottom - a.top);
        match self.view {
            View::Open(places::Page::Event(e)) => {
                of(&[self.days.spot(self.days.open.as_ref()?)?], e.map()?)
            }
            View::Open(places::Page::Agenda(a)) if a.chart == Chart::Shown => {
                let spots: Vec<_> =
                    self.days.stops().iter().filter_map(|e| self.days.spot(e)).collect();
                of(&spots, Agenda::MAP)
            }
            _ => None,
        }
    }

    fn chart_face(&self, all: &[(&Entry, Option<usize>)], a: Area) -> ChartFace {
        let spots: Vec<_> = all.iter().filter_map(|(e, _)| self.days.spot(e)).collect();
        let Some(frame) = Frame::of(&spots, a.right - a.left, a.bottom - a.top) else {
            return ChartFace { why: "Nothing on this day has a place", ..ChartFace::default() };
        };
        let known = self.days.maps.iter().find(|(f, _)| *f == frame);
        let mut pins: Vec<Pin> = Vec::new();
        for ((e, number), spot) in all.iter().zip(&spots) {
            let (mut x, y) = frame.place(spot.at);
            // two in the same town are next to each other
            while pins.iter().any(|p| (p.at.0 - x).abs() < 12.0 && (p.at.1 - y).abs() < 12.0) {
                x += 16.0;
            }
            let colour = self.colour_of(e.of);
            pins.push(Pin { at: (x, y), colour, number: *number, exact: spot.exact });
        }
        ChartFace {
            picture: known.and_then(|(_, p)| p.clone()),
            pins,
            why: if known.is_some() { "There’s no map right now" } else { "Getting the map …" },
        }
    }

    pub(super) fn hear_maps(&mut self) {
        for (frame, picture) in self.days.charts.found.try_iter() {
            if self.days.asked == Some(frame) {
                self.days.asked = None;
            }
            self.days.maps.push((frame, picture.map(Arc::new)));
            let many = self.days.maps.len().saturating_sub(MAPS);
            self.days.maps.drain(..many);
        }
    }

    /// Before each picture: where the hours are, how long the notes are, and which map
    /// is missing. Nothing stays as it was once the page is out of sight.
    pub(super) fn follow_days(&mut self, view: View) {
        let gone = self.brain.page_open() != Some(Tab::Calendar)
            && [AGENDA, EVENT].iter().all(|v| self.fades.views[*v].now() <= 0.0);
        if gone {
            let d = &mut self.days;
            (d.day, d.sight, d.from, d.open, d.left) = (None, None, None, None, None);
            (d.shown, d.sure, d.writes) = (None, false, false);
            // it may work the next time
            d.maps.retain(|(_, p)| p.is_some());
            return;
        }
        if self.typing.is_none() {
            (self.days.writes, self.days.edits) = (false, None);
        }
        match view {
            View::Open(places::Page::Agenda(a)) => {
                let hours = a.large && matches!(a.sight, Sight::Day | Sight::Week);
                let now = hours.then_some(a.sight);
                if now.is_some() {
                    let (from, count, long, _) = self.blocks();
                    let new = self.days.shown != now;
                    if new {
                        let spans: Vec<_> = self.days.all.iter().map(|e| e.span).collect();
                        self.days.hour = first_hour(&spans, from, count, wall(utc()), long);
                    }
                    self.days.hour = self.days.hour.clamp(0.0, last_hour(long));
                    self.glides.hours.aim(self.days.hour);
                    if new {
                        self.glides.hours.jump();
                    }
                }
                self.days.shown = now;
            }
            View::Open(places::Page::Event(e)) => self.measure_event(e),
            _ => {}
        }
        self.glides.notes.aim(self.days.line as f32);
        if let Some(frame) = self.wanted_map()
            && self.days.asked != Some(frame)
            && self.days.maps.iter().all(|(f, _)| *f != frame)
        {
            self.days.asked = Some(frame);
            self.days.charts.ask(frame);
        }
    }

    fn measure_event(&mut self, size: Page) {
        let Some(e) = &self.days.open else { return };
        let (left, right) = size.sides();
        self.days.long = self.canvas.measure_notes(&e.meeting.about.notes, right - left - 14.0);
        self.days.line = self.days.line.min(self.days.long.saturating_sub(size.fits()));
    }

    pub(super) fn agenda_face(&self) -> AgendaFace {
        let size = self.agenda_size();
        let (day, this, wall_now) = (self.days.day(), today(), wall(utc()));
        let at = |d: i64| stamp(d * DAY);
        let here = self.days.on(day);
        let from = self.first_entry(&here, size.most());
        let spans: Vec<_> =
            here.iter().filter(|e| e.of != Of::Note).map(|e| (e.span, e.of)).collect();
        let clash = clashes(&spans.iter().map(|(s, _)| *s).collect::<Vec<_>>());
        let clash = |e: &Entry| {
            e.of != Of::Note && spans.iter().zip(&clash).any(|((s, _), c)| *c && *s == e.span)
        };
        let stops = if size.sight == Sight::Map && size.large { self.days.stops() } else { vec![] };
        let pin = |e: &Entry| stops.iter().position(|s| std::ptr::eq(*s, e)).map(|i| i + 1);
        let rows = here.iter().skip(from).take(size.rows).map(|e| {
            let [time, until] = e.times();
            let mut about = e.about().to_owned();
            if clash(e) {
                about = match about.is_empty() {
                    true => "Overlaps".into(),
                    false => format!("{}, {about}", "Overlaps"),
                };
            }
            if size.large {
                let when = match until.is_empty() {
                    true => time.to_owned(),
                    false => format!("{time} – {until}"),
                };
                about = if about.is_empty() { when } else { format!("{when}, {about}") };
            }
            let left = e.span.start - wall_now;
            EntryFace {
                time,
                until,
                title: e.meeting.title.clone(),
                about,
                colour: self.colour_of(e.of),
                soon: !e.span.is_long() && left < 15 * 60 && e.span.end > wall_now,
                past: e.span.end.max(e.span.start) <= wall_now,
                clash: clash(e),
                pin: pin(e),
            }
        });
        let shows = matches!(size.sight, Sight::Month) && size.large;
        let (first, count) = match size.sight {
            Sight::Month => sight(Sight::Month, day, self.days.first),
            _ => sight(Sight::Week, day, self.days.first),
        };
        let (_, month_of, _) = date(day);
        let high = Agenda { sight: Sight::Month, ..size }.day(0);
        let fits = ((high.bottom - high.top - 17.0) / 14.0) as usize;
        let all: Vec<_> = self.days.all.iter().map(|e| e.span).collect();
        let days = (first..first + count as i64).map(|d| {
            let (some, more) = month(&all, d, if shows { fits } else { usize::MAX });
            let name = |i: &usize| {
                let e = &self.days.all[*i];
                (if shows { e.meeting.title.clone() } else { String::new() }, self.colour_of(e.of))
            };
            let (_, month, number) = date(d);
            DayFace {
                name: now::day_name(&at(d), true),
                number: number.to_string(),
                today: d == this,
                picked: d == day,
                other: shows && month != month_of,
                on: some.iter().take(if shows { fits } else { 3 }).map(name).collect(),
                more,
            }
        });
        let clock = |t| now::clock(&stamp(t));
        let caption = match (here.len(), self.free()) {
            (_, Time::Free) if day == this => "Free for the rest of the day".into(),
            (_, Time::FreeUntil(t)) if day == this => format!("Free until {}", clock(t)),
            (_, Time::BusyUntil(t)) if day == this => format!("Busy until {}", clock(t)),
            (0, _) => String::new(),
            (1, _) => "1 event".into(),
            (n, _) => format!("{n} events"),
        };
        let typed = self.typing.as_ref().filter(|_| size.writes);
        let mut face = AgendaFace {
            size,
            title: match size.sight {
                Sight::Week if size.large => {
                    now::between(&at(first), &at(first + count as i64 - 1), false)
                }
                Sight::Month => now::between(&at(day), &at(day), true),
                _ => now::long_day(&at(day)),
            },
            day: now::long_day(&at(day)),
            caption,
            typed: typed.map(|t| t.text.face()),
            wrong: typed.is_some_and(|t| t.wrong),
            comes: typed
                .and_then(|t| plan(&t.text, wall_now, day))
                .map(|p| plan_words(&p))
                .unwrap_or_default(),
            days: days.collect(),
            rows: rows.collect(),
            empty: self.empty_day(),
            opens: self.settings.opens.name(),
            ..AgendaFace::default()
        };
        if !size.large {
            return face;
        }
        face.calendars = (0..size.calendars)
            .map(|i| {
                let c = &self.more.calendars.list[i];
                (c.title().to_owned(), self.calendar_colour(i), !c.hidden)
            })
            .collect();
        match size.sight {
            Sight::Day | Sight::Week => {
                let (from, count, long, blocks) = self.blocks();
                let hour = (wall_now.rem_euclid(DAY) / 60) as f32 / 60.0;
                (face.long, face.count, face.from) = (long, count, self.glides.hours.now());
                face.hours = (0..24).map(now::hour).collect();
                face.now = (from..from + count as i64)
                    .contains(&this)
                    .then(|| ((this - from) as usize, hour));
                let block = |(i, block): (usize, Block)| {
                    let e = &self.days.all[i];
                    let [time, until] = e.times();
                    PieceFace {
                        i,
                        block,
                        title: e.meeting.title.clone(),
                        time: match until.is_empty() || count > 1 {
                            true => time,
                            false => format!("{time} – {until}"),
                        },
                        colour: self.colour_of(e.of),
                        past: e.span.end.max(e.span.start) <= wall_now,
                        reminder: e.of == Of::Note,
                    }
                };
                face.blocks = blocks.into_iter().map(block).collect();
            }
            Sight::Map => {
                let all: Vec<_> =
                    stops.iter().enumerate().map(|(i, e)| (*e, Some(i + 1))).collect();
                face.map = self.chart_face(&all, Agenda::MAP);
            }
            Sight::Month => {}
        }
        face
    }

    /// What it says on a day without anything.
    fn empty_day(&self) -> [&'static str; 2] {
        let answers = &self.more.answers;
        let links = &self.more.calendars.list;
        if links.is_empty() || answers.iter().any(|a| a.meetings.is_some()) {
            return ["Nothing on this day", "Add something with the plus"];
        }
        match answers.is_empty() {
            true => ["Getting your calendar …", "That only takes a moment"],
            false => ["Your calendar isn’t there", "The settings say more about it"],
        }
    }

    pub(super) fn event_face(&self) -> Option<EventFace> {
        let Some(e) = &self.days.open else { return self.days.left.clone() };
        let size = self.event_size()?;
        let about = &e.meeting.about;
        let name = |p: &Person| match (p.hosts, p.comes) {
            (true, _) => format!("{} invites", p.name),
            (_, Comes::Maybe) => format!("{}, maybe", p.name),
            (_, Comes::No) => format!("{} can’t come", p.name),
            _ => p.name.clone(),
        };
        let mut people: Vec<_> = about.people.iter().map(|p| (p.comes, name(p))).collect();
        let many = people.len();
        if !size.large && many > 1 {
            let names: Vec<_> = about.people.iter().map(|p| p.name.as_str()).collect();
            people = vec![(Comes::Unsaid, names.join(", "))];
        } else if many > size.people {
            people.truncate(size.people.saturating_sub(1));
            people.push((Comes::Unsaid, format!("{} more", many - people.len())));
        }
        Some(EventFace {
            size,
            title: e.meeting.title.clone(),
            when: span_words(e.span),
            from: match e.of {
                Of::Link(i) => self.more.calendars.list.get(i).map(|c| c.title().to_owned()),
                Of::Google => Some("Google Calendar".into()),
                Of::Outlook => Some("Outlook".into()),
                _ => None,
            }
            .unwrap_or_default(),
            colour: self.colour_of(e.of),
            address: about.address.clone(),
            people,
            notes: about.notes.clone(),
            scrolled: self.glides.notes.now(),
            map: match size.map() {
                Some(a) if size.chart == Chart::Shown => self.chart_face(&[(e, None)], a),
                _ => ChartFace::default(),
            },
            opens: self.settings.opens.name(),
            sure: self.days.sure,
        })
    }

    fn open_event(&mut self, e: Entry) {
        if e.of == Of::Note {
            return self.open_pane(Pane::Notes);
        }
        self.stop_typing();
        (self.days.open, self.days.left) = (Some(e), None);
        (self.days.line, self.days.long, self.days.sure) = (0, 0, false);
        self.glides.notes.aim(0.0);
        self.glides.notes.jump();
        if let Some(size) = self.event_size() {
            self.measure_event(size);
        }
    }

    /// The page of the meeting that's about to start.
    pub(super) fn open_next(&mut self) {
        self.open(Tab::Calendar);
        let next = self.more.next.clone();
        let is = |e: &&Entry| next.as_ref() == Some(&e.meeting);
        if let Some(e) = self.days.all.iter().find(is).cloned() {
            self.open_event(e);
        }
    }

    /// Back to the calendar. False if nothing was open.
    pub(super) fn leave_event(&mut self) -> bool {
        self.days.left = self.event_face();
        self.days.open.take().is_some()
    }

    pub(super) fn scroll_agenda(&mut self, by: isize) {
        let up = |from: usize, most: usize| from.saturating_add_signed(by).min(most);
        match self.view() {
            View::Open(places::Page::Event(e)) => {
                let by = by * LINES as isize;
                let most = self.days.long.saturating_sub(e.fits());
                self.days.line = self.days.line.saturating_add_signed(by).min(most);
            }
            View::Open(places::Page::Agenda(a)) => {
                let beside = self.spot.0 >= Agenda::SIDE.left + Hub::OUT;
                match a.sight {
                    Sight::Day | Sight::Week if a.large && !beside => {
                        self.days.hour += HOURS * by as f32;
                    }
                    // one month for each turn of the wheel
                    Sight::Month if a.large && !beside => {
                        if self.skipped.is_none_or(|t| t.elapsed() > SKIPS) {
                            self.skipped = Some(Instant::now());
                            self.pick_day(turned(a.sight, self.days.day(), by > 0));
                        }
                    }
                    _ => {
                        let here = self.days.on(self.days.day());
                        let from = self.first_entry(&here, a.most());
                        let most = here.len().saturating_sub(a.most());
                        self.days.from = Some(up(from, most));
                    }
                }
            }
            _ => {}
        }
    }

    fn pick_day(&mut self, day: i64) {
        self.days.day = Some(day).filter(|d| *d != today());
        self.days.from = None;
    }

    /// Where the pins of a map are, in whoever opens it.
    fn open_places(&self, all: &[&Entry]) {
        let mut stops: Vec<Stop> = Vec::new();
        for e in all {
            let stop = Stop { words: e.address(), at: e.meeting.about.at };
            if stops.last() != Some(&stop) {
                stops.push(stop);
            }
        }
        if let Some(link) = self.settings.opens.link(&stops) {
            others::open(&link);
        }
    }

    pub(super) fn click_agenda(&mut self, b: Button) -> bool {
        match self.view() {
            View::Open(places::Page::Agenda(a)) => self.click_day(b, a),
            View::Open(places::Page::Event(_)) => self.click_event(b),
            _ => false,
        }
    }

    fn click_day(&mut self, b: Button, a: Agenda) -> bool {
        let day = self.days.day();
        let row = |s: &Self, i: usize| {
            let here = s.days.on(day);
            here.get(s.first_entry(&here, a.most()) + i).map(|e| (*e).clone())
        };
        match b {
            Button::Sight(s) => {
                self.days.sight = Some(s);
                self.days.from = None;
            }
            Button::Today => self.pick_day(today()),
            Button::Turn(on) => self.pick_day(turned(a.sight, day, on)),
            Button::Day(i) => {
                let of = if a.large && a.sight == Sight::Month { a.sight } else { Sight::Week };
                self.pick_day(sight(of, day, self.days.first).0 + i as i64);
            }
            Button::Event(i) => {
                if let Some(e) = self.days.all.get(i).cloned() {
                    self.open_event(e);
                }
            }
            Button::Row(i) => {
                if let Some(e) = row(self, i) {
                    self.open_event(e);
                }
            }
            Button::RowEnd(i) => {
                if let Some(link) = row(self, i).and_then(|e| e.meeting.link) {
                    others::open(&link);
                }
            }
            Button::Calendar(i) => {
                self.more.calendars.change(i, |c| c.hidden = !c.hidden);
                self.see_days();
            }
            Button::Write if a.writes => self.stop_typing(),
            Button::Write => self.write_day(),
            Button::Place | Button::Chart => {
                let all: Vec<_> = self.days.stops();
                self.open_places(&all);
            }
            Button::Allow => self.change(|s| s.maps = true),
            Button::Site => others::open(RIGHTS),
            _ => return false,
        }
        true
    }

    fn click_event(&mut self, b: Button) -> bool {
        let Some(e) = self.days.open.clone() else { return false };
        // anything else means it stays
        let sure = std::mem::take(&mut self.days.sure);
        match b {
            Button::Before | Button::Tab(Tab::Calendar) => _ = self.leave_event(),
            Button::Join => {
                if let Some(link) = &e.meeting.link {
                    others::open(link);
                }
            }
            Button::Place | Button::Chart => self.open_places(&[&e]),
            Button::Allow => self.change(|s| s.maps = true),
            Button::Site => others::open(RIGHTS),
            Button::Write => match self.way(&e) {
                Some(Way::Here(text)) => self.type_again(e, &text),
                Some(Way::Browser(link)) => others::open(&link),
                None => {}
            },
            Button::Delete if !sure => self.days.sure = true,
            Button::Delete => {
                self.leave_event();
                if e.of == Of::Google {
                    self.more.google.delete(e.meeting.id);
                } else {
                    self.days.own.remove(&e.meeting.id);
                    self.keep_days();
                }
            }
            _ => return false,
        }
        true
    }

    /// The view that was just picked in the settings, or the map.
    pub(super) fn show_days(&mut self, map: bool) {
        (self.days.sight, self.days.open) = (None, None);
        if map && self.settings.maps && !self.days.stops().is_empty() {
            self.days.sight = Some(Sight::Map);
        }
    }

    /// Someone types something new.
    pub(super) fn write_day(&mut self) {
        self.start_typing();
        (self.days.writes, self.days.edits) = (true, None);
    }

    fn type_again(&mut self, e: Entry, text: &str) {
        let Some(was) = plan(text, e.span.start, 0) else { return };
        self.leave_event();
        self.pick_day(e.span.start.div_euclid(DAY));
        self.write_day();
        if let Some(t) = &mut self.typing {
            t.text.insert(text, LONGEST);
        }
        self.days.edits = Some(Edit { id: e.meeting.id, of: e.of, was });
    }

    pub(super) fn is_on_agenda(&self) -> bool {
        matches!(self.view(), View::Open(places::Page::Agenda(_)))
    }

    /// Enter was pressed there.
    pub(super) fn write_event(&mut self) {
        let Some(text) = self.typing.as_ref().map(|t| t.text.clone()) else { return };
        let edit = self.days.edits.clone();
        // one that's there already can't start to come back
        let plan = plan(&text, wall(utc()), self.days.day())
            .filter(|p| edit.is_none() || p.every.is_none());
        let done = plan.filter(|p| match &edit {
            None if self.adds_to_google() => {
                self.more.google.add(p.clone());
                true
            }
            None => self.add_own(p),
            Some(e) if e.of == Of::Google => {
                self.more.google.change(e.id.clone(), e.was.clone(), p.clone());
                true
            }
            Some(e) => {
                self.days.own.remove(&e.id);
                self.add_own(p)
            }
        });
        match done {
            Some(p) => {
                self.stop_typing();
                self.pick_day(p.start.div_euclid(DAY));
                self.keep_days();
            }
            None => {
                if let Some(t) = &mut self.typing {
                    t.wrong = true;
                }
            }
        }
    }

    fn add_own(&mut self, p: &Plan) -> bool {
        let id = format!("own-{}-{}", utc(), self.days.all.len());
        self.days.own.add(&id, p)
    }

    fn adds_to_google(&self) -> bool {
        self.settings.google && self.more.google.link == next::Link::On
    }

    /// Connects Google Calendar, or lets go of it.
    pub(super) fn link_google(&mut self) {
        if matches!(self.more.google.link, next::Link::On | next::Link::Waits) {
            self.more.google.unlink();
            return self.see_days();
        }
        let tint = self.accent();
        self.more.google.link(tint);
        // without a way for the browser to answer, that's it already
        self.see_link(Ally::Google, next::Link::Waits, self.more.google.link);
    }

    pub(super) fn hear_google(&mut self) {
        for news in self.more.google.news.try_iter().collect::<Vec<_>>() {
            let now = self.more.google.link;
            match news {
                // someone connects it again already
                google::News::Link(next::Link::Off) if now == next::Link::Waits => {}
                google::News::Link(link) => {
                    self.more.google.link = link;
                    if link != next::Link::On {
                        self.more.google.listed = Default::default();
                    }
                    self.see_link(Ally::Google, now, link);
                }
                google::News::Listed(all) if now == next::Link::On => self.more.google.listed = all,
                google::News::Listed(_) => {}
                google::News::Lost(p, why) => {
                    // nobody has to type it twice
                    let words = match self.add_own(&p) {
                        true => format!("{}. {} is only on this PC", why, p.what),
                        false => why.into(),
                    };
                    self.store.keep(EVENTS, &self.days.own.write());
                    self.say(words, Icon::Ended(false), Tap::Nothing, None);
                }
                google::News::Not(why) => {
                    self.say(why.into(), Icon::Ended(false), Tap::Nothing, None);
                }
            }
        }
    }

    fn keep_days(&mut self) {
        self.store.keep(EVENTS, &self.days.own.write());
        self.see_days();
    }

    pub(super) fn forget_days(&mut self) {
        self.days.own = Own::default();
        self.days.open = None;
        self.days.maps.clear();
        self.days.towns.borrow_mut().clear();
        self.keep_days();
    }
}
