//! Pretends to be a music player, so the island has something to control in
//! tools/smoke.ps1. Prints every button that reaches it.

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    fake::run()
}

#[cfg(windows)]
mod fake {
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    use windows::Foundation::{TimeSpan, TypedEventHandler};
    use windows::Media::*;
    use windows::Storage::Streams::*;
    use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{HSTRING, Result, factory, w};

    struct Now {
        track: usize,
        playing: bool,
        position: i64,
    }

    const TRACKS: [&str; 2] = ["Low Tide", "Harbour at Night, the Long Way Home Along the Water"];
    const SECOND: i64 = 10_000_000;

    pub fn run() -> Result<()> {
        let window = unsafe {
            let style = WINDOW_STYLE(0);
            let class = w!("STATIC");
            let name = w!("Fake player");
            CreateWindowExW(
                Default::default(),
                class,
                name,
                style,
                0,
                0,
                9,
                9,
                None,
                None,
                None,
                None,
            )?
        };
        let c: SystemMediaTransportControls = unsafe {
            factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?
                .GetForWindow(window)?
        };
        c.SetIsEnabled(true)?;
        c.SetIsPlayEnabled(true)?;
        c.SetIsPauseEnabled(true)?;
        c.SetIsNextEnabled(true)?;
        c.SetIsPreviousEnabled(true)?;
        let now = Arc::new(Mutex::new(Now { track: 0, playing: true, position: 30 * SECOND }));
        show(&c, &now.lock().unwrap(), true)?;

        let state = now.clone();
        c.ButtonPressed(&TypedEventHandler::new(
            move |c: windows::core::Ref<SystemMediaTransportControls>,
                  e: windows::core::Ref<SystemMediaTransportControlsButtonPressedEventArgs>| {
                let mut now = state.lock().unwrap();
                let button = e.ok()?.Button()?;
                match button {
                    SystemMediaTransportControlsButton::Play => now.playing = true,
                    SystemMediaTransportControlsButton::Pause => now.playing = false,
                    _ => (now.track, now.position) = (1 - now.track, 0),
                }
                let name = match button {
                    SystemMediaTransportControlsButton::Play => "play",
                    SystemMediaTransportControlsButton::Pause => "pause",
                    SystemMediaTransportControlsButton::Next => "next",
                    SystemMediaTransportControlsButton::Previous => "previous",
                    _ => "other",
                };
                say(name);
                show(c.ok()?, &now, true)
            },
        ))?;
        c.PlaybackPositionChangeRequested(&TypedEventHandler::new(
            move |c: windows::core::Ref<SystemMediaTransportControls>,
                  e: windows::core::Ref<PlaybackPositionChangeRequestedEventArgs>| {
                let mut state = now.lock().unwrap();
                state.position = e.ok()?.RequestedPlaybackPosition()?.duration;
                say(&format!("seek {}", state.position / SECOND));
                show(c.ok()?, &state, false)
            },
        ))?;
        c.SetShuffleEnabled(false)?;
        c.SetAutoRepeatMode(MediaPlaybackAutoRepeatMode::None)?;
        c.ShuffleEnabledChangeRequested(&TypedEventHandler::new(
            |c: windows::core::Ref<SystemMediaTransportControls>,
             e: windows::core::Ref<ShuffleEnabledChangeRequestedEventArgs>| {
                let on = e.ok()?.RequestedShuffleEnabled()?;
                say(if on { "shuffle on" } else { "shuffle off" });
                c.ok()?.SetShuffleEnabled(on)
            },
        ))?;
        c.AutoRepeatModeChangeRequested(&TypedEventHandler::new(
            |c: windows::core::Ref<SystemMediaTransportControls>,
             e: windows::core::Ref<AutoRepeatModeChangeRequestedEventArgs>| {
                let how = e.ok()?.RequestedAutoRepeatMode()?;
                say(match how {
                    MediaPlaybackAutoRepeatMode::Track => "repeat one",
                    MediaPlaybackAutoRepeatMode::List => "repeat all",
                    _ => "repeat off",
                });
                c.ok()?.SetAutoRepeatMode(how)
            },
        ))?;
        say("ready");
        let mut m = MSG::default();
        while unsafe { GetMessageW(&mut m, None, 0, 0) }.as_bool() {
            unsafe { DispatchMessageW(&m) };
        }
        Ok(())
    }

    fn say(what: &str) {
        println!("{what}");
        let _ = std::io::stdout().flush();
    }

    fn show(c: &SystemMediaTransportControls, now: &Now, label: bool) -> Result<()> {
        c.SetPlaybackStatus(if now.playing {
            MediaPlaybackStatus::Playing
        } else {
            MediaPlaybackStatus::Paused
        })?;
        let t = SystemMediaTransportControlsTimelineProperties::new()?;
        let end = TimeSpan { duration: 214 * SECOND };
        t.SetEndTime(end)?;
        t.SetMaxSeekTime(end)?;
        t.SetPosition(TimeSpan { duration: now.position })?;
        c.UpdateTimelineProperties(&t)?;
        if label {
            let d = c.DisplayUpdater()?;
            d.SetType(MediaPlaybackType::Music)?;
            // another title and artist, if there are any, and their album
            let mut other = std::env::args().skip(1);
            let title = other.next().unwrap_or(TRACKS[now.track].into());
            let artist = other.next().unwrap_or("Harbour Lights".into());
            d.MusicProperties()?.SetTitle(&HSTRING::from(title))?;
            d.MusicProperties()?.SetArtist(&HSTRING::from(artist))?;
            if let (Some(album), Some(Ok(at))) = (other.next(), other.next().map(|a| a.parse())) {
                d.MusicProperties()?.SetAlbumTitle(&HSTRING::from(album))?;
                d.MusicProperties()?.SetTrackNumber(at)?;
            }
            d.SetThumbnail(&cover(now.track)?)?;
            d.Update()?;
        }
        Ok(())
    }

    /// A sun over the sea, as a 300 pixel bitmap file; at night for the second song.
    fn cover(track: usize) -> Result<RandomAccessStreamReference> {
        const SIDE: i32 = 300;
        let mut file = b"BM\0\0\0\0\0\0\0\0\x36\0\0\0\x28\0\0\0".to_vec();
        file[2..6].copy_from_slice(&(54 + SIDE * SIDE * 4).to_le_bytes());
        file.extend(SIDE.to_le_bytes());
        file.extend((-SIDE).to_le_bytes());
        file.extend([1, 0, 32, 0]);
        file.extend([0; 24]);
        let [sky, sun, sea, deep] = [
            [[255, 196, 154], [255, 138, 92], [31, 118, 128], [18, 56, 63]],
            [[28, 32, 74], [240, 232, 200], [70, 80, 190], [30, 34, 90]],
        ][track];
        for i in 0..SIDE * SIDE {
            let (x, y) = ((i % SIDE) as f32, (i / SIDE) as f32);
            let wave = |top: f32| y > top + 14.0 * (x / 40.0).sin();
            let [r, g, b] = if wave(240.0) {
                deep
            } else if wave(185.0) {
                sea
            } else if (x - 190.0).hypot(y - 140.0) < 70.0 {
                sun
            } else {
                sky
            };
            file.extend([b, g, r, 255]);
        }
        let stream = InMemoryRandomAccessStream::new()?;
        let writer = DataWriter::CreateDataWriter(&stream)?;
        writer.WriteBytes(&file)?;
        writer.StoreAsync()?.join()?;
        writer.DetachStream()?;
        RandomAccessStreamReference::CreateFromStream(&stream)
    }
}
