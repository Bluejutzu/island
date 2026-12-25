//! Going along with the pointer from screen to screen.

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Roam {
    leaves: bool,
}

impl Roam {
    /// Whether to go over now. `other` is whether the pointer is on another
    /// screen, `busy` whether anybody needs the island on this one, and `shown`
    /// whether any of it can still be seen here.
    pub fn look(&mut self, other: bool, busy: bool, shown: bool) -> bool {
        // it has to be out of sight first, however long that takes
        self.leaves = other && !busy && shown;
        other && !shown
    }

    /// On its way off this screen, so it has to stay hidden.
    pub fn leaves(&self) -> bool {
        self.leaves
    }

    pub fn stay(&mut self) {
        self.leaves = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An island that takes a while to hide, and looks for the pointer now and then.
    struct Screens {
        roam: Roam,
        on: usize,
        /// How much of it can be seen, in steps.
        seen: u32,
        turns: u32,
        rises: bool,
    }

    const HIDES: u32 = 40;

    impl Screens {
        fn new() -> Self {
            Self { roam: Roam::default(), on: 0, seen: HIDES, turns: 0, rises: true }
        }

        fn run(&mut self, steps: u32, every: u32, pointer: usize, busy: bool) {
            for i in 0..steps {
                if i % every == 0 && self.roam.look(pointer != self.on, busy, self.seen > 0) {
                    self.on = pointer;
                }
                let rises = !self.roam.leaves();
                self.turns += (rises != self.rises) as u32;
                self.rises = rises;
                self.seen = if rises { (self.seen + 1).min(HIDES) } else { self.seen - 1 };
                if self.seen == 0 && self.roam.look(pointer != self.on, busy, false) {
                    self.on = pointer;
                }
            }
        }
    }

    #[test]
    fn it_goes_over_once_and_stays() {
        // it looks many times while it hides, or only once
        for every in [1, 7, 30, 200] {
            let mut s = Screens::new();
            s.run(600, every, 1, false);
            assert_eq!((s.on, s.seen, s.turns), (1, HIDES, 2), "{every}");
            s.run(600, every, 1, false);
            assert_eq!(s.turns, 2);
            s.run(600, every, 0, false);
            assert_eq!((s.on, s.seen, s.turns), (0, HIDES, 4), "{every}");
        }
    }

    #[test]
    fn it_waits_for_whoever_needs_it() {
        let mut s = Screens::new();
        s.run(600, 30, 1, true);
        assert_eq!((s.on, s.seen, s.turns), (0, HIDES, 0));
        // and turns round when the pointer does
        s.run(20, 5, 1, false);
        assert!(s.seen < HIDES);
        s.run(100, 5, 0, false);
        assert_eq!((s.on, s.seen, s.turns), (0, HIDES, 2));
    }
}
