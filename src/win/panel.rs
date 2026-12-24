//! The menu and the settings window, drawn with the island's own ink.

use std::cell::RefCell;
use std::time::{Duration, Instant};

use island::apps::Who;
use island::ease::{ACCEL, DECEL, Glide, ease};
use island::flow::Flow;

use island::motion::Pose;
use island::panel::*;
use island::places::{Page, WIDTH};
use island::settings::{Amount, Colours, Extra, Look, Paused, Settings};
use island::song::{Colour, PEACH, Repeat, Song, Timeline, wave};
use island::spectrum::{Dance, spread};
use island::title::{Ride, When};
use island::update::{Updates, Version};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::AdjustWindowRectExForDpi;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, HSTRING, PCWSTR, Result, w};

use super::canvas::{Sheet, draw, properties};
use super::ink::*;
use super::screens::{self, Screen};
use super::sound::Volume;

/// Room for the menu's shadow.
const AROUND: f32 = 26.0;
const OPENS: f32 = 0.22;
const CLOSES: f32 = 0.11;
/// Until everything on a page has arrived.
const ARRIVED: f32 = 1.1;
/// The menu's things come in quicker than the pages'.
const HURRY: f32 = 2.4;
const BACK: Paint = [0.067, 0.067, 0.075, 1.0];
/// Nothing yet, for the first sheet.
const NO_POSE: Pose = Pose { width: 0.0, height: 0.0, radius: 0.0, shoulder: 0.0, gap: 0.0 };
const NO_AREA: RECT = RECT { left: 0, top: 0, right: 0, bottom: 0 };

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Move(i32, i32),
    Down(i32, i32),
    Up(i32, i32),
    Leave,
    /// The title bar was taken hold of.
    Grab,
    Key(u16),
    /// Another window is in front now.
    Behind,
    Close,
    Paint,
    /// On a screen with another scale, where it should be this large.
    Scaled(u32, [i32; 4]),
}

thread_local! {
    static EVENTS: RefCell<Vec<(isize, Event)>> = const { RefCell::new(Vec::new()) };
}

pub fn take_events() -> Vec<(HWND, Event)> {
    EVENTS.take().into_iter().map(|(w, e)| (HWND(w as *mut _), e)).collect()
}

extern "system" fn procedure(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let note = |e| EVENTS.with_borrow_mut(|list| list.push((window.0 as isize, e)));
    let (x, y) = (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
    match message {
        WM_MOUSEMOVE => {
            let mut t = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: window,
                ..Default::default()
            };
            let _ = unsafe { TrackMouseEvent(&mut t) };
            note(Event::Move(x, y));
        }
        WM_MOUSELEAVE => note(Event::Leave),
        // Windows would wait inside until it's let go, and the island with it
        WM_NCLBUTTONDOWN if w.0 as u32 == HTCAPTION => {
            unsafe { SetCapture(window) };
            note(Event::Grab);
        }
        WM_LBUTTONDOWN => {
            unsafe { SetCapture(window) };
            note(Event::Down(x, y));
        }
        WM_LBUTTONUP => {
            note(Event::Up(x, y));
            let _ = unsafe { ReleaseCapture() };
        }
        WM_KEYDOWN => note(Event::Key(w.0 as u16)),
        WM_ACTIVATE if w.0 & 0xFFFF == 0 => note(Event::Behind),
        WM_CLOSE => note(Event::Close),
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let _ = unsafe { ValidateRect(Some(window), None) };
            note(Event::Paint);
        }
        WM_DPICHANGED => {
            let r = unsafe { *(l.0 as *const RECT) };
            note(Event::Scaled(w.0 as u32 & 0xFFFF, [r.left, r.top, r.right, r.bottom]));
        }
        _ => return unsafe { DefWindowProcW(window, message, w, l) },
    }
    LRESULT(0)
}

fn make(title: &str, style: WINDOW_STYLE, extra: WINDOW_EX_STYLE, r: RECT) -> Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?;
        let class = w!("IslandPanel");
        // the second time it's already there
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(procedure),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class,
            ..Default::default()
        });
        CreateWindowExW(
            extra,
            PCWSTR(class.as_ptr()),
            &HSTRING::from(title),
            style,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            None,
            None,
            Some(instance.into()),
            None,
        )
    }
}

/// Everything needed to draw into one window.
struct Easel {
    factory: ID2D1Factory,
    ink: Ink,
    target: Option<ID2D1DCRenderTarget>,
    sheet: Sheet,
    scale: f32,
}

impl Easel {
    /// `wide` and `high` are in units.
    fn new(wide: f32, high: f32, scale: f32) -> Result<Self> {
        let factory: ID2D1Factory =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let ink = Ink::new(&factory)?;
        let sheet = Sheet::new(Self::pixels(wide, high, scale))?;
        Ok(Self { factory, ink, target: None, sheet, scale })
    }

    fn pixels(wide: f32, high: f32, scale: f32) -> SIZE {
        let px = |v: f32| (v * scale).round() as i32;
        SIZE { cx: px(wide), cy: px(high) }
    }

    fn all(&self) -> RECT {
        RECT { right: self.sheet.size.cx, bottom: self.sheet.size.cy, ..NO_AREA }
    }

    fn draw(
        &mut self,
        mut with: impl FnMut(&mut Ink, &ID2D1RenderTarget, f32) -> Result<()>,
    ) -> Result<()> {
        let mut tried = false;
        loop {
            let target = match &self.target {
                Some(t) => t.clone(),
                None => {
                    let t = unsafe { self.factory.CreateDCRenderTarget(&properties())? };
                    self.target.insert(t).clone()
                }
            };
            let (all, scale) = (self.all(), self.scale);
            let ink = &mut self.ink;
            match draw(&target, &self.sheet, all, |t| with(ink, t, scale)) {
                // the graphics driver restarted: start over once
                Err(e) if e.code() == D2DERR_RECREATE_TARGET && !tried => {
                    self.target = None;
                    self.ink.forget();
                    tried = true;
                }
                Err(e) => return Err(e),
                Ok(()) => {
                    self.sheet.avoid_holes(all);
                    return Ok(());
                }
            }
        }
    }
}

mod sign {
    pub const CLOCK: char = '\u{E916}';
    pub const CUP: char = '\u{EC32}';
    pub const HIDE: char = '\u{ED1A}';
    pub const SHOW: char = '\u{E7B3}';
    pub const GEAR: char = '\u{E713}';
    pub const POWER: char = '\u{E7E8}';
    pub const OPEN: char = '\u{E8A7}';
    pub const FOLDER: char = '\u{E8B7}';
    pub const COPY: char = '\u{E8C8}';
    pub const CROSS: char = '\u{E711}';
    pub const LOOK: char = '\u{E771}';
    pub const MUSIC: char = '\u{E8D6}';
    pub const SHELF: char = '\u{E7B8}';
    pub const PLAYER: char = '\u{E768}';
    pub const COLOURS: char = '\u{E790}';
    pub const BARS: char = '\u{E9D9}';
    pub const APPS: char = '\u{E71D}';
    pub const TITLES: char = '\u{E8D2}';
    pub const UPDATES: char = '\u{E896}';
}

pub struct MenuWindow {
    pub window: HWND,
    easel: Easel,
    menu: Menu,
    at: POINT,
    /// Where it grows from: its corner at the pointer, as a part of its size.
    corner: (f32, f32),
    opened: Instant,
    closing: Option<Instant>,
    /// Who had the keyboard.
    before: HWND,
    hover: Option<usize>,
    pressed: bool,
    /// The button that opened it was let go.
    armed: bool,
    motion: bool,
    dirty: bool,
}

impl MenuWindow {
    /// At the pointer.
    pub fn open(menu: Menu, motion: bool) -> Result<Self> {
        let (x, y) = screens::pointer().unwrap_or_default();
        let screen = screens::at(x, y);
        let (area, scale) = screen.map_or(([0, 0, 1 << 20, 1 << 20], 1.0), |s| (s.area, s.scale));
        let easel = Easel::new(MENU + 2.0 * AROUND, menu.height + 2.0 * AROUND, scale)?;
        let px = |v: f32| (v * scale).round() as i32;
        let (wide, high) = (px(MENU), px(menu.height));
        // on the other side of the pointer where there's no room
        let (left, up) = (x + wide > area[2], y + high > area[3]);
        let at = POINT {
            x: (if left { x - wide } else { x }).max(area[0]) - px(AROUND),
            y: (if up { y - high } else { y }).max(area[1]) - px(AROUND),
        };
        let extra = WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;
        let window = make("Island menu", WS_POPUP, extra, NO_AREA)?;
        let mut m = Self {
            window,
            easel,
            menu,
            at,
            corner: (left as u8 as f32, up as u8 as f32),
            opened: Instant::now(),
            closing: None,
            before: unsafe { GetForegroundWindow() },
            hover: None,
            pressed: false,
            armed: false,
            motion,
            dirty: true,
        };
        m.frame()?;
        unsafe {
            let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
            // above the island, which is on top of everything too
            let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
            let _ = SetWindowPos(window, Some(HWND_TOP), 0, 0, 0, 0, keep);
            // so the arrow keys work, and a click elsewhere closes it
            let _ = SetForegroundWindow(window);
        }
        Ok(m)
    }

    fn find(&self, x: i32, y: i32) -> Option<usize> {
        let unit = |v: i32| v as f32 / self.easel.scale - AROUND;
        self.menu.hit(unit(x), unit(y))
    }

    pub fn handle(&mut self, e: Event) -> Option<Act> {
        if self.closing.is_some() {
            return None;
        }
        self.dirty = true;
        match e {
            Event::Move(x, y) => self.hover = self.find(x, y),
            Event::Leave => self.hover = None,
            Event::Down(..) => self.pressed = true,
            Event::Up(x, y) => {
                self.pressed = false;
                return self.choose(self.find(x, y));
            }
            Event::Key(k) => match VIRTUAL_KEY(k) {
                VK_DOWN | VK_RIGHT | VK_TAB => self.hover = self.menu.after(self.hover, false),
                VK_UP | VK_LEFT => self.hover = self.menu.after(self.hover, true),
                VK_RETURN | VK_SPACE => return self.choose(self.hover),
                VK_ESCAPE => self.close(true),
                _ => {}
            },
            // the keyboard can go back and forth while it opens
            Event::Behind if self.opened.elapsed() < Duration::from_millis(300) => {}
            Event::Behind => self.close(false),
            Event::Close => self.close(true),
            Event::Grab | Event::Paint | Event::Scaled(..) => {}
        }
        None
    }

    fn choose(&mut self, i: Option<usize>) -> Option<Act> {
        let act = self.menu.act(i?)?;
        // the settings take the keyboard themselves
        self.close(act != Act::Settings);
        Some(act)
    }

    /// The island takes no activation, so a press on it doesn't tell the menu.
    fn watch_buttons(&mut self) {
        // also true for a click that's over already
        let down = |k: VIRTUAL_KEY| unsafe { GetAsyncKeyState(k.0 as i32) } != 0;
        let any = down(VK_LBUTTON) || down(VK_RBUTTON) || down(VK_MBUTTON);
        if any && self.armed && self.closing.is_none() {
            let (x, y) = screens::pointer().unwrap_or_default();
            let unit = |v: i32| v as f32 / self.easel.scale - AROUND;
            let (x, y) = (unit(x - self.at.x), unit(y - self.at.y));
            if x < 0.0 || y < 0.0 || x > MENU || y > self.menu.height {
                self.close(true);
            }
        }
        self.armed |= !any;
    }

    pub fn close(&mut self, give_back: bool) {
        self.closing = Some(Instant::now());
        unsafe {
            if give_back && GetForegroundWindow() == self.window && !self.before.is_invalid() {
                let _ = SetForegroundWindow(self.before);
            }
        }
    }

    /// Whether it still moves, or `None` when it's gone.
    pub fn frame(&mut self) -> Result<Option<bool>> {
        self.watch_buttons();
        let age = if self.motion { self.opened.elapsed().as_secs_f32() } else { 9.0 };
        let gone = match self.closing {
            Some(at) if self.motion => at.elapsed().as_secs_f32() / CLOSES,
            Some(_) => 1.0,
            None => 0.0,
        };
        if gone >= 1.0 {
            return Ok(None);
        }
        let moving = gone > 0.0 || age * HURRY < ARRIVED || self.closing.is_some();
        if moving || self.dirty {
            self.dirty = false;
            self.draw(age)?;
            let seen = ease(DECEL, age / OPENS) * (1.0 - ease(ACCEL, gone));
            self.easel.sheet.give_to(self.window, self.at, None, (seen * 255.0) as u8)?;
        }
        Ok(Some(moving))
    }

    fn draw(&mut self, age: f32) -> Result<()> {
        let (menu, hover, pressed, corner) = (&self.menu, self.hover, self.pressed, self.corner);
        self.easel.draw(|ink, t, scale| {
            let zoom = 0.92 + 0.08 * ease(DECEL, age / OPENS);
            let (wide, high) = (MENU, menu.height);
            let world = then(
                stretch(
                    zoom,
                    AROUND + wide * corner.0 * (1.0 - zoom),
                    AROUND + high * corner.1 * (1.0 - zoom),
                ),
                stretch(scale, 0.0, 0.0),
            );
            let mut pen = Pen::new(ink, t, world, age * HURRY)?;
            for i in 1..=9 {
                let by = i as f32 * 2.4;
                let r = rect(-by, 5.0 - by, wide + by, high + 5.0 + by);
                pen.rounded([0.0, 0.0, 0.0, 0.04], r, 15.0 + by);
            }
            let r = rect(0.0, 0.0, wide, high);
            pen.rounded(BACK, r, 15.0);
            pen.line_box(r, 15.0, 1.0, [1.0, 1.0, 1.0, 0.1]);
            for (i, (row, a)) in menu.rows.iter().enumerate() {
                pen.arrive(i);
                let over = hover == Some(i);
                let give = if over && pressed { 1.0 } else { 0.0 };
                let r = rect(a.left + give, a.top + give, a.right - give, a.bottom - give);
                match row {
                    Row::Title(words) => {
                        let r = rect(a.left + 12.0, a.top, a.right, a.bottom);
                        pen.text(words, &pen.ink.texts.time, GREY, r);
                    }
                    Row::Chip(_, words) => {
                        let c = if over { full(PEACH) } else { TILE };
                        pen.rounded(c, r, 10.0);
                        let c = if over { DARK } else { WHITE };
                        pen.text(words, &pen.ink.texts.label, c, r);
                    }
                    Row::Item(act, words) => {
                        if over {
                            pen.rounded(GROOVE, r, 10.0);
                        }
                        let sign = match act {
                            Act::StopTimer | Act::Timer(_) => sign::CLOCK,
                            Act::Awake(_) => sign::CUP,
                            Act::Hide => sign::HIDE,
                            Act::ShowAgain => sign::SHOW,
                            Act::Settings => sign::GEAR,
                            Act::Quit => sign::POWER,
                            Act::Open => sign::OPEN,
                            Act::ShowInFolder => sign::FOLDER,
                            Act::Copy | Act::Convert(_) => sign::COPY,
                            Act::Remove => sign::CROSS,
                        };
                        let y = (a.top + a.bottom) / 2.0;
                        pen.sign(sign, true, if over { WHITE } else { GREY }, a.left + 21.0, y);
                        let r = rect(a.left + 42.0, a.top, a.right - 8.0, a.bottom);
                        pen.text(words, &pen.ink.texts.artist, WHITE, r);
                    }
                    Row::Line => {
                        let y = (a.top + a.bottom) / 2.0;
                        pen.rounded(
                            TILE,
                            rect(a.left + 10.0, y - 0.5, a.right - 10.0, y + 0.5),
                            0.0,
                        );
                    }
                }
            }
            pen.settle();
            Ok(())
        })
    }
}

impl Drop for MenuWindow {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

/// How things are, for the settings window to show.
#[derive(Clone, Debug, PartialEq)]
pub struct Facts {
    pub settings: Settings,
    /// It starts with Windows.
    pub starts: bool,
    pub screens: Vec<Screen>,
    /// The one the island is on.
    pub screen: usize,
    /// The apps that play, by name, and whether they count.
    pub apps: Vec<(String, bool)>,
    pub icons: Vec<Option<Emblem>>,
    pub palette: [Colour; 4],
    /// Only while a page that shows it is open.
    pub playing: Option<Playing>,
    pub volume: Option<Volume>,
    /// How it's going with new versions, and what a click does about it.
    pub update: (String, &'static str),
}

impl Facts {
    fn counts(&self) -> Counts {
        let (screens, timers) = (self.screens.len(), self.settings.timers.len());
        Counts { screens, timers, apps: self.apps.len() }
    }
}

/// What was asked for in the settings window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    Click(Part),
    Dial(Dial, f32),
    /// The bar was let go.
    Set(Dial),
    Close,
}

struct Marks {
    section: Glide,
    look: Glide,
    colours: Glide,
    screen: Glide,
    paused: Glide,
    titles: Glide,
    updates: Glide,
    own: Glide,
    amount: Glide,
    below: Glide,
    who: Glide,
    switches: [Glide; Toggle::COUNT],
    apps: [Glide; LISTED],
}

impl Marks {
    fn all(&mut self) -> impl Iterator<Item = &mut Glide> {
        let Self {
            section,
            look,
            colours,
            screen,
            paused,
            titles,
            updates,
            own,
            amount,
            below,
            who,
            switches,
            apps,
        } = self;
        [section, look, colours, screen, paused, titles, updates, own, amount, below, who]
            .into_iter()
            .chain(switches)
            .chain(apps)
    }

    fn aim(&mut self, section: Section, f: &Facts) {
        let s = &f.settings;
        self.section.aim(section as usize as f32);
        self.look.aim(s.look as usize as f32);
        self.colours.aim(s.colours as usize as f32);
        self.screen.aim(f.screen as f32);
        self.paused.aim(s.paused as usize as f32);
        self.titles.aim(s.titles.when as usize as f32);
        self.updates.aim(s.updates as usize as f32);
        self.own.aim(s.own_volume as u8 as f32);
        self.amount.aim(s.bars.amount as usize as f32);
        self.below.aim(s.bars.below as u8 as f32);
        self.who.aim(s.apps.who as usize as f32);
        for t in Toggle::all() {
            let on = if t == Toggle::Start { f.starts } else { t.of(s) };
            self.switches[t.slot()].aim(on as u8 as f32);
        }
        for (g, (_, on)) in self.apps.iter_mut().zip(&f.apps) {
            g.aim(*on as u8 as f32);
        }
    }
}

pub struct SettingsWindow {
    pub window: HWND,
    easel: Easel,
    section: Section,
    since: Instant,
    marks: Marks,
    hover: Option<Touch>,
    held: Option<Touch>,
    /// Where the pointer holds the window by its title bar.
    grab: Option<(i32, i32)>,
    flowed: f32,
    last: Instant,
    seen: Option<Facts>,
    motion: bool,
    dirty: bool,
}

impl SettingsWindow {
    /// In the middle of the screen.
    pub fn open(screen: &Screen, icon: HICON, facts: &Facts, motion: bool) -> Result<Self> {
        let scale = screen.scale;
        let easel = Easel::new(WIDE, HIGH, scale)?;
        let size = easel.sheet.size;
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut r = RECT { right: size.cx, bottom: size.cy, ..NO_AREA };
        let dpi = (scale * 96.0).round() as u32;
        unsafe { AdjustWindowRectExForDpi(&mut r, style, false, WS_EX_APPWINDOW, dpi)? };
        let (wide, high) = (r.right - r.left, r.bottom - r.top);
        let left = (screen.area[0] + screen.area[2] - wide) / 2;
        let top = (screen.area[1] + screen.area[3] - high) / 2;
        let r = RECT { left, top, right: left + wide, bottom: top + high };
        let window = make("Island settings", style, WS_EX_APPWINDOW, r)?;
        unsafe {
            for kind in [ICON_SMALL, ICON_BIG] {
                let (kind, icon) = (WPARAM(kind as usize), LPARAM(icon.0 as isize));
                SendMessageW(window, WM_SETICON, Some(kind), Some(icon));
            }
            // older Windows doesn't know these, and keeps its usual frame
            let dark = BOOL::from(true);
            let set = |what, value: *const _, size| {
                let _ = DwmSetWindowAttribute(window, what, value, size);
            };
            set(DWMWA_USE_IMMERSIVE_DARK_MODE, &raw const dark as *const _, 4);
            let byte = |v: f32| (v * 255.0).round() as u32;
            let c = COLORREF(byte(BACK[2]) << 16 | byte(BACK[1]) << 8 | byte(BACK[0]));
            set(DWMWA_CAPTION_COLOR, &raw const c as *const _, 4);
        }
        let rest = Glide::resting;
        let mut marks = Marks {
            section: rest(0.0),
            look: rest(0.0),
            colours: rest(0.0),
            screen: rest(0.0),
            paused: rest(0.0),
            titles: rest(0.0),
            updates: rest(0.0),
            own: rest(0.0),
            amount: rest(0.0),
            below: rest(0.0),
            who: rest(0.0),
            switches: [rest(0.0); Toggle::COUNT],
            apps: [rest(0.0); LISTED],
        };
        marks.aim(Section::Look, facts);
        marks.all().for_each(Glide::jump);
        let mut s = Self {
            window,
            easel,
            section: Section::Look,
            since: Instant::now(),
            marks,
            hover: None,
            held: None,
            grab: None,
            flowed: 20.0,
            last: Instant::now(),
            seen: None,
            motion,
            dirty: true,
        };
        s.frame(facts)?;
        unsafe {
            let _ = ShowWindow(window, SW_SHOW);
        }
        s.to_front();
        Ok(s)
    }

    pub fn shows_player(&self) -> bool {
        matches!(self.section, Section::Player | Section::Bars)
    }

    pub fn to_front(&self) {
        unsafe {
            if IsIconic(self.window).as_bool() {
                let _ = ShowWindow(self.window, SW_RESTORE);
            }
            let _ = SetForegroundWindow(self.window);
        }
    }

    fn find(&self, x: i32, y: i32) -> Option<Touch> {
        let f = self.seen.as_ref()?;
        let unit = |v: i32| v as f32 / self.easel.scale;
        touch(self.section, f.counts(), unit(x), unit(y))
    }

    pub fn handle(&mut self, e: Event) -> Result<Option<Wish>> {
        self.dirty = true;
        Ok(match e {
            Event::Grab => {
                let mut r = NO_AREA;
                unsafe { GetWindowRect(self.window, &mut r)? };
                self.grab = screens::pointer().map(|(x, y)| (x - r.left, y - r.top));
                None
            }
            Event::Move(..) if self.grab.is_some() => {
                if let (Some((dx, dy)), Some((x, y))) = (self.grab, screens::pointer()) {
                    let keep = SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
                    unsafe { SetWindowPos(self.window, None, x - dx, y - dy, 0, 0, keep)? };
                }
                None
            }
            Event::Move(x, y) => {
                self.hover = self.find(x, y);
                let Some(Touch::Dial(d, _)) = self.held else { return Ok(None) };
                let track = dials(self.section).into_iter().find(|(o, _)| *o == d);
                track.map(|(_, t)| Wish::Dial(d, t.along(x as f32 / self.easel.scale)))
            }
            Event::Leave => {
                self.hover = None;
                None
            }
            Event::Down(x, y) => {
                self.held = self.find(x, y);
                match self.held {
                    Some(Touch::Dial(d, part)) => Some(Wish::Dial(d, part)),
                    _ => None,
                }
            }
            Event::Up(..) if self.grab.take().is_some() => None,
            Event::Up(x, y) => match self.held.take() {
                Some(Touch::Dial(d, _)) => Some(Wish::Set(d)),
                Some(Touch::Part(p)) if self.find(x, y) == Some(Touch::Part(p)) => {
                    if let Part::Section(s) = p {
                        if s != self.section {
                            (self.section, self.since) = (s, Instant::now());
                        }
                        None
                    } else {
                        Some(Wish::Click(p))
                    }
                }
                _ => None,
            },
            Event::Key(k) if VIRTUAL_KEY(k) == VK_ESCAPE => Some(Wish::Close),
            Event::Close => Some(Wish::Close),
            Event::Scaled(dpi, r) => {
                self.easel.scale = dpi as f32 / 96.0;
                self.easel.sheet = Sheet::new(Easel::pixels(WIDE, HIGH, self.easel.scale))?;
                let flags = SWP_NOZORDER | SWP_NOACTIVATE;
                let (wide, high) = (r[2] - r[0], r[3] - r[1]);
                let _ = unsafe { SetWindowPos(self.window, None, r[0], r[1], wide, high, flags) };
                None
            }
            Event::Key(_) | Event::Behind | Event::Paint => None,
        })
    }

    /// Whether it's still moving, and whether its colours flow.
    pub fn frame(&mut self, facts: &Facts) -> Result<(bool, bool)> {
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        if unsafe { IsIconic(self.window) }.as_bool() {
            return Ok((false, false));
        }
        self.marks.aim(self.section, facts);
        if !self.motion {
            self.marks.all().for_each(Glide::jump);
        }
        self.marks.all().for_each(|g| g.step(dt.min(0.05)));
        let age = if self.motion { self.since.elapsed().as_secs_f32() } else { 9.0 };
        let moving = age < ARRIVED || self.marks.all().any(|g| g.moving());
        let coloured = matches!(self.section, Section::Colours | Section::Player)
            && facts.settings.colours == Colours::Flow;
        // the bars dance even when nothing plays, so there's something to judge
        let glides = self.section == Section::Titles && facts.settings.titles.when != When::Never;
        let flows = self.motion && (coloured || glides || self.section == Section::Bars);
        if flows {
            self.flowed = (self.flowed + dt.min(0.1) * facts.settings.speed) % 10_000.0;
        }
        if moving || flows || self.dirty || self.seen.as_ref() != Some(facts) {
            self.dirty = false;
            self.seen = Some(facts.clone());
            self.draw(facts, age)?;
            unsafe {
                let (size, dc) = (self.easel.sheet.size, GetDC(Some(self.window)));
                let from = Some(self.easel.sheet.dc);
                let _ = BitBlt(dc, 0, 0, size.cx, size.cy, from, 0, 0, SRCCOPY);
                ReleaseDC(Some(self.window), dc);
            }
        }
        Ok((moving, flows))
    }

    fn draw(&mut self, f: &Facts, age: f32) -> Result<()> {
        let frame = Frame {
            section: self.section,
            marks: &self.marks,
            hover: self.hover,
            held: self.held,
            flowed: self.flowed,
            time: if self.motion { self.since.elapsed().as_secs_f64() } else { 0.0 },
        };
        self.easel.draw(|ink, t, scale| frame.draw(f, age, ink, t, scale))
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

/// One picture of the settings window.
struct Frame<'a> {
    section: Section,
    marks: &'a Marks,
    hover: Option<Touch>,
    held: Option<Touch>,
    flowed: f32,
    /// Seconds since this page came up.
    time: f64,
}

impl Frame<'_> {
    fn over(&self, p: Part) -> bool {
        self.hover == Some(Touch::Part(p)) && self.held.is_none_or(|h| h == Touch::Part(p))
    }

    fn draw(
        &self,
        f: &Facts,
        age: f32,
        ink: &mut Ink,
        t: &ID2D1RenderTarget,
        scale: f32,
    ) -> Result<()> {
        // where the colours show, from the top left to the bottom right
        let area = match self.section {
            Section::Player => rect(LEFT, 66.0, RIGHT, 220.0),
            _ => rect(LEFT, 66.0, RIGHT, 176.0),
        };
        let coloured = matches!(self.section, Section::Colours | Section::Player);
        let set = &f.settings;
        let world = stretch(scale, 0.0, 0.0);
        let on = (2.0 - self.marks.colours.now()).clamp(0.0, 1.0);
        let preview = if coloured && on > 0.0 {
            let (wide, high) = (area.right - area.left, area.bottom - area.top);
            let time = if set.colours == Colours::Still { 20.0 } else { self.flowed };
            let flow = Flow { colours: f.palette, time, strength: set.strength, waves: set.waves };
            Some(ink.flow_brush(t, flow, (wide, high), (area.left, area.top), on)?)
        } else {
            None
        };
        if self.section == Section::Apps {
            ink.collect_icons(t, &f.icons)?;
        }
        let mut pen = Pen::new(ink, t, world, age)?;
        let texts = &pen.ink.texts;
        pen.rounded(BACK, rect(-1.0, -1.0, WIDE + 1.0, HIGH + 1.0), 0.0);
        pen.text("Island", &texts.title, WHITE, rect(26.0, 18.0, 168.0, 48.0));
        let list = parts(self.section, f.counts());
        let place = |p: Part| list.iter().find(|(o, _)| *o == p).map(|(_, a)| *a);

        // the names of the pages
        if let (Some(a), Some(b)) =
            (place(Part::Section(Section::Look)), place(Part::Section(Section::Songs)))
        {
            let along = (b.top - a.top) * self.marks.section.now();
            pen.rounded(GROOVE, rect(a.left, a.top + along, a.right, a.bottom + along), 11.0);
        }
        for s in Section::ALL {
            let Some(a) = place(Part::Section(s)) else { continue };
            if self.over(Part::Section(s)) && s != self.section {
                pen.rounded(TILE, of(a), 11.0);
            }
            let sign = match s {
                Section::Look => sign::LOOK,
                Section::Songs => sign::MUSIC,
                Section::Titles => sign::TITLES,
                Section::Colours => sign::COLOURS,
                Section::Bars => sign::BARS,
                Section::Player => sign::PLAYER,
                Section::Apps => sign::APPS,
                Section::Shelf => sign::SHELF,
                Section::General => sign::GEAR,
                Section::Updates => sign::UPDATES,
            };
            let c = if s == self.section { WHITE } else { GREY };
            pen.sign(sign, false, c, a.left + 19.0, a.middle().1);
            let r = rect(a.left + 38.0, a.top, a.right - 4.0, a.bottom);
            pen.text(s.name(), &texts.artist, c, r);
        }
        let foot = rect(LEFT, HIGH - 36.0, RIGHT, HIGH - 14.0);
        pen.text("Changes apply right away.", &texts.time, FAINT, foot);

        pen.arrive(0);
        let title = rect(LEFT, 14.0, RIGHT, 52.0);
        pen.text(self.section.name(), &texts.heading, WHITE, title);

        let toggle = |pen: &mut Pen, i: usize, t: Toggle, words: &str, about: &str| {
            let Some(a) = place(Part::Toggle(t)) else { return };
            pen.arrive(i);
            let over = self.over(Part::Toggle(t));
            pen.rounded(if over { GROOVE } else { TILE }, of(a), 13.0);
            let (left, right) = (a.left + 16.0, a.right - 62.0);
            pen.text(
                words,
                &texts.small_title,
                WHITE,
                rect(left, a.top + 4.0, right, a.top + 25.0),
            );
            pen.text(about, &texts.time, GREY, rect(left, a.top + 23.0, right, a.bottom - 4.0));
            pen.switch(self.marks.switches[t.slot()].now(), a.right - 14.0, a.middle().1);
        };
        let colours = |pen: &Pen| {
            pen.rounded(full(island::flow::BLACK), area, 18.0);
            if let Some(brush) = &preview {
                unsafe { brush.SetOpacity(pen.see) };
                let round = D2D1_ROUNDED_RECT { rect: area, radiusX: 18.0, radiusY: 18.0 };
                unsafe { t.FillRoundedRectangle(&round, brush) };
            }
        };
        // a few to choose from, with a word above them
        let choose = |pen: &mut Pen, i: usize, all: &[Part], names: &[&str], at: f32| {
            let cells: Vec<_> = all.iter().filter_map(|p| place(*p)).collect();
            pen.arrive(i);
            pen.choices(&cells, names, at, |i| self.over(all[i]));
        };
        let label = |pen: &Pen, words: &str, y: f32| {
            pen.text(words, &texts.artist, GREY, rect(LEFT + 2.0, y, RIGHT, y + 24.0));
        };
        let small = |pen: &Pen, part: Part, words: &str, on: f32, room: f32| {
            let Some(a) = place(part) else { return };
            pen.rounded(if self.over(part) { GROOVE } else { TILE }, of(a), 13.0);
            let r = rect(a.left + 14.0 + room, a.top, a.right - 50.0, a.bottom);
            pen.text(words, &texts.artist, WHITE, r);
            pen.switch(on, a.right - 12.0, a.middle().1);
        };
        // something to do, with a button at its right end
        let row = |pen: &mut Pen, i: usize, part: Part, words: &str, about: &str, go: &str| {
            let Some(a) = place(part) else { return };
            pen.arrive(i);
            let r = rect(LEFT, a.top - 7.0, RIGHT, a.bottom + 7.0);
            pen.rounded(TILE, r, 13.0);
            let mut left = LEFT + 16.0;
            if part == Part::Check {
                // the island's own icon
                pen.rounded(full(PEACH), rect(left, r.top + 9.0, left + 28.0, r.top + 37.0), 7.0);
                let lip = rect(left + 6.0, r.top + 9.0, left + 22.0, r.top + 19.0);
                pen.rounded(full(island::flow::BLACK), lip, 4.0);
                left += 40.0;
            }
            let right = a.left - 8.0;
            let top = rect(left, r.top + 4.0, right, r.top + 25.0);
            pen.text(words, &texts.small_title, WHITE, top);
            let below = rect(left, r.top + 23.0, right, r.bottom - 4.0);
            pen.text(about, &texts.time, GREY, below);
            let over = self.over(part);
            pen.rounded(if over { full(PEACH) } else { GROOVE }, of(a), 11.0);
            pen.text(go, &texts.label, if over { DARK } else { WHITE }, of(a));
        };
        let mut shown = 0.0;
        match self.section {
            Section::Look => {
                for (i, (look, words)) in
                    [(Look::Edge, "Grows from the edge"), (Look::Floating, "Floats")]
                        .into_iter()
                        .enumerate()
                {
                    let Some(a) = place(Part::Look(look)) else { continue };
                    pen.arrive(1 + i);
                    let over = self.over(Part::Look(look));
                    pen.rounded(if over { GROOVE } else { TILE }, of(a), 14.0);
                    let near = 1.0 - (self.marks.look.now() - i as f32).abs().min(1.0);
                    pen.line_box(of(a), 14.0, 1.6, thin(full(PEACH), near));
                    pen.small_screen(look, a.middle().0, a.top + 16.0);
                    let r = rect(a.left, a.bottom - 32.0, a.right, a.bottom - 8.0);
                    pen.text(words, &texts.label, WHITE, r);
                }
                let about = "Otherwise they come out at the bottom edge";
                toggle(&mut pen, 5, Toggle::Tabs, "Always show the tabs", about);
                if f.screens.len() > 1 {
                    pen.arrive(6);
                    let cells: Vec<_> =
                        (0..f.screens.len()).filter_map(|i| place(Part::Screen(i))).collect();
                    let names: Vec<_> = (0..cells.len())
                        .map(|i| {
                            let main = if f.screens[i].main { " (main)" } else { "" };
                            format!("{}{main}", i + 1)
                        })
                        .collect();
                    let names: Vec<_> = names.iter().map(String::as_str).collect();
                    let y = cells[0].middle().1;
                    let r = rect(LEFT + 2.0, y - 12.0, LEFT + 96.0, y + 12.0);
                    pen.text("Screen", &texts.artist, WHITE, r);
                    let at = self.marks.screen.now().min(cells.len() as f32 - 1.0);
                    pen.choices(&cells, &names, at, |i| self.over(Part::Screen(i)));
                }
            }
            Section::Songs => {
                let about = "Without this, only when you open the island";
                toggle(&mut pen, 1, Toggle::Song, "Show the song while it plays", about);
                let about = "Cover and title, even if the song is hidden otherwise";
                toggle(&mut pen, 2, Toggle::Peek, "Show a new song for a moment", about);
                let all = [Paused::Leaves, Paused::Lingers, Paused::Stays].map(Part::Paused);
                let names = ["Leaves", "Waits 8 seconds", "Stays"];
                choose(&mut pen, 4, &all, &names, self.marks.paused.now());
                label(&pen, "A song you pause", 192.0);
                let all = [false, true].map(Part::Own);
                let names = ["The PC", "The app that plays"];
                choose(&mut pen, 5, &all, &names, self.marks.own.now());
                label(&pen, "Scrolling changes the volume of", 280.0);
            }
            Section::Titles => {
                pen.arrive(1);
                pen.rounded(full(island::flow::BLACK), area, 18.0);
                let (words, room) = ("A title that is much too long to fit in here", 171.0);
                let wide = pen.ink.measure(words);
                let left = (area.left + area.right - room) / 2.0;
                let r = rect(left, area.top + 45.0, left + room, area.top + 65.0);
                let glides = set.titles.when != When::Never && self.time > 0.0;
                // here it comes round again soon, or there'd be nothing to judge
                let ride = Ride { wide, pace: set.titles.pace, first: 1.0, again: Some(1.5) };
                let slide = ride.at(self.time, None).0;
                let slide = glides.then_some(slide);
                pen.name(words, &texts.small_title, WHITE, r, slide)?;
                let all = [When::Never, When::Once, When::Every].map(Part::Titles);
                let names = ["Stay put", "Glide by once", "Again and again"];
                choose(&mut pen, 2, &all, &names, self.marks.titles.now());
                pen.arrive(5);
                let about = match set.titles.when {
                    When::Never => "What doesn’t fit ends in dots.",
                    When::Once => "Once for each new song, then they rest.",
                    When::Every => "The title rests this long before it glides by again.",
                };
                pen.text(about, &texts.time, GREY, rect(LEFT + 2.0, 308.0, RIGHT, 330.0));
            }
            Section::Colours => {
                pen.arrive(1);
                colours(&pen);
                pen.text("The cover’s colours, behind the song", &texts.label, WHITE, area);
                let all = [Colours::Flow, Colours::Still, Colours::Off].map(Part::Colours);
                let names = ["Flowing", "Still", "Off"];
                choose(&mut pen, 2, &all, &names, self.marks.colours.now());
            }
            Section::Bars => {
                pen.arrive(1);
                pen.rounded(full(island::flow::BLACK), area, 18.0);
                let (small, large) = set.bars.amount.counts();
                let (accent, row) = match &f.playing {
                    Some(p) => (p.what.accent, p.wave.clone()),
                    None => (PEACH, spread(&wave(self.flowed as f64, 0.95), large)),
                };
                let y = area.top + 55.0;
                let r = rect(LEFT + 36.0, y - 27.0, LEFT + 250.0, y + 27.0);
                pen.bars(&row, r, set.bars.below, full(accent));
                let r = rect(RIGHT - 104.0, y - 17.0, RIGHT - 52.0, y + 17.0);
                pen.bars(&spread(&row, small), r, set.bars.below, full(accent));
                let all = [Amount::Few, Amount::Normal, Amount::Many].map(Part::Amount);
                let names = ["Few", "Some", "Many"];
                choose(&mut pen, 2, &all, &names, self.marks.amount.now());
                let all = [false, true].map(Part::Below);
                let names = ["From the middle", "From the bottom"];
                choose(&mut pen, 3, &all, &names, self.marks.below.now());
                pen.arrive(4);
                let about = "Livelier bars also jump to what’s soft in a song.";
                pen.text(about, &texts.time, GREY, rect(LEFT + 2.0, 322.0, RIGHT, 344.0));
            }
            Section::Apps => {
                let all = [Who::All, Who::NoBrowsers, Who::Picked].map(Part::Who);
                let names = ["Every app", "No browsers", "Only picked"];
                choose(&mut pen, 1, &all, &names, self.marks.who.now());
                pen.arrive(2);
                let about = if f.apps.is_empty() {
                    "Play something, and its app shows up here."
                } else {
                    match set.apps.who {
                        Who::All => "Apps you turn off stay off the island.",
                        Who::NoBrowsers => "No videos from the browser, unless you turn it on.",
                        Who::Picked => "Only the ones you turn on. Play something to add its app.",
                    }
                };
                pen.text(about, &texts.time, GREY, rect(LEFT + 2.0, 108.0, RIGHT, 134.0));
                for (i, (name, _)) in f.apps.iter().take(LISTED).enumerate() {
                    pen.arrive(3 + i / 2);
                    small(&pen, Part::App(i), name, self.marks.apps[i].now(), 26.0);
                    let icon = f.icons.get(i).and_then(Option::as_ref);
                    if let (Some(icon), Some(a)) = (icon, place(Part::App(i))) {
                        pen.emblem(icon, a.left + 23.0, a.middle().1, 18.0)?;
                    }
                }
            }
            Section::Player => {
                pen.arrive(1);
                colours(&pen);
                shown = pen.see;
                for (i, (e, words)) in [
                    (Extra::Bars, "Moving bars"),
                    (Extra::Volume, "Volume"),
                    (Extra::Progress, "Progress"),
                    (Extra::Modes, "Shuffle, repeat"),
                    (Extra::Genius, "Genius button"),
                    (Extra::Icon, "App icon"),
                ]
                .into_iter()
                .enumerate()
                {
                    let t = Toggle::Extra(e);
                    pen.arrive(2 + i / 2);
                    small(&pen, Part::Toggle(t), words, self.marks.switches[t.slot()].now(), 0.0);
                }
            }
            Section::Shelf => {
                let about = "They stay in their folder as well";
                toggle(
                    &mut pen,
                    1,
                    Toggle::Screenshots,
                    "Keep new screenshots on the shelf",
                    about,
                );
                let about = "Click a link’s note to open it";
                toggle(&mut pen, 2, Toggle::Copied, "Show copied colours and links", about);
                pen.arrive(3);
                let r = rect(LEFT + 2.0, 184.0, RIGHT, 214.0);
                pen.text("Timers to choose from, in minutes", &texts.artist, WHITE, r);
                for (i, m) in set.timers.iter().take(5).enumerate() {
                    let (Some(a), Some(b)) = (place(Part::Less(i)), place(Part::More(i))) else {
                        continue;
                    };
                    pen.arrive(4 + i);
                    let n = set.timers.len().min(5) as f32;
                    let half = (RIGHT - LEFT - 10.0 * (n - 1.0)) / n / 2.0;
                    let middle = (a.left + b.right) / 2.0;
                    let r = rect(middle - half, 222.0, middle + half, 310.0);
                    pen.rounded(TILE, r, 14.0);
                    let r = rect(middle - half, 230.0, middle + half, 268.0);
                    pen.text(&m.to_string(), &texts.note, WHITE, r);
                    for (part, a, up) in [(Part::Less(i), a, false), (Part::More(i), b, true)] {
                        let c = if self.over(part) { full(PEACH) } else { GROOVE };
                        pen.rounded(c, of(a), 9.0);
                        let c = if self.over(part) { DARK } else { WHITE };
                        let (x, y) = a.middle();
                        pen.line((x - 4.5, y), (x + 4.5, y), 1.7, c);
                        if up {
                            pen.line((x, y - 4.5), (x, y + 4.5), 1.7, c);
                        }
                    }
                }
            }
            Section::General => {
                let about = "So it’s there right after you sign in";
                toggle(&mut pen, 1, Toggle::Start, "Start with Windows", about);
                let about = "A short note when it goes on or off";
                toggle(&mut pen, 2, Toggle::Caps, "Show Caps Lock", about);
                let about = "On the page with the controls";
                toggle(&mut pen, 3, Toggle::Mixer, "A volume for each app", about);
                let about = "It can show how far things are, and ask you something";
                toggle(&mut pen, 4, Toggle::Commands, "Listen to the island command", about);
                for (i, (part, words, about, go)) in [
                    (
                        Part::Guide,
                        "Show me around",
                        "The introduction from the first start",
                        "Show",
                    ),
                    (
                        Part::File,
                        "Settings file",
                        "Everything here as text, and a little more",
                        "Open",
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    row(&mut pen, 5 + i, part, words, about, go);
                }
            }
            Section::Updates => {
                let (about, go) = &f.update;
                let words = format!("Island {}", Version::this());
                row(&mut pen, 1, Part::Check, &words, about, go);
                let about = "Opens the page of this version";
                row(&mut pen, 2, Part::News, "What’s new", about, "Show");
                let all = [Updates::Alone, Updates::Tell, Updates::Off].map(Part::Updates);
                let names = ["Install", "Tell me", "Never look"];
                choose(&mut pen, 3, &all, &names, self.marks.updates.now());
                label(&pen, "When there’s a new version", 200.0);
                pen.arrive(4);
                let about = match set.updates {
                    Updates::Alone => "Installs it by itself while nothing is going on.",
                    Updates::Tell => "A note says so, and a click on it installs it.",
                    Updates::Off => "You can still look for one up here.",
                };
                pen.text(about, &texts.time, GREY, rect(LEFT + 2.0, 268.0, RIGHT, 290.0));
            }
        }
        let moves = (1.0 - self.marks.colours.now()).clamp(0.0, 1.0);
        for (i, (d, track)) in dials(self.section).into_iter().enumerate() {
            pen.arrive(3 + i);
            pen.see *= match d {
                // what's off has nothing to set
                Dial::Strength | Dial::Waves => 0.35 + 0.65 * on,
                Dial::Speed => 0.35 + 0.65 * moves,
                Dial::Glide => 0.35 + 0.65 * self.marks.titles.now().min(1.0),
                Dial::Every => 0.35 + 0.65 * (self.marks.titles.now() - 1.0).max(0.0),
                _ => 1.0,
            };
            let r = rect(LEFT + 2.0, track.y - 12.0, track.left - 8.0, track.y + 12.0);
            let every = format!("Every {:.0} s", set.titles.every);
            let words = if d == Dial::Every { &every } else { d.name() };
            pen.text(words, &texts.artist, WHITE, r);
            let is = |t: Option<Touch>| matches!(t, Some(Touch::Dial(o, _)) if o == d);
            let over = is(self.held) || (self.held.is_none() && is(self.hover));
            pen.groove(track, d.of(set), full(PEACH), over);
        }
        pen.settle();
        if shown > 0.0 {
            let playing =
                Some(f.playing.clone().unwrap_or_else(|| sample(f.palette, set.bars.amount)));
            let volume = f.volume.or(Some(Volume { percent: 60, muted: false }));
            let (extras, below) = (set.extras, set.bars.below);
            let scene = Scene { playing, volume, extras, below, ..Scene::empty(NO_POSE) };
            let high =
                scene.playing.as_ref().map_or(0.0, |p| Page::Player(scene.layout(p)).height());
            const BY: f32 = 0.8;
            let left = (area.left + area.right - WIDTH * BY) / 2.0;
            let top = (area.top + area.bottom - high * BY) / 2.0;
            ink.preview(t, then(stretch(BY, left, top), world), shown, &scene)?;
        }
        Ok(())
    }
}

/// Something to show while nothing plays.
fn sample(palette: [Colour; 4], amount: Amount) -> Playing {
    let timeline = Timeline { position: 0.0, at: 0.0, length: 214.0, rate: 1.0, seekable: true };
    Playing {
        what: Song {
            title: "Your song".into(),
            artist: "And who sings it".into(),
            playing: true,
            previous: true,
            toggle: true,
            next: true,
            timeline: Some(timeline),
            palette,
            cover: None,
            accent: PEACH,
            shuffle: Some(false),
            repeat: Some(Repeat::Off),
            app: String::new(),
        },
        position: 74.0,
        part: 74.0 / 214.0,
        bars: Vec::new(),
        wave: Dance::still().row(0.4, 1.0, amount.counts().1),
        slides: [None; 3],
        fresh: 1.0,
        badge: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use island::marks::Mark;

    fn facts() -> Facts {
        let screen = |main| Screen { name: "x".into(), area: [0, 0, 1920, 1080], scale: 1.0, main };
        Facts {
            settings: Settings::default(),
            starts: true,
            screens: vec![screen(true), screen(false)],
            screen: 0,
            apps: vec![
                ("Spotify".into(), true),
                ("Chrome".into(), false),
                ("Media Player".into(), true),
            ],
            playing: None,
            volume: None,
            update: ("Version 1.3.0 is ready to install".into(), "Install"),
            icons: ["spotify", "", ""].map(|n| Mark::named(n).map(Emblem::Mark)).into(),
            palette: [[1.0, 0.54, 0.36], [0.55, 0.25, 0.75], [0.95, 0.3, 0.5], [0.16, 0.45, 0.75]],
        }
    }

    /// Pictures of the menu and of every page: cargo test panel -- --ignored
    #[test]
    #[ignore]
    fn panel_pictures() {
        std::fs::create_dir_all("pictures").unwrap();
        let save = |name: &str, sheet: &mut Sheet| {
            let to = format!("pictures/panel-{name}.bmp");
            std::fs::write(to, crate::win::canvas::as_file(&mut [sheet], [0xD8, 0xC8, 0xC0]))
                .unwrap();
        };
        let main = |timer, on| Menu::main(&[1, 5, 10, 25], timer, on, on);
        let menus = [
            ("menu", main(false, false)),
            ("menu-timer", main(true, true)),
            ("menu-file", Menu::file(true)),
        ];
        for (name, menu) in menus {
            let mut m = MenuWindow::open(menu, false).unwrap();
            m.hover = m.menu.after(None, false);
            m.draw(9.0).unwrap();
            save(name, &mut m.easel.sheet);
        }
        let f = facts();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        for section in Section::ALL {
            s.section = section;
            s.hover = parts(section, f.counts()).last().map(|(p, _)| Touch::Part(*p));
            s.dirty = true;
            s.frame(&f).unwrap();
            save(&format!("{section:?}").to_lowercase(), &mut s.easel.sheet);
        }
        // and every mark there is
        s.section = Section::Apps;
        for (i, some) in Mark::all().collect::<Vec<_>>().chunks(LISTED).enumerate() {
            let apps = some.iter().map(|m| (m.name.into(), true)).collect();
            let icons = some.iter().map(|m| Some(Emblem::Mark(*m))).collect();
            s.dirty = true;
            s.frame(&Facts { apps, icons, ..facts() }).unwrap();
            save(&format!("marks-{i}"), &mut s.easel.sheet);
        }
    }

    #[test]
    fn a_click_changes_the_page_and_asks_for_things() {
        let f = facts();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        let mut click = |x, y| {
            let down = s.handle(Event::Down(x, y)).unwrap();
            (down, s.handle(Event::Up(x, y)).unwrap())
        };
        assert_eq!(click(500, 100), (None, Some(Wish::Click(Part::Look(Look::Floating)))));
        assert_eq!(click(60, 112), (None, None));
        assert_eq!(click(300, 90), (None, Some(Wish::Click(Part::Toggle(Toggle::Song)))));
        assert_eq!(click(500, 236), (None, Some(Wish::Click(Part::Paused(Paused::Stays)))));
        assert_eq!(click(60, 184), (None, None));
        let (down, up) = click(450, 256);
        assert!(matches!(down, Some(Wish::Dial(Dial::Strength, p)) if (0.4..0.6).contains(&p)));
        assert_eq!(up, Some(Wish::Set(Dial::Strength)));
    }

    #[test]
    fn a_menu_answers_once() {
        let mut m = MenuWindow::open(Menu::main(&[5], false, false, false), false).unwrap();
        m.handle(Event::Key(VK_DOWN.0));
        assert_eq!(m.handle(Event::Key(VK_RETURN.0)), Some(Act::Timer(5)));
        assert_eq!(m.handle(Event::Key(VK_RETURN.0)), None);
        assert_eq!(m.frame().unwrap(), None);
    }
}
