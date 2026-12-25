//! Fetches the words of songs, only while they have a place on the island.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use island::lyrics::{Lyrics, Page, Wanted};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::update::{TOO_MANY, get};
use super::window::WORDS_MESSAGE;

/// More than any answer needs.
const MOST: usize = 8 << 20;
/// How long whoever says it's too much is left alone.
const REST: Duration = Duration::from_secs(15 * 60);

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
            // lrclib.net and Lastwave
            let mut rests: [Option<Instant>; 2] = [None; 2];
            while let Ok(mut song) = asked.recv() {
                // whoever skips through songs only needs the last one
                while let Ok(newer) = asked.try_recv() {
                    song = newer;
                }
                let words = song.find(|page, address| {
                    let rest = &mut rests[(page == Page::Lastwave) as usize];
                    if rest.is_some_and(|since| since.elapsed() < REST) {
                        return None;
                    }
                    let answer = get(address, MOST);
                    *rest = answer.as_ref().is_err_and(|e| e.code() == TOO_MANY).then(Instant::now);
                    answer.ok()
                });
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
