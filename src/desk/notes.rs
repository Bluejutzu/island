//! Lines someone doesn't want to forget, until they're ticked off. Some come back by
//! themselves, at a time that's written behind them: `call Sam @ 2026-12-25 18:00`, or with `daily`,
//! `weekdays` or `weekly` after it. Voice notes are among them, with their sound in a file.

use crate::day::calendar::{date, days};
use crate::day::remind::Every;

/// More than this is a job for something larger.
pub const MOST: usize = 40;
pub const LONGEST: usize = 600;

/// Something that was said instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Voice {
    /// When that was, in milliseconds since 1970. Its file is called the same.
    pub id: u64,
    pub seconds: u32,
}

impl Voice {
    /// `voice:19b5f2e7a40 42`
    fn parse(line: &str) -> Option<Self> {
        let (id, seconds) = line.trim().strip_prefix("voice:")?.split_once(' ')?;
        let id = u64::from_str_radix(id, 16).ok().filter(|_| id.len() > 9)?;
        Some(Self { id, seconds: seconds.parse().ok()? })
    }
}

/// It's on a list somewhere else, and only looked at here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theirs {
    /// What it's called there.
    pub id: String,
    /// The day it's due, in days since 1970.
    pub due: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct Line {
    /// Empty if it's a voice note.
    pub text: String,
    pub voice: Option<Voice>,
    /// Ticked off, but still there, in case that was a slip.
    pub done: bool,
    /// When to say it again, as the clock on the wall shows it, in seconds since 1970.
    pub at: Option<i64>,
    /// It was said.
    pub rang: bool,
    pub every: Option<Every>,
    /// Tells it from another with the same words, as long as the island runs.
    pub id: u32,
    pub there: Option<Theirs>,
}

impl PartialEq for Line {
    fn eq(&self, o: &Self) -> bool {
        let all = |l: &Self| (l.done, l.at, l.rang, l.every, l.voice);
        self.text == o.text && all(self) == all(o)
    }
}

impl Line {
    fn new(text: &str, at: Option<i64>) -> Option<Self> {
        let words: Vec<_> = text.split_whitespace().collect();
        let text: String = words.join(" ").chars().take(LONGEST).collect();
        (!text.is_empty()).then_some(Self {
            text,
            voice: None,
            done: false,
            at,
            rang: false,
            every: None,
            id: 0,
            there: None,
        })
    }

    fn speak(voice: Voice) -> Self {
        let (text, voice) = (String::new(), Some(voice));
        Self { text, voice, done: false, at: None, rang: false, every: None, id: 0, there: None }
    }

    fn parse(line: &str) -> Option<Self> {
        if let Some(voice) = Voice::parse(line) {
            return Some(Self::speak(voice));
        }
        let timed = line.rsplit_once(" @ ").and_then(|(text, when)| {
            let (when, rang) = match when.trim().strip_suffix('!') {
                Some(w) => (w.trim(), true),
                None => (when.trim(), false),
            };
            let every = when.rsplit(' ').next().and_then(Every::read);
            let when = every.map_or(when, |e| when.trim_end_matches(e.word()).trim());
            Some(Self { rang, every, ..Self::new(text, read(when))? }).filter(|l| l.at.is_some())
        });
        timed.or_else(|| Self::new(line, None))
    }

    fn write(&self) -> String {
        if let Some(v) = self.voice {
            return format!("voice:{:x} {}\n", v.id, v.seconds);
        }
        let Some(at) = self.at else { return format!("{}\n", self.text) };
        let ((y, m, d), t) = (date(at.div_euclid(86_400)), at.rem_euclid(86_400));
        let (hour, minute, second) = (t / 3600, t / 60 % 60, t % 60);
        let again = self.every.map(|e| format!(" {}", e.word())).unwrap_or_default();
        let end = if self.rang { format!("{again} !") } else { again };
        let second = if second > 0 { format!(":{second:02}") } else { String::new() };
        format!("{} @ {y}-{m:02}-{d:02} {hour:02}:{minute:02}{second}{end}\n", self.text)
    }

    /// It's still to come.
    pub fn waits(&self) -> bool {
        self.at.is_some() && !self.rang && !self.done
    }
}

/// `2026-12-25 18:00`
fn read(when: &str) -> Option<i64> {
    let (day, time) = when.split_once(' ')?;
    let numbers = |s: &str, by| s.split(by).map(|p| p.parse().ok()).collect::<Option<Vec<i64>>>();
    let (day, time) = (numbers(day, '-')?, numbers(time, ':')?);
    let ([y, m, d], [hour, minute, second @ ..]) = (&day[..], &time[..]) else { return None };
    let second = second.first().unwrap_or(&0);
    let fits = (1970..=9999).contains(y)
        && (1..=12).contains(m)
        && (1..=31).contains(d)
        && (0..24).contains(hour)
        && [minute, second].iter().all(|v| (0..60).contains(*v));
    fits.then(|| days(*y, *m, *d) * 86_400 + hour * 3600 + minute * 60 + second)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notes(Vec<Line>);

impl Notes {
    /// One on each line, as anyone would write them.
    pub fn parse(text: &str) -> Self {
        let mut new = Self::default();
        let lines = text.trim_start_matches('\u{feff}').lines();
        // the newest is added last, and comes first
        lines.collect::<Vec<_>>().into_iter().rev().for_each(|l| _ = new.put(Line::parse(l)));
        new
    }

    pub fn write(&self) -> String {
        self.0.iter().filter(|l| !l.done && l.there.is_none()).map(Line::write).collect()
    }

    /// Whether there's no room for another one.
    pub fn is_full(&self) -> bool {
        self.0.iter().filter(|l| l.there.is_none()).count() >= MOST
    }

    /// What's on the list somewhere else now, behind your own, the next one due first.
    pub fn bring(&mut self, mut all: Vec<(String, Theirs)>) {
        all.sort_by_key(|(_, t)| t.due.unwrap_or(i64::MAX));
        let (was, own) = std::mem::take(&mut self.0).into_iter().partition(|l| l.there.is_some());
        self.0 = own;
        let mut was: Vec<Line> = was;
        let mut next = self.0.iter().chain(&was).map(|l| l.id).max().unwrap_or(0) + 1;
        for (text, there) in all {
            let Some(new) = Line::new(&text, None) else { continue };
            let same = |l: &Line| l.there.as_ref().is_some_and(|t| t.id == there.id);
            let before = was.iter().position(same).map(|i| was.remove(i));
            let (id, done) = before.map_or((next, false), |l| (l.id, l.done));
            next += (id == next) as u32;
            self.0.push(Line { id, done, there: Some(there), ..new });
        }
        // what was just ticked off stays until someone looks away
        self.0.extend(was.into_iter().filter(|l| l.done));
    }

    /// Whether there was anything to add, and room for it.
    pub fn add(&mut self, text: &str) -> bool {
        self.put(Line::new(text, None))
    }

    /// The same, to say again then.
    pub fn remind(&mut self, text: &str, at: i64, every: Option<Every>) -> bool {
        self.put(Line::new(text, Some(at)).map(|l| Line { every, ..l }))
    }

    /// What was said already isn't turned down.
    pub fn speak(&mut self, voice: Voice) {
        self.put(Some(Line::speak(voice)));
    }

    fn put(&mut self, line: Option<Line>) -> bool {
        let Some(mut line) = line.filter(|l| l.voice.is_some() || !self.is_full()) else {
            return false;
        };
        line.id = self.0.iter().map(|l| l.id).max().unwrap_or(0) + 1;
        self.0.insert(0, line);
        true
    }

    /// Those whose time has come, once each.
    pub fn ring(&mut self, now: i64) -> Vec<Line> {
        let due = |l: &&mut Line| l.waits() && l.at.is_some_and(|at| at <= now);
        let ring = |l: &mut Line| {
            let now_due = Line { rang: true, ..l.clone() };
            match (l.every, l.at) {
                (Some(e), Some(at)) => l.at = Some(e.next(at, now)),
                _ => l.rang = true,
            }
            now_due
        };
        self.0.iter_mut().filter(due).map(ring).collect()
    }

    /// Says it again later.
    pub fn later(&mut self, i: usize, at: i64) {
        if let Some(l) = self.0.get_mut(i) {
            (l.at, l.rang, l.done) = (Some(at), false, false);
        }
    }

    /// What's said next.
    pub fn next(&self) -> Option<&Line> {
        self.0.iter().filter(|l| l.waits()).min_by_key(|l| l.at)
    }

    pub fn all(&self) -> &[Line] {
        &self.0
    }

    pub fn open(&self) -> impl Iterator<Item = &Line> {
        self.0.iter().filter(|l| !l.done)
    }

    pub fn tick(&mut self, i: usize) {
        if let Some(l) = self.0.get_mut(i) {
            l.done = !l.done;
        }
    }

    /// Those that are done leave. True if there were any.
    pub fn sweep(&mut self) -> bool {
        let before = self.0.len();
        self.0.retain(|l| !l.done);
        self.0.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_words_twice_ring_twice() {
        let mut n = Notes::default();
        assert!(n.remind("tea", 60, None) && n.remind("tea", 60, None));
        let ids: Vec<_> = n.ring(60).iter().map(|l| l.id).collect();
        assert!(ids.len() == 2 && ids[0] != ids[1]);
        assert_eq!(n.all()[0].id, ids[0]);
    }

    #[test]
    fn stay_until_they_are_ticked_off() {
        let mut n = Notes::default();
        assert!(n.add("  buy   milk\n") && n.add("call Sam") && !n.add(" \t "));
        assert_eq!(n.open().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["call Sam", "buy milk"]);
        assert_eq!(Notes::parse(&n.write()), n);
        n.tick(1);
        assert_eq!((n.all().len(), n.write().as_str()), (2, "call Sam\n"));
        n.tick(1);
        assert!(!n.sweep());
        n.tick(1);
        assert!(n.sweep() && n.all().len() == 1);
        n.tick(7);
    }

    #[test]
    fn some_are_on_a_list_somewhere_else() {
        let task = |id: &str, due| (format!("do {id}"), Theirs { id: id.into(), due });
        let texts = |n: &Notes| n.all().iter().map(|l| l.text.clone()).collect::<Vec<_>>();
        let mut n = Notes::default();
        n.add("buy milk");
        n.bring(vec![task("a", None), task("b", Some(9)), task("c", Some(7))]);
        assert_eq!(texts(&n), ["buy milk", "do c", "do b", "do a"]);
        // they're never saved here, and take nobody's place
        assert_eq!(n.write(), "buy milk\n");
        n.tick(1);
        let ids: Vec<_> = n.all().iter().map(|l| l.id).collect();
        n.add("call Sam");
        n.bring(vec![task("b", Some(9)), task("a", None)]);
        assert_eq!(texts(&n), ["call Sam", "buy milk", "do b", "do a", "do c"]);
        assert!(n.all()[4].done && n.all()[3].id == ids[3] && n.all()[4].id == ids[1]);
        // it may not have heard of it yet
        n.bring(vec![task("c", Some(7))]);
        assert!(n.all()[2].done && n.sweep());
        n.bring(Vec::new());
        assert_eq!(texts(&n), ["call Sam", "buy milk"]);
        n.bring((0..90).map(|i| task(&i.to_string(), None)).collect());
        assert!(!n.is_full() && n.add("one more"));
    }

    #[test]
    fn some_come_back_by_themselves() {
        let at = days(2026, 12, 25) * 86_400 + 18 * 3600;
        let mut n = Notes::default();
        assert!(
            n.add("buy milk") && n.remind("call Sam", at, None) && n.remind("tea", at - 53, None)
        );
        let text = "tea @ 2026-12-25 17:59:07\ncall Sam @ 2026-12-25 18:00\nbuy milk\n";
        assert_eq!(n.write(), text);
        assert_eq!(Notes::parse(text), n);
        assert_eq!(n.next().unwrap().text, "tea");
        assert_eq!(n.ring(at - 100), []);
        assert_eq!(n.ring(at - 50).len(), 1);
        assert_eq!(n.ring(at)[0].text, "call Sam");
        assert!(n.ring(at + 9).is_empty() && n.next().is_none());
        assert!(
            n.write().starts_with("tea @ 2026-12-25 17:59:07 !\ncall Sam @ 2026-12-25 18:00 !")
        );
        assert_eq!(Notes::parse(&n.write()), n);
        n.later(1, at + 600);
        assert_eq!(n.next().unwrap().at, Some(at + 600));
        n.tick(1);
        assert!(n.ring(at + 900).is_empty());
        let mut n = Notes::default();
        n.remind("trash", at, Some(Every::Week));
        assert_eq!(n.write(), "trash @ 2026-12-25 18:00 weekly\n");
        assert_eq!(Notes::parse(&n.write()), n);
        assert_eq!(n.ring(at + 9 * 86_400)[0].at, Some(at));
        assert!(n.ring(at + 9 * 86_400).is_empty());
        assert_eq!(n.write(), "trash @ 2027-01-08 18:00 weekly\n");
    }

    #[test]
    fn some_were_spoken() {
        let voice = Voice { id: 1_766_840_400_000, seconds: 42 };
        let mut n = Notes::default();
        n.add("buy milk");
        n.speak(voice);
        assert_eq!(n.write(), "voice:19b5fe4f880 42\nbuy milk\n");
        assert_eq!(Notes::parse(&n.write()), n);
        assert_eq!(n.all()[0].voice, Some(voice));
        for text in ["voice: a deep one", "voice:12 3", "voice:19b5fe4f880", "voice:19b5fe4f880 x"]
        {
            assert_eq!(Notes::parse(text).all()[0].text, text);
        }
        // one that's said while the list fills up still has its place
        let mut n = Notes::parse(&"x\n".repeat(MOST));
        n.speak(voice);
        assert_eq!((n.all().len(), n.all()[0].voice), (MOST + 1, Some(voice)));
        assert_eq!(Notes::parse(&n.write()), n);
    }

    #[test]
    fn what_only_looks_like_a_time_is_text() {
        for text in ["mail sam @ home", "x @ 2026-13-25 18:00", "x @ 2026-12-25", "x @ 1 2", "a @ "]
        {
            let n = Notes::parse(text);
            assert_eq!((n.all()[0].text.as_str(), n.all()[0].at), (text.trim(), None));
        }
        assert!(Notes::parse(" @ 2026-12-25 18:00").all()[0].at.is_none());
    }

    #[test]
    fn there_is_an_end_to_them() {
        let mut n = Notes::parse(&"x\n\n".repeat(200));
        assert_eq!(n.all().len(), MOST);
        assert!(!n.add("one more"));
        let mut n = Notes::default();
        n.add(&"é".repeat(LONGEST + 100));
        assert_eq!(n.all()[0].text.chars().count(), LONGEST);
    }
}
