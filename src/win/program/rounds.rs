//! Writes down when the main loop is stuck. An alarm is set for every round and taken back
//! after it, so the thread that waits for it only ever wakes up when something is wrong.

use std::cell::Cell;
use std::fmt::Display;
use std::sync::OnceLock;
use std::thread;
use std::time::{Duration, Instant};

use island::program::rounds::{LONG, Rounds};
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{
    CancelWaitableTimer, CreateWaitableTimerW, INFINITE, SetWaitableTimer, WaitForSingleObject,
};

use super::crash;

static ROUNDS: Rounds = Rounds::new();

thread_local! {
    /// Only on the thread of the main loop, and only with the detailed log.
    static WATCHED: Cell<bool> = const { Cell::new(false) };
}

fn alarm() -> Option<HANDLE> {
    static ALARM: OnceLock<Option<isize>> = OnceLock::new();
    let alarm = ALARM.get_or_init(|| {
        let alarm = unsafe { CreateWaitableTimerW(None, false, None) }.ok()?.0 as isize;
        thread::spawn(move || {
            let alarm = HANDLE(alarm as *mut _);
            while unsafe { WaitForSingleObject(alarm, INFINITE) } == WAIT_OBJECT_0 {
                if let Some(line) = ROUNDS.stuck(Instant::now()) {
                    crash::detail(|| line);
                }
            }
        });
        Some(alarm)
    });
    alarm.map(|a| HANDLE(a as *mut _))
}

/// A round of the main loop starts, and the one before is over.
pub fn begin() {
    rest();
    WATCHED.set(crash::has_details());
    if WATCHED.get()
        && let Some(alarm) = alarm()
    {
        ROUNDS.begin(Instant::now());
        // a little later, or it could still be too soon. Less than 0 is from now on
        let due = -((LONG + Duration::from_millis(50)).as_nanos() as i64 / 100);
        let _ = unsafe { SetWaitableTimer(alarm, &due, 0, None, None, false) };
    }
}

/// Nothing to do until the next round.
pub fn rest() {
    if !WATCHED.get() {
        return;
    }
    if let Some(alarm) = alarm() {
        let _ = unsafe { CancelWaitableTimer(alarm) };
    }
    if let Some(line) = ROUNDS.end(Instant::now()) {
        crash::detail(|| line);
    }
}

/// What it does from now on. Never anything personal.
pub fn does(what: impl Display) {
    if WATCHED.get() {
        ROUNDS.does(what);
    }
}

/// For what has a loop of its own and takes as long as someone likes, such as a menu of
/// Windows. That's not being stuck.
pub fn apart<T>(what: impl FnOnce() -> T) -> T {
    let on = WATCHED.get() && ROUNDS.is_on();
    rest();
    let out = what();
    if on {
        begin();
    }
    out
}
