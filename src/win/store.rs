//! What stays on the PC: the settings file, and starting with Windows.

use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{env, fs, io};

use island::agents::Agent;
use island::history::History;
use island::hooks::{self, Connected, Program};
use island::settings::Settings;
use island::shelf::Shelf;
use island::update::Version;
use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

use super::package;

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: PCWSTR = w!("Island");

pub struct Store {
    pub path: PathBuf,
    seen: Option<SystemTime>,
}

fn usual(name: &str) -> PathBuf {
    env::var_os(name).map_or_else(env::temp_dir, PathBuf::from).join("Island")
}

/// Writes a file in one go, so there's no half of it if the PC goes off meanwhile.
fn replace(path: PathBuf, text: &str) -> io::Result<()> {
    let new = path.with_extension("new");
    fs::write(&new, text)?;
    fs::rename(new, path)
}

/// Writes a file, or deletes it if there's nothing to write.
/// One more line at the end of a file, which may not be there yet.
pub fn add(path: &Path, line: &str) {
    use std::io::Write;
    let _ = fs::create_dir_all(path.parent().unwrap_or(path));
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(line.as_bytes());
    }
}

pub fn keep(path: &Path, text: &str) {
    if text.is_empty() {
        let _ = fs::remove_file(path);
        return;
    }
    // losing it is no reason to bother anyone
    let _ = fs::create_dir_all(path.parent().unwrap_or(path));
    let _ = replace(path.into(), text);
}

/// Where larger things go that nobody misses.
pub fn aside() -> PathBuf {
    package::folder().unwrap_or_else(|| usual("LOCALAPPDATA"))
}

/// Where the words of songs are.
pub fn words() -> PathBuf {
    aside().join("lyrics")
}

pub fn forget_words() {
    // the island makes that folder, and nothing else is in there
    let _ = fs::remove_dir_all(words());
}

/// Where pictures from the internet are, for a day.
pub fn pictures() -> PathBuf {
    aside().join("pictures")
}

pub fn forget_pictures() {
    // the same goes for this one
    let _ = fs::remove_dir_all(pictures());
}

impl Store {
    pub fn new() -> Self {
        let Some(own) = package::folder() else {
            return Self { path: usual("APPDATA").join("settings.txt"), seen: None };
        };
        let path = own.join("settings.txt");
        if !path.exists() {
            // someone who had the other one doesn't start all over
            let _ = fs::create_dir_all(&own);
            for name in [
                "shelf.txt",
                "history.txt",
                "notes.txt",
                "week.txt",
                "wraps.txt",
                "colours.txt",
                "settings.txt",
            ] {
                let _ = fs::copy(usual("APPDATA").join(name), own.join(name));
            }
        }
        Self { path, seen: None }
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
        let _ = replace(self.shelf_path(), &shelf.write());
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
        let _ = replace(path, &text);
    }
}

impl Store {
    /// A few lines of their own, or nothing if there are none.
    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path.with_file_name(name)).unwrap_or_default()
    }

    pub fn keep(&self, name: &str, text: &str) {
        keep(&self.path.with_file_name(name), text);
    }

    /// Deletes everything the island ever wrote for itself.
    pub fn forget(&mut self) {
        let own = ["settings.txt", "shelf.txt", "history.txt", "licences.txt", "spotify.key"];
        for name in own.into_iter().chain([
            "notes.txt",
            "week.txt",
            "wraps.txt",
            "colours.txt",
            "calendars.key",
            "github.key",
        ]) {
            let _ = fs::remove_file(self.path.with_file_name(name));
        }
        let _ = fs::remove_file(aside().join("island.log"));
        forget_words();
        forget_pictures();
        self.seen = None;
    }
}

/// Whether Claude Code or Codex asks on the island.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// It isn't on this PC.
    Missing,
    /// Its settings make no sense.
    Broken,
    Off,
    /// By a version of the island that knew less.
    Old,
    On,
}

fn hooks_file(agent: Agent) -> PathBuf {
    let (own, folder, file) = match agent {
        Agent::Claude => ("CLAUDE_CONFIG_DIR", ".claude", "settings.json"),
        Agent::Codex => ("CODEX_HOME", ".codex", "hooks.json"),
    };
    let own = env::var_os(own).filter(|f| !f.is_empty()).map(PathBuf::from);
    let home = || PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default()).join(folder);
    own.unwrap_or_else(home).join(file)
}

/// The file's text, which is empty if there is none yet.
/// How it was before the island was in there.
fn copy_of(agent: Agent) -> PathBuf {
    hooks_file(agent).with_file_name(match agent {
        Agent::Claude => "settings.before-island.json",
        Agent::Codex => "hooks.before-island.json",
    })
}

/// Takes out what the island put into the settings of others. The copy only goes
/// once that worked.
pub fn let_go(agent: Agent) -> Link {
    // a file nobody connected isn't touched
    let link = match link(agent) {
        Link::On | Link::Old => connect(agent, false),
        other => other,
    };
    if matches!(link, Link::Off | Link::Missing) {
        let _ = fs::remove_file(copy_of(agent));
    }
    link
}

fn read_hooks(agent: Agent) -> std::result::Result<String, Link> {
    let file = hooks_file(agent);
    match fs::read_to_string(&file) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let there = file.parent().is_some_and(|f| f.is_dir());
            if there { Ok(String::new()) } else { Err(Link::Missing) }
        }
        Err(_) => Err(Link::Broken),
    }
}

pub fn link(agent: Agent) -> Link {
    match read_hooks(agent).map(|text| hooks::connected(&text, agent, knows_stops(agent))) {
        Ok(Some(Connected::Yes)) => Link::On,
        Ok(Some(Connected::Partly)) => Link::Old,
        Ok(Some(Connected::No)) => Link::Off,
        Ok(None) => Link::Broken,
        Err(how) => how,
    }
}

/// Lets one of them ask on the island, or not any more. What was in its settings
/// before is kept next to them.
pub fn connect(agent: Agent, on: bool) -> Link {
    let Ok(before) = read_hooks(agent) else { return link(agent) };
    let after = if on {
        hooks::connect(&before, agent, &command(), knows_stops(agent))
    } else {
        hooks::disconnect(&before, agent)
    };
    if let Some(after) = after {
        let file = hooks_file(agent);
        let copy = copy_of(agent);
        // letting go only takes out what was put in, and learning more only adds
        // to it, so the copy stays the older one
        let first = hooks::connected(&before, agent, false) == Some(Connected::No);
        if !on || !first || before.is_empty() || fs::write(copy, &before).is_ok() {
            let _ = fs::write(file, after);
        }
    }
    link(agent)
}

/// Whether every copy of it on this PC knows the hook for being interrupted. If
/// there's none in the usual places, it isn't given one.
fn knows_stops(agent: Agent) -> bool {
    if agent == Agent::Codex {
        return true;
    }
    let of = |name: &str| PathBuf::from(env::var_os(name).unwrap_or_default());
    // its own installer keeps a few versions there, and starts the newest
    let own = fs::read_dir(of("USERPROFILE").join(r".local\share\claude\versions"));
    let name = |e: io::Result<fs::DirEntry>| {
        let name = e.ok()?.file_name().to_string_lossy().into_owned();
        Version::parse(name.trim_end_matches(".exe"))
    };
    let own = own.into_iter().flatten().filter_map(name).max();
    let npm = of("APPDATA").join(r"npm\node_modules\@anthropic-ai\claude-code\package.json");
    let npm = fs::read_to_string(npm).ok().and_then(|text| {
        let line = text.lines().find_map(|l| l.trim().strip_prefix("\"version\":"))?;
        Version::parse(line.trim().trim_matches([',', '"']))
    });
    let mut all = own.into_iter().chain(npm).peekable();
    all.peek().is_some() && all.all(hooks::knows_stops)
}

fn command() -> Program {
    let beside = env::current_exe().unwrap_or_default().with_file_name("island-command.exe");
    // a package has its command in every terminal, and its folder has another name after
    // each update
    let named = super::update::is_installed() || package::family().is_some();
    if !named && beside.is_file() {
        // all shells take those
        return Program::File(beside.to_string_lossy().replace('\\', "/"));
    }
    Program::Named("island")
}

/// The colour someone chose for Windows.
pub fn accent() -> Option<[f32; 3]> {
    let (mut c, mut size) = (0u32, 4);
    let out = Some((&raw mut c).cast());
    let key = w!("Software\\Microsoft\\Windows\\DWM");
    let name = w!("AccentColor");
    unsafe {
        RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, out, Some(&mut size))
    }
    .is_ok()
    .then(|| [c, c >> 8, c >> 16].map(|v| (v & 255) as f32 / 255.0))
}

pub fn starts_with_windows() -> bool {
    if package::family().is_some() {
        return package::starts_with_windows();
    }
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
    if super::from_wide(&before) == starts() { Ok(()) } else { start_with_windows(true) }
}

fn starts() -> String {
    format!("\"{}\"", env::current_exe().unwrap_or_default().display())
}

pub fn start_with_windows(on: bool) -> Result<()> {
    if package::family().is_some() {
        return package::start_with_windows(on);
    }
    unsafe {
        if !on {
            return RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME).ok();
        }
        let command = HSTRING::from(starts());
        let bytes = (command.len() as u32 + 1) * 2;
        let data = Some(command.as_ptr() as *const _);
        RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, data, bytes).ok()
    }
}
