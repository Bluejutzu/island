//! The main loop. While something moves it draws once per screen refresh; while
//! nothing does it sleeps, waking only to see where the pointer is.

use std::time::{Duration, Instant};

use island::brain::{Brain, Notice, REACH, Signals, View, art, distance};
use island::motion::{Body, Fade};
use island::player::{self, Button, Hit, Layout};
use island::power::Power;
use island::settings::Settings;
use island::song::{Listening, bars};
use island::timer::Timer;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, Result, w};

use super::canvas::Canvas;
use super::ink::{Playing, Scene};
use super::media::{Ask, Media};
use super::screens::{self, Screen};
use super::sound::{self, Sound, Volume};
use super::store::{self, Store};
use super::tray::{self, Choice, Tray};
use super::window::{Event, Windows, take_events};

const LOOK_AROUND: Duration = Duration::from_millis(500);
const POINTER_CLOSE: Duration = Duration::from_millis(15);
const POINTER_AWAY: Duration = Duration::from_millis(100);
const PAUSE: Duration = Duration::from_secs(60 * 60);
/// The bars dance at this pace, which costs far less than every refresh.
const DANCE: Duration = Duration::from_millis(33);
/// How often the progress bar moves on.
const PROGRESS: Duration = Duration::from_millis(100);

/// How long the volume and the battery show, in seconds.
const VOLUME_SHOWS: f64 = 1.6;
const POWER_SHOWS: f64 = 3.5;
/// How long a timer keeps ringing, in seconds. It stays on show after that.
const RINGS: f64 = 30.0;
/// What one notch of the wheel does to the volume.
const NOTCH: f32 = 0.04;

/// When there's something to draw again.
enum Next {
    Refresh,
    In(Duration),
    Whenever,
}

#[derive(Default)]
struct Fades {
    views: [Fade; View::COUNT],
    /// The timer next to the song.
    beside: Fade,
    /// The title and cover of a new song.
    fresh: Fade,
    dancing: Fade,
}

impl Fades {
    fn all(&mut self) -> impl Iterator<Item = &mut Fade> {
        let Self { views, beside, fresh, dancing } = self;
        views.iter_mut().chain([beside, fresh, dancing])
    }
}

struct App {
    brain: Brain,
    body: Body,
    canvas: Canvas,
    drawn: Option<Scene>,
    fades: Fades,
    /// What the left button went down on, until it's released.
    held: Option<Hit>,
    hover: Option<Hit>,
    last_frame: Option<Instant>,
    listening: Listening,
    media: Media,
    motion: bool,
    /// Something that shows until this moment.
    notice: Option<(Notice, f64)>,
    paused_until: Option<Instant>,
    pointer_close: bool,
    power: Option<Power>,
    quiet_at: Option<f64>,
    screen: Screen,
    settings: Settings,
    shown: bool,
    sound: Option<Sound>,
    started: Instant,
    store: Store,
    timer: Option<Timer>,
    /// The last one, while it fades out.
    old_timer: Option<Timer>,
    tray: Tray,
    volume: Option<Volume>,
    // last, so the tray icon goes before the window it belongs to
    windows: Windows,
}

pub fn run() -> Result<()> {
    unsafe {
        // held until the program ends, so a second copy leaves quietly
        let _only = CreateMutexW(None, false, w!("Local\\IslandIsRunning"))?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return Ok(());
        }
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    App::new()?.run()
}

fn find_screen(settings: &Settings) -> Option<Screen> {
    screens::pick(settings.screen.as_deref())
}

impl App {
    fn new() -> Result<Self> {
        let mut store = Store::new();
        let settings = store.read_if_changed().unwrap_or_default();
        let screen = find_screen(&settings).ok_or_else(Error::from_thread)?;
        let windows = Windows::new()?;
        let brain = Brain::default();
        let pose = brain.pose(settings.look, View::Rest);
        let started = Instant::now();
        // a PC without sound still gets its island
        let sound = Sound::new(windows.island).ok();
        Ok(Self {
            body: Body::new(pose, art(View::Rest, pose)),
            brain,
            canvas: Canvas::new(screen.clone())?,
            drawn: None,
            fades: Fades::default(),
            held: None,
            hover: None,
            last_frame: None,
            listening: Listening::default(),
            media: Media::start(windows.island, started),
            motion: screens::wants_motion(),
            notice: None,
            paused_until: None,
            pointer_close: false,
            power: screens::power(),
            quiet_at: None,
            screen,
            settings,
            shown: false,
            volume: sound.as_ref().and_then(Sound::volume),
            sound,
            started,
            store,
            timer: None,
            old_timer: None,
            tray: Tray::new(windows.island)?,
            windows,
        })
    }

    fn run(mut self) -> Result<()> {
        let mut look_around = Instant::now();
        loop {
            let mut m = MSG::default();
            while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                if m.message == WM_QUIT {
                    return Ok(());
                }
                unsafe {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            for event in take_events() {
                if !self.handle(event)? {
                    return Ok(());
                }
            }
            let now = Instant::now();
            if now >= look_around {
                self.look_around()?;
                look_around = now + LOOK_AROUND;
            }
            self.check_timer();
            let next = if self.shown { self.frame()? } else { Next::Whenever };
            if matches!(next, Next::Refresh) {
                continue;
            }
            self.last_frame = None;
            let pointer = if self.pointer_close { POINTER_CLOSE } else { POINTER_AWAY };
            let mut rest = look_around.saturating_duration_since(Instant::now());
            if self.shown {
                rest = rest.min(pointer);
            }
            if let Next::In(time) = next {
                rest = rest.min(time);
            }
            if let Some(t) = self.timer.filter(|t| !t.rang()) {
                rest = rest.min(Duration::from_secs_f64(t.left(self.now())));
            }
            unsafe {
                let ms = rest.as_millis() as u32 + 1;
                MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn notice(&self) -> Option<Notice> {
        self.notice.filter(|(_, until)| self.now() < *until).map(|(n, _)| n)
    }

    fn view(&self) -> View {
        let now = self.now();
        let length = |s: &island::song::Song| s.timeline.map(|t| t.length);
        self.brain.view(Signals {
            player: self.listening.song(now).map(|s| Layout { length: length(s) }),
            show_song: self.settings.show_song && self.listening.active(now),
            timer: self.timer.is_some(),
            rang: self.timer.is_some_and(|t| t.rang()),
            notice: self.notice(),
        })
    }

    /// Follows the pointer, moves everything along and draws it.
    fn frame(&mut self) -> Result<Next> {
        self.follow_pointer();
        let view = self.view();
        let pose = self.brain.pose(self.settings.look, view);
        self.body.aim(pose, art(view, pose));
        let playing = self.listening.last().is_some_and(|s| s.playing);
        for (slot, fade) in self.fades.views.iter_mut().enumerate() {
            // the lip has nothing to show
            fade.show(slot == view.slot() && view != View::Rest);
        }
        self.fades.beside.show(view == View::Song { timer: true });
        self.fades.fresh.show(true);
        self.fades.dancing.show(playing);
        if !self.motion {
            self.body.jump();
            self.fades.all().for_each(Fade::jump);
        }
        let now = Instant::now();
        if self.moving() {
            // the first frame after a rest has nothing to measure from
            let dt = self.last_frame.map_or(1.0 / 60.0, |t| (now - t).as_secs_f32());
            self.last_frame = Some(now);
            self.body.step(dt, self.settings.feel);
            for f in self.fades.all() {
                f.step(dt);
            }
        }
        self.paint()?;
        if !self.moving() {
            return Ok(self.next(view, playing));
        }
        // waits for the next refresh; without a compositor it may not wait at all
        let _ = unsafe { DwmFlush() };
        if now.elapsed() < Duration::from_millis(2) {
            std::thread::sleep(Duration::from_millis(6));
        }
        Ok(Next::Refresh)
    }

    /// When the picture changes by itself while nothing moves.
    fn next(&self, view: View, playing: bool) -> Next {
        let now = self.now();
        let mut soonest: Option<f64> = None;
        let mut within = |s: f64| soonest = Some(soonest.map_or(s, |m| m.min(s)).max(0.0));
        match view {
            View::Song { .. } if playing && self.motion => within(DANCE.as_secs_f64()),
            View::Player(l) if playing && l.length.is_some() => within(PROGRESS.as_secs_f64()),
            _ => {}
        }
        if let Some(t) = self.timer.filter(|t| !t.rang()) {
            within(t.changes_in(now));
        }
        if let Some((_, until)) = self.notice.filter(|(_, until)| now < *until) {
            within(until - now);
        }
        if let Some(s) = self.listening.changes_in(now) {
            within(s);
        }
        soonest.map_or(Next::Whenever, |s| Next::In(Duration::from_secs_f64(s)))
    }

    fn moving(&mut self) -> bool {
        self.body.moving() || self.fades.all().any(|f| f.moving())
    }

    fn scene(&self) -> Scene {
        let time = self.now();
        let seen = self.fades.views.map(|f| f.now());
        let sees = |v: View| seen[v.slot()] > 0.0;
        let (song, player) = (sees(View::Song { timer: false }), seen[2] > 0.0);
        let volume = self.volume;
        // what isn't on show is no reason to draw
        let playing = self.listening.last().filter(|_| song || player).map(|s| {
            let length = s.timeline.map_or(0.0, |t| t.length);
            let part = match self.held {
                Some(Hit::Bar(part)) if player => part,
                _ if length > 0.0 => s.position(time) / length,
                _ => 0.0,
            };
            // in steps too small to see, so that not every look is a new picture
            let step = |v: f32, of: f32| (v * of).round() / of;
            let dance = if song { bars(time, self.fades.dancing.now()) } else { [0.2; 5] };
            let mut what = s.clone();
            // the open player has no bar for the volume, so it says it here
            if let (Some(Notice::Volume), Some(v)) = (self.notice(), volume) {
                what.artist =
                    if v.muted { "Sound is off".into() } else { format!("Volume {}%", v.percent) };
            }
            Playing {
                position: (part * length).floor(),
                part: step(part, 560.0),
                bars: dance.map(|b| step(b, 36.0)),
                fresh: self.fades.fresh.now(),
                what,
            }
        });
        let timer = song || sees(View::Timer) || sees(View::TimerOpen);
        // while the button is down only the thing under it reacts
        let hover = match self.held {
            Some(Hit::Bar(_)) => Some(Hit::Bar(0.0)),
            Some(h) => self.hover.filter(|o| *o == h),
            None => self.hover.map(|h| if let Hit::Bar(_) = h { Hit::Bar(0.0) } else { h }),
        };
        Scene {
            pose: self.body.now(),
            art: self.body.art(),
            moving: self.body.moving(),
            seen,
            beside: self.fades.beside.now(),
            playing,
            timer: self.timer.or(self.old_timer).filter(|_| timer).map(|t| t.face(time)),
            volume: volume.filter(|_| sees(View::Volume)),
            power: self.power.filter(|_| sees(View::Power)),
            hover,
            pressed: self.held.is_some(),
        }
    }

    fn paint(&mut self) -> Result<()> {
        let scene = self.scene();
        if self.drawn.as_ref() != Some(&scene) {
            self.canvas.paint(&scene, &self.windows)?;
            self.drawn = Some(scene);
        }
        Ok(())
    }

    fn follow_pointer(&mut self) {
        // there's no pointer to find on the lock screen
        let Some((x, y)) = screens::pointer() else { return };
        let Screen { area, scale, .. } = self.screen;
        let units = |v: i32| v as f32 / scale;
        let middle = units(area[2] - area[0]) / 2.0;
        let (x, y) = (units(x - area[0]), units(y - area[1]));
        // measured to where the shape is going, so its own movement can't confuse it
        let target = self.body.target();
        let d = distance(target, middle, 0.0, x, y);
        self.pointer_close = d < REACH * 2.0 || self.brain.waiting() || self.held.is_some();
        // a drag may stray without closing anything
        let d = if self.held.is_some() { 0.0 } else { d };
        self.brain.pointer(d, self.now());
        let (x, y) = (x - middle + target.width / 2.0, y - target.gap);
        self.hover = self.find(x, y);
        if let Some(Hit::Bar(_)) = self.held
            && let Some(part) = player::along(self.view(), x)
        {
            self.held = Some(Hit::Bar(part));
            if self.view() == View::Volume {
                self.set_volume(part);
            }
        }
    }

    /// What's at a point and can be clicked, measured from the island's top
    /// left corner.
    fn find(&self, x: f32, y: f32) -> Option<Hit> {
        let view = self.view();
        let hit = player::hit(view, x, y)?;
        let View::Player(_) = view else { return Some(hit) };
        let song = self.listening.last()?;
        let can = match hit {
            Hit::Button(Button::Previous) => song.previous,
            Hit::Button(Button::Toggle) => song.toggle,
            Hit::Button(Button::Next) => song.next,
            Hit::Button(_) => false,
            Hit::Bar(_) => song.timeline.is_some_and(|t| t.seekable),
        };
        can.then_some(hit)
    }

    /// The same for a point in the window, in pixels.
    fn find_pixel(&self, x: i32, y: i32) -> Option<Hit> {
        let (target, scale) = (self.body.target(), self.screen.scale);
        let left = self.canvas.middle() - target.width / 2.0;
        self.find(x as f32 / scale - left, y as f32 / scale - target.gap)
    }

    fn press(&mut self, x: i32, y: i32) {
        let view = self.view();
        // the timer sits to the right of the song
        let right = self.canvas.middle() + self.body.target().width / 2.0 - 90.0;
        match view {
            // a click that just misses a button shouldn't close anything
            View::Player(_) | View::TimerOpen => self.held = self.find_pixel(x, y),
            View::Volume if self.find_pixel(x, y).is_some() => {
                self.held = self.find_pixel(x, y);
                self.follow_pointer();
            }
            View::Timer => self.brain.open_timer(),
            View::Song { timer: true } if x as f32 / self.screen.scale > right => {
                self.brain.open_timer();
            }
            _ => self.brain.click(),
        }
        self.windows.show(); // back above anything that got on top
    }

    fn release(&mut self, x: i32, y: i32) {
        let over = self.find_pixel(x, y);
        let view = self.view();
        match self.held.take() {
            Some(Hit::Button(b)) if over == Some(Hit::Button(b)) => match b {
                Button::Previous => self.media.ask(Ask::Previous),
                Button::Toggle => self.toggle(),
                Button::Next => self.media.ask(Ask::Next),
                Button::AddMinute => {
                    let now = self.now();
                    if let Some(t) = &mut self.timer {
                        if t.rang() {
                            self.quiet_at = None;
                            sound::quiet();
                        }
                        t.add_minute(now);
                    }
                }
                Button::StopTimer => self.stop_timer(),
            },
            Some(Hit::Bar(part)) if matches!(view, View::Player(_)) => {
                if let Some(to) = self.listening.seek(part, self.now()) {
                    self.media.ask(Ask::Seek(to));
                }
            }
            _ => {}
        }
    }

    fn start_timer(&mut self, minutes: u32) {
        self.stop_timer();
        self.timer = Some(Timer::start(minutes, self.now()));
    }

    fn stop_timer(&mut self) {
        if let Some(t) = self.timer.take() {
            if t.rang() {
                sound::quiet();
            }
            self.old_timer = Some(t);
            self.quiet_at = None;
            self.brain.close();
        }
    }

    fn check_timer(&mut self) {
        let now = self.now();
        if self.timer.as_mut().is_some_and(|t| t.ring(now)) {
            sound::ring();
            self.quiet_at = Some(now + RINGS);
        }
        if self.quiet_at.is_some_and(|t| now >= t) {
            self.quiet_at = None;
            sound::quiet();
        }
    }

    fn set_volume(&mut self, level: f32) {
        if let Some(s) = &self.sound {
            s.set(level);
            self.volume = s.volume();
            self.notice = Some((Notice::Volume, self.now() + VOLUME_SHOWS));
        }
    }

    /// Someone changed the volume: the wheel, a key or another program.
    fn hear_volume(&mut self) {
        let volume = self.sound.as_ref().and_then(Sound::volume);
        if volume.is_some() && volume != self.volume {
            self.notice = Some((Notice::Volume, self.now() + VOLUME_SHOWS));
        }
        self.volume = volume;
    }

    fn toggle(&mut self) {
        let now = self.now();
        if self.listening.song(now).is_some_and(|s| s.toggle) {
            self.listening.toggle(now);
            self.media.ask(Ask::Toggle);
        }
    }

    /// Things worth checking now and then rather than every frame.
    fn look_around(&mut self) -> Result<()> {
        if self.paused_until.is_some_and(|t| Instant::now() >= t) {
            self.paused_until = None;
        }
        if let Some(s) = self.store.read_if_changed() {
            self.settings = s;
            self.find_screen()?;
        }
        let power = screens::power();
        if let (Some(new), Some(old)) = (power, self.power)
            && new.is_news(&old)
        {
            self.notice = Some((Notice::Power, self.now() + POWER_SHOWS));
        }
        self.power = power;
        let show = self.paused_until.is_none() && !screens::taken(&self.screen, &self.windows);
        if show != self.shown {
            self.shown = show;
            if show {
                self.paint()?;
                self.windows.show();
            } else {
                // comes back closed and still
                self.brain = Brain::default();
                (self.held, self.hover) = (None, None);
                self.windows.hide();
            }
        }
        Ok(())
    }

    fn find_screen(&mut self) -> Result<()> {
        // for a moment while screens are being changed there can be none
        if let Some(s) = find_screen(&self.settings)
            && s != self.screen
        {
            self.canvas.move_to(s.clone())?;
            self.screen = s;
            self.drawn = None;
        }
        Ok(())
    }

    /// False when it's time to quit.
    fn handle(&mut self, event: Event) -> Result<bool> {
        match event {
            Event::Down(x, y) => self.press(x, y),
            Event::Up(x, y) => self.release(x, y),
            Event::Lost => self.held = None,
            Event::MiddleClick => self.toggle(),
            Event::Wheel(by) => {
                if let Some(s) = &self.sound {
                    s.change(by as f32 / 120.0 * NOTCH);
                    // also says so when it can't go any further
                    self.volume = s.volume();
                    self.notice = Some((Notice::Volume, self.now() + VOLUME_SHOWS));
                }
            }
            Event::Volume => self.hear_volume(),
            Event::Speaker => {
                if let Some(s) = &mut self.sound {
                    s.find_speaker();
                    // another device at another volume is not a change
                    self.volume = s.volume();
                }
            }
            Event::Song => {
                if let Some(song) = self.media.news()
                    && self.listening.update(song, self.now())
                {
                    self.fades.fresh.again();
                }
            }
            Event::TrayLost => self.tray.add(),
            Event::ScreensChanged => self.find_screen()?,
            Event::SettingsChanged => {
                self.motion = screens::wants_motion();
                self.find_screen()?;
            }
            Event::Menu => {
                let paused = self.paused_until.is_some();
                let starts = store::starts_with_windows();
                if let Some(c) = self.tray.ask(
                    &self.settings,
                    &self.screen,
                    paused,
                    starts,
                    self.timer.is_some(),
                )? {
                    return self.choose(c);
                }
            }
        }
        Ok(true)
    }

    fn choose(&mut self, choice: Choice) -> Result<bool> {
        match choice {
            Choice::Look(look) => {
                self.settings.look = look;
                self.save();
            }
            Choice::Screen(name) => {
                self.settings.screen = Some(name);
                self.save();
                self.find_screen()?;
            }
            Choice::ShowSong(show) => {
                self.settings.show_song = show;
                self.save();
            }
            Choice::StartTimer(minutes) => self.start_timer(minutes),
            Choice::StopTimer => self.stop_timer(),
            Choice::Pause => {
                self.paused_until = Some(Instant::now() + PAUSE);
                self.look_around()?;
            }
            Choice::Resume => {
                self.paused_until = None;
                self.look_around()?;
            }
            Choice::StartWithWindows(on) => {
                if let Err(e) = store::start_with_windows(on) {
                    super::tell(&format!("Couldn't change that.\n\n{e}"));
                }
            }
            Choice::OpenSettings => {
                if !self.store.path.exists() {
                    self.save();
                }
                tray::open(&self.store.path);
            }
            Choice::Quit => return Ok(false),
        }
        Ok(true)
    }

    fn save(&mut self) {
        if let Err(e) = self.store.write(&self.settings) {
            super::tell(&format!("Couldn't save the settings.\n\n{e}"));
        }
    }
}
