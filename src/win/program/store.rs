//! What stays on the PC: the settings file, what's locked beside it, and starting with
//! Windows.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};
use std::{env, fs, io, thread};

use island::chats::agents::Agent;
use island::chats::hooks::{self, Connected, Program};
use island::connect::feeds::Feed;
use island::desk::shelf::Shelf;
use island::program::backup::{self, Files};
use island::program::history::History;
use island::program::update::Version;
use island::setup::settings::{self, Settings};
use windows::Win32::Foundation::{ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION};
use windows::Win32::System::Registry::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

use super::lock::{lock, seal, unseal};
use super::{crash, package};

const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: PCWSTR = w!("Island");

const SHELF: &str = "shelf.locked";
const HISTORY: &str = "history.locked";
const TIMERS: &str = "timers.locked";
/// The folder with copied pictures that were pinned, which are locked as well.
const PINNED: &str = "pinned";
/// The same for voice notes.
const VOICES: &str = "voices";
/// The lines of the settings that are about someone.
const PERSONAL: &str = "personal.locked";
/// Everything that's locked. Each was a text file before.
const LOCKED: [&str; 12] = [
    SHELF,
    HISTORY,
    PERSONAL,
    "notes.locked",
    "events.locked",
    "week.locked",
    "wraps.locked",
    "colours.locked",
    "snippets.locked",
    "clips.locked",
    "timings.locked",
    TIMERS,
];
/// A backup that's put back with the next start, and what opens the ones made here.
const RESTORE: &str = "restore.locked";
pub const BACKUP: &str = "backup.key";
/// An editor is done with the file by then.
const SETTLES: Duration = Duration::from_secs(2);
/// How often it tries again to read a file that another program holds on to, and how long
/// it waits in between.
const TRIES: u32 = 5;
const BETWEEN: Duration = Duration::from_millis(50);

/// Files that are there but couldn't be read. Nothing is written over those.
static UNREAD: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

pub struct Store {
    pub path: PathBuf,
    seen: Option<SystemTime>,
    /// What's in `PERSONAL`.
    personal: Option<String>,
    /// What that was taken for while it couldn't be read.
    alone: String,
    /// Some of that is in the settings file and has to go.
    typed: bool,
    /// What couldn't be written, to try that again.
    late: RefCell<Vec<(PathBuf, String)>>,
    /// A backup was just put back, and whether all of it was.
    pub restored: Option<bool>,
}

fn usual(name: &str) -> PathBuf {
    env::var_os(name).map_or_else(env::temp_dir, PathBuf::from).join("Island")
}

/// Writes a file in one go, so there's no half of it if the PC goes off meanwhile.
pub fn replace(path: &Path, data: &[u8]) -> io::Result<()> {
    let new = path.with_extension("new");
    fs::write(&new, data)?;
    fs::rename(&new, path).inspect_err(|_| _ = fs::remove_file(&new))
}

fn unread() -> MutexGuard<'static, Vec<PathBuf>> {
    UNREAD.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn is_unread(path: &Path) -> bool {
    unread().iter().any(|p| p == path)
}

/// Whether there are any, apart from the settings, which are read again by themselves.
pub fn has_unread() -> bool {
    unread().iter().any(|p| !p.ends_with("settings.txt") && !p.ends_with(PERSONAL))
}

/// Remembers whether a file could be read.
pub fn mark(path: &Path, can: bool) {
    let before = is_unread(path);
    unread().retain(|p| p != path);
    if !can {
        unread().push(path.into());
        if !before {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            crash::note(&format!("{name} can't be read right now"));
        }
    }
}

/// What's in a file, or `None` if there is none. It's an error if that can't be told right
/// now.
fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    let held = [ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION].map(|e| Some(e.0 as i32));
    let mut left = if is_unread(path) { 0 } else { TRIES };
    loop {
        match fs::read(path) {
            Ok(all) => return Ok(Some(all)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) if left > 0 && held.contains(&e.raw_os_error()) => {
                left -= 1;
                thread::sleep(BETWEEN);
            }
            Err(e) => return Err(e),
        }
    }
}

fn changed(path: &Path) -> Option<SystemTime> {
    fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Locks this into a file, or deletes that if there's nothing to write. It's never written
/// without a lock.
pub fn keep(path: &Path, text: &str) -> bool {
    if is_unread(path) {
        return false;
    }
    if text.is_empty() {
        return fs::remove_file(path).is_ok() || !path.exists();
    }
    keep_bytes(path, text.as_bytes())
}

pub fn keep_bytes(path: &Path, what: &[u8]) -> bool {
    let _ = fs::create_dir_all(path.parent().unwrap_or(path));
    seal(what).is_some_and(|all| replace(path, &all).is_ok())
}

/// `None` if there's nothing, or Windows can't open it. It's an error if it only can't be
/// read right now.
pub fn take_bytes(path: &Path) -> io::Result<Option<Vec<u8>>> {
    Ok(read(path)?.and_then(|all| unseal(&all)))
}

/// The same two for a key.
pub fn keep_key(path: &Path, key: &[u8]) -> bool {
    let _ = fs::create_dir_all(path.parent().unwrap_or(path));
    lock(key, false).is_some_and(|all| replace(path, &all).is_ok())
}

pub fn take_key(path: &Path) -> io::Result<Option<Vec<u8>>> {
    Ok(read(path)?.and_then(|all| lock(&all, true)))
}

/// What's in a locked file.
pub fn open(path: &Path) -> Option<String> {
    String::from_utf8(unseal(&fs::read(path).ok()?)?).ok()
}

/// The same, and locks what an older island wrote as text.
fn take(path: &Path) -> String {
    let (plain, lost) = (path.with_extension("txt"), path.with_extension("lost"));
    let (Ok(there), Ok(text)) = (read(path), read(&plain)) else {
        mark(path, false);
        return String::new();
    };
    mark(path, true);
    let exists = there.is_some();
    let locked = there.and_then(|all| String::from_utf8(unseal(&all)?).ok());
    if let Some(text) = text {
        // an older one may have been back in between
        if locked.is_none() || changed(&plain) > changed(path) {
            let text = String::from_utf8_lossy(&text).into_owned();
            let _ = fs::rename(path, lost);
            // the text only goes once the other one can be read
            if keep(path, &text) && open(path).unwrap_or_default() == text {
                let _ = fs::remove_file(plain);
            }
            return text;
        }
        let _ = fs::remove_file(plain);
    }
    if locked.is_none() && exists {
        // as after a new password from someone else. The next one doesn't write over it
        mark(path, fs::rename(path, lost).is_ok());
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        crash::note(&format!("Windows can't open {name} any more"));
    }
    locked.unwrap_or_default()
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

/// The same for pieces of maps, for a week.
pub fn maps() -> PathBuf {
    aside().join("maps")
}

pub fn forget_maps() {
    let _ = fs::remove_dir_all(maps());
}

/// Someone who had the other one doesn't start all over. What's personal doesn't stay
/// behind as text, but only goes from there once it can be read here.
fn move_in(from: &Path, own: &Path) {
    let _ = fs::create_dir_all(own);
    let copy = |name: &Path| fs::copy(from.join(name), own.join(name)).is_ok();
    let mut moved = Vec::new();
    for name in LOCKED.map(Path::new) {
        let plain = name.with_extension("txt");
        copy(name);
        if copy(&plain) {
            take(&own.join(name));
            // that deletes the text once it's locked
            if !own.join(&plain).exists() {
                moved.push(from.join(plain));
            }
        }
    }
    for folder in [PINNED, VOICES] {
        let _ = fs::create_dir_all(own.join(folder));
        for file in fs::read_dir(from.join(folder)).into_iter().flatten().flatten() {
            copy(&Path::new(folder).join(file.file_name()));
        }
    }
    let settings = Path::new("settings.txt");
    if copy(settings) {
        Store::at(own.join(settings)).lock_typed();
        let locked = open(&own.join(PERSONAL)).unwrap_or_default();
        if let Ok(text) = fs::read_to_string(from.join(settings)) {
            let (rest, personal) = settings::part(&text);
            let has = |line| locked.lines().any(|l| l == line);
            if !personal.is_empty() && personal.lines().all(has) {
                // a new file would only be there for the package, so it's the same one
                let _ = fs::write(from.join(settings), rest);
            }
        }
    }
    for file in moved {
        let _ = fs::remove_file(file);
    }
}

/// What another PC can use as well. Files on the shelf are only here, timers are over by
/// then, and the keys of other apps stay here.
fn goes_along(name: &str) -> bool {
    let locked = |n: &str| ![SHELF, TIMERS].contains(&n) && LOCKED.contains(&n);
    let inside = |(folder, file): (&str, &str)| {
        let id = file.strip_suffix(".locked").unwrap_or_default();
        [PINNED, VOICES].contains(&folder)
            && !id.is_empty()
            && id.bytes().all(|b| b.is_ascii_hexdigit())
    };
    name == "settings.txt" || locked(name) || name.split_once('/').is_some_and(inside)
}

/// All of that, opened. It's an error if something can't be read right now.
pub fn collect(own: &Path) -> io::Result<Files> {
    let mut all = Files::new();
    if let Some(text) = read(&own.join("settings.txt"))? {
        all.push(("settings.txt".into(), text));
    }
    let mut names: Vec<String> = LOCKED.map(String::from).into();
    for folder in [PINNED, VOICES] {
        for file in fs::read_dir(own.join(folder)).into_iter().flatten() {
            names.push(format!("{folder}/{}", file?.file_name().to_string_lossy()));
        }
    }
    for name in names.into_iter().filter(|n| goes_along(n)) {
        if let Some(what) = take_bytes(&own.join(&name))? {
            all.push((name, what));
        }
    }
    Ok(all)
}

/// Keeps what's in a backup until the next start, when nothing else writes here.
pub fn restore(own: &Path, packed: &[u8]) -> bool {
    backup::unpack(packed).is_some() && keep_bytes(&own.join(RESTORE), packed)
}

/// Puts that in place of what's here. Starting over after half of it is fine.
fn put_back(own: &Path) -> Option<bool> {
    let path = own.join(RESTORE);
    let packed = take_bytes(&path).ok()?;
    let files = packed.and_then(|all| backup::unpack(&all));
    let Some(files) = files else {
        let _ = fs::remove_file(path);
        return None;
    };
    for name in LOCKED.into_iter().filter(|n| goes_along(n)) {
        let _ = fs::remove_file(own.join(name));
    }
    for folder in [PINNED, VOICES] {
        let _ = fs::remove_dir_all(own.join(folder));
    }
    let mut well = true;
    for (name, what) in files.iter().filter(|(name, _)| goes_along(name)) {
        let path = own.join(name);
        let done = match name.as_str() {
            "settings.txt" => replace(&path, what).is_ok(),
            _ => keep_bytes(&path, what),
        };
        if !done {
            crash::note(&format!("{name} couldn't be restored"));
        }
        well &= done;
    }
    let _ = fs::remove_file(path);
    Some(well)
}

impl Store {
    pub fn new() -> Self {
        let mut store = Self::find();
        store.restored = store.path.parent().and_then(put_back);
        store
    }

    fn find() -> Self {
        let Some(own) = package::folder() else {
            return Self::at(usual("APPDATA").join("settings.txt"));
        };
        let path = own.join("settings.txt");
        if !path.exists() {
            move_in(&usual("APPDATA"), &own);
            for name in ["lyrics", "pictures", "maps"] {
                let _ = fs::remove_dir_all(usual("LOCALAPPDATA").join(name));
            }
        }
        Self::at(path)
    }

    pub(in crate::win) fn at(path: PathBuf) -> Self {
        let (alone, late) = (String::new(), RefCell::default());
        Self { path, seen: None, personal: None, alone, typed: false, late, restored: None }
    }

    /// The settings, if the file is new or was edited since the last look.
    pub fn read_if_changed(&mut self) -> Option<Settings> {
        self.late.borrow_mut().retain(|(path, text)| !keep(path, text));
        let at = changed(&self.path)?;
        let personal = self.path.with_file_name(PERSONAL);
        let waits = is_unread(&personal);
        if waits && !self.personal().is_empty() {
            // the rest of them is here now
            self.seen = None;
        }
        if self.seen == Some(at) {
            if self.typed && !waits && at.elapsed().is_ok_and(|e| e > SETTLES) {
                self.lock_typed();
            }
            return None;
        }
        // an editor may still be writing: leave it for the next look
        let text = read(&self.path);
        mark(&self.path, text.is_ok());
        let text = String::from_utf8(text.ok()??).ok()?;
        self.seen = Some(at);
        self.typed = !settings::part(&text).1.is_empty();
        let all = Settings::parse(&settings::join(&text, self.personal()));
        if is_unread(&personal) {
            self.alone = settings::part(&all.write()).1;
        }
        Some(all)
    }

    pub fn write(&mut self, s: &Settings) -> io::Result<()> {
        if is_unread(&self.path) {
            return Err(io::Error::other("Another program is using the file."));
        }
        let (text, personal) = settings::part(&s.write());
        self.write_both(&text, personal)
    }

    fn personal(&mut self) -> &str {
        if self.personal.is_none() {
            let path = self.path.with_file_name(PERSONAL);
            let all = take(&path);
            self.personal = (!is_unread(&path)).then_some(all);
        }
        self.personal.as_deref().unwrap_or_default()
    }

    /// Moves what's personal out of the settings file.
    fn lock_typed(&mut self) {
        self.typed = false;
        let Ok(text) = fs::read_to_string(&self.path) else { return };
        let (text, personal) = settings::part(&settings::join(&text, self.personal()));
        // it's tried again with the next change
        let _ = self.write_both(&text, personal);
    }

    fn write_both(&mut self, text: &str, personal: String) -> io::Result<()> {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        let path = self.path.with_file_name(PERSONAL);
        let no = || Err(io::Error::other("Windows couldn’t save what’s personal in there."));
        let mut text = text.replace("\r\n", "\n");
        if is_unread(&path) {
            // nobody knows what's in there, so only the rest can change
            if self.typed || personal != self.alone {
                return no();
            }
            let before = read(&self.path)?.unwrap_or_default();
            text = settings::with_profile(&text, &String::from_utf8_lossy(&before));
        } else if self.personal() != personal {
            if !keep(&path, &personal) {
                return no();
            }
            self.personal = Some(personal);
        }
        replace(&self.path, text.replace('\n', "\r\n").as_bytes())?;
        (self.seen, self.typed) = (changed(&self.path), false);
        Ok(())
    }
}

impl Store {
    pub fn read_shelf(&self) -> Shelf {
        Shelf::parse(&self.read(SHELF))
    }

    /// The files on it, or `None` if that can't be told right now.
    pub fn shelved(&self) -> Option<Vec<PathBuf>> {
        let shelf = self.read_shelf();
        (!is_unread(&self.path.with_file_name(SHELF))).then(|| shelf.all().to_vec())
    }

    pub fn write_shelf(&self, shelf: &Shelf) {
        self.keep(SHELF, &shelf.write());
    }

    pub fn read_history(&self) -> History {
        History::parse(&self.read(HISTORY))
    }

    pub fn write_history(&self, history: &History) {
        self.keep(HISTORY, &history.write());
    }

    /// A few lines of their own, or nothing if there are none.
    pub fn read(&self, name: &str) -> String {
        take(&self.path.with_file_name(name))
    }

    pub fn keep(&self, name: &str, text: &str) {
        let path = self.path.with_file_name(name);
        let mut late = self.late.borrow_mut();
        late.retain(|(p, _)| *p != path);
        if !keep(&path, text) && !is_unread(&path) {
            crash::detail(|| format!("{name} couldn't be saved, so it's tried again"));
            late.push((path, text.into()));
        }
    }

    /// Deletes everything the island ever wrote for itself.
    pub fn forget(&mut self) {
        self.forget_here();
        let _ = fs::remove_file(crash::log());
        let _ = fs::remove_file(crash::log_before());
        forget_words();
        forget_pictures();
        forget_maps();
    }

    fn forget_here(&mut self) {
        let keys = ["spotify.key", "calendars.key", "google.key", "github.key"];
        let feeds = Feed::ALL.map(Feed::file);
        for name in ["settings.txt", "licences.txt", RESTORE, BACKUP]
            .into_iter()
            .chain(keys)
            .map(String::from)
            .chain(feeds)
        {
            let path = self.path.with_file_name(name);
            let _ = fs::remove_file(path.with_extension("new"));
            let _ = fs::remove_file(path);
        }
        for path in LOCKED.map(|name| self.path.with_file_name(name)) {
            for end in ["locked", "txt", "lost", "new"] {
                let _ = fs::remove_file(path.with_extension(end));
            }
        }
        unread().retain(|p| p.parent() != self.path.parent());
        // whatever still has to be deleted goes as soon as it can
        self.late.get_mut().retain(|(_, text)| text.is_empty());
        for folder in [PINNED, VOICES] {
            let _ = fs::remove_dir_all(self.path.with_file_name(folder));
        }
        (self.seen, self.personal, self.typed) = (None, None, false);
    }

    pub fn voices(&self) -> PathBuf {
        self.path.with_file_name(VOICES)
    }

    pub fn pinned(&self, id: u64) -> PathBuf {
        self.path.with_file_name(PINNED).join(format!("{id:x}.locked"))
    }
}

/// Whether a coding agent asks on the island, or tells it whose turn it is.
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

/// Where it keeps its settings.
fn folder(agent: Agent) -> PathBuf {
    let (own, folder) = match agent {
        Agent::Claude => ("CLAUDE_CONFIG_DIR", ".claude"),
        Agent::Codex => ("CODEX_HOME", ".codex"),
        Agent::Copilot => ("COPILOT_HOME", ".copilot"),
    };
    let own = env::var_os(own).filter(|f| !f.is_empty()).map(PathBuf::from);
    let home = || PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default()).join(folder);
    own.unwrap_or_else(home)
}

fn hooks_file(agent: Agent) -> PathBuf {
    folder(agent).join(match agent {
        Agent::Claude => "settings.json",
        Agent::Codex => "hooks.json",
        // it reads every file in there, so the island has one of its own
        Agent::Copilot => r"hooks\island.json",
    })
}

/// How it was before the island was in there.
fn copy_of(agent: Agent) -> PathBuf {
    hooks_file(agent).with_file_name(match agent {
        Agent::Claude => "settings.before-island.json",
        Agent::Codex => "hooks.before-island.json",
        Agent::Copilot => "island.before",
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

/// The file's text, which is empty if there is none yet.
fn read_hooks(agent: Agent) -> std::result::Result<String, Link> {
    let file = hooks_file(agent);
    match fs::read_to_string(&file) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            if folder(agent).is_dir() {
                Ok(String::new())
            } else {
                Err(Link::Missing)
            }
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
            if agent == Agent::Copilot && after.trim() == "{}" {
                let _ = fs::remove_file(file);
            } else {
                let _ = file.parent().map(fs::create_dir_all);
                let _ = fs::write(file, after);
            }
        }
    }
    link(agent)
}

/// Whether every copy of it on this PC knows the hook for being interrupted. If
/// there's none in the usual places, it isn't given one.
fn knows_stops(agent: Agent) -> bool {
    if agent != Agent::Claude {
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

/// The number of this Windows, such as 26100.
pub fn build() -> String {
    let (mut text, mut size) = ([0u16; 16], 32);
    let out = Some(text.as_mut_ptr().cast());
    let key = w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion");
    let name = w!("CurrentBuildNumber");
    let _ = unsafe {
        RegGetValueW(HKEY_LOCAL_MACHINE, key, name, RRF_RT_REG_SZ, None, out, Some(&mut size))
    };
    crate::win::from_wide(&text)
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
    if crate::win::from_wide(&before) == starts() { Ok(()) } else { start_with_windows(true) }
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

#[cfg(test)]
mod tests {
    use std::os::windows::fs::OpenOptionsExt;

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = env::temp_dir().join(format!("island-store-{name}"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn copilot_gets_a_file_of_its_own() {
        let home = folder("copilot");
        // nothing else in here looks at that
        unsafe { env::set_var("COPILOT_HOME", &home) };
        assert_eq!(link(Agent::Copilot), Link::Off);
        assert_eq!(connect(Agent::Copilot, true), Link::On);
        let file = home.join(r"hooks\island.json");
        assert!(fs::read_to_string(&file).unwrap().contains("\"copilot\""));
        assert_eq!(let_go(Agent::Copilot), Link::Off);
        assert!(!file.exists());
        fs::remove_dir_all(&home).unwrap();
        assert_eq!(
            (link(Agent::Copilot), connect(Agent::Copilot, true)),
            (Link::Missing, Link::Missing)
        );
        unsafe { env::remove_var("COPILOT_HOME") };
    }

    fn older(path: &Path, seconds: u64) {
        let file = fs::File::options().write(true).open(path).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(seconds)).unwrap();
    }

    fn has(path: &Path, word: &str) -> bool {
        fs::read(path).unwrap().windows(word.len()).any(|w| w == word.as_bytes())
    }

    #[test]
    fn what_was_text_gets_locked() {
        let folder = folder("moves");
        let store = Store::at(folder.join("settings.txt"));
        let [plain, locked, lost] =
            ["notes.txt", "notes.locked", "notes.lost"].map(|n| folder.join(n));
        assert_eq!(store.read("notes.locked"), "");
        fs::write(&plain, "buy milk\n").unwrap();
        assert_eq!(store.read("notes.locked"), "buy milk\n");
        assert!(!plain.exists() && !has(&locked, "milk"));
        assert_eq!(store.read("notes.locked"), "buy milk\n");
        // it stopped before the text was gone
        fs::write(&plain, "buy").unwrap();
        older(&plain, 60);
        assert_eq!(store.read("notes.locked"), "buy milk\n");
        assert!(!plain.exists() && !lost.exists());
        // an older island was back for a while
        older(&locked, 60);
        fs::write(&plain, "buy bread\n").unwrap();
        assert_eq!(store.read("notes.locked"), "buy bread\n");
        assert_eq!(open(&lost).as_deref(), Some("buy milk\n"));
        // nothing left to keep
        store.keep("notes.locked", "");
        assert!(!locked.exists());
        fs::write(&plain, "").unwrap();
        assert_eq!(store.read("notes.locked"), "");
        assert!(!plain.exists());
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn a_backup_takes_the_place_of_what_is_there() {
        let (old, new) = (folder("backup-old"), folder("backup-new"));
        fs::write(old.join("settings.txt"), "bounce = 0.10\r\n").unwrap();
        for (name, what) in [
            ("notes.locked", "buy milk\n"),
            (SHELF, "C:\\a.png\n"),
            (TIMERS, "an old one"),
            ("voices/1f.locked", "a voice"),
            ("pinned/2e.locked", "a picture"),
        ] {
            assert!(keep_bytes(&old.join(name), what.as_bytes()));
        }
        assert!(keep_key(&old.join("github.key"), b"token"));
        fs::write(old.join("voices/other.txt"), "no").unwrap();
        let files = collect(&old).unwrap();
        let names: Vec<_> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["settings.txt", "notes.locked", "pinned/2e.locked", "voices/1f.locked"]);

        for (name, what) in [
            ("history.locked", "npm test"),
            (SHELF, "C:\\b.png\n"),
            (TIMERS, "tea"),
            ("voices/3d.locked", "mine"),
        ] {
            assert!(keep_bytes(&new.join(name), what.as_bytes()));
        }
        let mut files = files;
        // nothing gets out of the folder
        for name in ["../out.locked", "voices/../out.locked", "github.key", "voices/", "x/1.locked"]
        {
            files.push((name.into(), b"bad".to_vec()));
        }
        assert_eq!(put_back(&new), None);
        assert!(!restore(&new, b"broken"));
        assert!(restore(&new, &backup::pack(&files).unwrap()));
        assert!(!has(&new.join(RESTORE), "milk"));
        assert_eq!(put_back(&new), Some(true));
        assert_eq!(put_back(&new), None);
        let text = |name: &str| open(&new.join(name));
        assert!(has(&new.join("settings.txt"), "bounce = 0.10"));
        assert_eq!(text("notes.locked").as_deref(), Some("buy milk\n"));
        assert_eq!(text("voices/1f.locked").as_deref(), Some("a voice"));
        assert_eq!(text("pinned/2e.locked").as_deref(), Some("a picture"));
        // what the backup doesn't have is gone, but the shelf is about this PC
        assert_eq!((text("history.locked"), text("voices/3d.locked")), (None, None));
        assert_eq!(text(SHELF).as_deref(), Some("C:\\b.png\n"));
        assert_eq!(text(TIMERS).as_deref(), Some("tea"));
        assert!(!new.join("github.key").exists() && !env::temp_dir().join("out.locked").exists());

        // a file that's in use right now isn't left out without a word
        let held = hold(&old.join("notes.locked"));
        assert!(collect(&old).is_err());
        drop(held);
        for folder in [old, new] {
            let _ = fs::remove_dir_all(folder);
        }
    }

    #[test]
    fn what_cant_be_opened_stays() {
        let folder = folder("lost");
        let mut store = Store::at(folder.join("settings.txt"));
        fs::write(folder.join("notes.locked"), "from another PC").unwrap();
        assert_eq!(store.read("notes.locked"), "");
        store.keep("notes.locked", "new");
        assert!(has(&folder.join("notes.lost"), "another PC"));
        assert_eq!(store.read("notes.locked"), "new");
        LOCKED.iter().for_each(|n| store.keep(n, "something"));
        fs::write(folder.join("history.txt"), "npm test").unwrap();
        store.write(&Settings::default()).unwrap();
        let own = |f: &Path| fs::read_dir(f).unwrap().count();
        assert!(own(&folder) > LOCKED.len());
        store.forget_here();
        assert_eq!(own(&folder), 0);
        let _ = fs::remove_dir_all(folder);
    }

    /// As another program does for a moment.
    fn hold(path: &Path) -> fs::File {
        fs::File::options().read(true).share_mode(0).open(path).unwrap()
    }

    #[test]
    fn what_cant_be_read_right_now_stays() {
        let folder = folder("held");
        let store = Store::at(folder.join("settings.txt"));
        let notes = folder.join("notes.locked");
        store.keep("notes.locked", "buy milk\n");
        // it's only for a moment, so that's waited for
        let held = hold(&notes);
        let soon = thread::spawn(move || {
            thread::sleep(BETWEEN);
            drop(held);
        });
        assert_eq!(store.read("notes.locked"), "buy milk\n");
        soon.join().unwrap();
        // this one takes longer
        let held = hold(&notes);
        assert_eq!(store.read("notes.locked"), "");
        assert!(is_unread(&notes));
        drop(held);
        for text in ["buy bread\n", ""] {
            store.keep("notes.locked", text);
            assert_eq!(open(&notes).as_deref(), Some("buy milk\n"));
        }
        assert!(!folder.join("notes.lost").exists());
        assert_eq!(store.read("notes.locked"), "buy milk\n");
        store.keep("notes.locked", "buy bread\n");
        assert_eq!(store.read("notes.locked"), "buy bread\n");
        // without the shelf, nobody knows which files are still needed
        store.write_shelf(&Shelf::parse("C:\\a.png\n"));
        let held = hold(&folder.join(SHELF));
        assert_eq!(store.shelved(), None);
        drop(held);
        assert_eq!(store.shelved(), Some(vec![PathBuf::from("C:\\a.png")]));
        // the same for what an older island wrote
        let plain = folder.join("history.txt");
        fs::write(&plain, "npm test").unwrap();
        let held = hold(&plain);
        assert_eq!(store.read(HISTORY), "");
        drop(held);
        store.keep(HISTORY, "other");
        assert_eq!(store.read(HISTORY), "npm test");
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn what_couldnt_be_written_is_tried_again() {
        let folder = folder("late");
        let mut store = Store::at(folder.join("settings.txt"));
        let notes = folder.join("notes.locked");
        store.keep("notes.locked", "one");
        let held = hold(&notes);
        store.keep("notes.locked", "two");
        store.keep("notes.locked", "three");
        store.read_if_changed();
        drop(held);
        assert_eq!(open(&notes).as_deref(), Some("one"));
        store.read_if_changed();
        assert_eq!(open(&notes).as_deref(), Some("three"));
        // the same for what has to go
        let held = hold(&notes);
        store.keep("notes.locked", "");
        store.forget_here();
        drop(held);
        assert!(notes.exists());
        store.read_if_changed();
        assert!(!notes.exists() && store.late.borrow().is_empty());
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn settings_that_cant_be_read_right_now_stay() {
        let folder = folder("held-settings");
        let path = folder.join("settings.txt");
        let old = "bounce = 0.10\r\nplaces = 1.50 2.50 Somewhere\r\nprofile = Work\r\nprofile Work = a.exe | look=floating\r\n";
        fs::write(&path, old).unwrap();
        let mut store = Store::at(path.clone());
        let all = store.read_if_changed().unwrap();
        store.write(&all).unwrap();

        let mut next = Store::at(path.clone());
        let held = hold(&path);
        assert!(next.read_if_changed().is_none());
        assert!(next.write(&Settings::default()).is_err());
        drop(held);
        assert!(next.write(&Settings::default()).is_err());
        assert!(next.read_if_changed().unwrap() == all);

        // only what's personal is held
        let personal = folder.join(PERSONAL);
        let mut next = Store::at(path.clone());
        let held = hold(&personal);
        let some = next.read_if_changed().unwrap();
        assert!(some.places != all.places && some.profiles.is_empty());
        let larger = Settings { size: 1.2, ..some.clone() };
        next.write(&larger).unwrap();
        assert!(has(&path, "size = 1.20") && has(&path, "profile = Work"));
        // what someone typed can't move over there yet, so it stays
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, format!("{text}places = 3.50 4.50 Elsewhere\r\n")).unwrap();
        let mut typed = Store::at(path.clone());
        let then = typed.read_if_changed().unwrap();
        assert!(typed.write(&then).is_err() && has(&path, "Elsewhere"));
        fs::write(&path, text).unwrap();
        drop(held);
        next.write(&larger).unwrap();
        assert!(next.write(&all).is_err());
        // the rest comes once it can be read, with the profile in use
        let back = next.read_if_changed().unwrap();
        assert!(back == Settings { size: 1.2, ..all });
        assert!(next.read_if_changed().is_none());
        next.write(&some).unwrap();
        assert!(Store::at(path.clone()).read_if_changed().unwrap() == some);
        let _ = fs::remove_dir_all(folder);
    }

    #[test]
    fn a_key_is_there_or_not_or_held() {
        let file = folder("key").join("some.key");
        assert!(take_key(&file).unwrap().is_none());
        assert!(keep_key(&file, b"first") && keep_key(&file, b"refresh"));
        assert!(!has(&file, "refresh") && !file.with_extension("new").exists());
        assert_eq!(take_key(&file).unwrap().as_deref(), Some(&b"refresh"[..]));
        let held = hold(&file);
        assert!(take_key(&file).is_err() && !keep_key(&file, b"other"));
        drop(held);
        assert!(!file.with_extension("new").exists());
        assert_eq!(take_key(&file).unwrap().as_deref(), Some(&b"refresh"[..]));
        fs::write(&file, "from another PC").unwrap();
        assert!(take_key(&file).unwrap().is_none());
        let _ = fs::remove_dir_all(file.parent().unwrap());
    }

    #[test]
    fn nothing_personal_stays_behind() {
        let (from, own) = (folder("from"), folder("own"));
        let [settings, notes, history] =
            ["settings.txt", "notes.txt", "history.txt"].map(|n| from.join(n));
        fs::write(&settings, "bounce = 0.10\r\nplaces = 1.50 2.50 Somewhere\r\n").unwrap();
        fs::write(&notes, "buy milk\n").unwrap();
        fs::write(&history, "npm test").unwrap();
        // this one can't be written
        fs::create_dir_all(own.join("history.new")).unwrap();
        move_in(&from, &own);
        assert!(!notes.exists() && has(&history, "npm test"));
        assert!(has(&settings, "bounce = 0.10") && !has(&settings, "Somewhere"));
        assert!(!has(&own.join("settings.txt"), "Somewhere"));
        let mut store = Store::at(own.join("settings.txt"));
        assert_eq!(store.read("notes.locked"), "buy milk\n");
        assert_eq!(store.read_if_changed().unwrap().places.len(), 1);
        for folder in [from, own] {
            let _ = fs::remove_dir_all(folder);
        }
    }

    #[test]
    fn whats_personal_leaves_the_settings_file() {
        let folder = folder("settings");
        let path = folder.join("settings.txt");
        let mut store = Store::at(path.clone());
        let old = "bounce = 0.10\r\nplaces = 1.50 2.50 Somewhere\r\nprofile = Work\r\nprofile Work = secret.exe | look=floating\r\n";
        fs::write(&path, old).unwrap();
        let first = store.read_if_changed().unwrap();
        assert_eq!((first.places.len(), first.profiles.len()), (1, 1));
        // someone may still be typing
        assert!(store.read_if_changed().is_none() && has(&path, "Somewhere"));
        let settled = |store: &mut Store| {
            older(&path, 60);
            store.seen = changed(&path);
            assert!(store.read_if_changed().is_none());
        };
        settled(&mut store);
        assert!(has(&path, "bounce = 0.10") && has(&path, "profile = Work"));
        for path in [&path, &folder.join(PERSONAL)] {
            assert!(!has(path, "Somewhere") && !has(path, "secret.exe"));
        }
        // the next island knows it all
        let mut next = Store::at(path.clone());
        assert!(next.read_if_changed().unwrap() == first);
        next.write(&first).unwrap();
        assert!(!has(&path, "Somewhere") && !has(&path, "secret.exe"));
        // a line in the file counts, and moves as well
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, text + "\r\nplaces = 3.50 4.50 Elsewhere\r\n").unwrap();
        older(&path, 30);
        let then = next.read_if_changed().unwrap();
        assert!(then.places != first.places && then.profiles == first.profiles);
        settled(&mut next);
        assert!(!has(&path, "Elsewhere"));
        assert!(Store::at(path.clone()).read_if_changed().unwrap() == then);
        let _ = fs::remove_dir_all(folder);
    }
}
