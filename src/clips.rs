//! The last few things that were copied, only while the island runs.

use crate::clip::{self, Clip};

pub const MOST: usize = 12;
/// Larger ones aren't something to go back to.
const LONGEST: usize = 100_000;
const SHOWN: usize = 120;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clips(Vec<String>);

impl Clips {
    /// The newest comes first, and each is there only once.
    pub fn add(&mut self, text: &str) {
        if text.trim().is_empty() || text.len() > LONGEST {
            return;
        }
        self.0.retain(|t| t != text);
        self.0.insert(0, text.into());
        self.0.truncate(MOST);
    }

    pub fn all(&self) -> &[String] {
        &self.0
    }

    pub fn remove(&mut self, i: usize) {
        if i < self.0.len() {
            self.0.remove(i);
        }
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

/// What a line has room for, and what it is.
pub fn says(text: &str) -> (String, String) {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut short: String = line.chars().take(SHOWN).collect();
    if short.len() < line.len() {
        short.push('…');
    }
    let lines = text.trim().lines().count();
    let about = match clip::read(text) {
        Some(Clip::Colour(_)) => "Colour".into(),
        Some(Clip::Link(site, _)) => format!("Link to {site}"),
        None if lines > 1 => format!("{lines} lines"),
        None => match text.trim().chars().count() {
            1 => "1 character".into(),
            n => format!("{n} characters"),
        },
    };
    (short, about)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_come_first() {
        let mut c = Clips::default();
        ["a", "b", " ", "a"].iter().for_each(|t| c.add(t));
        assert_eq!(c.all(), ["a", "b"]);
        c.remove(5);
        c.remove(0);
        assert_eq!(c.all(), ["b"]);
        (0..40).for_each(|i| c.add(&i.to_string()));
        assert_eq!((c.all().len(), c.all()[0].as_str()), (MOST, "39"));
        c.add(&"x".repeat(LONGEST + 1));
        assert_eq!(c.all()[0], "39");
        c.clear();
        assert!(c.all().is_empty());
    }

    #[test]
    fn a_line_says_what_it_is() {
        let of = |t: &str| says(t);
        assert_eq!(of("#ff8800"), ("#ff8800".into(), "Colour".into()));
        assert_eq!(of("https://example.com/a").1, "Link to example.com");
        assert_eq!(of("one\n  two\n"), ("one two".into(), "2 lines".into()));
        assert_eq!(of("héllo").1, "5 characters");
        assert!(of(&"ab ".repeat(100)).0.ends_with('…'));
    }
}
