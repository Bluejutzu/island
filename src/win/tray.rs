use std::path::Path;

use island::settings::{Colours, Look, Settings};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, Result};

use super::screens::{self, Screen};
use super::window::TRAY_MESSAGE;

#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Look(Look),
    Screen(String),
    ShowSong(bool),
    Colours(Colours),
    Strength(f32),
    Screenshots(bool),
    Copied(bool),
    Awake(bool),
    Guide,
    /// Minutes.
    StartTimer(u32),
    StopTimer,
    Pause,
    Resume,
    StartWithWindows(bool),
    OpenSettings,
    Quit,
}

/// How things are, for the ticks in the menu.
pub struct Now<'a> {
    pub settings: &'a Settings,
    pub screen: &'a Screen,
    pub paused: bool,
    pub starts: bool,
    pub timer: bool,
    pub awake: bool,
}

/// What can be done with a file on the shelf.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Deed {
    Open,
    ShowInFolder,
    Copy,
    Convert(&'static str),
    Remove,
}

pub struct Tray {
    window: HWND,
    icon: HICON,
}

impl Tray {
    pub fn new(window: HWND) -> Result<Self> {
        let tray = Self { window, icon: draw_icon()? };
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
        for (to, c) in d.szTip.iter_mut().zip("Island".encode_utf16()) {
            *to = c;
        }
        d
    }

    pub fn add(&self) {
        let _ = unsafe { Shell_NotifyIconW(NIM_ADD, &self.data()) };
    }

    /// Shows the menu and waits for an answer.
    pub fn ask(&self, now: Now) -> Result<Option<Choice>> {
        let set = now.settings;
        let mut menu = Menu::new()?;
        menu.group("Start a timer", |menu| {
            for &m in &set.timers {
                let label = if m == 1 { "1 minute".into() } else { format!("{m} minutes") };
                menu.item(&label, false, Choice::StartTimer(m))?;
            }
            Ok(())
        })?;
        if now.timer {
            menu.item("Stop the timer", false, Choice::StopTimer)?;
        }
        menu.item("Keep the PC awake", now.awake, Choice::Awake(!now.awake))?;
        menu.line()?;
        menu.item("Grows from the edge", set.look == Look::Edge, Choice::Look(Look::Edge))?;
        menu.item("Floats", set.look == Look::Floating, Choice::Look(Look::Floating))?;
        menu.group("Song colours", |menu| {
            for (label, c) in
                [("Flowing", Colours::Flow), ("Still", Colours::Still), ("Off", Colours::Off)]
            {
                menu.item(label, set.colours == c, Choice::Colours(c))?;
            }
            menu.line()?;
            for (label, s) in [("Soft", 0.4f32), ("Medium", 0.65), ("Strong", 0.85), ("Full", 1.0)]
            {
                menu.item(label, (set.strength - s).abs() < 0.03, Choice::Strength(s))?;
            }
            Ok(())
        })?;
        menu.line()?;
        let (song, shots, copied) = (set.show_song, set.screenshots, set.copied);
        menu.item("Show the song while it plays", song, Choice::ShowSong(!song))?;
        menu.item("Keep new screenshots on the shelf", shots, Choice::Screenshots(!shots))?;
        menu.item("Show copied colours and links", copied, Choice::Copied(!copied))?;
        menu.line()?;
        let screens = screens::all();
        if screens.len() > 1 {
            for (i, s) in screens.iter().enumerate() {
                let main = if s.main { " (main)" } else { "" };
                let label = format!("Screen {}{main}", i + 1);
                menu.item(&label, s.name == now.screen.name, Choice::Screen(s.name.clone()))?;
            }
            menu.line()?;
        }
        if now.paused {
            menu.item("Show again", false, Choice::Resume)?;
        } else {
            menu.item("Hide for an hour", false, Choice::Pause)?;
        }
        menu.item("Start with Windows", now.starts, Choice::StartWithWindows(!now.starts))?;
        menu.item("Show me around", false, Choice::Guide)?;
        menu.item("Open settings file", false, Choice::OpenSettings)?;
        menu.line()?;
        menu.item("Quit", false, Choice::Quit)?;
        Ok(menu.ask(self.window))
    }

    pub fn ask_about(&self, file: &Path, bmux: bool) -> Result<Option<Deed>> {
        let mut menu = Menu::new()?;
        menu.item("Open", false, Deed::Open)?;
        menu.item("Show in folder", false, Deed::ShowInFolder)?;
        menu.item("Copy", false, Deed::Copy)?;
        if bmux && island::shelf::is_picture(file) {
            menu.group("Convert with bmux", |menu| {
                menu.item("To WebP", false, Deed::Convert("webp"))?;
                menu.item("To AVIF", false, Deed::Convert("avif"))
            })?;
        }
        menu.line()?;
        menu.item("Take off the shelf", false, Deed::Remove)?;
        Ok(menu.ask(self.window))
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
            let _ = DestroyIcon(self.icon);
        }
    }
}

struct Menu<T> {
    handle: HMENU,
    choices: Vec<T>,
}

impl<T> Menu<T> {
    fn new() -> Result<Self> {
        Ok(Self { handle: unsafe { CreatePopupMenu()? }, choices: Vec::new() })
    }

    fn item(&mut self, label: &str, ticked: bool, choice: T) -> Result<()> {
        self.choices.push(choice);
        let flags = MF_STRING | if ticked { MF_CHECKED } else { MF_UNCHECKED };
        unsafe { AppendMenuW(self.handle, flags, self.choices.len(), &HSTRING::from(label)) }
    }

    /// A menu within the menu.
    fn group(&mut self, label: &str, fill: impl FnOnce(&mut Self) -> Result<()>) -> Result<()> {
        let inner = unsafe { CreatePopupMenu()? };
        let outer = std::mem::replace(&mut self.handle, inner);
        let filled = fill(self);
        self.handle = outer;
        // from here on it goes away together with the outer one
        unsafe { AppendMenuW(outer, MF_POPUP, inner.0 as usize, &HSTRING::from(label))? };
        filled
    }

    fn line(&mut self) -> Result<()> {
        unsafe { AppendMenuW(self.handle, MF_SEPARATOR, 0, None) }
    }

    fn ask(mut self, window: HWND) -> Option<T> {
        let (x, y) = screens::pointer()?;
        let picked = unsafe {
            let before = GetForegroundWindow();
            // without this the menu stays open when you click elsewhere
            let _ = SetForegroundWindow(window);
            let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
            let id = TrackPopupMenu(self.handle, flags, x, y, None, window, None);
            let _ = PostMessageW(Some(window), WM_NULL, Default::default(), Default::default());
            // back to whoever had the keyboard, unless you clicked somewhere else
            if GetForegroundWindow() == window && !before.is_invalid() {
                let _ = SetForegroundWindow(before);
            }
            id.0 as usize
        };
        (1..=self.choices.len()).contains(&picked).then(|| self.choices.swap_remove(picked - 1))
    }
}

impl<T> Drop for Menu<T> {
    fn drop(&mut self) {
        let _ = unsafe { DestroyMenu(self.handle) };
    }
}

/// A peach tile with the island hanging from its top edge, readable on both a
/// light and a dark taskbar.
fn draw_icon() -> Result<HICON> {
    const N: i32 = 32;
    let rounded = |x: f32, y: f32, l: f32, t: f32, r: f32, b: f32, c: f32| {
        let dx = (l + c - x).max(x - (r - c)).max(0.0);
        let dy = (t + c - y).max(y - (b - c)).max(0.0);
        dx.hypot(dy) <= c && x >= l && x <= r && y >= t && y <= b
    };
    let mut pixels = Vec::with_capacity((N * N) as usize);
    for y in 0..N {
        for x in 0..N {
            let (mut tile, mut ink) = (0u32, 0u32);
            for s in 0..16 {
                let (px, py) = (
                    x as f32 + (s % 4) as f32 / 4.0 + 0.125,
                    y as f32 + (s / 4) as f32 / 4.0 + 0.125,
                );
                if rounded(px, py, 1.0, 1.0, 31.0, 31.0, 7.0) {
                    tile += 1;
                    ink += rounded(px, py, 7.0, -8.0, 25.0, 13.0, 5.0) as u32;
                }
            }
            let mix = |light: u32| (light * (tile - ink) + 10 * ink).checked_div(tile).unwrap_or(0);
            pixels.push((tile * 255 / 16) << 24 | mix(0xff) << 16 | mix(0xc4) << 8 | mix(0x9a));
        }
    }
    unsafe {
        let color = CreateBitmap(N, N, 1, 32, Some(pixels.as_ptr() as *const _));
        let mask = CreateBitmap(N, N, 1, 1, Some([0u8; (N * N / 8) as usize].as_ptr() as *const _));
        let icon = CreateIconIndirect(&ICONINFO {
            fIcon: true.into(),
            hbmMask: mask,
            hbmColor: color,
            ..Default::default()
        });
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon
    }
}
