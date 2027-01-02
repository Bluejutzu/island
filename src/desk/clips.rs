//! The last things that were copied, only while the island runs. Those that are pinned stay.

use crate::desk::clip::{self, Clip as Read};
use crate::desk::snippets::{line, plain};

/// Pinned ones aren't counted.
pub const MOST: usize = 50;
pub const PICTURES: usize = 10;
pub const PINS: usize = 20;
/// Larger ones aren't something to go back to.
pub const LONGEST: usize = 100_000;
const SHOWN: usize = 120;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum What {
    Text(String),
    /// Which one, how wide and how high.
    Picture(u64, u32, u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clip {
    pub what: What,
    pub pinned: bool,
    /// To be found by, in small letters.
    words: String,
}

/// The pinned ones, then the others, the newest first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Clips(Vec<Clip>);

impl Clip {
    fn new(what: What, pinned: bool) -> Self {
        let words = match &what {
            What::Text(t) => t.to_lowercase(),
            What::Picture(..) => String::new(),
        };
        Self { what, pinned, words }
    }

    /// Whether it has what someone looks for, which is in small letters. Pictures are found
    /// by what they're called.
    pub fn fits(&self, sought: &str, picture: &str) -> bool {
        match self.what {
            What::Text(_) => self.words.contains(sought),
            What::Picture(..) => picture.to_lowercase().contains(sought),
        }
    }
}

impl Clips {
    /// The pinned ones, as they were kept.
    pub fn parse(text: &str) -> Self {
        let read = |l: &str| match l.split_once(' ')? {
            ("text", t) => Some(What::Text(plain(t))),
            ("picture", p) => {
                let mut parts = p.split(' ');
                let id = u64::from_str_radix(parts.next()?, 16).ok()?;
                let mut side = || parts.next()?.parse().ok();
                Some(What::Picture(id, side()?, side()?))
            }
            _ => None,
        };
        let all = text.lines().filter_map(read).take(PINS);
        Self(all.map(|w| Clip::new(w, true)).collect())
    }

    pub fn write(&self) -> String {
        let write = |c: &Clip| match &c.what {
            What::Text(t) => format!("text {}\n", line(t)),
            What::Picture(id, w, h) => format!("picture {id:x} {w} {h}\n"),
        };
        self.0.iter().filter(|c| c.pinned).map(write).collect()
    }

    /// The newest comes first, and each is there only once.
    pub fn add(&mut self, what: What) {
        if matches!(&what, What::Text(t) if t.trim().is_empty() || t.len() > LONGEST) {
            return;
        }
        match self.0.iter().position(|c| c.what == what) {
            Some(i) if self.0[i].pinned => return,
            Some(i) => _ = self.0.remove(i),
            None => {}
        }
        self.0.insert(self.pins(), Clip::new(what, false));
        let (mut all, mut pictures) = (0, 0);
        self.0.retain(|c| {
            if c.pinned {
                return true;
            }
            all += 1;
            pictures += matches!(c.what, What::Picture(..)) as usize;
            all <= MOST && (pictures <= PICTURES || matches!(c.what, What::Text(_)))
        });
    }

    fn pins(&self) -> usize {
        self.0.iter().filter(|c| c.pinned).count()
    }

    /// Pins it, or takes the pin off. False if there are too many.
    pub fn pin(&mut self, i: usize) -> bool {
        let Some(c) = self.0.get(i) else { return true };
        if !c.pinned && self.pins() >= PINS {
            return false;
        }
        let c = self.0.remove(i);
        // the last one that was pinned is on top, as are those that aren't any more
        let at = if c.pinned { self.pins() } else { 0 };
        self.0.insert(at, Clip { pinned: !c.pinned, ..c });
        true
    }

    pub fn all(&self) -> &[Clip] {
        &self.0
    }

    pub fn has(&self, id: u64) -> bool {
        self.0.iter().any(|c| matches!(c.what, What::Picture(own, ..) if own == id))
    }

    pub fn remove(&mut self, i: usize) {
        if i < self.0.len() {
            self.0.remove(i);
        }
    }

    pub fn lose(&mut self, id: u64) {
        self.0.retain(|c| !matches!(c.what, What::Picture(own, ..) if own == id));
    }

    /// All but the pinned ones.
    pub fn clear(&mut self) {
        self.0.retain(|c| c.pinned);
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
        Some(Read::Colour(_)) => "Colour".into(),
        Some(Read::Link(site, _)) => format!("Link to {site}"),
        None if lines > 1 => format!("{lines} lines"),
        None => match text.trim().chars().count() {
            1 => "1 character".into(),
            n => format!("{n} characters"),
        },
    };
    (short, about)
}

/// A copied picture comes without the start of its file, which says where the pixels are.
pub fn as_file(dib: &[u8]) -> Option<Vec<u8>> {
    let number = |at: usize| Some(u32::from_le_bytes(dib.get(at..at + 4)?.try_into().ok()?));
    let (head, bits) = (number(0)?, number(12)? >> 16);
    let (packed, colours) = (number(16)?, number(32)?);
    if !(40..=124).contains(&head) || colours > 256 {
        return None;
    }
    // which bits are which colour comes after a short head
    let masks = match packed {
        3 if head == 40 => 12,
        6 if head == 40 => 16,
        _ => 0,
    };
    let table = if colours == 0 && bits <= 8 { 1 << bits } else { colours };
    let start = 14 + head + masks + table * 4;
    let size = 14 + dib.len() as u32;
    if start >= size {
        return None;
    }
    let mut file = b"BM".to_vec();
    [size, 0, start].iter().for_each(|n| file.extend(n.to_le_bytes()));
    file.extend(dib);
    Some(file)
}

/// The other way round: pixels from top to bottom, each blue, green, red and opacity.
pub fn as_dib(pixels: &[[u8; 4]], wide: u32, high: u32) -> Vec<u8> {
    let mut dib = Vec::with_capacity(40 + pixels.len() * 4);
    let size = pixels.len() as u32 * 4;
    for n in [40, wide, high, 1 | 32 << 16, 0, size, 0, 0, 0, 0] {
        dib.extend(n.to_le_bytes());
    }
    // the last row comes first
    pixels.chunks(wide.max(1) as usize).rev().for_each(|row| dib.extend(row.as_flattened()));
    dib
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str) -> What {
        What::Text(t.into())
    }

    fn texts(c: &Clips) -> Vec<&str> {
        let of = |c: &Clip| matches!(c.what, What::Picture(..));
        assert!(!c.all().iter().any(of));
        c.all().iter().map(|c| if let What::Text(t) = &c.what { t.as_str() } else { "" }).collect()
    }

    #[test]
    fn the_newest_come_first() {
        let mut c = Clips::default();
        ["a", "b", " ", "a"].iter().for_each(|t| c.add(text(t)));
        assert_eq!(texts(&c), ["a", "b"]);
        c.remove(5);
        c.remove(0);
        assert_eq!(texts(&c), ["b"]);
        (0..80).for_each(|i| c.add(text(&i.to_string())));
        assert_eq!((c.all().len(), texts(&c)[0]), (MOST, "79"));
        c.add(text(&"x".repeat(LONGEST + 1)));
        assert_eq!(texts(&c)[0], "79");
        c.clear();
        assert!(c.all().is_empty());
    }

    #[test]
    fn pinned_ones_stay() {
        let mut c = Clips::default();
        ["one\r\ntwo", "b", "c"].iter().for_each(|t| c.add(text(t)));
        c.add(What::Picture(0xAB, 640, 480));
        assert!(c.pin(3) && c.pin(1));
        // the picture was pinned last, and copying it again changes nothing
        c.add(What::Picture(0xAB, 640, 480));
        let pinned: Vec<_> = c.all().iter().map(|c| c.pinned).collect();
        assert_eq!(pinned, [true, true, false, false]);
        assert_eq!(c.all()[0].what, What::Picture(0xAB, 640, 480));
        (0..80).for_each(|i| c.add(text(&i.to_string())));
        assert_eq!(c.all().len(), MOST + 2);
        c.clear();
        assert_eq!(Clips::parse(&c.write()), c);
        assert!(c.has(0xAB));
        c.lose(0xAB);
        assert_eq!(texts(&c), ["one\r\ntwo"]);
        c.pin(0);
        assert_eq!(c.write(), "");
        (0..PINS + 1).for_each(|i| c.add(text(&format!("x{i}"))));
        let pinned = (0..PINS + 1).filter(|i| c.pin(*i)).count();
        assert_eq!(pinned, PINS);
        assert_eq!(Clips::parse("picture x 1 2\nnothing\npicture 1 2"), Clips::default());
    }

    #[test]
    fn only_a_few_pictures_are_kept() {
        let mut c = Clips::default();
        c.add(text("a"));
        (0..15).for_each(|i| c.add(What::Picture(i, 1, 1)));
        assert_eq!(c.all().len(), PICTURES + 1);
        assert!(c.has(14) && !c.has(4));
        assert_eq!(c.all().last().unwrap().what, text("a"));
    }

    #[test]
    fn they_can_be_found() {
        let mut c = Clips::default();
        c.add(text("Harbour Hotel"));
        c.add(What::Picture(1, 1, 1));
        let found = |sought| c.all().iter().filter(|c| c.fits(sought, "Bild")).count();
        assert_eq!((found("hotel"), found("bild"), found("b"), found("x")), (1, 1, 2, 0));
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

    #[test]
    fn copied_pictures_become_files() {
        let dib = as_dib(&[[1, 2, 3, 255], [4, 5, 6, 255]], 1, 2);
        assert_eq!((dib.len(), dib[40]), (48, 4));
        let file = as_file(&dib).unwrap();
        assert_eq!((&file[..2], file.len(), file[10]), (&b"BM"[..], 62, 54));
        let mut masked = dib.clone();
        masked[16] = 3;
        masked.extend([0; 12]);
        assert_eq!(as_file(&masked).unwrap()[10], 66);
        assert_eq!(as_file(&dib[..40]), None);
        assert_eq!(as_file(b"short"), None);
    }
}
