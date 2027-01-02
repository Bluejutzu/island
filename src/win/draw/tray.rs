//! The icon near the clock.

use island::program::update;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{PCWSTR, Result};

use super::window::TRAY_MESSAGE;

pub struct Tray {
    window: HWND,
    icon: HICON,
    /// For its other windows.
    pub large: HICON,
}

impl Tray {
    pub fn new(window: HWND) -> Result<Self> {
        let tray = Self { window, icon: logo(SM_CXSMICON)?, large: logo(SM_CXICON)? };
        tray.add();
        Ok(tray)
    }

    fn data(&self) -> NOTIFYICONDATAW {
        let mut d = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: 1,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
            uCallbackMessage: TRAY_MESSAGE,
            hIcon: self.icon,
            ..Default::default()
        };
        let name = if update::DEV { "Island, dev build" } else { "Island" };
        for (to, c) in d.szTip.iter_mut().zip(name.encode_utf16()) {
            *to = c;
        }
        d
    }

    pub fn add(&self) {
        let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &self.data()) };
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
            let _ = DestroyIcon(self.icon);
            let _ = DestroyIcon(self.large);
        }
    }
}

/// The program's own icon, as large as Windows wants it there.
fn logo(size: SYSTEM_METRICS_INDEX) -> Result<HICON> {
    unsafe {
        let (us, side) = (GetModuleHandleW(None)?.into(), GetSystemMetrics(size));
        let ours = LoadImageW(Some(us), PCWSTR(1 as _), IMAGE_ICON, side, side, LR_DEFAULTCOLOR);
        // one that was built without it still needs something to click
        ours.map(|i| HICON(i.0)).or_else(|_| CopyIcon(LoadIconW(None, IDI_APPLICATION)?))
    }
}
