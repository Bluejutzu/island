//! The apps the island stays over in full screen: which ones run right now, and
//! the file of another.

use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};

use island::setup::settings::same_app;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, Result, w};

use super::others::file_of;
use crate::win::draw::screens::is_cloaked;
use crate::win::draw::window::PICKED_MESSAGE;

/// The program behind a window. Those from the Store share one that only draws
/// their frame.
pub fn program_of(window: HWND) -> Option<String> {
    let file = |w: HWND| {
        let mut id = 0;
        unsafe { GetWindowThreadProcessId(w, Some(&mut id)) };
        file_of(id).map(|f| f.to_string_lossy().into_owned())
    };
    let own = file(window)?;
    if !same_app(&own, "ApplicationFrameHost.exe") {
        return Some(own);
    }
    let class = w!("Windows.UI.Core.CoreWindow");
    unsafe { FindWindowExW(Some(window), None, class, None) }.ok().and_then(file)
}

/// The programs with a window, the one used last first.
pub fn running() -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut found as isize)) };
    let own = std::env::current_exe().map(|e| e.to_string_lossy().into_owned());
    let shell = ["explorer.exe", "TextInputHost.exe", "ShellExperienceHost.exe"];
    found.retain(|f| {
        !shell.iter().any(|s| same_app(f, s)) && !own.as_ref().is_ok_and(|o| same_app(f, o))
    });
    found
}

extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
    let found = unsafe { &mut *(found.0 as *mut Vec<String>) };
    let ordinary = unsafe {
        IsWindowVisible(window).as_bool()
            && GetWindow(window, GW_OWNER).unwrap_or_default().is_invalid()
            && GetWindowTextLengthW(window) > 0
            && GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 == 0
            && !is_cloaked(window)
    };
    if ordinary
        && let Some(file) = program_of(window)
        && !found.iter().any(|f| same_app(f, &file))
    {
        found.push(file);
    }
    true.into()
}

/// What a file is wanted for.
#[derive(Clone, Debug)]
pub enum For {
    /// The island stays over this program.
    Over,
    /// A profile comes with it.
    Profile(usize),
    /// A look to use, and one to write.
    Look,
    Save(String),
    /// The same two for a backup.
    Restore,
    Backup,
}

impl For {
    fn saves(&self) -> bool {
        matches!(self, Self::Save(_) | Self::Backup)
    }
}

/// Lets someone pick a file, on a thread of its own so that the
/// island goes on meanwhile.
pub struct Picker {
    tell: Sender<(For, String)>,
    pub picked: Receiver<(For, String)>,
    window: isize,
}

impl Picker {
    /// The window gets a `PICKED_MESSAGE` when there is one.
    pub fn new(window: HWND) -> Self {
        let (tell, picked) = channel();
        Self { tell, picked, window: window.0 as isize }
    }

    pub fn ask(&self, what: For, over: HWND) {
        let (tell, window, over) = (self.tell.clone(), self.window, over.0 as isize);
        std::thread::spawn(move || {
            let file = pick(&what, HWND(over as *mut _));
            let saves = what.saves();
            // whoever closes it wants none
            let Some(file) = file.ok().filter(|f| saves || Path::new(f).is_file()) else { return };
            if tell.send((what, file)).is_ok() {
                let window = HWND(window as *mut _);
                let _ = unsafe { PostMessageW(Some(window), PICKED_MESSAGE, WPARAM(0), LPARAM(0)) };
            }
        });
    }
}

fn pick(what: &For, over: HWND) -> Result<String> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let dialog: IFileDialog = if what.saves() {
            CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL)?
        } else {
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?
        };
        dialog.SetTitle(&HSTRING::from(match what {
            For::Over => "Which app should the island stay over?",
            For::Profile(_) => "Which app should this profile come with?",
            For::Look => "Which look would you like?",
            For::Save(_) => "Where should your look go?",
            For::Restore => "Which backup would you like back?",
            For::Backup => "Where should your backup go?",
        }))?;
        let (kind, like, end, name) = match what {
            For::Look | For::Save(_) => {
                ("Island looks", w!("*.island"), w!("island"), w!("My look.island"))
            }
            For::Restore | For::Backup => (
                "Island backups",
                w!("*.islandbackup"),
                w!("islandbackup"),
                w!("My island.islandbackup"),
            ),
            For::Over | For::Profile(_) => ("Programs", w!("*.exe"), w!("exe"), w!("")),
        };
        let kind = HSTRING::from(kind);
        let kind = COMDLG_FILTERSPEC { pszName: PCWSTR(kind.as_ptr()), pszSpec: like };
        dialog.SetFileTypes(&[kind])?;
        if what.saves() {
            dialog.SetDefaultExtension(end)?;
            dialog.SetFileName(name)?;
        }
        dialog.Show(Some(over))?;
        let name = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let file = name.to_string().unwrap_or_default();
        CoTaskMemFree(Some(name.0 as *const _));
        Ok(file)
    }
}
