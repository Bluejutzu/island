//! The pages of the calendar: which days are in sight, where everything goes between
//! them, when there's time, and what someone typed in there on their own.
//!
//! Times are what the clock on the wall shows, in seconds since 1970 there.

use crate::calendar::{Calendar, date, days, weekday};
use crate::places::{Agenda, Area, Sight};
use crate::remind::{Every, Plan};

const HOUR: i64 = 3600;
const DAY: i64 = 86_400;
/// What's shorter than that is drawn as if it was this long, so its name fits.
const SHORT: i64 = 30 * 60;
/// The colours calendars get that don't have one, one after the other.
pub const SHADES: [[u8; 3]; 8] = [
    [92, 180, 255],
    [255, 138, 101],
    [126, 211, 129],
    [186, 148, 255],
    [255, 193, 79],
    [77, 208, 200],
    [255, 128, 171],
    [176, 190, 197],
];
/// Time that's worth starting something in.
pub const GAP: i64 = 25 * 60;

/// From when to when something is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    pub start: i64,
    pub end: i64,
    /// It's about days and not hours.
    pub whole: bool,
}

impl Span {
    /// Whether some of it is on that day.
    pub fn on(self, day: i64) -> bool {
        let (from, to) = (day * DAY, (day + 1) * DAY);
        self.start < to && (self.end > from || self.start >= from)
    }

    /// Its first and last day.
    pub fn days(self) -> (i64, i64) {
        let first = self.start.div_euclid(DAY);
        (first, (self.end - 1).div_euclid(DAY).max(first))
    }

    /// It's above the hours, as it goes on for more than one day.
    pub fn is_long(self) -> bool {
        self.whole || self.end - self.start >= DAY
    }
}

/// The first day in sight, and how many there are. `first` is the one a week starts on,
/// Monday being 0.
pub fn sight(sight: Sight, day: i64, first: i64) -> (i64, usize) {
    let week = |d: i64| d - (weekday(d) - first).rem_euclid(7);
    match sight {
        Sight::Day | Sight::Map => (day, 1),
        Sight::Week => (week(day), 7),
        Sight::Month => {
            let (y, m, _) = date(day);
            let (from, next) = (days(y, m, 1), days(y, m, 1) + 31);
            let (y, m, _) = date(next);
            let last = days(y, m, 1) - 1;
            let from = week(from);
            (from, ((last - from) / 7 + 1) as usize * 7)
        }
    }
}

/// The day someone gets to with the arrows.
pub fn turned(sight: Sight, day: i64, on: bool) -> i64 {
    let by = if on { 1 } else { -1 };
    match sight {
        Sight::Day | Sight::Map => day + by,
        Sight::Week => day + 7 * by,
        Sight::Month => {
            let (y, m, d) = date(day);
            let at = y * 12 + m - 1 + by;
            let (y, m) = (at.div_euclid(12), at.rem_euclid(12) + 1);
            let next = if m == 12 { days(y + 1, 1, 1) } else { days(y, m + 1, 1) };
            days(y, m, d.min(next - days(y, m, 1)))
        }
    }
}

/// Which column each of them is in, and of how many, so that none is on another.
/// They have to be sorted by when they start.
fn columns(all: &[(i64, i64)]) -> Vec<(usize, usize)> {
    let mut out = vec![(0, 1); all.len()];
    let mut ends: Vec<i64> = Vec::new();
    let mut from = 0;
    for (i, (start, end)) in all.iter().enumerate() {
        if ends.iter().all(|e| e <= start) {
            // nothing goes on, so the ones before are done
            let many = ends.len().max(1);
            out[from..i].iter_mut().for_each(|o| o.1 = many);
            (from, ends) = (i, Vec::new());
        }
        let free = ends.iter().position(|e| e <= start).unwrap_or(ends.len());
        if free == ends.len() {
            ends.push(*end);
        } else {
            ends[free] = *end;
        }
        out[i].0 = free;
    }
    let many = ends.len().max(1);
    out[from..].iter_mut().for_each(|o| o.1 = many);
    out
}

/// Something drawn on the page of a day, a week or a month: the how manieth it is, and
/// where. It can go on before and after what's in sight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub i: usize,
    pub area: Area,
    pub from_before: bool,
    pub goes_on: bool,
}

/// How many lines the longer ones take, up to as many as there's room for.
pub fn lines(all: &[Span], from: i64, count: usize) -> usize {
    rows(all, from, count).iter().map(|(_, row)| row + 1).max().unwrap_or(0).min(Agenda::LONG)
}

/// Those above the hours, and which line each is in.
fn rows(all: &[Span], from: i64, count: usize) -> Vec<(usize, usize)> {
    let to = from + count as i64;
    let mut ends: Vec<i64> = Vec::new();
    let mut out = Vec::new();
    for (i, s) in all.iter().enumerate().filter(|(_, s)| s.is_long()) {
        let (first, last) = s.days();
        if last < from || first >= to {
            continue;
        }
        let row = ends.iter().position(|e| *e < first).unwrap_or(ends.len());
        if row == ends.len() {
            ends.push(last);
        } else {
            ends[row] = last;
        }
        out.push((i, row));
    }
    out
}

/// Everything between the hours of some days and above them. `top` is the first hour in
/// sight, and `long` how many lines there are above.
pub fn week(all: &[Span], from: i64, count: usize, top: f32, long: usize) -> Vec<Block> {
    let hours = Agenda::hours(long);
    let wide = (hours.right - hours.left) / count as f32;
    let left = |d: i64| hours.left + wide * (d - from) as f32;
    let mut out = Vec::new();
    for (i, row) in rows(all, from, count).into_iter().filter(|(_, row)| *row < long) {
        let (first, last) = all[i].days();
        let (first, last) = (first.max(from), last.min(from + count as i64 - 1));
        let y = Agenda::HEADS + Agenda::BAR * row as f32;
        out.push(Block {
            i,
            area: Area::new(left(first) + 1.0, y, left(last + 1) - 2.0, y + Agenda::BAR - 2.0),
            from_before: all[i].days().0 < first,
            goes_on: all[i].days().1 > last,
        });
    }
    for day in from..from + count as i64 {
        let on = |s: &Span| !s.is_long() && s.on(day);
        let mut here: Vec<_> = all.iter().enumerate().filter(|(_, s)| on(s)).collect();
        here.sort_by_key(|(_, s)| (s.start, -s.end));
        let within = |s: &Span| {
            let start = (s.start - day * DAY).max(0);
            (start, (s.end - day * DAY).min(DAY).max(start + SHORT))
        };
        let spans: Vec<_> = here.iter().map(|(_, s)| within(s)).collect();
        for (((i, s), (start, end)), (column, of)) in here.iter().zip(&spans).zip(columns(&spans)) {
            let y = |t: i64| hours.top + (t as f32 / HOUR as f32 - top) * Agenda::HOUR;
            let (a, b) = (y(*start), y(*end));
            if b <= hours.top + 3.0 || a >= hours.bottom - 3.0 {
                continue;
            }
            let each = (wide - 3.0) / of as f32;
            let x = left(day) + 1.0 + each * column as f32;
            out.push(Block {
                i: *i,
                area: Area::new(x, a.max(hours.top), x + each - 1.0, (b - 1.5).min(hours.bottom)),
                from_before: s.start < day * DAY || a < hours.top,
                goes_on: b > hours.bottom,
            });
        }
    }
    out
}

/// The first hour someone wants to see: a little before now, or what's first that day.
pub fn first_hour(all: &[Span], from: i64, count: usize, now: i64, long: usize) -> f32 {
    let today = now.div_euclid(DAY);
    let there = (from..from + count as i64).contains(&today);
    let days = from..from + count as i64;
    let starts = days.flat_map(|d| {
        let on = move |s: &&Span| !s.is_long() && s.start.div_euclid(DAY) == d;
        all.iter().filter(on).map(|s| s.start.rem_euclid(DAY))
    });
    let first = starts.min().unwrap_or(9 * HOUR);
    let at = if there { now.rem_euclid(DAY) - HOUR } else { first };
    let at = if there && count > 1 { at.min(first) } else { at };
    // half an hour above it
    ((at - HOUR / 2).div_euclid(HOUR) as f32).clamp(0.0, last_hour(long))
}

/// And the last one that can be at the top.
pub fn last_hour(long: usize) -> f32 {
    let a = Agenda::hours(long);
    24.0 - (a.bottom - a.top) / Agenda::HOUR
}

/// What's on a day of the month: what fits into it, and how much more there is.
pub fn month(all: &[Span], day: i64, fits: usize) -> (Vec<usize>, usize) {
    let mut here: Vec<_> = all.iter().enumerate().filter(|(_, s)| s.on(day)).collect();
    here.sort_by_key(|(_, s)| (!s.is_long(), s.start));
    let fits = if here.len() > fits { fits.saturating_sub(1) } else { fits };
    (here.iter().take(fits).map(|(i, _)| *i).collect(), here.len().saturating_sub(fits))
}

/// Whether there's time right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Time {
    /// Nothing more today.
    Free,
    FreeUntil(i64),
    BusyUntil(i64),
}

/// What's about whole days doesn't take any time.
pub fn time(all: &[Span], now: i64) -> Time {
    let mut some: Vec<_> = all.iter().filter(|s| !s.is_long() && s.end > now).collect();
    some.sort_by_key(|s| s.start);
    let mut until = now;
    for s in &some {
        if s.start <= until && s.end > until {
            until = s.end;
        }
    }
    if until > now {
        return Time::BusyUntil(until);
    }
    let end = (now.div_euclid(DAY) + 1) * DAY;
    match some.iter().map(|s| s.start).find(|s| *s > now && *s < end) {
        Some(next) => Time::FreeUntil(next),
        None => Time::Free,
    }
}

/// Those that are on at the same time as another one.
pub fn clashes(all: &[Span]) -> Vec<bool> {
    let hits =
        |a: &Span, b: &Span| !a.is_long() && !b.is_long() && a.start < b.end && b.start < a.end;
    let other = |i: usize| all.iter().enumerate().any(|(j, b)| i != j && hits(&all[i], b));
    (0..all.len()).map(other).collect()
}

/// What someone typed on their own, written the way calendars are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Own(Vec<(String, String)>);

impl Own {
    /// More than anyone types.
    const MOST: usize = 2_000;

    pub fn parse(text: &str) -> Self {
        let mut all = Vec::new();
        for part in text.split("BEGIN:VEVENT\n").skip(1) {
            let Some((lines, _)) = part.split_once("END:VEVENT") else { continue };
            let id = lines.lines().find_map(|l| l.strip_prefix("UID:")).unwrap_or_default();
            all.push((id.to_owned(), lines.to_owned()));
        }
        Self(all)
    }

    /// Nothing if there is none.
    pub fn write(&self) -> String {
        if self.0.is_empty() {
            return String::new();
        }
        let one = |(_, lines): &(String, String)| format!("BEGIN:VEVENT\n{lines}END:VEVENT\n");
        let all: String = self.0.iter().map(one).collect();
        format!("BEGIN:VCALENDAR\n{all}END:VCALENDAR\n")
    }

    pub fn calendar(&self) -> Calendar {
        Calendar::read(&self.write()).unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn add(&mut self, id: &str, p: &Plan) -> bool {
        if self.0.len() >= Self::MOST {
            return false;
        }
        let mut lines = format!("UID:{id}\nSUMMARY:{}\n", written(&p.what));
        if !p.place.is_empty() {
            lines += &format!("LOCATION:{}\n", written(&p.place));
        }
        if p.whole {
            let day = |t: i64| stamp(t)[..8].to_owned();
            lines += &format!("DTSTART;VALUE=DATE:{}\n", day(p.start));
            lines += &format!("DTEND;VALUE=DATE:{}\n", day(p.start + p.long));
        } else {
            lines += &format!("DTSTART:{}\nDTEND:{}\n", stamp(p.start), stamp(p.start + p.long));
        }
        lines += match p.every {
            Some(Every::Day) => "RRULE:FREQ=DAILY\n",
            Some(Every::Workday) => "RRULE:FREQ=WEEKLY;BYDAY=MO,TU,WE,TH,FR\n",
            Some(Every::Week) => "RRULE:FREQ=WEEKLY\n",
            None => "",
        };
        self.0.push((id.into(), lines));
        true
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.0.len();
        self.0.retain(|(i, _)| i != id);
        self.0.len() < before
    }
}

fn written(words: &str) -> String {
    let mut out = String::new();
    for c in words.chars().filter(|c| !c.is_control()) {
        if matches!(c, '\\' | ',' | ';') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// `20261225T140500`
fn stamp(at: i64) -> String {
    let ((y, m, d), t) = (date(at.div_euclid(DAY)), at.rem_euclid(DAY));
    format!("{y:04}{m:02}{d:02}T{:02}{:02}{:02}", t / HOUR, t / 60 % 60, t % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Friday.
    const TODAY: i64 = 20_812;

    fn span(day: i64, from: f32, to: f32) -> Span {
        let at = |h: f32| (TODAY + day) * DAY + (h * HOUR as f32) as i64;
        Span { start: at(from), end: at(to), whole: false }
    }

    fn whole(day: i64, long: i64) -> Span {
        Span { start: (TODAY + day) * DAY, end: (TODAY + day + long) * DAY, whole: true }
    }

    #[test]
    fn the_right_days_are_in_sight() {
        assert_eq!(sight(Sight::Day, TODAY, 0), (TODAY, 1));
        assert_eq!(sight(Sight::Week, TODAY, 0), (TODAY - 4, 7));
        assert_eq!(sight(Sight::Week, TODAY, 6), (TODAY - 5, 7));
        // December 2026 starts on a Tuesday
        assert_eq!(sight(Sight::Month, TODAY, 0), (days(2026, 11, 30), 35));
        // February 2027 starts on a Monday and ends on a Sunday
        assert_eq!(sight(Sight::Month, days(2027, 2, 9), 0), (days(2027, 2, 1), 28));
        for d in (0..800).map(|d| TODAY + d) {
            for first in [0, 5, 6] {
                let (from, count) = sight(Sight::Month, d, first);
                assert!((28..=42).contains(&count) && weekday(from) == first);
                assert!((from..from + count as i64).contains(&d));
            }
        }
        assert_eq!(turned(Sight::Month, days(2027, 1, 31), true), days(2027, 2, 28));
        assert_eq!(turned(Sight::Month, days(2027, 1, 31), false), days(2026, 12, 31));
        assert_eq!(turned(Sight::Week, TODAY, false), TODAY - 7);
    }

    #[test]
    fn nothing_is_on_top_of_another() {
        let all = [
            span(0, 9.0, 11.0),
            span(0, 9.5, 10.0),
            span(0, 10.0, 12.0),
            span(0, 12.0, 13.0),
            span(0, 12.0, 12.1),
            span(0, 12.2, 12.3),
            span(1, 9.0, 10.0),
            whole(0, 1),
            whole(-3, 5),
            whole(1, 2),
        ];
        for (from, count) in [(TODAY, 1), (TODAY - 4, 7)] {
            let long = lines(&all, from, count);
            assert_eq!(long, 2);
            let blocks = week(&all, from, count, 7.0, long);
            assert!(blocks.len() >= 8, "{}", blocks.len());
            for (n, a) in blocks.iter().enumerate() {
                let r = a.area;
                assert!(r.right > r.left && r.bottom > r.top, "{a:?}");
                for b in &blocks[n + 1..] {
                    let o = b.area;
                    let apart = r.right <= o.left
                        || o.right <= r.left
                        || r.bottom <= o.top
                        || o.bottom <= r.top;
                    assert!(apart, "{a:?} on {b:?}");
                }
            }
        }
        // three at once are three columns, and the next one has all of it again
        let columns = columns(&[(0, 10), (2, 4), (4, 12), (12, 14)]);
        assert_eq!(columns, [(0, 2), (1, 2), (1, 2), (0, 1)]);
    }

    #[test]
    fn it_opens_where_something_happens() {
        let now = TODAY * DAY + 14 * HOUR;
        let all = [span(0, 9.0, 10.0), span(3, 7.0, 8.0)];
        assert_eq!(first_hour(&all, TODAY, 1, now, 0), 12.0);
        assert_eq!(first_hour(&all, TODAY + 3, 1, now, 0), 6.0);
        assert_eq!(first_hour(&[], TODAY + 9, 1, now, 0), 8.0);
        assert_eq!(first_hour(&all, TODAY, 1, now + 9 * HOUR, 0), last_hour(0));
        assert_eq!(first_hour(&all, TODAY, 1, TODAY * DAY, 0), 0.0);
        assert!(last_hour(Agenda::LONG) > last_hour(0));
    }

    #[test]
    fn a_day_of_the_month_says_how_much_more_there_is() {
        let all = [span(0, 9.0, 10.0), span(0, 8.0, 9.0), whole(-1, 3), span(0, 23.0, 25.0)];
        assert_eq!(month(&all, TODAY, 4), (vec![2, 1, 0, 3], 0));
        assert_eq!(month(&all, TODAY, 3), (vec![2, 1], 2));
        assert_eq!(month(&all, TODAY, 0), (vec![], 4));
        // over midnight, and one that ends right then
        assert_eq!(month(&all, TODAY + 1, 3), (vec![2, 3], 0));
        assert_eq!(month(&[span(0, 9.0, 24.0)], TODAY + 1, 3), (vec![], 0));
    }

    #[test]
    fn knows_when_theres_time() {
        let now = TODAY * DAY + 12 * HOUR;
        let at = |h: i64| TODAY * DAY + h * HOUR;
        assert_eq!(time(&[whole(0, 1)], now), Time::Free);
        assert_eq!(time(&[span(0, 9.0, 12.0), span(1, 9.0, 10.0)], now), Time::Free);
        assert_eq!(time(&[span(0, 14.0, 15.0)], now), Time::FreeUntil(at(14)));
        // one right after the other
        let busy = [span(0, 11.0, 13.0), span(0, 13.0, 14.0), span(0, 15.0, 16.0)];
        assert_eq!(time(&busy, now), Time::BusyUntil(at(14)));
        let all = [span(0, 9.0, 10.0), span(0, 9.5, 11.0), span(0, 11.0, 12.0), whole(0, 1)];
        assert_eq!(clashes(&all), [true, true, false, false]);
    }

    #[test]
    fn whats_typed_comes_back() {
        let mut own = Own::default();
        assert_eq!((own.write().as_str(), own.is_empty()), ("", true));
        let plan = Plan {
            what: "Lunch, with; Sam \\ Nora".into(),
            place: "Café, Porto".into(),
            start: TODAY * DAY + 13 * HOUR,
            long: HOUR,
            whole: false,
            every: Some(Every::Week),
        };
        let trip =
            Plan { whole: true, long: 3 * DAY, every: None, what: "Rome".into(), ..plan.clone() };
        assert!(own.add("a", &plan) && own.add("b", &trip));
        let mut again = Own::parse(&own.write());
        assert_eq!(again, own);
        let c = again.calendar();
        let all = c.between(TODAY * DAY, (TODAY + 8) * DAY, &|_| 0);
        assert_eq!(all.len(), 3);
        assert_eq!((all[0].title.as_str(), all[0].end - all[0].start), ("Rome", 3 * DAY));
        assert!(all[0].all_day);
        assert_eq!((all[1].title.as_str(), all[1].start), (plan.what.as_str(), plan.start));
        assert_eq!(all[1].about.address, "Café, Porto");
        assert!(again.remove("a") && !again.remove("a"));
        assert_eq!(again.calendar().len(), 1);
        assert_eq!(Own::parse("nonsense").write(), "");
    }
}
