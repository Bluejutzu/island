//! What happens when something goes wrong: it's written down, and the island comes
//! back by itself, unless it only just started.

use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::time::Instant;
use std::{env, fs, panic};

use island::update::Version;
use windows::Win32::System::SystemInformation::GetLocalTime;

use super::store;

/// What the one that takes over is told.
pub const AGAIN: &str = "--again";
/// One that stops sooner than this many seconds after its start would only do so
/// again.
const TOO_SOON: u64 = 60;
/// The file starts anew above this many bytes.
const LARGEST: u64 = 64 * 1024;

pub fn log() -> PathBuf {
    store::aside().join("island.log")
}

/// Adds a line to the log.
pub fn note(what: &str) {
    let path = log();
    let _ = fs::create_dir_all(path.parent().unwrap_or(&path));
    if fs::metadata(&path).is_ok_and(|m| m.len() > LARGEST) {
        let _ = fs::remove_file(&path);
    }
    let t = unsafe { GetLocalTime() };
    let when = format!(
        "{}-{:02}-{:02} {:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    );
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{when}  Island {}  {what}\r", Version::this());
    }
}

pub fn watch() {
    let started = Instant::now();
    panic::set_hook(Box::new(move |p| {
        note(&p.to_string().replace('\n', " "));
        if started.elapsed().as_secs() < TOO_SOON {
            super::tell(&format!("Island had to stop. What happened is in\n{}", log().display()));
        } else if let Ok(me) = env::current_exe() {
            let _ = Command::new(me).arg(AGAIN).spawn();
        }
    }));
}
