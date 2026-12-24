//! What stays on the PC: the settings file, and starting with Windows.

use std::path::PathBuf;
use std::time::SystemTime;
use std::{env, fs, io};

use island::history::History;
use island::hooks;
use island::settings::Settings;
use island::shelf::Shelf;
use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: PCWSTR = w!("Island");

pub struct Store {
    pub path: PathBuf,
    seen: Option<SystemTime>,
}

impl Store {
    pub fn new() -> Self {
        let base = env::var_os("APPDATA").map_or_else(env::temp_dir, PathBuf::from);
        Self { path: base.join("Island").join("settings.txt"), seen: None }
    }

    fn changed_at(&self) -> Option<SystemTime> {
        fs::metadata(&self.path).and_then(|m| m.modified()).ok()
    }

    /// The settings, if the file is new or was edited since the last look.
    pub fn read_if_changed(&mut self) -> Option<Settings> {
        let at = self.changed_at()?;
        if self.seen == Some(at) {
            return None;
        }
        // an editor may still be writing: leave it for the next look
        let text = fs::read_to_string(&self.path).ok()?;
        self.seen = Some(at);
        Some(Settings::parse(&text))
    }

    pub fn write(&mut self, s: &Settings) -> io::Result<()> {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(&self.path, s.write().replace('\n', "\r\n"))?;
        self.seen = self.changed_at();
        Ok(())
    }
}

impl Store {
    fn shelf_path(&self) -> PathBuf {
        self.path.with_file_name("shelf.txt")
    }

    pub fn read_shelf(&self) -> Shelf {
        Shelf::parse(&fs::read_to_string(self.shelf_path()).unwrap_or_default())
    }

    pub fn write_shelf(&self, shelf: &Shelf) {
        // losing it is no reason to bother anyone
        let _ = fs::create_dir_all(self.path.parent().unwrap_or(&self.path));
        let _ = fs::write(self.shelf_path(), shelf.write());
    }
}

impl Store {
    fn history_path(&self) -> PathBuf {
        self.path.with_file_name("history.txt")
    }

    pub fn read_history(&self) -> History {
        History::parse(&fs::read_to_string(self.history_path()).unwrap_or_default())
    }

    pub fn write_history(&self, history: &History) {
        let text = history.write();
        let path = self.history_path();
        if text.is_empty() {
            let _ = fs::remove_file(path);
            return;
        }
        // losing it is no reason to bother anyone
        let _ = fs::create_dir_all(self.path.parent().unwrap_or(&self.path));
        let _ = fs::write(path, text);
    }
}

/// Whether Claude Code asks on the island.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claude {
    /// It isn't on this PC.
    Missing,
    /// Its settings make no sense.
    Broken,
    Off,
    On,
}

fn claude_file() -> PathBuf {
    let own = env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from);
    let home = || PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default()).join(".claude");
    own.unwrap_or_else(home).join("settings.json")
}

/// The file's text, which is empty if there is none yet.
fn read_claude() -> std::result::Result<String, Claude> {
    let file = claude_file();
    match fs::read_to_string(&file) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let there = file.parent().is_some_and(|f| f.is_dir());
            if there { Ok(String::new()) } else { Err(Claude::Missing) }
        }
        Err(_) => Err(Claude::Broken),
    }
}

pub fn claude() -> Claude {
    match read_claude().map(|text| hooks::connected(&text)) {
        Ok(Some(true)) => Claude::On,
        Ok(Some(false)) => Claude::Off,
        Ok(None) => Claude::Broken,
        Err(how) => how,
    }
}

/// Lets Claude Code ask on the island, or not any more. What was in its settings
/// before is kept next to them.
pub fn connect_claude(on: bool) -> Claude {
    let Ok(before) = read_claude() else { return claude() };
    let after =
        if on { hooks::connect(&before, &claude_command()) } else { hooks::disconnect(&before) };
    if let Some(after) = after {
        let file = claude_file();
        let copy = file.with_file_name("settings.before-island.json");
        // letting go only takes out what was put in, so the copy stays the older one
        if !on || before.is_empty() || fs::write(copy, &before).is_ok() {
            let _ = fs::write(file, after);
        }
    }
    claude()
}

fn claude_command() -> String {
    let beside = env::current_exe().unwrap_or_default().with_file_name("island-command.exe");
    if !super::update::is_installed() && beside.is_file() {
        // all shells take those
        return format!("\"{}\" claude", beside.to_string_lossy().replace('\\', "/"));
    }
    "island claude".into()
}

pub fn starts_with_windows() -> bool {
    unsafe { RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, None, None) }.is_ok()
}

/// The island was started from somewhere else before it was installed, and would
/// be again.
pub fn start_from_here() -> Result<()> {
    let mut before = [0u16; 600];
    let mut size = size_of_val(&before) as u32;
    let out = Some(before.as_mut_ptr().cast());
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, RUN, NAME, RRF_RT_REG_SZ, None, out, Some(&mut size))
            .ok()?
    };
    if super::from_wide(&before) == command() { Ok(()) } else { start_with_windows(true) }
}

fn command() -> String {
    format!("\"{}\"", env::current_exe().unwrap_or_default().display())
}

pub fn start_with_windows(on: bool) -> Result<()> {
    unsafe {
        if !on {
            return RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME).ok();
        }
        let command = HSTRING::from(command());
        let bytes = (command.len() as u32 + 1) * 2;
        let data = Some(command.as_ptr() as *const _);
        RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, data, bytes).ok()
    }
}
