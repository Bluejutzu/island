//! What browsers are downloading, by the files they leave in the folder for it.
//! None of them says how large it's going to be, so nobody claims to know.

use crate::lang::{decimal, say};

/// A file there.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub name: String,
    pub size: u64,
}

/// One on its way.
#[derive(Clone, Debug, PartialEq)]
pub struct Load {
    pub id: u32,
    /// What it's called until it's done, and after that, if it's known.
    pub part: String,
    pub name: Option<String>,
    pub size: u64,
    pub began: f64,
    /// Another file had its name before.
    taken: bool,
    /// How large it was when, for how fast it is.
    seen: Vec<(f64, u64)>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Began(u32),
    /// Now it's this file.
    Done(u32, String),
    /// Someone stopped it.
    Gone(u32),
}

#[derive(Debug, Default)]
pub struct Loads {
    pub list: Vec<Load>,
    /// What was there at the last look, once there was one.
    before: Option<Vec<String>>,
    last: u32,
}

/// How far back the speed is measured, in seconds.
const RECENT: f64 = 4.0;

/// Whether it's half a file, and what it's going to be called, as far as that's known.
pub fn part_of(name: &str) -> Option<Option<String>> {
    let (stem, end) = name.rsplit_once('.')?;
    match end.to_ascii_lowercase().as_str() {
        "crdownload" | "opdownload" | "partial" => {
            // “Unconfirmed 123456”, in any language
            let last = stem.rsplit(' ').next().unwrap_or(stem);
            let number = last.len() >= 4 && last.bytes().all(|b| b.is_ascii_digit());
            Some((!number || stem.contains('.')).then(|| stem.into()))
        }
        "part" => {
            // Firefox puts a few letters before the end: `film.a1B2c3D4.mp4.part`
            let mut parts: Vec<_> = stem.split('.').collect();
            let odd = |p: &&str| p.len() == 8 && p.bytes().all(|b| b.is_ascii_alphanumeric());
            let at = parts.len().checked_sub(2).filter(|i| *i > 0 && odd(&parts[*i]));
            let Some(at) = at.or((parts.len() == 2 && odd(&parts[1])).then_some(1)) else {
                return Some((!odd(&stem)).then(|| stem.into()));
            };
            parts.remove(at);
            Some(Some(parts.join(".")))
        }
        _ => None,
    }
}

impl Load {
    /// Bytes in a second.
    pub fn speed(&self) -> Option<f64> {
        let ((from, less), (to, more)) = (*self.seen.first()?, *self.seen.last()?);
        (to - from > 0.8).then(|| more.saturating_sub(less) as f64 / (to - from))
    }

    fn grow(&mut self, size: u64, now: f64) {
        self.size = size;
        self.seen.push((now, size));
        let old = self.seen.iter().take_while(|(t, _)| now - t > RECENT).count();
        self.seen.drain(..old.min(self.seen.len() - 1));
    }

    pub fn title(&self) -> &str {
        self.name.as_deref().unwrap_or("Download")
    }

    pub fn about(&self) -> String {
        match self.speed() {
            Some(s) if s < 1.0 => format!("{}, {}", sized(self.size), say("waiting")),
            Some(s) => format!("{}, {}/s", sized(self.size), sized(s as u64)),
            None => sized(self.size),
        }
    }
}

impl Loads {
    /// Goes through everything that's in the folder now.
    pub fn look(&mut self, files: &[Found], now: f64) -> Vec<News> {
        let mut news = Vec::new();
        let first = self.before.is_none();
        let before = self.before.take().unwrap_or_default();
        let has = |name: &str| files.iter().find(|f| f.name.eq_ignore_ascii_case(name));
        let taken = |name: &Option<String>| {
            name.as_ref().is_some_and(|n| before.iter().any(|b| b.eq_ignore_ascii_case(n)))
        };
        let mut new: Vec<&Found> = files
            .iter()
            .filter(|f| part_of(&f.name).is_some())
            .filter(|f| !self.list.iter().any(|l| l.part == f.name))
            // what's left of one from long ago isn't on its way
            .filter(|f| !first && !before.contains(&f.name))
            .collect();
        let mut over = Vec::new();
        for l in &mut self.list {
            if let Some(f) = has(&l.part) {
                l.grow(f.size, now);
                // the half one can stay behind once it's done
                let whole = l.name.as_deref().filter(|_| !l.taken).and_then(has);
                if let Some(w) = whole.filter(|w| w.size > 0 && w.size >= l.size) {
                    over.push(l.id);
                    news.push(News::Done(l.id, w.name.clone()));
                }
                continue;
            }
            // it got its name, and goes on
            let goes_on = |f: &&Found| f.size >= l.size && l.name.is_none();
            if let Some(i) = new.iter().position(goes_on) {
                let f = new.remove(i);
                (l.part, l.name) = (f.name.clone(), part_of(&f.name).flatten());
                l.taken = taken(&l.name);
                l.grow(f.size, now);
                continue;
            }
            // or it's all there
            let fits = |f: &&Found| f.size >= l.size && f.size > 0 && part_of(&f.name).is_none();
            let named = l.name.as_deref().and_then(has).filter(|f| fits(f));
            let is_new = |f: &&Found| !before.contains(&f.name);
            let fresh = || files.iter().filter(fits).find(is_new);
            over.push(l.id);
            news.push(match named.or_else(fresh) {
                Some(f) => News::Done(l.id, f.name.clone()),
                None => News::Gone(l.id),
            });
        }
        self.list.retain(|l| !over.contains(&l.id));
        for f in new {
            self.last += 1;
            let name = part_of(&f.name).flatten();
            let (id, part) = (self.last, f.name.clone());
            let taken = taken(&name);
            let mut load = Load { id, part, name, size: 0, began: now, taken, seen: Vec::new() };
            load.grow(f.size, now);
            self.list.push(load);
            news.push(News::Began(id));
        }
        self.before = Some(files.iter().map(|f| f.name.clone()).collect());
        news
    }
}

/// Whether opening it would start something.
pub fn runs(name: &str) -> bool {
    const KINDS: [&str; 22] = [
        "exe",
        "msi",
        "msix",
        "msixbundle",
        "appx",
        "appxbundle",
        "appinstaller",
        "bat",
        "cmd",
        "com",
        "scr",
        "ps1",
        "vbs",
        "vbe",
        "js",
        "jse",
        "wsf",
        "hta",
        "jar",
        "lnk",
        "reg",
        "pif",
    ];
    let end = name.rsplit_once('.').map_or(String::new(), |(_, e)| e.trim().to_lowercase());
    KINDS.contains(&end.as_str())
}

/// `850 KB`, `34 MB`, `1.2 GB`.
pub fn sized(bytes: u64) -> String {
    let b = bytes as f64;
    match b {
        _ if b < 1e3 => format!("{bytes} B"),
        _ if b < 1e6 => format!("{:.0} KB", b / 1e3),
        _ if b < 1e7 => decimal(&format!("{:.1} MB", b / 1e6)),
        _ if b < 1e9 => format!("{:.0} MB", b / 1e6),
        _ => decimal(&format!("{:.1} GB", b / 1e9)),
    }
}

/// Where Windows noted a file is from, out of what's in its `Zone.Identifier`.
pub fn from(zone: &str) -> Option<String> {
    let line = |name: &str| zone.lines().find_map(|l| l.trim().strip_prefix(name));
    let of = |link: &str| {
        let rest = link.strip_prefix("https://").or(link.strip_prefix("http://"))?;
        let host = rest.split(['/', '?', '#']).next()?.rsplit('@').next()?.split(':').next()?;
        let host = host.trim_start_matches("www.");
        let fine = |c: char| c.is_alphanumeric() || ".-".contains(c);
        (host.contains('.') && host.chars().all(fine)).then(|| host.to_owned())
    };
    // the page says more than the server it came from
    line("ReferrerUrl=").and_then(of).or_else(|| line("HostUrl=").and_then(of))
}

/// `just now`, `5 min ago`, `3 h ago`, `yesterday`, `4 days ago`.
pub fn ago(seconds: u64) -> String {
    match seconds / 60 {
        0 => "just now".into(),
        m @ 1..60 => format!("{m} min ago"),
        m @ 60..1440 => format!("{} h ago", m / 60),
        1440..2880 => "yesterday".into(),
        m => format!("{} days ago", m / 1440),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_starts_no_program() {
        assert!(runs("Setup.EXE") && runs("holiday.jpg.scr") && runs("a.msi"));
        assert!(!runs("holiday.jpg") && !runs("exe") && !runs("a.pdf"));
    }

    fn files(list: &[(&str, u64)]) -> Vec<Found> {
        list.iter().map(|(n, size)| Found { name: (*n).into(), size: *size }).collect()
    }

    #[test]
    fn half_files_are_known_by_their_names() {
        let named = |n: &str| Some(Some(n.to_owned()));
        assert_eq!(part_of("setup.exe.crdownload"), named("setup.exe"));
        assert_eq!(part_of("Unconfirmed 482913.crdownload"), Some(None));
        assert_eq!(part_of("Nicht bestätigt 482913.crdownload"), Some(None));
        assert_eq!(part_of("Report 2024.pdf.crdownload"), named("Report 2024.pdf"));
        assert_eq!(part_of("film.a1B2c3D4.mp4.part"), named("film.mp4"));
        assert_eq!(part_of("a1B2c3D4.part"), Some(None));
        assert_eq!(part_of("song.mp3.part"), named("song.mp3"));
        assert_eq!(part_of("setup.exe"), None);
        assert_eq!(part_of("part"), None);
    }

    #[test]
    fn follows_one_from_start_to_end() {
        let mut l = Loads::default();
        // one that was never finished isn't news
        assert_eq!(l.look(&files(&[("old.zip.crdownload", 9), ("a.txt", 1)]), 0.0), []);
        let half = |name, size| files(&[("old.zip.crdownload", 9), ("a.txt", 1), (name, size)]);
        assert_eq!(l.look(&half("Unconfirmed 12345.crdownload", 0), 1.0), [News::Began(1)]);
        assert_eq!(l.list[0].title(), "Download");
        assert_eq!(l.look(&half("big.iso.crdownload", 1_000_000), 2.0), []);
        assert_eq!(l.list[0].title(), "big.iso");
        assert_eq!(l.look(&half("big.iso.crdownload", 6_000_000), 3.0), []);
        assert_eq!(l.list[0].about(), "6.0 MB, 3.0 MB/s");
        for t in 4..10 {
            l.look(&half("big.iso.crdownload", 6_000_000), t as f64);
        }
        assert_eq!(l.list[0].about(), "6.0 MB, waiting");
        assert_eq!(l.look(&half("big.iso", 7_000_000), 11.0), [News::Done(1, "big.iso".into())]);
        assert!(l.list.is_empty());
    }

    #[test]
    fn a_name_that_is_taken_gets_a_number() {
        let mut l = Loads::default();
        l.look(&files(&[]), 0.0);
        l.look(&files(&[("Unconfirmed 12345.crdownload", 50)]), 1.0);
        let done = l.look(&files(&[("a (1).zip", 60)]), 2.0);
        assert_eq!(done, [News::Done(1, "a (1).zip".into())]);
        // Firefox makes an empty file with the name first
        l.look(&files(&[("b.zip", 0), ("b.a1B2c3D4.zip.part", 10)]), 3.0);
        assert_eq!(l.look(&files(&[("b.zip", 0)]), 4.0), [News::Gone(2)]);
        l.look(&files(&[("c.zip", 0), ("c.a1B2c3D4.zip.part", 10)]), 5.0);
        assert_eq!(l.look(&files(&[("c.zip", 90)]), 6.0), [News::Done(3, "c.zip".into())]);
        l.look(&files(&[("d.zip.crdownload", 10)]), 7.0);
        assert_eq!(l.look(&files(&[]), 8.0), [News::Gone(4)]);
    }

    #[test]
    fn a_half_file_that_stays_is_not_on_its_way() {
        let mut l = Loads::default();
        l.look(&files(&[]), 0.0);
        let half = ("a.exe.crdownload", 50);
        assert_eq!(l.look(&files(&[half]), 1.0), [News::Began(1)]);
        // it's still being written
        assert_eq!(l.look(&files(&[half, ("a.exe", 20)]), 2.0), []);
        let both = files(&[half, ("a.exe", 50)]);
        assert_eq!(l.look(&both, 3.0), [News::Done(1, "a.exe".into())]);
        assert_eq!(l.look(&both, 4.0), []);
        assert!(l.list.is_empty());
        // one that takes the place of another isn't done because of that one
        let mut l = Loads::default();
        l.look(&files(&[("b.exe", 90)]), 0.0);
        let both = files(&[("b.exe", 90), ("b.exe.crdownload", 50)]);
        assert_eq!(l.look(&both, 1.0), [News::Began(1)]);
        assert_eq!(l.look(&both, 2.0), []);
        assert_eq!(l.list.len(), 1);
    }

    #[test]
    fn says_it_in_short() {
        let all = [12, 34_000, 3_400_000, 34_000_000, 1_200_000_000].map(sized);
        assert_eq!(all, ["12 B", "34 KB", "3.4 MB", "34 MB", "1.2 GB"]);
        let zone = "[ZoneTransfer]\r\nZoneId=3\r\nReferrerUrl=https://www.example.com/x\r\n\
                    HostUrl=https://cdn.example.net/y?token=1\r\n";
        assert_eq!(from(zone).as_deref(), Some("example.com"));
        assert_eq!(
            from("HostUrl=https://me:pw@cdn.example.net/y").as_deref(),
            Some("cdn.example.net")
        );
        assert_eq!(from("HostUrl=about:internet"), None);
        let all = [5, 300, 7200, 100_000, 400_000].map(ago);
        assert_eq!(all, ["just now", "5 min ago", "2 h ago", "yesterday", "4 days ago"]);
    }
}
