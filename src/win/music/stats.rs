//! Looks up songs, albums and artists, once someone wants to see their page.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use island::music::stats::{Goal, Library, Sheet, Source};
use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{Error, Result};

use crate::win::desk::carry::Picture;
use crate::win::draw::images;
use crate::win::draw::window::STATS_MESSAGE;
use crate::win::program::update::{TOO_MANY, get};

/// More than any page or picture needs.
const MOST: usize = 8 << 20;
/// How long whoever says it's too much is left alone.
const REST: Duration = Duration::from_secs(3 * 60);
/// No picture is kept larger than this.
const SIDE: u32 = 1000;
/// So many small ones are kept for the next page.
const KEPT: usize = 120;

/// What was found, bit by bit.
#[derive(Clone, Debug)]
pub enum Found {
    Sheet(Arc<Sheet>),
    /// Also blurred.
    Picture(Arc<Picture>, Arc<Picture>, Arc<Picture>),
    /// The small one from this address.
    Icon(String, Arc<Picture>),
    /// There's no such thing, or no internet.
    Nothing,
}

pub struct Finder {
    ask: Sender<Goal>,
    pub found: Receiver<(Goal, Found)>,
}

impl Finder {
    /// The window gets a `STATS_MESSAGE` with each answer.
    pub fn new(window: HWND) -> Self {
        let (ask, asked) = channel::<Goal>();
        let (tell, found) = channel();
        let window = window.0 as isize;
        let (icons, wanted) = channel();
        let to = tell.clone();
        std::thread::spawn(move || see_icons(window, wanted, to));
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let say = |goal: &Goal, what: Found| {
                let _ = tell.send((goal.clone(), what));
                wake(window);
            };
            let mut library = Library::default();
            let mut rests: HashMap<Source, Instant> = HashMap::new();
            while let Ok(mut goal) = asked.recv() {
                // whoever went on already doesn't need the one before
                while let Ok(newer) = asked.try_recv() {
                    goal = newer;
                }
                let mut ask = |from: Source, address: &str| {
                    if rests.get(&from).is_some_and(|since| since.elapsed() < REST) {
                        return None;
                    }
                    let answer = get(address, MOST);
                    if answer.as_ref().is_err_and(|e| e.code() == TOO_MANY) {
                        rests.insert(from, Instant::now());
                    }
                    answer.ok()
                };
                let mut pictured = false;
                let sheet = goal.find(&mut library, &mut ask, &mut |s| {
                    say(&goal, Found::Sheet(Arc::new(s.clone())));
                    if std::mem::replace(&mut pictured, true) {
                        return;
                    }
                    let small = s.entries().map(|e| e.picture.clone());
                    let _ = icons.send((goal.clone(), small.filter(|a| !a.is_empty()).collect()));
                    if !s.picture.is_empty()
                        && let Ok(p) = images::load(&s.picture, read)
                    {
                        let (soft, faded) = (p.soft(), p.faded());
                        say(&goal, Found::Picture(Arc::new(p), Arc::new(soft), Arc::new(faded)));
                    }
                });
                say(&goal, sheet.map_or(Found::Nothing, |s| Found::Sheet(Arc::new(s))));
            }
        });
        Self { ask, found }
    }

    pub fn ask(&self, goal: Goal) {
        let _ = self.ask.send(goal);
    }
}

fn wake(window: isize) {
    let window = HWND(window as *mut _);
    let _ = unsafe { PostMessageW(Some(window), STATS_MESSAGE, WPARAM(0), LPARAM(0)) };
}

/// Gets the small pictures on a page, which nothing else has to wait for.
fn see_icons(window: isize, wanted: Receiver<(Goal, Vec<String>)>, tell: Sender<(Goal, Found)>) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut kept: Vec<(String, Arc<Picture>)> = Vec::new();
    let mut next = None;
    while let Some((goal, all)) = next.take().or_else(|| wanted.recv().ok()) {
        for address in all {
            // whoever went on doesn't need the rest
            if let Ok(newer) = wanted.try_recv() {
                next = Some(newer);
                break;
            }
            let have = kept.iter().find(|(a, _)| *a == address).map(|(_, p)| p.clone());
            let new = || {
                let p = Arc::new(images::load(&address, read).ok()?);
                Some((p, true))
            };
            let Some((p, new)) = have.map(|p| (p, false)).or_else(new) else { continue };
            if new {
                if kept.len() == KEPT {
                    kept.remove(0);
                }
                kept.push((address.clone(), p.clone()));
            }
            if tell.send((goal.clone(), Found::Icon(address, p))).is_err() {
                return;
            }
            wake(window);
        }
    }
}

pub fn read(data: &[u8]) -> Result<Picture> {
    sized(data, SIDE)
}

/// The same, with no side longer than this.
pub fn sized(data: &[u8], side: u32) -> Result<Picture> {
    unsafe {
        let images: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = images.CreateStream()?;
        stream.InitializeFromMemory(data)?;
        let decoder = images.CreateDecoderFromStream(
            &stream,
            std::ptr::null(),
            WICDecodeMetadataCacheOnDemand,
        )?;
        let mut best = None;
        // an icon has itself in many sizes
        for i in 0..decoder.GetFrameCount()?.min(32) {
            let (frame, mut width, mut height) = (decoder.GetFrame(i)?, 0, 0);
            frame.GetSize(&mut width, &mut height)?;
            if best.as_ref().is_none_or(|(_, w, _)| width > *w) {
                best = Some((frame, width, height));
            }
        }
        let nothing = || Error::from_hresult(E_FAIL);
        let (frame, mut width, mut height) = best.ok_or_else(nothing)?;
        let most = width.max(height).max(1);
        let fit = |v: u32| (v as u64 * side.min(most) as u64 / most as u64).max(1) as u32;
        (width, height) = (fit(width), fit(height));
        let scaler = images.CreateBitmapScaler()?;
        scaler.Initialize(&frame, width, height, WICBitmapInterpolationModeFant)?;
        let plain = images.CreateFormatConverter()?;
        plain.Initialize(
            &scaler,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapDitherTypeNone,
            None,
            0.0,
            WICBitmapPaletteTypeCustom,
        )?;
        let mut pixels = vec![[0u8; 4]; (width * height) as usize];
        plain.CopyPixels(std::ptr::null(), width * 4, pixels.as_flattened_mut())?;
        Ok(Picture { path: PathBuf::new(), width, height, pixels })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blurs_a_picture() {
        let (width, height) = (400, 300);
        let dark = |i| if i % 400 < 200 { [0, 0, 0, 255] } else { [200, 100, 50, 255] };
        let p = Picture {
            path: PathBuf::new(),
            width,
            height,
            pixels: (0..120_000).map(dark).collect(),
        };
        let soft = p.soft();
        assert_eq!((soft.width, soft.height, soft.pixels.len()), (88, 66, 88 * 66));
        let row = &soft.pixels[88 * 30..88 * 31];
        assert_eq!((row[0], row[87]), ([0, 0, 0, 255], [200, 100, 50, 255]));
        assert!((80..120).contains(&row[44][0]), "{:?}", row[44]);
        let tiny = Picture { path: PathBuf::new(), width: 1, height: 1, pixels: vec![[9; 4]] };
        assert_eq!(tiny.soft().pixels, [[9; 4]]);
        assert_eq!(tiny.faded().pixels, [[0; 4]]);
        let faded = p.faded();
        assert_eq!((faded.pixels[399], faded.pixels[300]), ([0; 4], [200, 100, 50, 255]));
        assert!((10..150).contains(&faded.pixels[370][0]));
    }

    /// A picture of two pixels in the simplest format there is.
    #[test]
    fn reads_a_picture() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let mut bmp = b"BM".to_vec();
        for n in [62u32, 0, 54, 40, 2, 1, 1 | 24 << 16, 0, 8, 0, 0, 0, 0] {
            bmp.extend(n.to_le_bytes());
        }
        bmp.extend([1, 2, 3, 250, 251, 252, 0, 0]);
        let p = read(&bmp).unwrap();
        assert_eq!((p.width, p.height), (2, 1));
        assert_eq!(p.pixels, [[1, 2, 3, 255], [250, 251, 252, 255]]);
        assert!(read(b"nothing like a picture").is_err());
    }
}
