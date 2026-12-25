//! What time it is, written the way Windows is set to.

use std::time::Duration;

use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::core::{PCWSTR, w};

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

/// Until the next minute, when it looks different.
pub fn until_next() -> Duration {
    let t = unsafe { GetLocalTime() };
    let gone = t.wSecond as u64 * 1000 + t.wMilliseconds as u64;
    Duration::from_millis(60_000_u64.saturating_sub(gone) + 20)
}

fn clock(t: &SYSTEMTIME) -> String {
    let mut out = [0; 40];
    let none = PCWSTR::null();
    unsafe { GetTimeFormatEx(none, TIME_NOSECONDS, Some(t), none, Some(&mut out)) };
    from_wide(&out)
}

fn date(t: &SYSTEMTIME, how: ENUM_DATE_FORMATS_FLAGS, like: PCWSTR) -> String {
    let mut out = [0; 80];
    let none = PCWSTR::null();
    unsafe { GetDateFormatEx(none, how, Some(t), like, Some(&mut out), none) };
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
        assert!(until_next() <= Duration::from_millis(60_020));
    }
}
