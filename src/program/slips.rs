//! Cards that scripts fill through the `island` command, each with a page of its own.

use crate::pc::marks::Logo;
use crate::program::talk::clean;

/// The most lines on one of them, and the most of them there are.
pub const LINES: usize = 8;
pub const SLIPS: usize = 12;
const WORDS: usize = 40;

/// Such as `Disk`, `91 %` and how full its bar is, from 0 to 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub name: String,
    pub value: String,
    pub part: Option<f32>,
}

impl Line {
    /// As it's typed: `Disk|91 %|91`.
    pub fn read(text: &str) -> Option<Self> {
        let mut words = text.splitn(3, '|').map(|w| clean(w, WORDS));
        let (name, value) = (words.next()?, words.next().unwrap_or_default());
        let part = match words.next().filter(|p| !p.is_empty()) {
            Some(p) => {
                let part: f32 = p.trim_end_matches('%').trim().parse().ok()?;
                Some(part).filter(|p| (0.0..=100.0).contains(p)).map(|p| p / 100.0).map(Some)?
            }
            None => None,
        };
        (!name.is_empty()).then_some(Self { name, value, part })
    }

    pub fn write(&self) -> String {
        let part = self.part.map(|p| (p * 100.0).to_string()).unwrap_or_default();
        format!("{}|{}|{part}", self.name, self.value)
    }
}

/// What a script says at once. Said again, it replaces what was there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slip {
    pub id: String,
    pub title: String,
    pub lines: Vec<Line>,
    /// Where its globe goes.
    pub link: String,
    /// After so many minutes without news it goes by itself.
    pub lasts: Option<u32>,
    pub logo: Option<Logo>,
}

/// Only sites, as anything else could start a program.
pub fn is_site(link: &str) -> bool {
    let site = link.strip_prefix("https://").or_else(|| link.strip_prefix("http://"));
    site.is_some_and(|s| !s.is_empty()) && !link.contains(|c: char| c.is_whitespace() || c == '"')
}

/// All of them, in the order they came. Nothing of it is saved.
#[derive(Clone, Debug, Default)]
pub struct Slips {
    /// With when someone last spoke of it, in seconds since 1970.
    all: Vec<(Slip, i64)>,
    /// The one on the page.
    at: usize,
}

impl Slips {
    /// Whether there was room for it.
    pub fn hear(&mut self, slip: Slip, now: i64) -> bool {
        let full = self.all.len() >= SLIPS;
        match self.all.iter_mut().find(|(s, _)| s.id == slip.id) {
            Some(old) => *old = (slip, now),
            None if full => return false,
            None => self.all.push((slip, now)),
        }
        true
    }

    pub fn has(&self, id: &str) -> bool {
        self.all.iter().any(|(s, _)| s.id == id)
    }

    pub fn drop(&mut self, id: &str) {
        self.keep(|s, _| s.id != id);
    }

    pub fn forget(&mut self, now: i64) {
        self.keep(|s, heard| s.lasts.is_none_or(|m| now - heard < i64::from(m) * 60));
    }

    /// The one that's looked at stays so if others go.
    fn keep(&mut self, stays: impl Fn(&Slip, i64) -> bool) {
        let before = self.all.iter().take(self.at).filter(|(s, at)| stays(s, *at)).count();
        self.all.retain(|(s, at)| stays(s, *at));
        self.at = before.min(self.all.len().saturating_sub(1));
    }

    pub fn all(&self) -> impl Iterator<Item = &Slip> {
        self.all.iter().map(|(s, _)| s)
    }

    pub fn count(&self) -> usize {
        self.all.len()
    }

    /// The one on the page, and when it was last spoken of.
    pub fn open(&self) -> Option<&(Slip, i64)> {
        self.all.get(self.at)
    }

    pub fn turn(&mut self, next: bool) {
        let n = self.all.len().max(1);
        self.at = (self.at + if next { 1 } else { n - 1 }) % n;
    }

    /// What fits on the overview: the lines of the only one, or the first of each.
    pub fn short(&self, most: usize) -> Vec<Line> {
        match self.all.as_slice() {
            [(one, _)] => one.lines.iter().take(most).cloned().collect(),
            all => {
                let first = |(s, _): &(Slip, i64)| Line {
                    name: s.title.clone(),
                    ..s.lines.first().cloned().unwrap_or_default()
                };
                all.iter().take(most).map(first).collect()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slip(id: &str, lines: &[&str], lasts: Option<u32>) -> Slip {
        let lines = lines.iter().filter_map(|l| Line::read(l)).collect();
        Slip { id: id.into(), title: id.to_uppercase(), lines, lasts, ..Slip::default() }
    }

    #[test]
    fn reads_a_line() {
        let line = |name: &str, value: &str, part| {
            Some(Line { name: name.into(), value: value.into(), part })
        };
        assert_eq!(Line::read("Disk|91 %|91"), line("Disk", "91 %", Some(0.91)));
        assert_eq!(Line::read("Disk | 91 % | 91% "), line("Disk", "91 %", Some(0.91)));
        assert_eq!(Line::read("Backup|last night"), line("Backup", "last night", None));
        assert_eq!(Line::read("All good"), line("All good", "", None));
        for bad in ["", "|x", "Disk|x|much", "Disk|x|900", "Disk|x|NaN", "Disk|x|-1"] {
            assert_eq!(Line::read(bad), None, "{bad}");
        }
        for text in ["Disk|91 %|25", "All good"] {
            let l = Line::read(text);
            assert_eq!(Line::read(&l.as_ref().unwrap().write()), l);
        }
    }

    #[test]
    fn only_goes_to_sites() {
        assert!(is_site("https://example.com/a?b=c") && is_site("http://192.168.0.2:8080"));
        for bad in ["", "https://", "file:///c:/x.exe", "calc.exe", "https://a b", "https://a\"b"] {
            assert!(!is_site(bad), "{bad}");
        }
    }

    #[test]
    fn keeps_its_place_while_others_come_and_go() {
        let mut all = Slips::default();
        for id in ["a", "b", "c"] {
            assert!(all.hear(slip(id, &["x|1", "y|2"], (id == "a").then_some(5)), 0));
        }
        let open = |all: &Slips| all.open().map(|(s, _)| s.id.clone()).unwrap_or_default();
        all.turn(true);
        assert_eq!(open(&all), "b");
        // the first is never spoken of again
        all.forget(299);
        assert_eq!((all.count(), open(&all).as_str()), (3, "b"));
        all.forget(300);
        assert_eq!((all.count(), open(&all).as_str()), (2, "b"));
        all.turn(false);
        assert_eq!(open(&all), "c");
        all.drop("c");
        assert_eq!(open(&all), "b");
        all.drop("b");
        assert!(all.open().is_none());
        all.turn(true);
    }

    #[test]
    fn says_it_again_instead_of_twice() {
        let mut all = Slips::default();
        assert!(all.hear(slip("a", &["x|1", "y|2", "z|3", "q|4"], None), 0));
        assert!(all.hear(slip("a", &["x|7", "y|2", "z|3", "q|4"], None), 9));
        assert_eq!((all.count(), all.short(3)[0].value.as_str()), (1, "7"));
        assert_eq!(all.short(3).len(), 3);
        // of several, each has one line
        assert!(all.hear(slip("b", &["up"], None), 9));
        let names: Vec<_> = all.short(3).into_iter().map(|l| (l.name, l.value)).collect();
        assert_eq!(names, [("A".into(), "7".into()), ("B".into(), String::new())]);
        for i in 0..SLIPS {
            all.hear(slip(&i.to_string(), &["x"], None), 9);
        }
        assert_eq!(all.count(), SLIPS);
        assert!(!all.hear(slip("more", &["x"], None), 9) && all.hear(slip("a", &["x"], None), 9));
    }
}
