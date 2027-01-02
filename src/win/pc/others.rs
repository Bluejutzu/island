//! Other programs: the one that plays, the clipboard, and bmux.

use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::{env, fs};

use island::desk::clip::{Clip, read};
use island::music::genius;
use island::pc::apps;
use island::program::update;
use windows::Win32::Foundation::{
    CloseHandle, FILETIME, HANDLE, HGLOBAL, HWND, LPARAM, SYSTEMTIME, WPARAM,
};
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::System::Ole::{CF_DIB, CF_UNICODETEXT};
use windows::Win32::System::Threading::*;
use windows::Win32::System::Time::{
    FileTimeToSystemTime, SystemTimeToFileTime, SystemTimeToTzSpecificLocalTime,
};
use windows::Win32::UI::Shell::{IShellItem, SHCreateItemFromParsingName, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Error, HSTRING, PCWSTR, PWSTR, Result, w};

use crate::win::draw::window::CONVERTED_MESSAGE;

pub fn open(what: &str) {
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, SW_SHOWNORMAL);
    }
}

/// The form on GitHub to say what's wrong. The version is on it, for whoever
/// writes it to see and send, or not.
pub fn report() {
    open(&format!(
        "https://github.com/Bluejutzu/island/issues/new?template=1-wrong.yml&version={}",
        update::name().replace(' ', "+")
    ));
}

/// The song on Genius, in the browser. This is the only moment Genius hears of it.
pub fn show_on_genius(title: &str, artist: &str) {
    let (page, search) = (genius::page(title, artist), genius::search(title, artist));
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        // a made up address can be wrong
        let page = page.filter(|p| !p.strip_prefix(GENIUS).is_some_and(is_missing));
        open(&page.unwrap_or(search));
    });
}

const GENIUS: &str = "https://genius.com";

/// Whether Genius says there's no such page. Anything else, also no answer at
/// all, is for the browser to find out.
fn is_missing(path: &str) -> bool {
    status(path).is_ok_and(|s| s == 404)
}

fn status(path: &str) -> Result<u32> {
    unsafe {
        let agent = w!("Mozilla/5.0 (Windows NT 10.0; Win64; x64)");
        let kind = WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY;
        let all = Web::new(WinHttpOpen(agent, kind, None, None, 0))?;
        WinHttpSetTimeouts(all.0, 1500, 1500, 1500, 1500)?;
        let site = Web::new(WinHttpConnect(all.0, w!("genius.com"), 443, 0))?;
        let path = HSTRING::from(path);
        let none = std::ptr::null();
        let secure = WINHTTP_FLAG_SECURE;
        let page =
            Web::new(WinHttpOpenRequest(site.0, w!("HEAD"), &path, None, None, none, secure))?;
        WinHttpSendRequest(page.0, None, None, 0, 0, 0)?;
        WinHttpReceiveResponse(page.0, std::ptr::null_mut())?;
        page.status()
    }
}

/// Something of WinHTTP's.
pub struct Web(pub *mut std::ffi::c_void);

impl Web {
    /// What the site answered a request with, 200 when all is well.
    pub fn status(&self) -> Result<u32> {
        let (mut status, mut size) = (0u32, 4u32);
        let what = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
        let out = Some(&raw mut status as *mut _);
        let none = std::ptr::null_mut();
        unsafe { WinHttpQueryHeaders(self.0, what, None, out, &mut size, none)? };
        Ok(status)
    }

    pub fn new(handle: *mut std::ffi::c_void) -> Result<Self> {
        if handle.is_null() { Err(Error::from_thread()) } else { Ok(Self(handle)) }
    }
}

impl Drop for Web {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// Explorer, with the file selected.
pub fn show_in_folder(path: &Path) {
    // Explorer has its own idea of quotes, so this is put together by hand
    let _ = Command::new("explorer.exe").raw_arg(format!("/select,\"{}\"", path.display())).spawn();
}

/// Brings up the app that plays, by the name Windows has for it: the id of a
/// packaged app, or just `Spotify.exe`.
pub fn show_player(app: &str) {
    if !app.to_lowercase().ends_with(".exe") {
        if !app.is_empty() {
            open(&format!(r"shell:AppsFolder\{app}"));
        }
        return;
    }
    let mut found = (app.to_lowercase(), HWND::default());
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&raw mut found as isize));
    }
    to_front(found.1);
}

/// Opens an app by Windows' name for it. Those without a window of their own only have
/// a place in Windows' list of notifications.
pub fn open_app(app: &str) {
    let place = format!(r"shell:AppsFolder\{app}");
    let found: Result<IShellItem> =
        unsafe { SHCreateItemFromParsingName(&HSTRING::from(&place), None) };
    open(if found.is_ok() && !app.is_empty() { &place } else { "ms-actioncenter:" });
}

/// Works after a click on the island, which is what allows it.
pub fn to_front(window: HWND) {
    if window.is_invalid() {
        return;
    }
    unsafe {
        if IsIconic(window).as_bool() {
            let _ = ShowWindow(window, SW_RESTORE);
        }
        let _ = SetForegroundWindow(window);
    }
}

pub fn is_open(window: HWND) -> bool {
    unsafe { IsWindow(Some(window)) }.as_bool()
}

/// The file of a running program, by its name.
pub fn program(name: &str) -> Option<PathBuf> {
    let same = |n: &[u16]| crate::win::from_wide(n).eq_ignore_ascii_case(name);
    unsafe {
        let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let size = size_of::<PROCESSENTRY32W>() as u32;
        let mut p = PROCESSENTRY32W { dwSize: size, ..Default::default() };
        let mut more = Process32FirstW(all, &mut p).is_ok();
        let mut found = None;
        while more && found.is_none() {
            found = same(&p.szExeFile).then(|| file_of(p.th32ProcessID)).flatten();
            more = Process32NextW(all, &mut p).is_ok();
        }
        let _ = CloseHandle(all);
        found
    }
}

/// The program a process belongs to. Some draw their windows and make their sound with a
/// browser that comes with Windows, and that one says nothing about them.
pub fn owner_of(process: u32) -> Option<PathBuf> {
    let file = file_of(process)?;
    let is = |n: &str| n.eq_ignore_ascii_case("msedgewebview2.exe");
    if !file.file_name().is_some_and(|n| is(&n.to_string_lossy())) {
        return Some(file);
    }
    let all = processes();
    let mut at = process;
    for _ in 0..8 {
        let (parent, _) = all.get(&at)?;
        at = *parent;
        if !is(&all.get(&at)?.1) {
            return file_of(at);
        }
    }
    None
}

/// All that run, with those that started them and their names.
fn processes() -> HashMap<u32, (u32, String)> {
    let mut all = HashMap::new();
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return all };
        let size = size_of::<PROCESSENTRY32W>() as u32;
        let mut p = PROCESSENTRY32W { dwSize: size, ..Default::default() };
        let mut more = Process32FirstW(list, &mut p).is_ok();
        while more {
            let name = crate::win::from_wide(&p.szExeFile);
            all.insert(p.th32ProcessID, (p.th32ParentProcessID, name));
            more = Process32NextW(list, &mut p).is_ok();
        }
        let _ = CloseHandle(list);
    }
    all
}

/// A program that called, with those that started it.
#[derive(Clone, Debug, Default)]
pub struct Caller {
    /// The nearest first.
    pub through: String,
    /// The first one that isn't only there to start others, by its file.
    pub by: Option<PathBuf>,
    /// The window it runs in, if that can be told, or 0.
    pub window: isize,
}

/// Those who are only there to start others.
const SHELLS: [&str; 11] = [
    "cmd",
    "powershell",
    "pwsh",
    "bash",
    "sh",
    "wsl",
    "conhost",
    "openconsole",
    "env",
    "island",
    "island-command",
];

/// Who's behind a process, by Windows' own account.
pub fn caller(process: u32) -> Caller {
    let mut all = processes();
    let (mut names, mut by, mut line) = (Vec::new(), None, Vec::new());
    let mut at = process;
    // a number is used again once its process is gone, so it could go in circles
    for _ in 0..12 {
        let Some((parent, name)) = all.remove(&at) else { break };
        let short = name.to_ascii_lowercase().trim_end_matches(".exe").to_string();
        // the desktop starts them all
        if matches!(short.as_str(), "explorer" | "services" | "svchost" | "userinit" | "") {
            break;
        }
        line.push(at);
        let shell = SHELLS.contains(&short.as_str());
        if by.is_none() && !shell {
            by = file_of(at);
        }
        if !short.starts_with("island") {
            names.push(name.trim_end_matches(".exe").to_string());
        }
        if started(parent) > started(at) {
            break;
        }
        at = parent;
    }
    names.dedup();
    names.truncate(4);
    Caller { through: names.join(" in "), by, window: window_of(line) }
}

/// The window of one of these processes: the one in front, or the first of the
/// nearest. A shell of its own can be in a terminal that didn't start it, which
/// is told by being in front.
fn window_of(line: Vec<u32>) -> isize {
    struct Look {
        line: Vec<u32>,
        best: usize,
        window: isize,
    }
    extern "system" fn each(window: HWND, l: LPARAM) -> BOOL {
        let look = unsafe { &mut *(l.0 as *mut Look) };
        let mut process = 0;
        unsafe {
            GetWindowThreadProcessId(window, Some(&mut process));
            if let Some(i) = look.line.iter().position(|p| *p == process)
                && i < look.best
                && IsWindowVisible(window).as_bool()
                && GetWindowTextLengthW(window) > 0
            {
                (look.best, look.window) = (i, window.0 as isize);
            }
        }
        true.into()
    }
    unsafe {
        let front = GetForegroundWindow();
        let mut process = 0;
        GetWindowThreadProcessId(front, Some(&mut process));
        if line.contains(&process) {
            return front.0 as isize;
        }
        let mut look = Look { best: line.len(), line, window: 0 };
        let _ = EnumWindows(Some(each), LPARAM(&raw mut look as isize));
        if look.window == 0 {
            let mut class = [0; 64];
            let n = GetClassNameW(front, &mut class) as usize;
            let class = String::from_utf16_lossy(&class[..n]);
            if ["CASCADIA_HOSTING_WINDOW_CLASS", "ConsoleWindowClass"].contains(&class.as_str()) {
                return front.0 as isize;
            }
        }
        look.window
    }
}

/// When a process was started, or 0 if it won't tell.
fn started(process: u32) -> u64 {
    let mut times = [FILETIME::default(); 4];
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process) else {
            return 0;
        };
        let [a, b, c, d] = &mut times;
        let _ = GetProcessTimes(p, a, b, c, d);
        let _ = CloseHandle(p);
    }
    (times[0].dwHighDateTime as u64) << 32 | times[0].dwLowDateTime as u64
}

/// What the clock on the wall showed, in seconds since 1970.
pub fn wall_clock(at: u64) -> i64 {
    const TO_1970: u64 = 11_644_473_600;
    let since = (at + TO_1970) * 10_000_000;
    let when = FILETIME { dwLowDateTime: since as u32, dwHighDateTime: (since >> 32) as u32 };
    let (mut world, mut here, mut out) =
        (SYSTEMTIME::default(), SYSTEMTIME::default(), FILETIME::default());
    let done = unsafe {
        FileTimeToSystemTime(&when, &mut world)
            .and_then(|_| SystemTimeToTzSpecificLocalTime(None, &world, &mut here))
            .and_then(|_| SystemTimeToFileTime(&here, &mut out))
    };
    if done.is_err() {
        return at as i64;
    }
    let out = (out.dwHighDateTime as u64) << 32 | out.dwLowDateTime as u64;
    (out / 10_000_000) as i64 - TO_1970 as i64
}

/// What a program calls itself, such as `Google Chrome`.
pub fn name_of(path: &str) -> String {
    let file = path.rsplit('\\').next().unwrap_or(path);
    described(path).unwrap_or_else(|| apps::name(file))
}

/// What's written about a program inside its file.
fn described(path: &str) -> Option<String> {
    unsafe {
        let path = HSTRING::from(path);
        let mut about = vec![0u8; GetFileVersionInfoSizeW(&path, None) as usize];
        let all = about.as_mut_ptr().cast();
        GetFileVersionInfoW(&path, None, about.len() as u32, all).ok()?;
        let look = |what: &str| {
            let (mut at, mut len) = (std::ptr::null_mut(), 0);
            let there = VerQueryValueW(all, &HSTRING::from(what), &mut at, &mut len).as_bool();
            (there && len > 0 && !at.is_null()).then_some((at, len as usize))
        };
        let (at, len) = look(r"\VarFileInfo\Translation")?;
        if len < 4 {
            return None;
        }
        let [language, page] = at.cast::<[u16; 2]>().read_unaligned();
        let (at, len) =
            look(&format!(r"\StringFileInfo\{language:04x}{page:04x}\FileDescription"))?;
        let words = crate::win::from_wide(std::slice::from_raw_parts(at.cast::<u16>(), len));
        let words = words.trim();
        // some write a whole sentence
        (!words.is_empty() && words.chars().count() <= 40).then(|| words.to_owned())
    }
}

pub fn file_of(process: u32) -> Option<PathBuf> {
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let mut name = [0u16; 1024];
        let mut len = name.len() as u32;
        let out = PWSTR(name.as_mut_ptr());
        let known = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, out, &mut len);
        let _ = CloseHandle(process);
        known.ok()?;
        Some(PathBuf::from(String::from_utf16_lossy(&name[..len as usize])))
    }
}

extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
    unsafe {
        let found = &mut *(found.0 as *mut (String, HWND));
        let owner = GetWindow(window, GW_OWNER).unwrap_or_default();
        if !IsWindowVisible(window).as_bool()
            || !owner.is_invalid()
            || GetWindowTextLengthW(window) == 0
        {
            return true.into();
        }
        let mut id = 0;
        GetWindowThreadProcessId(window, Some(&mut id));
        let same = file_of(id)
            .and_then(|f| f.file_name().map(|n| n.to_string_lossy().to_lowercase()))
            .is_some_and(|n| n == found.0);
        if same {
            found.1 = window;
            return false.into();
        }
        true.into()
    }
}

/// More than a picture of three large screens.
const HUGE: usize = 120_000_000;

/// A colour or link that was just copied. Password managers mark what they copy,
/// and that's never looked at.
pub fn copied(window: HWND) -> Option<Clip> {
    read(&pasted(window)?)
}

/// Puts a few words where pasting finds them. False if that didn't work.
pub fn copy_words(window: HWND, words: &str) -> bool {
    let wide = words.encode_utf16().chain([0]).flat_map(u16::to_le_bytes);
    copy(window, &[(CF_UNICODETEXT.0 as u32, &wide.collect::<Vec<_>>())])
}

/// The same for a secret, which no history of copied things keeps.
pub fn copy_secret(window: HWND, words: &str) -> bool {
    let wide = words.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>();
    let [skips, keeps, sends] = [
        w!("ExcludeClipboardContentFromMonitorProcessing"),
        w!("CanIncludeInClipboardHistory"),
        w!("CanUploadToCloudClipboard"),
    ]
    .map(|name| unsafe { RegisterClipboardFormatW(name) });
    let no = &[0; 4][..];
    copy(window, &[(skips, no), (keeps, no), (sends, no), (CF_UNICODETEXT.0 as u32, &wide)])
}

/// The same for a picture.
pub fn copy_picture(window: HWND, png: &[u8], dib: &[u8]) -> bool {
    let kind = unsafe { RegisterClipboardFormatW(w!("PNG")) };
    copy(window, &[(kind, png), (CF_DIB.0 as u32, dib)])
}

/// Someone else may be reading or writing at the same time.
fn open_clipboard(window: HWND) -> bool {
    (0..10).any(|_| {
        let open = unsafe { OpenClipboard(Some(window)) }.is_ok();
        if !open {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        open
    })
}

fn copy(window: HWND, all: &[(u32, &[u8])]) -> bool {
    if !open_clipboard(window) {
        return false;
    }
    let mut done = false;
    unsafe {
        let _ = EmptyClipboard();
        for (kind, what) in all {
            let Ok(data) = GlobalAlloc(GMEM_MOVEABLE, what.len()) else { continue };
            let at = GlobalLock(data) as *mut u8;
            if !at.is_null() {
                std::ptr::copy_nonoverlapping(what.as_ptr(), at, what.len());
                let _ = GlobalUnlock(data);
                done |= SetClipboardData(*kind, Some(HANDLE(data.0))).is_ok();
            }
        }
        let _ = CloseClipboard();
    }
    done
}

/// What pasting would give, unless it's a secret.
pub fn pasted(window: HWND) -> Option<String> {
    // nothing longer than a link is worth reading
    held(window, 2100)
}

/// The same, as long as it's no longer than this.
pub fn held(window: HWND, most: usize) -> Option<String> {
    look(window, CF_UNICODETEXT.0 as u32, false, |all| words(all, most))
}

/// The same even if it's a secret. Only for when someone wants to give the island one.
pub fn secret(window: HWND) -> Option<String> {
    look(window, CF_UNICODETEXT.0 as u32, true, |all| words(all, 200))
}

fn words(all: &[u8], most: usize) -> String {
    let wide = all.as_chunks().0.iter().map(|c| u16::from_le_bytes(*c));
    crate::win::from_wide(&wide.take(most).collect::<Vec<_>>())
}

/// A picture that was copied, unless it's a secret or huge.
pub fn held_picture(window: HWND) -> Option<Vec<u8>> {
    look(window, CF_DIB.0 as u32, false, |all| (all.len() <= HUGE).then(|| all.to_vec()))?
}

fn look<T>(window: HWND, kind: u32, secrets: bool, read: impl FnOnce(&[u8]) -> T) -> Option<T> {
    unsafe {
        let there =
            |name: PCWSTR| IsClipboardFormatAvailable(RegisterClipboardFormatW(name)).is_ok();
        let skips = there(w!("ExcludeClipboardContentFromMonitorProcessing"))
            || there(w!("Clipboard Viewer Ignore"));
        if skips && !secrets || IsClipboardFormatAvailable(kind).is_err() {
            return None;
        }
        if !open_clipboard(window) {
            return None;
        }
        let number = |name: PCWSTR| {
            let data = GetClipboardData(RegisterClipboardFormatW(name)).ok()?;
            let data = HGLOBAL(data.0);
            let at = GlobalLock(data) as *const u32;
            let value = (!at.is_null() && GlobalSize(data) >= 4).then(|| at.read_unaligned());
            let _ = GlobalUnlock(data);
            value
        };
        let secret = !secrets && number(w!("CanIncludeInClipboardHistory")) == Some(0);
        let found = GetClipboardData(kind).ok().filter(|_| !secret).and_then(|d| {
            let data = HGLOBAL(d.0);
            let at = GlobalLock(data) as *const u8;
            let all =
                (!at.is_null()).then(|| read(std::slice::from_raw_parts(at, GlobalSize(data))));
            let _ = GlobalUnlock(data);
            all
        });
        let _ = CloseClipboard();
        found
    }
}

/// Converts files in the browser, without sending them anywhere.
pub const PRESS: &str = "https://press.bluejutzu.dev";

/// Where converted pictures are, until nobody needs them.
pub fn converted() -> PathBuf {
    crate::win::program::store::aside().join("converted")
}

/// The user's own command line tool for pictures.
pub struct Bmux {
    program: Option<PathBuf>,
    tell: Sender<Vec<PathBuf>>,
    pub done: Receiver<Vec<PathBuf>>,
}

impl Bmux {
    pub fn find() -> Self {
        let folders = env::var_os("PATH").unwrap_or_default();
        let program = env::split_paths(&folders)
            .flat_map(|f| [f.join("bmux.cmd"), f.join("bmux.exe")])
            .find(|p| p.is_file());
        let (tell, done) = channel();
        Self { program, tell, done }
    }

    pub fn is_there(&self) -> bool {
        self.program.is_some()
    }

    /// The new files go to a folder of their own, and the window gets a
    /// `CONVERTED_MESSAGE` once they're there. The original stays as it is.
    pub fn convert(&self, path: PathBuf, to: &'static str, window: HWND) {
        let Some(program) = self.program.clone() else { return };
        let (tell, window) = (self.tell.clone(), window.0 as isize);
        std::thread::spawn(move || {
            const NO_WINDOW: u32 = 0x0800_0000;
            let made = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |t| t.as_millis());
            let folder = converted().join(made.to_string());
            let _ = fs::create_dir_all(&folder);
            let _ = Command::new(program)
                .arg("convert")
                .arg(&path)
                .args(["--to", to, "--out"])
                .arg(&folder)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(NO_WINDOW)
                .status();
            let files = fs::read_dir(&folder).into_iter().flatten().flatten();
            let _ = tell.send(files.map(|f| f.path()).filter(|p| p.is_file()).collect());
            let window = HWND(window as *mut _);
            let _ = unsafe { PostMessageW(Some(window), CONVERTED_MESSAGE, WPARAM(0), LPARAM(0)) };
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What Genius answers: cargo test genius -- --ignored --nocapture
    #[test]
    #[ignore]
    fn genius_answers() {
        for (title, artist) in [
            ("Where This Flower Blooms (feat. Frank Ocean)", "Tyler, The Creator"),
            ("Bohemian Rhapsody - Remastered 2011", "Queen"),
            ("No Such Song At All", "Nobody Ever"),
        ] {
            let page = genius::page(title, artist).unwrap();
            println!("genius: {:?} {page}", status(page.strip_prefix(GENIUS).unwrap()));
        }
    }
}
