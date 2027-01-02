//! Fetches the words of songs, only while they have a place on the island.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use island::music::lyrics::{Lyrics, Page, Wanted};
use serde_json::{Value, json};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::win::draw::window::WORDS_MESSAGE;
use crate::win::program::update::{TOO_MANY, get};
use crate::win::program::{crash, store};

/// More than any answer needs.
const MOST: usize = 8 << 20;
/// How long whoever says it's too much is left alone.
const REST: Duration = Duration::from_secs(15 * 60);

/// The words of a song stay this long, and those of so many songs.
const DAYS: Duration = Duration::from_secs(30 * 24 * 60 * 60);
const SONGS: usize = 500;

/// The words that were found before, a file for each song.
struct Kept(PathBuf);

impl Kept {
    fn file(&self, song: &Wanted) -> PathBuf {
        // the song is in the file as well, so two with the same number don't mix
        let mut number = DefaultHasher::new();
        song.key().hash(&mut number);
        self.0.join(format!("{:016x}.locked", number.finish()))
    }

    fn find(&self, song: &Wanted) -> Option<Lyrics> {
        let file = self.file(song);
        if age(&file)? > DAYS {
            return None;
        }
        let kept: Value = serde_json::from_str(&store::open(&file)?).ok()?;
        (kept["song"].as_str() == Some(&song.key())).then(|| Lyrics::read(&kept))?
    }

    fn keep(&self, song: &Wanted, words: &Lyrics) {
        let mut kept = words.write();
        kept["song"] = json!(song.key());
        store::keep(&self.file(song), &kept.to_string());
        self.tidy();
    }

    /// Lets go of what's too old, and of the oldest if there are too many.
    fn tidy(&self) {
        let all = fs::read_dir(&self.0).into_iter().flatten().flatten();
        let mut all: Vec<_> = all.map(|f| f.path()).filter_map(|p| Some((age(&p)?, p))).collect();
        all.sort();
        for (i, (age, file)) in all.iter().enumerate() {
            // older islands didn't lock them
            let plain = file.extension().is_some_and(|e| e == "json");
            if *age > DAYS || i >= SONGS || plain {
                let _ = fs::remove_file(file);
            }
        }
    }
}

fn is_on(keeps: &Mutex<bool>) -> MutexGuard<'_, bool> {
    keeps.lock().unwrap_or_else(PoisonError::into_inner)
}

fn age(file: &Path) -> Option<Duration> {
    let at = fs::metadata(file).and_then(|m| m.modified()).ok()?;
    // a clock that was set back makes it new
    Some(SystemTime::now().duration_since(at).unwrap_or_default())
}

pub struct Lookup {
    ask: Sender<Wanted>,
    /// Held while they're written or deleted, so nothing is written after it was switched off.
    keeps: Arc<Mutex<bool>>,
    pub found: Receiver<(Wanted, Option<Lyrics>)>,
}

impl Lookup {
    /// The window gets a `WORDS_MESSAGE` with each answer.
    pub fn new(window: HWND) -> Self {
        let (ask, asked) = channel::<Wanted>();
        let (tell, found) = channel();
        let window = window.0 as isize;
        let keeps = Arc::new(Mutex::new(false));
        let keep = keeps.clone();
        std::thread::spawn(move || {
            // lrclib.net and Lastwave
            let mut rests: [Option<Instant>; 2] = [None; 2];
            let kept = Kept(store::words());
            kept.tidy();
            while let Ok(mut song) = asked.recv() {
                // whoever skips through songs only needs the last one
                while let Ok(newer) = asked.try_recv() {
                    song = newer;
                }
                let before = is_on(&keep).then(|| kept.find(&song)).flatten();
                let known = before.is_some();
                let ask = |page, address: &str| {
                    let rest = &mut rests[(page == Page::Lastwave) as usize];
                    if rest.is_some_and(|since| since.elapsed() < REST) {
                        return None;
                    }
                    let answer = get(address, MOST);
                    *rest = answer.as_ref().is_err_and(|e| e.code() == TOO_MANY).then(Instant::now);
                    answer.ok()
                };
                let words = before.or_else(|| song.find(ask));
                crash::detail(|| match &words {
                    Some(w) => format!(
                        "lyrics: {} lines, {}, {}",
                        w.lines.len(),
                        if w.has_beats() {
                            "each word has its time"
                        } else {
                            "only lines have times"
                        },
                        if known { "kept from before" } else { "found just now" }
                    ),
                    None => "lyrics: none found".into(),
                });
                if let Some(words) = words.as_ref().filter(|_| !known) {
                    // someone may have switched it off while this was looked up
                    let on = is_on(&keep);
                    if *on {
                        kept.keep(&song, words);
                    }
                }
                if tell.send((song, words)).is_err() {
                    return;
                }
                let window = HWND(window as *mut _);
                let _ = unsafe { PostMessageW(Some(window), WORDS_MESSAGE, WPARAM(0), LPARAM(0)) };
            }
        });
        Self { ask, keeps, found }
    }

    /// Whether the words stay on this PC for a while. If not, those that did go.
    pub fn keeps(&self, on: bool) {
        let mut keeps = is_on(&self.keeps);
        *keeps = on;
        if !on {
            store::forget_words();
        }
    }

    pub fn ask(&self, song: Wanted) {
        let _ = self.ask.send(song);
    }
}

#[cfg(test)]
mod tests {
    use island::setup::settings::{Lines, Sung};

    use super::*;

    #[test]
    fn words_stay_for_a_while() {
        let folder = std::env::temp_dir().join("island-words-test");
        let _ = fs::remove_dir_all(&folder);
        let kept = Kept(folder.clone());
        let song = Wanted::new("One", "Someone", 200.0, Lines::Both, Sung::Line);
        let words = Lyrics::sample();
        assert_eq!(kept.find(&song), None);
        kept.keep(&song, &words);
        // to the millisecond
        assert_eq!(kept.find(&song).map(|w| w.write()), Some(words.write()));
        let other = Wanted { length: 210.0, ..song.clone() };
        assert_eq!(kept.find(&other), None);
        let all = fs::read(kept.file(&song)).unwrap();
        assert!(!all.windows(7).any(|w| w.eq_ignore_ascii_case(b"someone")));
        let old = folder.join("0.json");
        fs::write(&old, "{}").unwrap();
        kept.tidy();
        assert!(!old.exists() && kept.file(&song).exists());
        // a month later they're gone
        let file = fs::File::options().write(true).open(kept.file(&song)).unwrap();
        file.set_modified(SystemTime::now() - DAYS - Duration::from_secs(9)).unwrap();
        drop(file);
        assert_eq!(kept.find(&song), None);
        kept.tidy();
        assert!(!kept.file(&song).exists());
        let _ = fs::remove_dir_all(folder);
    }
}
