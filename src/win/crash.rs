//! What happens when something goes wrong: it's written down, and the island comes
//! back by itself, unless it only just started.

use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::time::Instant;
use std::{env, fs, panic, ptr};

use island::update::Version;
use windows::Win32::Foundation::STATUS_HEAP_CORRUPTION;
use windows::Win32::System::Diagnostics::Debug::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::*;
use windows::core::PWSTR;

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
/// What starts the next one, ready to use, as nothing can be put together any more then.
static NEXT: AtomicPtr<u16> = AtomicPtr::new(ptr::null_mut());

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

/// Starts another one if Windows ever has to close this one, as when its memory got mixed
/// up. The panic hook doesn't hear of that.
pub fn come_back() {
    let Ok(me) = env::current_exe() else { return };
    let rest = format!("\" {FELL}\0");
    let line = [34].into_iter().chain(me.as_os_str().encode_wide()).chain(rest.encode_utf16());
    NEXT.store(line.collect::<Vec<u16>>().leak().as_mut_ptr(), Ordering::SeqCst);
    unsafe {
        SetUnhandledExceptionFilter(Some(falls));
        AddVectoredExceptionHandler(0, Some(mixed_up));
    }
}

unsafe extern "system" fn falls(_: *const EXCEPTION_POINTERS) -> i32 {
    start_next();
    EXCEPTION_CONTINUE_SEARCH
}

/// Windows skips the one above when memory got mixed up. This one hears of every exception,
/// also of those that someone takes care of.
unsafe extern "system" fn mixed_up(what: *mut EXCEPTION_POINTERS) -> i32 {
    if unsafe { (*(*what).ExceptionRecord).ExceptionCode } == STATUS_HEAP_CORRUPTION {
        start_next();
    }
    EXCEPTION_CONTINUE_SEARCH
}

/// The next one waits until this one is gone.
fn start_next() {
    let line = NEXT.swap(ptr::null_mut(), Ordering::SeqCst);
    if line.is_null() || !lasted() {
        return;
    }
    let how = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
    let (line, mut who) = (Some(PWSTR(line)), PROCESS_INFORMATION::default());
    let none = PROCESS_CREATION_FLAGS(0);
    let _ =
        unsafe { CreateProcessW(None, line, None, None, false, none, None, None, &how, &mut who) };
}

fn lasted() -> bool {
    STARTED.get().is_some_and(|s| s.elapsed().as_secs() >= TOO_SOON)
}

/// The one that takes over from one like that writes it down.
pub fn fell() {
    note("Windows had to close it. The Event Viewer says more, under Windows Logs, Application.");
}

/// Writes it down, and starts another one if that's worth trying.
pub fn stopped(why: &str) {
    note(why);
    super::loads::bring_back(&super::loads::hidden());
    match env::current_exe() {
        Ok(me) if lasted() => _ = Command::new(me).arg(AGAIN).spawn(),
        _ => super::tell(&format!(
            "Island had to stop.\n\n{why}\n\nThis is also in {}",
            log().display()
        )),
    }
}
