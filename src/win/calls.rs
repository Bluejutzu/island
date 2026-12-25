//! Asks Windows every second which programs have the microphone open and which make sound.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use island::calls::Heard;
use windows::Win32::Foundation::S_OK;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::core::{Interface, Result};

use super::others;

pub struct Listeners {
    news: Receiver<Vec<Heard>>,
    wanted: Arc<AtomicBool>,
    pub heard: Vec<Heard>,
}

impl Listeners {
    pub fn new() -> Self {
        let (tell, news) = channel();
        let wanted = Arc::new(AtomicBool::new(false));
        let wants = wanted.clone();
        std::thread::spawn(move || watch(&tell, &wants));
        Self { news, wanted, heard: Vec::new() }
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

fn watch(tell: &Sender<Vec<Heard>>, wanted: &AtomicBool) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let made = unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) };
    let Ok(devices): Result<IMMDeviceEnumerator> = made else { return };
    let mut before = Vec::new();
    // asked once for each program, as that reads its file
    let mut names: Vec<(String, String)> = Vec::new();
    loop {
        std::thread::sleep(Duration::from_secs(1));
        let now = if wanted.load(Ordering::Relaxed) {
            listen(&devices, &mut names).unwrap_or_default()
        } else {
            Vec::new()
        };
        if now != before {
            if tell.send(now.clone()).is_err() {
                return;
            }
            before = now;
        }
    }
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
