//! The icon near the clock.

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

use super::window::TRAY_MESSAGE;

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

    pub fn icon(&self) -> HICON {
        self.icon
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
