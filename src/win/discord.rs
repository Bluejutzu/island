//! The switch for the microphone in Discord's own window. Windows offers it to programs that
//! read the screen to people, and so to this one. Whoever is in the call sees it as well.

use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, Result};

use super::others;

/// Going through the window takes a moment, so it's not done all the time.
const LOOKS: Duration = Duration::from_secs(2);
const MUTE: &str = "user-panel-mute";
/// This one is only there in a call.
const CAMERA: &str = "rtc-camera";

/// One of its buttons.
#[derive(Default)]
struct Found {
    button: Option<IUIAutomationElement>,
    looked: Option<Instant>,
}

pub struct Discord {
    asks: Option<IUIAutomation>,
    mute: Found,
    camera: Found,
}

impl Discord {
    pub fn new() -> Self {
        let asks = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL) }.ok();
        Self { asks, mute: Found::default(), camera: Found::default() }
    }

    /// `None` if its window doesn't say.
    pub fn is_muted(&mut self) -> Option<bool> {
        let on = is_on(self.mute.find(self.asks.as_ref()?, MUTE)?);
        if on.is_err() {
            self.mute.button = None;
        }
        on.ok()
    }

    pub fn is_in_call(&mut self) -> bool {
        let button = self.asks.as_ref().and_then(|a| self.camera.find(a, CAMERA));
        let there = button.is_some_and(|b| unsafe { b.CurrentProcessId() }.is_ok());
        if !there {
            self.camera.button = None;
        }
        there
    }

    /// Whether that worked.
    pub fn mute(&mut self, on: bool) -> bool {
        let Some(now) = self.is_muted() else { return false };
        let press = |b: &IUIAutomationElement| unsafe { toggle(b)?.Toggle() };
        now == on || self.mute.button.as_ref().is_some_and(|b| press(b).is_ok())
    }
}

impl Found {
    fn find(&mut self, asks: &IUIAutomation, id: &str) -> Option<&IUIAutomationElement> {
        if self.button.is_none() && self.looked.is_none_or(|t| t.elapsed() > LOOKS) {
            self.button = windows(is_discord).iter().find_map(|w| look(asks, *w, id).ok());
            self.looked = Some(Instant::now());
        }
        self.button.as_ref()
    }
}

fn look(asks: &IUIAutomation, window: HWND, id: &str) -> Result<IUIAutomationElement> {
    unsafe {
        let is = asks.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(id))?;
        asks.ElementFromHandle(window)?.FindFirst(TreeScope_Descendants, &is)
    }
}

fn toggle(button: &IUIAutomationElement) -> Result<IUIAutomationTogglePattern> {
    unsafe { button.GetCurrentPatternAs(UIA_TogglePatternId) }
}

fn is_on(button: &IUIAutomationElement) -> Result<bool> {
    Ok(unsafe { toggle(button)?.CurrentToggleState()? } == ToggleState_On)
}

/// Those of a program that have a title, also when they're out of sight.
pub fn windows(is: fn(&str) -> bool) -> Vec<HWND> {
    unsafe extern "system" fn each(window: HWND, list: LPARAM) -> BOOL {
        unsafe {
            if GetWindowTextLengthW(window) > 0 {
                (*(list.0 as *mut Vec<HWND>)).push(window);
            }
        }
        true.into()
    }
    let mut list: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&raw mut list as isize)) };
    list.retain(|w| {
        let mut process = 0;
        unsafe { GetWindowThreadProcessId(*w, Some(&mut process)) };
        others::file_of(process).is_some_and(|f| is(&f.to_string_lossy()))
    });
    list
}

pub fn is_discord(path: &str) -> bool {
    path.rsplit('\\').next().is_some_and(|f| f.to_lowercase().starts_with("discord"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the one on this PC says: cargo test discord_says -- --ignored --nocapture
    #[test]
    #[ignore]
    fn discord_says() {
        use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut d = Discord::new();
        for _ in 0..3 {
            let since = Instant::now();
            let (muted, called) = (d.is_muted(), d.is_in_call());
            println!("discord: muted {muted:?}, in a call {called}, {:?}", since.elapsed());
        }
    }
}
