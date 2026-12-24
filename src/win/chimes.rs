//! Plays the island's own sounds. On a thread of its own, since they're worked
//! out just before.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::*;
use windows::core::{HSTRING, PCWSTR, w};

use island::chime::{self, Cue, Tone};

enum Ask {
    Play(Cue, Tone, f32),
    /// The same, but right away.
    Sample(Cue, Tone, f32),
    /// Over and over until `Quiet`. Without a tone it's Windows' own alarm.
    Ring(Option<(Tone, f32)>),
    Quiet,
}

pub struct Chimes(Sender<Ask>);

/// Until then only something more important may cut one off.
const HEARD: Duration = Duration::from_millis(900);

impl Chimes {
    pub fn new() -> Self {
        let (tell, asks) = channel();
        thread::spawn(move || listen(asks));
        Self(tell)
    }

    pub fn play(&self, cue: Cue, tone: Tone, volume: f32) {
        let _ = self.0.send(Ask::Play(cue, tone, volume));
    }

    pub fn sample(&self, cue: Cue, tone: Tone, volume: f32) {
        let _ = self.0.send(Ask::Sample(cue, tone, volume));
    }

    pub fn ring(&self, own: Option<(Tone, f32)>) {
        let _ = self.0.send(Ask::Ring(own));
    }

    pub fn quiet(&self) {
        let _ = self.0.send(Ask::Quiet);
    }
}

fn listen(asks: Receiver<Ask>) {
    // Windows reads from it while it plays, so it stays until the next one
    let mut _sound = Vec::new();
    let mut last: Option<(Cue, Instant)> = None;
    let mut rings = false;
    for ask in asks {
        let now = matches!(ask, Ask::Sample(..));
        match ask {
            Ask::Play(cue, tone, volume) | Ask::Sample(cue, tone, volume) => {
                let busy =
                    !now && last.is_some_and(|(c, at)| at.elapsed() < HEARD && !cue.beats(c));
                if rings || busy {
                    continue;
                }
                let new = chime::wav(&chime::play(cue, tone), volume);
                quiet();
                _sound = new;
                start(&_sound, SND_FLAGS(0));
                last = Some((cue, Instant::now()));
            }
            Ask::Ring(own) => {
                quiet();
                rings = true;
                match own {
                    Some((tone, volume)) => {
                        _sound = chime::wav(&chime::play(Cue::Timer, tone), volume);
                        start(&_sound, SND_LOOP);
                    }
                    None => alarm(),
                }
            }
            Ask::Quiet => {
                if rings {
                    quiet();
                }
                rings = false;
            }
        }
    }
    quiet();
}

/// As one of Windows' own sounds, so it's as loud as those in the volume mixer.
fn start(sound: &[u8], more: SND_FLAGS) {
    let how = SND_MEMORY | SND_ASYNC | SND_NODEFAULT | SND_SYSTEM | more;
    // SAFETY: `sound` is a whole WAV file, and stays until after the next `quiet`.
    let _ = unsafe { PlaySoundW(PCWSTR(sound.as_ptr().cast()), None, how) };
}

fn quiet() {
    let _ = unsafe { PlaySoundW(None, None, SND_FLAGS(0)) };
}

fn alarm() {
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let bell = HSTRING::from(format!(r"{windows}\Media\Alarm01.wav"));
    unsafe {
        if !PlaySoundW(&bell, None, SND_FILENAME | SND_ASYNC | SND_LOOP | SND_NODEFAULT).as_bool() {
            let _ = PlaySoundW(w!("SystemExclamation"), None, SND_ALIAS | SND_ASYNC);
        }
    }
}
