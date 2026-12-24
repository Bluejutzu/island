//! The main loop. While something moves it draws once per screen refresh; while
//! nothing does it sleeps, waking only to see where the pointer is.

use std::time::{Duration, Instant};

use island::brain::{Brain, REACH, distance};
use island::motion::{Body, Pose};
use island::settings::Settings;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, Result, w};

use super::canvas::Canvas;
use super::screens::{self, Screen};
use super::store::{self, Store};
use super::tray::{self, Choice, Tray};
use super::window::{Event, Windows, take_events};

const LOOK_AROUND: Duration = Duration::from_millis(500);
const POINTER_CLOSE: Duration = Duration::from_millis(15);
const POINTER_AWAY: Duration = Duration::from_millis(100);
const PAUSE: Duration = Duration::from_secs(60 * 60);

struct App {
    brain: Brain,
    body: Body,
    canvas: Canvas,
    drawn: Option<Pose>,
    last_frame: Option<Instant>,
    motion: bool,
    paused_until: Option<Instant>,
    pointer_close: bool,
    screen: Screen,
    settings: Settings,
    shown: bool,
    started: Instant,
    store: Store,
    tray: Tray,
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
        Ok(Self {
            body: Body::new(brain.pose(settings.look)),
            brain,
            canvas: Canvas::new(screen.clone())?,
            drawn: None,
            last_frame: None,
            motion: screens::wants_motion(),
            paused_until: None,
            pointer_close: false,
            screen,
            settings,
            shown: false,
            started: Instant::now(),
            store,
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
            if self.shown && self.frame()? {
                continue;
            }
            self.last_frame = None;
            let pointer = if self.pointer_close { POINTER_CLOSE } else { POINTER_AWAY };
            let rest = look_around.saturating_duration_since(Instant::now());
            let rest = if self.shown { rest.min(pointer) } else { rest };
            unsafe {
                let ms = rest.as_millis() as u32 + 1;
                MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
    }

    /// Follows the pointer and moves the shape. True while it should be called
    /// again for the next refresh.
    fn frame(&mut self) -> Result<bool> {
        self.follow_pointer();
        self.body.aim(self.brain.pose(self.settings.look));
        if !self.motion {
            self.body.jump();
        }
        let now = Instant::now();
        if self.body.moving() {
            // the first frame after a rest has nothing to measure from
            let dt = self.last_frame.map_or(1.0 / 60.0, |t| (now - t).as_secs_f32());
            self.last_frame = Some(now);
            self.body.step(dt, self.settings.feel);
        }
        self.paint()?;
        if !self.body.moving() {
            return Ok(false);
        }
        // waits for the next refresh; without a compositor it may not wait at all
        let _ = unsafe { DwmFlush() };
        if now.elapsed() < Duration::from_millis(2) {
            std::thread::sleep(Duration::from_millis(6));
        }
        Ok(true)
    }

    fn paint(&mut self) -> Result<()> {
        let pose = self.body.now();
        if self.drawn != Some(pose) {
            self.canvas.paint(pose, &self.windows)?;
            self.drawn = Some(pose);
        }
        Ok(())
    }

    fn follow_pointer(&mut self) {
        // there's no pointer to find on the lock screen
        let Some((x, y)) = screens::pointer() else { return };
        let Screen { area, scale, .. } = self.screen;
        let units = |v: i32| v as f32 / scale;
        let middle = units(area[2] - area[0]) / 2.0;
        // measured to where the shape is going, so its own movement can't confuse it
        let d = distance(self.body.target(), middle, 0.0, units(x - area[0]), units(y - area[1]));
        self.pointer_close = d < REACH * 2.0 || self.brain.waiting();
        self.brain.pointer(d, self.started.elapsed().as_secs_f64());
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
        let show = self.paused_until.is_none() && !screens::taken(&self.screen, &self.windows);
        if show != self.shown {
            self.shown = show;
            if show {
                self.paint()?;
                self.windows.show();
            } else {
                // comes back closed and still
                self.brain = Brain::default();
                self.body = Body::new(self.brain.pose(self.settings.look));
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
            Event::Click => {
                self.brain.click();
                self.windows.show(); // back above anything that got on top
            }
            Event::TrayLost => self.tray.add(),
            Event::ScreensChanged => self.find_screen()?,
            Event::SettingsChanged => {
                self.motion = screens::wants_motion();
                self.find_screen()?;
            }
            Event::TrayMenu => {
                let paused = self.paused_until.is_some();
                let starts = store::starts_with_windows();
                if let Some(c) = self.tray.ask(&self.settings, &self.screen, paused, starts)? {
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
