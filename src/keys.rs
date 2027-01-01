//! The keys that do things from anywhere, and getting around on the island with
//! the arrows.

use crate::places::{Area, Hit, Tab};

/// Windows' numbers for keys that aren't letters or digits.
const NAMED: [(&str, u16); 24] = [
    ("Space", 0x20),
    ("Page up", 0x21),
    ("Page down", 0x22),
    ("End", 0x23),
    ("Home", 0x24),
    ("Left", 0x25),
    ("Up", 0x26),
    ("Right", 0x27),
    ("Down", 0x28),
    ("Insert", 0x2D),
    ("Num 0", 0x60),
    ("Num 1", 0x61),
    ("Num 2", 0x62),
    ("Num 3", 0x63),
    ("Num 4", 0x64),
    ("Num 5", 0x65),
    ("Num 6", 0x66),
    ("Num 7", 0x67),
    ("Num 8", 0x68),
    ("Num 9", 0x69),
    ("Plus", 0xBB),
    ("Comma", 0xBC),
    ("Minus", 0xBD),
    ("Period", 0xBE),
];
const F1: u16 = 0x70;
const F4: u16 = 0x73;
const F13: u16 = 0x7C;
const F24: u16 = 0x87;
const TAB: u16 = 0x09;
const ESCAPE: u16 = 0x1B;
const SPACE: u16 = 0x20;
const DELETE: u16 = 0x2E;
/// Shift, Ctrl and Alt, Caps Lock, and the two Windows keys. Then those three
/// again, left and right.
const HELD: [u16; 12] = [0x10, 0x11, 0x12, 0x14, 0x5B, 0x5C, 0xA0, 0xA1, 0xA2, 0xA3, 0xA4, 0xA5];

/// Why some keys are no good as a shortcut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wrong {
    /// They'd be gone for typing.
    Alone,
    /// Every app has a use for them.
    Common,
    /// Windows does something with them.
    Windows,
    /// Not a key that has a name here.
    Unknown,
}

impl Wrong {
    pub fn words(self, keys: Shortcut) -> String {
        match self {
            Self::Alone => "Hold Ctrl, Alt or Win as well, or you couldn’t type it any more".into(),
            Self::Common => {
                format!("Apps need {} themselves. Hold one more key with it", keys.write())
            }
            Self::Windows => "Windows needs those itself. Try others".into(),
            Self::Unknown => "That key can’t be part of it. Try others".into(),
        }
    }
}

/// Some keys held, and one pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub win: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Windows' number for it.
    pub key: u16,
}

impl Shortcut {
    /// Nobody else uses these, and they type nothing on any keyboard.
    pub const USUAL: Self = Self { win: true, ctrl: false, alt: true, shift: false, key: 0x49 };
    /// For the quick bar, as in many apps that have one.
    pub const QUICK: Self = Self { win: false, ctrl: true, alt: false, shift: false, key: 0x4B };

    /// Only what's held, with nothing pressed yet.
    pub fn is_half(self) -> bool {
        HELD.contains(&self.key)
    }

    /// Whether they'd be in the way of something, though Windows may allow them.
    pub fn wrong(self) -> Option<Wrong> {
        let Self { win, ctrl, alt, shift, key } = self;
        let only_alt = alt && !win && !ctrl;
        let windows = match key {
            TAB | ESCAPE => win || ctrl || alt,
            SPACE => win || only_alt,
            F4 => only_alt,
            DELETE => ctrl && alt,
            // on their own with Win, all of them are taken or will be
            _ => win && !ctrl && !alt && !shift,
        };
        let function = (F1..=F24).contains(&key);
        if windows {
            Some(Wrong::Windows)
        } else if self.name().is_none() {
            Some(Wrong::Unknown)
        } else if !win && !ctrl && !alt {
            match key {
                F13..=F24 => None,
                _ if function => Some(Wrong::Common),
                _ => Some(Wrong::Alone),
            }
        } else {
            // copy and paste, and back and forward in a browser
            let common =
                ctrl && !win && !alt && !shift && (!function || key == F4) && self != Self::QUICK;
            let turns = only_alt && !shift && matches!(key, 0x25 | 0x27);
            (common || turns).then_some(Wrong::Common)
        }
    }

    fn name(self) -> Option<String> {
        match self.key {
            0x30..=0x39 | 0x41..=0x5A => char::from_u32(self.key as u32).map(String::from),
            F1..=F24 => Some(format!("F{}", self.key - F1 + 1)),
            k => NAMED.iter().find(|(_, key)| *key == k).map(|(n, _)| n.to_string()),
        }
    }

    /// Whether it can be one. It would take a letter away from everyone if it
    /// came without another key.
    pub fn fits(self) -> bool {
        let held = self.win || self.ctrl || self.alt;
        self.name().is_some() && (held || (F1..=F24).contains(&self.key))
    }

    /// `win + alt + i`, however that's written.
    pub fn parse(text: &str) -> Option<Self> {
        let mut s = Self { win: false, ctrl: false, alt: false, shift: false, key: 0 };
        for word in text.split('+').map(str::trim) {
            match word.to_lowercase().as_str() {
                "win" | "windows" => s.win = true,
                "ctrl" | "control" | "strg" => s.ctrl = true,
                "alt" => s.alt = true,
                "shift" => s.shift = true,
                w if s.key == 0 => s.key = Self::key(w)?,
                _ => return None,
            }
        }
        // those would lock people out of what Windows does with them
        (s.fits() && s.wrong() != Some(Wrong::Windows)).then_some(s)
    }

    fn key(word: &str) -> Option<u16> {
        if let Some((_, k)) = NAMED.iter().find(|(n, _)| n.eq_ignore_ascii_case(word)) {
            return Some(*k);
        }
        let mut letters = word.chars();
        match (letters.next()?.to_ascii_uppercase(), letters.as_str()) {
            (c, "") if c.is_ascii_alphanumeric() => Some(c as u16),
            ('F', n) => n.parse().ok().filter(|n| (1..=24).contains(n)).map(|n: u16| F1 + n - 1),
            _ => None,
        }
    }

    /// As it's shown and saved.
    pub fn write(self) -> String {
        let held =
            [(self.win, "Win"), (self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")];
        let mut all: Vec<_> =
            held.iter().filter(|(on, _)| *on).map(|(_, n)| n.to_string()).collect();
        all.extend(self.name());
        all.join(" + ")
    }
}

/// Each thing that can have keys: its word in the settings file, its name, and
/// what to know about it.
macro_rules! deeds {
    ($($group:literal { $($one:ident = $word:literal, $name:literal, $about:literal;)+ })+) => {
        /// What keys can do from anywhere.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Deed { $($($one,)+)+ }

        impl Deed {
            pub const ALL: &[Self] = &[$($(Self::$one),+),+];
            /// The same, by what they're about.
            pub const GROUPS: &[(&str, &[Self])] = &[$(($group, &[$(Self::$one),+])),+];

            pub fn word(self) -> &'static str {
                match self { $($(Self::$one => $word),+),+ }
            }

            pub fn name(self) -> &'static str {
                match self { $($(Self::$one => $name),+),+ }
            }

            pub fn about(self) -> &'static str {
                match self { $($(Self::$one => $about),+),+ }
            }
        }
    };
}

deeds! {
    "The island" {
        Open = "open", "Open the island", "With the keyboard on it, and again to close it";
        Quick = "quick", "Quick bar", "Works things out, runs them, or keeps a note";
        Hide = "hide", "Throw it away", "And again to get it back";
        Enlarge = "enlarge", "Big island", "Any page, as large as the big player";
        Rest = "rest", "Hide it for an hour", "And again to get it back";
        Turn = "turn", "Go to the next thing", "When more than one is going on";
        Chat = "chat", "Go to the chat", "The window of the one that needs you, or was busy last";
        Settings = "settings", "Open the settings", "This window";
    }
    "Music" {
        Toggle = "play", "Play or pause", "Whatever player shows on the island";
        Next = "next", "Next song", "";
        Previous = "previous", "Previous song", "";
        Louder = "louder", "Louder", "Hold them to go on";
        Quieter = "quieter", "Quieter", "Hold them to go on";
        Mute = "mute", "Sound off or on", "";
        Shuffle = "shuffle", "Shuffle", "If the player can";
        Repeat = "repeat", "Repeat", "All of them, one, or off";
        Player = "player", "Open the player", "The app the song comes from";
        Genius = "genius", "Look the song up", "On Genius, in your browser";
        Stats = "stats", "Song page", "Streams, release, album and artist";
        Like = "like", "Like this song", "On Spotify, and again to take it back";
        Playlist = "playlist", "Add to a playlist", "One of yours on Spotify";
        Large = "big", "Big player", "With all of the lyrics, and again to close it";
        Lyrics = "lyrics", "Lyrics everywhere", "All of them off, and again to get them back";
        LyricsSmall = "lyrics small", "Lyrics, small island", "Off or on";
        LyricsOpen = "lyrics open", "Lyrics, open player", "Off or on";
        LyricsBig = "lyrics big", "Lyrics, big player", "Off or on";
    }
    "Straight to a page" {
        Home = "page overview", "Overview", "";
        Music = "page music", "Music", "";
        Going = "page going", "What’s going on", "";
        Shelf = "page shelf", "Shelf", "";
        Clock = "page clock", "Timers", "Type one right away, such as tea 5";
        Controls = "page controls", "Controls", "";
        Busy = "page pc", "How busy the PC is", "Processor, memory and network";
        Weather = "page weather", "Weather", "";
        Calendar = "page calendar", "Calendar", "";
        Hub = "page github", "GitHub page", "";
        Yours = "page yours", "From your scripts", "The cards that island show makes";
        Notes = "notes", "Write a note", "Type it right away";
        Copied = "copied", "What you copied", "Enter copies one of them again";
        Loads = "downloads", "Downloads", "";
        Week = "week", "Your week", "What you listened to most";
        Wrap = "wrap", "Your wrap", "The last week or month in your music";
    }
    "Timers" {
        Focus = "focus", "Start to focus", "Rounds of work with breaks between them";
        Stopwatch = "stopwatch", "Start the stopwatch", "";
        Hold = "hold", "Pause the timer", "And again to go on";
        AddMinute = "minute", "One more minute", "";
        StopTimer = "stop", "Stop the timer", "";
    }
    "Your PC" {
        Microphone = "microphone", "Microphone off or on", "For every app at once";
        Output = "output", "Switch the sound output", "To the next one, such as your headphones";
        Join = "join", "Join the meeting", "The one that’s about to start";
        Awake = "awake", "Keep the PC awake", "And again to let it sleep";
        Colour = "colour", "Pick a colour", "From anywhere on the screen, and copy it";
        Text = "text", "Copy text from the screen", "Drag a box around it, even in a picture";
        Voice = "voice", "Record a voice note", "And again to end it. It’s kept with your notes";
        Brighter = "brighter", "Brighter", "Hold them to go on";
        Darker = "darker", "Darker", "Hold them to go on";
    }
}

impl Deed {
    pub const COUNT: usize = Self::ALL.len();

    /// Goes on while the keys are held.
    pub fn goes_on(self) -> bool {
        matches!(self, Self::Louder | Self::Quieter | Self::Brighter | Self::Darker)
    }

    /// Those whose names have all of these words, or how they start. `say` tells the name
    /// in the language of the island, but the English one counts as well.
    pub fn find(text: &str, say: impl Fn(&str) -> String) -> Vec<Self> {
        let text = text.to_lowercase();
        let typed: Vec<_> = text.split_whitespace().collect();
        if text.chars().filter(|c| c.is_alphanumeric()).count() < 3 {
            return Vec::new();
        }
        // where the first of them is, as the start of a name counts for more
        let at = |name: String| {
            let name = name.to_lowercase();
            let words: Vec<_> = name.split(|c: char| !c.is_alphanumeric()).collect();
            let place = |t: &&str| words.iter().position(|w| w.starts_with(*t));
            let places: Option<Vec<_>> = typed.iter().map(place).collect();
            places?.first().copied()
        };
        let ways = |d: &Self| [at(say(d.name())), at(d.name().into())].into_iter().flatten().min();
        let others = Self::ALL.iter().filter(|d| !matches!(d, Self::Open | Self::Quick));
        let mut all: Vec<_> = others.filter_map(|d| ways(d).map(|at| (at, *d))).collect();
        all.sort_by_key(|(at, _)| *at);
        all.into_iter().map(|(_, d)| d).collect()
    }

    /// The page it goes to, if that's all it does.
    pub fn tab(self) -> Option<Tab> {
        Some(match self {
            Self::Home => Tab::Home,
            Self::Music | Self::Week | Self::Wrap | Self::Stats | Self::Large => Tab::Music,
            Self::Going => Tab::Going,
            Self::Shelf | Self::Notes | Self::Copied | Self::Loads => Tab::Shelf,
            Self::Clock => Tab::Clock,
            Self::Controls => Tab::Controls,
            Self::Busy => Tab::Busy,
            Self::Weather => Tab::Weather,
            Self::Calendar => Tab::Calendar,
            Self::Hub => Tab::Hub,
            Self::Yours => Tab::Yours,
            _ => return None,
        })
    }

    fn read(word: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|d| d.word() == word)
    }
}

/// Which keys do what. No two things have the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcuts([Option<Shortcut>; Deed::COUNT]);

impl Default for Shortcuts {
    fn default() -> Self {
        let mut s = Self([None; Deed::COUNT]);
        s.set(Deed::Open, Some(Shortcut::USUAL));
        s.set(Deed::Quick, Some(Shortcut::QUICK));
        s
    }
}

impl Shortcuts {
    pub fn of(&self, d: Deed) -> Option<Shortcut> {
        self.0[d as usize]
    }

    /// What has these keys already.
    pub fn who(&self, keys: Shortcut) -> Option<Deed> {
        Deed::ALL.iter().copied().find(|d| self.of(*d) == Some(keys))
    }

    /// Whoever had these keys loses them.
    pub fn set(&mut self, d: Deed, keys: Option<Shortcut>) {
        if let Some(other) = keys.and_then(|k| self.who(k)) {
            self.0[other as usize] = None;
        }
        self.0[d as usize] = keys;
    }

    /// One line of the settings file, such as `keys play`. What's written first
    /// keeps its keys, except from how it comes.
    pub fn read(&mut self, word: &str, value: &str, seen: &mut Vec<Deed>) {
        let Some(d) = Deed::read(word) else { return };
        let keys = Shortcut::parse(value);
        let none = value.is_empty() || value == "off";
        if keys.is_none() && !none {
            return; // whatever that was
        }
        let taken = keys.and_then(|k| self.who(k)).is_some_and(|o| o != d && seen.contains(&o));
        if !taken {
            self.set(d, keys);
            seen.push(d);
        }
    }

    pub fn write(&self) -> String {
        let line = |d: &Deed| {
            let keys = self.of(*d).map_or("off".into(), Shortcut::write);
            format!("keys {} = {keys}\n", d.word())
        };
        Deed::ALL.iter().filter(|d| **d != Deed::Open).map(line).collect()
    }
}

/// Where an arrow goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Left,
    Up,
    Right,
    Down,
}

/// The next one that way from `from`, or `None` at the end of the page.
pub fn towards(all: &[(Hit, Area)], from: Area, way: Way) -> Option<Hit> {
    let (x, y) = from.middle();
    let far = |a: &Area| {
        // how far along, and how far off to the side
        let (dx, dy) = (a.middle().0 - x, a.middle().1 - y);
        // what lies above or below is close however wide it is
        let beside = (a.left - x).max(x - a.right).max(0.0);
        let (along, off) = match way {
            Way::Left => (-dx, dy.abs()),
            Way::Right => (dx, dy.abs()),
            Way::Up => (-dy, beside),
            Way::Down => (dy, beside),
        };
        // something on the next row isn't to the right of this
        let same = matches!(way, Way::Up | Way::Down) || off < 20.0;
        (along > 4.0 && same).then_some(along + 2.0 * off)
    };
    all.iter()
        .filter_map(|(h, a)| far(a).map(|d| (h, d)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(h, _)| *h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brain::View;
    use crate::places::{Button, Layout, Page, Slider, stops};
    use crate::settings::Extras;

    #[test]
    fn a_shortcut_reads_what_it_writes() {
        let usual = Shortcut::USUAL;
        assert_eq!(usual.write(), "Win + Alt + I");
        assert_eq!(Shortcut::parse("alt+WIN+i"), Some(usual));
        for text in ["Ctrl + Shift + F12", "F9", "Win + Ctrl + Alt + Shift + 7", "Ctrl + Page up"] {
            assert_eq!(Shortcut::parse(text).unwrap().write(), text);
        }
        for text in
            ["", "i", "Shift + I", "Alt", "Ctrl + ", "Ctrl + I + J", "Ctrl + F25", "Ctrl + ß"]
        {
            assert_eq!(Shortcut::parse(text), None, "{text}");
        }
    }

    #[test]
    fn finds_what_someone_types() {
        let german = |n: &str| if n == "Next song" { "Nächstes Lied" } else { n }.to_owned();
        let find = |text| Deed::find(text, german);
        assert_eq!(find("next so"), [Deed::Next]);
        assert_eq!(find("nächstes"), [Deed::Next]);
        assert_eq!(find("colour"), [Deed::Colour]);
        assert_eq!(find("mute")[..], []);
        // the start of a name comes first
        assert_eq!(find("microphone")[0], Deed::Microphone);
        assert_eq!(find("awake"), [Deed::Awake]);
        for text in ["", "a", "to", "buy milk", "play with the dog", "quick"] {
            assert_eq!(find(text), [], "{text}");
        }
    }

    #[test]
    fn the_quick_bar_keeps_its_keys() {
        let mut s = Shortcuts::default();
        assert_eq!(s.of(Deed::Quick).unwrap().write(), "Ctrl + K");
        assert_eq!(Shortcut::QUICK.wrong(), None);
        s.read("quick", "off", &mut Vec::new());
        assert_eq!(s.of(Deed::Quick), None);
        assert!(s.write().contains("keys quick = off\n"));
    }

    #[test]
    fn bad_keys_are_known() {
        let key = |text: &str| {
            let has = |w| text.contains(w);
            let last = text.rsplit('+').next().unwrap().trim();
            let key = match last {
                "Tab" => TAB,
                "Esc" => ESCAPE,
                "Del" => DELETE,
                "Caps" => 0x14,
                "Ä" => 0xDE,
                _ => Shortcut::key(last).unwrap(),
            };
            let (win, ctrl) = (has("Win"), has("Ctrl"));
            Shortcut { win, ctrl, alt: has("Alt"), shift: has("Shift"), key }
        };
        for (why, all) in [
            (Some(Wrong::Alone), &["K", "Shift + K", "Space", "Num 5", "Left"][..]),
            (Some(Wrong::Common), &["F5", "Shift + F3", "Ctrl + C", "Ctrl + F4", "Alt + Left"]),
            (
                Some(Wrong::Windows),
                &[
                    "Alt + F4",
                    "Alt + Tab",
                    "Ctrl + Esc",
                    "Ctrl + Shift + Esc",
                    "Win + L",
                    "Alt + Space",
                    "Ctrl + Alt + Del",
                    "Win + Tab",
                ],
            ),
            (Some(Wrong::Unknown), &["Ctrl + Alt + Ä", "Esc", "Tab"]),
            (
                None,
                &[
                    "Win + Alt + I",
                    "Ctrl + Alt + K",
                    "Ctrl + Shift + K",
                    "F13",
                    "Ctrl + F9",
                    "Alt + K",
                    "Ctrl + Alt + Space",
                    "Ctrl + Alt + Left",
                    "Win + Shift + 7",
                ],
            ),
        ] {
            for text in all {
                assert_eq!(key(text).wrong(), why, "{text}");
                // and what's fine can be kept
                let kept = Shortcut::parse(text);
                assert!(why.is_some() || kept == Some(key(text)), "{text}");
                assert!(why != Some(Wrong::Windows) || kept.is_none(), "{text}");
            }
        }
        assert!(key("Ctrl + Caps").is_half() && !key("Ctrl + K").is_half());
    }

    #[test]
    fn no_two_things_have_the_same_keys() {
        let keys = |t| Shortcut::parse(t);
        let mut s = Shortcuts::default();
        s.set(Deed::Next, keys("Ctrl + Alt + N"));
        assert_eq!(s.who(keys("Ctrl + Alt + N").unwrap()), Some(Deed::Next));
        s.set(Deed::Toggle, keys("Ctrl + Alt + N"));
        assert_eq!((s.of(Deed::Next), s.of(Deed::Toggle)), (None, keys("Ctrl + Alt + N")));
        // the same again changes nothing
        s.set(Deed::Toggle, keys("Ctrl + Alt + N"));
        assert_eq!(s.of(Deed::Toggle), keys("Ctrl + Alt + N"));
        s.set(Deed::Toggle, None);
        assert_eq!(s, Shortcuts::default());
    }

    #[test]
    fn every_deed_is_there_once() {
        assert_eq!(Deed::GROUPS.iter().map(|(_, all)| all.len()).sum::<usize>(), Deed::COUNT);
        for (i, d) in Deed::ALL.iter().enumerate() {
            assert_eq!((*d as usize, Deed::read(d.word())), (i, Some(*d)));
        }
    }

    #[test]
    fn arrows_go_where_they_point() {
        let page = Page::Player(Layout::new(Some(200.0), true, Extras::default()));
        let all = stops(View::Open(page));
        let from = |b: Button| all.iter().find(|(h, _)| *h == Hit::Button(b)).unwrap().1;
        let go = |b, way| towards(&all, from(b), way);
        assert_eq!(go(Button::Toggle, Way::Right), Some(Hit::Button(Button::Next)));
        assert_eq!(go(Button::Toggle, Way::Left), Some(Hit::Button(Button::Previous)));
        assert_eq!(go(Button::Toggle, Way::Up), Some(Hit::Bar(Slider::Progress, 0.0)));
        assert_eq!(go(Button::Toggle, Way::Down), None);
        assert_eq!(go(Button::Genius, Way::Right), None);
    }

    /// From anywhere to anywhere, or something could only be clicked.
    #[test]
    fn arrows_reach_everything() {
        let player = |e| Page::Player(Layout::new(Some(200.0), true, e));
        let (volume, light, microphone, gadgets) = (true, true, true, true);
        let controls = Page::Controls { volume, light, outputs: 3, apps: 4, microphone, gadgets };
        let pages = [player(Extras::default()), player(Extras::NONE), controls, Page::Clock(4)];
        let stats =
            crate::places::Stats { found: true, by: true, lists: [2, 1, 0], ..Default::default() };
        let more = [
            Page::Stats(stats),
            Page::Shelf(5, Default::default()),
            Page::Peek(true),
            Page::Going(4, true, false),
            Page::Running { stopwatch: true },
        ];
        let large = |e| Page::Large(Layout::new(Some(200.0), true, e));
        let large = [large(Extras::default()), large(Extras::NONE)];
        for page in pages.into_iter().chain(more).chain(large) {
            let all = stops(View::Open(page));
            for (start, _) in &all {
                let mut seen = vec![*start];
                let mut at = 0;
                while let Some(h) = seen.get(at).copied() {
                    let from = all.iter().find(|(o, _)| *o == h).unwrap().1;
                    for way in [Way::Left, Way::Up, Way::Right, Way::Down] {
                        if let Some(next) = towards(&all, from, way)
                            && !seen.contains(&next)
                        {
                            seen.push(next);
                        }
                    }
                    at += 1;
                }
                let missing: Vec<_> = all.iter().filter(|(h, _)| !seen.contains(h)).collect();
                assert!(missing.is_empty(), "{page:?} from {start:?}: {missing:?}");
            }
        }
    }
}
