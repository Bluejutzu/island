//! Finds out when a note wants to be heard of again: `call mom at 6`, `Montag 9:30
//! Zahnarzt`, `llamar en 20 minutos`. The island itself is in English, but people write
//! notes in their own language, so German, Spanish and French words count as well.
//!
//! Times are what the clock on the wall shows, in seconds since 1970 there.

mod plan;

use plan::{Dates, raw};
pub use plan::{Plan, plan, sentence};

const MINUTE: i64 = 60;
const HOUR: i64 = 3600;
const DAY: i64 = 86_400;
/// When a day begins for someone who only says which.
const MORNING: i64 = 9 * HOUR;
const AFTERNOON: i64 = 15 * HOUR;
const EVENING: i64 = 19 * HOUR;
/// Nothing further ahead than that is meant.
const FURTHEST: i64 = 366 * DAY;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reminder {
    /// Without the words about when.
    pub what: String,
    pub at: i64,
    /// A time of day was said, and not only how long until then.
    pub clock: bool,
    pub every: Option<Every>,
}

/// How often it comes back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Every {
    Day,
    /// Not on Saturdays and Sundays.
    Workday,
    Week,
}

impl Every {
    const ALL: [(Self, &str); 3] =
        [(Self::Day, "daily"), (Self::Workday, "weekdays"), (Self::Week, "weekly")];

    pub fn word(self) -> &'static str {
        Self::ALL.iter().find(|(e, _)| *e == self).map_or("", |(_, w)| w)
    }

    pub fn read(word: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, w)| *w == word).map(|(e, _)| *e)
    }

    /// The first time after now, at the same time of day.
    pub fn next(self, at: i64, now: i64) -> i64 {
        let days = if self == Self::Week { 7 } else { 1 };
        let ahead = (now - at).div_euclid(days * DAY) + 1;
        self.fits(at + ahead.max(0) * days * DAY)
    }

    /// That time, or the first one after it that's no weekend.
    fn fits(self, at: i64) -> i64 {
        let day = weekday(at.div_euclid(DAY));
        if self == Self::Workday && day > 4 { at + (7 - day) * DAY } else { at }
    }

    /// `Every day`, or which day of the week that is.
    pub fn says(self, at: i64) -> &'static str {
        const DAYS: [&str; 7] = [
            "Every Monday",
            "Every Tuesday",
            "Every Wednesday",
            "Every Thursday",
            "Every Friday",
            "Every Saturday",
            "Every Sunday",
        ];
        match self {
            Self::Day => "Every day",
            Self::Workday => "On weekdays",
            Self::Week => DAYS[weekday(at.div_euclid(DAY)) as usize],
        }
    }
}

/// Counted from Monday. 1970 began on a Thursday.
fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

/// Which half of the day.
#[derive(Clone, Copy, PartialEq)]
enum Half {
    Morning,
    Afternoon,
    Evening,
}

impl Half {
    fn usual(self) -> i64 {
        match self {
            Self::Morning => MORNING,
            Self::Afternoon => AFTERNOON,
            Self::Evening => EVENING,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Day {
    /// So many days from now.
    Ahead(i64),
    /// Counted from Monday.
    Week(i64),
}

type Again = (Every, Option<Day>, Option<Half>);

/// A time, and whether it can only be meant like that.
type Clock = (i64, bool);

pub(crate) const WEEK: [&str; 7] = [
    "monday montag lunes lundi",
    "tuesday dienstag martes mardi",
    "wednesday mittwoch miércoles miercoles mercredi",
    "thursday donnerstag jueves jeudi",
    "friday freitag viernes vendredi",
    "saturday samstag sonnabend sábado sabado samedi",
    "sunday sonntag domingo dimanche",
];
pub(crate) const AHEAD: [(&str, i64); 3] = [
    ("today heute hoy aujourd'hui aujourd’hui tonight", 0),
    ("tomorrow morgen mañana manana demain", 1),
    ("übermorgen après-demain", 2),
];
const HALVES: [(&str, Half); 3] = [
    ("morning früh morgens vormittag vormittags matin", Half::Morning),
    ("afternoon nachmittag nachmittags tarde après-midi", Half::Afternoon),
    ("evening tonight night abend abends noche soir", Half::Evening),
];
pub(crate) const UNITS: [(&str, i64); 4] = [
    ("m min mins minute minutes minuten minuto minutos", MINUTE),
    ("h hr hrs hour hours stunde stunden std hora horas heure heures", HOUR),
    ("day days tag tage tagen día días dia dias jour jours", DAY),
    ("week weeks woche wochen semana semanas semaine semaines", 7 * DAY),
];
/// These say when something is, and leave together with that.
const AT: &str = "at um @ à";
const ON: &str = "on am el le next nächsten this diesen der den";
const WITHIN: &str = "in en dans";
pub(crate) const ONE: &str = "a an one einer einem eine un una une";
const AGAIN: &str = "every each jeden jede jedes cada chaque";
const ALL_OF: &str = "todos todas tous toutes";
const DAILY: &str = "daily täglich diario diariamente quotidiennement";
const WORKDAYS: &str = "weekday weekdays workday workdays werktag werktags wochentag wochentags";
/// What people write in front of it.
const ASKS: [&str; 13] = [
    "remind me to ",
    "remind me ",
    "erinnere mich daran, ",
    "erinnere mich daran ",
    "erinner mich an ",
    "erinner mich ",
    "erinnere mich an ",
    "erinnere mich ",
    "recuérdame ",
    "recuerdame ",
    "rappelle-moi de ",
    "rappelle-moi d'",
    "rappelle-moi ",
];

pub(crate) fn is(all: &str, word: &str) -> bool {
    !word.is_empty() && all.split(' ').any(|w| w == word)
}

/// `remind me …`, so it's surely meant as one.
pub fn asked(text: &str) -> bool {
    let lower = text.trim().to_lowercase();
    ASKS.iter().any(|a| lower.starts_with(a))
}

/// What someone asks for, without the small word in `remind me at 6 to call mom`.
fn asks_for(what: &str) -> &str {
    if let Some(rest) = what.strip_prefix("d'").or_else(|| what.strip_prefix("d’")) {
        return rest;
    }
    match what.split_once(' ') {
        Some((small, rest)) if is("to about an daran de que", small.trim_end_matches(',')) => {
            rest.trim_start()
        }
        _ => what,
    }
}

/// What to say when, or `None` if that's only a note.
pub fn read(text: &str, now: i64) -> Option<Reminder> {
    find(text, now).ok()?
}

/// Has a time, but on a day that isn't known: `call mom at 6 on weekends`.
pub fn is_unclear(text: &str) -> bool {
    find(text, 0).is_err()
}

fn find(text: &str, now: i64) -> Result<Option<Reminder>, ()> {
    let lower = text.trim().to_lowercase();
    let ask = ASKS.iter().find(|a| lower.starts_with(**a));
    // no letter there changes its length when it gets small
    let Some(text) = text.trim().get(ask.map_or(0, |a| a.len())..) else { return Ok(None) };
    let words: Vec<&str> = text.split_whitespace().collect();
    let raw: Vec<String> = words.iter().map(|w| raw(w)).collect();
    let small: Vec<String> =
        words.iter().map(|w| w.trim_end_matches([',', '.', '!', ';']).to_lowercase()).collect();
    let mut f = Finder { small: &small, used: vec![false; words.len()] };
    let rest = |used: &[bool]| {
        let left = words.iter().zip(used).filter(|(_, u)| !**u).map(|(w, _)| *w);
        let left = left.collect::<Vec<_>>().join(" ");
        let left = left.trim_matches([',', ' ', ':', '-']);
        if ask.is_some() { asks_for(left) } else { left }.to_owned()
    };
    // `every hour` or `every second Monday` stays a note, as once would be wrong
    let Ok(every) = f.every() else {
        return if f.clock().is_some() { Err(()) } else { Ok(None) };
    };
    if let Some(seconds) = f.within().filter(|_| every.is_none()) {
        let at = now + seconds;
        let what = rest(&f.used);
        // the second in which it's written doesn't matter
        let at = if seconds >= DAY { at.div_euclid(MINUTE) * MINUTE } else { at };
        let fine = !what.is_empty() && seconds > 0 && seconds <= FURTHEST;
        return Ok(fine.then_some(Reminder { what, at, clock: false, every: None }));
    }
    let today = now.div_euclid(DAY);
    let mut date = Dates(&raw).find(today).filter(|_| every.is_none());
    let said = date.is_some_and(|(_, _, from, to)| f.take_date(from, to));
    let clock = f.clock();
    // as with the name of a day, alone in the middle it says something else
    if let Some((_, _, from, to)) = date
        && !(clock.is_some() || said || f.is_edge(from, to))
    {
        f.used.fill(false);
        date = None;
    }
    let (every, own, daily) = every.map_or((None, None, None), |(e, d, h)| (Some(e), d, h));
    let day = match date {
        Some((day, ..)) => Some(Day::Ahead(day - today)),
        None if every.is_some() => own,
        None => f.day(clock.is_some()),
    };
    let half = daily.or_else(|| f.half());
    if clock.is_none() && day.is_none() && every.is_none() {
        return Ok(None);
    }
    if !matches!(day, Some(Day::Ahead(_))) && f.is_vague(&raw) {
        return Err(());
    }
    let what = rest(&f.used);
    // what comes back does so at the same time, whenever it's written
    let clock = match clock {
        Some((t, false)) if every.is_some() && half.is_none() => {
            Some((if t < 7 * HOUR { t + 12 * HOUR } else { t }, true))
        }
        clock => clock,
    };
    let at = when(clock, day, half, now).map(|at| every.map_or(at, |e| e.fits(at)));
    Ok(at.filter(|_| !what.is_empty()).map(|at| Reminder { what, at, clock: true, every }))
}

fn when(clock: Option<Clock>, day: Option<Day>, half: Option<Half>, now: i64) -> Option<i64> {
    let today = now.div_euclid(DAY);
    // six is in the morning or in the evening, unless someone says which
    let times: Vec<i64> = match (clock, half) {
        (None, half) => vec![half.unwrap_or(Half::Morning).usual()],
        (Some((t, false)), None) => vec![t, t + 12 * HOUR],
        (Some((t, false)), Some(Half::Morning)) => vec![t],
        (Some((t, false)), Some(_)) => vec![t + 12 * HOUR],
        (Some((t, true)), _) => vec![t],
    };
    let first = |day: i64, from: i64| {
        let all = times.iter().map(|t| day * DAY + t);
        all.filter(|t| *t > now && t.rem_euclid(DAY) >= from).min()
    };
    // nobody wants to do anything in the middle of the night
    let night = if times.len() > 1 { 6 * HOUR } else { 0 };
    match day {
        None => first(today, night).or_else(|| first(today + 1, night)),
        Some(Day::Ahead(0)) => first(today, night),
        Some(Day::Ahead(n)) => first(today + n, if times.len() > 1 { 7 * HOUR } else { 0 }),
        Some(Day::Week(w)) => {
            let ahead = (w - weekday(today)).rem_euclid(7);
            let from = if times.len() > 1 { 7 * HOUR } else { 0 };
            first(today + ahead, from).or_else(|| first(today + ahead + 7, from))
        }
    }
}

struct Finder<'a> {
    small: &'a [String],
    used: Vec<bool>,
}

impl<'a> Finder<'a> {
    fn word(&self, i: usize) -> &'a str {
        self.small.get(i).map_or("", String::as_str)
    }

    fn take(&mut self, from: usize, to: usize) {
        self.used[from..to].fill(true);
    }

    /// `every day`, `on Mondays` or `jeden Morgen`, with the day and the half of it.
    /// An error if it's something else that comes back.
    fn every(&mut self) -> Result<Option<Again>, ()> {
        let week = |w: &str| {
            let find = |w: &str| WEEK.iter().position(|all| is(all, w)).map(|n| n as i64);
            find(w).or_else(|| find(w.strip_suffix('s')?))
        };
        let day_long = |w: &str| is(UNITS[2].0, w);
        for i in 0..self.small.len() {
            let w = self.word(i);
            let said = i > 0 && is(ON, self.word(i - 1));
            let from = if said { i - 1 } else { i };
            // `alle 2 Tage`, but not `alle anrufen`
            let second = w == "alle" && self.word(i + 1).starts_with(|c: char| c.is_ascii_digit());
            if second || is("hourly monthly yearly stündlich monatlich jährlich", w) {
                return Err(());
            }
            let several = w.ends_with('s') && !WEEK.iter().any(|all| is(all, w));
            if is(DAILY, w) || is(WORKDAYS, w) && w.ends_with('s') {
                self.take(from, i + 1);
                let every = if is(DAILY, w) { Every::Day } else { Every::Workday };
                return Ok(Some((every, None, None)));
            }
            if let Some(d) = week(w).filter(|_| several) {
                self.take(from, i + 1);
                return Ok(Some((Every::Week, Some(Day::Week(d)), None)));
            }
            let at = match is(ALL_OF, w) {
                true if is("los las les", self.word(i + 1)) => i + 2,
                false if is(AGAIN, w) => i + 1,
                _ => continue,
            };
            let w = self.word(at);
            let half = HALVES.iter().find(|(all, _)| is(all, w)).map(|(_, h)| *h);
            // here, `morgen` and `mañana` are when it gets light
            let half = half.or(is("morgen mañana mañanas", w).then_some(Half::Morning));
            let half = half.or(is("tardes", w).then_some(Half::Afternoon));
            let half = half.or(is("noches soirs", w).then_some(Half::Evening));
            let half = half.or(is("matins", w).then_some(Half::Morning));
            let found = match week(w) {
                Some(d) => (Every::Week, Some(Day::Week(d)), None),
                None if is(WORKDAYS, w) => (Every::Workday, None, None),
                None if day_long(w) => (Every::Day, None, None),
                None if half.is_some() => (Every::Day, None, half),
                _ => return Err(()),
            };
            self.take(from, at + 1);
            return Ok(Some(found));
        }
        Ok(None)
    }

    /// `in 20 minutes`, `in 2h` or `in an hour`.
    fn within(&mut self) -> Option<i64> {
        for i in 0..self.small.len() {
            if !is(WITHIN, self.word(i)) {
                continue;
            }
            let (mut at, mut all) = (i + 1, 0.0);
            while let Some((long, words)) = self.long(at) {
                (at, all) = (at + words, all + long);
            }
            if all > 0.0 {
                // `dentro de` has a word more in front of it
                self.take(i, at);
                return Some(all as i64);
            }
        }
        None
    }

    /// How long that is, and in how many words.
    fn long(&self, i: usize) -> Option<(f64, usize)> {
        let by = |w: &str| UNITS.iter().find(|(all, _)| is(all, w)).map(|(_, by)| *by as f64);
        let word = self.word(i);
        if is(ONE, word) {
            // an `m` alone would be anything
            return by(self.word(i + 1)).filter(|_| self.word(i + 1).len() > 2).map(|by| (by, 2));
        }
        let end = word.find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',');
        let (number, own) = word.split_at(end.unwrap_or(word.len()));
        let number: f64 = number.replace(',', ".").parse().ok()?;
        match own {
            "" => by(self.word(i + 1)).map(|by| (number * by, 2)),
            _ => by(own).map(|by| (number * by, 1)),
        }
    }

    /// A time with what's behind it, such as `6 pm` or `18 Uhr 30`. Whether it's clear
    /// that it is one, and where it ends.
    fn spoken(&self, at: usize) -> Option<(Clock, bool, usize)> {
        let (mut t, mut sure, mut clear) = time(self.word(at))?;
        let mut end = at + 1;
        match self.word(end) {
            w @ ("am" | "a.m" | "pm" | "p.m") if t <= 12 * HOUR + 59 * MINUTE => {
                // `um 6 am Montag` has another one
                let day = w == "am" && WEEK.iter().any(|d| is(d, self.word(end + 1)));
                if !day && t >= HOUR {
                    t = t % (12 * HOUR) + if w.starts_with('p') { 12 * HOUR } else { 0 };
                    (sure, clear, end) = (true, true, end + 1);
                }
            }
            "uhr" => {
                (clear, end) = (true, end + 1);
                // 18 Uhr 30
                let more = self.word(end).parse::<i64>().ok().filter(|m| (1..60).contains(m));
                // but not the day in 18 Uhr 5. Januar
                if let Some(m) = more.filter(|_| !self.used[end]) {
                    (t, end) = (t + m * MINUTE, end + 1);
                }
            }
            "o'clock" | "o’clock" => (clear, end) = (true, end + 1),
            _ => {}
        }
        Some(((t, sure), clear, end))
    }

    /// `at 6`, `um 18:30`, `a las 9`, `à 18h30`, or a time that's clear by itself.
    fn clock(&mut self) -> Option<Clock> {
        let count = self.small.len();
        for i in 0..count {
            // from the words in front of it to the time
            let start = match (self.word(i), self.word(i + 1)) {
                ("a", "las" | "la") => i + 2,
                (w, _) if is(AT, w) => i + 1,
                _ => i,
            };
            let said = start > i;
            if let Some(((t, sure), clear, end)) = self.spoken(start)
                && (said || clear)
            {
                self.take(i, end);
                return Some((t, sure));
            }
            if said {
                let t = match self.word(start) {
                    "noon" | "midi" => 12 * HOUR,
                    "midnight" | "mitternacht" | "minuit" => 0,
                    _ => continue,
                };
                self.take(i, start + 1);
                return Some((t, true));
            }
        }
        None
    }

    /// Whether the note begins or ends with that, or goes on with `evening`.
    fn is_edge(&self, from: usize, to: usize) -> bool {
        let half = || HALVES.iter().any(|(h, _)| is(h, self.word(to)));
        from == 0 || to == self.small.len() || half()
    }

    /// Alone in the middle of a note, the name of a day says something else.
    fn day(&mut self, timed: bool) -> Option<Day> {
        for i in 0..self.small.len() {
            let w = self.word(i);
            if self.is_morning(i) {
                continue;
            }
            let ahead = AHEAD.iter().find(|(all, _)| is(all, w)).map(|(_, n)| Day::Ahead(*n));
            let week = || WEEK.iter().position(|all| is(all, w)).map(|n| Day::Week(n as i64));
            let Some(mut day) = ahead.or_else(week) else { continue };
            let mut from = i;
            if day == Day::Ahead(1)
                && let Some(start) = self.day_after(i)
            {
                (day, from) = (Day::Ahead(2), start);
            }
            let said = from > 0 && is(ON, self.word(from - 1)) && !self.used[from - 1];
            if timed || said || self.is_edge(from, i + 1) {
                self.take(if said { from - 1 } else { from }, i + 1);
                return Some(day);
            }
        }
        None
    }

    /// Where `the day after tomorrow` or `pasado mañana` begins, if `tomorrow` ends it.
    fn day_after(&self, i: usize) -> Option<usize> {
        let back = |n: usize| i.checked_sub(n).map_or("", |i| self.word(i));
        match back(1) {
            "after" if back(2) == "day" => Some(if back(3) == "the" { i - 3 } else { i - 2 }),
            "pasado" | "après" => Some(i - 1),
            _ => None,
        }
    }

    /// `mañana` is tomorrow, but `la mañana` is the morning.
    fn is_morning(&self, i: usize) -> bool {
        i > 0 && is("mañana manana", self.word(i)) && self.word(i - 1) == "la"
    }

    /// Next to what says when, such as `tomorrow evening` or `6 in the morning`.
    fn half(&mut self) -> Option<Half> {
        for i in 0..self.small.len() {
            let w = self.word(i);
            let half = match HALVES.iter().find(|(all, _)| is(all, w)) {
                Some((_, half)) => half,
                None if self.is_morning(i) => &Half::Morning,
                None => continue,
            };
            if w == "tonight" && self.used[i] {
                return Some(*half);
            }
            // back over the small words between them
            let mut from = i;
            while from > 0
                && !self.used[from - 1]
                && is("in the de la du por ce", self.word(from - 1))
            {
                from -= 1;
            }
            if from > 0 && self.used[from - 1] {
                self.take(from, i + 1);
                return Some(*half);
            }
        }
        None
    }
}

/// The time a word is, whether that's only one of the two times of a day, and
/// whether it's surely a time and no other number.
fn time(word: &str) -> Option<(i64, bool, bool)> {
    let (word, half) = match (word.strip_suffix("am"), word.strip_suffix("pm")) {
        (Some(w), _) => (w, Some(0)),
        (_, Some(w)) => (w, Some(12)),
        _ => (word, None),
    };
    let digits = |s: &str| !s.is_empty() && s.len() <= 2 && s.bytes().all(|b| b.is_ascii_digit());
    let (hours, minutes, by) = match word.find([':', 'h', '.']) {
        Some(at) => (&word[..at], &word[at + 1..], &word[at..=at]),
        None => (word, "", ""),
    };
    let (h, m): (i64, i64) = match (digits(hours), minutes) {
        (true, "") if by != ":" && by != "." => (hours.parse().ok()?, 0),
        (true, m) if m.len() == 2 && digits(m) => (hours.parse().ok()?, m.parse().ok()?),
        _ => return None,
    };
    if h > 23 || m > 59 {
        return None;
    }
    if let Some(half) = half {
        let fits = (1..=12).contains(&h);
        return fits.then_some(((h % 12 + half) * HOUR + m * MINUTE, true, true));
    }
    // nobody writes 06:00 for the evening
    let sure = h >= 12 || hours.starts_with('0');
    // 3.50 could be a price, and 24h how long something takes
    let clear = by == ":" || by == "h" && !minutes.is_empty();
    Some((h * HOUR + m * MINUTE, sure, clear))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::day::calendar::{date, days};

    /// A Friday, at two in the afternoon.
    fn now() -> i64 {
        days(2026, 12, 25) * DAY + 14 * HOUR
    }

    fn from(text: &str, now: i64) -> String {
        let Some(r) = read(text, now) else { return String::new() };
        let ((_, m, d), t) = (date(r.at.div_euclid(DAY)), r.at.rem_euclid(DAY));
        format!("{m:02}{d:02} {:02}{:02} {}", t / HOUR, t / MINUTE % 60, r.what)
    }

    #[test]
    fn hears_when_in_every_language() {
        for (text, is) in [
            ("call mom at 6", "1225 1800 call mom"),
            ("Call Mom at 6pm!", "1225 1800 Call Mom"),
            ("call mom at 6 am", "1226 0600 call mom"),
            ("call mom at 1", "1226 1300 call mom"),
            ("at 18:30 dinner", "1225 1830 dinner"),
            ("remind me to stretch in 20 minutes", "1225 1420 stretch"),
            ("tea in 5 min", "1225 1405 tea"),
            ("check the oven in an hour", "1225 1500 check the oven"),
            ("leave in 1h 30min", "1225 1530 leave"),
            ("pay rent tomorrow", "1226 0900 pay rent"),
            ("tomorrow at 7 gym", "1226 0700 gym"),
            ("pay rent the day after tomorrow", "1227 0900 pay rent"),
            ("day after tomorrow at 7 gym", "1227 0700 gym"),
            ("trash the day after tomorrow evening", "1227 1900 trash"),
            ("comprar pan pasado mañana a las 9", "1227 0900 comprar pan"),
            ("pasado mañana por la mañana gimnasio", "1227 0900 gimnasio"),
            ("courses après demain à 9h", "1227 0900 courses"),
            ("tomorrow at 5 gym", "1226 1700 gym"),
            ("dentist on monday at 9:30", "1228 0930 dentist"),
            ("party friday 8pm", "1225 2000 party"),
            ("party friday 1pm", "0101 1300 party"),
            ("take pills tonight", "1225 1900 take pills"),
            ("take pills tonight at 11", "1225 2300 take pills"),
            ("trash tomorrow evening", "1226 1900 trash"),
            ("water plants in 3 days", "1228 1400 water plants"),
            ("lunch at noon", "1226 1200 lunch"),
            ("Mama anrufen um 18 Uhr", "1225 1800 Mama anrufen"),
            ("um 6 Mama anrufen", "1225 1800 Mama anrufen"),
            ("Zahnarzt am Montag um 9:30", "1228 0930 Zahnarzt"),
            ("um 8 am Montag Zahnarzt", "1228 0800 Zahnarzt"),
            ("morgen früh Müll raus", "1226 0900 Müll raus"),
            ("Kuchen in einer Stunde", "1225 1500 Kuchen"),
            ("erinnere mich an Brot um 17:15", "1225 1715 Brot"),
            ("heute Abend Wäsche", "1225 1900 Wäsche"),
            ("llamar a mamá a las 6", "1225 1800 llamar a mamá"),
            ("comprar pan mañana a las 9", "1226 0900 comprar pan"),
            ("dentista el lunes a las 10 de la mañana", "1228 1000 dentista"),
            ("sacar la basura en 2 horas", "1225 1600 sacar la basura"),
            ("appeler maman à 18h30", "1225 1830 appeler maman"),
            ("dentiste lundi à 9h", "1228 0900 dentiste"),
            ("sortir le pain dans 10 minutes", "1225 1410 sortir le pain"),
            ("demain matin courses", "1226 0900 courses"),
        ] {
            assert_eq!(from(text, now()), is, "{text}");
        }
    }

    #[test]
    fn knows_dates() {
        for (text, is) in [
            ("dentist 5 jan 9:30", "0105 0930 dentist"),
            ("call mom on 3 january at 9", "0103 0900 call mom"),
            ("call mom on the 3rd of January at 9", "0103 0900 call mom"),
            ("call mom at 9 on January 3rd", "0103 0900 call mom"),
            ("on Tuesday, 5 January at 6pm dentist", "0105 1800 dentist"),
            ("dentist 2027-01-05 9:30", "0105 0930 dentist"),
            ("dentist 5 jan 2028 9:30", "0105 0930 dentist"),
            ("pay rent on 3 january", "0103 0900 pay rent"),
            ("dinner 5 jan evening", "0105 1900 dinner"),
            ("Zahnarzt 5. Januar 9:30", "0105 0930 Zahnarzt"),
            ("Zahnarzt am 5. Januar um 9:30", "0105 0930 Zahnarzt"),
            ("am Dienstag, den 5. Januar um 18 Uhr Kino", "0105 1800 Kino"),
            ("um 18 Uhr 5. Januar Kino", "0105 1800 Kino"),
            ("Zahnarzt 5.1. 9:30", "0105 0930 Zahnarzt"),
            ("Zahnarzt am 5.1 um 9:30", "0105 0930 Zahnarzt"),
            ("dentista 5 ene 9:30", "0105 0930 dentista"),
            ("dentista el 5 de enero a las 9:30", "0105 0930 dentista"),
            ("dentista el 24/1 a las 9", "0124 0900 dentista"),
            ("dentiste 5 janv. 9h30", "0105 0930 dentiste"),
            ("dentiste le 5 janvier à 9h30", "0105 0930 dentiste"),
            ("fête le 1er mai à 18h", "0501 1800 fête"),
            ("dentiste après-demain à 9h", "1227 0900 dentiste"),
            // names and verbs that are also months
            ("call Jan at 6", "1225 1800 call Jan"),
            ("call Jan 5 pm", "1225 1700 call Jan"),
            ("call mom at 6 may be late", "1225 1800 call mom may be late"),
            ("we may 5 times tomorrow", "1226 0900 we may 5 times"),
        ] {
            assert_eq!(from(text, now()), is, "{text}");
        }
    }

    #[test]
    fn a_day_nobody_knows_is_no_reminder() {
        for text in [
            "call mom at 6 on weekends",
            "call mom at 6 this weekend",
            "call mom at the weekend at 6",
            "call mom next week at 9",
            "call mom in january at 9",
            "dentist 31 feb 9:30",
            "dentist 5/1 9:30",
            "dentist 31/2/2027 at 9:30",
            "dentist on the 5th at 9:30",
            "every Monday from 5 jan at 9 trash",
            "Mama am Wochenende um 6 anrufen",
            "Mama nächste Woche um 9 anrufen",
            "Zahnarzt im Januar um 9",
            "Zahnarzt am 31. Februar um 9:30",
            "Zahnarzt am 5. um 9:30",
            "llamar a mamá el fin de semana a las 6",
            "llamar a mamá los fines de semana a las 6",
            "llamar a mamá la semana que viene a las 6",
            "dentista en enero a las 9",
            "dentista el 31 de febrero a las 9:30",
            "appeler maman le week-end à 18h",
            "appeler maman la semaine prochaine à 18h",
            "dentiste en janvier à 9h",
            "dentiste le 31 février à 9h30",
        ] {
            assert_eq!(from(text, now()), "", "{text}");
            assert!(is_unclear(text), "{text}");
        }
        for text in ["dentist 5 jan 2020 at 9:30", "moved on 5 jan 2020", "we may 5 times"] {
            assert_eq!(from(text, now()), "", "{text}");
        }
        // what's only about one of those is still for today
        for (text, is) in [
            ("plan the weekend at 6", "1225 1800 plan the weekend"),
            ("buy 1/2 kg flour at 6", "1225 1800 buy 1/2 kg flour"),
            ("open 24/7 shop at 6", "1225 1800 open 24/7 shop"),
            ("meet on the 5th floor at 6", "1225 1800 meet on the 5th floor"),
        ] {
            assert_eq!(from(text, now()), is, "{text}");
        }
    }

    #[test]
    fn leaves_the_small_word_out() {
        for (text, is) in [
            ("remind me at 6 to call mom", "1225 1800 call mom"),
            ("Remind me tomorrow to call mom", "1226 0900 call mom"),
            ("remind me in 20 minutes to stretch", "1225 1420 stretch"),
            ("erinnere mich um 6 an den Tee", "1225 1800 den Tee"),
            ("erinnere mich um 6 daran, Mama anzurufen", "1225 1800 Mama anzurufen"),
            ("recuérdame a las 6 que llame a mamá", "1225 1800 llame a mamá"),
            ("recuérdame a las 6 llamar a mamá", "1225 1800 llamar a mamá"),
            ("rappelle-moi à 18h d'appeler maman", "1225 1800 appeler maman"),
            ("rappelle-moi à 18h de sortir le chien", "1225 1800 sortir le chien"),
            // nobody was asked here
            ("at 6 to the gym", "1225 1800 to the gym"),
        ] {
            assert_eq!(from(text, now()), is, "{text}");
        }
    }

    #[test]
    fn some_come_back() {
        for (text, is, every) in [
            ("call mom every day at 6", "1225 1800 call mom", "daily"),
            ("every Monday at 9 trash", "1228 0900 trash", "weekly"),
            ("yoga on tuesdays at 7pm", "1229 1900 yoga", "weekly"),
            ("standup every weekday at 9:30", "1228 0930 standup", "weekdays"),
            ("standup on weekdays at 4", "1225 1600 standup", "weekdays"),
            ("take pills every morning", "1226 0900 take pills", "daily"),
            ("jeden Montag um 9 Müll", "1228 0900 Müll", "weekly"),
            ("jeden Morgen Tabletten", "1226 0900 Tabletten", "daily"),
            ("Tabletten täglich um 20 Uhr", "1225 2000 Tabletten", "daily"),
            ("montags um 18 Uhr Training", "1228 1800 Training", "weekly"),
            ("alle anrufen jeden Tag um 6", "1225 1800 alle anrufen", "daily"),
            ("basura cada martes a las 9", "1229 0900 basura", "weekly"),
            ("pastillas todos los días a las 8", "1226 0800 pastillas", "daily"),
            ("poubelles tous les lundis à 9h", "1228 0900 poubelles", "weekly"),
            ("médicaments chaque soir", "1225 1900 médicaments", "daily"),
        ] {
            assert_eq!(from(text, now()), is, "{text}");
            let found = read(text, now()).and_then(|r| r.every).map_or("", Every::word);
            assert_eq!(found, every, "{text}");
        }
    }

    #[test]
    fn the_next_one_is_always_ahead() {
        // Friday at 18:00
        let at = now() + 4 * HOUR;
        assert_eq!(Every::Day.next(at, at), at + DAY);
        assert_eq!(Every::Day.next(at, at + 10 * DAY + 1), at + 11 * DAY);
        assert_eq!(Every::Workday.next(at, at + 60), at + 3 * DAY);
        assert_eq!(Every::Week.next(at, at + 60), at + 7 * DAY);
        assert_eq!(Every::Week.next(at, at - 60), at);
        assert_eq!((Every::Week.says(at), Every::Day.says(at)), ("Every Friday", "Every day"));
        assert_eq!(Every::read(Every::Workday.word()), Some(Every::Workday));
    }

    #[test]
    fn a_note_stays_a_note() {
        for text in [
            "",
            "buy milk",
            "at 6",
            "tomorrow",
            "in 20 minutes",
            "3 eggs",
            "look at 3 flats and choose",
            "read Tuesday with Morrie",
            "call mom every hour",
            "every second Monday at 9 trash",
            "alle 2 Tage um 9 Blumen",
            "monthly report at 9",
            "every day",
            "meet at 25:00",
            "price is 3.50",
            "in Berlin",
            "a 24h pass",
            "wait in 900 weeks",
            "ends today at 9am",
        ] {
            let found = from(text, now());
            // this one can't be told apart
            let fine = found.is_empty() || text.starts_with("look at 3");
            assert!(fine, "{text}: {found}");
        }
    }

    #[test]
    fn the_time_that_was_meant_depends_on_now() {
        let at = |h: i64| days(2026, 12, 25) * DAY + h * HOUR;
        assert_eq!(from("wake up at 6", at(23)), "1226 0600 wake up");
        assert_eq!(from("eat at 7", at(9)), "1225 1900 eat");
        assert_eq!(from("eat at 7", at(6)), "1225 0700 eat");
        assert_eq!(from("sleep at 2", at(22)), "1226 1400 sleep");
        let r = read("tea in 5 min", now() + 7).unwrap();
        assert_eq!((r.at - now(), r.clock), (307, false));
        assert!(read("tea at 5", now()).unwrap().clock);
    }

    /// What the calendar suggests to type, and what the README says.
    #[test]
    fn what_the_calendar_suggests_works() {
        let day = 20_600;
        let now = day * 86_400 + 9 * 3600;
        let p = plan("Lunch tomorrow at 1", now, day).unwrap();
        assert_eq!((p.start, p.whole), ((day + 1) * 86_400 + 13 * 3600, false));
        for (words, what, place) in [
            ("lunch with Sam tomorrow at 1", "lunch with Sam", ""),
            ("dentist on Friday 16:00", "dentist", ""),
            ("trip 14-17 May", "trip", ""),
            ("gym every Monday at 7pm @ Main Street 4", "gym", "Main Street 4"),
        ] {
            let p = plan(words, now, day).expect(words);
            assert_eq!((p.what.as_str(), p.place.as_str()), (what, place));
        }
    }
}
