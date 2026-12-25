use island::brain::{Area, covers_most, is_full_screen};
use island::power::Power;
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{QUNS_PRESENTATION_MODE, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::BOOL;

use super::from_wide;
use super::window::Windows;

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// Windows' own name, such as `\\.\DISPLAY1`.
    pub name: String,
    pub area: Area,
    pub scale: f32,
    pub main: bool,
    /// Where on its top edge the island is, from 0 to 1.
    pub place: f32,
}

impl Screen {
    /// The middle of the island, twice as far from the left in pixels as it is,
    /// as the middle of a screen can be half a pixel.
    pub fn middle_twice(&self) -> i32 {
        let wide = self.area[2] - self.area[0];
        // an open one and what's beside it fit at either end
        let room = ((250.0 * self.scale) as i32).min(wide / 2);
        let twice = 2.0 * room as f32 + (wide - 2 * room) as f32 * 2.0 * self.place;
        // on whole pixels at any place
        (twice.round() as i32 & !1) + (wide & 1)
    }

    /// The same in units.
    pub fn middle(&self) -> f32 {
        self.middle_twice() as f32 / 2.0 / self.scale
    }
}

pub fn all() -> Vec<Screen> {
    extern "system" fn each(m: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
        let list = unsafe { &mut *(list.0 as *mut Vec<Screen>) };
        list.extend(describe(m));
        true.into()
    }
    let mut list = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(each), LPARAM(&raw mut list as isize));
    }
    list
}

/// The one a point is on.
pub fn at(x: i32, y: i32) -> Option<Screen> {
    describe(unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) })
}

/// The chosen screen, or the main one while that isn't plugged in.
pub fn pick(name: Option<&str>) -> Option<Screen> {
    let list = all();
    let chosen = list.iter().find(|s| Some(s.name.as_str()) == name);
    chosen.or(list.iter().find(|s| s.main)).or(list.first()).cloned()
}

fn describe(m: HMONITOR) -> Option<Screen> {
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if !unsafe { GetMonitorInfoW(m, &raw mut info as *mut MONITORINFO) }.as_bool() {
        return None;
    }
    let (mut dpi, mut same) = (96, 96);
    let _ = unsafe { GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dpi, &mut same) };
    Some(Screen {
        name: from_wide(&info.szDevice),
        area: area(info.monitorInfo.rcMonitor),
        scale: dpi.max(96) as f32 / 96.0,
        main: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        place: 0.5,
    })
}

fn area(r: RECT) -> Area {
    [r.left, r.top, r.right, r.bottom]
}

pub fn pointer() -> Option<(i32, i32)> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.ok().map(|()| (p.x, p.y))
}

/// Whether a game, a film or a presentation wants this screen to itself. It goes
/// on while someone works on another screen, or in a small window above it.
pub fn taken(screen: &Screen, windows: &Windows) -> bool {
    unsafe {
        if SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_PRESENTATION_MODE) {
            return true;
        }
        let front = GetForegroundWindow();
        if !front.is_invalid() {
            let here = area_of(front).is_some_and(|a| covers_any(a, screen.area));
            if windows.owns(front) && here {
                return false; // someone called it up
            }
            if !windows.owns(front) && fills(front, screen) {
                return true;
            }
        }
        // from the top down, until something hides the rest
        let mut look = Look { screen, front, found: false };
        let _ = EnumWindows(Some(each_below), LPARAM(&raw mut look as isize));
        look.found
    }
}

struct Look<'a> {
    screen: &'a Screen,
    front: HWND,
    found: bool,
}

extern "system" fn each_below(w: HWND, look: LPARAM) -> BOOL {
    let look = unsafe { &mut *(look.0 as *mut Look) };
    let screen = look.screen;
    // what lies over everything without being an app, such as an overlay for games
    let ghost = WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED;
    let ordinary = unsafe {
        IsWindowVisible(w).as_bool()
            && !IsIconic(w).as_bool()
            && GetWindowLongPtrW(w, GWL_EXSTYLE) as u32 & ghost.0 == 0
            && GetWindowTextLengthW(w) > 0
            && !is_cloaked(w)
    };
    if !ordinary && w != look.front {
        return true.into();
    }
    look.found = w != look.front && fills(w, screen);
    let hides = area_of(w).is_some_and(|a| covers_most(a, screen.area));
    (!look.found && !hides).into()
}

/// On another desktop, or an app that Windows only keeps ready.
fn is_cloaked(w: HWND) -> bool {
    let mut how = 0_u32;
    let size = size_of::<u32>() as u32;
    let got = unsafe { DwmGetWindowAttribute(w, DWMWA_CLOAKED, (&raw mut how).cast(), size) };
    got.is_ok() && how != 0
}

fn area_of(w: HWND) -> Option<Area> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(w, &mut r) }.ok().map(|()| area(r))
}

fn covers_any(a: Area, b: Area) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

fn fills(w: HWND, screen: &Screen) -> bool {
    let Some(a) = area_of(w) else { return false };
    let mut class = [0u16; 64];
    unsafe {
        GetClassNameW(w, &mut class);
        let style = GetWindowLongPtrW(w, GWL_STYLE) as u32;
        let titled = style & WS_CAPTION.0 == WS_CAPTION.0;
        let maximised = titled && IsZoomed(w).as_bool();
        is_full_screen(a, screen.area, maximised, &from_wide(&class))
    }
}

/// `None` on a PC without a battery.
pub fn power() -> Option<Power> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    // 128 stands for no battery, 255 for not knowing
    let there = s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100 && s.ACLineStatus <= 1;
    there.then_some(Power { percent: s.BatteryLifePercent, plugged: s.ACLineStatus == 1 })
}

/// "Animation effects" in Windows' accessibility settings.
pub fn wants_motion() -> bool {
    let mut on = BOOL(1);
    let out = Some(&raw mut on as *mut _);
    let none = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, out, none) };
    on.as_bool()
}
