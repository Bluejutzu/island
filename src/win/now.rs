//! What time it is, written the way Windows is set to.

use std::time::Duration;

use island::lang::Speech;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::{HSTRING, PCWSTR, w};

use super::from_wide;
use super::ink::Now;

pub fn now() -> Now {
    let t = unsafe { GetLocalTime() };
    Now {
        time: clock(&t),
        date: date(&t, DATE_LONGDATE, PCWSTR::null()),
        day: date(&t, ENUM_DATE_FORMATS_FLAGS(0), w!("ddd d")),
    }
}

/// The language that was chosen for the island, or nothing for the one of Windows.
fn locale() -> HSTRING {
    if Speech::chosen() { Speech::now().code().into() } else { HSTRING::new() }
}

/// Until the next minute, when it looks different.
pub fn until_next() -> Duration {
    let t = unsafe { GetLocalTime() };
    let gone = t.wSecond as u64 * 1000 + t.wMilliseconds as u64;
    Duration::from_millis(60_000_u64.saturating_sub(gone) + 20)
}

/// An hour of any day, without minutes.
pub fn hour(h: u8) -> String {
    let t = SYSTEMTIME {
        wYear: 2026,
        wMonth: 1,
        wDay: 1,
        wHour: h.min(23) as u16,
        ..Default::default()
    };
    let mut out = [0; 40];
    let none = PCWSTR::null();
    unsafe { GetTimeFormatEx(none, TIME_NOMINUTESORSECONDS, Some(&t), none, Some(&mut out)) };
    from_wide(&out)
}

/// The short name of a day.
pub fn weekday([year, month, day]: [u16; 3]) -> String {
    let t = SYSTEMTIME { wYear: year, wMonth: month, wDay: day, ..Default::default() };
    date(&t, ENUM_DATE_FORMATS_FLAGS(0), w!("ddd"))
}

/// The day a few letters wide, and in full without the year.
pub fn day(t: &SYSTEMTIME) -> String {
    date(t, ENUM_DATE_FORMATS_FLAGS(0), w!("ddd d"))
}

pub fn clock(t: &SYSTEMTIME) -> String {
    let mut out = [0; 40];
    let none = PCWSTR::null();
    unsafe { GetTimeFormatEx(none, TIME_NOSECONDS, Some(t), none, Some(&mut out)) };
    from_wide(&out)
}

fn date(t: &SYSTEMTIME, how: ENUM_DATE_FORMATS_FLAGS, like: PCWSTR) -> String {
    let mut out = [0; 80];
    let (none, there) = (PCWSTR::null(), locale());
    let of = if there.is_empty() { none } else { PCWSTR(there.as_ptr()) };
    unsafe { GetDateFormatEx(of, how, Some(t), like, Some(&mut out), none) };
    from_wide(&out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_the_time() {
        let t = SYSTEMTIME {
            wYear: 2026,
            wMonth: 12,
            wDay: 25,
            wHour: 14,
            wMinute: 5,
            ..Default::default()
        };
        let time = clock(&t);
        assert!(time.contains("05") && (time.contains("14") || time.contains('2')), "{time}");
        assert!(date(&t, DATE_LONGDATE, PCWSTR::null()).contains("2026"));
        assert!(date(&t, ENUM_DATE_FORMATS_FLAGS(0), w!("ddd d")).ends_with("25"));
        assert!(hour(14).contains("14") || hour(14).contains('2'), "{}", hour(14));
        assert!(!weekday([2026, 12, 25]).is_empty());
        assert!(until_next() <= Duration::from_millis(60_020));
    }
}
