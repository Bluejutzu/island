//! The screen's brightness. Monitors are asked over their cable and laptops
//! through the driver of their own screen. Both can be slow, so that happens on
//! a thread of its own.

use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{HMONITOR, MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::w;

use crate::win::draw::screens::Screen;
use crate::win::draw::window::LIGHT_MESSAGE;

/// A laptop's keys change the brightness without a word, so look this often.
const LOOK: Duration = Duration::from_millis(400);
const UNKNOWN: i32 = -1;

enum Ask {
    /// The island is on the screen with this point.
    Screen(i32, i32),
    /// Whole percent.
    Set(i32),
}

pub struct Light {
    asks: Sender<Ask>,
    percent: Arc<AtomicI32>,
}

impl Light {
    /// The window gets a `LIGHT_MESSAGE` with 1 when something else changed it,
    /// and with 0 when it only became known.
    pub fn start(window: HWND, screen: &Screen) -> Self {
        let (asks, asked) = channel();
        let percent = Arc::new(AtomicI32::new(UNKNOWN));
        let (out, window) = (percent.clone(), window.0 as isize);
        std::thread::spawn(move || run(&asked, &out, window));
        let light = Self { asks, percent };
        light.move_to(screen);
        light
    }

    pub fn move_to(&self, screen: &Screen) {
        let [l, t, r, b] = screen.area;
        let _ = self.asks.send(Ask::Screen((l + r) / 2, (t + b) / 2));
    }

    /// `None` for a screen that can't be asked.
    pub fn percent(&self) -> Option<u8> {
        u8::try_from(self.percent.load(Relaxed)).ok()
    }

    pub fn set(&self, percent: u8) {
        let percent = percent.min(100) as i32;
        if self.percent.swap(percent, Relaxed) != percent {
            let _ = self.asks.send(Ask::Set(percent));
        }
    }
}

enum Lamp {
    Monitor(Box<PHYSICAL_MONITOR>, u32, u32),
    Laptop(HANDLE),
}

impl Lamp {
    fn find(x: i32, y: i32) -> Option<Self> {
        let on = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTOPRIMARY) };
        Self::monitor(on).or_else(Self::laptop)
    }

    fn monitor(on: HMONITOR) -> Option<Self> {
        unsafe {
            let mut count = 0;
            GetNumberOfPhysicalMonitorsFromHMONITOR(on, &mut count).ok()?;
            let mut list = vec![PHYSICAL_MONITOR::default(); count as usize];
            GetPhysicalMonitorsFromHMONITOR(on, &mut list).ok()?;
            let mut found = None;
            for m in list {
                let (mut low, mut now, mut high) = (0, 0, 0);
                let handle = m.hPhysicalMonitor;
                let answers = GetMonitorBrightness(handle, &mut low, &mut now, &mut high) != 0;
                if found.is_none() && answers && high > low {
                    found = Some(Self::Monitor(Box::new(m), low, high));
                } else {
                    let _ = DestroyPhysicalMonitors(&[m]);
                }
            }
            found
        }
    }

    fn laptop() -> Option<Self> {
        let rights = GENERIC_READ.0 | GENERIC_WRITE.0;
        let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
        let plain = FILE_ATTRIBUTE_NORMAL;
        let panel =
            unsafe { CreateFileW(w!(r"\\.\LCD"), rights, share, None, OPEN_EXISTING, plain, None) };
        let lamp = Self::Laptop(panel.ok()?);
        lamp.read().is_some().then_some(lamp)
    }

    fn read(&self) -> Option<i32> {
        unsafe {
            match self {
                Self::Monitor(m, low, high) => {
                    let (mut a, mut now, mut b) = (0, 0, 0);
                    let there =
                        GetMonitorBrightness(m.hPhysicalMonitor, &mut a, &mut now, &mut b) != 0;
                    let part = now.saturating_sub(*low) as f32 / (high - low) as f32;
                    there.then(|| (part * 100.0).round() as i32)
                }
                Self::Laptop(panel) => {
                    let (mut now, mut size) = (DISPLAY_BRIGHTNESS::default(), 0);
                    DeviceIoControl(
                        *panel,
                        IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS,
                        None,
                        0,
                        Some(&raw mut now as *mut _),
                        size_of::<DISPLAY_BRIGHTNESS>() as u32,
                        Some(&mut size),
                        None,
                    )
                    .ok()?;
                    let plugged = now.ucDisplayPolicy as u32 != DISPLAYPOLICY_DC;
                    Some(if plugged { now.ucACBrightness } else { now.ucDCBrightness } as i32)
                }
            }
        }
    }

    fn set(&self, percent: i32) {
        unsafe {
            match self {
                Self::Monitor(m, low, high) => {
                    let to = *low as f32 + (high - low) as f32 * percent as f32 / 100.0;
                    SetMonitorBrightness(m.hPhysicalMonitor, to.round() as u32);
                }
                Self::Laptop(panel) => {
                    // drivers know only some steps, often every ten percent
                    let mut steps = [0u8; 256];
                    let mut count = 0;
                    let _ = DeviceIoControl(
                        *panel,
                        IOCTL_VIDEO_QUERY_SUPPORTED_BRIGHTNESS,
                        None,
                        0,
                        Some(steps.as_mut_ptr().cast()),
                        256,
                        Some(&mut count),
                        None,
                    );
                    let near = steps[..count.min(256) as usize]
                        .iter()
                        .copied()
                        .min_by_key(|s| (*s as i32 - percent).abs());
                    let to = near.unwrap_or(percent as u8);
                    let new = DISPLAY_BRIGHTNESS {
                        ucDisplayPolicy: (DISPLAYPOLICY_AC | DISPLAYPOLICY_DC) as u8,
                        ucACBrightness: to,
                        ucDCBrightness: to,
                    };
                    let _ = DeviceIoControl(
                        *panel,
                        IOCTL_VIDEO_SET_DISPLAY_BRIGHTNESS,
                        Some(&raw const new as *const _),
                        size_of::<DISPLAY_BRIGHTNESS>() as u32,
                        None,
                        0,
                        None,
                        None,
                    );
                }
            }
        }
    }
}

impl Drop for Lamp {
    fn drop(&mut self) {
        unsafe {
            match self {
                Self::Monitor(m, ..) => drop(DestroyPhysicalMonitors(&[**m])),
                Self::Laptop(panel) => drop(CloseHandle(*panel)),
            }
        }
    }
}

fn run(asked: &Receiver<Ask>, out: &AtomicI32, window: isize) {
    let mut lamp: Option<Lamp> = None;
    let mut last = UNKNOWN;
    let tell = |by_someone: bool| {
        let window = HWND(window as *mut _);
        let by = WPARAM(by_someone as usize);
        let _ = unsafe { PostMessageW(Some(window), LIGHT_MESSAGE, by, LPARAM(0)) };
    };
    loop {
        let first = if matches!(lamp, Some(Lamp::Laptop(_))) {
            asked.recv_timeout(LOOK)
        } else {
            asked.recv().map_err(|_| RecvTimeoutError::Disconnected)
        };
        match first {
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                let now = lamp.as_ref().and_then(Lamp::read).unwrap_or(last);
                if now != last {
                    last = now;
                    out.store(now, Relaxed);
                    tell(true);
                }
            }
            Ok(first) => {
                // dragging asks faster than a monitor can follow
                let (mut screen, mut set) = (None, None);
                for ask in std::iter::once(first).chain(asked.try_iter()) {
                    match ask {
                        Ask::Screen(x, y) => screen = Some((x, y)),
                        Ask::Set(p) => set = Some(p),
                    }
                }
                if let Some((x, y)) = screen {
                    // let go of the old one first
                    drop(lamp.take());
                    lamp = Lamp::find(x, y);
                    last = lamp.as_ref().and_then(Lamp::read).unwrap_or(UNKNOWN);
                    out.store(last, Relaxed);
                    tell(false);
                }
                if let (Some(p), Some(l)) = (set, &lamp) {
                    l.set(p);
                    // a laptop's screen may have gone to the nearest step
                    last = if matches!(l, Lamp::Laptop(_)) { l.read().unwrap_or(p) } else { p };
                }
            }
        }
    }
}
