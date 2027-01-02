pub mod app;
mod backup;
mod badge;
mod calendars;
mod calls;
mod canvas;
mod carry;
mod cloud;
pub mod crash;
mod discord;
mod faces;
mod feeds;
mod gadgets;
mod github;
mod google;
mod hear;
mod images;
mod ink;
mod light;
mod loads;
mod lock;
mod lyrics;
mod maps;
mod media;
mod meter;
mod next;
mod now;
mod offers;
mod others;
mod over;
mod package;
mod panel;
mod passkey;
mod pipe;
mod pipette;
mod rates;
mod reads;
mod rounds;
mod screens;
mod shots;
mod socket;
mod sound;
mod spotify;
mod stats;
mod store;
mod toasts;
mod tray;
mod update;
mod voice;
mod watch;
mod weather;
mod window;
mod zips;

use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
use windows::core::HSTRING;

pub fn tell(text: &str) {
    rounds::apart(|| unsafe {
        MessageBoxW(None, &HSTRING::from(text), &HSTRING::from("Island"), MB_ICONERROR)
    });
}

/// Text from a fixed-size, zero-ended buffer.
fn from_wide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}
