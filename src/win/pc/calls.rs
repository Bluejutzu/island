//! Asks Windows every second which programs have the microphone open and which make sound,
//! and mutes one of them.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::Duration;

use island::pc::calls::{Heard, Mic, Switched};
use windows::Win32::Foundation::S_OK;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
};
use windows::core::{HSTRING, Interface, Result};

use super::discord::{Discord, is_discord};
use super::others;

/// Until Discord shows that it was pressed.
const PRESSED: Duration = Duration::from_millis(150);

pub struct Listeners {
    news: Receiver<Vec<Heard>>,
    /// Which program to mute, or not any more.
    orders: Sender<(String, bool)>,
    wanted: Arc<AtomicBool>,
    pub heard: Vec<Heard>,
}

impl Listeners {
    pub fn new() -> Self {
        let (tell, news) = channel();
        let wanted = Arc::new(AtomicBool::new(false));
        let wants = wanted.clone();
        let (orders, ordered) = channel();
        std::thread::spawn(move || watch(&tell, &ordered, &wants));
        Self { news, orders, wanted, heard: Vec::new() }
    }

    /// In the program itself if it lets others do that, or else the microphones it uses.
    pub fn mute(&mut self, path: &str, on: bool) {
        // what's known is from before that
        if let Some(h) = self.heard.iter_mut().find(|h| h.path.eq_ignore_ascii_case(path)) {
            match &mut h.says {
                Some(says) => *says = on,
                None => h.silenced = on,
            }
        }
        let _ = self.orders.send((path.into(), on));
    }

    /// What's known by now. Nothing is asked while nobody wants to know.
    pub fn look(&mut self, wanted: bool) -> &[Heard] {
        self.wanted.store(wanted, Ordering::Relaxed);
        if let Some(heard) = self.news.try_iter().last() {
            self.heard = heard;
        }
        &self.heard
    }
}

fn watch(tell: &Sender<Vec<Heard>>, orders: &Receiver<(String, bool)>, wanted: &AtomicBool) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let made = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) };
    let Ok(devices): Result<IMMDeviceEnumerator> = made else { return };
    let mut before = Vec::new();
    let own = std::env::current_exe().unwrap_or_default().to_string_lossy().into_owned();
    // asked once for each program, as that reads its file
    let mut names: Vec<(String, String)> = Vec::new();
    let mut discord = Discord::new();
    let mut switched = Switched::default();
    loop {
        let order = orders.recv_timeout(Duration::from_secs(1));
        // whoever switched one on again meanwhile did that in Windows
        switched.0.retain(|(_, id)| is_off(&devices, id).unwrap_or(true));
        match &order {
            Ok((path, on)) => {
                let was = if is_discord(path) { discord.is_muted() } else { None };
                let pressed = was.is_some() && discord.mute(*on);
                if pressed {
                    std::thread::sleep(PRESSED);
                }
                if !pressed || !on {
                    let freed = pressed && was == Some(true);
                    let _ = silence(&devices, path, *on, freed, &mut switched);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let mut now = if wanted.load(Ordering::Relaxed) {
            listen(&devices, &mut names).unwrap_or_default()
        } else {
            Vec::new()
        };
        // recording a voice note is no call
        now.retain(|h| !own.eq_ignore_ascii_case(&h.path));
        for h in now.iter_mut().filter(|h| is_discord(&h.path) && (h.hears || h.waits)) {
            h.says = discord.is_muted();
            h.joined = h.hears || discord.is_in_call();
        }
        // the window took it for granted that an order works
        if now != before || order.is_ok() {
            if tell.send(now.clone()).is_err() {
                return;
            }
            before = now;
        }
    }
}

fn volume_of(devices: &IMMDeviceEnumerator, id: &str) -> Result<IAudioEndpointVolume> {
    unsafe { devices.GetDevice(&HSTRING::from(id))?.Activate(CLSCTX_ALL, None) }
}

fn is_off(devices: &IMMDeviceEnumerator, id: &str) -> Result<bool> {
    Ok(unsafe { volume_of(devices, id)?.GetMute()? }.as_bool())
}

/// Switches off the microphones a program uses, or on again.
fn silence(
    devices: &IMMDeviceEnumerator,
    path: &str,
    on: bool,
    freed: bool,
    switched: &mut Switched,
) -> Result<()> {
    let mut mics = Vec::new();
    unsafe {
        let all = devices.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        for i in 0..all.GetCount()? {
            let (device, mut list) = (all.Item(i)?, Vec::new());
            let _ = listen_at(&device, eCapture, &mut list, &mut Vec::new());
            let Some(h) = list.iter().find(|h| h.path.eq_ignore_ascii_case(path)) else { continue };
            let name = device.GetId()?;
            let id = name.to_string().unwrap_or_default();
            CoTaskMemFree(Some(name.0 as *const _));
            let off = is_off(devices, &id).unwrap_or(false);
            mics.push(Mic { off, used: h.hears, id });
        }
    }
    for id in switched.turn(path, &mics, on, freed) {
        let volume = volume_of(devices, &id);
        let _ = volume.and_then(|v| unsafe { v.SetMute(on, std::ptr::null()) });
    }
    Ok(())
}

fn listen(devices: &IMMDeviceEnumerator, names: &mut Vec<(String, String)>) -> Result<Vec<Heard>> {
    let mut list: Vec<Heard> = Vec::new();
    for flow in [eCapture, eRender] {
        unsafe {
            // a headset for calls needn't be the usual one
            let all = devices.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
            for i in 0..all.GetCount()? {
                let _ = all.Item(i).and_then(|d| listen_at(&d, flow, &mut list, names));
            }
        }
    }
    list.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(list)
}

fn listen_at(
    device: &IMMDevice,
    flow: EDataFlow,
    list: &mut Vec<Heard>,
    names: &mut Vec<(String, String)>,
) -> Result<()> {
    unsafe {
        let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None)?;
        let all = manager.GetSessionEnumerator()?;
        let mut off = None;
        for i in 0..all.GetCount()? {
            let Ok(control) = all.GetSession(i) else { continue };
            let Ok(session) = control.cast::<IAudioSessionControl2>() else { continue };
            let state = control.GetState().unwrap_or(AudioSessionStateExpired);
            let (active, hears) = (state == AudioSessionStateActive, flow == eCapture);
            let process = session.GetProcessId().unwrap_or(0);
            if state == AudioSessionStateExpired
                || !active && !hears
                || process == 0
                || session.IsSystemSoundsSession() == S_OK
            {
                continue;
            }
            let Some(path) = others::owner_of(process) else { continue };
            let path = path.to_string_lossy().into_owned();
            let at = list.iter().position(|h| h.path.eq_ignore_ascii_case(&path));
            let at = at.unwrap_or_else(|| {
                let name = names.iter().find(|(p, _)| *p == path).map(|(_, n)| n.clone());
                let name = name.unwrap_or_else(|| {
                    names.push((path.clone(), others::name_of(&path)));
                    names[names.len() - 1].1.clone()
                });
                list.push(Heard { path, name, ..Heard::default() });
                list.len() - 1
            });
            let h = &mut list[at];
            if hears && active {
                let off = *off.get_or_insert_with(|| {
                    let volume = device.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None);
                    volume.and_then(|v| v.GetMute()).is_ok_and(|m| m.as_bool())
                });
                // it may have another one that isn't
                h.silenced = off && (h.silenced || !h.hears);
            }
            h.hears |= hears && active;
            h.waits |= hears && !active;
            h.sounds |= !hears;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays silence, and is found by that.
    #[test]
    fn hears_who_makes_sound() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let devices: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).unwrap();
            // a machine without sound has nothing to try it on
            let Ok(device) = devices.GetDefaultAudioEndpoint(eRender, eMultimedia) else { return };
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None).unwrap();
            let format = client.GetMixFormat().unwrap();
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 10_000_000, 0, format, None).unwrap();
            let _out: IAudioRenderClient = client.GetService().unwrap();
            client.Start().unwrap();
            let own = std::env::current_exe().unwrap();
            let all = listen(&devices, &mut Vec::new()).unwrap();
            let us = all.iter().find(|h| own.to_string_lossy().eq_ignore_ascii_case(&h.path));
            assert!(us.is_some_and(|h| h.sounds && !h.hears), "{all:?}");
        }
    }
}
