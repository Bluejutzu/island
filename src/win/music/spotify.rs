//! The volume slider in Spotify's own window. Windows offers it to programs that read the
//! screen to people, and so to this one. It goes in steps of ten.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::Result;

use crate::win::draw::window::VOLUME_MESSAGE;
use crate::win::pc::discord::windows;

pub const STEP: f32 = 0.1;
/// Someone may move it over there, too.
const LOOKS: Duration = Duration::from_millis(400);
/// Going through the window takes a moment, so it's not done all the time.
const SEARCHES: Duration = Duration::from_secs(2);
/// It takes up to this long to get where it was sent.
const FOLLOWS: Duration = Duration::from_millis(600);

/// To this level, or only to see where it is.
type Order = Option<f32>;

pub struct Slider {
    ask: Sender<Order>,
    level: Arc<Mutex<Option<f32>>>,
    looked: Option<Instant>,
    /// What's left of turns of the wheel that weren't a whole step yet.
    rest: f32,
}

impl Slider {
    /// The window gets a `VOLUME_MESSAGE` when it was moved.
    pub fn new(window: HWND) -> Self {
        let (ask, orders) = channel();
        let level = Arc::new(Mutex::new(None));
        let (there, window) = (level.clone(), window.0 as isize);
        thread::spawn(move || follow(&orders, &there, window));
        Self { ask, level, looked: None, rest: 0.0 }
    }

    /// From 0 to 1, or `None` if its window doesn't say.
    pub fn level(&self) -> Option<f32> {
        *self.level.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn look(&mut self) {
        if self.looked.is_none_or(|t| t.elapsed() > LOOKS) {
            self.looked = Some(Instant::now());
            let _ = self.ask.send(None);
        }
    }

    pub fn set(&mut self, to: f32) {
        let to = near(to);
        if self.level() != Some(to) {
            keep(&self.level, Some(to));
            let _ = self.ask.send(Some(to));
        }
    }

    pub fn change(&mut self, notches: f32) {
        let Some(now) = self.level() else { return };
        let steps = whole(&mut self.rest, notches);
        self.set(now + steps * STEP);
    }
}

/// The closest place it can be in.
fn near(to: f32) -> f32 {
    (to.clamp(0.0, 1.0) / STEP).round() * STEP
}

/// How many whole steps there are now. What's left waits, unless it goes the other way.
fn whole(rest: &mut f32, notches: f32) -> f32 {
    if *rest * notches < 0.0 {
        *rest = 0.0;
    }
    *rest += notches;
    let steps = rest.trunc();
    *rest -= steps;
    steps
}

fn keep(level: &Mutex<Option<f32>>, new: Option<f32>) -> bool {
    let mut level = level.lock().unwrap_or_else(PoisonError::into_inner);
    std::mem::replace(&mut *level, new) != new
}

fn follow(orders: &Receiver<Order>, level: &Mutex<Option<f32>>, window: isize) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let Ok(asks) = (unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL) }) else { return };
    let mut bar = Bar { asks, found: None, searched: None };
    let mut waits = None;
    while let Ok(first) = waits.take().map_or_else(|| orders.recv(), Ok) {
        // only the last place counts
        let to = orders.try_iter().fold(first, |to, o| o.or(to));
        let mut now = bar.level();
        if let (Some(to), Some(_)) = (to, now) {
            bar.set(to);
            let until = Instant::now() + FOLLOWS;
            while bar.level() != Some(to) && Instant::now() < until && waits.is_none() {
                waits = orders.recv_timeout(Duration::from_millis(20)).ok().filter(Option::is_some);
            }
            now = bar.level();
        }
        // on its way somewhere else already
        if waits.is_none() && keep(level, now) {
            let to = Some(HWND(window as *mut _));
            let _ = unsafe { PostMessageW(to, VOLUME_MESSAGE, WPARAM(0), LPARAM(0)) };
        }
    }
}

struct Bar {
    asks: IUIAutomation,
    found: Option<IUIAutomationRangeValuePattern>,
    searched: Option<Instant>,
}

impl Bar {
    fn level(&mut self) -> Option<f32> {
        if self.found.is_none() && self.searched.is_none_or(|t| t.elapsed() > SEARCHES) {
            self.found = windows(is_spotify).iter().find_map(|w| find(&self.asks, *w).ok()?);
            self.searched = Some(Instant::now());
        }
        let now = unsafe { self.found.as_ref()?.CurrentValue() };
        if now.is_err() {
            self.found = None;
        }
        now.ok().map(|v| near(v as f32))
    }

    fn set(&self, to: f32) {
        if let Some(b) = &self.found {
            let _ = unsafe { b.SetValue(to as f64) };
        }
    }
}

/// Its name is in everyone's own language, but it's the only one that goes from 0 to 1.
fn find(asks: &IUIAutomation, window: HWND) -> Result<Option<IUIAutomationRangeValuePattern>> {
    unsafe {
        let kind = VARIANT::from(UIA_SliderControlTypeId.0);
        let is = asks.CreatePropertyCondition(UIA_ControlTypePropertyId, &kind)?;
        let all = asks.ElementFromHandle(window)?.FindAll(TreeScope_Descendants, &is)?;
        for i in 0..all.Length()? {
            let one = all.GetElement(i)?.GetCurrentPatternAs(UIA_RangeValuePatternId);
            let Ok(one): Result<IUIAutomationRangeValuePattern> = one else { continue };
            if one.CurrentMinimum()? == 0.0 && one.CurrentMaximum()? == 1.0 {
                return Ok(Some(one));
            }
        }
    }
    Ok(None)
}

pub fn is_spotify(path: &str) -> bool {
    path.rsplit('\\').next().is_some_and(|f| f.eq_ignore_ascii_case("spotify.exe"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_in_steps() {
        assert_eq!((near(0.24), near(0.26), near(1.4), near(-1.0)), (0.2, near(0.3), 1.0, 0.0));
        // a touchpad sends a little at a time
        let mut rest = 0.0;
        let all: Vec<_> = [0.4, 0.4, 0.4, 1.0, -0.5, -0.5].map(|n| whole(&mut rest, n)).to_vec();
        assert_eq!(all, [0.0, 0.0, 1.0, 1.0, 0.0, -1.0]);
        assert!(is_spotify(r"C:\Apps\Spotify.exe") && !is_spotify(r"C:\Spotify\other.exe"));
    }

    /// Moves the one on this PC a step and back, so nothing should play:
    /// cargo test spotify_follows -- --ignored --nocapture
    #[test]
    #[ignore]
    fn spotify_follows() {
        let mut s = Slider::new(HWND::default());
        let wait = |s: &mut Slider| {
            thread::sleep(Duration::from_millis(900));
            s.look();
            thread::sleep(Duration::from_millis(300));
            s.level()
        };
        let Some(was) = wait(&mut s) else { return println!("Spotify isn't open here") };
        let to = if was > 0.5 { -1.0 } else { 1.0 };
        s.change(to);
        let there = wait(&mut s);
        s.set(was);
        println!("spotify: {was}, then {there:?}, and back at {:?}", wait(&mut s));
        assert_eq!(there, Some(near(was + to * STEP)));
    }
}
