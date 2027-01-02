//! The folder browsers download to, and getting a browser out of sight while it's
//! busy with that. It goes on as usual, as only its windows are hidden.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, SystemTime};
use std::{fs, thread};

use island::desk::loads::{Found, from, part_of};
use island::setup::settings::same_app;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::RestartManager::*;
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects};
use windows::Win32::UI::Shell::{FOLDERID_Downloads, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR};

use crate::win::draw::window::LOADS_MESSAGE;
use crate::win::pc::others::{file_of, name_of};

/// How often one on its way is looked at.
const OFTEN: u32 = 700;
/// How long after a download its browser is asked to close, and then again. It still
/// looks at the file for a moment, and stays open for that.
const ASK_TO_CLOSE: [Duration; 3] =
    [Duration::from_millis(1500), Duration::from_secs(3), Duration::from_secs(5)];
/// How many times it's asked who has a file.
const ASKS: u8 = 6;
/// As many of those that are done as anyone looks back at.
const RECENT: usize = 20;

/// One that's done.
#[derive(Clone, Debug, PartialEq)]
pub struct Recent {
    pub path: PathBuf,
    pub size: u64,
    pub when: SystemTime,
    /// The site it's from, if Windows noted that.
    pub from: Option<String>,
}

/// What was in the folder at one moment.
#[derive(Debug, Default)]
pub struct Look {
    pub files: Vec<Found>,
    pub recent: Vec<Recent>,
    /// Which browser has a file that's on its way.
    pub whose: Vec<(String, String)>,
}

/// Keeps an eye on the folder until it's dropped.
pub struct Folder {
    pub path: PathBuf,
    pub looks: Receiver<Look>,
    stop: HANDLE,
}

fn known_folder() -> Option<PathBuf> {
    unsafe {
        let path = SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DONT_VERIFY, None).ok()?;
        let folder = path.to_string().ok().map(PathBuf::from);
        CoTaskMemFree(Some(path.0 as *const _));
        folder
    }
}

impl Folder {
    /// The window gets a `LOADS_MESSAGE` whenever something is different.
    pub fn new(window: HWND) -> Option<Self> {
        Self::at(known_folder()?, window)
    }

    fn at(path: PathBuf, window: HWND) -> Option<Self> {
        let stop = unsafe { CreateEventW(None, true, false, None) }.ok()?;
        let (tell, looks) = channel();
        let (folder, window, until) = (path.clone(), window.0 as isize, stop.0 as isize);
        thread::spawn(move || watch(&folder, window, HANDLE(until as *mut _), &tell));
        Some(Self { path, looks, stop })
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // the thread closes it, once it has seen this
        let _ = unsafe { SetEvent(self.stop) };
    }
}

fn watch(folder: &Path, window: isize, stop: HANDLE, tell: &Sender<Look>) {
    let what = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE;
    let name = HSTRING::from(folder);
    let changed = unsafe { FindFirstChangeNotificationW(&name, false, what) }.ok();
    let mut before: Vec<Found> = Vec::new();
    let mut first = true;
    let mut whose: Vec<(String, Option<String>, u8)> = Vec::new();
    loop {
        let files = list(folder);
        whose.retain(|(part, ..)| files.iter().any(|(f, _)| f.name == *part));
        for (f, _) in files.iter().filter(|(f, _)| part_of(&f.name).is_some()) {
            let at = whose.iter().position(|(part, ..)| *part == f.name).unwrap_or_else(|| {
                whose.push((f.name.clone(), None, 0));
                whose.len() - 1
            });
            let (_, browser, asked) = &mut whose[at];
            // what's left of an old one belongs to nobody
            if browser.is_none() && *asked < ASKS {
                *asked += 1;
                *browser = who_has(&folder.join(&f.name));
            }
        }
        let runs = files.iter().any(|(f, _)| part_of(&f.name).is_some());
        let now: Vec<_> = files.iter().map(|(f, _)| f.clone()).collect();
        // the last look says how it ended, the ones before how far it is
        if first || runs || now != before {
            let known =
                |(part, b, _): &(String, Option<String>, u8)| Some((part.clone(), b.clone()?));
            let whose = whose.iter().filter_map(known).collect();
            let look = Look { recent: recent(folder, &files), files: now.clone(), whose };
            if tell.send(look).is_err() {
                break;
            }
            let to = Some(HWND(window as *mut _));
            let _ = unsafe { PostMessageW(to, LOADS_MESSAGE, WPARAM(0), LPARAM(0)) };
        }
        (before, first) = (now, false);
        let both: Vec<_> = [Some(stop), changed].into_iter().flatten().collect();
        // without word from Windows it has to look by itself
        let rest = match (runs, changed) {
            (true, _) => OFTEN,
            (false, Some(_)) => u32::MAX,
            (false, None) => 5000,
        };
        let woke = unsafe { WaitForMultipleObjects(&both, false, rest) };
        if woke == WAIT_OBJECT_0 || woke == WAIT_FAILED {
            break;
        }
        if let Some(c) = changed.filter(|_| woke.0 == WAIT_OBJECT_0.0 + 1) {
            let _ = unsafe { FindNextChangeNotification(c) };
            // several changes come at once
            thread::sleep(Duration::from_millis(60));
        }
    }
    unsafe {
        if let Some(c) = changed {
            let _ = FindCloseChangeNotification(c);
        }
        let _ = CloseHandle(stop);
    }
}

fn list(folder: &Path) -> Vec<(Found, SystemTime)> {
    let one = |f: fs::DirEntry| {
        let name = f.file_name().to_string_lossy().into_owned();
        let mut about = f.metadata().ok()?;
        if !about.is_file() || name.eq_ignore_ascii_case("desktop.ini") {
            return None;
        }
        // the folder only learns how large an open file is once it's closed
        if part_of(&name).is_some() {
            about = fs::metadata(f.path()).unwrap_or(about);
        }
        let when = about.created().ok().max(about.modified().ok())?;
        Some((Found { name, size: about.len() }, when))
    };
    fs::read_dir(folder).into_iter().flatten().flatten().filter_map(one).collect()
}

fn recent(folder: &Path, files: &[(Found, SystemTime)]) -> Vec<Recent> {
    let done = |(f, _): &&(Found, SystemTime)| {
        let hidden = f.name.starts_with('.') || f.name.ends_with(".tmp");
        f.size > 0 && !hidden && part_of(&f.name).is_none()
    };
    let mut all: Vec<_> = files.iter().filter(done).collect();
    all.sort_by_key(|(_, when)| std::cmp::Reverse(*when));
    all.truncate(RECENT);
    all.into_iter()
        .map(|(f, when)| {
            let path = folder.join(&f.name);
            let mut zone = path.clone().into_os_string();
            zone.push(":Zone.Identifier");
            let from = fs::read_to_string(zone).ok().and_then(|z| from(&z));
            Recent { path, size: f.size, when: *when, from }
        })
        .collect()
}

/// The program that has a file open.
fn who_has(file: &Path) -> Option<String> {
    let mut session = 0;
    let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
    unsafe {
        RmStartSession(&mut session, None, PWSTR(key.as_mut_ptr())).ok().ok()?;
        let name = HSTRING::from(file);
        let _ = RmRegisterResources(session, Some(&[PCWSTR(name.as_ptr())]), None, None);
        let mut all = [RM_PROCESS_INFO::default(); 8];
        let (mut needs, mut count, mut why) = (0, all.len() as u32, 0);
        let out = Some(all.as_mut_ptr());
        let known = RmGetList(session, &mut needs, &mut count, out, &mut why);
        let _ = RmEndSession(session);
        known.ok().ok()?;
        let some = all.iter().take(count as usize);
        some.filter_map(|p| file_of(p.Process.dwProcessId))
            .map(|f| f.to_string_lossy().into_owned())
            // whoever looks for viruses has it open now and then as well
            .find(|f| is_browser(f))
    }
}

/// Only these are ever hidden or closed.
fn is_browser(file: &str) -> bool {
    [
        "chrome.exe",
        "msedge.exe",
        "firefox.exe",
        "brave.exe",
        "opera.exe",
        "vivaldi.exe",
        "arc.exe",
        "chromium.exe",
        "zen.exe",
        "librewolf.exe",
        "waterfox.exe",
        "thorium.exe",
        "floorp.exe",
    ]
    .iter()
    .any(|b| same_app(file, b))
}

/// The windows of a browser that can be seen, those of all its profiles.
#[derive(Debug, Default)]
struct Seen {
    own: Vec<isize>,
    /// What belongs to one of them, such as the little list of its downloads.
    small: Vec<isize>,
    /// Whether it asks something in one of Windows' own.
    asks: bool,
}

impl Seen {
    fn of(file: &str) -> Self {
        struct Search<'a>(&'a str, Seen);
        extern "system" fn each(window: HWND, search: LPARAM) -> BOOL {
            let Search(file, seen) = unsafe { &mut *(search.0 as *mut Search) };
            if !unsafe { IsWindowVisible(window) }.as_bool() {
                return true.into();
            }
            let owned = unsafe { !GetWindow(window, GW_OWNER).unwrap_or_default().is_invalid() };
            if !owned && unsafe { GetWindowTextLengthW(window) } == 0 {
                return true.into();
            }
            let mut id = 0;
            unsafe { GetWindowThreadProcessId(window, Some(&mut id)) };
            if !file_of(id).is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(file)) {
                return true.into();
            }
            if owned {
                let mut class = [0; 16];
                let n = unsafe { GetClassNameW(window, &mut class) } as usize;
                seen.asks |= String::from_utf16_lossy(&class[..n]) == "#32770";
                seen.small.push(window.0 as isize);
            } else {
                seen.own.push(window.0 as isize);
            }
            true.into()
        }
        let mut search = Search(file, Self::default());
        let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut search as isize)) };
        search.1
    }
}

/// A browser that's out of sight. It comes back when this is dropped.
#[derive(Debug)]
pub struct Behind {
    pub name: String,
    file: String,
    windows: Vec<isize>,
    small: Vec<isize>,
    /// Which ones they are, for the next island if this one is stopped.
    note: PathBuf,
}

impl Behind {
    /// Hides all windows of this browser.
    pub fn hide(file: &str, note: PathBuf) -> Option<Self> {
        let Seen { own: windows, small, .. } = Seen::of(file);
        if windows.is_empty() || !is_browser(file) {
            return None;
        }
        let new = Self { name: name_of(file), file: file.into(), windows, small, note };
        // written down first, so nobody ever loses their windows
        let all = new.windows.iter().chain(&new.small);
        let lines: String = all.map(|w| format!("{w}\t{}\n", new.file)).collect();
        let _ = fs::create_dir_all(new.note.parent()?);
        fs::write(&new.note, lines).ok()?;
        // the small ones first, or they stand there on their own for a moment
        new.small.iter().chain(&new.windows).for_each(|w| hide(*w));
        Some(new)
    }

    /// Whether someone opened it again or it asks something, so it isn't behind any
    /// more. What only pops up, such as a note about a download, goes out of sight too.
    pub fn is_back(&mut self) -> bool {
        let seen = Seen::of(&self.file);
        if self.windows.is_empty() || !seen.own.is_empty() || seen.asks {
            return true;
        }
        seen.small.iter().for_each(|w| hide(*w));
        self.small.extend(seen.small);
        false
    }

    /// What it was hidden for is done.
    pub fn close(mut self) {
        self.small.clear(); // they go with the others
        let windows = std::mem::take(&mut self.windows);
        for w in &windows {
            // small at first, as it may want to ask something
            let _ = unsafe { ShowWindowAsync(HWND(*w as *mut _), SW_SHOWMINNOACTIVE) };
        }
        thread::spawn(move || {
            for wait in ASK_TO_CLOSE {
                thread::sleep(wait);
                for w in &windows {
                    let w = HWND(*w as *mut _);
                    // whoever opens it meanwhile wants to keep it
                    if unsafe { IsIconic(w) }.as_bool() {
                        let _ = unsafe { PostMessageW(Some(w), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                    }
                }
            }
        });
    }
}

impl Drop for Behind {
    fn drop(&mut self) {
        self.windows.iter().chain(&self.small).for_each(|w| show(*w));
        let _ = fs::remove_file(&self.note);
    }
}

fn hide(window: isize) {
    let _ = unsafe { ShowWindowAsync(HWND(window as *mut _), SW_HIDE) };
}

fn show(window: isize) {
    let window = HWND(window as *mut _);
    let _ = unsafe { ShowWindowAsync(window, SW_SHOWNA) };
}

/// Where that's written down.
pub fn hidden() -> PathBuf {
    crate::win::program::store::aside().join("hidden.txt")
}

/// Brings back what an island hid that didn't get to do that itself.
pub fn bring_back(note: &Path) {
    let Ok(lines) = fs::read_to_string(note) else { return };
    for (window, file) in lines.lines().filter_map(|l| l.split_once('\t')) {
        let Ok(window) = window.parse::<isize>() else { continue };
        let mut id = 0;
        unsafe { GetWindowThreadProcessId(HWND(window as *mut _), Some(&mut id)) };
        // the number may belong to someone else by now
        if file_of(id).is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(file)) {
            show(window);
        }
    }
    let _ = fs::remove_file(note);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn wait(f: &Folder, like: impl Fn(&Look) -> bool) -> Look {
        let since = Instant::now();
        while since.elapsed() < Duration::from_secs(15) {
            if let Ok(l) = f.looks.recv_timeout(Duration::from_secs(1))
                && like(&l)
            {
                return l;
            }
        }
        panic!("nobody said anything");
    }

    #[test]
    fn sees_a_download_come() {
        let path = std::env::temp_dir().join(format!("island-loads-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("old.zip"), "abc").unwrap();
        let f = Folder::at(path.clone(), HWND::default()).unwrap();
        let l = wait(&f, |_| true);
        assert_eq!((l.files.len(), l.recent.len()), (1, 1));
        let part = path.join("film.mp4.crdownload");
        fs::write(&part, vec![7; 5000]).unwrap();
        let l = wait(&f, |l| l.files.iter().any(|f| f.size == 5000));
        assert!(l.recent.iter().all(|r| r.path.ends_with("old.zip")));
        fs::rename(part, path.join("film.mp4")).unwrap();
        let l = wait(&f, |l| l.recent.len() == 2);
        assert!(l.files.iter().any(|f| f.name == "film.mp4" && f.size == 5000));
        drop(f);
        let _ = fs::remove_dir_all(path);
    }

    #[test]
    fn hides_nothing_that_is_no_browser() {
        assert!(is_browser(r"C:\Program Files\Mozilla Firefox\firefox.exe"));
        assert!(!is_browser(r"C:\Windows\explorer.exe"));
        // this file is open, but only in here
        let path = std::env::temp_dir().join(format!("island-open-{}", std::process::id()));
        let file = fs::File::create(&path).unwrap();
        assert_eq!(who_has(&path), None);
        assert!(Behind::hide(r"C:\Windows\explorer.exe", path.with_extension("note")).is_none());
        drop(file);
        let _ = fs::remove_file(path);
    }
}
