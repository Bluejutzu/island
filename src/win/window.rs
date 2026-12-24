//! The two windows. The island itself is a layered window, where Windows lets
//! clicks fall through every fully transparent pixel. Its shadow is only partly
//! transparent and would catch clicks, so it lives in a second window behind it
//! that ignores the mouse altogether. The shadow has the island cut out of it, so
//! it doesn't matter which of the two ends up in front.

use std::cell::RefCell;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

pub const TRAY_MESSAGE: u32 = WM_APP + 1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Click,
    TrayMenu,
    /// Explorer restarted and forgot our icon.
    TrayLost,
    ScreensChanged,
    SettingsChanged,
}

thread_local! {
    // The window procedure can be called in the middle of almost anything, so it
    // only notes what happened. The main loop does the work.
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static TASKBAR_CREATED: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
}

pub fn take_events() -> Vec<Event> {
    EVENTS.take()
}

fn note(e: Event) {
    EVENTS.with_borrow_mut(|list| {
        if !list.contains(&e) {
            list.push(e);
        }
    });
}

pub struct Windows {
    pub island: HWND,
    pub shadow: HWND,
}

impl Windows {
    pub fn new() -> Result<Self> {
        let class = w!("IslandWindow");
        let instance = unsafe { GetModuleHandleW(None)? };
        unsafe {
            RegisterClassExW(&WNDCLASSEXW {
                cbSize: size_of::<WNDCLASSEXW>() as u32,
                lpfnWndProc: Some(procedure),
                hInstance: instance.into(),
                hCursor: LoadCursorW(None, IDC_HAND)?,
                lpszClassName: class,
                ..Default::default()
            })
        };
        let make = |title: &str, extra| unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST | extra,
                PCWSTR(class.as_ptr()),
                &HSTRING::from(title),
                WS_POPUP,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(instance.into()),
                None,
            )
        };
        let shadow = make("Island shadow", WS_EX_TRANSPARENT)?;
        let island = make("Island", WINDOW_EX_STYLE(0))?;
        Ok(Self { island, shadow })
    }

    pub fn show(&self) {
        let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
        unsafe {
            for window in [self.shadow, self.island] {
                let _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, keep);
            }
        }
    }

    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.island, SW_HIDE);
            let _ = ShowWindow(self.shadow, SW_HIDE);
        }
    }

    pub fn owns(&self, window: HWND) -> bool {
        window == self.island || window == self.shadow
    }
}

impl Drop for Windows {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.island);
            let _ = DestroyWindow(self.shadow);
        }
    }
}

extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match message {
        WM_LBUTTONDOWN => note(Event::Click),
        // never take the keyboard away from what you're working in
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        TRAY_MESSAGE => {
            if matches!(l.0 as u32, WM_RBUTTONUP | WM_LBUTTONUP) {
                note(Event::TrayMenu);
            }
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => note(Event::ScreensChanged),
        WM_SETTINGCHANGE => note(Event::SettingsChanged),
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ if message == TASKBAR_CREATED.with(|m| *m) => note(Event::TrayLost),
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    LRESULT(0)
}
