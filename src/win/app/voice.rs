//! Voice notes: recording one, playing it, and what becomes of its file.

use std::sync::Mutex;
use std::thread;

use island::desk::notes::{Notes, Voice};
use island::music::song::clock;
use island::music::sounds;
use island::music::waves::{self, SPEEDS, Wave};
use windows::Win32::Foundation::{E_ACCESSDENIED, ERROR_NOT_FOUND};

use super::super::draw::ink::{Spoken, VoiceFace};
use super::super::music::voice::{RATE, Recorder};
use super::*;

/// The recording, on the small island.
pub(super) const VOICE: &str = "own:voice";
const ALLOWS: &str = "ms-settings:privacy-microphone";
/// Fewer samples than this were a slip.
const SHORTEST: usize = RATE as usize / 2;
/// No more bars than this fit anywhere while it's recorded.
const HEARD: usize = 72;

/// The voice note that's played, or was paused.
struct Plays {
    id: u64,
    /// How long it is, where it went on from, and when that was, unless it's paused.
    long: f32,
    from: f32,
    since: Option<f64>,
    sound: Opened,
}

/// What was said, so its file is only opened once.
#[derive(Default)]
struct Opened {
    all: Vec<i16>,
    /// The same at one of the other speeds.
    sped: Option<(usize, Vec<i16>)>,
}

impl Opened {
    /// All from this sample on, at that speed.
    fn after(&mut self, from: usize, fast: usize) -> &[i16] {
        let by = SPEEDS[fast].0;
        if by <= 1.0 {
            return &self.all[from..];
        }
        let sped = self.sped.take().filter(|(f, _)| *f == fast);
        let sped = sped.unwrap_or_else(|| (fast, waves::faster(&self.all, by)));
        let (_, sped) = self.sped.insert(sped);
        &sped[((from as f32 / by) as usize).min(sped.len())..]
    }
}

impl Plays {
    fn at(&self, now: f64, by: f32) -> f32 {
        let gone = self.since.map_or(0.0, |s| (now - s) as f32 * by);
        (self.from + gone).min(self.long)
    }
}

pub(super) struct Voices {
    folder: PathBuf,
    recorder: Option<Recorder>,
    plays: Option<Plays>,
    /// Which of the speeds it has.
    fast: usize,
    /// The bars of each, once its file was read.
    waves: Arc<Mutex<HashMap<u64, Wave>>>,
}

impl Voices {
    pub fn new(store: &Store, notes: &Notes) -> Self {
        let new = Self::at(store.voices());
        // without any notes, Windows may just not have opened them
        if !notes.all().is_empty() {
            new.tidy(notes);
        }
        new.read_waves(notes);
        new
    }

    fn at(folder: PathBuf) -> Self {
        Self { folder, recorder: None, plays: None, fast: 0, waves: Arc::default() }
    }

    fn file(&self, id: u64) -> PathBuf {
        self.folder.join(format!("{id:x}.locked"))
    }

    /// Long ones take a moment, so that's done aside.
    fn read_waves(&self, notes: &Notes) {
        let voices = notes.all().iter().filter_map(|l| l.voice);
        let files: Vec<_> = voices.map(|v| (v.id, self.file(v.id))).collect();
        if files.is_empty() {
            return;
        }
        let waves = self.waves.clone();
        thread::spawn(move || {
            for (id, file) in files {
                let wav = store::take_bytes(&file).ok().flatten();
                let Some(all) = wav.and_then(|w| sounds::said(&w)) else {
                    continue;
                };
                let wave = waves::wave(&all);
                if let Ok(mut w) = waves.lock() {
                    w.insert(id, wave);
                }
            }
        });
    }

    fn wave(&self, id: u64) -> Wave {
        self.waves.lock().ok().and_then(|w| w.get(&id).copied()).unwrap_or([0; waves::BARS])
    }

    /// Those whose notes are gone go as well.
    fn tidy(&self, notes: &Notes) {
        // some of the notes may only not be known right now
        if store::is_unread(&self.folder.with_file_name("notes.locked")) {
            return;
        }
        for file in std::fs::read_dir(&self.folder).into_iter().flatten().flatten() {
            let path = file.path();
            let id = path.file_stem().and_then(|n| u64::from_str_radix(n.to_str()?, 16).ok());
            let known = |id| notes.all().iter().any(|l| l.voice.is_some_and(|v| v.id == id));
            if id.is_some_and(|id| !known(id)) {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    /// Ends the recording and makes a note of it, or says why there's none. `None` if
    /// nothing was recorded.
    pub fn end(
        &mut self,
        notes: &mut Notes,
    ) -> Option<std::result::Result<Voice, (&'static str, Tap)>> {
        let recorder = self.recorder.take()?;
        let id = recorder.id;
        Some(match recorder.end() {
            Ok(all) if all.len() < SHORTEST => Err(("That was too short", Tap::Nothing)),
            Ok(all) if all.iter().all(|s| *s == 0) => {
                Err(("The microphone heard nothing", Tap::Open(Tab::Controls)))
            }
            Ok(all) => {
                let voice = Voice { id, seconds: all.len().div_ceil(RATE as usize) as u32 };
                if store::keep_bytes(&self.file(id), &sounds::file(&all, 1, RATE)) {
                    notes.speak(voice);
                    if let Ok(mut w) = self.waves.lock() {
                        w.insert(id, waves::wave(&all));
                    }
                    Ok(voice)
                } else {
                    Err(("The voice note couldn’t be saved", Tap::Nothing))
                }
            }
            Err(e) if e.code() == E_ACCESSDENIED => {
                Err(("Windows keeps the microphone from the island", Tap::Link(ALLOWS.into())))
            }
            Err(e) if e.code() == ERROR_NOT_FOUND.to_hresult() => {
                Err(("There’s no microphone", Tap::Nothing))
            }
            Err(_) => Err(("The microphone can’t be used right now", Tap::Nothing)),
        })
    }
}

impl App {
    pub(super) fn records(&self) -> bool {
        self.more.voices.recorder.is_some()
    }

    /// How long it has been recording.
    pub(super) fn recorded(&self) -> Option<String> {
        self.tasks.get(VOICE).filter(|_| self.records()).map(|t| t.face(self.now()).text)
    }

    /// Starts a voice note, or ends the one that's being recorded.
    pub(super) fn record(&mut self) {
        if self.records() {
            return self.end_voice();
        }
        self.quiet_voice();
        // its line makes room for the recording
        if self.is_writing() && self.typing.is_some() {
            self.write_note();
            self.stop_typing();
        }
        let muted = self.sound.as_ref().and_then(Sound::microphone_muted) == Some(true);
        let wrong = if muted {
            Some("The microphone is off")
        } else if self.more.notes.is_full() {
            Some("There are too many notes")
        } else {
            None
        };
        self.calls_until = self.now() + self.settings.notes as f64;
        if let Some(words) = wrong {
            return self.say(words.into(), Icon::Microphone, Tap::Nothing, None);
        }
        let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        self.more.voices.recorder = Some(Recorder::start(now.map_or(0, |d| d.as_millis() as u64)));
        let news = tasks::News {
            id: VOICE.into(),
            title: "Voice note".to_owned(),
            about: "Recording".to_owned(),
            held: true,
            ..tasks::News::default()
        };
        self.tasks.hear(news, self.now());
        self.stage.pick(Going::Task(VOICE.into()));
        self.see_tasks();
    }

    pub(super) fn end_voice(&mut self) {
        let more = &mut self.more;
        let Some(done) = more.voices.end(&mut more.notes) else { return };
        self.tasks.end(VOICE);
        self.see_tasks();
        self.calls_until = self.now() + self.settings.notes as f64;
        match done {
            Ok(v) => {
                self.more.first_note();
                self.keep_notes();
                // there it's on the list already
                if !self.is_writing() {
                    let words = format!("A voice note of {} is kept", clock(v.seconds as f32));
                    self.say(words, Icon::Microphone, Tap::Notes, None);
                }
            }
            Err((words, tap)) => self.say(words.into(), Icon::Microphone, tap, None),
        }
    }

    /// Nobody wants to keep what's being recorded.
    pub(super) fn drop_voice(&mut self) {
        self.more.voices.recorder = None;
        self.tasks.end(VOICE);
        self.see_tasks();
        self.calls_until = self.now() + self.settings.notes as f64;
    }

    /// What was heard so far, while it's recorded.
    pub(super) fn hears(&self) -> Option<Spoken> {
        let (bars, on) = self.more.voices.recorder.as_ref()?.heard(HEARD);
        let bars = bars.into_iter().map(|b| step(b, 24.0)).collect();
        Some(Spoken { bars, on: if self.motion { step(on, 12.0) } else { 1.0 } })
    }

    /// Every half a second.
    pub(super) fn see_voice(&mut self) {
        if self.more.voices.recorder.as_ref().is_some_and(Recorder::is_over) {
            self.end_voice();
        }
        let Some((at, long)) = self.played() else { return };
        if at >= long {
            self.quiet_voice();
        } else if !sound::speaks() {
            // something else is heard now, so it waits
            self.hold_voice();
        }
    }

    /// Where the one that's played is, and how long it is.
    fn played(&self) -> Option<(f32, f32)> {
        let v = &self.more.voices;
        v.plays.as_ref().map(|p| (p.at(self.now(), SPEEDS[v.fast].0), p.long))
    }

    /// In how many seconds its picture changes by itself.
    pub(super) fn voice_changes_in(&self) -> Option<f64> {
        let plays = self.more.voices.plays.as_ref().is_some_and(|p| p.since.is_some());
        match self.records() {
            true if self.motion => Some(DANCE.as_secs_f64()),
            true => Some(1.0 / waves::EACH_SECOND as f64),
            false => plays.then(|| PROGRESS.as_secs_f64() / 2.0),
        }
    }

    /// It's played, or was paused in between.
    pub(super) fn is_open(&self, v: Voice) -> bool {
        self.more.voices.plays.as_ref().is_some_and(|p| p.id == v.id)
    }

    pub(super) fn voice_face(&self, v: Voice, row: usize) -> VoiceFace {
        let all = &self.more.voices;
        let plays = all.plays.as_ref().filter(|p| p.id == v.id);
        let (at, long) = match self.played().filter(|_| plays.is_some()) {
            Some((at, long)) => (at, long),
            None => (0.0, v.seconds as f32),
        };
        let held = match self.held {
            Some(Hit::Bar(Slider::Voice(i), part)) if i == row => Some(part),
            _ => None,
        };
        let part = held.unwrap_or(at / long.max(0.1));
        let counts = plays.is_some() || held.is_some();
        VoiceFace {
            bars: all.wave(v.id),
            part: step(part, 400.0),
            plays: plays.is_some_and(|p| p.since.is_some()),
            counts,
            text: clock(if counts { part * long } else { long }),
            fast: SPEEDS[all.fast].1,
        }
    }

    /// Returns what was played until now.
    fn quiet_voice(&mut self) -> Option<Plays> {
        let plays = self.more.voices.plays.take()?;
        // something else may have taken its place
        if sound::speaks() {
            sound::quiet();
        }
        Some(plays)
    }

    /// It stays where it is.
    fn hold_voice(&mut self) {
        let at = self.played().map_or(0.0, |p| p.0);
        if let Some(p) = &mut self.more.voices.plays {
            (p.from, p.since) = (at, None);
        }
        if sound::speaks() {
            sound::quiet();
        }
    }

    /// Plays it, or pauses that.
    pub(super) fn play_voice(&mut self, v: Voice) {
        let now = self.played().filter(|_| self.is_open(v));
        let goes = self.more.voices.plays.as_ref().is_some_and(|p| p.since.is_some());
        match now {
            Some((at, long)) if goes && at < long => self.hold_voice(),
            Some((at, long)) if at < long => self.play_from(v, at / long),
            _ => self.play_from(v, 0.0),
        }
    }

    /// The next speed, right where it is.
    pub(super) fn voice_faster(&mut self) {
        let goes = self.more.voices.plays.as_ref().is_some_and(|p| p.since.is_some());
        let at = self.played();
        if goes {
            self.hold_voice();
        }
        self.more.voices.fast = (self.more.voices.fast + 1) % SPEEDS.len();
        let id = self.more.voices.plays.as_ref().filter(|_| goes).map(|p| p.id);
        let all = self.more.notes.all().iter().filter_map(|l| l.voice);
        if let (Some(v), Some((at, long))) = (all.into_iter().find(|v| Some(v.id) == id), at) {
            self.play_from(v, at / long.max(0.1));
        }
    }

    /// The same for one in a line of the list, and `by` so many seconds.
    pub(super) fn nudge_voice(&mut self, v: Voice, by: f32) {
        let (at, long) = match self.played().filter(|_| self.is_open(v)) {
            Some(now) => now,
            None => (0.0, v.seconds as f32),
        };
        self.play_from(v, ((at + by) / long.max(0.1)).clamp(0.0, 1.0));
    }

    /// Plays it from there on, with `part` from 0 to 1.
    pub(super) fn play_from(&mut self, v: Voice, part: f32) {
        let before = self.quiet_voice().filter(|p| p.id == v.id);
        // it would hear itself
        if self.records() {
            return;
        }
        let opened = match before {
            Some(p) => Ok(Some(p.sound)),
            None => store::take_bytes(&self.more.voices.file(v.id)).map(|wav| {
                let all = sounds::said(&wav?)?;
                Some(Opened { all, sped: None })
            }),
        };
        match opened {
            Ok(Some(mut sound)) => {
                self.quiet_at = None;
                let many = sound.all.len();
                let from = ((part * many as f32) as usize).min(many);
                let after = sound.after(from, self.more.voices.fast);
                sound::speak(sounds::file(after, 1, RATE));
                let seconds = |samples: usize| samples as f32 / RATE as f32;
                let (long, from) = (seconds(many), seconds(from));
                let since = Some(self.now());
                self.more.voices.plays = Some(Plays { id: v.id, long, from, since, sound });
            }
            other => {
                let words = match other {
                    Ok(_) => "The recording is gone",
                    Err(_) => "The recording can’t be read right now",
                };
                self.say(words.into(), Icon::Microphone, Tap::Nothing, None);
            }
        }
    }

    pub(super) fn tidy_voices(&self) {
        self.more.voices.tidy(&self.more.notes);
    }

    pub(super) fn forget_voices(&mut self) {
        self.quiet_voice();
        self.more.voices.recorder = None;
        self.tasks.end(VOICE);
        let _ = std::fs::remove_dir_all(&self.more.voices.folder);
    }
}

#[cfg(test)]
mod tests {
    use std::os::windows::fs::OpenOptionsExt;

    use super::*;

    #[test]
    fn only_those_without_a_note_go() {
        let folder = std::env::temp_dir().join("island-voices");
        let _ = std::fs::remove_dir_all(&folder);
        let voices = Voices::at(folder.clone());
        let (kept, gone) = (1_766_840_400_000, 1_766_840_500_000);
        let wav = sounds::file(&[1, -2, 3], 1, RATE);
        for id in [kept, gone] {
            assert!(store::keep_bytes(&voices.file(id), &wav));
        }
        std::fs::write(folder.join("something else.txt"), "").unwrap();
        let mut notes = Notes::default();
        notes.add("buy milk");
        notes.speak(Voice { id: kept, seconds: 1 });
        voices.tidy(&Notes::parse(&notes.write()));
        assert_eq!(store::take_bytes(&voices.file(kept)).unwrap(), Some(wav));
        assert!(!voices.file(gone).exists());
        assert!(folder.join("something else.txt").exists());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn none_go_while_the_notes_cant_be_read() {
        let folder = std::env::temp_dir().join("island-voices-held");
        let _ = std::fs::remove_dir_all(&folder);
        let store = Store::at(folder.join("settings.txt"));
        let voices = Voices::at(store.voices());
        let mut notes = Notes::default();
        notes.speak(Voice { id: 5, seconds: 1 });
        store.keep("notes.locked", &notes.write());
        assert!(store::keep_bytes(&voices.file(5), &sounds::file(&[1, -2, 3], 1, RATE)));
        let held = folder.join("notes.locked");
        let held = std::fs::File::options().read(true).share_mode(0).open(held).unwrap();
        let mut seen = Notes::parse(&store.read("notes.locked"));
        drop(held);
        seen.add("buy milk");
        voices.tidy(&seen);
        assert!(voices.file(5).exists());
        // once it's known what's in there, they can go
        store.read("notes.locked");
        voices.tidy(&seen);
        assert!(!voices.file(5).exists());
        let _ = std::fs::remove_dir_all(folder);
    }

    #[test]
    fn goes_on_at_the_same_place_at_any_speed() {
        let all: Vec<i16> = (0..RATE as i32 * 4).map(|i| (i % 200 * 50) as i16).collect();
        let mut sound = Opened { all: all.clone(), sped: None };
        assert!(sound.after(1000, 0) == &all[1000..] && sound.sped.is_none());
        for (fast, (by, _)) in SPEEDS.iter().enumerate().skip(1) {
            let long = sound.after(0, fast).len();
            assert!(long.abs_diff((all.len() as f32 / by) as usize) < RATE as usize / 10);
            let half = sound.after(all.len() / 2, fast).len();
            assert!(half.abs_diff(long / 2) < RATE as usize / 10);
            sound.after(all.len(), fast);
        }
    }

    #[test]
    fn it_knows_where_it_is() {
        let sound = Opened::default();
        let p = Plays { id: 1, long: 40.0, from: 10.0, since: Some(100.0), sound };
        assert_eq!((p.at(100.0, 2.0), p.at(104.0, 1.5), p.at(104.0, 1.0)), (10.0, 16.0, 14.0));
        assert_eq!(p.at(900.0, 1.0), 40.0);
        assert_eq!(Plays { since: None, ..p }.at(900.0, 1.0), 10.0);
    }
}
