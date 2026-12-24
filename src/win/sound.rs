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
        if flow == eRender && role == eMultimedia { self.tell(SPEAKER_MESSAGE) } else { Ok(()) }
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
        let mut sound = Self { devices, ear, volume_ear: Ear(window).into(), speaker: None };
        sound.find_speaker();
        Ok(sound)
    }

    pub fn find_speaker(&mut self) {
        self.let_go();
        self.speaker = (|| unsafe {
            let device = self.devices.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
            let speaker: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
            speaker.RegisterControlChangeNotify(&self.volume_ear)?;
            Result::Ok(speaker)
        })()
        .ok();
    }

    fn let_go(&mut self) {
        if let Some(s) = self.speaker.take() {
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
