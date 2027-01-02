//! Keeps an eye on two places where Windows leaves word: who uses the
//! microphone and camera, and the folder new screenshots go to.

use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use island::pc::live::{Live, User};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::UI::Shell::{FOLDERID_Screenshots, KF_FLAG_DONT_VERIFY, SHGetKnownFolderPath};
use windows::core::{HSTRING, PWSTR};

use crate::win::program::package;

struct Key(HKEY);

impl Key {
    fn open(parent: HKEY, path: &str, rights: REG_SAM_FLAGS) -> Option<Self> {
        let mut key = HKEY::default();
        let found = unsafe { RegOpenKeyExW(parent, &HSTRING::from(path), None, rights, &mut key) };
        found.is_ok().then_some(Self(key))
    }

    fn names(&self) -> Vec<String> {
        let mut list = Vec::new();
        for i in 0..2000 {
            let mut name = [0u16; 256];
            let mut len = name.len() as u32;
            let out = Some(PWSTR(name.as_mut_ptr()));
            if unsafe { RegEnumKeyExW(self.0, i, out, &mut len, None, None, None, None) }.is_err() {
                break;
            }
            list.push(String::from_utf16_lossy(&name[..len as usize]));
        }
        list
    }

    fn number(&self, path: &str, name: &str) -> Option<u64> {
        let (mut value, mut size) = (0u64, 8u32);
        let (path, name) = (HSTRING::from(path), HSTRING::from(name));
        let out = Some(&raw mut value as *mut _);
        let kind = RRF_RT_REG_QWORD;
        unsafe { RegGetValueW(self.0, &path, &name, kind, None, out, Some(&mut size)) }
            .is_ok()
            .then_some(value)
    }
}

impl Drop for Key {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}

/// Whether that's what Windows calls the island there.
fn is_own(app: &str) -> bool {
    let file = std::env::current_exe().unwrap_or_default();
    let file = file.to_string_lossy().replace('\\', "#");
    package::family() == Some(app) || file.eq_ignore_ascii_case(app)
}

/// Windows writes down when each app started and stopped using them.
pub struct Privacy {
    key: Option<Key>,
    changed: HANDLE,
    live: Live,
}

impl Privacy {
    const PLACE: &str =
        r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

    pub fn new() -> Self {
        let key = Key::open(HKEY_CURRENT_USER, Self::PLACE, KEY_READ | KEY_NOTIFY);
        let changed = unsafe { CreateEventW(None, false, false, None) }.unwrap_or_default();
        let mut new = Self { key, changed, live: Live::default() };
        new.listen();
        new.live = new.read();
        new
    }

    fn listen(&self) {
        if let Some(k) = &self.key {
            let what = REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET;
            let _ = unsafe { RegNotifyChangeKeyValue(k.0, true, what, Some(self.changed), true) };
        }
    }

    pub fn live(&self) -> &Live {
        &self.live
    }

    /// Costs next to nothing while nothing changed. Returns what it was before.
    pub fn look(&mut self) -> Option<Live> {
        if self.key.is_none() || unsafe { WaitForSingleObject(self.changed, 0) } != WAIT_OBJECT_0 {
            return None;
        }
        self.listen();
        let now = self.read();
        (now != self.live).then(|| std::mem::replace(&mut self.live, now))
    }

    fn read(&self) -> Live {
        let hears = self.users("microphone");
        Live {
            call: hears.iter().find_map(User::calls),
            microphone: hears.into_iter().next(),
            camera: self.users("webcam").into_iter().next(),
        }
    }

    fn users(&self, what: &str) -> Vec<User> {
        let Some(key) = self.key.as_ref() else { return Vec::new() };
        let since = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH);
        let since = since.map_or(0.0, |d| d.as_secs_f64());
        // Windows counts from 1601, in tenths of a millionth of a second
        let up = unsafe { GetTickCount64() } as f64 / 1000.0;
        let started = ((since - up + 11_644_473_600.0) * 1e7) as u64;
        let mut found = Vec::new();
        for place in [what.to_owned(), format!(r"{what}\NonPackaged")] {
            let names = Key::open(key.0, &place, KEY_READ).map(|k| k.names()).unwrap_or_default();
            // its own voice notes are no news
            for app in names.into_iter().filter(|a| !is_own(a)) {
                let path = format!(r"{place}\{app}");
                let start = key.number(&path, "LastUsedTimeStart");
                let stop = key.number(&path, "LastUsedTimeStop");
                // one from before the PC started was cut off without a word
                if stop == Some(0) && start.is_some_and(|s| s > started) {
                    found.push(User::new(&app));
                }
            }
        }
        found
    }
}

/// Tells about pictures that weren't there before.
pub struct Screenshots {
    folder: PathBuf,
    changed: HANDLE,
    /// One can come before anyone watches, together with the folder.
    first: bool,
    since: SystemTime,
}

impl Screenshots {
    pub fn new() -> Option<Self> {
        unsafe {
            // it needn't be there yet: Windows makes it with the first screenshot
            let path =
                SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_DONT_VERIFY, None).ok()?;
            let folder = path.to_string().ok().map(PathBuf::from);
            CoTaskMemFree(Some(path.0 as *const _));
            let folder = folder?;
            let what = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE;
            let name = HSTRING::from(folder.as_path());
            let changed = FindFirstChangeNotificationW(&name, false, what).ok()?;
            // the first one ever also makes the folder, so it's a little older
            let since = SystemTime::now() - Duration::from_secs(2);
            Some(Self { folder, changed, first: true, since })
        }
    }

    /// The newest first.
    pub fn look(&mut self) -> Vec<PathBuf> {
        unsafe {
            if WaitForSingleObject(self.changed, 0) == WAIT_OBJECT_0 {
                let _ = FindNextChangeNotification(self.changed);
            } else if !std::mem::take(&mut self.first) {
                return Vec::new();
            }
        }
        let mut new: Vec<(SystemTime, PathBuf)> = fs::read_dir(&self.folder)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|f| {
                let about = f.metadata().ok()?;
                // an empty one is still being written, and will be back
                let ready = about.is_file() && about.len() > 0;
                let made = about.created().ok()?;
                let picture = island::desk::shelf::is_picture(&f.path());
                (ready && picture && made > self.since).then(|| (made, f.path()))
            })
            .collect();
        new.sort_by_key(|(made, _)| std::cmp::Reverse(*made));
        if let Some((newest, _)) = new.first() {
            self.since = *newest;
        }
        new.into_iter().map(|(_, p)| p).collect()
    }
}

impl Drop for Screenshots {
    fn drop(&mut self) {
        let _ = unsafe { FindCloseChangeNotification(self.changed) };
    }
}
