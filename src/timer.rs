//! A countdown or a stopwatch.

use crate::song::clock;

const LONGEST: f64 = 24.0 * 3600.0;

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
        let number = |w: &str| w.parse::<f64>().is_ok();
        let timed = |w: &String| {
            let split = w.find(|c: char| c.is_alphabetic()).unwrap_or(w.len());
            number(&w[..split]) && unit(&w[split..]).is_some()
        };
        let apart = words.windows(2).any(|w| number(&w[0]) && unit(&w[1]).is_some());
        words.len() <= 4 && (named || apart || words.iter().any(timed))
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
        self.label.eq_ignore_ascii_case("sleep") && !self.is_stopwatch()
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

/// Something typed: `tea 5`, `90s`, `1h 20m pasta` or `4:30 eggs`. A number
/// alone means minutes. Returns what it's for and how many seconds.
pub fn parse(text: &str) -> Option<(String, f64)> {
    let (mut words, mut total) = (Vec::new(), 0.0);
    let mut parts = text.split_whitespace().peekable();
    while let Some(word) = parts.next() {
        if let Some(seconds) = colons(word) {
            total += seconds;
            continue;
        }
        let digits = word.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(word.len());
        let (number, end) = word.split_at(digits);
        let Ok(number) = number.parse::<f64>() else {
            words.push(word);
            continue;
        };
        if !end.is_empty() {
            match unit(end) {
                Some(by) => total += number * by,
                None => words.push(word),
            }
        } else if let Some(by) = parts.peek().and_then(|w| unit(w)) {
            total += number * by;
            parts.next();
        } else {
            total += number * 60.0;
        }
    }
    if !(1.0..=LONGEST).contains(&total) {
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
    match word.to_lowercase().as_str() {
        "s" | "sec" | "secs" | "second" | "seconds" => Some(1.0),
        "m" | "min" | "mins" | "minute" | "minutes" => Some(60.0),
        "h" | "hr" | "hrs" | "hour" | "hours" => Some(3600.0),
        _ => None,
    }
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
        for text in ["focus", "focus 50 10", "timer 5", "tea 5 min", "5min", "1h 30m"] {
            assert!(Timer::is_meant(text) && Timer::read(text, [25, 5], 0.0).is_some(), "{text}");
        }
        for text in ["eggs 12", "12", "call Sam", "a talk of 5 min or so with Sam"] {
            assert!(!Timer::is_meant(text), "{text}");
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
        for text in ["", "tea", "0", "25h", "1:2:3:4", "5x", ":", "..", "1e9"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }
}
