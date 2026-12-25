//! Talks to whatever is playing through Windows' own media controls, the same
//! ones the media keys use. Players can be slow to answer or hang, so all of it
//! happens on a thread of its own.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use island::apps::Apps;
use island::next::Spot;
use island::song::{Colour, Cover, PEACH, Repeat, Song, Timeline, names, shades};
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionManager as Manager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::Media::MediaPlaybackAutoRepeatMode as RepeatMode;
use windows::Storage::Streams::IRandomAccessStreamReference;
use windows::Win32::Foundation::{ERROR_TIMEOUT, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, IStream,
};
use windows::Win32::System::WinRT::CreateStreamOverRandomAccessStream;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{Error, Interface, Result, RuntimeType};
use windows_future::{AsyncOperationCompletedHandler, IAsyncOperation};

use super::window::SONG_MESSAGE;

/// How long a player gets to answer.
const PATIENCE: Duration = Duration::from_secs(2);
/// Not every player says so when something changed, so look again after a click.
const CHECK_AFTER: Duration = Duration::from_millis(900);
/// Covers are kept no larger than this: 72 units on a screen scaled to 400%.
const COVER: u32 = 288;

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Previous,
    Toggle,
    Next,
    /// Seconds from the start of the song.
    Seek(f32),
    Shuffle(bool),
    Repeat(Repeat),
    /// Others count from now on.
    Apps(Apps),
    /// Something about the playing changed.
    Look,
    /// The title, artist or cover changed.
    LookAtSong,
    /// Players came or went.
    LookForPlayers,
}

pub struct Media {
    asks: Sender<Ask>,
    songs: Receiver<Option<Song>>,
    /// The names of all apps that could play something, whether they count or not.
    apps: Receiver<Vec<String>>,
}

impl Media {
    /// Times in the songs are counted from `started`. The window gets a
    /// `SONG_MESSAGE` when there is news.
    pub fn start(window: HWND, started: Instant, count: Apps) -> Self {
        let (asks, asked) = channel();
        let (tell, songs) = channel();
        let (list, apps) = channel();
        let events = asks.clone();
        let window = window.0 as isize;
        std::thread::spawn(move || {
            // some editions of Windows come without media controls: then it stays quiet
            let _ = (|| -> Result<()> {
                unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
                let mut desk = Desk::new(events, started, count)?;
                desk.run(&asked, |news| {
                    let _ = match news {
                        News::Song(song) => tell.send(song).is_ok(),
                        News::Apps(apps) => list.send(apps).is_ok(),
                    };
                    let window = HWND(window as *mut _);
                    let _ =
                        unsafe { PostMessageW(Some(window), SONG_MESSAGE, WPARAM(0), LPARAM(0)) };
                });
                Ok(())
            })();
        });
        Self { asks, songs, apps }
    }

    pub fn ask(&self, ask: Ask) {
        let _ = self.asks.send(ask);
    }

    /// The newest song since the last time, if there was news.
    pub fn news(&self) -> Option<Option<Song>> {
        self.songs.try_iter().last()
    }

    pub fn apps(&self) -> Option<Vec<String>> {
        self.apps.try_iter().last()
    }
}

enum News {
    Song(Option<Song>),
    Apps(Vec<String>),
}

/// What rarely changes and takes longer to read.
#[derive(Clone, Default)]
struct Label {
    title: String,
    artist: String,
    accent: Colour,
    palette: [Colour; 4],
    cover: Option<Arc<Cover>>,
    app: String,
    spot: Spot,
}

struct Player {
    session: Session,
    events: [i64; 3],
}

impl Drop for Player {
    fn drop(&mut self) {
        let [playback, timeline, song] = self.events;
        let _ = self.session.RemovePlaybackInfoChanged(playback);
        let _ = self.session.RemoveTimelinePropertiesChanged(timeline);
        let _ = self.session.RemoveMediaPropertiesChanged(song);
    }
}

struct Desk {
    /// Whose songs count.
    apps: Apps,
    events: Sender<Ask>,
    images: Option<IWICImagingFactory>,
    label: Label,
    manager: Manager,
    players: Vec<Player>,
    playing: bool,
    /// The one on show, which is also the one that clicks go to.
    shown: Option<Session>,
    started: Instant,
}

impl Desk {
    fn new(events: Sender<Ask>, started: Instant, apps: Apps) -> Result<Self> {
        let manager = wait(Manager::RequestAsync()?)?;
        let tell = events.clone();
        manager.SessionsChanged(&TypedEventHandler::new(move |_, _| {
            let _ = tell.send(Ask::LookForPlayers);
            Ok(())
        }))?;
        let tell = events.clone();
        manager.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            let _ = tell.send(Ask::Look);
            Ok(())
        }))?;
        let images =
            unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }.ok();
        Ok(Self {
            apps,
            events,
            images,
            label: Label::default(),
            manager,
            players: Vec::new(),
            playing: false,
            shown: None,
            started,
        })
    }

    fn run(&mut self, asked: &Receiver<Ask>, mut tell: impl FnMut(News)) {
        let _ = self.find_players();
        let mut names = self.names();
        tell(News::Apps(names.clone()));
        let mut last = self.look(true);
        tell(News::Song(last.clone()));
        let mut check: Option<Instant> = None;
        loop {
            let first = match check {
                Some(at) => asked.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let first = match first {
                Ok(ask) => ask,
                Err(RecvTimeoutError::Timeout) => {
                    check = None;
                    Ask::Look
                }
                Err(RecvTimeoutError::Disconnected) => return,
            };
            // players often say the same thing several times in a row
            let (mut look, mut at_song) = (false, false);
            for ask in std::iter::once(first).chain(asked.try_iter()) {
                match ask {
                    Ask::Look => look = true,
                    Ask::LookAtSong => (look, at_song) = (true, true),
                    Ask::LookForPlayers => {
                        look = true;
                        let _ = self.find_players();
                        let now = self.names();
                        if now != names {
                            tell(News::Apps(now.clone()));
                            names = now;
                        }
                    }
                    Ask::Apps(apps) => {
                        look = true;
                        self.apps = apps;
                    }
                    click => {
                        let _ = self.click(click);
                        check = Some(Instant::now() + CHECK_AFTER);
                    }
                }
            }
            if look {
                let song = self.look(at_song);
                if song != last {
                    tell(News::Song(song.clone()));
                    last = song;
                }
            }
        }
    }

    fn find_players(&mut self) -> Result<()> {
        self.players.clear();
        for session in self.manager.GetSessions()? {
            let send = |ask: Ask| {
                let tell = self.events.clone();
                move || {
                    let _ = tell.send(ask.clone());
                    Ok(())
                }
            };
            let (playback, timeline, song) =
                (send(Ask::Look), send(Ask::Look), send(Ask::LookAtSong));
            // one that is just closing can't be listened to any more
            let events = (|| -> Result<[i64; 3]> {
                Ok([
                    session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| playback()))?,
                    session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| {
                        timeline()
                    }))?,
                    session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| song()))?,
                ])
            })();
            if let Ok(events) = events {
                self.players.push(Player { session, events });
            }
        }
        Ok(())
    }

    fn names(&self) -> Vec<String> {
        let ids = self.players.iter().filter_map(|p| p.session.SourceAppUserModelId().ok());
        ids.map(|id| id.to_string_lossy()).filter(|id| !id.is_empty()).collect()
    }

    /// The one that's playing; Windows' own favourite when that's not clear.
    fn pick(&self) -> Option<Session> {
        let favourite = self.manager.GetCurrentSession().and_then(|s| s.SourceAppUserModelId());
        let mut best: Option<(u8, &Session)> = None;
        for Player { session, .. } in &self.players {
            let Ok(status) = session.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()) else {
                continue;
            };
            if status == Status::Closed {
                continue;
            }
            let id = session.SourceAppUserModelId();
            if id.as_ref().is_ok_and(|id| !self.apps.count(&id.to_string_lossy())) {
                continue;
            }
            let favoured = favourite.as_ref().is_ok_and(|f| id.is_ok_and(|id| id == *f));
            let shown = self.shown.as_ref() == Some(session);
            let playing = status == Status::Playing || (shown && status == Status::Changing);
            let score = playing as u8 * 4 + favoured as u8 * 2 + shown as u8;
            if best.is_none_or(|(s, _)| score > s) {
                best = Some((score, session));
            }
        }
        best.map(|(_, s)| s.clone())
    }

    fn look(&mut self, at_song: bool) -> Option<Song> {
        let session = self.pick();
        let other = session != self.shown;
        self.shown = session.clone();
        let session = session?;
        if other {
            self.label = Label::default();
        }
        if (at_song || other)
            && let Ok(label) = self.label(&session)
        {
            self.label = label;
        }
        self.song(&session).ok()
    }

    fn song(&mut self, session: &Session) -> Result<Song> {
        let info = session.GetPlaybackInfo()?;
        let status = info.PlaybackStatus()?;
        // between two songs, stay as it was
        self.playing = status == Status::Playing || (status == Status::Changing && self.playing);
        let can = info.Controls()?;
        let Label { title, artist, accent, palette, cover, app, spot } = self.label.clone();
        let toggle = can.IsPlayPauseToggleEnabled()?
            || if self.playing { can.IsPauseEnabled()? } else { can.IsPlayEnabled()? };
        let rate = info.PlaybackRate().and_then(|r| r.Value()).unwrap_or(1.0) as f32;
        let seekable = can.IsPlaybackPositionEnabled()?;
        let shuffle = info.IsShuffleActive().and_then(|s| s.Value()).ok();
        let repeat = info.AutoRepeatMode().and_then(|r| r.Value()).ok().map(|r| match r {
            RepeatMode::Track => Repeat::One,
            RepeatMode::List => Repeat::All,
            _ => Repeat::Off,
        });
        Ok(Song {
            shuffle: shuffle.filter(|_| can.IsShuffleEnabled().unwrap_or(false)),
            repeat: repeat.filter(|_| can.IsRepeatEnabled().unwrap_or(false)),
            palette,
            app,
            title,
            artist,
            playing: self.playing,
            previous: can.IsPreviousEnabled()?,
            toggle,
            next: can.IsNextEnabled()?,
            timeline: self.timeline(session, rate, seekable),
            accent,
            cover,
            spot,
        })
    }

    fn timeline(&self, session: &Session, rate: f32, seekable: bool) -> Option<Timeline> {
        let t = session.GetTimelineProperties().ok()?;
        let start = seconds(t.StartTime().ok()?.duration);
        let length = seconds(t.EndTime().ok()?.duration) - start;
        // live streams say 0, or something absurd
        if !(1.0..86_400.0).contains(&length) {
            return None;
        }
        let position = seconds(t.Position().ok()?.duration) - start;
        // Windows counts from 1601
        let said = seconds(t.LastUpdatedTime().ok()?.universal_time) - 11_644_473_600.0;
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs_f64();
        let age = Some(clock - said).filter(|a| (0.0..86_400.0).contains(a)).unwrap_or(0.0);
        Some(Timeline {
            position: position as f32,
            at: self.started.elapsed().as_secs_f64() - age,
            length: length as f32,
            rate: if rate > 0.0 { rate } else { 1.0 },
            seekable,
        })
    }

    fn label(&self, session: &Session) -> Result<Label> {
        let about = wait(session.TryGetMediaPropertiesAsync()?)?;
        let title = about.Title()?.to_string_lossy().trim().to_owned();
        let artist = [about.Artist(), about.AlbumArtist(), about.Subtitle()]
            .into_iter()
            .flatten()
            .map(|a| a.to_string_lossy().trim().to_owned())
            .find(|a| !a.is_empty())
            .unwrap_or_default();
        let (title, artist) = names(&title, &artist);
        let app = session.SourceAppUserModelId().map(|id| id.to_string_lossy()).unwrap_or_default();
        let cover = about
            .Thumbnail()
            .and_then(|t| self.cover(&t, app.to_lowercase().contains("spotify")))
            .ok()
            .flatten()
            .map(Arc::new);
        let accent = cover.as_ref().map_or(PEACH, |c| c.accent());
        Ok(Label {
            palette: cover.as_ref().map_or_else(|| shades(accent), |c| c.palette()),
            app,
            spot: Spot {
                album: about.AlbumTitle().map(|a| a.to_string_lossy()).unwrap_or_default(),
                track: about.TrackNumber().unwrap_or(0).max(0) as u32,
            },
            title: if title.is_empty() { "Untitled".into() } else { title },
            artist,
            accent,
            cover,
        })
    }

    fn cover(&self, from: &IRandomAccessStreamReference, spotify: bool) -> Result<Option<Cover>> {
        let Some(images) = &self.images else { return Ok(None) };
        let stream = wait(from.OpenReadAsync()?)?;
        unsafe {
            let stream: IStream = CreateStreamOverRandomAccessStream(&stream)?;
            let decoder = images.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnDemand,
            )?;
            let plain = images.CreateFormatConverter()?;
            plain.Initialize(
                &decoder.GetFrame(0)?,
                &GUID_WICPixelFormat32bppPBGRA,
                WICBitmapDitherTypeNone,
                None,
                0.0,
                WICBitmapPaletteTypeCustom,
            )?;
            let mut picture: IWICBitmapSource = plain.cast()?;
            let (mut w, mut h) = (0, 0);
            picture.GetSize(&mut w, &mut h)?;
            // up to Spotify's card, which has to stay whole to be cut
            let small = w.min(h);
            if small > 300 {
                let fit = |v: u32| (v as u64 * COVER as u64 / small as u64) as u32;
                (w, h) = (fit(w), fit(h));
                let scaler = images.CreateBitmapScaler()?;
                scaler.Initialize(&picture, w, h, WICBitmapInterpolationModeFant)?;
                picture = scaler.cast()?;
            }
            // a picture this stretched isn't a cover
            if w.max(h) > COVER * 20 {
                return Ok(None);
            }
            let mut pixels = vec![[0u8; 4]; (w * h) as usize];
            picture.CopyPixels(std::ptr::null(), w * 4, pixels.as_flattened_mut())?;
            Ok(Cover::new(w as usize, h as usize, &pixels, spotify))
        }
    }

    fn click(&self, ask: Ask) -> Result<()> {
        let Some(s) = &self.shown else { return Ok(()) };
        wait(match ask {
            Ask::Previous => s.TrySkipPreviousAsync()?,
            Ask::Next => s.TrySkipNextAsync()?,
            Ask::Seek(to) => {
                let start = s.GetTimelineProperties()?.StartTime()?.duration;
                s.TryChangePlaybackPositionAsync(start + (to as f64 * 1e7) as i64)?
            }
            Ask::Shuffle(on) => s.TryChangeShuffleActiveAsync(on)?,
            Ask::Repeat(how) => s.TryChangeAutoRepeatModeAsync(match how {
                Repeat::Off => RepeatMode::None,
                Repeat::One => RepeatMode::Track,
                Repeat::All => RepeatMode::List,
            })?,
            // some only know one of the two, others only the toggle
            _ if s.GetPlaybackInfo()?.Controls()?.IsPlayPauseToggleEnabled()? => {
                s.TryTogglePlayPauseAsync()?
            }
            _ if self.playing => s.TryPauseAsync()?,
            _ => s.TryPlayAsync()?,
        })?;
        Ok(())
    }
}

fn seconds(ticks: i64) -> f64 {
    ticks as f64 / 1e7
}

/// For what Windows does in its own time.
pub fn wait<T: RuntimeType + 'static>(work: IAsyncOperation<T>) -> Result<T> {
    let (tell, done) = channel();
    work.SetCompleted(&AsyncOperationCompletedHandler::new(move |_, _| {
        let _ = tell.send(());
        Ok(())
    }))?;
    if done.recv_timeout(PATIENCE).is_err() {
        let _ = work.Cancel();
        return Err(Error::from_hresult(ERROR_TIMEOUT.to_hresult()));
    }
    work.GetResults()
}
