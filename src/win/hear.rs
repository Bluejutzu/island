//! Hears what the PC itself plays, for the bars next to a song. Never the
//! microphone, and nothing of it is kept: only how strong each pitch is.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use island::spectrum::{Pitches, QUIET, Splitter};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::{Error, Result};

/// How often new sound is fetched.
const EVERY: Duration = Duration::from_millis(15);
/// Nothing arrives while nothing plays.
const SILENT_AFTER: Duration = Duration::from_millis(80);
const TRY_AGAIN: Duration = Duration::from_secs(1);

struct Shared {
    on: AtomicBool,
    /// Counts up when the sound moves to another device.
    device: AtomicU32,
    pitches: Mutex<Pitches>,
}

pub struct Hearing {
    shared: Arc<Shared>,
    thread: JoinHandle<()>,
}

impl Hearing {
    /// Sleeps until it's told to listen.
    pub fn new() -> Self {
        let shared = Arc::new(Shared {
            on: AtomicBool::new(false),
            device: AtomicU32::new(0),
            pitches: Mutex::new(QUIET),
        });
        let s = shared.clone();
        let thread = thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            loop {
                if !s.on.load(Relaxed) {
                    thread::park();
                    continue;
                }
                // without a device, or when it's just gone
                if listen(&s).is_err() {
                    s.tell(QUIET);
                    thread::park_timeout(TRY_AGAIN);
                }
            }
        });
        Self { shared, thread }
    }

    pub fn listen(&self, on: bool) {
        if self.shared.on.swap(on, Relaxed) != on && on {
            self.thread.thread().unpark();
        }
    }

    pub fn device_changed(&self) {
        self.shared.device.fetch_add(1, Relaxed);
    }

    pub fn pitches(&self) -> Pitches {
        self.shared.pitches.lock().map_or(QUIET, |p| *p)
    }
}

impl Shared {
    fn tell(&self, now: Pitches) {
        if let Ok(mut p) = self.pitches.lock() {
            *p = now;
        }
    }
}

/// Until it's told to stop, or the sound moves to another device.
fn listen(s: &Shared) -> Result<()> {
    unsafe {
        let device = s.device.load(Relaxed);
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let speaker = devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let client: IAudioClient = speaker.Activate(CLSCTX_ALL, None)?;
        let format = client.GetMixFormat()?;
        let WAVEFORMATEX { nChannels, nSamplesPerSec: rate, wBitsPerSample, .. } = *format;
        let tenth = 1_000_000;
        let ready = client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            2 * tenth,
            0,
            format,
            None,
        );
        CoTaskMemFree(Some(format as *const _));
        ready?;
        // Windows always mixes in this one
        if wBitsPerSample != 32 || nChannels == 0 {
            return Err(Error::empty());
        }
        let channels = nChannels as usize;
        let sound: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let mut splitter = Splitter::new(rate);
        let mut last = Instant::now();
        while s.on.load(Relaxed) && s.device.load(Relaxed) == device {
            let mut news = false;
            while sound.GetNextPacketSize()? > 0 {
                let (mut data, mut frames, mut flags) = (std::ptr::null_mut(), 0, 0);
                sound.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
                let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null();
                for i in 0..frames as usize {
                    let at = |c: usize| (data as *const f32).add(i * channels + c).read_unaligned();
                    let sum = if silent { 0.0 } else { (0..channels).map(at).sum::<f32>() };
                    splitter.push(sum / channels.min(2) as f32);
                }
                sound.ReleaseBuffer(frames)?;
                news = true;
            }
            if news {
                last = Instant::now();
                s.tell(splitter.pitches());
            } else if last.elapsed() > SILENT_AFTER {
                s.tell(QUIET);
            }
            thread::sleep(EVERY);
        }
        let _ = client.Stop();
        s.tell(QUIET);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays a low and a high tone and listens to them. Needs something to play
    /// sound on: cargo test hears_tones -- --ignored --nocapture
    #[test]
    #[ignore]
    fn hears_tones() {
        let play = |hertz: f32| {
            let samples = (0..48_000).map(|i| {
                let v = (i as f32 / 48_000.0 * hertz * std::f32::consts::TAU).sin();
                (v * 12_000.0) as i16
            });
            let data: Vec<u8> = samples.flat_map(i16::to_le_bytes).collect();
            let mut file = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
            file[4..8].copy_from_slice(&(36 + data.len() as u32).to_le_bytes());
            file.extend(48_000u32.to_le_bytes());
            file.extend(96_000u32.to_le_bytes());
            file.extend([2, 0, 16, 0]);
            file.extend(b"data");
            file.extend((data.len() as u32).to_le_bytes());
            file.extend(data);
            let to = std::env::temp_dir().join(format!("tone-{hertz}.wav"));
            std::fs::write(&to, file).unwrap();
            let to = windows::core::HSTRING::from(to.as_os_str());
            unsafe { PlaySoundW(&to, None, SND_FILENAME | SND_ASYNC | SND_NODEFAULT) }
        };
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            if devices.GetDefaultAudioEndpoint(eRender, eMultimedia).is_err() {
                println!("there's nothing to play sound on, so this checked nothing");
                return;
            }
        }
        let hearing = Hearing::new();
        hearing.listen(true);
        thread::sleep(Duration::from_millis(300));
        let strongest = |hertz: f32| {
            assert!(play(hertz).as_bool());
            thread::sleep(Duration::from_millis(600));
            let p = hearing.pitches();
            println!("{hertz} Hz: {:?}", p.map(|v| v.round()));
            thread::sleep(Duration::from_millis(700));
            (0..p.len()).max_by(|a, b| p[*a].total_cmp(&p[*b])).unwrap()
        };
        let (low, high) = (strongest(80.0), strongest(5000.0));
        assert!(low < 3 && high > 10, "{low} {high}");
        hearing.listen(false);
        thread::sleep(Duration::from_millis(100));
        assert_eq!(hearing.pitches(), QUIET);
    }
}
