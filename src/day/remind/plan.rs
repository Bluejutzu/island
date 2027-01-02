//! What someone types into the calendar: `lunch with Sam tomorrow 1pm @ Harbour Café`,
//! `Rom 14.-18. Februar`, `dentista el lunes de 10 a 11`.

use super::*;
use crate::day::calendar::{date, days};

/// Something for the calendar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub what: String,
    pub place: String,
    pub start: i64,
    pub long: i64,
    /// It's about days and not hours.
    pub whole: bool,
    pub every: Option<Every>,
}

const MONTHS: [&str; 12] = [
    "january jan januar jänner enero ene janvier janv",
    "february feb februar febrero février fevrier févr",
    "march mar märz maerz mrz marzo mars",
    "april apr abril abr avril avr",
    "may mai mayo",
    "june jun juni junio juin",
    "july jul juli julio juillet juil",
    "august aug agosto ago août aout",
    "september sep sept septiembre septembre",
    "october oct oktober okt octubre octobre",
    "november nov noviembre novembre",
    "december dec dezember dez diciembre dic décembre déc",
];
const FROM: &str = "from von vom de desde del du";
const TO: &str = "- to until till bis a à al hasta au jusqu'au jusqu’au";
const FOR: &str = "for für durante pendant";
/// Nobody goes away for longer.
const LONGEST: i64 = 366;

/// On these days at six, but which ones?
const WEEKENDS: &str = "weekends wochenenden week-ends";
const WEEKEND: &str = "weekend wochenende finde week-end";
const LONGER: &str = "week month year woche monat jahr semana mes año semaine mois année";
const COMING: &str = "this next diese diesen dieses nächste nächsten nächstes kommende \
                      kommenden kommendes este esta próxima próximo proxima proximo ce cette";
const COMES: &str = "que prochain prochaine próxima próximo proxima proximo";

/// A part of a word, and which one that's from: `1-2pm` are three.
struct Part {
    raw: String,
    word: usize,
}

/// In small letters, with the dots at its end, as `14.` is a day.
pub(super) fn raw(word: &str) -> String {
    word.trim_end_matches([',', '!', ';']).to_lowercase().replace(['–', '—'], "-")
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn parts(words: &[&str]) -> Vec<Part> {
    let mut all = Vec::new();
    for (word, w) in words.iter().enumerate() {
        let w = raw(w);
        let digit = |s: &str| s.starts_with(|c: char| c.is_ascii_digit());
        let mut push = |raw: &str| all.push(Part { raw: raw.into(), word });
        match w.split_once('-') {
            Some((a, b)) if digit(a) && digit(b) && !b.contains('-') => {
                [a, "-", b].into_iter().for_each(&mut push)
            }
            _ => push(&w),
        }
    }
    all
}

/// The day someone says, `None` for what they leave out.
#[derive(Clone, Copy)]
struct Said {
    year: Option<i64>,
    month: i64,
    day: i64,
}

impl Said {
    /// The first one that isn't over.
    fn from(self, today: i64) -> Option<i64> {
        let real = |y: i64| {
            let d = days(y, self.month, self.day);
            (date(d) == (y, self.month, self.day)).then_some(d)
        };
        match self.year {
            Some(y) => real(y),
            // the 29th of February may take a while
            None => (date(today).0..).take(9).filter_map(real).find(|d| *d >= today),
        }
    }
}

/// Looks for them in what `raw` made of the words.
pub(super) struct Dates<'a>(pub &'a [String]);

impl Dates<'_> {
    fn word(&self, i: usize) -> &str {
        self.0.get(i).map_or("", String::as_str)
    }

    /// `14`, `14.`, `14th` or `1er`
    fn number(&self, i: usize) -> Option<i64> {
        let w = self.word(i);
        let end = w.find(|c: char| !c.is_ascii_digit()).unwrap_or(w.len());
        let fine = matches!(&w[end..], "" | "." | "st" | "nd" | "rd" | "th" | "er" | "º");
        w[..end].parse().ok().filter(|d| fine && end < 3 && (1..=31).contains(d))
    }

    fn month(&self, i: usize) -> Option<i64> {
        let w = self.word(i).trim_end_matches('.');
        MONTHS.iter().position(|all| is(all, w)).map(|m| m as i64 + 1)
    }

    fn year(&self, i: usize) -> Option<i64> {
        self.word(i).parse().ok().filter(|y| (2000..2100).contains(y))
    }

    /// The date that starts there, and where it ends.
    fn one(&self, i: usize) -> Option<(Said, usize)> {
        let w = self.word(i);
        let number =
            |s: &str| s.parse::<i64>().ok().filter(|_| s.bytes().all(|b| b.is_ascii_digit()));
        let dashed: Vec<&str> = w.split('-').collect();
        if let [y, m, d] = dashed[..]
            && y.len() == 4
        {
            return Some((
                Said { year: Some(number(y)?), month: number(m)?, day: number(d)? },
                i + 1,
            ));
        }
        let dotted: Vec<&str> = w.split('.').collect();
        if let [d, m, y] = dotted[..] {
            let year = match y.len() {
                0 => self.year(i + 1).map(|y| (y, i + 2)),
                2 => Some((2000 + number(y)?, i + 1)),
                4 => Some((number(y)?, i + 1)),
                _ => return None,
            };
            let said = Said { year: year.map(|y| y.0), month: number(m)?, day: number(d)? };
            return Some((said, year.map_or(i + 1, |y| y.1)));
        }
        if let [d, m] = dotted[..]
            && i > 0
            && is("am vom bis on el le", self.word(i - 1))
            && is_digits(m)
        {
            return Some((Said { year: None, month: number(m)?, day: number(d)? }, i + 1));
        }
        if let Some(said) = self.slashed(i) {
            return Some((said, i + 1));
        }
        let small = |i: usize| is("de of", self.word(i)) as usize;
        let (month, day, end) = if let Some(month) = self.month(i) {
            // `call Jan 5 pm`
            let timed = is("am a.m pm p.m uhr o'clock", self.word(i + 2).trim_end_matches('.'));
            (month, self.number(i + 1).filter(|_| !timed)?, i + 2)
        } else {
            let day = self.number(i)?;
            let at = i + 1 + small(i + 1);
            (self.month(at)?, day, at + 1)
        };
        let at = end + small(end);
        let year = self.year(at);
        Some((Said { year, month, day }, if year.is_some() { at + 1 } else { end }))
    }

    /// `24/12` or `24/12/2026`. Who writes `5/1` may mean either day, so that's none.
    fn slashed(&self, i: usize) -> Option<Said> {
        let w = self.word(i);
        let parts: Vec<&str> = w.split('/').collect();
        if w == "24/7" || !parts.iter().all(|p| is_digits(p) && p.len() <= 4) {
            return None;
        }
        let number = |s: &str| s.parse::<i64>().ok();
        let (a, b, year) = match parts[..] {
            [a, b] => (a, b, None),
            [a, b, y] if y.len() == 2 => (a, b, Some(2000 + number(y)?)),
            [a, b, y] if y.len() == 4 => (a, b, Some(number(y)?)),
            _ => return None,
        };
        let (a, b) = (number(a)?, number(b)?);
        let (day, month) = if b > 12 { (b, a) } else { (a, b) };
        (day > 12 || day == month).then_some(Said { year, month, day })
    }

    /// The first and the last day, and which parts say so.
    pub(super) fn find(&self, today: i64) -> Option<(i64, i64, usize, usize)> {
        for i in 0..self.0.len() {
            // `call mom at 6 may be late`
            if i > 0 && is("at", self.word(i - 1)) && self.word(i + 1) == "may" {
                continue;
            }
            let is_to = |i: usize| is(TO, self.word(i));
            // `14-18 feb`
            let short = self.number(i).filter(|_| is_to(i + 1)).and_then(|day| {
                let (last, end) = self.one(i + 2)?;
                Some((Said { day, ..last }, last, end))
            });
            let found = short.or_else(|| {
                let (first, end) = self.one(i)?;
                if !is_to(end) {
                    return Some((first, first, end));
                }
                // `feb 14-18`, but not `14 feb - 18:00`
                let day = self.number(end + 1).filter(|_| self.month(i).is_some());
                let last = self.one(end + 1);
                let last = last.or_else(|| Some((Said { day: day?, ..first }, end + 2)));
                Some(last.map_or((first, first, end), |(last, end)| (first, last, end)))
            });
            let Some((first, last, end)) = found else { continue };
            // a year at the end is that of both
            let first = Said { year: first.year.or(last.year), ..first };
            let Some(from) = first.from(today) else { continue };
            let Some(to) = last.from(from) else { continue };
            if (from..from + LONGEST).contains(&to) {
                return Some((from, to, i, end));
            }
        }
        None
    }
}

impl Finder<'_> {
    /// The word before it, if that only leads there.
    fn before(&mut self, at: usize, small: &str) -> usize {
        if at > 0 && !self.used[at - 1] && is(small, self.word(at - 1)) { at - 1 } else { at }
    }

    /// Also what leads to a date, as in `on Friday, 14 February`. Whether there was any.
    pub(super) fn take_date(&mut self, from: usize, to: usize) -> bool {
        let mut start = self.before(from, "the el le der den dem");
        for week in WEEK {
            start = self.before(start, week);
        }
        start = self.before(start, ON);
        start = self.before(start, AT);
        start = self.before(start, FROM);
        self.take(start, to);
        start < from
    }

    /// Whether what's left says a day that isn't known: `on weekends`, `next week`, `in
    /// January`, `on the 5th`, `31 feb` or `5/1`.
    pub(super) fn is_vague(&self, raw: &[String]) -> bool {
        (0..self.small.len()).filter(|i| !self.used[*i]).any(|i| self.is_some_day(i, raw))
    }

    fn is_some_day(&self, i: usize, raw: &[String]) -> bool {
        let w = self.word(i);
        let unused = |i: usize| if self.used.get(i) == Some(&false) { self.word(i) } else { "" };
        let back = |n: usize| i.checked_sub(n).map_or("", unused);
        let next = unused(i + 1);
        let led = |small: &str| is(small, back(1)) || back(1) == "the" && is(small, back(2));
        let digit = |s: &str| s.starts_with(|c: char| c.is_ascii_digit());

        if Dates(raw).month(i).is_some() {
            return digit(back(1)) || digit(next) || led("in im en next nächsten of de");
        }
        if is(LONGER, w) {
            let end = back(1) == "de" && is("fin fines", back(2));
            return end || led(COMING) || is(COMES, next);
        }
        if is(WEEKENDS, w) || is(WEEKEND, w) {
            return is(WEEKENDS, w) || led(ON) || led(COMING) || led("at over");
        }
        // nothing but when it is comes behind it
        let last = self.used.get(i + 1).is_none_or(|used| *used);
        if Dates(raw).number(i).is_some() {
            return last && (led(ON) || back(1) == "the" && !is_digits(w));
        }
        let day = |d: &str, m: &str| {
            let to = |s: &str, most: u32| s.parse().is_ok_and(|n: u32| (1..=most).contains(&n));
            is_digits(d) && is_digits(m) && to(d, 31) && to(m, 12)
        };
        let sign = ['/', '-', '.'].into_iter().find(|s| raw[i].contains(*s)).unwrap_or('.');
        match raw[i].split(sign).collect::<Vec<_>>()[..] {
            [a, b] if sign != '-' => {
                let beside = last && i + 1 < self.used.len() || i > 0 && self.used[i - 1];
                (beside || led(ON)) && (day(a, b) || sign == '/' && day(b, a))
            }
            [y, m, d] if y.len() == 4 => day(d, m),
            [a, b, y] => {
                let year = y.is_empty() && sign == '.' || is_digits(y) && [2, 4].contains(&y.len());
                year && (day(a, b) || day(b, a))
            }
            _ => false,
        }
    }

    /// `1-2pm`, `von 13 bis 15 Uhr` or `from 9:30 to 11`.
    fn range(&mut self) -> Option<(Clock, Clock)> {
        for i in 0..self.small.len() {
            let Some((first, clear, to)) = self.spoken(i) else { continue };
            if self.used[i] || !is(TO, self.word(to)) {
                continue;
            }
            // de 10 a las 11
            let last = to + 1 + is("las la", self.word(to + 1)) as usize;
            let Some((last, sure, end)) = self.spoken(last) else { continue };
            let mut from = self.before(i, "las la");
            from = self.before(from, FROM);
            from = self.before(from, AT);
            if clear || sure || from < i {
                self.take(from, end);
                return Some((first, last));
            }
        }
        None
    }

    /// `for 2 hours`
    fn lasts(&mut self) -> Option<i64> {
        for i in 0..self.small.len() {
            if is(FOR, self.word(i))
                && let Some((long, words)) = self.long(i + 1)
            {
                let more = self.long(i + 1 + words).filter(|(more, _)| *more < long);
                let (more, count) = more.unwrap_or((0.0, 0));
                self.take(i, i + 1 + words + count);
                return Some((long + more) as i64).filter(|l| *l > 0);
            }
        }
        None
    }
}

/// What to put into the calendar, on `day` if none is said. `None` if there's nothing
/// left to call it, or it comes back in a way that isn't known.
pub fn plan(text: &str, now: i64, day: i64) -> Option<Plan> {
    let lower = text.trim().to_lowercase();
    let ask = ASKS.iter().find(|a| lower.starts_with(**a));
    let text = text.trim().get(ask.map_or(0, |a| a.len())..)?;
    let words: Vec<&str> = text.split_whitespace().collect();
    let parts = parts(&words);
    // an @ is for the place here
    let small = |p: &Part| match p.raw.trim_end_matches('.') {
        w if w.starts_with('@') => String::new(),
        w => w.to_owned(),
    };
    let small: Vec<String> = parts.iter().map(small).collect();
    let raw: Vec<String> = parts.iter().map(|p| p.raw.clone()).collect();
    let mut f = Finder { small: &small, used: vec![false; parts.len()] };
    let today = now.div_euclid(DAY);

    let every = f.every().ok()?;
    let dated = Dates(&raw).find(today).filter(|_| every.is_none());
    if let Some((_, _, from, to)) = dated {
        f.take_date(from, to);
    }
    let within = if every.is_none() && dated.is_none() { f.within() } else { None };
    let lasts = f.lasts();
    let range = f.range();
    let clock = range.map(|r| r.0).or_else(|| f.clock());
    let (every, own, daily) = every.map_or((None, None, None), |(e, d, h)| (Some(e), d, h));
    let said =
        if every.is_some() || dated.is_some() || within.is_some() { own } else { f.day(true) };
    let half = daily.or_else(|| f.half());
    // a time on a day that isn't known would be on the wrong one
    let known = dated.is_some() || within.is_some() || matches!(said, Some(Day::Ahead(_)));
    if clock.is_some() && !known && f.is_vague(&raw) {
        return None;
    }

    let first = match (dated, said, within) {
        (Some((first, ..)), ..) => first,
        (_, Some(Day::Ahead(n)), _) => today + n,
        (_, Some(Day::Week(w)), _) => today + (w - weekday(today)).rem_euclid(7),
        (.., Some(s)) => (now + s).div_euclid(DAY),
        _ => day,
    };
    let first = every.map_or(first, |e| e.fits(first * DAY).div_euclid(DAY));
    let end = range.map(|r| r.1);
    let time = match (clock, half) {
        (None, None) => None,
        (None, Some(half)) => Some(half.usual()),
        (Some((t, true)), _) => Some(t),
        (Some((t, false)), Some(Half::Morning)) => Some(t),
        (Some((t, false)), Some(_)) => Some(t + 12 * HOUR),
        // `11-1pm` starts before noon
        (Some((t, false)), None) => Some(match end {
            Some((e, true)) if t + 12 * HOUR < e => t + 12 * HOUR,
            Some((e, true)) if t < e => t,
            // nobody has lunch in the middle of the night
            _ if t < 7 * HOUR => t + 12 * HOUR,
            _ => t,
        }),
    };
    let whole = time.is_none() && within.is_none_or(|s| s >= DAY);
    let start = match (time, within) {
        _ if whole => first * DAY,
        (Some(t), _) => first * DAY + t,
        (None, s) => (now + s.unwrap_or_default()).div_euclid(MINUTE) * MINUTE,
    };
    let long = match (whole, dated, lasts, end) {
        (true, Some((first, last, ..)), None, _) => (last - first + 1) * DAY,
        (true, _, lasts, _) => (lasts.unwrap_or(DAY).div_euclid(DAY)).max(1) * DAY,
        (_, _, _, Some((e, sure))) => {
            let t = start.rem_euclid(DAY);
            let ends = [e, if sure { e } else { e + 12 * HOUR }, e + DAY];
            ends.into_iter().find(|e| *e > t)? - t
        }
        (_, _, Some(lasts), _) => lasts,
        // from the one evening to the other
        (_, Some((first, last, ..)), ..) if last > first => (last - first) * DAY + HOUR,
        _ => HOUR,
    };
    if long > LONGEST * DAY {
        return None;
    }

    // what's behind an @ is where, up to what says when
    let mut place = Vec::new();
    if let Some(at) = parts.iter().position(|p| p.raw.starts_with('@') && !p.raw[1..].contains('@'))
    {
        let behind = (at + 1..parts.len()).take_while(|i| !f.used[*i]).last().unwrap_or(at);
        for i in at..=behind {
            f.used[i] = true;
            if place.last() != Some(&parts[i].word) {
                place.push(parts[i].word);
            }
        }
    }
    let place: Vec<&str> = place.into_iter().map(|w| words[w]).collect();
    let left = |w: &usize| {
        parts.iter().zip(&f.used).any(|(p, used)| p.word == *w && !used && p.raw != "-")
            || parts.iter().all(|p| p.word != *w || p.raw == "-")
    };
    let what: Vec<&str> = (0..words.len()).filter(left).map(|w| words[w]).collect();
    let tidy = |all: Vec<&str>| all.join(" ").trim_matches([',', ' ', ':', '-', '–']).to_owned();
    let what = tidy(what);
    let place = tidy(place).trim_start_matches('@').trim().to_owned();
    let what = if ask.is_some() { asks_for(&what).to_owned() } else { what };
    (!what.is_empty()).then_some(Plan { what, place, start, long, whole, every })
}

/// The same as someone would type it, for changing it. `None` if it would be read as
/// something else, or comes back.
pub fn sentence(p: &Plan) -> Option<String> {
    let day = |t: i64| {
        let (y, m, d) = date(t.div_euclid(DAY));
        format!("{y:04}-{m:02}-{d:02}")
    };
    let clock = |t: i64| format!("{:02}:{:02}", t.rem_euclid(DAY) / HOUR, t / MINUTE % 60);
    let end = p.start + p.long;
    let when = match p.whole {
        true if p.long > DAY => format!("{} - {}", day(p.start), day(end - DAY)),
        true => day(p.start),
        false => format!("{} {} - {}", day(p.start), clock(p.start), clock(end)),
    };
    let tidy = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let (what, place) = (tidy(&p.what), tidy(&p.place));
    let at = if place.is_empty() { String::new() } else { format!(" @ {place}") };
    let text = format!("{what} {when}{at}");
    let same = Plan { what, place, ..p.clone() };
    (plan(&text, p.start, 0) == Some(same)).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A Friday, at two in the afternoon.
    fn now() -> i64 {
        days(2026, 12, 25) * DAY + 14 * HOUR
    }

    /// The day in sight is the 28th, a Monday.
    fn from(text: &str) -> String {
        let Some(p) = plan(text, now(), days(2026, 12, 28)) else { return String::new() };
        let at = |t: i64| {
            let ((_, m, d), t) = (date(t.div_euclid(DAY)), t.rem_euclid(DAY));
            let time = format!(" {:02}{:02}", t / HOUR, t / MINUTE % 60);
            format!("{m:02}{d:02}{}", if p.whole { "" } else { &time })
        };
        let long = if p.whole { p.long / DAY } else { p.long / MINUTE };
        let place = if p.place.is_empty() { String::new() } else { format!(" @ {}", p.place) };
        let every = p.every.map_or(String::new(), |e| format!(" ({})", e.word()));
        format!("{} {long} {}{place}{every}", at(p.start), p.what)
    }

    #[test]
    fn puts_it_where_someone_says() {
        for (text, is) in [
            ("lunch with Sam tomorrow 1pm", "1226 1300 60 lunch with Sam"),
            ("lunch 1pm @ Harbour Café", "1228 1300 60 lunch @ Harbour Café"),
            (
                "lunch @ 12 Main Street, Porto tomorrow at 1",
                "1226 1300 60 lunch @ 12 Main Street, Porto",
            ),
            ("lunch @Luigi 1-2:30pm", "1228 1300 90 lunch @ Luigi"),
            ("call 11-1pm", "1228 1100 120 call"),
            ("movie 11pm-1am", "1228 2300 120 movie"),
            ("work from 9 to 5", "1228 0900 480 work"),
            ("Besprechung von 13 bis 15 Uhr", "1228 1300 120 Besprechung"),
            ("Besprechung am Montag 13:00–14:30", "1228 1300 90 Besprechung"),
            ("dentista el lunes de 10 a 11", "1228 1000 60 dentista"),
            ("réunion demain de 9h30 à 11h", "1226 0930 90 réunion"),
            ("Kino morgen um 20 Uhr für 2 Stunden", "1226 2000 120 Kino"),
            ("tea in 20 minutes", "1225 1420 60 tea"),
            ("birthday", "1228 1 birthday"),
            ("Rome 14-18 feb", "0214 5 Rome"),
            ("Trip to Rome, 14 Feb to 18 Feb @ Rome", "0214 5 Trip to Rome @ Rome"),
            ("Rome feb 14-18", "0214 5 Rome"),
            ("Rom 14.-18. Februar", "0214 5 Rom"),
            ("Rom 14.2.-18.2.", "0214 5 Rom"),
            ("Rom vom 28.2. bis 3.3.2028", "0228 5 Rom"),
            ("Roma del 14 al 18 de febrero de 2027", "0214 5 Roma"),
            ("New Year in Porto 30 dec - 2 jan", "1230 4 New Year in Porto"),
            ("party on Friday, 1 January 8pm", "0101 2000 60 party"),
            ("Dinner 2027-01-03 19:00", "0103 1900 60 Dinner"),
            ("hiking tomorrow for 3 days", "1226 3 hiking"),
            ("lunch with Sam the day after tomorrow 1pm", "1227 1300 60 lunch with Sam"),
            ("dinner tomorrow evening with Nora", "1226 1900 60 dinner with Nora"),
            ("yoga every Tuesday 7-8pm", "1229 1900 60 yoga (weekly)"),
            ("standup every weekday at 9:30", "1228 0930 60 standup (weekdays)"),
            ("vitamins every day", "1228 1 vitamins (daily)"),
            ("leap 29 feb", "0229 1 leap"),
            ("dentist 5 jan 9:30", "0105 0930 60 dentist"),
            ("call mom on 3 january at 9", "0103 0900 60 call mom"),
            ("Zahnarzt am 5.1 um 9:30", "0105 0930 60 Zahnarzt"),
            ("Kino 18 Uhr 5. Januar", "0105 1800 60 Kino"),
            ("dentista el 24/1 a las 9", "0124 0900 60 dentista"),
            ("dentiste le 5 janvier à 9h30", "0105 0930 60 dentiste"),
            ("call Jan 5 pm", "1228 1700 60 call Jan"),
            ("remind me at 6 to call mom", "1228 1800 60 call mom"),
            ("erinnere mich um 18 Uhr an den Tee", "1228 1800 60 den Tee"),
        ] {
            assert_eq!(from(text), is, "{text}");
        }
    }

    #[test]
    fn can_be_typed_again() {
        let lunch = Plan {
            what: "Lunch with Sam".into(),
            place: String::new(),
            start: days(2027, 1, 3) * DAY + 13 * HOUR,
            long: 90 * MINUTE,
            whole: false,
            every: None,
        };
        let of = |p: &Plan| sentence(p).unwrap_or_default();
        assert_eq!(of(&lunch), "Lunch with Sam 2027-01-03 13:00 - 14:30");
        let there = Plan { place: "Main Street 4,  Porto".into(), ..lunch.clone() };
        assert_eq!(of(&there), "Lunch with Sam 2027-01-03 13:00 - 14:30 @ Main Street 4, Porto");
        let day = Plan { start: days(2027, 2, 14) * DAY, long: DAY, whole: true, ..lunch.clone() };
        assert_eq!(of(&day), "Lunch with Sam 2027-02-14");
        let call = Plan { what: "Call at 5".into(), ..lunch.clone() };
        assert_eq!(of(&call), "Call at 5 2027-01-03 13:00 - 14:30");
        assert_eq!(of(&Plan { long: 5 * DAY, ..day }), "Lunch with Sam 2027-02-14 - 2027-02-18");
        // in the night, and what's over already
        let late =
            Plan { start: days(2020, 1, 3) * DAY + 23 * HOUR, long: 2 * HOUR, ..lunch.clone() };
        assert_eq!(of(&late), "Lunch with Sam 2020-01-03 23:00 - 01:00");
        for odd in [
            Plan { what: "Party 14 May".into(), ..lunch.clone() },
            Plan { what: "Every day".into(), ..lunch.clone() },
            Plan { long: 30 * HOUR, ..lunch.clone() },
            Plan { every: Some(Every::Week), ..lunch.clone() },
            Plan { start: lunch.start + 20, ..lunch },
        ] {
            assert_eq!(sentence(&odd), None, "{odd:?}");
        }
    }

    #[test]
    fn what_isnt_one_stays_as_it_is() {
        for (text, is) in [
            ("buy 3-4 lamps", "1228 1 buy 3-4 lamps"),
            ("call 555-1234", "1228 1 call 555-1234"),
            ("concert 31 feb", "1228 1 concert 31 feb"),
            ("mail a@b.example", "1228 1 mail a@b.example"),
            ("version 3.50", "1228 1 version 3.50"),
            ("we may 5 times", "0505 1 we times"),
        ] {
            assert_eq!(from(text), is, "{text}");
        }
        for text in
            ["", "tomorrow", "1pm", "@ Porto", "every second Monday at 9 trash", "@", "-", "1-2pm"]
        {
            assert_eq!(from(text), "", "{text}");
        }
        // a time, but nobody knows on which day
        for text in [
            "call mom at 6 on weekends",
            "concert 31 feb 9:30",
            "dentist 5/1 9:30",
            "Mama am Wochenende um 18 Uhr anrufen",
            "llamar a mamá el fin de semana a las 6",
            "appeler maman la semaine prochaine à 18h",
        ] {
            assert_eq!(from(text), "", "{text}");
        }
        for odd in [
            "é@é 1-é",
            "1-",
            "-1",
            "99.99.99 x",
            "x 0.0.",
            "x 2027-99-99",
            "x 1-2-3",
            "for 9999999 weeks x",
        ] {
            let _ = from(odd);
        }
    }
}
