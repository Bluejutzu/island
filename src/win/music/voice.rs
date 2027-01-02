//! Records a voice note from the microphone, on a thread of its own. It only listens
//! from the moment someone starts it until they end it.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use island::music::waves;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::{Error, Result};

/// Samples in a second, which is plenty for a voice.
pub const RATE: u32 = 16_000;
/// It ends by itself after five minutes.
const MOST: usize = RATE as usize * 5 * 60;
const EVERY: Duration = Duration::from_millis(20);

/// Windows turns whatever the microphone gives into this.
const FORMAT: WAVEFORMATEX = WAVEFORMATEX {
    wFormatTag: 1, // whole numbers
    nChannels: 1,
    nSamplesPerSec: RATE,
    nAvgBytesPerSec: RATE * 2,
    nBlockAlign: 2,
    wBitsPerSample: 16,
    cbSize: 0,
};

/// So many samples are one bar.
const BAR: usize = RATE as usize / waves::EACH_SECOND;

/// How loud it was for each bar so far, and when the last one came.
type Levels = Arc<Mutex<(Vec<f32>, Instant)>>;

pub struct Recorder {
    /// When it began, in milliseconds since 1970.
    pub id: u64,
    stop: Arc<AtomicBool>,
    levels: Levels,
    thread: Option<JoinHandle<Result<Vec<i16>>>>,
}

impl Recorder {
    pub fn start(id: u64) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let levels = Arc::new(Mutex::new((Vec::new(), Instant::now())));
        let (ends, hears) = (stop.clone(), levels.clone());
        let thread = thread::spawn(move || record(&ends, &hears));
        Self { id, stop, levels, thread: Some(thread) }
    }

    /// The last bars, no more than this many, and how far the next one is, from 0 to 1.
    pub fn heard(&self, most: usize) -> (Vec<f32>, f32) {
        let Ok(l) = self.levels.lock() else { return Default::default() };
        let on = l.1.elapsed().as_secs_f32() * waves::EACH_SECOND as f32;
        (l.0[l.0.len().saturating_sub(most)..].to_vec(), on.min(1.0))
    }

    /// It's full, or the microphone is gone.
    pub fn is_over(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    pub fn end(mut self) -> Result<Vec<i16>> {
        self.stop.store(true, Relaxed);
        let heard = self.thread.take().and_then(|t| t.join().ok());
        heard.unwrap_or_else(|| Err(Error::empty()))
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
    }
}

fn record(stop: &AtomicBool, levels: &Mutex<(Vec<f32>, Instant)>) -> Result<Vec<i16>> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let microphone = devices.GetDefaultAudioEndpoint(eCapture, eMultimedia)?;
        let client: IAudioClient = microphone.Activate(CLSCTX_ALL, None)?;
        let how = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
        let second = 10_000_000;
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, how, second, 0, &FORMAT, None)?;
        let sound: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let mut all = Vec::new();
        loop {
            let last = stop.load(Relaxed) || all.len() >= MOST;
            match fetch(&sound, &mut all) {
                Err(e) if all.is_empty() => return Err(e),
                // what's there is kept if someone pulls out the microphone
                Err(_) => break,
                Ok(()) if last => break,
                Ok(()) => {
                    if let Ok(mut l) = levels.lock() {
                        while let Some(bar) = all.get(l.0.len() * BAR..(l.0.len() + 1) * BAR) {
                            l.0.push(waves::level(bar));
                            l.1 = Instant::now();
                        }
                    }
                    thread::sleep(EVERY);
                }
            }
        }
        let _ = client.Stop();
        all.truncate(MOST);
        Ok(all)
    }
}

/// Everything that was heard since the last time.
fn fetch(sound: &IAudioCaptureClient, all: &mut Vec<i16>) -> Result<()> {
    unsafe {
        while sound.GetNextPacketSize()? > 0 {
            let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
            sound.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
            let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null();
            let at = |i| (data as *const i16).add(i).read_unaligned();
            all.extend((0..frames as usize).map(|i| if silent { 0 } else { at(i) }));
            sound.ReleaseBuffer(frames)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Listens for a second and keeps none of it:
    /// cargo test --profile checks --bin island hears_a_second -- --ignored --nocapture
    #[test]
    #[ignore = "uses the microphone"]
    fn hears_a_second() {
        let r = Recorder::start(1);
        thread::sleep(Duration::from_secs(1));
        let (bars, on) = r.heard(80);
        match r.end() {
            Ok(all) => {
                println!("{} samples, {} bars", all.len(), bars.len());
                assert!((5..=10).contains(&bars.len()) && (0.0..=1.0).contains(&on));
                assert!((RATE as usize / 2..RATE as usize * 2).contains(&all.len()));
            }
            Err(e) => println!("nothing to record with: {e}"),
        }
    }
}
