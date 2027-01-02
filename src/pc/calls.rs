//! Whether someone is in a call, whatever the app. Windows only knows which programs have
//! the microphone open and which make sound, so this makes sense of that.

use crate::pc::live::User;

/// One program, by what it does with the sound right now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heard {
    pub path: String,
    pub name: String,
    /// It has the microphone.
    pub hears: bool,
    /// It could have it any time, but doesn't take it. That's how some mute themselves.
    pub waits: bool,
    pub sounds: bool,
    /// Whether it's muted, by its own account.
    pub says: Option<bool>,
    /// It says it's in a call.
    pub joined: bool,
    /// Every microphone it has is off in Windows.
    pub silenced: bool,
}

impl Heard {
    /// One that doesn't say so only stops listening.
    fn muted(&self, hears: bool) -> bool {
        self.says.unwrap_or(!hears) || self.silenced
    }
}

/// A microphone of Windows that a program has.
pub struct Mic {
    pub id: String,
    pub off: bool,
    /// It's listening to it right now.
    pub used: bool,
}

/// Those the island switched off, and for which program. What was off before isn't its own.
#[derive(Debug, Default)]
pub struct Switched(pub Vec<(String, String)>);

impl Switched {
    /// The microphones to switch when a program is muted, or not any more. `freed` means its
    /// own mute was in the way and is gone.
    pub fn turn(&mut self, path: &str, mics: &[Mic], on: bool, freed: bool) -> Vec<String> {
        if on {
            let new: Vec<_> = mics.iter().filter(|m| !m.off).map(|m| m.id.clone()).collect();
            self.0.extend(new.iter().map(|id| (path.into(), id.clone())));
            return new;
        }
        let ours = self.0.extract_if(.., |(p, _)| p.eq_ignore_ascii_case(path));
        let back: Vec<_> = ours.map(|(_, id)| id).collect();
        if !back.is_empty() || freed {
            return back;
        }
        // nothing else was in the way, so these are what you want on
        let used = mics.iter().any(|m| m.used);
        let mics = mics.iter().filter(|m| m.used || !used);
        if mics.clone().all(|m| m.off) { mics.map(|m| m.id.clone()).collect() } else { back }
    }
}

/// Seconds until someone's gone for good. Calls let go for a moment when the headset
/// changes.
const GONE: f64 = 3.0;
/// Until a program that isn't there for calls is in one.
const SURE: f64 = 3.0;
/// The same for one that only plays sound, which can be a video in a chat.
const SILENT: f64 = 8.0;

/// They have the microphone for something else: recording, dictating, or changing how a
/// voice sounds.
const OTHERS: [&str; 34] = [
    "obs64",
    "obs32",
    "obs.exe",
    "streamlabs",
    "xsplit",
    "audacity",
    "ocenaudio",
    "reaper",
    "ableton",
    "fl64",
    "cubase",
    "studio one",
    "voicemod",
    "nvidia broadcast",
    "krisp",
    "sonar",
    "steelseries",
    "wavelink",
    "voicemeeter",
    "fxsound",
    "soundrecorder",
    "voicerecorder",
    "sharex",
    "medal",
    "gamebar",
    "snippingtool",
    "svchost",
    "audiodg",
    "nvcontainer",
    "textinputhost",
    "dragon",
    "wispr",
    "spotify",
    "island",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub user: User,
    pub since: f64,
    /// Nobody hears anything.
    pub muted: bool,
    last: f64,
}

#[derive(Debug, Default)]
pub struct Calls {
    pub now: Option<Call>,
    /// Those that may be in one, and since when.
    maybe: Vec<(String, f64)>,
}

/// The same by the name people know, if it's there for calls.
fn known(h: &Heard) -> Option<User> {
    User { name: h.name.clone(), app: h.path.clone() }.calls()
}

fn other(path: &str) -> bool {
    let file = path.rsplit('\\').next().unwrap_or(path).to_lowercase();
    OTHERS.iter().any(|o| file.contains(o))
}

impl Calls {
    /// `noted` is an app for calls that has the microphone, as far as Windows wrote that down.
    pub fn look(&mut self, now: f64, heard: &[Heard], noted: Option<&User>) {
        if let Some(c) = &mut self.now {
            let calls = c.user.calls().is_some();
            let same = |u: &User| {
                u.app.eq_ignore_ascii_case(&c.user.app) || calls && u.name == c.user.name
            };
            let ours = heard.iter().filter(|h| match known(h) {
                Some(u) => same(&u),
                None => h.path.eq_ignore_ascii_case(&c.user.app),
            });
            let hears = ours.clone().any(|h| h.hears) || noted.is_some_and(same);
            // a page with a call goes on to play music when it's over
            let sounds = calls && ours.clone().any(|h| h.sounds || h.joined);
            if hears || sounds {
                (c.last, c.muted) = (now, !hears);
            }
            if let Some(h) = ours.max_by_key(|h| (h.says.is_some(), h.hears)) {
                c.muted = h.muted(hears);
            }
            if now - c.last > GONE {
                self.now = None;
            }
        }
        if self.now.is_some() {
            self.maybe.clear();
            return;
        }
        let surely = heard.iter().filter(|h| h.hears || h.joined);
        let surely = surely.filter_map(|h| Some((known(h)?, h.muted(h.hears)))).next();
        if let Some((user, muted)) = surely.or(noted.map(|u| (u.clone(), false))) {
            self.now = Some(Call { user, since: now, muted, last: now });
            return;
        }
        let may = |h: &&Heard| match known(h) {
            Some(_) => h.waits && h.sounds,
            None => h.hears && !other(&h.path),
        };
        let maybe: Vec<_> = heard.iter().filter(may).collect();
        self.maybe.retain(|(p, _)| maybe.iter().any(|h| h.path == *p));
        for h in maybe {
            let Some((_, since)) = self.maybe.iter().find(|(p, _)| *p == h.path) else {
                self.maybe.push((h.path.clone(), now));
                continue;
            };
            let user = known(h);
            // who only listens may as well record
            let (long, muted) = if user.is_some() { (SILENT, true) } else { (SURE, false) };
            if now - since >= long && h.sounds {
                let user = user.unwrap_or(User { name: h.name.clone(), app: h.path.clone() });
                self.now = Some(Call { user, since: *since, muted, last: now });
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(file: &str, [hears, waits, sounds]: [bool; 3]) -> Heard {
        let path = format!(r"C:\Apps\{file}.exe");
        Heard { path, name: file.into(), hears, waits, sounds, ..Heard::default() }
    }

    /// Who's in a call after so many seconds of that, and whether muted.
    fn after(c: &mut Calls, from: f64, seconds: usize, all: &[Heard]) -> Option<(String, bool)> {
        (0..=seconds).for_each(|s| c.look(from + s as f64, all, None));
        c.now.as_ref().map(|c| (c.user.name.clone(), c.muted))
    }

    #[test]
    fn whoever_says_it_is_muted_is() {
        let mut c = Calls::default();
        let says = |[hears, sounds]: [bool; 2], off| Heard {
            says: Some(off),
            joined: true,
            ..heard("Discord", [hears, !hears, sounds])
        };
        // joined muted, and nobody says a word
        assert_eq!(
            after(&mut c, 0.0, 0, &[says([false; 2], true)]),
            Some(("Discord".into(), true))
        );
        assert!(after(&mut c, 1.0, 60, &[says([false; 2], true)]).unwrap().1);
        // it can go on listening while it's muted
        assert!(after(&mut c, 70.0, 1, &[says([true; 2], true)]).unwrap().1);
        assert!(!after(&mut c, 80.0, 1, &[says([true; 2], false)]).unwrap().1);
        let silenced = Heard { silenced: true, ..says([true; 2], false) };
        assert!(after(&mut c, 90.0, 1, &[silenced]).unwrap().1);
        assert_eq!(after(&mut c, 100.0, 5, &[]), None);
    }

    #[test]
    fn a_microphone_you_switched_off_stays_off() {
        let mic = |id: &str, off, used| Mic { id: id.into(), off, used };
        let mut s = Switched::default();
        // one of two was off already
        let two = [mic("a", false, true), mic("b", true, false)];
        assert_eq!(s.turn("Zoom", &two, true, false), ["a"]);
        let two = [mic("a", true, true), mic("b", true, false)];
        assert_eq!(s.turn("zoom", &two, false, false), ["a"]);
        assert!(s.0.is_empty());
        // Discord's own mute was in the way, and that's all you took back
        let off = [mic("a", true, true)];
        assert!(s.turn("Discord", &off, false, true).is_empty());
        // then it's this one you mean
        assert_eq!(s.turn("Discord", &off, false, false), ["a"]);
        // it has another headset meanwhile
        s.turn("Zoom", &[mic("a", false, true)], true, false);
        assert_eq!(s.turn("Zoom", &[mic("c", false, true)], false, false), ["a"]);
        assert!(s.turn("Zoom", &[mic("c", false, true)], false, false).is_empty());
    }

    #[test]
    fn a_call_starts_and_ends() {
        let mut c = Calls::default();
        let talks = [heard("Discord", [true, false, true])];
        assert_eq!(after(&mut c, 0.0, 0, &talks), Some(("Discord".into(), false)));
        // muted in the app, it only plays what others say
        let muted = [heard("Discord", [false, true, true])];
        assert_eq!(after(&mut c, 10.0, 60, &muted), Some(("Discord".into(), true)));
        assert_eq!(after(&mut c, 80.0, 1, &talks), Some(("Discord".into(), false)));
        // another headset
        assert!(after(&mut c, 82.0, 1, &[]).is_some());
        assert_eq!(c.now.as_ref().unwrap().since, 0.0);
        assert_eq!(after(&mut c, 84.0, 3, &[]), None);
    }

    #[test]
    fn joined_without_a_voice() {
        let muted = [heard("Discord", [false, true, true])];
        let mut c = Calls::default();
        assert_eq!(after(&mut c, 0.0, 5, &muted), None);
        assert_eq!(after(&mut c, 6.0, 4, &muted), Some(("Discord".into(), true)));
        // a ping or a video in a chat is no call
        assert_eq!(
            after(&mut Calls::default(), 0.0, 60, &[heard("Discord", [false, false, true])]),
            None
        );
    }

    #[test]
    fn any_app_can_be_in_one() {
        for file in ["chrome", "valorant", "Some new app"] {
            let mut c = Calls::default();
            let talks = [heard(file, [true, false, true])];
            assert_eq!(after(&mut c, 0.0, 2, &talks), None, "{file}");
            assert_eq!(after(&mut c, 3.0, 1, &talks), Some((file.into(), false)));
            // the page plays a video afterwards
            assert_eq!(after(&mut c, 5.0, 4, &[heard(file, [false, false, true])]), None);
        }
        for file in ["obs64", "Voicemod", "NVIDIA Broadcast"] {
            let all = [heard(file, [true, false, true])];
            assert_eq!(after(&mut Calls::default(), 0.0, 60, &all), None, "{file}");
        }
        // it only records
        let all = [heard("Some new app", [true, false, false])];
        assert_eq!(after(&mut Calls::default(), 0.0, 60, &all), None);
    }

    #[test]
    fn what_windows_wrote_down_counts_as_well() {
        let teams = User::new("MSTeams_8wekyb3d8bbwe").calls().unwrap();
        let mut c = Calls::default();
        c.look(0.0, &[], Some(&teams));
        assert_eq!(c.now.as_ref().unwrap().user, teams);
        c.look(9.0, &[], None);
        assert_eq!(c.now, None);
    }
}
