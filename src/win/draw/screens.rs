use island::pc::power::Power;
use island::setup::settings::{Edge, same_app};
use island::shape::brain::{Area, covers_most, is_full_screen};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::*;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Shell::{QUNS_PRESENTATION_MODE, SHQueryUserNotificationState};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, w};

use super::window::Windows;
use crate::win::from_wide;
use crate::win::pc::over::program_of;

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    /// Windows' own name, such as `\\.\DISPLAY1`.
    pub name: String,
    pub area: Area,
    pub scale: f32,
    pub main: bool,
    /// Without the taskbar.
    pub work: Area,
    /// Which edge the island is on, and where along it, from 0 to 1.
    pub edge: Edge,
    pub place: f32,
}

impl Screen {
    /// Where its edge starts, and how long it is.
    pub fn along(&self) -> (i32, i32) {
        let [left, top, right, bottom] = self.area;
        if self.edge.sideways() { (top, bottom - top) } else { (left, right - left) }
    }

    /// A point in units: how far along the edge, and how far away from it. Only at the top the
    /// island goes over a taskbar.
    pub fn hung(&self, x: i32, y: i32) -> (f32, f32) {
        let deep = match self.edge {
            Edge::Top => y - self.area[1],
            Edge::Bottom => self.work[3] - 1 - y,
            Edge::Left => x - self.work[0],
            Edge::Right => self.work[2] - 1 - x,
        };
        let along = if self.edge.sideways() { y } else { x } - self.along().0;
        (along as f32 / self.scale, deep as f32 / self.scale)
    }

    /// The pixel at the edge that's so many units along it.
    pub fn on_edge(&self, along: f32) -> (i32, i32) {
        let at = (self.along().0 as f32 + along * self.scale) as i32;
        match self.edge {
            Edge::Top => (at, self.area[1]),
            Edge::Bottom => (at, self.work[3] - 1),
            Edge::Left => (self.work[0], at),
            Edge::Right => (self.work[2] - 1, at),
        }
    }

    /// Whether the pointer goes on behind the edge instead of stopping there.
    pub fn goes_on(&self) -> bool {
        match self.edge {
            Edge::Top => false,
            Edge::Bottom => self.work[3] < self.area[3],
            Edge::Left => self.work[0] > self.area[0],
            Edge::Right => self.work[2] < self.area[2],
        }
    }

    /// The middle of the island, twice as far from the start of its edge in pixels as it is,
    /// as the middle of a screen can be half a pixel.
    pub fn middle_twice(&self) -> i32 {
        let wide = self.along().1;
        // an open one and what's beside it fit at either end
        let room = if self.edge.sideways() { 230.0 } else { 250.0 };
        let room = ((room * self.scale) as i32).min(wide / 2);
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
        work: area(info.monitorInfo.rcWork),
        scale: dpi.max(96) as f32 / 96.0,
        main: info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY != 0,
        edge: Edge::Top,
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
/// on while someone works on another screen, or in a small window above it. Those
/// in `over` don't mind the island.
pub fn taken(screen: &Screen, windows: &Windows, over: &[String]) -> bool {
    unsafe {
        let front = GetForegroundWindow();
        let shares = !front.is_invalid() && fills(front, screen) && lets_in(front, over);
        if !shares && SHQueryUserNotificationState().is_ok_and(|s| s == QUNS_PRESENTATION_MODE) {
            return true;
        }
        if !front.is_invalid() {
            let here = area_of(front).is_some_and(|a| covers_any(a, screen.area));
            if windows.owns(front) && here {
                return false; // someone called it up
            }
            if !windows.owns(front) && !shares && fills(front, screen) {
                return true;
            }
        }
        // from the top down, until something hides the rest
        let mut look = Look { screen, front, over, found: false };
        let _ = EnumWindows(Some(each_below), LPARAM(&raw mut look as isize));
        look.found
    }
}

struct Look<'a> {
    screen: &'a Screen,
    front: HWND,
    over: &'a [String],
    found: bool,
}

/// Whether its program is one of those the island stays over.
fn lets_in(w: HWND, over: &[String]) -> bool {
    // most have none, and asking for the program takes a moment
    !over.is_empty() && program_of(w).is_some_and(|p| over.iter().any(|o| same_app(o, &p)))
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
            && !is_cloaked(w)
    };
    if !ordinary && w != look.front {
        return true.into();
    }
    look.found = w != look.front && fills(w, screen) && !lets_in(w, look.over);
    let hides = area_of(w).is_some_and(|a| covers_most(a, screen.area));
    (!look.found && !hides).into()
}

/// On another desktop, or an app that Windows only keeps ready.
pub fn is_cloaked(w: HWND) -> bool {
    let mut how = 0_u32;
    let size = size_of::<u32>() as u32;
    let got = unsafe { DwmGetWindowAttribute(w, DWMWA_CLOAKED, (&raw mut how).cast(), size) };
    got.is_ok() && how != 0
}

pub fn area_of(w: HWND) -> Option<Area> {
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

/// How much larger someone made text in Windows' accessibility settings. More than
/// this wouldn't fit on a screen.
pub fn text_scale() -> f32 {
    let (mut percent, mut size) = (100_u32, 4_u32);
    let out = Some((&raw mut percent).cast());
    let key = w!("Software\\Microsoft\\Accessibility");
    let name = w!("TextScaleFactor");
    let size = Some(&raw mut size);
    let _ =
        unsafe { RegGetValueW(HKEY_CURRENT_USER, key, name, RRF_RT_REG_DWORD, None, out, size) };
    (percent as f32 / 100.0).clamp(1.0, 1.75)
}

/// "Animation effects" in Windows' accessibility settings.
pub fn wants_motion() -> bool {
    let mut on = BOOL(1);
    let out = Some(&raw mut on as *mut _);
    let none = SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0);
    let _ = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, out, none) };
    on.as_bool()
}
