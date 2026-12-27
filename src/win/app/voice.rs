//! Voice notes: recording one, playing it, and what becomes of its file.

use island::notes::{self, Notes, Voice};
use island::song::clock;
use island::sounds;
use windows::Win32::Foundation::{E_ACCESSDENIED, ERROR_NOT_FOUND};

use super::super::voice::{RATE, Recorder};
use super::*;

/// The recording, on the small island.
pub(super) const VOICE: &str = "own:voice";
const ALLOWS: &str = "ms-settings:privacy-microphone";
/// Fewer samples than this were a slip.
const SHORTEST: usize = RATE as usize / 2;

pub(super) struct Voices {
    folder: PathBuf,
    recorder: Option<Recorder>,
    /// The one that's played, and when that's over.
    plays: Option<(u64, f64)>,
}

impl Voices {
    pub fn new(store: &Store, notes: &Notes) -> Self {
        let new = Self { folder: store.voices(), recorder: None, plays: None };
        // without any notes, Windows may just not have opened them
        if !notes.all().is_empty() {
            new.tidy(notes);
        }
        new
    }

    fn file(&self, id: u64) -> PathBuf {
        self.folder.join(format!("{id:x}.locked"))
    }

    /// Those whose notes are gone go as well.
    fn tidy(&self, notes: &Notes) {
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
        let muted = self.sound.as_ref().and_then(Sound::microphone_muted) == Some(true);
        let wrong = if muted {
            Some("The microphone is off")
        } else if self.more.notes.all().len() >= notes::MOST {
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
            title: "Voice note".into(),
            about: "Recording".into(),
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

    /// Every half a second.
    pub(super) fn see_voice(&mut self) {
        if self.more.voices.recorder.as_ref().is_some_and(Recorder::is_over) {
            self.end_voice();
        }
        if self.more.voices.plays.is_some_and(|(_, until)| self.now() >= until) {
            self.quiet_voice();
        }
    }

    pub(super) fn is_playing(&self, v: Voice) -> bool {
        self.more.voices.plays.is_some_and(|(id, _)| id == v.id) && sound::speaks()
    }

    fn quiet_voice(&mut self) {
        // something else may have taken its place
        if self.more.voices.plays.take().is_some() && sound::speaks() {
            sound::quiet();
        }
    }

    /// Plays it, or stops that.
    pub(super) fn play_voice(&mut self, v: Voice) {
        let played = self.is_playing(v);
        self.quiet_voice();
        // it would hear itself
        if played || self.records() {
            return;
        }
        match store::take_bytes(&self.more.voices.file(v.id)) {
            Some(wav) => {
                self.quiet_at = None;
                sound::speak(wav);
                self.more.voices.plays = Some((v.id, self.now() + v.seconds as f64));
            }
            None => {
                let words = "The recording is gone".into();
                self.say(words, Icon::Microphone, Tap::Nothing, None);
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
    use super::*;

    #[test]
    fn only_those_without_a_note_go() {
        let folder = std::env::temp_dir().join("island-voices");
        let _ = std::fs::remove_dir_all(&folder);
        let voices = Voices { folder: folder.clone(), recorder: None, plays: None };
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
        assert_eq!(store::take_bytes(&voices.file(kept)), Some(wav));
        assert!(!voices.file(gone).exists());
        assert!(folder.join("something else.txt").exists());
        let _ = std::fs::remove_dir_all(folder);
    }
}
