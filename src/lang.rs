//! Everything the island says, in other languages. The code speaks English, and
//! what's drawn is looked up here just before: whole sentences first, then those
//! with something of yours in the middle.
//!
//! A file in `lang` has a line in English, the same in its own language below, and
//! an empty line after that. `{}` stands for whatever is there, in the same order.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// What the island speaks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Speech {
    #[default]
    English,
    German,
    Spanish,
    French,
}

static NOW: AtomicU8 = AtomicU8::new(0);
/// Whether that was chosen, instead of what Windows speaks.
static CHOSEN: AtomicBool = AtomicBool::new(false);
/// More than this is thrown away and starts over.
const MOST: usize = 3000;

impl Speech {
    pub const ALL: [Self; 4] = [Self::English, Self::German, Self::Spanish, Self::French];

    /// Windows' number for a language, of which only the main part counts.
    pub fn of(windows: u16) -> Self {
        match windows & 0x3ff {
            0x07 => Self::German,
            0x0a => Self::Spanish,
            0x0c => Self::French,
            _ => Self::English,
        }
    }

    /// What Windows calls it.
    pub fn code(self) -> &'static str {
        ["en-US", "de-DE", "es-ES", "fr-FR"][self as usize]
    }

    /// From now on, everywhere. Returns whether that's another one.
    pub fn speak(self, chosen: bool) -> bool {
        let other = CHOSEN.swap(chosen, Ordering::Relaxed) != chosen;
        other | (NOW.swap(self as u8, Ordering::Relaxed) != self as u8)
    }

    /// The one with this code, or the start of it.
    pub fn read(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| !code.is_empty() && s.code().starts_with(code))
    }

    pub fn chosen() -> bool {
        CHOSEN.load(Ordering::Relaxed)
    }

    pub fn now() -> Self {
        Self::ALL[NOW.load(Ordering::Relaxed) as usize % Self::ALL.len()]
    }

    fn table(self) -> Option<&'static Table> {
        static ALL: [OnceLock<Table>; 3] = [const { OnceLock::new() }; 3];
        let (i, text) = match self {
            Self::English => return None,
            Self::German => (0, include_str!("lang/de.txt")),
            Self::Spanish => (1, include_str!("lang/es.txt")),
            Self::French => (2, include_str!("lang/fr.txt")),
        };
        Some(ALL[i].get_or_init(|| Table::read(text)))
    }

    /// The words in this language, or as they are.
    pub fn say(self, words: &str) -> Cow<'_, str> {
        let found = self.table().and_then(|t| t.find(words, 0));
        found.map_or(Cow::Borrowed(words), Cow::Owned)
    }
}

/// The words in the language of the island, or as they are.
pub fn say(words: &str) -> Cow<'_, str> {
    thread_local! {
        static SAID: RefCell<(Speech, HashMap<String, Option<String>>)> = RefCell::default();
    }
    let speech = Speech::now();
    if speech == Speech::English || !words.contains(|c: char| c.is_ascii_alphabetic()) {
        return Cow::Borrowed(words);
    }
    // the same things are drawn over and over
    let found = SAID.with_borrow_mut(|(of, said)| {
        if *of != speech || said.len() > MOST {
            said.clear();
            *of = speech;
        }
        if let Some(known) = said.get(words) {
            return known.clone();
        }
        let found = match speech.say(words) {
            Cow::Owned(w) => Some(w),
            Cow::Borrowed(_) => None,
        };
        said.insert(words.into(), found.clone());
        found
    });
    found.map_or(Cow::Borrowed(words), Cow::Owned)
}

/// A line with a gap, and in it what someone else wrote, just as it is.
pub fn say_with(words: &str, theirs: &str) -> String {
    say(words).replacen("{}", theirs, 1)
}

/// The same for a line that ends with where that is, such as `, in shop`.
pub fn say_where(words: &str) -> String {
    match words.rsplit_once(", in ") {
        Some((what, place)) => format!("{}, {}", say(what), say_with("in {}", place)),
        None => say(words).into_owned(),
    }
}

/// A number with its point, which is a comma everywhere but in English.
pub fn decimal(number: &str) -> String {
    if Speech::now() == Speech::English { number.into() } else { number.replace('.', ",") }
}

/// The day of a month, which is counted from 0.
pub fn date(day: usize, month: usize) -> String {
    const MONTHS: [&str; 12] =
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let month = say(MONTHS.get(month).unwrap_or(&""));
    let dot = if Speech::now() == Speech::German { "." } else { "" };
    if month.is_empty() { String::new() } else { format!("{day}{dot} {month}") }
}

/// What's around the gaps in English, and all of it in the other language.
type Gaps = (Vec<&'static str>, &'static str);

struct Table {
    whole: HashMap<&'static str, &'static str>,
    /// Those with gaps, the longest first.
    gaps: Vec<Gaps>,
}

fn long(parts: &[&str]) -> usize {
    parts.iter().map(|p| p.len()).sum()
}

/// Lines and lists are put together with these. A comma can also be in a gap.
const APART: [&str; 3] = [" › ", "  ·  ", " · "];
const BETWEEN: [&str; 2] = [", ", ": "];

impl Table {
    fn read(text: &'static str) -> Self {
        let (mut whole, mut gaps) = (HashMap::new(), Vec::new());
        for (english, own) in pairs(text) {
            if english.contains("{}") {
                gaps.push((english.split("{}").collect::<Vec<_>>(), own));
            } else {
                whole.insert(english, own);
            }
        }
        gaps.sort_by_key(|(parts, _)| std::cmp::Reverse(long(parts)));
        Self { whole, gaps }
    }

    fn find(&self, words: &str, deep: u8) -> Option<String> {
        if let Some(own) = self.whole.get(words) {
            return Some((*own).into());
        }
        if deep > 3 {
            return None;
        }
        // those with next to nothing around the gap fit too much
        let few = self.gaps.partition_point(|(parts, _)| long(parts) > 4);
        self.apart(words, &APART, deep)
            .or_else(|| self.fitting(&self.gaps[..few], words, deep))
            .or_else(|| self.apart(words, &BETWEEN, deep))
            .or_else(|| self.fitting(&self.gaps[few..], words, deep))
    }

    fn fitting(&self, gaps: &[Gaps], words: &str, deep: u8) -> Option<String> {
        gaps.iter().find_map(|(parts, own)| {
            let mut found = fill(parts, words)?.into_iter();
            let mut out = String::new();
            for (i, part) in own.split("{}").enumerate() {
                if i > 0 {
                    // what's in a gap can have words of its own
                    let inside = found.next().unwrap_or_default();
                    out += &self.find(inside, deep + 1).unwrap_or_else(|| inside.into());
                }
                out += part;
            }
            Some(out)
        })
    }

    /// Each part on its own, if any of them is known.
    fn apart(&self, words: &str, signs: &[&str], deep: u8) -> Option<String> {
        signs.iter().filter(|s| words.contains(**s)).find_map(|sign| {
            let all: Vec<_> = words.split(sign).collect();
            let own: Vec<_> = all.iter().map(|w| self.find(w, deep + 1)).collect();
            let some = own.iter().any(Option::is_some);
            let own = own.into_iter().zip(all).map(|(o, w)| o.unwrap_or_else(|| w.into()));
            some.then(|| own.collect::<Vec<_>>().join(sign))
        })
    }
}

/// What's in the gaps between these parts, if the words are made like that.
fn fill<'a>(parts: &[&str], words: &'a str) -> Option<Vec<&'a str>> {
    let (first, rest) = parts.split_first()?;
    let (last, middle) = rest.split_last()?;
    let mut left = words.strip_prefix(first)?.strip_suffix(last)?;
    let mut found = Vec::with_capacity(rest.len());
    for part in middle {
        let at = left.find(part).filter(|at| *at > 0)?;
        found.push(&left[..at]);
        left = &left[at + part.len()..];
    }
    found.push(left);
    // nothing that's in a gap begins or ends with a space
    found.iter().all(|f| !f.is_empty() && f.trim() == *f).then_some(found)
}

/// A line in English and the same below it.
fn pairs(text: &'static str) -> impl Iterator<Item = (&'static str, &'static str)> {
    let mut lines = text.lines().filter(|l| !l.is_empty());
    std::iter::from_fn(move || Some((lines.next()?, lines.next()?)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "Weather\nWetter\n\nThe island\nDie Insel\n\n{} min ago\nvor {} Min.\n\n\
        {} wants to {}\n{} möchte {}\n\nrun commands\nBefehle ausführen\n\n{} ago\nseit {}\n";

    #[test]
    fn finds_whole_words_and_those_with_gaps() {
        let t = Table::read(TEXT);
        let find = |w: &str| t.find(w, 0);
        assert_eq!(find("Weather").as_deref(), Some("Wetter"));
        assert_eq!(find("5 min ago").as_deref(), Some("vor 5 Min."));
        assert_eq!(
            find("Claude wants to run commands").as_deref(),
            Some("Claude möchte Befehle ausführen")
        );
        assert_eq!(find("2 MB, 3 min ago, a.com").as_deref(), Some("2 MB, vor 3 Min., a.com"));
        assert_eq!(find("A · 5 min ago").as_deref(), Some("A · vor 5 Min."));
        assert_eq!((find("Weathers"), find(" min ago"), find("Song, artist")), (None, None, None));
    }

    #[test]
    fn follows_windows() {
        let of = [0x0407, 0x0c07, 0x080a, 0x040c, 0x0409, 0x0415].map(Speech::of);
        use Speech::*;
        assert_eq!(of, [German, German, Spanish, French, English, English]);
    }

    /// Every language knows the same, with everything in its place.
    #[test]
    fn no_language_lacks_anything() {
        let all =
            [include_str!("lang/de.txt"), include_str!("lang/es.txt"), include_str!("lang/fr.txt")];
        let known: Vec<Vec<&str>> =
            all.iter().map(|t| pairs(t).map(|(e, _)| e).collect()).collect();
        assert!(known[0].len() > 800, "{}", known[0].len());
        for (text, list) in all.iter().zip(&known) {
            assert_eq!(text.lines().count() % 3, 2, "a line too many or too few");
            for (a, b) in known[0].iter().zip(list) {
                assert_eq!(a, b);
            }
            assert_eq!(list.len(), known[0].len());
            for (english, own) in pairs(text) {
                assert_eq!(
                    english.matches("{}").count(),
                    own.matches("{}").count(),
                    "{english} is {own}"
                );
                assert!(!own.contains('\u{2014}') && own.trim() == own, "{own}");
            }
            let mut once = list.clone();
            once.sort_unstable();
            for two in once.windows(2) {
                assert_ne!(two[0], two[1], "that's there twice");
            }
        }
    }

    /// What the quick bar suggests to type is understood by it in every language.
    #[test]
    fn what_the_bar_suggests_works() {
        const WORDS: &str = "12*8, 5 km in miles, time in Tokyo, tea 5 min, call Sam at 6";
        let all =
            [include_str!("lang/de.txt"), include_str!("lang/es.txt"), include_str!("lang/fr.txt")];
        let own = all.iter().map(|t| pairs(t).find(|(e, _)| *e == WORDS).expect("has it").1);
        for words in own.chain([WORDS]) {
            let [sum, unit, time, timer, reminder] =
                words.split(", ").collect::<Vec<_>>().try_into().expect("five of them");
            assert_eq!(crate::sums::answer(sum, false).unwrap().value, "96");
            assert!(crate::sums::answer(unit, false).unwrap().shown.starts_with("3.10"), "{unit}");
            let town = crate::zones::asks(time).and_then(|t| crate::weather::search(t, 1).pop());
            assert_eq!(town.expect(time).zone, "Tokyo Standard Time", "{time}");
            assert!(crate::timer::Timer::is_meant(timer), "{timer}");
            assert!(crate::remind::read(reminder, 1_800_000_000).is_some(), "{reminder}");
        }
    }

    /// The same with what the calendar suggests.
    #[test]
    fn what_the_calendar_suggests_works() {
        use crate::remind::plan;
        const WORDS: &str = "Lunch tomorrow at 1";
        let all =
            [include_str!("lang/de.txt"), include_str!("lang/es.txt"), include_str!("lang/fr.txt")];
        let own = all.iter().map(|t| pairs(t).find(|(e, _)| *e == WORDS).expect("has it").1);
        let day = 20_600;
        let now = day * 86_400 + 9 * 3600;
        for words in own.chain([WORDS]) {
            let p = plan(words, now, day).expect(words);
            assert_eq!(p.start, (day + 1) * 86_400 + 13 * 3600, "{words}");
            assert!(!p.whole && !p.what.contains(' '), "{}", p.what);
        }
        // and what the README says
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
