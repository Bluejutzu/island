//! The volume of whatever plays the sound right now, and the timer's bell.

use windows::Win32::Foundation::{HWND, LPARAM, PROPERTYKEY, WPARAM};
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{HSTRING, PCWSTR, Result, implement, w};

use super::window::{SPEAKER_MESSAGE, VOLUME_MESSAGE};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Volume {
    /// Whole percent, as Windows shows it.
    pub percent: u8,
    pub muted: bool,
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
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}

pub struct Sound {
    devices: IMMDeviceEnumerator,
    ear: IMMNotificationClient,
    volume_ear: IAudioEndpointVolumeCallback,
    speaker: Option<IAudioEndpointVolume>,
    meter: Option<IAudioMeterInformation>,
    /// The usual one and the one for calls, which can be the same.
    microphones: Vec<IAudioEndpointVolume>,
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
            meter: None,
            microphones: Vec::new(),
        };
        sound.find_devices();
        Ok(sound)
    }

    pub fn find_devices(&mut self) {
        self.let_go();
        let open = |flow, role| -> Result<(IMMDevice, IAudioEndpointVolume)> {
            unsafe {
                let device = self.devices.GetDefaultAudioEndpoint(flow, role)?;
                let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
                volume.RegisterControlChangeNotify(&self.volume_ear)?;
                Ok((device, volume))
            }
        };
        let speaker = open(eRender, eMultimedia).ok();
        self.meter =
            speaker.as_ref().and_then(|(d, _)| unsafe { d.Activate(CLSCTX_ALL, None) }.ok());
        self.microphones = [eConsole, eCommunications]
            .iter()
            .flat_map(|r| open(eCapture, *r))
            .map(|m| m.1)
            .collect();
        self.speaker = speaker.map(|(_, s)| s);
    }

    fn let_go(&mut self) {
        self.meter = None;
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

    /// How loud it is right now, from 0 to 1, whatever the volume.
    pub fn peak(&self) -> f32 {
        self.meter.as_ref().and_then(|m| unsafe { m.GetPeakValue() }.ok()).unwrap_or(0.0)
    }

    pub fn mute(&self, on: bool) {
        if let Some(s) = &self.speaker {
            let _ = unsafe { s.SetMute(on, std::ptr::null()) };
        }
    }

    /// Whether nobody can hear you, or `None` without a microphone.
    pub fn microphone_muted(&self) -> Option<bool> {
        let muted = |m: &IAudioEndpointVolume| unsafe { m.GetMute() }.is_ok_and(|m| m.as_bool());
        (!self.microphones.is_empty()).then(|| self.microphones.iter().all(muted))
    }

    pub fn mute_microphone(&self, on: bool) {
        for m in &self.microphones {
            let _ = unsafe { m.SetMute(on, std::ptr::null()) };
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

/// Windows' own alarm, over and over until `quiet`.
pub fn ring() {
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let bell = HSTRING::from(format!(r"{windows}\Media\Alarm01.wav"));
    unsafe {
        if !PlaySoundW(&bell, None, SND_FILENAME | SND_ASYNC | SND_LOOP | SND_NODEFAULT).as_bool() {
            let _ = PlaySoundW(w!("SystemExclamation"), None, SND_ALIAS | SND_ASYNC);
        }
    }
}

pub fn quiet() {
    let _ = unsafe { PlaySoundW(None, None, SND_FLAGS(0)) };
}
