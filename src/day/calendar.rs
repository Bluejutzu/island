//! Reads calendars the way every program can write them (iCalendar, RFC 5545):
//! meetings, also those that come again, when they are here, and where to join.

use std::sync::Arc;

use crate::day::weather::At;
use crate::music::next::base64;

/// Seconds since 1970, in UTC.
pub type Time = i64;
const DAY: i64 = 86_400;
/// More than anyone's calendar has. A broken one mustn't keep the PC busy.
const EVENTS: usize = 20_000;
/// The most meetings it finds at once.
const FOUND: usize = 4_000;
const ROUNDS: usize = 4_000;
/// Days that have to be counted from the first one on, which is 54 years of them.
const COUNTED: usize = 20_000;
/// The most letters of notes, and people, anyone looks at.
const NOTES: usize = 4_000;
const PEOPLE: usize = 60;
/// How many calendars someone can add.
pub const CALENDARS: usize = 8;

/// Whoever knows how far the clock on the wall is from UTC: seconds to add to that,
/// for a time as the wall has it.
pub type Offset<'a> = &'a dyn Fn(i64) -> i64;

/// What else there is to know about a meeting.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct About {
    pub notes: String,
    /// All of the place, the way a map wants it.
    pub address: String,
    /// Where that is, if the calendar says so.
    pub at: Option<At>,
    pub people: Vec<Person>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub comes: Comes,
    pub hosts: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Comes {
    /// Nobody knows yet.
    #[default]
    Unsaid,
    Yes,
    Maybe,
    No,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Meeting {
    /// The same for each time a meeting comes again.
    pub id: String,
    pub title: String,
    pub place: String,
    pub start: Time,
    pub end: Time,
    pub all_day: bool,
    /// Where to join it.
    pub link: Option<String>,
    /// When it would be, in UTC, if it's one of those that come again.
    pub turn: String,
    /// The same one for each time it comes again.
    pub about: Arc<About>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Zone {
    Utc,
    /// Wherever someone is.
    Local,
    Named(String),
}

/// As the clock on a wall in `zone` has it: seconds since 1970 there.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Stamp {
    wall: i64,
    zone: Zone,
    /// Only a day.
    whole: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Every {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Rule {
    every: Every,
    step: i64,
    count: Option<usize>,
    /// On the wall, and in UTC or not.
    until: Option<Stamp>,
    /// Which of them in the month, or 0 for all, and the day, Monday being 0.
    days: Vec<(i32, i64)>,
    month_days: Vec<i32>,
    months: Vec<i64>,
    places: Vec<i32>,
    week_starts: i64,
}

#[derive(Clone, Debug)]
struct Event {
    id: String,
    title: String,
    place: String,
    link: Option<String>,
    about: Arc<About>,
    start: Stamp,
    long: i64,
    rules: Vec<Rule>,
    more: Vec<Stamp>,
    not: Vec<Stamp>,
    /// Which one of those that come again this is instead of.
    instead: Option<Stamp>,
    cancelled: bool,
}

/// One of the two clocks of a time zone.
#[derive(Clone, Debug)]
struct Clock {
    from: i64,
    rule: Option<Rule>,
    offset: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Calendar {
    pub name: String,
    /// The one it has where it comes from.
    pub colour: Option<[u8; 3]>,
    events: Vec<Event>,
    zones: Vec<(String, Vec<Clock>)>,
}

/// Days since 1970 of a date.
pub fn days(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let of_era = year.rem_euclid(400);
    let of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    era * 146_097 + of_era * 365 + of_era / 4 - of_era / 100 + of_year - 719_468
}

/// And back.
pub fn date(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z.rem_euclid(146_097);
    let years = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * years + years / 4 - years / 100);
    let m = (5 * of_year + 2) / 153;
    let month = if m < 10 { m + 3 } else { m - 9 };
    (years + era * 400 + (month <= 2) as i64, month, of_year - (153 * m + 2) / 5 + 1)
}

/// `24 Dec`. The month is counted from 0.
pub fn short_date(day: usize, month: usize) -> String {
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    MONTHS.get(month).map_or(String::new(), |m| format!("{day} {m}"))
}

/// Monday is 0.
pub fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

fn month_long(year: i64, month: i64) -> i64 {
    let next = if month == 12 { days(year + 1, 1, 1) } else { days(year, month + 1, 1) };
    next - days(year, month, 1)
}

/// `NAME;WITH=THIS:value`, with long lines put together again.
struct Entry {
    name: String,
    with: Vec<(String, String)>,
    value: String,
}

impl Entry {
    fn read(line: &str) -> Option<Self> {
        let mut quoted = false;
        let colon = line.char_indices().find(|(_, c)| {
            quoted ^= *c == '"';
            *c == ':' && !quoted
        });
        let (head, value) = line.split_at(colon?.0);
        let mut parts = head.split(';');
        let name = parts.next()?.trim().to_ascii_uppercase();
        let with = parts.filter_map(|p| p.split_once('='));
        let with = with.map(|(n, v)| (n.to_ascii_uppercase(), v.trim_matches('"').into()));
        Some(Self { name, with: with.collect(), value: value[1..].into() })
    }

    fn of(&self, name: &str) -> Option<&str> {
        self.with.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    fn words(&self) -> String {
        let mut out = String::new();
        let mut chars = self.value.chars();
        while let Some(c) = chars.next() {
            match c {
                '\\' => match chars.next() {
                    Some('n' | 'N') => out.push('\n'),
                    Some(c) => out.push(c),
                    None => {}
                },
                c => out.push(c),
            }
        }
        out.trim().into()
    }

    fn stamps(&self) -> Vec<Stamp> {
        let zone = match self.of("TZID") {
            Some(z) => Zone::Named(z.into()),
            None => Zone::Local,
        };
        // of a time from one to another only the start counts
        let one = |v: &str| Stamp::read(v.split('/').next()?, &zone);
        self.value.split(',').filter_map(one).collect()
    }
}

impl Stamp {
    /// `20261225T140500Z` or `20261225`.
    fn read(text: &str, zone: &Zone) -> Option<Self> {
        let text = text.trim();
        let (text, zone) = match text.strip_suffix(['Z', 'z']) {
            Some(t) => (t, Zone::Utc),
            None => (text, zone.clone()),
        };
        if !text.is_ascii() || text.len() < 8 {
            return None;
        }
        let number = |from: usize, to: usize| text.get(from..to)?.parse::<i64>().ok();
        let (y, m, d) = (number(0, 4)?, number(4, 6)?, number(6, 8)?);
        if !(1..=12).contains(&m) || !(1..=31).contains(&d) || y < 1000 {
            return None;
        }
        let day = days(y, m, d) * DAY;
        if text.len() == 8 {
            return Some(Self { wall: day, zone: Zone::Local, whole: true });
        }
        let (h, min) = (number(9, 11)?, number(11, 13)?);
        let s = number(13, 15).unwrap_or(0);
        let fine = (0..24).contains(&h) && (0..60).contains(&min) && (0..=60).contains(&s);
        fine.then_some(Self { wall: day + h * 3600 + min * 60 + s, zone, whole: false })
    }
}

/// `PT1H30M`, `P1D`, `P2W`.
fn duration(text: &str) -> Option<i64> {
    let rest = text.trim().trim_start_matches('+').strip_prefix('P')?;
    let (mut total, mut number) = (0i64, 0i64);
    for c in rest.chars() {
        match c {
            '0'..='9' => number = number.checked_mul(10)?.checked_add(c as i64 - 48)?,
            'T' => {}
            c => {
                let of = match c {
                    'W' => 7 * DAY,
                    'D' => DAY,
                    'H' => 3600,
                    'M' => 60,
                    'S' => 1,
                    _ => return None,
                };
                total = total.checked_add(number.checked_mul(of)?)?;
                number = 0;
            }
        }
    }
    Some(total)
}

/// `+0100`
fn offset(text: &str) -> Option<i64> {
    let text = text.trim();
    let sign = if text.starts_with('-') { -1 } else { 1 };
    let digits = text.trim_start_matches(['+', '-']);
    let number = |from: usize, to: usize| digits.get(from..to)?.parse::<i64>().ok();
    Some(sign * (number(0, 2)? * 3600 + number(2, 4)? * 60 + number(4, 6).unwrap_or(0)))
}

fn day_named(name: &str) -> Option<i64> {
    ["MO", "TU", "WE", "TH", "FR", "SA", "SU"].iter().position(|d| *d == name).map(|i| i as i64)
}

impl Rule {
    fn read(text: &str) -> Option<Self> {
        let mut new = Self {
            every: Every::Day,
            step: 1,
            count: None,
            until: None,
            days: Vec::new(),
            month_days: Vec::new(),
            months: Vec::new(),
            places: Vec::new(),
            week_starts: 0,
        };
        let mut known = false;
        for (name, value) in text.split(';').filter_map(|p| p.split_once('=')) {
            let value = value.trim();
            fn list<T: std::str::FromStr>(v: &str) -> Vec<T> {
                v.split(',').filter_map(|v| v.trim().parse().ok()).collect()
            }
            match name.trim().to_ascii_uppercase().as_str() {
                "FREQ" => {
                    known = true;
                    new.every = match value {
                        "DAILY" => Every::Day,
                        "WEEKLY" => Every::Week,
                        "MONTHLY" => Every::Month,
                        "YEARLY" => Every::Year,
                        // nobody meets every minute
                        _ => return None,
                    };
                }
                "INTERVAL" => new.step = value.parse().ok().filter(|s| (1..10_000).contains(s))?,
                "COUNT" => new.count = value.parse().ok(),
                "UNTIL" => new.until = Stamp::read(value, &Zone::Local),
                "BYDAY" => {
                    let one = |v: &str| {
                        let v = v.trim();
                        let (nth, day) = v.split_at_checked(v.len().checked_sub(2)?)?;
                        let nth = if nth.is_empty() { 0 } else { nth.parse().ok()? };
                        Some((nth, day_named(day)?))
                    };
                    new.days = value.split(',').filter_map(one).collect();
                }
                "BYMONTHDAY" => new.month_days = list(value),
                "BYMONTH" => new.months = list(value),
                "BYSETPOS" => new.places = list(value),
                "WKST" => new.week_starts = day_named(value).unwrap_or(0),
                _ => {}
            }
        }
        known.then_some(new)
    }

    /// The days of one month that count.
    fn in_month(&self, year: i64, month: i64, usual: i64) -> Vec<i64> {
        let (first, long) = (days(year, month, 1), month_long(year, month));
        let mut out = Vec::new();
        if !self.month_days.is_empty() {
            for d in &self.month_days {
                let d = *d as i64;
                let d = if d < 0 { long + d + 1 } else { d };
                let day = first + d - 1;
                let fits =
                    self.days.is_empty() || self.days.iter().any(|(_, name)| *name == weekday(day));
                if (1..=long).contains(&d) && fits {
                    out.push(day);
                }
            }
        } else if !self.days.is_empty() {
            for (nth, name) in &self.days {
                let one = first + (name - weekday(first)).rem_euclid(7);
                let all: Vec<_> =
                    (0..5).map(|w| one + 7 * w).filter(|d| *d < first + long).collect();
                match *nth {
                    0 => out.extend(all),
                    n if n > 0 => out.extend(all.get(n as usize - 1)),
                    n => {
                        out.extend(all.len().checked_sub(n.unsigned_abs() as usize).map(|i| all[i]))
                    }
                }
            }
        } else if usual <= long {
            out.push(first + usual - 1);
        }
        out
    }

    /// The days it comes on, one period after the other, from that of `start` on.
    fn period(&self, start: i64, n: i64) -> Vec<i64> {
        let (year, month, day) = date(start);
        let by_month = |m: i64| self.months.is_empty() || self.months.contains(&m);
        let mut out = match self.every {
            Every::Day => {
                let d = start + n * self.step;
                let on = self.days.is_empty() || self.days.iter().any(|(_, w)| *w == weekday(d));
                let (_, m, of) = date(d);
                let dated = self.month_days.is_empty() || self.month_days.contains(&(of as i32));
                if on && dated && by_month(m) { vec![d] } else { Vec::new() }
            }
            Every::Week => {
                let into = (weekday(start) - self.week_starts).rem_euclid(7);
                let week = start - into + 7 * n * self.step;
                let on = |w: i64| week + (w - self.week_starts).rem_euclid(7);
                let mut out: Vec<_> = self.days.iter().map(|(_, w)| on(*w)).collect();
                if out.is_empty() {
                    out.push(on(weekday(start)));
                }
                out.retain(|d| by_month(date(*d).1));
                out
            }
            Every::Month => {
                let at = year * 12 + month - 1 + n * self.step;
                let (y, m) = (at.div_euclid(12), at.rem_euclid(12) + 1);
                if by_month(m) { self.in_month(y, m, day) } else { Vec::new() }
            }
            Every::Year => {
                let y = year + n * self.step;
                let own = [month];
                let months = if self.months.is_empty() { &own[..] } else { &self.months };
                let fine = months.iter().filter(|m| (1..=12).contains(*m));
                fine.flat_map(|m| self.in_month(y, *m, day)).collect()
            }
        };
        out.sort_unstable();
        out.dedup();
        if !self.places.is_empty() {
            let n = out.len() as i32;
            let at = |p: &i32| if *p > 0 { p - 1 } else { n + p };
            let wanted: Vec<_> = self.places.iter().map(at).collect();
            let mut i = -1;
            out.retain(|_| {
                i += 1;
                wanted.contains(&i)
            });
        }
        out
    }

    /// When it comes, on the wall, from `from` to `to`.
    fn walls(&self, start: i64, from: i64, to: i64) -> Vec<i64> {
        let (day, time) = (start.div_euclid(DAY), start.rem_euclid(DAY));
        let until = self.until.as_ref().map(|u| {
            // one in UTC may be off by some hours here, which `between` looks at
            let spare = if u.whole {
                DAY - 1
            } else if u.zone == Zone::Utc {
                DAY
            } else {
                0
            };
            u.wall + spare
        });
        let last = until.map_or(to, |u| u.min(to));
        // what's long over needn't be counted, unless there's only so many of them
        let ahead = (from.div_euclid(DAY) - day) / self.step;
        let skip = match self.every {
            _ if self.count.is_some() => 0,
            Every::Day => ahead - 1,
            Every::Week => ahead / 7 - 2,
            Every::Month => ahead / 31 - 2,
            Every::Year => ahead / 366 - 2,
        };
        let (mut out, mut left) = (Vec::new(), self.count.unwrap_or(usize::MAX));
        let daily = matches!(self.every, Every::Day) && self.count.is_some();
        for n in (skip.max(0)..).take(if daily { COUNTED } else { ROUNDS }) {
            for d in self.period(day, n) {
                let wall = d * DAY + time;
                if wall < start {
                    continue;
                }
                if left == 0 || wall > last {
                    return out;
                }
                left -= 1;
                if wall >= from {
                    out.push(wall);
                }
            }
            // a rule that never fits goes past the end as well
            let passed = match self.every {
                Every::Day => n * self.step,
                Every::Week => (n - 1) * 7 * self.step,
                Every::Month => (n - 1) * 28 * self.step,
                Every::Year => (n - 1) * 365 * self.step,
            };
            if (day + passed) * DAY > last + 2 * DAY {
                break;
            }
        }
        out
    }
}

/// Where people meet: the site, and what its links have in them.
const ROOMS: [(&str, &str); 14] = [
    ("teams.microsoft.com", "/meet"),
    ("teams.live.com", "/meet"),
    ("teams.cloud.microsoft", "/meet"),
    ("meet.google.com", "/"),
    ("zoom.us", "/j/"),
    ("zoom.us", "/my/"),
    ("zoom.us", "/w/"),
    ("zoomgov.com", "/j/"),
    ("webex.com", "/"),
    ("whereby.com", "/"),
    ("meet.jit.si", "/"),
    ("gotomeeting.com", "/join"),
    ("meet.goto.com", "/"),
    ("chime.aws", "/"),
];

/// The first link in there that leads to a call.
pub fn room(text: &str) -> Option<String> {
    let mut rest = text;
    while let Some(at) = rest.find("https://") {
        rest = &rest[at..];
        let end =
            rest.find(|c: char| c.is_whitespace() || c.is_control() || "<>\"'\\)]".contains(c));
        let link = rest[..end.unwrap_or(rest.len())].trim_end_matches(['.', ',', ';']);
        if is_room(link) {
            return Some(link.into());
        }
        rest = &rest["https://".len()..];
    }
    None
}

fn is_room(link: &str) -> bool {
    let Some(rest) = link.strip_prefix("https://") else { return false };
    let (host, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let of = |site: &str| {
        host.strip_suffix(site).is_some_and(|sub| {
            let fine = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '.';
            sub.is_empty() || sub.ends_with('.') && sub.chars().all(fine)
        })
    };
    ROOMS.iter().any(|(site, part)| of(site) && path.contains(part) && path.len() > 1)
}

/// What that place is called.
pub fn room_name(link: &str) -> &'static str {
    let host = link.trim_start_matches("https://").split('/').next().unwrap_or_default();
    match host {
        h if h.contains("teams") => "Teams",
        h if h.contains("zoom") => "Zoom",
        h if h.contains("google") => "Meet",
        h if h.contains("webex") => "Webex",
        _ => "the call",
    }
}

impl Calendar {
    /// `None` if it isn't one.
    pub fn read(text: &str) -> Option<Self> {
        let text = text.trim_start_matches('\u{feff}');
        if !text.trim_start().get(..15)?.eq_ignore_ascii_case("BEGIN:VCALENDAR") {
            return None;
        }
        // long lines go on in the next one, after a space
        let mut lines: Vec<String> = Vec::new();
        for l in text.lines() {
            match (l.strip_prefix([' ', '\t']), lines.last_mut()) {
                (Some(more), Some(last)) => last.push_str(more),
                _ => lines.push(l.into()),
            }
        }
        let mut new = Self::default();
        let mut inside: Vec<String> = Vec::new();
        let mut entries: Vec<Entry> = Vec::new();
        let mut zone: Option<(String, Vec<Clock>)> = None;
        for e in lines.iter().filter_map(|l| Entry::read(l)) {
            let value = e.value.trim().to_ascii_uppercase();
            match e.name.as_str() {
                "BEGIN" => {
                    if matches!(value.as_str(), "VEVENT" | "STANDARD" | "DAYLIGHT") {
                        entries.clear();
                    }
                    if value == "VTIMEZONE" {
                        zone = Some((String::new(), Vec::new()));
                    }
                    inside.push(value);
                }
                "END" => {
                    inside.pop();
                    match value.as_str() {
                        "VEVENT" if new.events.len() < EVENTS => {
                            new.events.extend(Event::read(&entries));
                        }
                        "STANDARD" | "DAYLIGHT" => {
                            if let (Some((_, all)), Some(c)) = (&mut zone, Clock::read(&entries)) {
                                all.push(c);
                            }
                        }
                        "VTIMEZONE" => new.zones.extend(zone.take()),
                        _ => {}
                    }
                }
                _ => match inside.last().map(String::as_str) {
                    Some("VEVENT" | "STANDARD" | "DAYLIGHT") => entries.push(e),
                    Some("VTIMEZONE") if e.name == "TZID" => {
                        if let Some((name, _)) = &mut zone {
                            *name = e.value.trim().into();
                        }
                    }
                    Some("VCALENDAR") if e.name == "X-WR-CALNAME" => new.name = e.words(),
                    Some("VCALENDAR")
                        if matches!(e.name.as_str(), "X-APPLE-CALENDAR-COLOR" | "COLOR") =>
                    {
                        new.colour = hex(&e.value).or(new.colour);
                    }
                    _ => {}
                },
            }
        }
        Some(new)
    }

    /// How far a zone is from UTC when its walls say `wall`.
    fn offset(&self, zone: &Zone, wall: i64, local: Offset) -> i64 {
        let clocks = match zone {
            Zone::Utc => return 0,
            Zone::Local => return local(wall),
            Zone::Named(name) => self.zones.iter().find(|(n, _)| n == name).map(|(_, c)| c),
        };
        let Some(clocks) = clocks.filter(|c| !c.is_empty()) else { return local(wall) };
        let turned = |c: &Clock| match &c.rule {
            Some(r) => r.walls(c.from, wall - 800 * DAY, wall).last().copied(),
            None => (c.from <= wall).then_some(c.from),
        };
        let last = clocks.iter().filter_map(|c| Some((turned(c)?, c.offset))).max();
        last.map_or(clocks[0].offset, |(_, offset)| offset)
    }

    fn time(&self, wall: i64, s: &Stamp, local: Offset) -> Time {
        wall - self.offset(&s.zone, wall, local)
    }

    /// Whether a rule with an end in UTC still has the one at `wall`.
    fn goes_on(&self, r: &Rule, wall: i64, start: &Stamp, local: Offset) -> bool {
        let Some(u) = r.until.as_ref().filter(|u| u.zone == Zone::Utc) else { return true };
        // for whole days, midnight there only says which day
        let day = start.whole && u.wall % DAY == 0;
        u.wall >= if day { wall } else { self.time(wall, start, local) }
    }

    /// The meetings that are on at some time between those two, the first ones first.
    pub fn between(&self, from: Time, mut to: Time, local: Offset) -> Vec<Meeting> {
        let mut out = Vec::new();
        let sort = |out: &mut Vec<Meeting>| {
            out.sort_by(|a, b| (a.start, a.end, &a.title).cmp(&(b.start, b.end, &b.title)));
            out.truncate(FOUND);
        };
        // the wall is never further away than this
        let spare = DAY;
        let changed: Vec<&Event> = self.events.iter().filter(|e| e.instead.is_some()).collect();
        for e in self.events.iter().filter(|e| !e.cancelled) {
            if out.len() >= 2 * FOUND {
                // whatever starts after the last of these has no room anyway
                sort(&mut out);
                to = out[FOUND - 1].start + 1;
            }
            let start = e.start.wall;
            let (low, high) = (from - spare - e.long, to + spare);
            let of = |r: &Rule| {
                let mut all = r.walls(start, low, high);
                all.retain(|w| self.goes_on(r, *w, &e.start, local));
                all
            };
            let mut walls: Vec<i64> = e.rules.iter().flat_map(of).collect();
            walls.push(start);
            walls.extend(e.more.iter().map(|m| m.wall));
            walls.sort_unstable();
            walls.dedup();
            for wall in walls.into_iter().filter(|w| (low..=high).contains(w)) {
                let at = self.time(wall, &e.start, local);
                let same = |s: &Stamp| {
                    s.whole && s.wall == wall.div_euclid(DAY) * DAY
                        || self.time(s.wall, s, local) == at
                };
                let moved = |o: &&Event| o.id == e.id && o.instead.as_ref().is_some_and(&same);
                if e.not.iter().any(same)
                    || e.instead.is_none() && !e.id.is_empty() && changed.iter().any(moved)
                {
                    continue;
                }
                let end = if e.start.whole {
                    self.time(wall + e.long, &e.start, local)
                } else {
                    at + e.long
                };
                if end > from && at < to {
                    let turn = match &e.instead {
                        Some(s) => written(self.time(s.wall, s, local), s),
                        None if !e.rules.is_empty() || !e.more.is_empty() => {
                            written(at, &Stamp { wall, ..e.start.clone() })
                        }
                        None => String::new(),
                    };
                    out.push(Meeting {
                        id: e.id.clone(),
                        title: e.title.clone(),
                        place: e.place.clone(),
                        start: at,
                        end,
                        all_day: e.start.whole,
                        link: e.link.clone(),
                        turn,
                        about: e.about.clone(),
                    });
                }
            }
        }
        sort(&mut out);
        out
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }
}

impl Clock {
    fn read(entries: &[Entry]) -> Option<Self> {
        let get = |name: &str| entries.iter().find(|e| e.name == name);
        Some(Self {
            from: get("DTSTART")?.stamps().first()?.wall,
            rule: get("RRULE").and_then(|e| Rule::read(&e.value)),
            offset: offset(&get("TZOFFSETTO")?.value)?,
        })
    }
}

impl Event {
    fn read(entries: &[Entry]) -> Option<Self> {
        let get = |name: &str| entries.iter().find(|e| e.name == name);
        let words = |name: &str| get(name).map(Entry::words).unwrap_or_default();
        let start = get("DTSTART")?.stamps().into_iter().next()?;
        let long = match (get("DTEND"), get("DURATION")) {
            (Some(end), _) => {
                let end = end.stamps().into_iter().next()?;
                // between two zones this is a few hours off, which is only a flight
                end.wall - start.wall
            }
            (None, Some(d)) => duration(&d.value)?,
            (None, None) if start.whole => DAY,
            (None, None) => 0,
        };
        let link = [
            "X-MICROSOFT-SKYPETEAMSMEETINGURL",
            "X-GOOGLE-CONFERENCE",
            "CONFERENCE",
            "URL",
            "LOCATION",
            "DESCRIPTION",
        ];
        let link = link.iter().find_map(|n| room(&words(n)));
        let all = |name: &str| {
            let some = entries.iter().filter(|e| e.name == name);
            some.flat_map(Entry::stamps).collect::<Vec<_>>()
        };
        let title = words("SUMMARY");
        let (place, address) = where_it_is(&words("LOCATION"));
        // Apple has it in one of its own
        let known =
            |name: &str| At::parse(&get(name)?.value.trim_start_matches("geo:").replace(';', ","));
        let people = entries.iter().filter_map(Person::read).take(PEOPLE);
        let mut about = About {
            notes: plain(&words("DESCRIPTION")),
            address,
            at: known("GEO").or_else(|| known("X-APPLE-STRUCTURED-LOCATION")),
            people: Vec::new(),
        };
        for p in people {
            // whoever invites is often one of the guests as well
            match about.people.iter_mut().find(|o| o.name == p.name) {
                Some(o) => {
                    o.hosts |= p.hosts;
                    o.comes = if o.comes == Comes::Unsaid { p.comes } else { o.comes };
                }
                None => about.people.push(p),
            }
        }
        about.people.sort_by_key(|p| !p.hosts);
        Some(Self {
            id: words("UID"),
            title: if title.is_empty() { "Busy".into() } else { title },
            place,
            link,
            about: Arc::new(about),
            long: long.clamp(0, 400 * DAY),
            rules: entries
                .iter()
                .filter(|e| e.name == "RRULE")
                .filter_map(|e| Rule::read(&e.value))
                .collect(),
            more: all("RDATE"),
            not: all("EXDATE"),
            instead: all("RECURRENCE-ID").into_iter().next(),
            cancelled: words("STATUS").eq_ignore_ascii_case("CANCELLED"),
            start,
        })
    }
}

impl Person {
    fn read(e: &Entry) -> Option<Self> {
        let hosts = match e.name.as_str() {
            "ORGANIZER" => true,
            "ATTENDEE" => false,
            _ => return None,
        };
        // rooms and projectors are invited as well
        if e.of("CUTYPE").is_some_and(|c| !c.eq_ignore_ascii_case("INDIVIDUAL")) {
            return None;
        }
        let mail = e.value.trim();
        let mail = mail.split_once(':').map_or(mail, |(_, m)| m);
        let name = e.of("CN").map(str::trim).filter(|n| !n.is_empty()).unwrap_or(mail);
        let comes = match e.of("PARTSTAT").unwrap_or_default().to_ascii_uppercase().as_str() {
            "ACCEPTED" => Comes::Yes,
            "TENTATIVE" => Comes::Maybe,
            "DECLINED" => Comes::No,
            _ => Comes::Unsaid,
        };
        (!name.is_empty()).then(|| Self { name: name.into(), comes, hosts })
    }
}

/// `#FF2968`, or the same with how see-through it is.
fn hex(text: &str) -> Option<[u8; 3]> {
    let text = text.trim().strip_prefix('#')?;
    if !text.is_ascii() || !matches!(text.len(), 6 | 8) {
        return None;
    }
    let one = |i: usize| u8::from_str_radix(&text[i..i + 2], 16).ok();
    Some([one(0)?, one(2)?, one(4)?])
}

/// The place in a few words, and all of it the way a map wants it. A link is neither.
pub(crate) fn where_it_is(text: &str) -> (String, String) {
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty() && room(l).is_none());
    let address = lines.collect::<Vec<_>>().join(", ");
    let place = text.lines().next().unwrap_or_default().to_owned();
    let real = |p: String| if p.starts_with("https://") { String::new() } else { p };
    (real(place), real(address))
}

/// Notes without what's only there for a browser, as Google and Outlook write them.
pub(crate) fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let tag = rest[1..].trim_start_matches('/');
        let end = rest.find('>').filter(|_| tag.starts_with(|c: char| c.is_ascii_alphabetic()));
        // `<https://…>` is a link, and `a < b` is nothing at all
        let Some(end) = end.filter(|_| !tag.starts_with("http") && !tag.starts_with("mailto"))
        else {
            out.push('<');
            rest = &rest[1..];
            continue;
        };
        let name = tag.split(|c: char| !c.is_ascii_alphanumeric()).next().unwrap_or_default();
        if matches!(name.to_ascii_lowercase().as_str(), "br" | "p" | "div" | "li" | "tr" | "ul") {
            out.push('\n');
        }
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    let signs = [("&nbsp;", " "), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'")];
    let signs = signs.into_iter().chain([("\u{a0}", " "), ("&amp;", "&")]);
    let out = signs.fold(out, |out, (from, to)| out.replace(from, to));
    // no lines made of dashes, and never two empty ones
    let mut lines: Vec<&str> = Vec::new();
    for l in out.lines().map(str::trim) {
        let ruled = l.len() > 3 && l.chars().all(|c| "_-=~*:.".contains(c));
        if !ruled && !(l.is_empty() && lines.last().is_none_or(|l| l.is_empty())) {
            lines.push(l);
        }
    }
    lines.join("\n").trim_end().chars().take(NOTES).collect()
}

/// The address of a calendar the way it's asked for, or `None` if that's none.
pub fn address(text: &str) -> Option<String> {
    let text = text.trim();
    let rest = ["https://", "webcal://", "webcals://"].iter().find_map(|s| {
        text.get(..s.len()).filter(|t| t.eq_ignore_ascii_case(s)).map(|_| &text[s.len()..])
    })?;
    let host = rest.split(['/', '?', '#']).next()?;
    let fine = host.contains('.')
        && !text.contains(|c: char| c.is_whitespace() || c.is_control())
        && !host.contains('@')
        && text.len() < 2000;
    fine.then(|| format!("https://{rest}"))
}

/// `20260105T090000Z`, or only the day.
fn written(at: Time, s: &Stamp) -> String {
    let (day, rest) = match s.whole {
        true => (s.wall.div_euclid(DAY), 0),
        false => (at.div_euclid(DAY), at.rem_euclid(DAY)),
    };
    let (y, m, d) = date(day);
    let time = format!("T{:02}{:02}{:02}Z", rest / 3600, rest / 60 % 60, rest % 60);
    format!("{y:04}{m:02}{d:02}{}", if s.whole { "" } else { &time })
}

/// What Google calls something on its own pages.
fn google_id(m: &Meeting) -> String {
    let id = match m.id.strip_suffix("@google.com") {
        Some(id) => id.to_owned(),
        // it came from somewhere else
        None => {
            const SIGNS: &[u8; 32] = b"0123456789abcdefghijklmnopqrstuv";
            let bits: Vec<u8> =
                m.id.bytes().flat_map(|b| (0..8).rev().map(move |i| b >> i & 1)).collect();
            let sign = |five: &[u8]| {
                let n = five.iter().fold(0, |n, b| n << 1 | b) << (5 - five.len());
                SIGNS[n as usize] as char
            };
            format!("_{}", bits.chunks(5).map(sign).collect::<String>())
        }
    };
    if m.turn.is_empty() { id } else { format!("{id}_{}", m.turn) }
}

/// What Google calls the calendar at `address`, if it's one of those.
pub fn whose(address: &str) -> Option<String> {
    let (host, path) = address.strip_prefix("https://")?.split_once('/')?;
    if !matches!(host.to_ascii_lowercase().as_str(), "calendar.google.com" | "www.google.com") {
        return None;
    }
    let whose = path.strip_prefix("calendar/ical/")?.split('/').next()?;
    Some(whose.replace("%40", "@").replace("%23", "#"))
}

/// Where something in the calendar at `address` can be changed, which is on `day`. Never
/// has the secret part of that address in it.
pub fn changes(address: &str, m: &Meeting, day: i64) -> Option<String> {
    let (host, _) = address.strip_prefix("https://")?.split_once('/')?;
    let (y, mo, d) = date(day);
    match host.to_ascii_lowercase().as_str() {
        "calendar.google.com" | "www.google.com" => {
            let whose = whose(address)?;
            // holidays and the like belong to Google
            if whose.contains("@group.v.") || m.id.is_empty() {
                return None;
            }
            let short =
                whose.replace("@group.calendar.google.com", "@g").replace("@gmail.com", "@m");
            let id = base64(format!("{} {short}", google_id(m)).as_bytes());
            Some(format!("https://calendar.google.com/calendar/event?eid={id}"))
        }
        // its links don't say which one it is, so this is the day
        "outlook.live.com" => {
            Some(format!("https://outlook.live.com/calendar/0/view/day/{y}/{mo}/{d}"))
        }
        "outlook.office.com" | "outlook.office365.com" => {
            Some(format!("https://outlook.office.com/calendar/view/day/{y}/{mo}/{d}"))
        }
        _ => None,
    }
}

/// `now`, `in 5 min`, `in 2 h`, or nothing if that's far away.
pub fn until(seconds: i64) -> Option<String> {
    // it's still in 1 minute until it starts
    match (seconds + 59).div_euclid(60) {
        ..=0 => Some("now".into()),
        m @ 1..60 => Some(format!("in {m} min")),
        m @ 60..720 => Some(match (m / 60, m % 60) {
            (h, 0) => format!("in {h} h"),
            (h, m) => format!("in {h} h {m} min"),
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CET: &str = "BEGIN:VTIMEZONE\r\nTZID:Europe/Berlin\r\nBEGIN:DAYLIGHT\r\n\
        TZOFFSETFROM:+0100\r\nTZOFFSETTO:+0200\r\nDTSTART:19700329T020000\r\n\
        RRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU\r\nEND:DAYLIGHT\r\nBEGIN:STANDARD\r\n\
        TZOFFSETFROM:+0200\r\nTZOFFSETTO:+0100\r\nDTSTART:19701025T030000\r\n\
        RRULE:FREQ=YEARLY;BYMONTH=10;BYDAY=-1SU\r\nEND:STANDARD\r\nEND:VTIMEZONE\r\n";

    fn at(text: &str) -> i64 {
        Stamp::read(text, &Zone::Utc).unwrap().wall
    }

    fn calendar(events: &[&str]) -> Calendar {
        let all: String =
            events.iter().map(|e| format!("BEGIN:VEVENT\r\n{e}\r\nEND:VEVENT\r\n")).collect();
        let text = format!(
            "BEGIN:VCALENDAR\r\nX-WR-CALNAME:Work\\, mostly\r\n{CET}{all}END:VCALENDAR\r\n"
        );
        Calendar::read(&text).unwrap()
    }

    /// When all of them start, as UTC has it.
    fn starts(c: &Calendar, from: &str, to: &str) -> Vec<String> {
        let some = c.between(at(from), at(to), &|_| 3600);
        some.iter()
            .map(|m| {
                let ((_, month, day), time) =
                    (date(m.start.div_euclid(DAY)), m.start.rem_euclid(DAY));
                format!("{month:02}{day:02} {:02}{:02}", time / 3600, time / 60 % 60)
            })
            .collect()
    }

    fn rule(start: &str, rule: &str, from: &str, to: &str) -> Vec<String> {
        starts(&calendar(&[&format!("DTSTART:{start}Z\r\nRRULE:{rule}")]), from, to)
    }

    #[test]
    fn dates_go_both_ways() {
        assert_eq!((days(1970, 1, 1), days(2000, 3, 1), days(2026, 12, 25)), (0, 11_017, 20_812));
        for d in (-200_000..200_000).step_by(37) {
            let (y, m, of) = date(d);
            assert_eq!(days(y, m, of), d);
        }
        // a Friday
        assert_eq!(weekday(days(2026, 12, 25)), 4);
    }

    #[test]
    fn reads_a_plain_one() {
        let c = calendar(&["UID:1\r\nSUMMARY:Lunch\\, with\r\n  Sam\r\nLOCATION:Café\r\n\
                            DTSTART:20261225T120000Z\r\nDTEND:20261225T130000Z"]);
        assert_eq!(c.name, "Work, mostly");
        let all = c.between(at("20261225T000000"), at("20261226T000000"), &|_| 0);
        let m = &all[0];
        assert_eq!((m.title.as_str(), m.place.as_str()), ("Lunch, with Sam", "Café"));
        assert_eq!((m.end - m.start, m.all_day, m.link.clone()), (3600, false, None));
        // one that's on right now is there, one that's over isn't
        assert_eq!(c.between(at("20261225T123000"), at("20261225T124000"), &|_| 0).len(), 1);
        assert_eq!(c.between(at("20261225T130000"), at("20261225T140000"), &|_| 0).len(), 0);
        assert!(Calendar::read("<html>").is_none() && Calendar::read("").is_none());
    }

    #[test]
    fn knows_all_about_it() {
        let c = Calendar::read(
            "BEGIN:VCALENDAR\r\nX-APPLE-CALENDAR-COLOR:#FF2968FF\r\nBEGIN:VEVENT\r\n\
             DTSTART:20261225T120000Z\r\nLOCATION:Harbour Hotel\\nQuay 1\\, Porto\r\n\
             GEO:41.14;-8.61\r\n\
             DESCRIPTION:<p>Bring <b>shoes</b> &amp\\; a coat</p><br>\\n\\n\\n____\\nMap: <https://a.example>\r\n\
             ATTENDEE;CN=Nora;PARTSTAT=ACCEPTED:mailto:nora@example.com\r\n\
             ATTENDEE;PARTSTAT=DECLINED:mailto:sam@example.com\r\n\
             ATTENDEE;CUTYPE=ROOM;CN=Big room:mailto:room@example.com\r\n\
             ORGANIZER;CN=\"Nora\":mailto:nora@example.com\r\n\
             END:VEVENT\r\nEND:VCALENDAR",
        )
        .unwrap();
        assert_eq!(c.colour, Some([255, 41, 104]));
        let m = &c.between(at("20261225T000000"), at("20261226T000000"), &|_| 0)[0];
        assert_eq!(m.place, "Harbour Hotel");
        assert_eq!(m.about.address, "Harbour Hotel, Quay 1, Porto");
        assert_eq!(m.about.at, At::new(41.14, -8.61));
        assert_eq!(m.about.notes, "Bring shoes & a coat\n\nMap: <https://a.example>");
        let people: Vec<_> =
            m.about.people.iter().map(|p| (p.name.as_str(), p.comes, p.hosts)).collect();
        assert_eq!(people, [("Nora", Comes::Yes, true), ("sam@example.com", Comes::No, false)]);
        // Apple's own, and a place that's a call
        let c = calendar(&[
            "DTSTART:20260105T090000Z\r\nX-APPLE-STRUCTURED-LOCATION;VALUE=URI;X-TITLE=\"A: b\":geo:48.1,11.5",
            "DTSTART:20260105T100000Z\r\nLOCATION:https://meet.google.com/abc-defg-hij",
        ]);
        let all = c.between(at("20260105T000000"), at("20260106T000000"), &|_| 0);
        assert_eq!((all[0].about.at, all[1].about.address.as_str()), (At::new(48.1, 11.5), ""));
        for odd in ["<", "a < b", "<<b", "</", "<p", "é<é>é"] {
            let _ = plain(odd);
        }
        assert_eq!(plain("1 < 2 > 0"), "1 < 2 > 0");
    }

    #[test]
    fn knows_summer_from_winter() {
        let c = calendar(&["UID:1\r\nDTSTART;TZID=Europe/Berlin:20260105T090000\r\n\
                            DURATION:PT30M\r\nRRULE:FREQ=WEEKLY"]);
        let all = starts(&c, "20260320T000000", "20260407T000000");
        assert_eq!(all, ["0323 0800", "0330 0700", "0406 0700"]);
        assert_eq!(starts(&c, "20261020T000000", "20261103T000000"), ["1026 0800", "1102 0800"]);
        // a zone nobody explained is taken for the one here
        let c = calendar(&["DTSTART;TZID=\"Some: where\":20260105T090000"]);
        assert_eq!(starts(&c, "20260105T000000", "20260106T000000"), ["0105 0800"]);
    }

    #[test]
    fn comes_again_the_way_it_says() {
        let of = |r: &str| rule("20260105T080000", r, "20260101T000000", "20260401T000000");
        assert_eq!(of("FREQ=DAILY;COUNT=3"), ["0105 0800", "0106 0800", "0107 0800"]);
        assert_eq!(of("FREQ=DAILY;INTERVAL=10;UNTIL=20260125T080000Z").len(), 3);
        assert_eq!(
            of("FREQ=WEEKLY;INTERVAL=2;BYDAY=MO,WE;COUNT=4"),
            ["0105 0800", "0107 0800", "0119 0800", "0121 0800"]
        );
        assert_eq!(
            of("FREQ=MONTHLY;BYDAY=2TU"),
            ["0105 0800", "0113 0800", "0210 0800", "0310 0800"]
        );
        assert_eq!(
            of("FREQ=MONTHLY;BYMONTHDAY=-1"),
            ["0105 0800", "0131 0800", "0228 0800", "0331 0800"]
        );
        // the last workday of the month
        let last = of("FREQ=MONTHLY;BYDAY=MO,TU,WE,TH,FR;BYSETPOS=-1");
        assert_eq!(last, ["0105 0800", "0130 0800", "0227 0800", "0331 0800"]);
        let day = rule("20200229T080000", "FREQ=YEARLY", "20230101T000000", "20290101T000000");
        assert_eq!(day, ["0229 0800", "0229 0800"][..2]);
        // for years, and still quick
        let old = rule("19900101T080000", "FREQ=DAILY", "20260301T000000", "20260303T000000");
        assert_eq!(old, ["0301 0800", "0302 0800"]);
        let counted = |many: &str| {
            let r = format!("FREQ=DAILY;COUNT={many}");
            rule("20140101T080000", &r, "20260301T000000", "20260303T000000")
        };
        assert_eq!(counted("5000"), ["0301 0800", "0302 0800"]);
        assert_eq!(counted("4443"), ["0301 0800"]);
        let never = rule(
            "20200101T080000",
            "FREQ=MONTHLY;BYMONTHDAY=31;BYMONTH=2",
            "20260101T000000",
            "20270101T000000",
        );
        assert!(never.is_empty());
        assert_eq!(
            rule("20260105T080000", "FREQ=SECONDLY", "20260101T000000", "20270101T000000").len(),
            1
        );
    }

    #[test]
    fn ends_on_the_last_day() {
        let of = |start: &str, until: &str, here: i64| {
            let c = calendar(&[&format!("DTSTART{start}\r\nRRULE:FREQ=DAILY;UNTIL={until}")]);
            let all = c.between(at("20260101T000000"), at("20260201T000000"), &|_| here * 3600);
            let day = |m: &Meeting| date((m.start + here * 3600).div_euclid(DAY)).2;
            (day(&all[0]), day(all.last().unwrap()))
        };
        let berlin = ";TZID=Europe/Berlin:20260105T090000";
        assert_eq!(of(berlin, "20260109T225959Z", 1), (5, 9));
        // its own zone counts, and not where someone is
        assert_eq!(of(berlin, "20260109T225959Z", -5), (5, 9));
        assert_eq!(of(berlin, "20260109T080000Z", 1), (5, 9));
        assert_eq!(of(berlin, "20260109T075959Z", 1), (5, 8));
        let here = ";TZID=Here:20260105T090000";
        assert_eq!(of(here, "20260110T045959Z", -5), (5, 9));
        assert_eq!(of(here, "20260109T105959Z", 13), (5, 9));
        assert_eq!(of(":20260105T233000", "20260109T103000Z", 13), (5, 9));
        // whole days, however their end is written
        for until in ["20260109", "20260109T000000Z", "20260109T050000Z"] {
            assert_eq!(of(";VALUE=DATE:20260105", until, -5), (5, 9), "{until}");
        }
    }

    #[test]
    fn some_are_moved_or_left_out() {
        let c = calendar(&[
            "UID:1\r\nSUMMARY:Daily\r\nDTSTART;TZID=Europe/Berlin:20260105T090000\r\n\
             RRULE:FREQ=DAILY;COUNT=5\r\nEXDATE;TZID=Europe/Berlin:20260106T090000",
            "UID:1\r\nSUMMARY:Later\r\nRECURRENCE-ID;TZID=Europe/Berlin:20260107T090000\r\n\
             DTSTART;TZID=Europe/Berlin:20260107T150000",
            "UID:1\r\nRECURRENCE-ID:20260108T080000Z\r\nDTSTART:20260108T080000Z\r\nSTATUS:CANCELLED",
        ]);
        let all = starts(&c, "20260101T000000", "20260201T000000");
        assert_eq!(all, ["0105 0800", "0107 1400", "0109 0800"]);
    }

    #[test]
    fn too_many_are_cut_off_at_the_end() {
        let event = |i: usize| {
            format!("SUMMARY:{:04}\r\nDTSTART:20260105T120000Z\r\nRRULE:FREQ=DAILY", (i * 7) % 1000)
        };
        let events: Vec<_> = (0..1000).map(event).collect();
        let c = calendar(&events.iter().map(String::as_str).collect::<Vec<_>>());
        let all = c.between(at("20260105T000000"), at("20270105T000000"), &|_| 0);
        assert_eq!(all.len(), FOUND);
        for (i, m) in all.iter().enumerate() {
            let day = (i / 1000) as i64 * DAY;
            assert_eq!(
                (m.start, &m.title),
                (at("20260105T120000") + day, &format!("{:04}", i % 1000))
            );
        }
    }

    #[test]
    fn whole_days_are_those_of_here() {
        let c = calendar(&["UID:1\r\nDTSTART;VALUE=DATE:20260105\r\nDTEND;VALUE=DATE:20260107"]);
        let all = c.between(at("20260105T120000"), at("20260105T130000"), &|_| 3600);
        assert!(all[0].all_day);
        assert_eq!((all[0].start, all[0].end), (at("20260104T230000"), at("20260106T230000")));
    }

    #[test]
    fn finds_the_door() {
        let teams = "https://teams.microsoft.com/l/meetup-join/19%3ameeting_x/0?context=%7b%7d";
        assert_eq!(room(&format!("Join: <{teams}>\nBye")).as_deref(), Some(teams));
        let zoom = "https://us02web.zoom.us/j/123?pwd=abc";
        assert_eq!(room(&format!("see https://example.com, {zoom}.")).as_deref(), Some(zoom));
        for no in [
            "https://zoom.us.example.com/j/1",
            "https://evil.com/https://zoom.us/j/1x".trim_end_matches("https://zoom.us/j/1x"),
            "http://zoom.us/j/1",
            "https://me@zoom.us/j/1",
            "https://meet.google.com",
            "https://zoom.us/pricing",
        ] {
            assert_eq!(room(no), None, "{no}");
        }
        let c = calendar(&[
            "DTSTART:20260105T090000Z\r\nLOCATION:https://meet.google.com/abc-defg-hij",
        ]);
        let m = &c.between(at("20260105T000000"), at("20260106T000000"), &|_| 0)[0];
        assert_eq!((m.place.as_str(), m.title.as_str()), ("", "Busy"));
        assert_eq!(room_name(m.link.as_deref().unwrap()), "Meet");
    }

    #[test]
    fn addresses_are_always_private() {
        let fine = "https://calendar.example.com/private-1/basic.ics";
        assert_eq!(address(&format!(" {fine}\n")).as_deref(), Some(fine));
        assert_eq!(address("webcal://a.example/b").as_deref(), Some("https://a.example/b"));
        for no in [
            "http://a.example/b",
            "file:///c",
            "https://a b.example",
            "https://x@a.example/",
            "hello",
            "",
        ] {
            assert_eq!(address(no), None, "{no}");
        }
    }

    #[test]
    fn counts_down() {
        let words = [-5, 0, 1, 60, 61, 3600, 5400, 90_000].map(until);
        let words = words.map(|w| w.unwrap_or_default());
        assert_eq!(
            words,
            ["now", "now", "in 1 min", "in 1 min", "in 2 min", "in 1 h", "in 1 h 30 min", ""]
        );
    }

    #[test]
    fn a_broken_one_does_no_harm() {
        let whole = calendar(&[
            "UID:1\r\nDTSTART:20260105T090000Z\r\nRRULE:FREQ=WEEKLY;BYDAY=XX,-9MO,É\r\nDURATION:PX",
        ]);
        assert!(whole.is_empty());
        for bad in [
            "DTSTART:2026",
            "DTSTART:20261399",
            "DTSTART:é0261225T1",
            "DTSTART;TZID=:20260105T0900",
            "RRULE:=;=",
            "X",
        ] {
            let c = calendar(&[bad]);
            let _ = c.between(0, at("20300101T000000"), &|_| 0);
        }
    }

    #[test]
    fn leads_to_where_it_can_be_changed() {
        let c = calendar(&[
            "UID:abc123@google.com\r\nDTSTART:20260105T090000Z",
            "UID:week@google.com\r\nDTSTART;TZID=Europe/Berlin:20260106T090000\r\nRRULE:FREQ=DAILY;COUNT=2",
            "UID:week@google.com\r\nRECURRENCE-ID;TZID=Europe/Berlin:20260107T090000\r\n\
             DTSTART;TZID=Europe/Berlin:20260107T150000",
            "UID:days@google.com\r\nDTSTART;VALUE=DATE:20260109\r\nRRULE:FREQ=DAILY;COUNT=1",
            "UID:3ad5f1f5-7ddf-4ce8-ba70-a71ed8e11c3b\r\nDTSTART:20260110T090000Z",
        ]);
        let from = days(2026, 1, 1) * DAY;
        let all = c.between(from, from + 20 * DAY, &|_| 0);
        let ids: Vec<_> = all.iter().map(google_id).collect();
        // the last one as Google has it in a calendar of its own
        assert_eq!(
            ids,
            [
                "abc123",
                "week_20260106T080000Z",
                "week_20260107T080000Z",
                "days_20260109",
                "_6dgm8db665j3ab9nchi6cb9kcdijgbb2c4rj0bb16somap1ockoj2opjc8"
            ]
        );
        let day = days(2026, 1, 5);
        let at = |address: &str| changes(address, &all[0], day);
        let google = "https://calendar.google.com/calendar/ical/me%40gmail.com/private-1/basic.ics";
        let wanted = base64(b"abc123 me@m");
        let link = format!("https://calendar.google.com/calendar/event?eid={wanted}");
        assert_eq!(at(google), Some(link));
        let holidays = "https://calendar.google.com/calendar/ical/en%23h%40group.v.calendar.google.com/public/basic.ics";
        assert_eq!(at(holidays), None);
        assert_eq!(
            at("https://outlook.live.com/owa/calendar/secret/calendar.ics").unwrap(),
            "https://outlook.live.com/calendar/0/view/day/2026/1/5"
        );
        assert!(
            !at("https://outlook.office365.com/owa/calendar/secret/a.ics")
                .unwrap()
                .contains("secret")
        );
        assert_eq!(at("https://example.com/a.ics"), None);
    }
}
