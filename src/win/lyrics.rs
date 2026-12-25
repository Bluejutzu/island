//! Fetches the words of songs, only while that's switched on.

use std::sync::mpsc::{Receiver, Sender, channel};

use island::lyrics::{Lyrics, address, read};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::update::get;
use super::window::WORDS_MESSAGE;

/// More than any answer needs.
const MOST: usize = 4 << 20;

/// Title, artist and how long it is, to tell versions apart.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub title: String,
    pub artist: String,
    pub length: f64,
}

pub struct Lookup {
    ask: Sender<Wanted>,
    pub found: Receiver<(Wanted, Option<Lyrics>)>,
}

impl Lookup {
    /// The window gets a `WORDS_MESSAGE` with each answer.
    pub fn new(window: HWND) -> Self {
        let (ask, asked) = channel::<Wanted>();
        let (tell, found) = channel();
        let window = window.0 as isize;
        std::thread::spawn(move || {
            while let Ok(mut song) = asked.recv() {
                // whoever skips through songs only needs the last one
                while let Ok(newer) = asked.try_recv() {
                    song = newer;
                }
                let page = get(&address(&song.title, &song.artist), MOST).ok();
                let words = page.and_then(|p| read(&p, song.length));
                if tell.send((song, words)).is_err() {
                    return;
                }
                let window = HWND(window as *mut _);
                let _ = unsafe { PostMessageW(Some(window), WORDS_MESSAGE, WPARAM(0), LPARAM(0)) };
            }
        });
        Self { ask, found }
    }

    pub fn ask(&self, song: Wanted) {
        let _ = self.ask.send(song);
    }
}
