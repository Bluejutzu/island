//! Asks Windows about what plays while that changes, in several ways, and counts how often
//! each one brings the program down. Only for finding the crash.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    race::run()
}

#[cfg(windows)]
mod race {
    use std::process::Command;
    use std::sync::mpsc::{Sender, channel};
    use std::sync::{Arc, Mutex};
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
            Some(how @ ("old" | "quiet" | "inside")) => read(how, long),
            _ => {
                let me = std::env::current_exe().unwrap();
                let how = all.first().cloned().unwrap_or_default();
                let how = how.trim_start_matches("many-").to_string();
                let mut player =
                    Command::new(&me).args(["player", &(long.as_secs() + 5).to_string()]).spawn().unwrap();
                std::thread::sleep(Duration::from_secs(2));
                let began = Instant::now();
                let threads: Vec<_> = (0..6)
                    .map(|_| {
                        let (me, how) = (me.clone(), how.clone());
                        std::thread::spawn(move || {
                            let mut gone = 0;
                            while began.elapsed() < long {
                                let left = (long - began.elapsed()).as_secs().max(1).to_string();
                                let s = Command::new(&me).args([&how, &left]).status().unwrap();
                                if !s.success() {
                                    gone += 1;
                                    println!("{how}: gone after {:?}, {s}", began.elapsed());
                                }
                            }
                            gone
                        })
                    })
                    .collect();
                let gone: u32 = threads.into_iter().map(|t| t.join().unwrap()).sum();
                let _ = player.kill();
                println!("RACE {how}: {gone} crashes with 6 readers in {} s", long.as_secs());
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

    fn look(s: &Session) -> Result<i32> {
        let status = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus())?;
        let info = s.GetPlaybackInfo()?;
        let _ = info.Controls()?.IsPauseEnabled()?;
        let _ = s.GetTimelineProperties()?.Position()?;
        Ok(status.0)
    }

    fn read(how: &str, long: Duration) -> Result<()> {
        let manager = Manager::RequestAsync()?.join()?;
        let (tell, told) = channel::<()>();
        let mine: Vec<Session> = manager.GetSessions()?.into_iter().collect();
        let known: Arc<Mutex<i32>> = Default::default();
        let inside = how == "inside";
        for s in &mine {
            let send = |tell: &Sender<()>| {
                let tell = tell.clone();
                move || _ = tell.send(())
            };
            let (a, b, c) = (send(&tell), send(&tell), send(&tell));
            let known = known.clone();
            s.PlaybackInfoChanged(&TypedEventHandler::new(
                move |s: windows::core::Ref<Session>, _| {
                    if inside && let Ok(status) = look(s.ok()?) {
                        *known.lock().unwrap() = status;
                    }
                    a();
                    Ok(())
                },
            ))?;
            s.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                b();
                Ok(())
            }))?;
            s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
                c();
                Ok(())
            }))?;
        }
        let (began, mut n, mut last) = (Instant::now(), 0, 0);
        while began.elapsed() < long {
            if told.recv_timeout(Duration::from_secs(1)).is_err() {
                continue;
            }
            if how == "quiet" {
                let since = Instant::now();
                while since.elapsed() < Duration::from_millis(300)
                    && told.recv_timeout(Duration::from_millis(40)).is_ok()
                {}
            } else {
                while told.try_recv().is_ok() {}
            }
            for s in &mine {
                last = if inside { *known.lock().unwrap() } else { look(s).unwrap_or(last) };
            }
            n += 1;
        }
        println!("{how}: {n} looks, last {last}, {} players", mine.len());
        Ok(())
    }
}
