//! Files held for a moment, on their way from one window to another. The shelf
//! only remembers where they are; it never copies, moves or deletes them.

use std::path::{Path, PathBuf};

use crate::shape::places::SHOWN;

/// More than this is a folder, not a shelf.
const MOST: usize = 60;

/// How much of a text there's room for.
pub const LINES: usize = 15;
const LETTERS: usize = 120;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shelf {
    /// The newest first.
    items: Vec<PathBuf>,
    first: usize,
}

impl Shelf {
    /// One path on each line.
    pub fn parse(text: &str) -> Self {
        let lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        Self { items: lines.take(MOST).map(PathBuf::from).collect(), first: 0 }
    }

    pub fn write(&self) -> String {
        self.items.iter().map(|p| format!("{}\n", p.display())).collect()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// In front, in the order they came. One that's already there moves up.
    pub fn add(&mut self, new: Vec<PathBuf>) {
        self.items.retain(|p| !new.contains(p));
        self.items.splice(0..0, new);
        self.items.truncate(MOST);
        self.first = 0;
    }

    pub fn all(&self) -> &[PathBuf] {
        &self.items
    }

    pub fn in_sight(&self) -> &[PathBuf] {
        &self.items[self.first..(self.first + SHOWN).min(self.items.len())]
    }

    /// How many come before and after the ones in sight.
    pub fn hidden(&self) -> (usize, usize) {
        (self.first, self.items.len().saturating_sub(self.first + SHOWN))
    }

    /// One of those in sight.
    pub fn get(&self, i: usize) -> Option<&PathBuf> {
        self.in_sight().get(i)
    }

    pub fn remove(&mut self, path: &Path) {
        self.items.retain(|p| p != path);
        self.scroll(0);
    }

    /// Forgets the ones that aren't there any more. True if there were any.
    pub fn tidy(&mut self, there: impl Fn(&Path) -> bool) -> bool {
        let before = self.items.len();
        self.items.retain(|p| there(p));
        self.scroll(0);
        self.items.len() != before
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn scroll(&mut self, by: isize) {
        let last = self.items.len().saturating_sub(SHOWN);
        self.first = self.first.saturating_add_signed(by).min(last);
    }

    /// The one after or before it, round and round.
    pub fn beside(&self, path: &Path, on: bool) -> Option<&PathBuf> {
        let (at, n) = (self.items.iter().position(|p| p == path)?, self.items.len());
        self.items.get((at + if on { 1 } else { n - 1 }) % n)
    }

    /// Scrolls no further than it takes to see it. Returns which one in sight it is.
    pub fn reveal(&mut self, path: &Path) -> Option<usize> {
        let at = self.items.iter().position(|p| p == path)?;
        self.first = self.first.clamp((at + 1).saturating_sub(SHOWN), at);
        Some(at - self.first)
    }
}

pub fn name(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into())
}

fn kind(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Whether bmux can convert it.
pub fn is_picture(path: &Path) -> bool {
    ["png", "jpg", "jpeg", "webp", "avif"].contains(&kind(path).as_str())
}

/// What bmux can make of it, without what it is already.
pub fn becomes(path: &Path) -> Vec<(&'static str, &'static str)> {
    if !is_picture(path) {
        return Vec::new();
    }
    let is = kind(path).replace("jpg", "jpeg");
    let all = [("jpeg", "JPEG"), ("png", "PNG"), ("webp", "WebP"), ("avif", "AVIF")];
    all.into_iter().filter(|(to, _)| *to != is).collect()
}

/// Whether Press knows what to do with it: pictures, documents, sound and video.
pub fn is_for_press(path: &Path) -> bool {
    const KNOWS: [&str; 31] = [
        "png", "jpg", "jpeg", "webp", "avif", "gif", "ico", "tiff", "bmp", "svg", "heic", "pdf",
        "html", "json", "docx", "epub", "md", "xlsx", "csv", "mp3", "wav", "flac", "m4a", "aac",
        "ogg", "opus", "mp4", "webm", "mov", "mkv", "avi",
    ];
    KNOWS.contains(&kind(path).as_str())
}

/// Whether it can be read as it is.
pub fn is_text(path: &Path) -> bool {
    const KNOWS: [&str; 47] = [
        "txt", "md", "log", "csv", "tsv", "json", "xml", "yaml", "yml", "toml", "ini", "cfg",
        "conf", "srt", "vtt", "lrc", "ics", "tex", "diff", "patch", "html", "htm", "css", "js",
        "ts", "jsx", "tsx", "vue", "svelte", "py", "rs", "go", "c", "h", "cpp", "hpp", "cs",
        "java", "kt", "swift", "rb", "php", "lua", "sql", "sh", "ps1", "bat",
    ];
    KNOWS.contains(&kind(path).as_str())
}

/// The first lines of a text, out of how it starts. None if it isn't one, or empty.
pub fn lines(start: &[u8]) -> Option<Vec<String>> {
    let wide = |of: fn([u8; 2]) -> u16| {
        let all: Vec<_> = start[2..].as_chunks().0.iter().map(|c| of(*c)).collect();
        String::from_utf16_lossy(&all)
    };
    let text = match start {
        [0xFF, 0xFE, ..] => wide(u16::from_le_bytes),
        [0xFE, 0xFF, ..] => wide(u16::from_be_bytes),
        _ if start.contains(&0) => return None,
        _ => {
            let start = start.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(start);
            match std::str::from_utf8(start) {
                Ok(t) => t.to_owned(),
                // it only stops in the middle of a letter
                Err(e) if e.error_len().is_none() => {
                    String::from_utf8_lossy(&start[..e.valid_up_to()]).into_owned()
                }
                // from before there was Unicode
                Err(_) => start.iter().map(|b| *b as char).collect(),
            }
        }
    };
    let line = |l: &str| {
        let l = l.replace('\t', "    ");
        let l: String = l.chars().filter(|c| !c.is_control()).take(LETTERS).collect();
        l.trim_end().to_owned()
    };
    let lines: Vec<_> = text.lines().take(LINES).map(line).collect();
    lines.iter().any(|l| !l.is_empty()).then_some(lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shelf(n: usize) -> Shelf {
        let mut s = Shelf::default();
        s.add((0..n).map(|i| PathBuf::from(format!("{i}.png"))).collect());
        s
    }

    #[test]
    fn the_newest_comes_first_and_only_once() {
        let mut s = shelf(3);
        s.add(vec!["2.png".into(), "new.txt".into()]);
        assert_eq!(s.write(), "2.png\nnew.txt\n0.png\n1.png\n");
        assert_eq!(Shelf::parse(&s.write()), s);
        s.add((0..100).map(|i| PathBuf::from(format!("x{i}"))).collect());
        assert_eq!(s.len(), MOST);
    }

    #[test]
    fn scrolls_no_further_than_there_are_files() {
        let mut s = shelf(8);
        assert_eq!((s.in_sight().len(), s.hidden()), (5, (0, 3)));
        s.scroll(-1);
        assert_eq!(s.hidden(), (0, 3));
        s.scroll(9);
        assert_eq!((s.hidden(), name(s.get(0).unwrap()).as_str()), ((3, 0), "3.png"));
        s.remove(Path::new("7.png"));
        assert_eq!((s.in_sight().len(), s.hidden()), (5, (2, 0)));
        assert!(s.tidy(|p| p == Path::new("1.png")) && !s.tidy(|_| true));
        assert_eq!((s.len(), s.hidden(), s.get(1)), (1, (0, 0), None));
    }

    #[test]
    fn goes_from_one_to_the_next() {
        let mut s = shelf(8);
        let beside = |i: &str, on| s.beside(Path::new(i), on).map(|p| name(p));
        assert_eq!(beside("0.png", true).unwrap(), "1.png");
        assert_eq!(beside("0.png", false).unwrap(), "7.png");
        assert_eq!(beside("7.png", true).unwrap(), "0.png");
        assert_eq!(beside("gone.png", true), None);
        assert_eq!((s.reveal(Path::new("3.png")), s.hidden()), (Some(3), (0, 3)));
        assert_eq!((s.reveal(Path::new("6.png")), s.hidden()), (Some(4), (2, 1)));
        assert_eq!((s.reveal(Path::new("1.png")), s.hidden()), (Some(0), (1, 2)));
        assert_eq!(s.reveal(Path::new("gone.png")), None);
    }

    #[test]
    fn reads_how_a_text_starts() {
        let read = |b: &[u8]| lines(b).map(|l| l.join("|"));
        assert_eq!(read(b"a\r\n\tb  \n\nc").unwrap(), "a|    b||c");
        assert_eq!(read("\u{feff}Grüße".as_bytes()).unwrap(), "Grüße");
        assert_eq!(read(b"Gr\xFC\xDFe").unwrap(), "Grüße");
        // cut off in the middle of the last letter
        assert_eq!(read(&"Grü".as_bytes()[..3]).unwrap(), "Gr");
        assert_eq!(read(b"\xFF\xFEh\0i\0").unwrap(), "hi");
        assert_eq!(read(b"\xFE\xFF\0h\0i").unwrap(), "hi");
        assert_eq!((read(b"PK\0\x03"), read(b""), read(b" \n\n")), (None, None, None));
        let long = format!("{}\n", "x".repeat(500)).repeat(40);
        let long = lines(long.as_bytes()).unwrap();
        assert_eq!((long.len(), long[0].len()), (LINES, LETTERS));
        assert!(is_text(Path::new("a/notes.TXT")) && !is_text(Path::new("a/txt")));
    }

    #[test]
    fn knows_pictures() {
        assert!(is_picture(Path::new("a/b.JPG")) && !is_picture(Path::new("png")));
        let to = |f: &str| becomes(Path::new(f)).iter().map(|(to, _)| *to).collect::<Vec<_>>();
        assert_eq!(to("a/b.JPG"), ["png", "webp", "avif"]);
        assert_eq!(to("b.webp"), ["jpeg", "png", "avif"]);
        assert!(to("b.gif").is_empty() && is_for_press(Path::new("b.gif")));
        assert!(is_for_press(Path::new("film.MKV")) && !is_for_press(Path::new("setup.exe")));
    }
}
