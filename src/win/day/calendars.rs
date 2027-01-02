//! Gets the calendars someone added, and keeps their links, which are secrets.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;
use std::{fs, thread};

use island::day::calendar::{Calendar, Meeting, address, date};
use windows::Win32::Foundation::{HWND, LPARAM, SYSTEMTIME, WPARAM};
use windows::Win32::System::Time::{
    SystemTimeToTzSpecificLocalTime, TzSpecificLocalTimeToSystemTime,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::win::draw::window::CALENDAR_MESSAGE;
use crate::win::program::store::{keep_key, mark, take_key};
use crate::win::program::update::get;

/// Years of meetings fit in there.
const MOST: usize = 24 << 20;
const EVERY: Duration = Duration::from_secs(15 * 60);
/// Without an answer it tries again sooner.
const SOONER: Duration = Duration::from_secs(2 * 60);
const DAY: i64 = 86_400;
/// How far back and ahead it looks.
pub const BACK: i64 = 62 * DAY;
pub const AHEAD: i64 = 400 * DAY;

/// A calendar someone added.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Added {
    pub address: String,
    /// What it's called, once that's known.
    pub name: String,
    /// Which of the island's colours it has, if someone chose one.
    pub shade: Option<usize>,
    pub hidden: bool,
}

impl Added {
    /// Whoever it's from, but never the link itself.
    pub fn from(&self) -> &str {
        self.address.trim_start_matches("https://").split(['/', '?', '#']).next().unwrap_or("")
    }

    pub fn title(&self) -> &str {
        if self.name.is_empty() { self.from() } else { &self.name }
    }
}

/// What came of asking.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// Its name and colour, and everything that's on.
    Meetings(String, Option<[u8; 3]>, Vec<Meeting>),
    /// That's something else.
    NoCalendar,
    /// No internet, or no answer.
    Nothing,
}

pub struct Calendars {
    pub list: Vec<Added>,
    file: PathBuf,
    /// Those in the file couldn't be read yet.
    unread: bool,
    ask: Sender<Vec<String>>,
    pub said: Receiver<(String, Said)>,
}

/// Seconds from UTC to the clock on the wall here, when that shows `wall`.
pub fn offset(wall: i64) -> i64 {
    let mut utc = SYSTEMTIME::default();
    let known = unsafe { TzSpecificLocalTimeToSystemTime(None, &stamp(wall), &mut utc) };
    if known.is_ok() { wall - seconds(&utc) } else { 0 }
}

/// What the clock here shows at a time in UTC, both in seconds since 1970.
pub fn wall(utc: i64) -> i64 {
    let mut out = SYSTEMTIME::default();
    let known = unsafe { SystemTimeToTzSpecificLocalTime(None, &stamp(utc), &mut out) };
    if known.is_ok() { seconds(&out) } else { utc }
}

pub fn stamp(seconds: i64) -> SYSTEMTIME {
    let ((year, month, day), rest) = (date(seconds.div_euclid(DAY)), seconds.rem_euclid(DAY));
    SYSTEMTIME {
        wYear: year.clamp(1601, 30_000) as u16,
        wMonth: month as u16,
        wDay: day as u16,
        wHour: (rest / 3600) as u16,
        wMinute: (rest / 60 % 60) as u16,
        wSecond: (rest % 60) as u16,
        ..Default::default()
    }
}

fn seconds(t: &SYSTEMTIME) -> i64 {
    let day = island::day::calendar::days(t.wYear as i64, t.wMonth as i64, t.wDay as i64);
    day * DAY + t.wHour as i64 * 3600 + t.wMinute as i64 * 60 + t.wSecond as i64
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// What's in it, as far back and ahead as anyone looks.
pub fn around(c: &Calendar) -> Vec<Meeting> {
    c.between(now() - BACK, now() + AHEAD, &offset)
}

fn look(address: &str) -> Said {
    let Ok(page) = get(address, MOST) else { return Said::Nothing };
    let text = String::from_utf8_lossy(&page);
    match Calendar::read(&text) {
        Some(c) => {
            let all = around(&c);
            Said::Meetings(c.name.clone(), c.colour, all)
        }
        None => Said::NoCalendar,
    }
}

fn read(open: &[u8]) -> Vec<Added> {
    let one = |l: &str| {
        let mut parts = l.split('\t');
        let address = address(parts.next()?)?;
        let name = parts.next().unwrap_or_default().into();
        let shade = parts.next().and_then(|s| s.parse().ok());
        Some(Added { address, name, shade, hidden: parts.next() == Some("hidden") })
    };
    String::from_utf8_lossy(open).lines().filter_map(one).collect()
}

impl Calendars {
    /// The window gets a `CALENDAR_MESSAGE` with each answer.
    pub fn new(window: HWND, file: PathBuf) -> Self {
        let (ask, asked) = channel::<Vec<String>>();
        let (tell, said) = channel();
        let window = window.0 as isize;
        thread::spawn(move || {
            let (mut all, mut rest) = (Vec::new(), None::<Duration>);
            loop {
                let more = match rest {
                    // nobody has one, so there's nothing to do
                    None => asked.recv().ok(),
                    Some(r) => match asked.recv_timeout(r) {
                        Ok(more) => Some(more),
                        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => Some(all.clone()),
                        Err(_) => None,
                    },
                };
                let Some(more) = more else { return };
                all = asked.try_iter().last().unwrap_or(more);
                rest = (!all.is_empty()).then_some(EVERY);
                for address in &all {
                    let answer = look(address);
                    if answer == Said::Nothing {
                        rest = Some(SOONER);
                    }
                    if tell.send((address.clone(), answer)).is_err() {
                        return;
                    }
                    let to = Some(HWND(window as *mut _));
                    let _ = unsafe { PostMessageW(to, CALENDAR_MESSAGE, WPARAM(0), LPARAM(0)) };
                }
            }
        });
        let mut new = Self { list: Vec::new(), file, unread: true, ask, said };
        new.catch_up();
        if !new.list.is_empty() {
            new.look();
        }
        new
    }

    /// Gets those from the file, behind any that were added meanwhile. True once that's done.
    fn catch_up(&mut self) -> bool {
        if self.unread {
            let open = take_key(&self.file);
            mark(&self.file, open.is_ok());
            let Ok(open) = open else { return false };
            self.unread = false;
            let mut kept = read(&open.unwrap_or_default());
            kept.retain(|k| !self.list.iter().any(|a| a.address == k.address));
            self.list.append(&mut kept);
        }
        true
    }

    fn write(&mut self) {
        if !self.catch_up() {
            return;
        }
        if self.list.is_empty() {
            let _ = fs::remove_file(&self.file);
            return;
        }
        let line = |a: &Added| {
            let shade = a.shade.map(|s| s.to_string()).unwrap_or_default();
            let hidden = if a.hidden { "hidden" } else { "" };
            let name = a.name.replace(['\t', '\n'], " ");
            format!("{}\t{name}\t{shade}\t{hidden}\n", a.address)
        };
        let text: String = self.list.iter().map(line).collect();
        keep_key(&self.file, text.as_bytes());
    }

    /// Asks for all of them right away.
    pub fn look(&self) {
        let _ = self.ask.send(self.list.iter().map(|a| a.address.clone()).collect());
    }

    pub fn add(&mut self, address: String) {
        if !self.list.iter().any(|a| a.address == address) {
            self.list.push(Added { address, ..Added::default() });
            self.write();
        }
        self.look();
    }

    pub fn remove(&mut self, i: usize) -> Option<Added> {
        let gone = (i < self.list.len()).then(|| self.list.remove(i));
        self.write();
        self.look();
        gone
    }

    /// Changes how one of them shows.
    pub fn change(&mut self, i: usize, how: impl FnOnce(&mut Added)) {
        if let Some(a) = self.list.get_mut(i) {
            how(a);
            self.write();
        }
    }

    pub fn name(&mut self, address: &str, name: String) {
        if let Some(a) = self.list.iter_mut().find(|a| a.address == address)
            && a.name != name
        {
            a.name = name;
            self.write();
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::windows::fs::OpenOptionsExt;

    use super::*;

    #[test]
    fn keeps_links_where_only_you_can_read_them() {
        let file = std::env::temp_dir().join(format!("island-cal-{}.key", std::process::id()));
        let mut c = Calendars::new(HWND::default(), file.clone());
        // nobody lives there
        c.add("https://calendar.invalid/secret/basic.ics".into());
        c.name("https://calendar.invalid/secret/basic.ics", "Work".into());
        c.change(0, |a| (a.shade, a.hidden) = (Some(3), true));
        assert!(!String::from_utf8_lossy(&fs::read(&file).unwrap()).contains("secret"));
        let mut again = Calendars::new(HWND::default(), file.clone());
        assert_eq!(again.list, c.list);
        assert!(again.list[0].hidden);
        // as an older island wrote it
        let old = b"https://calendar.invalid/a.ics\tHome\nhttps://calendar.invalid/b.ics";
        let other = file.with_extension("old");
        assert!(keep_key(&other, old));
        let list = Calendars::new(HWND::default(), other.clone()).list;
        let known: Vec<_> = list.iter().map(|a| (a.title(), a.shade, a.hidden)).collect();
        assert_eq!(known, [("Home", None, false), ("calendar.invalid", None, false)]);
        let _ = fs::remove_file(other);
        assert_eq!((again.list[0].title(), again.list[0].from()), ("Work", "calendar.invalid"));
        again.remove(0);
        assert!(!file.exists());
    }

    #[test]
    fn links_that_cant_be_read_right_now_stay() {
        let file = std::env::temp_dir().join(format!("island-held-{}.key", std::process::id()));
        let at = |name: &str| format!("https://calendar.invalid/{name}.ics");
        assert!(keep_key(&file, format!("{}\tHome\n", at("a")).as_bytes()));
        let held = fs::File::options().read(true).share_mode(0).open(&file).unwrap();
        let mut c = Calendars::new(HWND::default(), file.clone());
        c.add(at("b"));
        assert_eq!(c.list.len(), 1);
        drop(held);
        c.add(at("c"));
        let all: Vec<_> = c.list.iter().map(|a| a.address.clone()).collect();
        assert_eq!(all, [at("b"), at("c"), at("a")]);
        assert_eq!(Calendars::new(HWND::default(), file.clone()).list, c.list);
        // these can't be read by anyone any more
        fs::write(&file, "from another PC").unwrap();
        let mut c = Calendars::new(HWND::default(), file.clone());
        assert!(c.list.is_empty() && !c.unread);
        c.add(at("b"));
        assert_eq!(Calendars::new(HWND::default(), file.clone()).list, c.list);
        let _ = fs::remove_file(file);
    }

    #[test]
    fn the_wall_and_utc_agree() {
        for t in [0, 1_782_000_000, 1_798_000_000] {
            assert_eq!(seconds(&stamp(t)), t);
            let here = wall(t);
            assert_eq!(here - offset(here), t);
        }
    }
}
