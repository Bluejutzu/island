//! What time it is, written the way Windows is set to.

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Duration;

use island::calendar::days;
use island::lang::Speech;
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::Globalization::*;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
use windows::Win32::System::Time::*;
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

/// A time of any day, in minutes since midnight.
pub fn minute(m: u16) -> String {
    clock(&SYSTEMTIME {
        wYear: 2026,
        wMonth: 1,
        wDay: 1,
        wHour: m / 60 % 24,
        wMinute: m % 60,
        ..Default::default()
    })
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

/// `Dec 14 – Dec 20`, or `December 2026` for a whole month.
pub fn between(from: &SYSTEMTIME, to: &SYSTEMTIME, month: bool) -> String {
    let short = |t| date(t, ENUM_DATE_FORMATS_FLAGS(0), w!("d MMM"));
    if month {
        return date(from, ENUM_DATE_FORMATS_FLAGS(0), w!("MMMM yyyy"));
    }
    format!("{} – {}", short(from), short(to))
}

/// The name of a day, and only how it starts.
pub fn day_name(t: &SYSTEMTIME, short: bool) -> String {
    date(t, ENUM_DATE_FORMATS_FLAGS(0), if short { w!("ddd") } else { w!("dddd") })
}

/// `Fri, 25 December`, in the order people here write that.
pub fn long_day(t: &SYSTEMTIME) -> String {
    format!("{}, {}", day_name(t, true), date(t, DATE_MONTHDAY, PCWSTR::null()))
}

/// `Friday, 25 December 2026`, the way Windows writes it.
pub fn full_day(t: &SYSTEMTIME) -> String {
    date(t, DATE_LONGDATE, PCWSTR::null())
}

/// People here write 12/24 and not 24/12.
pub fn writes_month_first() -> bool {
    let mut out = [0u16; 80];
    unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_SSHORTDATE, Some(&mut out)) };
    out[0] == u16::from(b'M')
}

/// The day a week starts on here, Monday being 0.
pub fn first_weekday() -> i64 {
    let mut out = [0u16; 4];
    unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_IFIRSTDAYOFWEEK, Some(&mut out)) };
    (out[0] as i64 - b'0' as i64).clamp(0, 6)
}

/// People here write 3,5 and not 3.5.
pub fn writes_commas() -> bool {
    let mut out = [0u16; 8];
    unsafe { GetLocaleInfoEx(PCWSTR::null(), LOCALE_SDECIMAL, Some(&mut out)) };
    out[0] == u16::from(b',')
}

/// What a clock shows in one of Windows' time zones.
pub fn there(zone: &str) -> Option<SYSTEMTIME> {
    thread_local! {
        static KNOWN: RefCell<HashMap<String, Option<DYNAMIC_TIME_ZONE_INFORMATION>>> =
            RefCell::default();
    }
    let known = KNOWN.with_borrow_mut(|known| {
        *known.entry(zone.into()).or_insert_with(|| {
            (0..).map_while(nth_zone).find(|z| from_wide(&z.TimeZoneKeyName) == zone)
        })
    })?;
    let (utc, mut out) = (unsafe { GetSystemTime() }, SYSTEMTIME::default());
    // when its summer begins isn't the same every year
    let mut rules = TIME_ZONE_INFORMATION::default();
    unsafe {
        GetTimeZoneInformationForYear(utc.wYear, Some(&known), &mut rules).ok()?;
        SystemTimeToTzSpecificLocalTime(Some(&rules), &utc, &mut out).ok()?;
    }
    Some(out)
}

fn nth_zone(i: u32) -> Option<DYNAMIC_TIME_ZONE_INFORMATION> {
    let mut out = DYNAMIC_TIME_ZONE_INFORMATION::default();
    (unsafe { EnumDynamicTimeZoneInformation(i, &mut out) } == 0).then_some(out)
}

/// How many days it's ahead of here there.
pub fn days_ahead(there: &SYSTEMTIME) -> i64 {
    let day = |t: &SYSTEMTIME| days(t.wYear as i64, t.wMonth as i64, t.wDay as i64);
    day(there) - day(&unsafe { GetLocalTime() })
}

/// The time there, with the day if that's another one.
pub fn clock_there(zone: &str) -> Option<String> {
    let there = there(zone)?;
    let time = clock(&there);
    Some(match days_ahead(&there) {
        0 => time,
        1.. => format!("Tomorrow, {time}"),
        _ => format!("Yesterday, {time}"),
    })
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

    #[test]
    fn knows_the_time_in_other_towns() {
        let hours = |zone| {
            let t = there(zone).unwrap();
            days(t.wYear as i64, t.wMonth as i64, t.wDay as i64) * 24 + t.wHour as i64
        };
        // neither has a summer time
        assert_eq!(hours("Tokyo Standard Time") - hours("UTC"), 9);
        assert!([4, 5].contains(&(hours("UTC") - hours("Eastern Standard Time"))));
        assert!(there("Nowhere Standard Time").is_none());
    }
}
