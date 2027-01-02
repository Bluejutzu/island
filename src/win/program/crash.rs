//! What happens when something goes wrong: it's written down, and the island comes
//! back by itself, unless it only just started. The next one says why.

use std::ffi::c_void;
use std::io::Write;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::IntoRawHandle;
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use std::time::Instant;
use std::{env, fs, panic, ptr};

use island::program::update;
use windows::Win32::Foundation::{HANDLE, STATUS_HEAP_CORRUPTION};
use windows::Win32::Storage::FileSystem::WriteFile;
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
/// The file starts anew above this many bytes. The one before stays until then.
const LARGEST: u64 = 1024 * 1024;

static STARTED: OnceLock<Instant> = OnceLock::new();
/// What starts the next one, ready to use, as nothing can be put together any more then.
static NEXT: AtomicPtr<u16> = AtomicPtr::new(ptr::null_mut());
/// The file for the reason, open for the same reason.
static WHY: AtomicPtr<c_void> = AtomicPtr::new(ptr::null_mut());
/// Whether what it does is written down as well.
static DETAILS: AtomicBool = AtomicBool::new(false);

pub fn log() -> PathBuf {
    store::aside().join("island.log")
}

pub fn log_before() -> PathBuf {
    store::aside().join("island.before.log")
}

/// Adds a line to the log.
pub fn note(what: &str) {
    // it would be the log of whoever runs the tests
    if cfg!(test) {
        return println!("{what}");
    }
    let path = log();
    let _ = fs::create_dir_all(path.parent().unwrap_or(&path));
    if fs::metadata(&path).is_ok_and(|m| m.len() > LARGEST) {
        let _ = fs::rename(&path, log_before());
    }
    let t = unsafe { GetLocalTime() };
    let when = format!(
        "{}-{:02}-{:02} {:02}:{:02}:{:02}.{:03}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
    );
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{when}  Island {}  {what}\r", update::name());
    }
}

/// True if they were off until now.
pub fn details(on: bool) -> bool {
    !DETAILS.swap(on, Ordering::Relaxed) && on
}

pub fn has_details() -> bool {
    DETAILS.load(Ordering::Relaxed)
}

/// Something it does, for those who want to find out what goes wrong. Never what
/// someone wrote, listens to or is told.
pub fn detail(what: impl FnOnce() -> String) {
    if has_details() {
        note(&what());
    }
}

pub fn watch() {
    let _ = STARTED.set(Instant::now());
    panic::set_hook(Box::new(|p| stopped(&p.to_string().replace('\n', " "))));
}

/// Starts another one if Windows ever has to close this one, as when its memory got mixed
/// up. The panic hook doesn't hear of that. Returns what the last one left behind if it
/// didn't end as it should.
pub fn come_back() -> Option<String> {
    let path = store::aside().join("fell.txt");
    let left = fs::read_to_string(&path).ok().filter(|l| !l.trim().is_empty());
    let _ = fs::create_dir_all(store::aside());
    if let Ok(f) = fs::File::create(&path) {
        WHY.store(f.into_raw_handle(), Ordering::SeqCst);
    }
    let Ok(me) = env::current_exe() else { return left };
    let rest = format!("\" {FELL}\0");
    let line = [34].into_iter().chain(me.as_os_str().encode_wide()).chain(rest.encode_utf16());
    NEXT.store(line.collect::<Vec<u16>>().leak().as_mut_ptr(), Ordering::SeqCst);
    unsafe {
        SetUnhandledExceptionFilter(Some(falls));
        AddVectoredExceptionHandler(0, Some(mixed_up));
    }
    left
}

unsafe extern "system" fn falls(what: *const EXCEPTION_POINTERS) -> i32 {
    leave(unsafe { (*(*what).ExceptionRecord).ExceptionCode }.0 as u32);
    start_next();
    EXCEPTION_CONTINUE_SEARCH
}

/// Windows skips the one above when memory got mixed up. This one hears of every exception,
/// also of those that someone takes care of.
unsafe extern "system" fn mixed_up(what: *mut EXCEPTION_POINTERS) -> i32 {
    if unsafe { (*(*what).ExceptionRecord).ExceptionCode } == STATUS_HEAP_CORRUPTION {
        leave(STATUS_HEAP_CORRUPTION.0 as u32);
        start_next();
    }
    EXCEPTION_CONTINUE_SEARCH
}

/// Leaves the reason for the next one, without asking for any memory.
fn leave(number: u32) {
    let mut words = *b"0x00000000";
    for (i, b) in words[2..].iter_mut().enumerate() {
        *b = b"0123456789ABCDEF"[(number >> (28 - 4 * i)) as usize & 15];
    }
    leave_words(&words);
}

fn leave_words(words: &[u8]) {
    let file = WHY.swap(ptr::null_mut(), Ordering::SeqCst);
    if !file.is_null() {
        let _ = unsafe { WriteFile(HANDLE(file), Some(words), None, None) };
    }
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
pub fn fell(left: Option<&str>) {
    let number = left.filter(|l| l.starts_with("0x")).map(|l| format!(" ({l})"));
    note(&format!(
        "Windows had to close it{}. The Event Viewer says more, under Windows Logs, Application.",
        number.unwrap_or_default()
    ));
}

/// Writes it down, and starts another one if that's worth trying.
pub fn stopped(why: &str) {
    note(why);
    leave_words(why.as_bytes());
    crate::win::desk::loads::bring_back(&crate::win::desk::loads::hidden());
    match env::current_exe() {
        Ok(me) if lasted() => _ = Command::new(me).arg(AGAIN).spawn(),
        _ => crate::win::tell(&format!(
            "Island had to stop.\n\n{why}\n\nThis is also in {}",
            log().display()
        )),
    }
}
