//! The two windows. The island itself is a layered window, where Windows lets
//! clicks fall through every fully transparent pixel. Its shadow is only partly
//! transparent and would catch clicks, so it lives in a second window behind it
//! that ignores the mouse altogether. The shadow has the island cut out of it, so
//! it doesn't matter which of the two ends up in front.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use island::setup::keys::Deed;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::AddClipboardFormatListener;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemServices::MK_SHIFT;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, VIRTUAL_KEY, VK_CONTROL, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, Result, w};

use crate::win::program::crash;

pub const TRAY_MESSAGE: u32 = WM_APP + 1;
pub const SONG_MESSAGE: u32 = WM_APP + 2;
pub const VOLUME_MESSAGE: u32 = WM_APP + 3;
pub const SPEAKER_MESSAGE: u32 = WM_APP + 4;
pub const PICTURE_MESSAGE: u32 = WM_APP + 5;
pub const LIGHT_MESSAGE: u32 = WM_APP + 6;
pub const GADGET_MESSAGE: u32 = WM_APP + 7;
pub const CONVERTED_MESSAGE: u32 = WM_APP + 8;
pub const COMMAND_MESSAGE: u32 = WM_APP + 9;
pub const UPDATE_MESSAGE: u32 = WM_APP + 10;
pub const WORDS_MESSAGE: u32 = WM_APP + 11;
pub const STATS_MESSAGE: u32 = WM_APP + 12;
pub const WEATHER_MESSAGE: u32 = WM_APP + 13;
pub const PICKED_MESSAGE: u32 = WM_APP + 14;
pub const NEXT_MESSAGE: u32 = WM_APP + 15;
pub const LOADS_MESSAGE: u32 = WM_APP + 16;
pub const CALENDAR_MESSAGE: u32 = WM_APP + 17;
pub const COLOUR_MESSAGE: u32 = WM_APP + 18;
pub const HUB_MESSAGE: u32 = WM_APP + 19;
pub const MAP_MESSAGE: u32 = WM_APP + 20;
pub const OFFER_MESSAGE: u32 = WM_APP + 21;
pub const FEED_MESSAGE: u32 = WM_APP + 22;

const COPIED_TIMER: usize = 77;
/// Milliseconds until something copied is looked at.
const COPIED_AFTER: u32 = 150;

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The left button, in pixels from the window's top left corner.
    Down(i32, i32),
    Up(i32, i32),
    /// Something else took the mouse while the button was down.
    Lost,
    MiddleClick,
    RightClick(i32, i32),
    /// While the island has the keyboard.
    Key(char),
    /// Any key by Windows' number for it, and whether Ctrl and Shift are held.
    Press(u16, bool, bool),
    KeysLost,
    /// Keys that do something were pressed, wherever.
    Shortcut(Deed),
    /// Files are held over the island, or not any more.
    DragOver(bool),
    Dropped(Vec<PathBuf>),
    /// Something was copied, anywhere.
    Copied,
    /// The small picture of a file is ready.
    Picture,
    /// The brightness is known, and whether someone else changed it.
    Light(bool),
    Gadgets,
    Converted,
    /// The `island` command said something.
    Command,
    /// About a new version.
    Update,
    /// Of a song.
    Words,
    /// More is known about a song, an album or an artist.
    Stats,
    /// Something about the song after this one.
    Next,
    /// Something is new in the folder with downloads.
    Loads,
    /// A calendar is here.
    Calendar,
    /// A map is, or there's none.
    Map,
    /// GitHub said something.
    Hub,
    /// About what Claude asks below an answer.
    Offer,
    /// From an app that tells something by itself.
    Feed,
    /// One was picked from the screen, or nobody wanted to.
    Colour,
    /// It's known what the weather is like.
    Weather,
    /// Someone picked a program for the island to stay over.
    Picked,
    /// 120 for each notch, more than 0 away from you.
    Wheel(i32),
    /// The same sideways, more than 0 on to the next one.
    Swipe(i32),
    /// News about what's playing.
    Song,
    Volume,
    /// The sound comes from another device now.
    Speaker,
    /// Asked for from the tray icon.
    Menu,
    /// Explorer restarted and forgot our icon.
    TrayLost,
    ScreensChanged,
    SettingsChanged,
}

thread_local! {
    // The window procedure can be called in the middle of almost anything, so it
    // only notes what happened. The main loop does the work.
    static EVENTS: RefCell<Vec<Event>> = const { RefCell::new(Vec::new()) };
    static THROUGH: Cell<bool> = const { Cell::new(false) };
    static PULLS: Cell<bool> = const { Cell::new(false) };
    static SIDEWAYS: Cell<bool> = const { Cell::new(false) };
    static TASKBAR_CREATED: u32 = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
}

/// Whether clicks go to whatever is behind it, as long as that's the island's own.
pub fn lets_through(on: bool) {
    THROUGH.set(on);
}

/// Whether the pointer is on the handle, which goes up and down, or sideways.
pub fn pulls(on: bool, sideways: bool) {
    SIDEWAYS.set(sideways);
    if PULLS.replace(on) != on && on {
        show_pull();
    }
}

fn show_pull() {
    unsafe {
        if let Ok(arrows) = LoadCursorW(None, if SIDEWAYS.get() { IDC_SIZEWE } else { IDC_SIZENS })
        {
            SetCursor(Some(arrows));
        }
    }
}

pub fn take_events() -> Vec<Event> {
    EVENTS.take()
}

pub fn note(e: Event) {
    EVENTS.with_borrow_mut(|list| {
        // two quick clicks in one place are still two clicks
        let counts = matches!(
            e,
            Event::Down(..)
                | Event::Up(..)
                | Event::MiddleClick
                | Event::Wheel(_)
                | Event::Swipe(_)
                | Event::Key(_)
                | Event::Press(..)
                | Event::Shortcut(_)
                | Event::DragOver(_)
                | Event::Dropped(_)
        );
        if counts || !list.contains(&e) {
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
        let _ = unsafe { AddClipboardFormatListener(island) };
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
    let (x, y) = (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
    match message {
        WM_NCHITTEST if THROUGH.get() => return LRESULT(HTTRANSPARENT as isize),
        WM_LBUTTONDOWN => {
            // so a drag along the progress bar may leave the window
            unsafe { SetCapture(window) };
            note(Event::Down(x, y));
        }
        WM_LBUTTONUP => {
            note(Event::Up(x, y));
            let _ = unsafe { ReleaseCapture() };
        }
        WM_CAPTURECHANGED => note(Event::Lost),
        WM_MBUTTONDOWN => note(Event::MiddleClick),
        // as browsers have it
        WM_MOUSEWHEEL if w.0 & MK_SHIFT.0 as usize != 0 => {
            note(Event::Swipe(-((w.0 >> 16) as i16 as i32)));
        }
        WM_MOUSEHWHEEL => note(Event::Swipe((w.0 >> 16) as i16 as i32)),
        WM_MOUSEWHEEL => note(Event::Wheel((w.0 >> 16) as i16 as i32)),
        WM_RBUTTONUP => note(Event::RightClick(x, y)),
        WM_CHAR => note(Event::Key(char::from_u32(w.0 as u32).unwrap_or(' '))),
        WM_KEYDOWN => {
            let held = |key: VIRTUAL_KEY| unsafe { GetKeyState(key.0 as i32) } < 0;
            note(Event::Press(w.0 as u16, held(VK_CONTROL), held(VK_SHIFT)));
        }
        // they're numbered from 1
        WM_HOTKEY => {
            if let Some(d) = w.0.checked_sub(1).and_then(|i| Deed::ALL.get(i)) {
                note(Event::Shortcut(*d));
            }
        }
        WM_SETCURSOR if l.0 as u16 as u32 == HTCLIENT && PULLS.get() => {
            show_pull();
            return LRESULT(1);
        }
        WM_KILLFOCUS => note(Event::KeysLost),
        // whoever copies may not be done yet, and nobody else can read or write
        // while we do
        WM_CLIPBOARDUPDATE => {
            unsafe { SetTimer(Some(window), COPIED_TIMER, COPIED_AFTER, None) };
        }
        WM_TIMER if w.0 == COPIED_TIMER => {
            let _ = unsafe { KillTimer(Some(window), COPIED_TIMER) };
            note(Event::Copied)
        }
        PICTURE_MESSAGE => note(Event::Picture),
        LIGHT_MESSAGE => note(Event::Light(w.0 == 1)),
        GADGET_MESSAGE => note(Event::Gadgets),
        CONVERTED_MESSAGE => note(Event::Converted),
        COMMAND_MESSAGE => note(Event::Command),
        UPDATE_MESSAGE => note(Event::Update),
        WORDS_MESSAGE => note(Event::Words),
        STATS_MESSAGE => note(Event::Stats),
        NEXT_MESSAGE => note(Event::Next),
        LOADS_MESSAGE => note(Event::Loads),
        CALENDAR_MESSAGE => note(Event::Calendar),
        MAP_MESSAGE => note(Event::Map),
        COLOUR_MESSAGE => note(Event::Colour),
        HUB_MESSAGE => note(Event::Hub),
        OFFER_MESSAGE => note(Event::Offer),
        FEED_MESSAGE => note(Event::Feed),
        WEATHER_MESSAGE => note(Event::Weather),
        PICKED_MESSAGE => note(Event::Picked),
        SONG_MESSAGE => note(Event::Song),
        VOLUME_MESSAGE => note(Event::Volume),
        SPEAKER_MESSAGE => note(Event::Speaker),
        // never take the keyboard away from what you're working in
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        TRAY_MESSAGE => {
            if matches!(l.0 as u32, WM_RBUTTONUP | WM_LBUTTONUP) {
                note(Event::Menu);
            }
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED => note(Event::ScreensChanged),
        WM_SETTINGCHANGE => note(Event::SettingsChanged),
        WM_ENDSESSION if w.0 != 0 => crash::detail(|| "Windows ends it".into()),
        WM_DESTROY => unsafe { PostQuitMessage(0) },
        _ if message == TASKBAR_CREATED.with(|m| *m) => note(Event::TrayLost),
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    LRESULT(0)
}
