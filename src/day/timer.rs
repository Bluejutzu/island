//! A countdown or a stopwatch.

use crate::day::remind::{ONE, UNITS, is, is_unclear};
use crate::music::song::clock;

const LONGEST: f64 = 24.0 * 3600.0;
const MINUTE: f64 = 60.0;
const HOUR: f64 = 3600.0;
/// Reminders know the longer ones.
const SECONDS: &str =
    "s sec secs second seconds sek sekunde sekunden seg segundo segundos seconde secondes";
const HALF: &str = "half halbe halben media medio demi demie";
const AND: &str = "and und y et";
const SLEEP: &str = "sleep schlafen schlaf einschlafen dormir sueño sommeil";

#[derive(Clone, Debug, PartialEq)]
pub struct Timer {
    label: String,
    kind: Kind,
    rounds: Option<Rounds>,
}

/// Work and breaks by turns.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rounds {
    /// In minutes.
    work: u32,
    rest: u32,
    /// Counted from 1.
    round: u32,
    resting: bool,
}

/// After this many rounds comes a longer break.
const LONG_AFTER: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Down {
        ends: f64,
        total: f64,
        rang: bool,
    },
    /// Running since a moment, or held at a number of seconds.
    Up {
        since: f64,
        held: Option<f64>,
    },
}

impl Timer {
    pub fn start(label: String, seconds: f64, now: f64) -> Self {
        let total = seconds.clamp(1.0, LONGEST);
        Self { label, kind: Kind::Down { ends: now + total, total, rang: false }, rounds: None }
    }

    /// What was typed: `focus`, `focus 50 10`, or anything `parse` knows.
    /// `usual` are the minutes of work and of a break when none are named.
    pub fn read(text: &str, usual: [u32; 2], now: f64) -> Option<Self> {
        let mut words = text.split_whitespace();
        if words.next().is_some_and(|w| w.eq_ignore_ascii_case("focus")) {
            let numbers: Option<Vec<u32>> = words.map(|w| w.parse().ok()).collect();
            let fits = |n: &u32| (1..=180).contains(n);
            match numbers.as_deref() {
                Some([]) => return Some(Self::focus(usual[0], usual[1], now)),
                Some([work]) if fits(work) => {
                    return Some(Self::focus(*work, (work / 5).max(1), now));
                }
                Some([work, rest]) if fits(work) && fits(rest) => {
                    return Some(Self::focus(*work, *rest, now));
                }
                _ => {}
            }
        }
        parse(text).map(|(label, seconds)| Self::start(label, seconds, now))
    }

    /// Whether it can only be about one: `focus`, `timer 5`, `tea 5 min`. Someone who types
    /// `eggs 12` may as well have a list in mind.
    pub fn is_meant(text: &str) -> bool {
        let words: Vec<_> = text.split_whitespace().map(str::to_lowercase).collect();
        let named =
            words.iter().any(|w| w == "timer") || words.first().is_some_and(|w| w == "focus");
        let (left, _, sure) = scan(text);
        (words.len() <= 4 || left.len() <= 2) && (named || sure)
    }

    /// In the field for a timer, a time alone is how long: `4:30 eggs` or `pasta 1h30`.
    /// `what` is what's left of it as a reminder, so `eggs at 4:30` and `4:30 pm` still are
    /// one, and so is `14h30 dentist`.
    pub fn is_long(text: &str, what: &str) -> bool {
        let late = |w| amount(w).is_some_and(|(n, more)| n >= 12.0 && more.starts_with([':', 'h']));
        let left = scan(text).0.join(" ");
        left.trim_matches([',', ' ', ':', '-']) == what
            && !text.split_whitespace().any(late)
            && parse(text).is_some()
    }

    pub fn focus(work: u32, rest: u32, now: f64) -> Self {
        Self::round(Rounds { work, rest, round: 1, resting: false }, now)
    }

    fn round(r: Rounds, now: f64) -> Self {
        let long = r.round.is_multiple_of(LONG_AFTER);
        let (label, minutes) = match r.resting {
            true if long => ("Long break".into(), r.rest * 3),
            true => ("Break".into(), r.rest),
            false => (format!("Focus, round {}", r.round), r.work),
        };
        Self { rounds: Some(r), ..Self::start(label, minutes as f64 * 60.0, now) }
    }

    /// What follows once it rang, and what to say about that.
    pub fn follows(&self, now: f64) -> Option<(Self, String)> {
        let r = self.rounds.filter(|_| self.rang())?;
        let round = r.round + r.resting as u32;
        let next = Self::round(Rounds { round, resting: !r.resting, ..r }, now);
        let minutes = (next.left(now)? / 60.0).round();
        let words = match next.label.as_str() {
            _ if r.resting => format!("Back to it, round {round}"),
            label => format!("{label}, {minutes} min"),
        };
        Some((next, words))
    }

    pub fn minutes(minutes: u32, now: f64) -> Self {
        Self::start(format!("{minutes} minute timer"), minutes as f64 * 60.0, now)
    }

    pub fn stopwatch(now: f64) -> Self {
        Self { label: "Stopwatch".into(), kind: Kind::Up { since: now, held: None }, rounds: None }
    }

    pub fn is_stopwatch(&self) -> bool {
        matches!(self.kind, Kind::Up { .. })
    }

    /// Seconds until it rings, if it still will.
    pub fn left(&self, now: f64) -> Option<f64> {
        match self.kind {
            Kind::Down { ends, rang: false, .. } => Some((ends - now).max(0.0)),
            _ => None,
        }
    }

    /// `sleep 30` pauses the music at the end instead of ringing.
    pub fn sleeps(&self) -> bool {
        is(SLEEP, &self.label.to_lowercase()) && !self.is_stopwatch()
    }

    pub fn is_focus(&self) -> bool {
        self.rounds.is_some()
    }

    /// Nobody needs two of these at once.
    pub fn is_like(&self, o: &Self) -> bool {
        let both = |is: fn(&Self) -> bool| is(self) && is(o);
        both(Self::is_stopwatch) || both(Self::is_focus) || both(Self::sleeps)
    }

    pub fn label(&self) -> &str {
        &self.label
    }

    /// When it does, which a stopwatch never does.
    pub fn ends(&self) -> f64 {
        match self.kind {
            Kind::Down { ends, .. } => ends,
            Kind::Up { .. } => f64::INFINITY,
        }
    }

    /// Seconds since it ended.
    pub fn late(&self, now: f64) -> f64 {
        now - self.ends()
    }

    /// As a line, with the seconds since 1970, which are `ahead` of its own.
    pub fn write(&self, ahead: f64) -> String {
        match self.kind {
            Kind::Down { ends, total, .. } => {
                let r =
                    self.rounds.unwrap_or(Rounds { work: 0, rest: 0, round: 0, resting: false });
                let Rounds { work, rest, round, resting } = r;
                let (ends, resting) = (ends + ahead, resting as u8);
                format!("down {ends:.1} {total} {work} {rest} {round} {resting} {}", self.label)
            }
            Kind::Up { since, held } => {
                let held = held.map_or("-".into(), |h| format!("{h:.1}"));
                format!("up {:.1} {held} {}", since + ahead, self.label)
            }
        }
    }

    pub fn parse(line: &str, now: f64, ahead: f64) -> Option<Self> {
        let number = |w: Option<&str>| w?.parse::<f64>().ok().filter(|n| n.is_finite());
        let (kind, rest) = line.split_once(' ')?;
        let (kind, rounds, label) = match kind {
            "down" => {
                let mut words = rest.splitn(7, ' ');
                let (ends, total) = (number(words.next())? - ahead, number(words.next())?);
                let mut count = || words.next()?.parse::<u32>().ok();
                let (work, rest, round, resting) = (count()?, count()?, count()?, count()? > 0);
                let rounds = (round > 0).then_some(Rounds { work, rest, round, resting });
                let total = total.max(1.0);
                // the clock of the PC may have changed since
                let ends = ends.min(now + total);
                (Kind::Down { ends, total, rang: false }, rounds, words.next()?)
            }
            "up" => {
                let mut words = rest.splitn(3, ' ');
                let since = (number(words.next())? - ahead).min(now);
                let held = words.next()?;
                let held = if held == "-" { None } else { Some(number(Some(held))?) };
                (Kind::Up { since, held }, None, words.next()?)
            }
            _ => return None,
        };
        Some(Self { label: label.into(), kind, rounds })
    }

    pub fn rang(&self) -> bool {
        matches!(self.kind, Kind::Down { rang: true, .. })
    }

    /// True once, when the time is up.
    pub fn ring(&mut self, now: f64) -> bool {
        match &mut self.kind {
            Kind::Down { ends, rang, .. } if !*rang && now >= *ends => {
                *rang = true;
                true
            }
            _ => false,
        }
    }

    /// Also works after it rang, for one more minute.
    pub fn add_minute(&mut self, now: f64) {
        match &mut self.kind {
            Kind::Down { ends, total, rang: false } => {
                (*ends, *total) = (*ends + 60., *total + 60.)
            }
            Kind::Down { ends, total, rang } => (*ends, *total, *rang) = (now + 60.0, 60.0, false),
            Kind::Up { .. } => {}
        }
    }

    /// Stops the stopwatch, or lets it go on.
    pub fn hold(&mut self, now: f64) {
        if let Kind::Up { since, held } = &mut self.kind {
            match held.take() {
                Some(at) => *since = now - at,
                None => *held = Some(now - *since),
            }
        }
    }

    pub fn face(&self, now: f64) -> Face {
        let (seconds, part, held) = match self.kind {
            Kind::Down { ends, total, .. } => {
                let left = (ends - now).clamp(0.0, total).ceil();
                (left, (left / total).min(1.0), false)
            }
            Kind::Up { since, held } => {
                let s = held.unwrap_or(now - since).max(0.0).floor();
                (s, s % 60.0 / 60.0, held.is_some())
            }
        };
        Face {
            text: clock(seconds as f32),
            part: part as f32,
            label: if self.rang() { "Time’s up".into() } else { self.label.clone() },
            stopwatch: self.is_stopwatch(),
            held,
            rang: self.rang(),
        }
    }

    /// Seconds until the face changes.
    pub fn changes_in(&self, now: f64) -> Option<f64> {
        match self.kind {
            Kind::Down { .. } => {
                let left = self.left(now)?;
                Some(left - (left.ceil() - 1.0).max(0.0))
            }
            Kind::Up { since, held: None } => Some(1.0 - (now - since).max(0.0).fract()),
            Kind::Up { .. } => None,
        }
    }
}

/// What a timer looks like at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub text: String,
    /// Of the ring, from 0 to 1.
    pub part: f32,
    pub label: String,
    pub stopwatch: bool,
    pub held: bool,
    pub rang: bool,
}

/// Something typed: `tea 5`, `90s`, `1h 20m pasta`, `5 Minuten Tee` or `4:30 eggs`. A
/// number alone means minutes. Returns what it's for and how many seconds.
pub fn parse(text: &str) -> Option<(String, f64)> {
    let (words, total, _) = scan(text);
    // `call Sam at 6 on weekends` isn't about six minutes either
    if !(1.0..=LONGEST).contains(&total) || is_unclear(text) {
        return None;
    }
    let mut label = words.join(" ");
    match label.chars().next() {
        Some(first) => {
            let rest = label.split_off(first.len_utf8());
            label = first.to_uppercase().chain(rest.chars()).collect();
        }
        None => label = "Timer".into(),
    }
    Some((label, total))
}

/// The words that don't say how long, the seconds of those that do, and whether they can
/// only be about that.
fn scan(text: &str) -> (Vec<&str>, f64, bool) {
    let words: Vec<&str> = text.split_whitespace().collect();
    let small: Vec<String> =
        words.iter().map(|w| w.trim_end_matches([',', '.', '!', ';']).to_lowercase()).collect();
    let (mut left, mut total, mut sure) = (Vec::new(), 0.0, false);
    let (mut i, mut timed) = (0, false);
    while i < words.len() {
        // the one in `1 hour and 30 minutes`
        let and = (timed && is(AND, &small[i])) as usize;
        let rest = &small[i + and..];
        let minutes = || amount(rest.first()?).filter(|(_, more)| more.is_empty());
        let found = rest.first().and_then(|w| colons(w)).map(|s| (s, 1, false));
        let found = found.or_else(|| long(rest));
        let found = found.or_else(|| minutes().map(|(n, _)| (n * MINUTE, 1, false)));
        timed = found.is_some();
        match found {
            Some((seconds, count, clear)) => {
                (total, sure, i) = (total + seconds, sure || clear, i + and + count)
            }
            None => {
                left.push(words[i]);
                i += 1;
            }
        }
    }
    (left, total, sure)
}

/// How many seconds the first of the words say together with a unit, as in `2,5 min`,
/// `1h30`, `half an hour` or `una hora y media`. How many words that are, and whether it
/// can't be anything else.
fn long(words: &[String]) -> Option<(f64, usize, bool)> {
    let word = |i: usize| words.get(i).map_or("", String::as_str);
    let one = |i: usize| is(ONE, word(i)) as usize;
    // `a half`, and where it ends
    let half = |i: usize| is(HALF, word(i + one(i))).then(|| i + one(i) + 1);
    // without a number, an `m` could be anything and a day is no timer
    let spelled =
        |i: usize| unit(word(i)).filter(|by| (MINUTE..=HOUR).contains(by) && word(i).len() > 2);

    let first = one(0);
    let dashed = word(first).split_once('-').filter(|(h, _)| is(HALF, h));
    if let Some(by) = dashed.and_then(|(_, u)| unit(u)) {
        return Some((by / 2.0, first + 1, true));
    }
    if let Some(at) = half(0) {
        let at = at + one(at);
        return Some((spelled(at)? / 2.0, at + 1, true));
    }
    let (seconds, by, at, sure) = if let Some((seconds, by)) = joined(word(0)) {
        (seconds, by, 1, true)
    } else {
        let number = amount(word(0)).filter(|(_, more)| more.is_empty()).map(|(n, _)| n);
        let many = number.or((first == 1).then_some(1.0))?;
        // `1 and a half hours`
        if is(AND, word(1))
            && let Some(at) = half(2)
            && let Some(by) = spelled(at)
        {
            return Some(((many + 0.5) * by, at + 1, true));
        }
        let by = if number.is_some() { unit(word(1)) } else { spelled(1) }?;
        (many * by, by, 2, number.is_some() && by <= HOUR)
    };
    // `an hour and a half`, but not `an hour and half a minute`
    let more = half(at + 1).filter(|_| is(AND, word(at)) && long(&words[at + 1..]).is_none());
    Some(more.map_or((seconds, at, sure), |end| (seconds + by / 2.0, end, true)))
}

/// `90s`, `2,5min`, `1h30` or `1h30m`, and the last unit in it.
fn joined(word: &str) -> Option<(f64, f64)> {
    let (mut rest, mut total, mut by) = (word, 0.0, 0.0);
    while !rest.is_empty() {
        let (number, more) = amount(rest)?;
        let (name, more) =
            more.split_at(more.find(|c: char| c.is_ascii_digit()).unwrap_or(more.len()));
        by = match name {
            "" if by == HOUR => MINUTE,
            "" if by == MINUTE => 1.0,
            _ => unit(name)?,
        };
        (total, rest) = (total + number * by, more);
    }
    (by > 0.0).then_some((total, by))
}

/// The number a word starts with, and what's behind that.
fn amount(word: &str) -> Option<(f64, &str)> {
    let end = word.find(|c: char| !c.is_ascii_digit() && c != '.' && c != ',');
    let (number, more) = word.split_at(end.unwrap_or(word.len()));
    Some((number.replace(',', ".").parse().ok()?, more))
}

/// `4:30` or `1:02:33`.
fn colons(word: &str) -> Option<f64> {
    let parts: Vec<_> = word.split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return None;
    }
    parts.iter().try_fold(0.0, |sum, p| {
        let digits = !p.is_empty() && p.len() <= 3 && p.bytes().all(|b| b.is_ascii_digit());
        Some(sum * 60.0 + p.parse::<f64>().ok().filter(|_| digits)?)
    })
}

fn unit(word: &str) -> Option<f64> {
    if is(SECONDS, word) {
        return Some(1.0);
    }
    UNITS.iter().find(|(all, _)| is(all, word)).map(|(_, by)| *by as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_a_sleep_timer() {
        let timer = |text| {
            let (label, seconds) = parse(text).unwrap();
            Timer::start(label, seconds, 0.0)
        };
        assert!(timer("sleep 30").sleeps() && timer("30 Sleep").sleeps());
        for text in ["Schlafen 30", "30 Minuten schlafen", "dormir 30", "dormir 1h30"] {
            assert!(timer(text).sleeps(), "{text}");
        }
        assert!(!timer("tea 5").sleeps() && !Timer::stopwatch(0.0).sleeps());
    }

    #[test]
    fn counts_down_and_rings_once() {
        let mut t = Timer::minutes(5, 100.0);
        assert_eq!(
            (t.face(100.0).text.as_str(), t.face(0.0).label.as_str()),
            ("5:00", "5 minute timer")
        );
        assert_eq!(t.face(100.4).text, "5:00");
        assert_eq!(t.face(160.0).text, "4:00");
        assert!((t.changes_in(100.4).unwrap() - 0.6).abs() < 1e-6);
        assert!((t.changes_in(100.0).unwrap() - 1.0).abs() < 1e-6);
        assert!(!t.ring(399.9));
        assert!(t.ring(400.0) && !t.ring(401.0) && t.rang());
        assert_eq!((t.face(450.0).text.as_str(), t.face(450.0).part), ("0:00", 0.0));
        assert_eq!((t.face(450.0).label.as_str(), t.changes_in(450.0)), ("Time’s up", None));
    }

    #[test]
    fn knows_what_is_surely_one() {
        for text in [
            "focus",
            "focus 50 10",
            "timer 5",
            "tea 5 min",
            "5min",
            "1h 30m",
            "1h30",
            "5 Minuten Tee",
            "10 minutos pasta",
            "1 heure",
            "2,5 min",
            "half an hour",
            "1 hour and 30 minutes",
        ] {
            assert!(Timer::is_meant(text) && Timer::read(text, [25, 5], 0.0).is_some(), "{text}");
        }
        for text in [
            "eggs 12",
            "12",
            "call Sam",
            "a talk of 5 min or so with Sam",
            "wait a minute",
            "half day off",
            "1 Tag Porto",
        ] {
            assert!(!Timer::is_meant(text), "{text}");
        }
    }

    #[test]
    fn a_time_alone_is_how_long() {
        // a Friday, at two in the afternoon
        let now = crate::day::calendar::days(2026, 12, 25) * 86_400 + 14 * 3600;
        let long = |text| Timer::is_long(text, &crate::day::remind::read(text, now).unwrap().what);
        for text in ["pasta 1h30", "4:30 eggs", "Pasta, 1h30", "1h30 pâtes", "1h30 pasta bake"] {
            assert!(long(text), "{text}");
        }
        for text in [
            "eggs at 4:30",
            "call Sam at 6",
            "4:30 pm eggs",
            "4:30pm eggs",
            "tomorrow 4:30 eggs",
            "eggs 4:30 every day",
            "remind me 4:30 eggs",
            "18:30 dinner",
            "dentiste 14h30",
        ] {
            assert!(!long(text), "{text}");
        }
    }

    #[test]
    fn focus_goes_round() {
        let mut t = Timer::read("focus", [25, 5], 0.0).unwrap();
        let mut now = 0.0;
        let mut told = Vec::new();
        for _ in 0..8 {
            assert!(t.follows(now).is_none());
            now += t.left(now).unwrap();
            assert!(t.ring(now));
            let (next, words) = t.follows(now).unwrap();
            told.push(words);
            t = next;
        }
        assert_eq!(told[..3], ["Break, 5 min", "Back to it, round 2", "Break, 5 min"]);
        assert_eq!(told[6..], ["Long break, 15 min", "Back to it, round 5"]);
        let left = |text| Timer::read(text, [25, 5], 0.0).unwrap().left(0.0).unwrap() / 60.0;
        assert_eq!((left("Focus 50"), left("focus 45 15"), left("tea 5")), (50.0, 45.0, 5.0));
        // more words make it an ordinary one
        let t = Timer::read("focus on taxes 30", [25, 5], 0.0).unwrap();
        assert!(t.rounds.is_none() && t.left(0.0) == Some(1800.0));
        assert_eq!(Timer::read("focus on it", [25, 5], 0.0), None);
    }

    #[test]
    fn a_minute_more() {
        let mut t = Timer::minutes(1, 0.0);
        t.add_minute(30.0);
        assert_eq!((t.left(30.0), t.face(30.0).part), (Some(90.0), 0.75));
        assert!(t.ring(120.0));
        t.add_minute(130.0);
        assert!(!t.rang() && t.left(130.0) == Some(60.0));
    }

    #[test]
    fn a_stopwatch_can_be_held() {
        let mut t = Timer::stopwatch(10.0);
        assert_eq!(t.face(75.5).text, "1:05");
        assert!((t.changes_in(75.5).unwrap() - 0.5).abs() < 1e-6);
        t.hold(80.0);
        assert_eq!((t.face(500.0).text.as_str(), t.changes_in(500.0)), ("1:10", None));
        t.hold(500.0);
        assert_eq!(t.face(501.0).text, "1:11");
        assert!(!t.ring(1e6) && t.left(20.0).is_none());
    }

    #[test]
    fn reads_what_people_type() {
        let says = |text: &str, label: &str, seconds: f64| {
            assert_eq!(parse(text), Some((label.to_owned(), seconds)), "{text}");
        };
        says("tea 5", "Tea", 300.0);
        says("5 tea", "Tea", 300.0);
        says("5", "Timer", 300.0);
        says("90s", "Timer", 90.0);
        says("1h 20m pasta bake", "Pasta bake", 4800.0);
        says("nap 1.5 hours", "Nap", 5400.0);
        says("4:30 eggs", "Eggs", 270.0);
        says("1:00:00", "Timer", 3600.0);
        says("über 2 min", "Über", 120.0);
        for text in ["", "tea", "0", "25h", "1:2:3:4", "5x", ":", "..", "1e9", "2 days", "1,2,3"] {
            assert_eq!(parse(text), None, "{text}");
        }
        // those are about a day, even if nobody knows which
        for text in ["call mom at 6 on weekends", "dentist 31 feb 9:30"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn reads_it_in_every_language() {
        for (text, label, minutes) in [
            ("1 Stunde", "Timer", 60.0),
            ("30 Sekunden", "Timer", 0.5),
            ("5 Minuten Tee", "Tee", 5.0),
            ("1 Stunde und 30 Minuten", "Timer", 90.0),
            ("eine halbe Stunde", "Timer", 30.0),
            ("halbe Stunde Kuchen", "Kuchen", 30.0),
            ("1 hora", "Timer", 60.0),
            ("10 minutos pasta", "Pasta", 10.0),
            ("30 segundos", "Timer", 0.5),
            ("1 hora y 30 minutos", "Timer", 90.0),
            ("media hora", "Timer", 30.0),
            ("una hora y media", "Timer", 90.0),
            ("1 heure", "Timer", 60.0),
            ("30 secondes", "Timer", 0.5),
            ("10 minutes pâtes", "Pâtes", 10.0),
            ("1 heure et 30 minutes", "Timer", 90.0),
            ("une demi-heure", "Timer", 30.0),
            ("1h et demie", "Timer", 90.0),
            ("half an hour", "Timer", 30.0),
            ("an hour and a half", "Timer", 90.0),
            ("1 and a half hours", "Timer", 90.0),
            ("an hour and half an hour", "Timer", 90.0),
            ("1 hour and 30 minutes", "Timer", 90.0),
            ("1 hour and 30 pasta", "Pasta", 90.0),
            ("fish and chips 10", "Fish and chips", 10.0),
            ("half marathon 30", "Half marathon", 30.0),
            ("2,5 min", "Timer", 2.5),
            ("1,5 h", "Timer", 90.0),
            ("1h30", "Timer", 90.0),
            ("1 h 30", "Timer", 90.0),
            ("1h30m pasta", "Pasta", 90.0),
            ("2m30", "Timer", 2.5),
            ("tea 5 min.", "Tea", 5.0),
        ] {
            assert_eq!(parse(text), Some((label.to_owned(), minutes * 60.0)), "{text}");
        }
    }
}
