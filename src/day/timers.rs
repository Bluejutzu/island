//! Several timers at once: which one shows, and how they're kept while the island is closed.

use crate::day::timer::Timer;

/// As many as fit on their page.
pub const MOST: usize = 5;
/// One that ended this many seconds ago still rings when the island is back.
const LATE: f64 = 600.0;

#[derive(Debug, Default)]
pub struct Timers {
    all: Vec<(u32, Timer)>,
    last: u32,
    /// The one someone looks at.
    picked: Option<u32>,
}

impl Timers {
    /// Those from the last time, and the names of those that ended too long ago to ring.
    /// `ahead` is how many seconds 1970 is before the start of `now`.
    pub fn parse(text: &str, now: f64, ahead: f64) -> (Self, Vec<String>) {
        let (mut timers, mut late) = (Self::default(), Vec::new());
        for t in text.lines().filter_map(|l| Timer::parse(l, now, ahead)) {
            if t.late(now) <= LATE {
                timers.add(t);
            } else if !t.sleeps() && !t.is_focus() {
                late.push(t.label().to_owned());
            }
        }
        (timers, late)
    }

    /// Those that rang are over.
    pub fn write(&self, ahead: f64) -> String {
        let runs = self.all.iter().filter(|(_, t)| !t.rang());
        runs.map(|(_, t)| t.write(ahead) + "\n").collect()
    }

    /// Takes the place of those that rang, and of another stopwatch, focus or sleep.
    /// `None` if there are too many.
    pub fn add(&mut self, timer: Timer) -> Option<u32> {
        self.all.retain(|(_, t)| !t.rang() && !t.is_like(&timer));
        if self.all.len() >= MOST {
            return None;
        }
        self.last += 1;
        self.all.push((self.last, timer));
        Some(self.last)
    }

    pub fn end(&mut self, id: u32) -> Option<Timer> {
        let i = self.all.iter().position(|(o, _)| *o == id)?;
        Some(self.all.remove(i).1)
    }

    pub fn clear(&mut self) {
        self.all.clear();
    }

    pub fn get(&self, id: u32) -> Option<&Timer> {
        self.all.iter().find(|(o, _)| *o == id).map(|(_, t)| t)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Timer> {
        self.all.iter_mut().find(|(o, _)| *o == id).map(|(_, t)| t)
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn is_full(&self) -> bool {
        self.all.len() >= MOST
    }

    pub fn has_focus(&self) -> bool {
        self.all.iter().any(|(_, t)| t.is_focus())
    }

    /// The first that rang.
    pub fn rang(&self) -> Option<u32> {
        self.all.iter().find(|(_, t)| t.rang()).map(|(id, _)| *id)
    }

    /// The next to end comes first, and a stopwatch last.
    pub fn order(&self) -> Vec<u32> {
        let mut all: Vec<_> = self.all.iter().collect();
        all.sort_by(|(_, a), (_, b)| a.ends().total_cmp(&b.ends()));
        all.into_iter().map(|(id, _)| *id).collect()
    }

    pub fn pick(&mut self, id: Option<u32>) {
        self.picked = id;
    }

    pub fn has_pick(&self) -> bool {
        self.picked.is_some_and(|id| self.get(id).is_some())
    }

    /// The one on show: whichever rings, then the picked one, then the next to end.
    pub fn current(&self) -> Option<u32> {
        let picked = self.picked.filter(|_| self.has_pick());
        self.rang().or(picked).or_else(|| self.order().first().copied())
    }

    pub fn others(&self) -> Vec<u32> {
        let current = self.current();
        self.order().into_iter().filter(|id| Some(*id) != current).collect()
    }

    pub fn stopwatch(&self) -> Option<u32> {
        self.all.iter().find(|(_, t)| t.is_stopwatch()).map(|(id, _)| *id)
    }

    /// Those whose time is up, each only once.
    pub fn ring(&mut self, now: f64) -> Vec<u32> {
        self.all.iter_mut().filter_map(|(id, t)| t.ring(now).then_some(*id)).collect()
    }

    /// Seconds until the next one rings.
    pub fn left(&self, now: f64) -> Option<f64> {
        self.all.iter().filter_map(|(_, t)| t.left(now)).min_by(f64::total_cmp)
    }

    /// Seconds until any of them looks different.
    pub fn changes_in(&self, now: f64) -> Option<f64> {
        self.all.iter().filter_map(|(_, t)| t.changes_in(now)).min_by(f64::total_cmp)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str, now: f64) -> Timer {
        Timer::read(text, [25, 5], now).unwrap()
    }

    #[test]
    fn the_next_to_end_shows() {
        let mut t = Timers::default();
        let watch = t.add(Timer::stopwatch(0.0)).unwrap();
        let pasta = t.add(read("pasta 10", 0.0)).unwrap();
        let tea = t.add(read("tea 5", 0.0)).unwrap();
        assert_eq!((t.order(), t.current()), (vec![tea, pasta, watch], Some(tea)));
        assert_eq!((t.left(60.0), t.stopwatch()), (Some(240.0), Some(watch)));
        t.pick(Some(pasta));
        assert_eq!((t.current(), t.others()), (Some(pasta), vec![tea, watch]));
        // one that rings goes first, and a pick that's gone doesn't count
        assert_eq!((t.ring(300.0), t.ring(301.0)), (vec![tea], vec![]));
        assert_eq!(t.current(), Some(tea));
        assert!(t.end(tea).is_some() && t.end(tea).is_none());
        assert_eq!(t.current(), Some(pasta));
        t.end(pasta);
        assert_eq!((t.current(), t.has_pick()), (Some(watch), false));
    }

    #[test]
    fn some_are_only_there_once() {
        let mut t = Timers::default();
        for text in ["focus", "focus 50 10", "sleep 30", "sleep 10", "tea 5", "tea 5"] {
            assert!(t.add(read(text, 0.0)).is_some(), "{text}");
        }
        t.add(Timer::stopwatch(0.0));
        t.add(Timer::stopwatch(9.0));
        assert!(t.len() == MOST && t.is_full() && t.has_focus());
        assert_eq!(t.add(read("eggs 7", 0.0)), None);
        assert_eq!(t.len(), MOST);
        // whatever rang makes room
        t.ring(300.0);
        assert!(t.add(read("eggs 7", 300.0)).is_some());
        assert_eq!((t.len(), t.rang()), (4, None));
    }

    #[test]
    fn they_are_still_there_later() {
        let mut t = Timers::default();
        for text in ["tea 5", "pasta bake 1h30", "focus 50 10", "sleep 4"] {
            t.add(read(text, 100.0));
        }
        t.add(Timer::stopwatch(100.0));
        // the island started at 1000, and again at 1200
        let text = t.write(1000.0);
        let (mut again, late) = Timers::parse(&text, 2.0, 1200.0);
        assert!(late.is_empty() && again.len() == 5);
        let faces = |t: &Timers, now| -> Vec<_> {
            t.order().iter().map(|id| t.get(*id).unwrap().face(now)).collect()
        };
        assert_eq!(faces(&again, 2.0), faces(&t, 202.0));
        assert_eq!(again.write(1200.0), text);
        // rounds go on
        let id = again.order()[2];
        again.ring(1e4);
        assert!(again.get(id).unwrap().follows(1e4).unwrap().1.starts_with("Break"));
        // those that rang are over
        assert_eq!(again.write(0.0).lines().count(), 1);

        // the sleep and the tea are long over, but only one of them is worth a word
        let (some, late) = Timers::parse(&text, 0.0, 2100.0);
        assert_eq!((some.len(), late), (3, vec!["Tea".to_string()]));
        // that one only just
        let (mut some, late) = Timers::parse(&text, 0.0, 1410.0);
        assert!(late.is_empty() && some.ring(0.0).len() == 2);
    }

    #[test]
    fn odd_lines_are_left_out() {
        for text in ["", "down", "down x 300 0 0 0 0 Tea", "up 5", "down inf 300 0 0 0 0 Tea"] {
            assert!(Timers::parse(text, 0.0, 0.0).0.is_empty(), "{text}");
        }
        // the clock of the PC went back
        let (t, _) = Timers::parse("down 99999 300 0 0 0 0 Tea", 0.0, 0.0);
        assert_eq!(t.left(0.0), Some(300.0));
    }
}
