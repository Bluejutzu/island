//! What happens when something goes wrong: it's written down, and the island comes
//! back by itself, unless it only just started.

use std::io::Write;
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;
use std::time::Instant;
use std::{env, fs, panic};

use island::update::Version;
use windows::Win32::System::Recovery::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::w;

use super::store;

/// What the one that takes over is told.
pub const AGAIN: &str = "--again";
/// The same if Windows closed the last one, which couldn't write down why.
pub const FELL: &str = "--fell";
/// One that stops sooner than this many seconds after its start would only do so
/// again.
const TOO_SOON: u64 = 60;
/// The file starts anew above this many bytes.
const LARGEST: u64 = 64 * 1024;

static STARTED: OnceLock<Instant> = OnceLock::new();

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
    let _ = STARTED.set(Instant::now());
    panic::set_hook(Box::new(|p| stopped(&p.to_string().replace('\n', " "))));
}

/// Asks Windows to start another one if it ever has to close this one, as when its memory
/// got mixed up. Then nothing in here runs any more. Windows only does so after a minute.
pub fn come_back() {
    let not_for = RESTART_NO_HANG | RESTART_NO_PATCH | RESTART_NO_REBOOT;
    let _ = unsafe { RegisterApplicationRestart(w!("--fell"), not_for) };
}

/// The one that takes over from one like that writes it down.
pub fn fell() {
    note("Windows had to close it. The Event Viewer says more, under Windows Logs, Application.");
}

/// Writes it down, and starts another one if that's worth trying.
pub fn stopped(why: &str) {
    // one is enough
    let _ = unsafe { UnregisterApplicationRestart() };
    note(why);
    super::loads::bring_back(&super::loads::hidden());
    let lasted = STARTED.get().is_some_and(|s| s.elapsed().as_secs() >= TOO_SOON);
    match env::current_exe() {
        Ok(me) if lasted => _ = Command::new(me).arg(AGAIN).spawn(),
        _ => super::tell(&format!(
            "Island had to stop.\n\n{why}\n\nThis is also in {}",
            log().display()
        )),
    }
}
