//! Gets the pieces of a map and puts them together, once someone looks at one.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use island::day::maps::{Frame, SIDE, night};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::win::desk::carry::Picture;
use crate::win::draw::images;
use crate::win::draw::window::MAP_MESSAGE;
use crate::win::music::stats::sized;

pub struct Charts {
    ask: Sender<Frame>,
    /// Nothing if no piece of it came.
    pub found: Receiver<(Frame, Option<Picture>)>,
}

impl Charts {
    /// The window gets a `MAP_MESSAGE` with each of them.
    pub fn new(window: HWND) -> Self {
        let (ask, asked) = channel::<Frame>();
        let (tell, found) = channel();
        let window = window.0 as isize;
        thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let mut next = None;
            while let Some(frame) = next.take().or_else(|| asked.recv().ok()) {
                let mut pieces = Vec::new();
                for p in frame.pieces() {
                    // someone looks at another one by now
                    next = asked.try_iter().last();
                    if next.is_some() {
                        break;
                    }
                    let picture = images::load_map(&p.address(), |data| sized(data, SIDE as u32));
                    pieces.extend(picture.ok().map(|picture| (p.left, p.top, picture)));
                }
                if next.is_some() {
                    continue;
                }
                let map = (!pieces.is_empty()).then(|| whole(&frame, &pieces));
                if tell.send((frame, map)).is_err() {
                    return;
                }
                let to = Some(HWND(window as *mut _));
                let _ = unsafe { PostMessageW(to, MAP_MESSAGE, WPARAM(0), LPARAM(0)) };
            }
        });
        Self { ask, found }
    }

    pub fn ask(&self, frame: Frame) {
        let _ = self.ask.send(frame);
    }
}

/// All pieces in one picture, at night.
fn whole(f: &Frame, pieces: &[(i64, i64, Picture)]) -> Picture {
    let mut pixels = vec![night([255; 4]); f.wide * f.high];
    for (left, top, p) in pieces {
        for (y, row) in p.pixels.chunks_exact(p.width as usize).enumerate() {
            let y = top + y as i64;
            if !(0..f.high as i64).contains(&y) {
                continue;
            }
            for (x, c) in row.iter().enumerate() {
                let x = left + x as i64;
                if (0..f.wide as i64).contains(&x) {
                    pixels[y as usize * f.wide + x as usize] = night(*c);
                }
            }
        }
    }
    Picture { path: PathBuf::new(), width: f.wide as u32, height: f.high as u32, pixels }
}

#[cfg(test)]
mod tests {
    use island::day::maps::Spot;
    use island::day::weather::At;

    use super::*;

    #[test]
    fn pieces_go_where_they_belong() {
        let spot = Spot { at: At { lat: 48.14, lon: 11.58 }, exact: true };
        let f = Frame::of(&[spot], 300.0, 200.0).unwrap();
        let side = SIDE as u32;
        let one = |i: usize| Picture {
            path: PathBuf::new(),
            width: side,
            height: side,
            pixels: vec![[40 * i as u8, 0, 0, 255]; SIDE * SIDE],
        };
        let all: Vec<_> =
            f.pieces().iter().enumerate().map(|(i, p)| (p.left, p.top, one(i))).collect();
        let map = whole(&f, &all);
        assert_eq!(map.pixels.len(), f.wide * f.high);
        for (i, p) in f.pieces().iter().enumerate() {
            let (x, y) = (p.left.max(0) as usize, p.top.max(0) as usize);
            assert_eq!(map.pixels[y * f.wide + x], night([40 * i as u8, 0, 0, 255]));
        }
    }

    /// Asks OpenStreetMap for the few pieces of one map and draws it as `pictures/map.bmp`.
    #[test]
    #[ignore]
    fn a_real_one() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let spots = [(41.146, -8.611), (41.149, -8.585), (41.140, -8.615)];
        let spots = spots.map(|(lat, lon)| Spot { at: At { lat, lon }, exact: true });
        let f = Frame::of(&spots, 488.0, 336.0).unwrap();
        let mut all = Vec::new();
        for p in f.pieces() {
            let picture = images::load_map(&p.address(), |data| sized(data, SIDE as u32)).unwrap();
            assert_eq!((picture.width, picture.height), (SIDE as u32, SIDE as u32));
            all.push((p.left, p.top, picture));
        }
        let map = whole(&f, &all);
        let (wide, high) = (map.width as i32, map.height as i32);
        let mut out = b"BM".to_vec();
        for v in [54 + wide * high * 4, 0, 54, 40, wide, -high, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
            out.extend(v.to_le_bytes());
        }
        out.extend(map.pixels.concat());
        std::fs::create_dir_all("pictures").unwrap();
        std::fs::write("pictures/view-map.bmp", out).unwrap();
        println!("{} pieces, {wide} x {high}", all.len());
    }
}
