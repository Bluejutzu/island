//! Which apps used the island, what they wanted to do and what came of it. It never
//! leaves the PC.

use crate::talk::clean;

/// Older ones than these are forgotten.
const MOST: usize = 2000;
/// A player that comes back within this many seconds never really left.
const SAME_PLAYER: u64 = 3600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Wanted to know something, or to be allowed to.
    Asked,
    /// Showed some words, or how far something is.
    Told,
    /// Put files on the shelf, or started a timer.
    Did,
    /// Its songs showed.
    Played,
    /// Used the microphone or the camera.
    Listened,
    Watched,
}

impl Kind {
    const ALL: [(Self, &str); 6] = [
        (Self::Asked, "asked"),
        (Self::Told, "told"),
        (Self::Did, "did"),
        (Self::Played, "played"),
        (Self::Listened, "listened"),
        (Self::Watched, "watched"),
    ];

    /// What it takes, unless whoever it was says more.
    pub fn right(self) -> &'static str {
        match self {
            Self::Asked => "Ask you things",
            Self::Told => "Show things",
            Self::Did => "Add to the island",
            Self::Played => "Show its songs",
            Self::Listened => "Microphone",
            Self::Watched => "Camera",
        }
    }
}

/// Which of them to look at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Which {
    #[default]
    All,
    Asked,
    Shown,
    Privacy,
}

impl Which {
    pub const ALL: [Self; 4] = [Self::All, Self::Asked, Self::Shown, Self::Privacy];

    pub fn fits(self, kind: Kind) -> bool {
        match self {
            Self::All => true,
            Self::Asked => kind == Kind::Asked,
            Self::Shown => matches!(kind, Kind::Told | Kind::Did | Kind::Played),
            Self::Privacy => matches!(kind, Kind::Listened | Kind::Watched),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Seconds since 1970.
    pub at: u64,
    pub kind: Kind,
    pub who: String,
    /// Whose icon it has: a mark, or an app.
    pub logo: String,
    pub what: String,
    pub detail: String,
    /// The folder it was about.
    pub folder: String,
    /// The programs it came through, as Windows tells.
    pub through: String,
    /// What it had to be allowed.
    pub right: String,
    /// How much its own settings let it do by itself.
    pub mode: String,
    /// What came of it. Empty as long as it goes on.
    pub end: String,
    /// How often it did just the same.
    pub times: u32,
}

impl Entry {
    pub fn new(at: u64, kind: Kind, who: &str, what: &str) -> Self {
        let text = String::new;
        Self {
            at,
            kind,
            who: who.into(),
            logo: text(),
            what: what.into(),
            detail: text(),
            folder: text(),
            through: text(),
            right: kind.right().into(),
            mode: text(),
            end: text(),
            times: 1,
        }
    }

    pub fn is_same(&self, o: &Self) -> bool {
        Self { at: o.at, times: o.times, ..self.clone() } == *o
    }

    /// Whether all of these words are in there somewhere.
    pub fn has(&self, words: &str) -> bool {
        let all = [&self.who, &self.what, &self.detail, &self.folder, &self.right, &self.end];
        let all: Vec<_> = all.iter().map(|t| t.to_lowercase()).collect();
        let words = words.to_lowercase();
        words.split_whitespace().all(|w| all.iter().any(|t| t.contains(w)))
    }

    /// Good, bad or neither.
    pub fn tone(&self) -> Option<bool> {
        match self.end.as_str() {
            ALLOWED | DONE => Some(true),
            DENIED | FAILED | TURNED_AWAY => Some(false),
            _ => None,
        }
    }

    fn write(&self) -> String {
        let kind = Kind::ALL.iter().find(|(k, _)| *k == self.kind).map_or("", |k| k.1);
        let (at, times) = (self.at.to_string(), self.times.to_string());
        let all = [
            &at,
            kind,
            &times,
            &self.who,
            &self.logo,
            &self.what,
            &self.detail,
            &self.folder,
            &self.through,
            &self.right,
            &self.mode,
            &self.end,
        ];
        all.map(|t| t.replace(char::is_control, " ")).join("\t")
    }

    fn read(line: &str) -> Option<Self> {
        let all: [&str; 12] = line.split('\t').collect::<Vec<_>>().try_into().ok()?;
        let [at, kind, times, who, logo, what, detail, folder, through, right, mode, end] = all;
        let text = |t: &str| clean(t, LONGEST);
        let mut e = Self {
            at: at.parse().ok()?,
            kind: Kind::ALL.iter().find(|(_, n)| *n == kind)?.0,
            times: times.parse().ok()?,
            who: text(who),
            logo: text(logo),
            what: text(what),
            detail: text(detail),
            folder: text(folder),
            through: text(through),
            right: text(right),
            mode: text(mode),
            end: text(end),
        };
        // the island wasn't there to see how it ended
        if e.end.is_empty() {
            e.end = if e.kind == Kind::Asked { NO_ANSWER } else { OVER }.into();
        }
        Some(e)
    }
}

const LONGEST: usize = 600;
pub const ALLOWED: &str = "Allowed";
pub const DENIED: &str = "Denied";
pub const TURNED_AWAY: &str = "Turned away";
pub const NO_ANSWER: &str = "No answer";
pub const IN_TERMINAL: &str = "In the terminal";
pub const SHOWN: &str = "Shown";
pub const DONE: &str = "Done";
pub const FAILED: &str = "Failed";
pub const OVER: &str = "Over";

/// Of the answers Claude Code gets, and any other as it is.
pub fn answered(answer: &str) -> &str {
    match answer {
        "Allow" => ALLOWED,
        "Deny" => DENIED,
        other => other,
    }
}

/// Which entry it is, for as long as the island runs.
pub type Id = u64;

/// Newest first.
#[derive(Debug, Default)]
pub struct History {
    list: Vec<(Id, Entry)>,
    next: Id,
}

impl History {
    pub fn parse(text: &str) -> Self {
        let list = text.lines().filter_map(Entry::read).take(MOST);
        let list: Vec<_> = (0..).zip(list).collect();
        Self { next: list.len() as Id, list }
    }

    pub fn write(&self) -> String {
        self.list.iter().map(|(_, e)| e.write() + "\r\n").collect()
    }

    pub fn entries(&self) -> impl Iterator<Item = (Id, &Entry)> {
        self.list.iter().map(|(id, e)| (*id, e))
    }

    /// All of it, for whoever shows it.
    pub fn listed(&self) -> Vec<(Id, Entry)> {
        self.list.clone()
    }

    pub fn add(&mut self, e: Entry) -> Id {
        if let Some((id, last)) = self.list.first_mut()
            && !e.end.is_empty()
            && last.is_same(&e)
        {
            (last.at, last.times) = (e.at, last.times.saturating_add(1));
            return *id;
        }
        self.next += 1;
        self.list.insert(0, (self.next, e));
        self.list.truncate(MOST);
        self.next
    }

    /// Says how it ended, if it's still going on.
    pub fn end(&mut self, id: Id, end: &str) {
        let of = self.list.iter_mut().find(|(i, e)| *i == id && e.end.is_empty());
        if let Some((_, e)) = of {
            e.end = end.into();
        }
    }

    /// Whether this player's songs are nothing new.
    pub fn plays(&self, who: &str, now: u64) -> bool {
        let last = self.entries().find(|(_, e)| e.kind == Kind::Played);
        last.is_some_and(|(_, e)| e.who == who && now.saturating_sub(e.at) < SAME_PLAYER)
    }

    /// Everyone who used the command, with their icons.
    pub fn speakers(&self) -> Vec<(String, String)> {
        let mut list: Vec<(String, String)> = Vec::new();
        let spoke = |e: &Entry| matches!(e.kind, Kind::Asked | Kind::Told | Kind::Did);
        for (_, e) in self.entries().filter(|(_, e)| spoke(e)) {
            if !list.iter().any(|(who, _)| *who == e.who) {
                list.push((e.who.clone(), e.logo.clone()));
            }
        }
        list
    }

    /// Forgets what's older than this many days. True if anything was.
    pub fn keep(&mut self, days: u64, now: u64) -> bool {
        let before = self.list.len();
        self.list.retain(|(_, e)| e.at.saturating_add(days * DAY as u64) > now);
        self.list.len() != before
    }

    pub fn clear(&mut self) {
        // what still goes on is there again when it ends
        self.list.clear();
    }
}

/// `4 min` or `2 h`.
pub fn lasted(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds} s"),
        60..3600 => format!("{} min", seconds / 60),
        _ => format!("{} h {} min", seconds / 3600, seconds % 3600 / 60),
    }
}

const DAY: i64 = 86_400;
const MONTHS: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Day and month of a day since 1970. From Howard Hinnant's `civil_from_days`.
fn date(day: i64) -> (i64, usize) {
    let z = day + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let m = (5 * doy + 2) / 153;
    (doy - (153 * m + 2) / 5 + 1, ((m + 2) % 12) as usize)
}

/// When that was, both in seconds of the clock on the wall.
pub fn when(at: i64, now: i64) -> String {
    let (day, today) = (at.div_euclid(DAY), now.div_euclid(DAY));
    let second = at.rem_euclid(DAY);
    let time = format!("{:02}:{:02}", second / 3600, second % 3600 / 60);
    match today - day {
        _ if (0..60).contains(&(now - at)) => "Now".into(),
        0 => time,
        1 => format!("Yesterday {time}"),
        _ => {
            let (day, month) = date(day);
            format!("{day} {} {time}", MONTHS[month])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(at: u64) -> Entry {
        Entry { detail: "npm test".into(), ..Entry::new(at, Kind::Asked, "Claude", "Wants to run") }
    }

    #[test]
    fn keeps_what_happened() {
        let mut h = History::default();
        let id = h.add(asked(5));
        h.end(id, ALLOWED);
        h.end(id, DENIED);
        let told = Entry { end: SHOWN.into(), ..Entry::new(7, Kind::Told, "npm", "A\tnote\n") };
        h.add(told.clone());
        h.add(Entry { at: 9, ..told });
        let open = h.add(asked(12));
        assert_ne!(open, id);
        let again = History::parse(&h.write());
        let list: Vec<_> = again.entries().map(|(_, e)| e).collect();
        assert_eq!(list.len(), 3);
        assert_eq!((list[0].end.as_str(), list[0].tone()), (NO_ANSWER, None));
        assert_eq!((list[1].times, list[1].at, list[1].what.as_str()), (2, 9, "A note"));
        assert_eq!((list[2].end.as_str(), list[2].tone()), (ALLOWED, Some(true)));
        assert_eq!(again.speakers().len(), 2);
        assert_eq!(History::parse("x\ty\n\n").entries().count(), 0);
    }

    #[test]
    fn an_id_stays_with_its_entry() {
        let mut h =
            History::parse(&format!("{}\n", Entry { end: DONE.into(), ..asked(1) }.write()));
        let a = h.add(asked(2));
        let b = h.add(asked(3));
        h.end(a, "Yes");
        let ends: Vec<_> = h.entries().map(|(_, e)| e.end.as_str()).collect();
        assert_eq!(ends, ["", "Yes", DONE]);
        h.clear();
        h.end(b, "Yes");
        assert_eq!(h.entries().count(), 0);
    }

    #[test]
    fn forgets_the_oldest() {
        let mut h = History::default();
        (0..2700).for_each(|i| _ = h.add(asked(i)));
        assert_eq!((h.entries().count(), h.entries().last().unwrap().1.at), (MOST, 700));
        // and those that are too long ago
        let day = DAY as u64;
        assert!(!h.keep(7, 7 * day) && h.keep(7, 7 * day + 1000));
        assert_eq!(h.entries().last().unwrap().1.at, 1001);
    }

    #[test]
    fn looks_for_words() {
        let e = Entry { folder: r"C:\code\Shop".into(), ..asked(3) };
        assert!(e.has("") && e.has("claude test") && e.has("SHOP npm") && !e.has("claude build"));
    }

    #[test]
    fn a_player_is_only_news_once() {
        let mut h = History::default();
        h.add(Entry::new(100, Kind::Played, "Spotify", "Showed its songs"));
        assert!(h.plays("Spotify", 200) && !h.plays("VLC", 200) && !h.plays("Spotify", 9000));
    }

    #[test]
    fn tells_the_time() {
        // 24 December 2026, 14:05:09
        let now = 1_798_121_109;
        for (ago, want) in [
            (0, "Now"),
            (59, "Now"),
            (60, "14:04"),
            (DAY, "Yesterday 14:05"),
            (15 * 3600, "Yesterday 23:05"),
            (24 * DAY, "30 Nov 14:05"),
            (300 * DAY, "27 Feb 14:05"),
            (-120, "14:07"),
        ] {
            assert_eq!(when(now - ago, now), want, "{ago}");
        }
        assert_eq!((date(0), date(59), date(789)), ((1, 0), (1, 2), (29, 1)));
        let all = [lasted(59), lasted(61), lasted(7300)];
        assert_eq!(all, ["59 s", "1 min", "2 h 1 min"]);
    }
}
