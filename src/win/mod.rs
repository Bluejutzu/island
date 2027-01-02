//! Windows itself. The folders are the same as outside of it.

pub mod app;
mod chats;
mod connect;
mod day;
mod desk;
mod draw;
mod music;
mod pc;
pub mod program;

use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
use windows::core::HSTRING;

pub fn tell(text: &str) {
    program::rounds::apart(|| unsafe {
        MessageBoxW(None, &HSTRING::from(text), &HSTRING::from("Island"), MB_ICONERROR)
    });
}

/// Text from a fixed-size, zero-ended buffer.
fn from_wide(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}
