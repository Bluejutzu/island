//! Reads the text in a picture with what Windows has for that, on this PC.

use island::desk::reading::{larger, tidy, times};
use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::core::Result;

use crate::win::music::media::wait;

#[derive(Clone, Debug, PartialEq)]
pub enum Read {
    Words(String),
    Nothing,
    /// Windows can't read any of the languages it has.
    NoLanguage,
}

pub fn read(pixels: &[u32], wide: usize) -> Result<Read> {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let Ok(engine) = OcrEngine::TryCreateFromUserProfileLanguages() else {
        return Ok(Read::NoLanguage);
    };
    let high = pixels.len() / wide.max(1);
    let times = times(wide, high, OcrEngine::MaxImageDimension()? as usize);
    if times == 0 || high == 0 {
        return Ok(Read::Nothing);
    }
    let (pixels, wide, high) = larger(pixels, wide, times);
    let bytes: Vec<u8> = pixels.iter().flat_map(|p| p.to_le_bytes()).collect();
    let writer = DataWriter::new()?;
    writer.WriteBytes(&bytes)?;
    let (pixels, format) = (writer.DetachBuffer()?, BitmapPixelFormat::Bgra8);
    let picture = SoftwareBitmap::CreateCopyFromBuffer(&pixels, format, wide as i32, high as i32)?;
    let found = wait(engine.RecognizeAsync(&picture)?)?;
    let lines: Result<Vec<_>> =
        found.Lines()?.into_iter().map(|l| Ok(l.Text()?.to_string_lossy())).collect();
    let words = tidy(&lines?);
    Ok(if words.is_empty() { Read::Nothing } else { Read::Words(words) })
}
