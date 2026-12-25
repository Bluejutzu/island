//! Only for trying: not committed.
#![allow(dead_code)]
mod old { #[path = "../race/media_old.rs"] pub mod media; pub mod window { pub const SONG_MESSAGE: u32 = 0x8001; } }
mod new { #[path = "../../src/win/media.rs"] pub mod media; pub mod window { pub const SONG_MESSAGE: u32 = 0x8001; } }
fn main() -> windows::core::Result<()> { race::run() }
mod race {
    use std::process::Command;
    use std::sync::mpsc::channel as _;
    
    use std::time::{Duration, Instant};

    use windows::Foundation::{TimeSpan, TypedEventHandler};
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSession as Session,
        GlobalSystemMediaTransportControlsSessionManager as Manager,
    };
    use windows::Media::*;
    use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{HSTRING, Result, factory, w};

    pub fn run() -> Result<()> {
        let all: Vec<String> = std::env::args().skip(1).collect();
        let long = Duration::from_secs(all.get(1).and_then(|s| s.parse().ok()).unwrap_or(30));
        match all.first().map(String::as_str) {
            Some("player") => play(long),
            Some("old") => { let all: Vec<_> = (0..1).map(|_| crate::old::media::Media::start(Default::default(), Instant::now(), Default::default())).collect(); let b = Instant::now(); let mut n = 0; while b.elapsed() < long { n += all.iter().filter(|m| m.news().is_some()).count() as u32; std::thread::sleep(Duration::from_millis(10)); } println!("old: {n} news"); std::process::exit(0) }
            Some("new") => { let all: Vec<_> = (0..1).map(|_| crate::new::media::Media::start(Default::default(), Instant::now(), Default::default())).collect(); let b = Instant::now(); let mut n = 0; while b.elapsed() < long { n += all.iter().filter(|m| m.news().is_some()).count() as u32; std::thread::sleep(Duration::from_millis(10)); } println!("new: {n} news"); std::process::exit(0) }
            Some("overlap") => overlap(long),
            _ => {
                let me = std::env::current_exe().unwrap();
                
                
                let mut player =
                    Command::new(&me).args(["player", &(long.as_secs() + 5).to_string()]).spawn().unwrap();
                std::thread::sleep(Duration::from_secs(2));
                let began = Instant::now();
                let threads: Vec<_> = (0..12)
                    .map(|i| {
                        let me = me.clone(); let how = if i % 2 == 0 { "old" } else { "new" };
                        std::thread::spawn(move || {
                            let mut gone = 0u32;
                            while began.elapsed() < long {
                                let left = (long - began.elapsed()).as_secs().max(1).to_string();
                                let s = Command::new(&me).args([how, &left]).status().unwrap();
                                if !s.success() {
                                    gone += 1;
                                    println!("{how}: gone after {:?}, {s}", began.elapsed());
                                }
                            }
                            (how, gone)
                        })
                    })
                    .collect();
                let all: Vec<(&str, u32)> = threads.into_iter().map(|t| t.join().unwrap()).collect();
                let _ = player.kill();
                for how in ["old", "new"] { println!("RACE {how}: {} crashes with 6 readers in {} s", all.iter().filter(|a| a.0 == how).map(|a| a.1).sum::<u32>(), long.as_secs()); }
                Ok(())
            }
        }
    }

    /// Changes what plays in bursts, as real players do.
    fn play(long: Duration) -> Result<()> {
        let window = unsafe {
            let (class, name) = (w!("STATIC"), w!("Race"));
            CreateWindowExW(
                Default::default(), class, name, WINDOW_STYLE(0), 0, 0, 9, 9, None, None, None, None,
            )?
        };
        let c: SystemMediaTransportControls = unsafe {
            factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?
                .GetForWindow(window)?
        };
        c.SetIsEnabled(true)?;
        c.SetIsPlayEnabled(true)?;
        c.SetIsPauseEnabled(true)?;
        let (began, mut n) = (Instant::now(), 0i64);
        while began.elapsed() < long {
            n += 1;
            c.SetPlaybackStatus(if n % 2 == 0 {
                MediaPlaybackStatus::Playing
            } else {
                MediaPlaybackStatus::Paused
            })?;
            let t = SystemMediaTransportControlsTimelineProperties::new()?;
            t.SetEndTime(TimeSpan { duration: 2_140_000_000 })?;
            t.SetPosition(TimeSpan { duration: n * 1000 })?;
            c.UpdateTimelineProperties(&t)?;
            let d = c.DisplayUpdater()?;
            d.SetType(MediaPlaybackType::Music)?;
            d.MusicProperties()?.SetTitle(&HSTRING::from("Race"))?;
            d.Update()?;
            let until = Instant::now() + Duration::from_millis(60 + (n * 37 % 101) as u64);
            while Instant::now() < until {
                let mut m = MSG::default();
                while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                    unsafe { DispatchMessageW(&m) };
                }
                std::thread::sleep(Duration::from_millis(2));
            }
        }
        println!("player: {n} bursts");
        Ok(())
    }

    /// Whether Windows tells of two changes at once.
    fn overlap(long: Duration) -> Result<()> {
        use std::sync::atomic::{AtomicU32, Ordering::SeqCst};
        static IN: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
        static TWICE: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
        static ALL: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
        fn note(i: usize) { ALL[i].fetch_add(1, SeqCst); if IN[i].fetch_add(1, SeqCst) > 0 { TWICE[i].fetch_add(1, SeqCst); } std::thread::sleep(Duration::from_millis(1)); IN[i].fetch_sub(1, SeqCst); }
        let manager = Manager::RequestAsync()?.join()?;
        let mine: Vec<Session> = manager.GetSessions()?.into_iter().collect();
        let again: Vec<Session> = manager.GetSessions()?.into_iter().collect();
        println!("overlap: {} players, the same objects again: {}", mine.len(), mine == again);
        for s in &mine {
            s.PlaybackInfoChanged(&TypedEventHandler::new(|_, _| { note(0); Ok(()) }))?;
            s.TimelinePropertiesChanged(&TypedEventHandler::new(|_, _| { note(1); Ok(()) }))?;
        }
        std::thread::sleep(long);
        println!("overlap: playback {:?} of {:?}, timeline {:?} of {:?}", TWICE[0], ALL[0], TWICE[1], ALL[1]);
        Ok(())
    }
}