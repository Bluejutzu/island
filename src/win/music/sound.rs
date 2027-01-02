//! The volume of whatever plays the sound right now, and the timer's bell.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use island::music::outputs::{Kind, Output};
use island::music::sounds;
use island::setup::settings::Rings;
use windows::Win32::Foundation::{HWND, LPARAM, PROPERTYKEY, S_OK, WPARAM};
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{
    GUID, HRESULT, HSTRING, IUnknown, Interface, PCWSTR, Result, implement, interface,
};

use crate::win::draw::window::{SPEAKER_MESSAGE, VOLUME_MESSAGE};
use crate::win::pc::others;

/// What an output is called, and what it belongs to.
const NAME: PROPERTYKEY =
    PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 2 };
const BY: PROPERTYKEY =
    PROPERTYKEY { fmtid: GUID::from_u128(0x026e516e_b814_414b_83cd_856d6fef4822), pid: 2 };

const POLICY: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// What Windows' own list of outputs uses to switch. Nobody wrote down how it works, so only
/// the last one is right, and the others keep it in its place.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn mix_format(&self) -> HRESULT;
    fn device_format(&self) -> HRESULT;
    fn reset_format(&self) -> HRESULT;
    fn set_format(&self) -> HRESULT;
    fn period(&self) -> HRESULT;
    fn set_period(&self) -> HRESULT;
    fn share_mode(&self) -> HRESULT;
    fn set_share_mode(&self) -> HRESULT;
    fn value(&self) -> HRESULT;
    fn set_value(&self) -> HRESULT;
    fn use_output(&self, id: PCWSTR, role: ERole) -> HRESULT;
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Volume {
    /// Whole percent, as Windows shows it.
    pub percent: u8,
    pub muted: bool,
}

impl Volume {
    /// From 0 to 1, as it sounds.
    pub fn part(self) -> f32 {
        if self.muted { 0.0 } else { self.percent as f32 / 100.0 }
    }

    pub fn words(self) -> String {
        if self.muted { "Off".into() } else { self.percent.to_string() }
    }
}

/// A program that makes sound, with a volume of its own. Some do it in more than
/// one place at once.
pub struct Voice {
    pub path: String,
    pub name: String,
    pub active: bool,
    /// Whose sound it is, the one that can be heard if there are more.
    pub process: u32,
    places: Vec<ISimpleAudioVolume>,
}

impl Voice {
    pub fn volume(&self) -> Option<Volume> {
        let v = self.places.first()?;
        unsafe {
            let level = v.GetMasterVolume().ok()?;
            let muted = v.GetMute().ok()?.as_bool();
            Some(Volume { percent: (level * 100.0).round() as u8, muted })
        }
    }

    /// `level` runs from 0 to 1. Setting it also ends a mute.
    pub fn set(&self, level: f32) {
        for v in &self.places {
            let _ = unsafe { v.SetMasterVolume(level.clamp(0.0, 1.0), std::ptr::null()) };
        }
        self.mute(false);
    }

    pub fn change(&self, by: f32) {
        if let Some(v) = self.places.first()
            && let Ok(level) = unsafe { v.GetMasterVolume() }
        {
            self.set(level + by);
        }
    }

    pub fn mute(&self, on: bool) {
        for v in &self.places {
            let _ = unsafe { v.SetMute(on, std::ptr::null()) };
        }
    }
}

/// Windows calls this from threads of its own, so it only passes a message on.
#[implement(IAudioEndpointVolumeCallback, IMMNotificationClient)]
struct Ear(isize);

impl Ear {
    fn tell(&self, message: u32) -> Result<()> {
        let window = HWND(self.0 as *mut _);
        unsafe { PostMessageW(Some(window), message, WPARAM(0), LPARAM(0)) }
    }
}

impl IAudioEndpointVolumeCallback_Impl for Ear_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        self.tell(VOLUME_MESSAGE)
    }
}

impl IMMNotificationClient_Impl for Ear_Impl {
    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        let ours = flow == eRender && role == eMultimedia || flow == eCapture;
        if ours { self.tell(SPEAKER_MESSAGE) } else { Ok(()) }
    }
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.tell(SPEAKER_MESSAGE)
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        self.tell(SPEAKER_MESSAGE)
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        self.tell(SPEAKER_MESSAGE)
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

fn is_off(m: &IAudioEndpointVolume) -> bool {
    unsafe { m.GetMute() }.is_ok_and(|m| m.as_bool())
}

pub struct Sound {
    devices: IMMDeviceEnumerator,
    ear: IMMNotificationClient,
    volume_ear: IAudioEndpointVolumeCallback,
    speaker: Option<IAudioEndpointVolume>,
    /// All of them, as a program can use another one than Windows does.
    microphones: Vec<IAudioEndpointVolume>,
    /// Which were off already when the others were switched off.
    were_off: Vec<bool>,
    /// What sound can come out of.
    pub outputs: Vec<Output>,
    /// The programs that make sound, as of the last time someone asked.
    pub voices: Vec<Voice>,
}

impl Sound {
    /// The window gets a `VOLUME_MESSAGE` when the volume changed, and a
    /// `SPEAKER_MESSAGE` when the sound moved to another device.
    pub fn new(window: HWND) -> Result<Self> {
        let window = window.0 as isize;
        let devices: IMMDeviceEnumerator =
            unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? };
        let ear: IMMNotificationClient = Ear(window).into();
        unsafe { devices.RegisterEndpointNotificationCallback(&ear)? };
        let mut sound = Self {
            devices,
            ear,
            volume_ear: Ear(window).into(),
            speaker: None,
            microphones: Vec::new(),
            were_off: Vec::new(),
            outputs: Vec::new(),
            voices: Vec::new(),
        };
        sound.find_devices();
        Ok(sound)
    }

    pub fn find_devices(&mut self) {
        self.let_go();
        let open = |device: IMMDevice| -> Result<IAudioEndpointVolume> {
            unsafe {
                let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
                volume.RegisterControlChangeNotify(&self.volume_ear)?;
                Ok(volume)
            }
        };
        unsafe {
            let speaker = self.devices.GetDefaultAudioEndpoint(eRender, eMultimedia);
            self.speaker = speaker.and_then(open).ok();
            if let Ok(all) = self.devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) {
                let count = all.GetCount().unwrap_or(0);
                self.microphones = (0..count).flat_map(|i| all.Item(i).and_then(open)).collect();
            }
        }
        self.were_off.clear();
        self.outputs = self.find_outputs().unwrap_or_default();
    }

    fn find_outputs(&self) -> Result<Vec<Output>> {
        unsafe {
            let id = |d: &IMMDevice| {
                let id = d.GetId()?;
                let words = id.to_string().unwrap_or_default();
                CoTaskMemFree(Some(id.0.cast()));
                Result::Ok(words)
            };
            let now = self.devices.GetDefaultAudioEndpoint(eRender, eMultimedia);
            let now = now.and_then(|d| id(&d)).unwrap_or_default();
            let all = self.devices.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
            let one = |i| -> Result<Output> {
                let device = all.Item(i)?;
                let facts = device.OpenPropertyStore(STGM_READ)?;
                let words = |key| facts.GetValue(key).map(|v| v.to_string()).unwrap_or_default();
                let kind = facts.GetValue(&PKEY_AudioEndpoint_FormFactor)?;
                let kind = Kind::of(u32::try_from(&kind).unwrap_or(1));
                let id = id(&device)?;
                Ok(Output { now: id == now, id, name: words(&NAME), by: words(&BY), kind })
            };
            Ok((0..all.GetCount()?).filter_map(|i| one(i).ok()).collect())
        }
    }

    /// Sound comes out of this one from now on, calls as well.
    pub fn play_on(&self, id: &str) -> Result<()> {
        let id = HSTRING::from(id);
        unsafe {
            let policy: IPolicyConfig = CoCreateInstance(&POLICY, None, CLSCTX_ALL)?;
            for role in [eConsole, eMultimedia, eCommunications] {
                policy.use_output(PCWSTR(id.as_ptr()), role).ok()?;
            }
        }
        Ok(())
    }

    fn let_go(&mut self) {
        for s in self.speaker.take().into_iter().chain(self.microphones.drain(..)) {
            let _ = unsafe { s.UnregisterControlChangeNotify(&self.volume_ear) };
        }
    }

    /// `None` without anything to play sound on.
    pub fn volume(&self) -> Option<Volume> {
        let s = self.speaker.as_ref()?;
        unsafe {
            let level = s.GetMasterVolumeLevelScalar().ok()?;
            let muted = s.GetMute().ok()?.as_bool();
            Some(Volume { percent: (level * 100.0).round() as u8, muted })
        }
    }

    pub fn mute(&self, on: bool) {
        if let Some(s) = &self.speaker {
            let _ = unsafe { s.SetMute(on, std::ptr::null()) };
        }
    }

    /// Looks for the programs that make sound. Those that were there stay in their
    /// place, unless it's a `fresh` start: then the ones to be heard come first.
    pub fn find_voices(&mut self, fresh: bool) {
        let mut found = self.sessions(std::process::id()).unwrap_or_default();
        found.sort_by_key(|v| (!v.active, v.name.to_lowercase()));
        if !fresh {
            let was = |v: &Voice| self.voices.iter().position(|o| o.path == v.path);
            found.sort_by_key(|v| was(v).unwrap_or(usize::MAX));
        }
        self.voices = found;
    }

    /// Those of every process but `except`.
    fn sessions(&self, except: u32) -> Result<Vec<Voice>> {
        let mut list: Vec<Voice> = Vec::new();
        unsafe {
            let device = self.devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
            let all = manager.GetSessionEnumerator()?;
            for i in 0..all.GetCount()? {
                let Ok(control) = all.GetSession(i) else { continue };
                let Ok(session) = control.cast::<IAudioSessionControl2>() else { continue };
                let state = control.GetState().unwrap_or(AudioSessionStateExpired);
                let process = session.GetProcessId().unwrap_or(0);
                if state == AudioSessionStateExpired
                    || session.IsSystemSoundsSession() == S_OK
                    || process == 0
                    || process == except
                {
                    continue;
                }
                let (Some(path), Ok(volume)) =
                    (others::file_of(process), control.cast::<ISimpleAudioVolume>())
                else {
                    continue;
                };
                let (path, active) =
                    (path.to_string_lossy().into_owned(), state == AudioSessionStateActive);
                let at = list.iter().position(|v| v.path.eq_ignore_ascii_case(&path));
                match at.map(|at| &mut list[at]) {
                    // the one that can be heard goes first
                    Some(v) if active && !v.active => {
                        (v.active, v.process) = (true, process);
                        v.places.insert(0, volume);
                    }
                    Some(v) => v.places.push(volume),
                    None => {
                        // asked once for each program, as long as it's around
                        let known = self.voices.iter().find(|v| v.path == path);
                        let name = known.map_or_else(|| others::name_of(&path), |v| v.name.clone());
                        list.push(Voice { path, name, active, process, places: vec![volume] });
                    }
                }
            }
        }
        Ok(list)
    }

    /// Whether nobody can hear you, or `None` without a microphone.
    pub fn microphone_muted(&self) -> Option<bool> {
        (!self.microphones.is_empty()).then(|| self.microphones.iter().all(is_off))
    }

    pub fn mute_microphone(&mut self, on: bool) {
        if on {
            self.were_off = self.microphones.iter().map(is_off).collect();
        }
        for (i, m) in self.microphones.iter().enumerate() {
            // someone else switched that one off, and may want it so
            if on || self.were_off.get(i) != Some(&true) {
                let _ = unsafe { m.SetMute(on, std::ptr::null()) };
            }
        }
        if !on {
            self.were_off.clear();
        }
    }

    /// `level` runs from 0 to 1. Setting it also ends a mute.
    pub fn set(&self, level: f32) {
        let Some(s) = &self.speaker else { return };
        unsafe {
            let _ = s.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null());
            if s.GetMute().is_ok_and(|m| m.as_bool()) {
                let _ = s.SetMute(false, std::ptr::null());
            }
        }
    }

    pub fn change(&self, by: f32) {
        if let Some(s) = &self.speaker
            && let Ok(level) = unsafe { s.GetMasterVolumeLevelScalar() }
        {
            self.set(level + by);
        }
    }
}

impl Drop for Sound {
    fn drop(&mut self) {
        self.let_go();
        let _ = unsafe { self.devices.UnregisterEndpointNotificationCallback(&self.ear) };
    }
}

/// What plays right now, which has to stay where it is until that's over.
static PLAYS: Mutex<Vec<u8>> = Mutex::new(Vec::new());
/// Whether that's a voice note.
static SPEAKS: AtomicBool = AtomicBool::new(false);

/// The first of Windows' own sounds that's there, as loud as someone likes.
fn play(names: &[&str], loud: f32, every: Option<f32>) {
    quiet();
    if loud <= 0.0 {
        return;
    }
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let read = |name: &&str| std::fs::read(format!(r"{windows}\Media\{name}")).ok();
    let found = names.iter().filter_map(read).find_map(|wav| sounds::render(&wav, loud, every));
    if let Some(sound) = found {
        begin(sound);
    }
}

fn begin(sound: Vec<u8>) {
    if let Ok(mut plays) = PLAYS.lock() {
        *plays = sound;
        let at = PCWSTR(plays.as_ptr().cast());
        let _ = unsafe { PlaySoundW(at, None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
    }
}

/// Plays a voice note, until `quiet` or another sound.
pub fn speak(wav: Vec<u8>) {
    quiet();
    begin(wav);
    SPEAKS.store(true, Relaxed);
}

pub fn speaks() -> bool {
    SPEAKS.load(Relaxed)
}

const CHIMES: [&str; 4] =
    ["Windows Notify Calendar.wav", "Windows Notify.wav", "chimes.wav", "ding.wav"];

/// A timer ended. It goes on until `quiet`, or for as long as it's supposed to.
pub fn ring(how: Rings, loud: f32) {
    match how {
        Rings::Alarm => play(&["Alarm01.wav", CHIMES[0], CHIMES[1]], loud, Some(0.0)),
        Rings::Chimes => play(&CHIMES, loud, Some(sounds::APART)),
        Rings::Chime => play(&CHIMES, loud, None),
        Rings::Silent => quiet(),
    }
}

/// Once and short, for something that goes on by itself.
pub fn chime(loud: f32) {
    play(&CHIMES, loud, None);
}

pub fn quiet() {
    let _ = unsafe { PlaySoundW(None, None, SND_FLAGS(0)) };
    // nobody needs what was said in memory any longer
    if SPEAKS.swap(false, Relaxed)
        && let Ok(mut plays) = PLAYS.lock()
    {
        *plays = Vec::new();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use island::pc::apps;
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

    /// Switches to the one that's in use already, so nobody notices.
    #[test]
    fn finds_outputs_and_switches() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let sound = Sound::new(HWND::default()).unwrap();
        let Some(now) = sound.outputs.iter().find(|o| o.now) else { return };
        assert!(!now.name.is_empty() && !now.id.is_empty(), "{now:?}");
        sound.play_on(&now.id).unwrap();
        assert!(sound.find_outputs().unwrap().iter().any(|o| o.now && o.id == now.id));
        assert!(sound.play_on("nothing").is_err());
    }

    /// Makes a sound of its own, quieter than a whisper, and finds it.
    #[test]
    fn finds_and_changes_a_program() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let mut sound = Sound::new(HWND::default()).unwrap();
            // a machine without sound has nothing to try it on
            let Ok(device) = sound.devices.GetDefaultAudioEndpoint(eRender, eMultimedia) else {
                return;
            };
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).unwrap();
            let format = client.GetMixFormat().unwrap();
            let second = 10_000_000;
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, second, 0, format, None).unwrap();
            let _out: IAudioRenderClient = client.GetService().unwrap();
            client.Start().unwrap();
            assert!(sound.sessions(std::process::id()).unwrap().iter().all(|v| {
                let ours = std::env::current_exe().unwrap();
                !v.path.eq_ignore_ascii_case(&ours.to_string_lossy())
            }));
            sound.voices = sound.sessions(0).unwrap();
            let exe = std::env::current_exe().unwrap();
            let file = exe.file_name().unwrap().to_string_lossy().into_owned();
            let v = sound.voices.iter().find(|v| apps::plays(&file, &v.path)).unwrap();
            v.set(0.4);
            assert_eq!(v.volume(), Some(Volume { percent: 40, muted: false }));
            v.change(0.05);
            v.mute(true);
            assert_eq!(v.volume(), Some(Volume { percent: 45, muted: true }));
            v.set(1.0);
            assert_eq!(v.volume(), Some(Volume { percent: 100, muted: false }));
            client.Stop().unwrap();
        }
    }
}
