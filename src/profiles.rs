//! Other looks and hiding rules for some apps, and a look as a code for others.

use crate::lang::say;
use crate::settings::{Settings, same_app};

/// What makes up a look, by the words in the settings file. Nothing in here says
/// anything about whoever chose it, as these also go into a code for others.
const LOOKS: [&str; 64] = [
    "look",
    "size",
    "place",
    "edge",
    "clock",
    "overview",
    "opens",
    "left",
    "right",
    "intro",
    "big",
    "big closes",
    "big stays",
    "aside",
    "big lyrics",
    "letters",
    "sky",
    "sun and air",
    "bounce",
    "length",
    "titles",
    "every",
    "pace",
    "bars",
    "rise",
    "lively",
    "colours",
    "strength",
    "speed",
    "waves",
    "black",
    "player",
    "tabs",
    "left out",
    "pc",
    "accent",
    "from",
    "names",
    "small",
    "wide",
    "roomy",
    "pages",
    "corner",
    "foot",
    "side",
    "times",
    "sung",
    "adlibs",
    "calls",
    "gives",
    "next",
    "soon",
    "cover",
    "drawn",
    "paint",
    "pair",
    "centred",
    "notes",
    "smileys",
    "second",
    "badges",
    "diffs",
    "beside",
    "syntax",
];
/// What some of it was called before. It's still read.
const OLD: [&str; 1] = ["keeps"];
/// What a profile can change besides that: when it's there at all.
const RULES: [&str; 15] = [
    "shows",
    "after",
    "comes",
    "throws",
    "song",
    "peek",
    "paused",
    "chats",
    "turns",
    "caps",
    "copied",
    "censor",
    "in call",
    "ahead",
    "downloads",
];

/// As many as there can be, and the apps of one.
pub const PROFILES: usize = 6;
pub const APPS: usize = 12;
const NAME: usize = 20;

/// Which one is in use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Uses {
    #[default]
    None,
    /// Whichever has the app that's in front.
    ByApp,
    One(usize),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Profile {
    pub name: String,
    /// The files of the programs it comes with.
    pub apps: Vec<String>,
    /// What's different with it, as in the settings file.
    pub sets: Vec<(String, String)>,
}

impl Profile {
    /// What it's called, without what would end the name in the file.
    pub fn named(name: &str) -> String {
        let fine = |c: &char| !c.is_control() && !"=|;".contains(*c);
        name.trim_start().chars().filter(fine).take(NAME).collect()
    }

    /// Those that are there at first.
    pub fn usual() -> Vec<Self> {
        let one = |name: &str, apps: &[&str], sets: &[(&str, &str)]| Self {
            name: say(name).into(),
            apps: apps.iter().map(|a| a.to_string()).collect(),
            sets: sets.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        };
        vec![
            one(
                "Gaming",
                &["steam.exe"],
                &[("second", "hide"), ("shows", "hover"), ("peek", "hide")],
            ),
            one(
                "Work",
                &["Code.exe", "WINWORD.EXE", "EXCEL.EXE", "POWERPNT.EXE"],
                &[("clock", "show"), ("colours", "still"), ("strength", "0.40")],
            ),
            one(
                "Music",
                &["Spotify.exe"],
                &[("colours", "flow"), ("strength", "1.00"), ("wide", "360"), ("cover", "record")],
            ),
        ]
    }

    /// For the settings file, after its name.
    pub fn write(&self) -> String {
        let sets: Vec<_> = self.sets.iter().map(|(k, v)| format!("{k}={v}")).collect();
        format!("{} | {}", self.apps.join("; "), sets.join("; "))
    }

    pub fn read(name: &str, value: &str) -> Option<Self> {
        let name = Self::named(name).trim_end().to_owned();
        let (apps, sets) = value.split_once('|').unwrap_or((value, ""));
        let apps = apps.split(';').map(str::trim).filter(|a| !a.is_empty());
        let fits = |k: &&str| [&LOOKS[..], &RULES, &OLD].iter().any(|all| all.contains(k));
        let sets = sets.split(';').filter_map(|s| s.split_once('='));
        let sets = sets.map(|(k, v)| (k.trim(), v.trim())).filter(|(k, _)| fits(k));
        (!name.is_empty()).then(|| Self {
            name,
            apps: apps.take(APPS).map(Into::into).collect(),
            sets: sets.map(|(k, v)| (k.into(), v.into())).collect(),
        })
    }

    /// What it's for, in a few words.
    pub fn about(&self) -> String {
        let name = |a: &String| {
            let file = a.rsplit(['\\', '/']).next().unwrap_or(a);
            let low = file.to_lowercase();
            low.strip_suffix(".exe").map_or(file, |s| &file[..s.len()]).to_owned()
        };
        let apps = match &self.apps[..] {
            [] => "No apps yet".into(),
            [a] => format!("With {}", name(a)),
            [a, b] => format!("With {} and {}", name(a), name(b)),
            [a, rest @ ..] => format!("With {} and {} others", name(a), rest.len()),
        };
        let changes = match self.sets.len() {
            0 => "changes nothing yet".into(),
            1 => "1 thing is different".into(),
            n => format!("{n} things are different"),
        };
        format!("{apps} · {changes}")
    }
}

/// `key` and `value` of everything in the settings file.
fn lines(s: &Settings) -> Vec<(String, String)> {
    let text = s.write();
    let pairs = text.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('='));
    pairs.map(|(k, v)| (k.trim().into(), v.trim().into())).collect()
}

fn value<'a>(all: &'a [(String, String)], key: &str) -> &'a str {
    all.iter().find(|(k, _)| k == key).map_or("", |(_, v)| v)
}

fn text(all: impl IntoIterator<Item = (String, String)>) -> String {
    all.into_iter().map(|(k, v)| format!("{k} = {v}\n")).collect()
}

impl Settings {
    /// How it is while this profile is in use.
    pub fn with(&self, profile: Option<usize>) -> Self {
        let mut s = self.clone();
        if let Some(p) = profile.and_then(|i| self.profiles.get(i)) {
            s.take(&text(p.sets.clone()));
        }
        s
    }

    /// The other way round: what someone changed while a profile was in use, over
    /// what there was before. The profile keeps whatever it can.
    pub fn without(&self, before: &Self, profile: Option<usize>) -> Self {
        let mut s = self.clone();
        let Some(i) = profile.filter(|i| *i < s.profiles.len()) else { return s };
        let (now, then) = (lines(self), lines(before));
        let keys = || LOOKS.iter().chain(&RULES);
        s.take(&text(keys().map(|k| (k.to_string(), value(&then, k).into()))));
        let other = keys().filter(|k| value(&now, k) != value(&then, k));
        s.profiles[i].sets = other.map(|k| (k.to_string(), value(&now, k).into())).collect();
        s
    }

    /// The profile that comes with this program.
    pub fn profile_for(&self, app: &str) -> Option<usize> {
        self.profiles.iter().position(|p| p.apps.iter().any(|a| same_app(a, app)))
    }
}

/// What a code starts with.
const START: &str = "island-look";

fn sum(text: &str) -> String {
    let add = |h: u32, b: u8| (h ^ b as u32).wrapping_mul(16_777_619);
    let h = text.bytes().filter(|b| !b.is_ascii_whitespace()).fold(2_166_136_261, add);
    format!("{:04x}", (h >> 16 ^ h) & 0xffff)
}

/// The look as a line that can be sent to anyone: only what isn't as it came, in
/// words, so everyone sees what's in it. The end tells whether all of it arrived.
pub fn code(s: &Settings) -> String {
    let (now, usual) = (lines(s), lines(&Settings::default()));
    let other = LOOKS.iter().filter(|k| value(&now, k) != value(&usual, k));
    let all: Vec<_> = other.map(|k| format!("{k}={}", value(&now, k).replace(", ", ","))).collect();
    let all = all.join("; ");
    format!("{START} {all} #{}", sum(&all)).replace("  ", " ")
}

/// The settings with the look of such a code, wherever it's in a message.
pub fn decode(code: &str, s: &Settings) -> Option<Settings> {
    let (_, rest) = code.split_once(START)?;
    let (all, check) = rest.split_once('#')?;
    let check: String = check.trim_start().chars().take(4).collect();
    if !sum(all).eq_ignore_ascii_case(&check) {
        return None;
    }
    let sets = all.split(';').filter_map(|p| p.split_once('='));
    let sets = sets.map(|(k, v)| (k.trim(), v.split_whitespace().collect::<Vec<_>>().join(" ")));
    let fits = |k: &&str| LOOKS.contains(k) || OLD.contains(k);
    let sets = sets.filter(|(k, _)| fits(k)).map(|(k, v)| (k.to_string(), v));
    let usual = lines(&Settings::default());
    let mut new = s.clone();
    new.take(&text(LOOKS.iter().map(|k| (k.to_string(), value(&usual, k).into()))));
    new.take(&text(sets));
    Some(new)
}

/// How the settings were, step by step.
#[derive(Debug, Default)]
pub struct Steps {
    back: Vec<Settings>,
    ahead: Vec<Settings>,
}

impl Steps {
    const MOST: usize = 50;

    /// Whether that's another step, and not only the sidebar that was folded in.
    pub fn is_one(before: &Settings, after: &Settings) -> bool {
        let same = (after.sidebar, after.guided);
        Settings { sidebar: same.0, guided: same.1, ..before.clone() } != *after
    }

    pub fn note(&mut self, before: Settings) {
        self.ahead.clear();
        self.back.push(before);
        if self.back.len() > Self::MOST {
            self.back.remove(0);
        }
    }

    pub fn undo(&mut self, now: &Settings) -> Option<Settings> {
        let to = self.back.pop()?;
        self.ahead.push(now.clone());
        Some(to)
    }

    pub fn redo(&mut self, now: &Settings) -> Option<Settings> {
        let to = self.ahead.pop()?;
        self.back.push(now.clone());
        Some(to)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Closes, Colours, Look, Shape};

    #[test]
    fn all_of_them_are_in_the_file() {
        let all = lines(&Settings::default());
        for k in LOOKS.iter().chain(&RULES) {
            assert_eq!(all.iter().filter(|(o, _)| o == k).count(), 1, "{k}");
        }
        // none of these may get into a code
        for k in ["places", "near", "spotify", "quiet", "with", "over", "screen", "profile"] {
            assert!(!LOOKS.contains(&k));
        }
    }

    #[test]
    fn what_was_called_something_else_still_counts() {
        let old = Profile::read("Old", "| keeps=off; size=1.2").unwrap();
        let s = Settings { profiles: vec![old], ..Settings::default() };
        assert_eq!(s.with(Some(0)).closes[0], Closes::Pointer);
        let all = "keeps=off;size=1.2";
        let new = decode(&format!("{START}{all}#{}", sum(all)), &Settings::default()).unwrap();
        assert_eq!((new.closes[0], new.size), (Closes::Pointer, 1.2));
        // once something else is changed, it's by its new name
        let set = Settings { size: 1.4, ..s.with(Some(0)) };
        let after = set.without(&s, Some(0));
        assert_eq!(after.with(Some(0)).closes[0], Closes::Pointer);
        assert!(after.profiles[0].sets.iter().all(|(k, _)| k != "keeps"));
    }

    #[test]
    fn a_profile_changes_only_what_it_is_for() {
        let base = Settings { size: 1.2, ..Settings::default() };
        let game = base.with(Some(0));
        assert!(game.hides && !game.second && game.size == 1.2 && !base.hides);
        // what's changed meanwhile stays in it, and the rest is for everything
        let new = Settings { look: Look::Floating, rain: false, ..game.clone() };
        let after = new.without(&base, Some(0));
        assert_eq!((after.look, after.hides, after.rain), (base.look, false, false));
        assert_eq!(after.with(Some(0)), Settings { profiles: after.profiles.clone(), ..new });
        assert_eq!(after.with(Some(1)).look, base.look);
        // what's the same again is nothing special any more
        let back = Settings { hides: false, ..after.with(Some(0)) }.without(&after, Some(0));
        assert!(back.profiles[0].sets.iter().all(|(k, _)| k != "shows"));
        assert_eq!(base.with(None).without(&base, None), base);
        assert_eq!(base.with(Some(99)), base);
    }

    #[test]
    fn the_file_keeps_them() {
        let mut s = Settings::default();
        assert_eq!(s.profile_for(r"C:\Games\Steam\STEAM.exe"), Some(0));
        s.profiles.remove(1);
        s.profiles[0].apps.push(r"C:\My games\it's = fun.exe".into());
        for uses in [Uses::None, Uses::ByApp, Uses::One(1)] {
            s.uses = uses;
            assert_eq!(Settings::parse(&s.write()), s);
        }
        s.profiles.clear();
        s.uses = Uses::None;
        assert_eq!(Settings::parse(&s.write()), s);
        assert_eq!(Settings::parse("profile = nobody").uses, Uses::None);
        // someone's own settings don't get in there
        let odd = Profile::read("A", "a.exe | places=here; size=1.1").unwrap();
        assert_eq!(odd.sets, [("size".to_string(), "1.1".to_string())]);
        assert_eq!(Profile::named(" Mine | = ; 2"), "Mine    2");
    }

    #[test]
    fn a_look_goes_to_a_friend_and_nothing_else() {
        let mine = Settings {
            look: Look::Floating,
            cover: Shape::Record,
            colours: Colours::Still,
            client: "0123456789abcdef0123456789abcdef".into(),
            rain: false,
            ..Settings::default()
        };
        let words = code(&mine);
        assert!(words.len() < 90 && !words.contains("0123"), "{words}");
        let theirs = Settings { size: 1.4, sky: true, history: false, ..Settings::default() };
        // with what chats do to it
        let sent = format!("look at this:\n{} cool, right?", words.replace("; ", ";\n "));
        let new = decode(&sent, &theirs).unwrap();
        assert_eq!((new.look, new.cover, new.size), (Look::Floating, Shape::Record, 1.0));
        assert!(!new.history && new.client.is_empty() && new.rain && !new.sky);
        assert_eq!(code(&new), words);
        assert_eq!(decode(&words[..words.len() - 9], &theirs), None);
        assert_eq!(decode(&words.replace("still", "off"), &theirs), None);
        assert_eq!(decode("hello", &theirs), None);
        // the usual look is one as well
        let plain = code(&Settings::default());
        assert_eq!(decode(&plain, &mine).unwrap().look, Look::Edge);
    }

    #[test]
    fn steps_go_back_and_forth() {
        let mut steps = Steps::default();
        let all: Vec<_> =
            (0..4).map(|i| Settings { soon: 10.0 + i as f32, ..Settings::default() }).collect();
        all[..3].iter().for_each(|s| steps.note(s.clone()));
        assert_eq!(steps.undo(&all[3]).as_ref(), Some(&all[2]));
        assert_eq!(steps.undo(&all[2]).as_ref(), Some(&all[1]));
        assert_eq!(steps.redo(&all[1]).as_ref(), Some(&all[2]));
        steps.note(all[2].clone());
        assert_eq!(steps.redo(&all[3]), None);
        (0..99).for_each(|_| steps.note(all[0].clone()));
        assert_eq!(steps.back.len(), Steps::MOST);
        let folded = Settings { sidebar: false, ..all[0].clone() };
        assert!(!Steps::is_one(&all[0], &folded) && Steps::is_one(&all[0], &all[1]));
    }
}
