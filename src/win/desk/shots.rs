//! Copied pictures. They're kept as PNG, as they'd take a lot of memory otherwise, and that
//! happens on a thread of its own.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use island::desk::clips::{as_dib, as_file};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{Error, Interface, Result};

use super::carry::Picture;
use crate::win::draw::window::PICTURE_MESSAGE;
use crate::win::program::store;

/// How large the one on the list is at most.
const SMALL: u32 = 96;

#[derive(Clone)]
pub struct Shot {
    pub id: u64,
    pub wide: u32,
    pub high: u32,
    pub png: Arc<Vec<u8>>,
    pub small: Arc<Picture>,
}

enum Wish {
    Keep(Vec<u8>),
    /// One that was pinned.
    Load(u64, PathBuf),
    Give(Arc<Vec<u8>>),
}

pub enum Done {
    Kept(Shot),
    Loaded(Shot),
    /// Its file is gone, or from another PC.
    Lost(u64),
    /// To paste, for programs that know PNG and all others.
    Given(Arc<Vec<u8>>, Vec<u8>),
}

pub struct Shots {
    asks: Sender<Wish>,
    ready: Receiver<Done>,
}

impl Shots {
    /// The window gets a `PICTURE_MESSAGE` for each one that's ready.
    pub fn start(window: HWND) -> Self {
        let (asks, asked) = channel();
        let (tell, ready) = channel();
        let window = window.0 as isize;
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            while let Ok(wish) = asked.recv() {
                let Some(done) = fulfil(wish) else { continue };
                let _ = tell.send(done);
                let window = HWND(window as *mut _);
                let _ =
                    unsafe { PostMessageW(Some(window), PICTURE_MESSAGE, WPARAM(0), LPARAM(0)) };
            }
        });
        Self { asks, ready }
    }

    pub fn keep(&self, copied: Vec<u8>) {
        let _ = self.asks.send(Wish::Keep(copied));
    }

    pub fn load(&self, id: u64, from: PathBuf) {
        let _ = self.asks.send(Wish::Load(id, from));
    }

    pub fn give(&self, png: Arc<Vec<u8>>) {
        let _ = self.asks.send(Wish::Give(png));
    }

    pub fn ready(&self) -> impl Iterator<Item = Done> {
        self.ready.try_iter()
    }
}

fn fulfil(wish: Wish) -> Option<Done> {
    match wish {
        Wish::Keep(dib) => {
            let mut id = DefaultHasher::new();
            dib.hash(&mut id);
            let file = as_file(&dib)?;
            drop(dib);
            shot(id.finish(), &file, true).ok().map(Done::Kept)
        }
        Wish::Load(id, from) => {
            // one that only can't be read right now isn't lost
            let png = store::take_bytes(&from).ok()?;
            let shot = png.and_then(|png| shot(id, &png, false).ok());
            Some(shot.map_or(Done::Lost(id), Done::Loaded))
        }
        Wish::Give(png) => {
            let (pixels, wide, high) = read(&png).ok()?;
            Some(Done::Given(png, as_dib(&pixels, wide, high)))
        }
    }
}

fn factory() -> Result<IWICImagingFactory> {
    unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
}

fn open(images: &IWICImagingFactory, file: &[u8]) -> Result<IWICBitmapFrameDecode> {
    unsafe {
        let stream = SHCreateMemStream(Some(file)).ok_or_else(Error::empty)?;
        let how = WICDecodeMetadataCacheOnDemand;
        images.CreateDecoderFromStream(&stream, std::ptr::null(), how)?.GetFrame(0)
    }
}

type Pixels = (Vec<[u8; 4]>, u32, u32);

fn pixels(
    images: &IWICImagingFactory,
    from: &IWICBitmapSource,
    kind: &windows::core::GUID,
) -> Result<Pixels> {
    unsafe {
        let plain = images.CreateFormatConverter()?;
        let (none, custom) = (WICBitmapDitherTypeNone, WICBitmapPaletteTypeCustom);
        plain.Initialize(from, kind, none, None, 0.0, custom)?;
        let (mut w, mut h) = (0, 0);
        plain.GetSize(&mut w, &mut h)?;
        let mut pixels = vec![[0u8; 4]; w as usize * h as usize];
        plain.CopyPixels(std::ptr::null(), w * 4, pixels.as_flattened_mut())?;
        Ok((pixels, w, h))
    }
}

fn read(png: &[u8]) -> Result<Pixels> {
    let images = factory()?;
    pixels(&images, &open(&images, png)?.cast()?, &GUID_WICPixelFormat32bppBGRA)
}

fn shot(id: u64, file: &[u8], packs: bool) -> Result<Shot> {
    let images = factory()?;
    let frame: IWICBitmapSource = open(&images, file)?.cast()?;
    let (mut wide, mut high) = (0, 0);
    unsafe { frame.GetSize(&mut wide, &mut high)? };
    let most = wide.max(high).max(1);
    let fit = |v: u32| (v as u64 * SMALL.min(most) as u64 / most as u64).max(1) as u32;
    let small = unsafe {
        let small = images.CreateBitmapScaler()?;
        small.Initialize(&frame, fit(wide), fit(high), WICBitmapInterpolationModeFant)?;
        pixels(&images, &small.cast()?, &GUID_WICPixelFormat32bppPBGRA)?
    };
    let png = if packs { pack(&images, &frame, wide, high)? } else { file.to_vec() };
    let path = PathBuf::new();
    let small = Picture { path, width: small.1, height: small.2, pixels: small.0 };
    Ok(Shot { id, wide, high, png: Arc::new(png), small: Arc::new(small) })
}

fn pack(
    images: &IWICImagingFactory,
    from: &IWICBitmapSource,
    wide: u32,
    high: u32,
) -> Result<Vec<u8>> {
    unsafe {
        let to = SHCreateMemStream(None).ok_or_else(Error::empty)?;
        let png = images.CreateEncoder(&GUID_ContainerFormatPng, std::ptr::null())?;
        png.Initialize(&to, WICBitmapEncoderNoCache)?;
        let mut frame = None;
        png.CreateNewFrame(&mut frame, std::ptr::null_mut())?;
        let frame = frame.ok_or_else(Error::empty)?;
        frame.Initialize(None)?;
        frame.SetSize(wide, high)?;
        frame.SetPixelFormat(&mut from.GetPixelFormat()?)?;
        frame.WriteSource(from, std::ptr::null())?;
        frame.Commit()?;
        png.Commit()?;
        let mut size = 0;
        to.Seek(0, STREAM_SEEK_END, Some(&mut size))?;
        to.Seek(0, STREAM_SEEK_SET, None)?;
        let mut all = vec![0; size as usize];
        to.Read(all.as_mut_ptr().cast(), all.len() as u32, None).ok()?;
        Ok(all)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_comes_back_as_it_was() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let pixel = |i: u32| [i as u8, (i / 256) as u8, 77, 255];
        let all: Vec<_> = (0..300 * 200).map(pixel).collect();
        let dib = as_dib(&all, 300, 200);
        let Some(Done::Kept(shot)) = fulfil(Wish::Keep(dib.clone())) else { panic!() };
        assert_eq!((shot.wide, shot.high), (300, 200));
        assert_eq!((shot.small.width, shot.small.height), (96, 64));
        assert!(shot.png.starts_with(b"\x89PNG") && shot.png.len() < dib.len() / 2);
        let Some(Done::Given(_, again)) = fulfil(Wish::Give(shot.png.clone())) else { panic!() };
        assert!(again == dib);

        let file = std::env::temp_dir().join("island-test-pinned.locked");
        assert!(store::keep_bytes(&file, &shot.png));
        assert!(!std::fs::read(&file).unwrap().windows(4).any(|w| w == b"\x89PNG"));
        let Some(Done::Loaded(back)) = fulfil(Wish::Load(5, file.clone())) else { panic!() };
        assert!(back.png == shot.png && back.id == 5);
        std::fs::write(&file, "from another PC").unwrap();
        assert!(matches!(fulfil(Wish::Load(5, file.clone())), Some(Done::Lost(5))));
        let _ = std::fs::remove_file(file);
    }
}
