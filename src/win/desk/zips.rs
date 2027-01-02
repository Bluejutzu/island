//! Zips what's on the shelf, on a thread of its own, and keeps the zips until nobody
//! needs them. The same goes for converted pictures.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use island::desk::shelf::is_picture;
use island::desk::zips::{Wall, name, pack};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::win::day::calendars::stamp;
use crate::win::draw::window::CONVERTED_MESSAGE;
use crate::win::pc::others::{converted, wall_clock};
use crate::win::program::store;

/// How long one stays after it left the shelf, as it may still be on its way somewhere.
const STAYS: Duration = Duration::from_secs(7 * 24 * 60 * 60);

pub struct Zipper {
    tell: Sender<Option<PathBuf>>,
    /// The new zip, or nothing if that didn't work.
    pub done: Receiver<Option<PathBuf>>,
}

impl Zipper {
    /// Without knowing what's on the shelf, nothing is deleted.
    pub fn start(shelf: Option<Vec<PathBuf>>) -> Self {
        if let Some(shelf) = shelf {
            std::thread::spawn(move || tidy_all(&shelf, SystemTime::now()));
        }
        let (tell, done) = channel();
        Self { tell, done }
    }

    /// The window gets a `CONVERTED_MESSAGE` once it's there. `several` is what one with
    /// more than one file is called.
    pub fn zip(&self, files: Vec<PathBuf>, several: String, window: HWND) {
        let (tell, window) = (self.tell.clone(), window.0 as isize);
        std::thread::spawn(move || {
            let _ = tell.send(make(&files, &several));
            let window = HWND(window as *mut _);
            let _ = unsafe { PostMessageW(Some(window), CONVERTED_MESSAGE, WPARAM(0), LPARAM(0)) };
        });
    }
}

/// Deletes all of them.
pub fn forget() {
    tidy_all(&[], SystemTime::now() + STAYS * 2);
}

fn tidy_all(shelf: &[PathBuf], now: SystemTime) {
    tidy(&folder(), |p| p.extension().is_some_and(|e| e == "zip"), shelf, now);
    tidy(&converted(), is_picture, shelf, now);
}

fn folder() -> PathBuf {
    store::aside().join("zipped")
}

fn make(files: &[PathBuf], several: &str) -> Option<PathBuf> {
    // they may be gone by now
    files.first()?;
    let made = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis());
    let folder = folder().join(made.to_string());
    fs::create_dir_all(&folder).ok()?;
    let zip = folder.join(match files {
        [one] => name(one, one.is_dir()),
        _ => format!("{several}.zip"),
    });
    if pack(files, &zip, wall).is_err() {
        // half of it is worth nothing
        let _ = fs::remove_file(&zip);
        let _ = fs::remove_dir(&folder);
        return None;
    }
    Some(zip)
}

fn wall(at: SystemTime) -> Option<Wall> {
    let t = stamp(wall_clock(at.duration_since(UNIX_EPOCH).ok()?.as_secs()));
    Some([t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond])
}

/// Deletes those of `ours` that left the shelf a while ago. Whatever else someone put next
/// to one stays.
fn tidy(folder: &Path, ours: impl Fn(&Path) -> bool, shelf: &[PathBuf], now: SystemTime) {
    for inner in fs::read_dir(folder).into_iter().flatten().flatten() {
        for file in fs::read_dir(inner.path()).into_iter().flatten().flatten() {
            let path = file.path();
            // a converted one may be as old as the original otherwise
            let made = file.metadata().and_then(|m| m.created()).ok();
            let old = made.and_then(|t| now.duration_since(t).ok()).is_some_and(|d| d > STAYS);
            if old && ours(&path) && !shelf.contains(&path) {
                let _ = fs::remove_file(path);
            }
        }
        // only if it's empty
        let _ = fs::remove_dir(inner.path());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_old_ones_that_left_the_shelf_go() {
        let folder = std::env::temp_dir().join(format!("island-zipped-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        let put = |name: &str| {
            let file = folder.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, "x").unwrap();
            file
        };
        let all = ["1/left.webp", "2/kept.png", "3/left.jpeg", "3/own.txt"].map(put);
        let shelf = [all[1].clone()];
        tidy(&folder, is_picture, &shelf, SystemTime::now());
        assert!(all.iter().all(|f| f.exists()));
        let later = SystemTime::now() + STAYS + Duration::from_secs(60);
        tidy(&folder, is_picture, &shelf, later);
        assert_eq!(all.each_ref().map(|f| f.exists()), [false, true, false, true]);
        assert!(!folder.join("1").exists() && folder.join("3").exists());
        let _ = fs::remove_dir_all(folder);
    }
}
