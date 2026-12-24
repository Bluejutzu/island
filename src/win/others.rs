//! Other programs: the one that plays, the clipboard, and bmux.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::{env, fs};

use island::clip::{Clip, read};
use windows::Win32::Foundation::{CloseHandle, HGLOBAL, HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, PWSTR, w};

use super::window::CONVERTED_MESSAGE;

pub fn open(what: &str) {
    unsafe {
        ShellExecuteW(None, w!("open"), &HSTRING::from(what), None, None, SW_SHOWNORMAL);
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
        let window = found.1;
        if !window.is_invalid() {
            if IsIconic(window).as_bool() {
                let _ = ShowWindow(window, SW_RESTORE);
            }
            let _ = SetForegroundWindow(window);
        }
    }
}

/// The file of a running program, by its name.
pub fn program(name: &str) -> Option<PathBuf> {
    let same = |n: &[u16]| super::from_wide(n).eq_ignore_ascii_case(name);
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

fn file_of(process: u32) -> Option<PathBuf> {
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

/// A colour or link that was just copied. Password managers mark what they copy,
/// and that's never looked at.
pub fn copied(window: HWND) -> Option<Clip> {
    unsafe {
        let there =
            |name: PCWSTR| IsClipboardFormatAvailable(RegisterClipboardFormatW(name)).is_ok();
        if there(w!("ExcludeClipboardContentFromMonitorProcessing"))
            || there(w!("Clipboard Viewer Ignore"))
            || IsClipboardFormatAvailable(CF_UNICODETEXT.0 as u32).is_err()
        {
            return None;
        }
        // someone else may be reading it at the same time
        (0..5).find(|_| {
            let open = OpenClipboard(Some(window)).is_ok();
            if !open {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            open
        })?;
        let number = |name: PCWSTR| {
            let data = GetClipboardData(RegisterClipboardFormatW(name)).ok()?;
            let data = HGLOBAL(data.0);
            let at = GlobalLock(data) as *const u32;
            let value = (!at.is_null() && GlobalSize(data) >= 4).then(|| at.read_unaligned());
            let _ = GlobalUnlock(data);
            value
        };
        let secret = number(w!("CanIncludeInClipboardHistory")) == Some(0);
        let text =
            GetClipboardData(CF_UNICODETEXT.0 as u32).ok().filter(|_| !secret).and_then(|d| {
                let data = HGLOBAL(d.0);
                let at = GlobalLock(data) as *const u16;
                // nothing longer than a link is worth reading
                let len = (GlobalSize(data) / 2).min(2100);
                let text =
                    (!at.is_null()).then(|| super::from_wide(std::slice::from_raw_parts(at, len)));
                let _ = GlobalUnlock(data);
                text
            });
        let _ = CloseClipboard();
        read(&text?)
    }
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
            let base = env::var_os("LOCALAPPDATA").map_or_else(env::temp_dir, PathBuf::from);
            let folder = base.join("Island").join("converted").join(made.to_string());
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
