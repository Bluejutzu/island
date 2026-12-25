//! Lines someone doesn't want to forget, until they're ticked off.

/// More than this is a job for something larger.
pub const MOST: usize = 40;
pub const LONGEST: usize = 160;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub text: String,
    /// Ticked off, but still there, in case that was a slip.
    pub done: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Notes(Vec<Line>);

impl Notes {
    /// One on each line, as anyone would write them.
    pub fn parse(text: &str) -> Self {
        let mut new = Self::default();
        let lines = text.trim_start_matches('\u{feff}').lines();
        // the newest is added last, and comes first
        lines.collect::<Vec<_>>().into_iter().rev().for_each(|l| _ = new.add(l));
        new
    }

    pub fn write(&self) -> String {
        self.open().map(|l| format!("{l}\n")).collect()
    }

    /// Whether there was anything to add, and room for it.
    pub fn add(&mut self, text: &str) -> bool {
        let words: Vec<_> = text.split_whitespace().collect();
        let text: String = words.join(" ").chars().take(LONGEST).collect();
        if text.is_empty() || self.0.len() >= MOST {
            return false;
        }
        self.0.insert(0, Line { text, done: false });
        true
    }

    pub fn all(&self) -> &[Line] {
        &self.0
    }

    pub fn open(&self) -> impl Iterator<Item = &str> {
        self.0.iter().filter(|l| !l.done).map(|l| l.text.as_str())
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
    fn stay_until_they_are_ticked_off() {
        let mut n = Notes::default();
        assert!(n.add("  buy   milk\n") && n.add("call Sam") && !n.add(" \t "));
        assert_eq!(n.open().collect::<Vec<_>>(), ["call Sam", "buy milk"]);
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
    fn there_is_an_end_to_them() {
        let mut n = Notes::parse(&"x\n\n".repeat(200));
        assert_eq!(n.all().len(), MOST);
        assert!(!n.add("one more"));
        let mut n = Notes::default();
        n.add(&"é".repeat(500));
        assert_eq!(n.all()[0].text.chars().count(), LONGEST);
    }
}
