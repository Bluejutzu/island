//! Hears what the PC itself plays, for the bars next to a song. Never the
//! microphone, and nothing of it is kept: only how strong each pitch is. If Windows
//! can, it's only the app with the song, so a call doesn't make them move.

use std::mem::ManuallyDrop;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use island::music::spectrum::{Pitches, QUIET, Splitter};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VT_BLOB;
use windows::core::{Error, HRESULT, Interface, Ref, Result, implement};

/// How often new sound is fetched.
const EVERY: Duration = Duration::from_millis(15);
/// Nothing arrives while nothing plays.
const SILENT_AFTER: Duration = Duration::from_millis(80);
const TRY_AGAIN: Duration = Duration::from_secs(1);
/// If one app can't be heard alone this often, and never could, Windows is too old.
const TRIES: u32 = 3;

/// Whose sound to listen to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Whom {
    Everyone,
    /// The app that plays isn't found, and nobody else counts.
    Nobody,
    /// This process, with those it started.
    One(u32),
}

impl Whom {
    fn number(self) -> u32 {
        match self {
            Self::Everyone => 0,
            Self::Nobody => u32::MAX,
            Self::One(process) => process,
        }
    }

    fn of(number: u32) -> Self {
        match number {
            0 => Self::Everyone,
            u32::MAX => Self::Nobody,
            process => Self::One(process),
        }
    }
}

/// Whether Windows can tell apps apart, which only trying says.
#[derive(Default)]
struct Apart {
    worked: bool,
    failed: u32,
}

impl Apart {
    /// Keeps how it went, and says whether to give up on it.
    fn give_up(&mut self, worked: bool) -> bool {
        self.worked |= worked;
        self.failed += !worked as u32;
        !worked && !self.worked && self.failed >= TRIES
    }

    fn never(&self) -> bool {
        !self.worked && self.failed >= TRIES
    }
}

struct Shared {
    on: AtomicBool,
    /// Counts up when the sound moves to another device.
    device: AtomicU32,
    /// The number of whom to listen to.
    whom: AtomicU32,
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
            whom: AtomicU32::new(Whom::Everyone.number()),
            pitches: Mutex::new(QUIET),
        });
        let s = shared.clone();
        let thread = thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let mut apart = Apart::default();
            loop {
                if !s.on.load(Relaxed) {
                    thread::park();
                    continue;
                }
                // without a device, or when it's just gone
                if listen(&s, &mut apart).is_err() {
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

    pub fn listen_to(&self, whom: Whom) {
        self.shared.whom.store(whom.number(), Relaxed);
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

/// What Windows hands over is always asked for like this.
const ONE: WAVEFORMATEX = WAVEFORMATEX {
    wFormatTag: 3, // floating point
    nChannels: 2,
    nSamplesPerSec: 48_000,
    nAvgBytesPerSec: 48_000 * 8,
    nBlockAlign: 8,
    wBitsPerSample: 32,
    cbSize: 0,
};

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Ready(Sender<()>);

impl IActivateAudioInterfaceCompletionHandler_Impl for Ready_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

/// The sound of one process and those it started. Windows knows how since version
/// 2004 of Windows 10.
fn only(process: u32) -> Result<IAudioClient> {
    let how = Box::new(AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: process,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    });
    let blob = BLOB { cbSize: size_of_val(&*how) as u32, pBlobData: (&raw const *how) as *mut u8 };
    // it points to `how`, which isn't its own to free
    let what = Box::new(ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                Anonymous: PROPVARIANT_0_0_0 { blob },
                ..Default::default()
            }),
        },
    }));
    let (tell, ready) = channel();
    let ready_too: IActivateAudioInterfaceCompletionHandler = Ready(tell).into();
    unsafe {
        let place = VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK;
        let id = &IAudioClient::IID;
        let on = ActivateAudioInterfaceAsync(place, id, Some(&**what), &ready_too)?;
        if ready.recv_timeout(TRY_AGAIN).is_err() {
            // Windows may still be reading them
            Box::leak(what);
            Box::leak(how);
            return Err(Error::empty());
        }
        let (mut worked, mut client) = (HRESULT(0), None);
        on.GetActivateResult(&mut worked, &mut client)?;
        worked.ok()?;
        let client: IAudioClient = client.ok_or_else(Error::empty)?.cast()?;
        let tenth = 1_000_000;
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK,
            2 * tenth,
            0,
            &ONE,
            None,
        )?;
        Ok(client)
    }
}

/// Everything the PC plays, with how many channels at what rate.
fn all() -> Result<(IAudioClient, usize, u32)> {
    unsafe {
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
        Ok((client, nChannels as usize, rate))
    }
}

/// Until it's told to stop, or the sound moves to another device or process.
fn listen(s: &Shared, apart: &mut Apart) -> Result<()> {
    unsafe {
        let device = s.device.load(Relaxed);
        let whom = s.whom.load(Relaxed);
        let same = || s.device.load(Relaxed) == device && s.whom.load(Relaxed) == whom;
        let (client, channels, rate) = match Whom::of(whom) {
            Whom::Nobody => {
                s.tell(QUIET);
                while s.on.load(Relaxed) && same() {
                    thread::sleep(SILENT_AFTER);
                }
                return Ok(());
            }
            // older versions of Windows can't tell apps apart, so there it's everything
            Whom::One(process) if !apart.never() => {
                let one = only(process);
                if apart.give_up(one.is_ok()) {
                    all()?
                } else {
                    (one?, ONE.nChannels as usize, ONE.nSamplesPerSec)
                }
            }
            _ => all()?,
        };
        let sound: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let mut splitter = Splitter::new(rate);
        let mut last = Instant::now();
        while s.on.load(Relaxed) && same() {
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

    #[test]
    fn hears_everyone_only_if_windows_is_too_old() {
        for whom in [Whom::Everyone, Whom::Nobody, Whom::One(4321)] {
            assert_eq!(Whom::of(whom.number()), whom);
        }
        let mut old = Apart::default();
        assert_eq!([(); 3].map(|_| old.give_up(false)), [false, false, true]);
        assert!(old.never());
        // once it worked, a hiccup is only a hiccup
        let mut new = Apart::default();
        assert!(!new.give_up(false) && !new.give_up(true));
        assert!([(); 9].iter().all(|_| !new.give_up(false)) && !new.never());
    }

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
