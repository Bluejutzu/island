//! The menu and the settings window, drawn with the island's own ink.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use island::agents::Agent;
use island::apps::{self, Card, Kind, Who};
use island::ease::{ACCEL, DECEL, Glide, ease};
use island::flow::Flow;
use island::history::{self, Entry, Id, Which};
use island::keys::{Deed, Shortcut, Wrong};
use island::lyrics::Lyrics;
use island::motion::Pose;
use island::panel::*;
use island::places::{Area, Layout, Page, Small, WIDTH};
use island::privacy::{self, Item, Sign};
use island::settings::{
    Accent, Amount, Colours, Extra, From, Hears, Lines, Look, Paused, Settings, Thing, Turns,
};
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
use super::others;
use super::screens::{self, Screen};
use super::sound::Volume;
use super::store::Link;

/// Room for the menu's shadow.
const AROUND: f32 = 26.0;
const OPENS: f32 = 0.22;
const CLOSES: f32 = 0.11;
/// Seconds in which one page becomes another.
const FADES: f32 = 0.16;
/// Until everything in the menu has arrived.
const ARRIVED: f32 = 1.1;
/// It comes in quicker than on the island.
const HURRY: f32 = 2.4;
const BACK: Paint = [0.067, 0.067, 0.075, 1.0];
/// The icon's colour.
const CORAL: Paint = [0.98, 0.53, 0.40, 1.0];
/// Nothing yet, for the first sheet.
const NO_POSE: Pose = Pose { width: 0.0, height: 0.0, radius: 0.0, shoulder: 0.0, gap: 0.0 };
const NO_AREA: RECT = RECT { left: 0, top: 0, right: 0, bottom: 0 };

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Move(i32, i32),
    Down(i32, i32),
    Up(i32, i32),
    Leave,
    /// The title bar was taken hold of, or an edge.
    Grab(u32),
    Key(u16, Shortcut),
    /// The same while it's held down.
    Again(u16, Shortcut),
    Typed(char),
    /// In notches, up is more than 0.
    Wheel(f32),
    /// It's larger or smaller now.
    Sized,
    /// Another window is in front now.
    Behind,
    Close,
    Paint,
    /// On a screen with another scale, where it should be this large.
    Scaled(u32, [i32; 4]),
}

thread_local! {
    /// The next keys are for something, and not for the window.
    static RECORDS: Cell<bool> = const { Cell::new(false) };
    static EVENTS: RefCell<Vec<(isize, Event)>> = const { RefCell::new(Vec::new()) };
    /// How large the settings were the last time.
    static LAST: Cell<(f32, f32)> = const { Cell::new(USUAL) };
}

pub fn take_events() -> Vec<(HWND, Event)> {
    EVENTS.take().into_iter().map(|(w, e)| (HWND(w as *mut _), e)).collect()
}

/// A key with those that are held right now.
fn held(key: u16) -> Shortcut {
    let down = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0 as i32) } < 0;
    Shortcut {
        win: down(VK_LWIN) || down(VK_RWIN),
        ctrl: down(VK_CONTROL),
        alt: down(VK_MENU),
        shift: down(VK_SHIFT),
        key,
    }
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
        WM_NCLBUTTONDOWN if matches!(w.0 as u32, HTCAPTION | HTLEFT..=HTBOTTOMRIGHT) => {
            unsafe { SetCapture(window) };
            note(Event::Grab(w.0 as u32));
        }
        WM_SIZE if w.0 as u32 != SIZE_MINIMIZED => note(Event::Sized),
        WM_MOUSEWHEEL => note(Event::Wheel((w.0 >> 16) as i16 as f32 / 120.0)),
        WM_CHAR => {
            if let Some(c) = char::from_u32(w.0 as u32) {
                note(Event::Typed(c));
            }
        }
        WM_LBUTTONDOWN => {
            unsafe { SetCapture(window) };
            note(Event::Down(x, y));
        }
        WM_LBUTTONUP => {
            note(Event::Up(x, y));
            let _ = unsafe { ReleaseCapture() };
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let key = w.0 as u16;
            let again = l.0 >> 30 & 1 != 0;
            note(if again { Event::Again(key, held(key)) } else { Event::Key(key, held(key)) });
            // with Alt, Windows also has some use for it, but not for the keys
            // someone is choosing
            if message == WM_KEYDOWN || RECORDS.get() {
                return LRESULT(0);
            }
            return unsafe { DefWindowProcW(window, message, w, l) };
        }
        WM_SYSCOMMAND if RECORDS.get() && w.0 & 0xFFF0 == SC_KEYMENU as usize => {}
        // or it beeps, except for the window's own menu
        WM_SYSCHAR if w.0 != 0x20 => {}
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
    pub const KEYS: char = '\u{E765}';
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
    pub const APPS: char = '\u{E71D}';
    pub const UPDATES: char = '\u{E896}';
    pub const HISTORY: char = '\u{E81C}';
    pub const FOLD: char = '\u{E700}';
    pub const BACK: char = '\u{E72B}';
    pub const SEARCH: char = '\u{E721}';
    pub const VIDEO: char = '\u{E714}';
    pub const GLOBE: char = '\u{E774}';
    pub const TERMINAL: char = '\u{E756}';
    pub const MICROPHONE: char = '\u{E720}';
    pub const CAMERA: char = '\u{E722}';
    pub const GOING: char = '\u{E7C4}';
    pub const PRIVACY: char = '\u{E72E}';
    pub const SHIELD: char = '\u{EA18}';
    pub const PHOTO: char = '\u{E91B}';
    pub const CHAT: char = '\u{E8BD}';
    pub const PC: char = '\u{E7F8}';
    pub const WORDS: char = '\u{E8D2}';
}

pub struct MenuWindow {
    pub window: HWND,
    easel: Easel,
    menu: Menu,
    accent: Colour,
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
    pub fn open(menu: Menu, accent: Colour, motion: bool) -> Result<Self> {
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
            accent,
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
            Event::Key(k, _) | Event::Again(k, _) => match VIRTUAL_KEY(k) {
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
            Event::Grab(_)
            | Event::Paint
            | Event::Scaled(..)
            | Event::Typed(_)
            | Event::Wheel(_)
            | Event::Sized => {}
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
        let accent = self.accent;
        self.easel.draw(|ink, t, scale| {
            ink.accent = accent;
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
                        let c = if over { pen.tint() } else { TILE };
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
                            Act::Hide => sign::CLOCK,
                            Act::Tuck(hides) => {
                                if *hides {
                                    sign::HIDE
                                } else {
                                    sign::SHOW
                                }
                            }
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
    /// Another app has the keys of these.
    pub keys_taken: [bool; Deed::COUNT],
    pub screens: Vec<Screen>,
    /// The one the island is on.
    pub screen: usize,
    /// Apps that were on the island or could be.
    pub cards: Vec<Card>,
    /// The icons there are, by whose they are.
    pub pictures: Vec<(String, Emblem)>,
    /// Newest first.
    pub history: Rc<Vec<(Id, Entry)>>,
    /// Since 1970, because times are told from now.
    pub minute: u64,
    /// In the order of `Agent::ALL`.
    pub links: [Link; 2],
    pub palette: [Colour; 4],
    /// Of switches and marks, and what Windows' and the song's would be.
    pub accent: Colour,
    pub accents: [Colour; 2],
    /// Only while a page that shows it is open.
    pub playing: Option<Playing>,
    pub volume: Option<Volume>,
    /// How it's going with new versions, and what a click does about it.
    pub update: (String, &'static str),
    /// Whether the island sees to them itself.
    pub updates: bool,
}

impl Facts {
    /// Claude Code and Codex have to be told of the island as well.
    fn agent(&self, c: &Card) -> Option<Agent> {
        Agent::ALL.into_iter().find(|a| c.kind == Kind::Tool && c.name == a.app())
    }

    fn link(&self, a: Agent) -> Link {
        self.links[a as usize]
    }

    fn is_on(&self, c: &Card) -> bool {
        let linked = |a| matches!(self.link(a), Link::On | Link::Old);
        c.on && self.agent(c).is_none_or(linked)
    }

    fn emblem(&self, logo: &str) -> Option<Emblem> {
        let picture = self.pictures.iter().find(|(l, _)| l == logo).map(|(_, e)| e.clone());
        picture.or_else(|| apps::mark(logo).map(Emblem::Mark))
    }
}

/// What was asked for in the settings window.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    Click(Part),
    Dial(Dial, f32),
    /// The bar was let go.
    Set(Dial),
    /// Both at once, with the arrow keys.
    Step(Dial, f32),
    /// These keys do that from now on, or none.
    Keys(Deed, Option<Shortcut>),
    /// This app may be on the island from now on, or not any more.
    Flip(String, Kind),
    /// Lets one of them ask on the island, or not any more.
    Connect(Agent),
    Close,
}

struct Marks {
    /// How far down the name of the page is.
    section: Glide,
    /// Which of the pages under that name it is.
    tab: Glide,
    home: Section,
    picks: [Glide; Pick::ALL.len()],
    look: Glide,
    colours: Glide,
    screen: Glide,
    paused: Glide,
    turns: Glide,
    hides: Glide,
    titles: Glide,
    updates: Glide,
    own: Glide,
    amount: Glide,
    below: Glide,
    who: Glide,
    kind: Glide,
    which: Glide,
    side: Glide,
    scroll: Glide,
    switches: [Glide; Toggle::COUNT],
    /// Of the app that's open.
    flip: Glide,
}

impl Marks {
    fn all(&mut self) -> impl Iterator<Item = &mut Glide> {
        let Self {
            section,
            tab,
            home: _,
            picks,
            look,
            colours,
            screen,
            paused,
            turns,
            hides,
            titles,
            updates,
            own,
            amount,
            below,
            who,
            kind,
            which,
            side,
            scroll,
            switches,
            flip,
        } = self;
        [
            section, look, colours, screen, paused, turns, hides, titles, updates, own, amount,
            below, who,
        ]
        .into_iter()
        .chain([kind, which, side, scroll, flip, tab])
        .chain(switches)
        .chain(picks)
    }

    fn aim(&mut self, section: Section, f: &Facts) {
        let s = &f.settings;
        self.section.aim(section.top());
        let tab = section.tabs().iter().position(|t| *t == section).unwrap_or(0);
        self.tab.aim(tab as f32);
        if std::mem::replace(&mut self.home, section.home()) != section.home() {
            self.tab.jump(); // those are other tabs
        }
        for p in Pick::ALL {
            self.picks[p as usize].aim(p.of(s) as f32);
        }
        self.look.aim(s.look as usize as f32);
        self.colours.aim(s.colours as usize as f32);
        self.screen.aim(f.screen as f32);
        self.paused.aim(s.paused as usize as f32);
        self.turns.aim(s.turns as usize as f32);
        self.hides.aim(s.hides as u8 as f32);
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
        self.side.aim(s.sidebar as u8 as f32);
    }
}

/// How the pointer holds the window.
struct Hold {
    /// By which of its edges, or by the title bar.
    by: u32,
    from: (i32, i32),
    window: RECT,
    /// What the frame adds to the inside.
    frame: (i32, i32),
}

/// What's looked for on the pages with a list, and what's open there.
#[derive(Clone, Debug, Default, PartialEq)]
struct Lists {
    words: String,
    kind: Option<Kind>,
    which: Which,
    card: Option<(String, Kind)>,
    entry: Option<Id>,
}

impl Lists {
    fn card<'a>(&self, f: &'a Facts) -> Option<&'a Card> {
        let (name, kind) = self.card.as_ref()?;
        f.cards.iter().find(|c| c.name == *name && (c.kind == *kind))
    }

    fn entry<'a>(&self, f: &'a Facts) -> Option<&'a Entry> {
        f.history.iter().find(|(id, _)| Some(*id) == self.entry).map(|(_, e)| e)
    }

    /// The lines on show: of one app, or of the page with all of them.
    fn entries<'a>(
        &'a self,
        section: Section,
        f: &'a Facts,
    ) -> impl Iterator<Item = &'a (Id, Entry)> {
        let card = self.card(f).filter(|_| section == Section::Apps);
        let fits = move |e: &Entry| card.map_or(self.which.fits(e.kind), |c| c.name == e.who);
        f.history.iter().filter(move |(_, e)| fits(e))
    }

    fn counts(&self, section: Section, f: &Facts, room: Room, scroll: f32) -> Counts {
        let found = apps::found(&f.cards, self.kind, &self.words);
        let opened = match (self.entry(f), self.card(f)) {
            (Some(_), _) if section.is_list() => Opened::Entry,
            (None, Some(c)) if section == Section::Apps => {
                let connects = f.agent(c).is_some();
                let lately = self.entries(section, f).take(lately(connects, room)).count();
                Opened::Card { connects, lately }
            }
            _ => Opened::List,
        };
        Counts {
            screens: f.screens.len(),
            timers: f.settings.timers.len(),
            mine: found.iter().filter(|i| f.cards[**i].seen).count(),
            cards: found.len(),
            entries: if section == Section::History { self.entries(section, f).count() } else { 0 },
            opened,
            words: 0.0,
            scroll,
            store: !f.updates,
            keyed:
                Deed::ALL.iter().map(|d| f.settings.keys.of(*d).is_some()).collect::<Vec<_>>()[..]
                    .try_into()
                    .unwrap_or([true; Deed::COUNT]),
            room,
        }
    }
}

/// Someone is about to press the keys for something.
#[derive(Clone, Debug, PartialEq)]
struct Records {
    what: Deed,
    /// The last ones they tried, and why those aren't it.
    tried: Option<(Shortcut, No)>,
}

#[derive(Clone, Debug, PartialEq)]
enum No {
    Wrong(Wrong),
    /// They type this here.
    Types(String),
    /// Something else has them. The same keys again take them away from it.
    Has(Deed),
}

impl No {
    fn words(&self, keys: Shortcut) -> String {
        match self {
            Self::Wrong(w) => w.words(keys),
            Self::Types(c) => format!("{} types {c} on your keyboard. Try others", keys.write()),
            Self::Has(d) => {
                format!("Those are for “{}”. Press them again to use them here instead", d.name())
            }
        }
    }
}

/// What some keys type on this keyboard. AltGr is Ctrl and Alt for Windows, and
/// without this nobody could write € or @ any more.
fn types(k: Shortcut) -> Option<String> {
    if !k.ctrl || !k.alt || k.win {
        return None;
    }
    let mut keys = [0_u8; 256];
    for (key, on) in [(VK_CONTROL, true), (VK_MENU, true), (VK_SHIFT, k.shift)] {
        keys[key.0 as usize] = if on { 0x80 } else { 0 };
    }
    let mut out = [0_u16; 8];
    let n = unsafe {
        let layout = GetKeyboardLayout(0);
        let code = MapVirtualKeyExW(k.key as u32, MAPVK_VK_TO_VSC, Some(layout));
        // 4: without changing what's typed next
        ToUnicodeEx(k.key as u32, code, &keys, &mut out, 4, Some(layout))
    };
    // below 0 it's an accent that waits for its letter
    let text = String::from_utf16_lossy(&out[..n.unsigned_abs().clamp(0, 8) as usize]);
    let text: String = text.chars().filter(|c| !c.is_control() && !c.is_whitespace()).collect();
    (!text.is_empty()).then_some(text)
}

pub struct SettingsWindow {
    pub window: HWND,
    easel: Easel,
    section: Section,
    since: Instant,
    /// What it looked like before, and from where on that fades.
    before: Option<(Sheet, (f32, f32))>,
    /// How far the list was scrolled when something on it was opened.
    left_at: f32,
    marks: Marks,
    hover: Option<Touch>,
    held: Option<Touch>,
    grab: Option<Hold>,
    lists: Lists,
    /// What can't be undone takes a second click.
    sure: Option<Part>,
    /// Where the Tab key is.
    focus: Option<Touch>,
    /// The next keys are for this.
    records: Option<Records>,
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
        // smaller screens get a smaller one
        let most = |from: usize| (screen.area[from + 2] - screen.area[from]) as f32 / scale;
        let last = LAST.get();
        let (wide, high) = (last.0.min(most(0) - 24.0), last.1.min(most(1) - 100.0));
        let easel = Easel::new(wide, high, scale)?;
        let size = easel.sheet.size;
        let style = WS_OVERLAPPEDWINDOW;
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
            tab: rest(0.0),
            home: Section::Look,
            picks: [rest(0.0); Pick::ALL.len()],
            look: rest(0.0),
            colours: rest(0.0),
            screen: rest(0.0),
            paused: rest(0.0),
            turns: rest(0.0),
            hides: rest(0.0),
            titles: rest(0.0),
            updates: rest(0.0),
            own: rest(0.0),
            amount: rest(0.0),
            below: rest(0.0),
            who: rest(0.0),
            kind: rest(0.0),
            which: rest(0.0),
            side: rest(0.0),
            scroll: rest(0.0),
            switches: [rest(0.0); Toggle::COUNT],
            flip: rest(0.0),
        };
        marks.aim(Section::Look, facts);
        marks.all().for_each(Glide::jump);
        let mut s = Self {
            window,
            easel,
            section: Section::Look,
            since: Instant::now(),
            before: None,
            left_at: 0.0,
            marks,
            hover: None,
            held: None,
            grab: None,
            lists: Lists::default(),
            sure: None,
            focus: None,
            records: None,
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
        matches!(self.section, Section::Player | Section::Small | Section::Bars)
    }

    pub fn to_front(&self) {
        unsafe {
            if IsIconic(self.window).as_bool() {
                let _ = ShowWindow(self.window, SW_RESTORE);
            }
            let _ = SetForegroundWindow(self.window);
        }
    }

    fn room(&self) -> Room {
        let (size, scale) = (self.easel.sheet.size, self.easel.scale);
        let side = self.marks.side.now();
        Room { wide: size.cx as f32 / scale, high: size.cy as f32 / scale, side }
    }

    fn counts(&self, f: &Facts) -> Counts {
        let n = self.lists.counts(self.section, f, self.room(), self.marks.scroll.now());
        let about = self.section == Section::Privacy;
        let words = if about { policy(&self.easel.ink, n.room, |_, _| {}) } else { 0.0 };
        Counts { words, ..n }
    }

    fn find(&self, x: i32, y: i32) -> Option<Touch> {
        let f = self.seen.as_ref()?;
        let unit = |v: i32| v as f32 / self.easel.scale;
        touch(self.section, self.counts(f), unit(x), unit(y))
    }

    /// Back to the start, with what was there fading into what comes, below
    /// `top`. What's the same on both doesn't move.
    fn turn_page(&mut self, top: f32) {
        self.since = Instant::now();
        let from = (self.room().aside() + 8.0, top);
        self.before = self.easel.sheet.copy().ok().filter(|_| self.motion).map(|b| (b, from));
        self.sure = None;
        // what stays on the next page keeps the focus
        let section = self.section;
        let stays = |t: &Touch| match t {
            Touch::Part(Part::Section(_)) => true,
            Touch::Part(Part::Tab(t)) => section.home() == t.home(),
            Touch::Part(Part::Kind(_)) => section == Section::Apps,
            Touch::Part(Part::Which(_)) => section == Section::History,
            _ => false,
        };
        self.focus = self.focus.filter(stays);
        self.marks.scroll.aim(0.0);
        self.marks.scroll.jump();
    }

    fn scroll_by(&mut self, by: f32) {
        if let Some(f) = &self.seen {
            let longest = longest(self.section, &self.counts(f));
            let to = (self.marks.scroll.to() + by).clamp(0.0, longest);
            self.marks.scroll.aim(to);
        }
    }

    /// One step back, if anything is open.
    fn back(&mut self) -> bool {
        let l = &mut self.lists;
        let open = self.section.is_list();
        if !open || (l.entry.take().is_none() && l.card.take().is_none()) {
            return false;
        }
        self.turn_page(0.0);
        // to where it was
        self.marks.scroll.aim(self.left_at);
        self.marks.scroll.jump();
        self.scroll_by(0.0);
        true
    }

    /// Clicks on the lists that need no one else. What's left is for the island.
    fn click(&mut self, p: Part) -> Option<Wish> {
        let f = self.seen.clone()?;
        let shown = apps::found(&f.cards, self.lists.kind, &self.lists.words);
        if self.sure != Some(p) {
            self.sure = None;
        }
        // a click on anything else is done with that
        if self.records.is_some() && !matches!(p, Part::Keys(_)) {
            self.stop_recording();
        }
        match p {
            Part::Section(s) => {
                // a click on the one that's open goes back to its start
                self.lists = Lists::default();
                self.section = s;
                self.turn_page(0.0);
            }
            Part::Tab(s) => {
                self.section = s;
                self.turn_page(56.0);
            }
            Part::Back => _ = self.back(),
            Part::Search => self.look_for(String::new()),
            Part::Kind(k) => {
                self.lists.kind = k;
                self.turn_page(CARDS);
            }
            Part::Which(w) => {
                self.lists.which = w;
                self.turn_page(ENTRIES);
            }
            Part::Card(i) | Part::Add(i) => {
                let c = &f.cards[*shown.get(i)?];
                // what that does to Claude's own settings is explained there
                let explain = f.agent(c).is_some_and(|a| f.link(a) != Link::On);
                if matches!(p, Part::Add(_)) && !explain {
                    return Some(Wish::Flip(c.id.clone(), c.kind));
                }
                self.left_at = self.marks.scroll.to();
                self.lists.card = Some((c.name.clone(), c.kind));
                self.marks.flip.aim(c.on as u8 as f32);
                self.marks.flip.jump();
                self.turn_page(0.0);
            }
            Part::Flip => {
                let c = self.lists.card(&f)?;
                return Some(Wish::Flip(c.id.clone(), c.kind));
            }
            Part::Entry(i) => {
                let id = self.lists.entries(self.section, &f).nth(i).map(|(id, _)| *id);
                self.left_at = self.marks.scroll.to();
                self.lists.entry = id;
                self.turn_page(0.0);
            }
            Part::Connect => {
                return self.lists.card(&f).and_then(|c| f.agent(c)).map(Wish::Connect);
            }
            Part::Log => {
                self.left_at = 0.0;
                self.section = Section::History;
                self.turn_page(0.0);
            }
            Part::Clear | Part::Reset if self.sure.is_none() => self.sure = Some(p),
            Part::Clear | Part::Reset => {
                self.sure = None;
                return Some(Wish::Click(p));
            }
            Part::Keys(d) if self.records.as_ref().is_some_and(|r| r.what == d) => {
                return self.keep_keys();
            }
            Part::Keys(d) => {
                self.records = Some(Records { what: d, tried: None });
                RECORDS.set(true);
                return Some(Wish::Click(p));
            }
            other => return Some(Wish::Click(other)),
        }
        None
    }

    /// The next keys are for this window, whatever they do otherwise.
    pub fn chooses_keys(&self) -> bool {
        self.records.is_some()
    }

    fn stop_recording(&mut self) {
        self.records = None;
        RECORDS.set(false);
    }

    /// Everything stays as it was.
    fn keep_keys(&mut self) -> Option<Wish> {
        let d = self.records.as_ref()?.what;
        self.stop_recording();
        let f = self.seen.as_ref()?;
        Some(Wish::Keys(d, f.settings.keys.of(d)))
    }

    /// Someone pressed these while the keys for something are being chosen.
    fn record(&mut self, k: Shortcut) -> Option<Wish> {
        let Records { what, tried } = self.records.clone()?;
        let alone = !(k.win || k.ctrl || k.alt || k.shift);
        if alone && VIRTUAL_KEY(k.key) == VK_ESCAPE {
            return self.keep_keys();
        }
        if alone && matches!(VIRTUAL_KEY(k.key), VK_BACK | VK_DELETE) {
            self.stop_recording();
            return Some(Wish::Keys(what, None));
        }
        if k.is_half() {
            return None;
        }
        let other = self.seen.as_ref().and_then(|f| f.settings.keys.who(k));
        let no = if let Some(w) = k.wrong() {
            Some(No::Wrong(w))
        } else if let Some(c) = types(k) {
            Some(No::Types(c))
        } else {
            // asked for twice, they change hands
            other
                .filter(|d| *d != what)
                .map(No::Has)
                .filter(|no| tried.as_ref() != Some(&(k, no.clone())))
        };
        if let Some(no) = no {
            self.records = Some(Records { what, tried: Some((k, no)) });
            return None;
        }
        self.stop_recording();
        Some(Wish::Keys(what, Some(k)))
    }

    /// On to the next thing with the Tab key, or back.
    fn go_on(&mut self, back: bool) {
        let Some(f) = &self.seen else { return };
        let n = self.counts(f);
        let all = stops(self.section, n);
        let same = |t: &Touch| match (t, self.focus) {
            (Touch::Dial(a, _), Some(Touch::Dial(b, _))) => *a == b,
            (Touch::Part(a), Some(Touch::Part(b))) => *a == b,
            _ => false,
        };
        let count = all.len();
        let next = match all.iter().position(|(t, _)| same(t)) {
            Some(i) if back => (i + count - 1) % count,
            Some(i) => (i + 1) % count,
            None if back => count - 1,
            None => 0,
        };
        let (to, a) = all[next];
        self.focus = Some(to);
        // on a list it may be out of sight
        let lists = match to {
            Touch::Part(Part::Card(_) | Part::Add(_)) => Some(CARDS),
            Touch::Part(Part::Entry(_)) if self.section == Section::History => Some(ENTRIES),
            // with the words above the first of them
            Touch::Part(Part::Keys(_) | Part::NoKeys(_)) => Some(KEYS + 42.0),
            _ => None,
        };
        if let Some(top) = lists.filter(|_| n.opened == Opened::List) {
            let (least, most) = (a.bottom + 14.0 - n.room.high, a.top - top - 4.0);
            let now = self.marks.scroll.to();
            self.marks.scroll.aim(now.clamp(least.max(0.0).min(most.max(0.0)), most.max(0.0)));
        }
    }

    /// The next page, or the one before.
    fn beside(&mut self, back: bool) {
        let all = Section::ALL;
        let by = if back { all.len() - 1 } else { 1 };
        self.click(Part::Section(all[(self.section as usize + by) % all.len()]));
    }

    fn look_for(&mut self, words: String) {
        self.lists.words = words;
        self.marks.scroll.aim(0.0);
    }

    pub fn handle(&mut self, e: Event) -> Result<Option<Wish>> {
        self.dirty = true;
        let lists = self.section == Section::Apps && self.lists.card.is_none();
        Ok(match e {
            Event::Grab(by) => {
                let (mut window, mut inside) = (NO_AREA, NO_AREA);
                unsafe {
                    GetWindowRect(self.window, &mut window)?;
                    GetClientRect(self.window, &mut inside)?;
                }
                let frame = (
                    window.right - window.left - inside.right,
                    window.bottom - window.top - inside.bottom,
                );
                let hold = |from| Hold { by, from, window, frame };
                self.grab = screens::pointer().map(hold);
                None
            }
            Event::Move(..) if self.grab.is_some() => {
                if let (Some(h), Some(to)) = (&mut self.grab, screens::pointer()) {
                    h.pull(self.window, to, self.easel.scale)?;
                }
                None
            }
            Event::Move(x, y) => {
                self.hover = self.find(x, y);
                let Some(Touch::Dial(d, _)) = self.held else { return Ok(None) };
                let track = dials(self.section, self.room()).into_iter().find(|(o, _)| *o == d);
                track.map(|(_, t)| Wish::Dial(d, t.along(x as f32 / self.easel.scale)))
            }
            Event::Leave => {
                self.hover = None;
                None
            }
            Event::Down(x, y) => {
                self.focus = None;
                self.held = self.find(x, y);
                match self.held {
                    Some(Touch::Dial(d, part)) => Some(Wish::Dial(d, part)),
                    _ => None,
                }
            }
            Event::Up(..) if self.grab.take().is_some() => None,
            Event::Up(x, y) => match self.held.take() {
                Some(Touch::Dial(d, _)) => Some(Wish::Set(d)),
                Some(Touch::Part(p)) if self.find(x, y) == Some(Touch::Part(p)) => self.click(p),
                _ => None,
            },
            Event::Wheel(by) => {
                self.scroll_by(by * -110.0);
                None
            }
            // a button that has the focus takes the space bar
            Event::Typed(' ') if self.focus.is_some_and(|t| t != Touch::Part(Part::Search)) => None,
            Event::Typed(c) if lists => {
                let mut words = self.lists.words.clone();
                match c {
                    '\u{8}' => _ = words.pop(),
                    c if !c.is_control() && words.chars().count() < 40 => words.push(c),
                    _ => return Ok(None),
                }
                self.look_for(words);
                None
            }
            Event::Again(..) if self.records.is_some() => None,
            Event::Key(_, held) if self.records.is_some() => self.record(held),
            Event::Behind if self.records.is_some() => self.keep_keys(),
            Event::Key(k, held) | Event::Again(k, held) => {
                let page = self.room().high - CARDS;
                match VIRTUAL_KEY(k) {
                    // Alt and F4 and such are for Windows
                    _ if held.alt => {}
                    VK_TAB if held.ctrl => self.beside(held.shift),
                    VK_TAB => self.go_on(held.shift),
                    VK_RETURN | VK_SPACE if self.focus.is_some() => {
                        return Ok(match self.focus {
                            Some(Touch::Part(Part::Search)) => {
                                // the space goes into the words, and Enter opens the first
                                let opens = VIRTUAL_KEY(k) == VK_RETURN;
                                let found = opens && !self.lists.words.is_empty();
                                if found { self.click(Part::Card(0)) } else { None }
                            }
                            Some(Touch::Part(p)) => self.click(p),
                            _ => None,
                        });
                    }
                    key @ (VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN) if self.focus.is_some() => {
                        let less = matches!(key, VK_LEFT | VK_UP);
                        match (self.focus, &self.seen) {
                            (Some(Touch::Dial(d, _)), Some(f))
                                if matches!(key, VK_LEFT | VK_RIGHT) =>
                            {
                                let by = if less { -0.05 } else { 0.05 };
                                let part = (d.of(&f.settings) + by).clamp(0.0, 1.0);
                                return Ok(Some(Wish::Step(d, part)));
                            }
                            _ => self.go_on(less),
                        }
                    }
                    VK_ESCAPE if self.back() => {}
                    VK_ESCAPE if lists && !self.lists.words.is_empty() => {
                        self.look_for(String::new());
                    }
                    VK_ESCAPE => return Ok(Some(Wish::Close)),
                    VK_RETURN if lists && !self.lists.words.is_empty() => {
                        return Ok(self.click(Part::Card(0)));
                    }
                    VK_DOWN => self.scroll_by(60.0),
                    VK_UP => self.scroll_by(-60.0),
                    VK_NEXT => self.scroll_by(page),
                    VK_PRIOR => self.scroll_by(-page),
                    VK_HOME => self.scroll_by(-1e9),
                    VK_END => self.scroll_by(1e9),
                    _ => {}
                }
                None
            }
            Event::Close => Some(Wish::Close),
            Event::Scaled(dpi, r) => {
                self.easel.scale = dpi as f32 / 96.0;
                let flags = SWP_NOZORDER | SWP_NOACTIVATE;
                let (wide, high) = (r[2] - r[0], r[3] - r[1]);
                let _ = unsafe { SetWindowPos(self.window, None, r[0], r[1], wide, high, flags) };
                self.fit()?;
                None
            }
            Event::Sized => {
                self.fit()?;
                None
            }
            Event::Typed(_) | Event::Behind | Event::Paint => None,
        })
    }

    /// Makes the picture as large as the window.
    fn fit(&mut self) -> Result<()> {
        let mut r = NO_AREA;
        unsafe { GetClientRect(self.window, &mut r)? };
        let (size, have) =
            (SIZE { cx: r.right.max(1), cy: r.bottom.max(1) }, self.easel.sheet.size);
        if (size.cx, size.cy) != (have.cx, have.cy) {
            self.easel.sheet = Sheet::new(size)?;
            self.before = None;
            if !unsafe { IsZoomed(self.window) }.as_bool() {
                let room = self.room();
                LAST.set((room.wide, room.high));
            }
        }
        self.scroll_by(0.0);
        Ok(())
    }

    /// Whether it's still moving, and whether its colours flow.
    pub fn frame(&mut self, facts: &Facts) -> Result<(bool, bool)> {
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        if unsafe { IsIconic(self.window) }.as_bool() {
            return Ok((false, false));
        }
        self.marks.aim(self.section, facts);
        let place = |all: &[Option<Kind>]| all.iter().position(|k| *k == self.lists.kind);
        self.marks.kind.aim(place(&KINDS).unwrap_or(0) as f32);
        self.marks.which.aim(self.lists.which as usize as f32);
        if let Some(c) = self.lists.card(facts) {
            self.marks.flip.aim(c.on as u8 as f32);
        }
        if !self.motion {
            self.marks.all().for_each(Glide::jump);
        }
        self.marks.all().for_each(|g| g.step(dt.min(0.05)));
        let age = self.since.elapsed().as_secs_f32();
        let moving = self.before.is_some() || self.marks.all().any(|g| g.moving());
        let coloured = matches!(self.section, Section::Colours | Section::Player)
            && facts.settings.colours == Colours::Flow;
        // the bars dance even when nothing plays, so there's something to judge
        let glides = self.section == Section::Titles && facts.settings.titles.when != When::Never;
        let (set, words) = (&facts.settings, matches!(self.section, Section::Lyrics));
        let words = words
            || self.section == Section::Small
            || self.section == Section::Player && Toggle::Within.of(set);
        let bars = self.section == Section::Bars;
        let flows = self.motion && (coloured || glides || words || bars);
        if flows {
            self.flowed = (self.flowed + dt.min(0.1) * facts.settings.speed) % 10_000.0;
        }
        if moving || flows || self.dirty || self.seen.as_ref() != Some(facts) {
            self.dirty = false;
            self.seen = Some(facts.clone());
            self.draw(facts)?;
            let left = 1.0 - ease(DECEL, age / FADES);
            if left <= 0.0 {
                self.before = None;
            } else if let Some((before, (x, y))) = &self.before {
                let unit = |v: f32| (v * self.easel.scale).round() as i32;
                self.easel.sheet.keep(before, (unit(*x), unit(*y)), left);
            }
            unsafe {
                let (size, dc) = (self.easel.sheet.size, GetDC(Some(self.window)));
                let from = Some(self.easel.sheet.dc);
                let _ = BitBlt(dc, 0, 0, size.cx, size.cy, from, 0, 0, SRCCOPY);
                ReleaseDC(Some(self.window), dc);
            }
        }
        Ok((moving, flows))
    }

    fn draw(&mut self, f: &Facts) -> Result<()> {
        let frame = Frame {
            section: self.section,
            lists: &self.lists,
            sure: self.sure,
            focus: self.focus,
            records: self.records.as_ref(),
            n: self.counts(f),
            marks: &self.marks,
            hover: self.hover,
            held: self.held,
            flowed: self.flowed,
            time: if self.motion { self.since.elapsed().as_secs_f64() } else { 0.0 },
        };
        self.easel.draw(|ink, t, scale| frame.draw(f, ink, t, scale))
    }
}

impl Hold {
    /// Moves the window along, or makes it larger or smaller.
    fn pull(&mut self, window: HWND, to: (i32, i32), scale: f32) -> Result<()> {
        let (dx, dy) = (to.0 - self.from.0, to.1 - self.from.1);
        let flags = SWP_NOZORDER | SWP_NOACTIVATE;
        if unsafe { IsZoomed(window) }.as_bool() {
            // it's pulled out of the corner first, and hangs below the pointer
            if self.by != HTCAPTION || dx.abs() + dy.abs() < 6 {
                return Ok(());
            }
            let mut r = NO_AREA;
            unsafe {
                let _ = ShowWindow(window, SW_RESTORE);
                GetWindowRect(window, &mut r)?;
            }
            let (wide, high) = (r.right - r.left, r.bottom - r.top);
            let (left, top) = (to.0 - wide / 2, self.window.top.max(self.from.1 - 16));
            self.window = RECT { left, top, right: left + wide, bottom: top + high };
            self.from = to;
            return self.pull(window, to, scale);
        }
        let mut r = self.window;
        if self.by == HTCAPTION {
            unsafe {
                return SetWindowPos(
                    window,
                    None,
                    r.left + dx,
                    r.top + dy,
                    0,
                    0,
                    flags | SWP_NOSIZE,
                );
            }
        }
        let least = |units: f32, frame: i32| (units * scale).round() as i32 + frame;
        let (wide, high) = (least(LEAST.0, self.frame.0), least(LEAST.1, self.frame.1));
        // one that had to be smaller from the start stays so
        let wide = wide.min(self.window.right - self.window.left);
        let high = high.min(self.window.bottom - self.window.top);
        match self.by {
            HTLEFT | HTTOPLEFT | HTBOTTOMLEFT => r.left = (r.left + dx).min(r.right - wide),
            HTRIGHT | HTTOPRIGHT | HTBOTTOMRIGHT => r.right = (r.right + dx).max(r.left + wide),
            _ => {}
        }
        match self.by {
            HTTOP | HTTOPLEFT | HTTOPRIGHT => r.top = (r.top + dy).min(r.bottom - high),
            HTBOTTOM | HTBOTTOMLEFT | HTBOTTOMRIGHT => {
                r.bottom = (r.bottom + dy).max(r.top + high);
            }
            _ => {}
        }
        let (wide, high) = (r.right - r.left, r.bottom - r.top);
        unsafe { SetWindowPos(window, None, r.left, r.top, wide, high, flags) }
    }
}

impl Drop for SettingsWindow {
    fn drop(&mut self) {
        RECORDS.set(false);
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

/// One picture of the settings window.
struct Frame<'a> {
    section: Section,
    lists: &'a Lists,
    sure: Option<Part>,
    focus: Option<Touch>,
    records: Option<&'a Records>,
    n: Counts,
    marks: &'a Marks,
    hover: Option<Touch>,
    held: Option<Touch>,
    flowed: f32,
    /// Seconds since this page came up.
    time: f64,
}

impl Frame<'_> {
    /// One line of what keys can do.
    fn deed(&self, pen: &Pen, f: &Facts, d: Deed, a: Area) {
        let texts = &pen.ink.texts;
        let now = self.records.filter(|r| r.what == d);
        let keys = f.settings.keys.of(d);
        let taken = keys.is_some() && f.keys_taken[d as usize];
        pen.rounded(TILE, of(a), 13.0);
        if now.is_some() {
            pen.line_box(of(a), 13.0, 1.4, pen.tint());
        }
        let (about, wrong) = match now {
            Some(Records { tried: Some((k, no)), .. }) => (no.words(*k), true),
            Some(_) if keys.is_some() => {
                ("Escape keeps the old ones, Delete is for none".into(), false)
            }
            Some(_) => ("Escape leaves it as it is".into(), false),
            None if taken => ("Another app has these keys, so choose others".into(), true),
            None => (d.about().into(), false),
        };
        let (left, right) = (a.left + 16.0, a.right - 262.0);
        // what's asked for needs no second line
        let one = about.is_empty();
        let (top, high) = if one { (a.top + 10.0, 26.0) } else { (a.top + 3.0, 21.0) };
        pen.text(d.name(), &texts.small_title, WHITE, rect(left, top, right, top + high));
        let below = rect(left, a.top + 22.0, right, a.bottom - 4.0);
        pen.text(&about, &texts.time, if wrong { AMBER } else { GREY }, below);
        let button = Area {
            left: a.right - 252.0,
            right: a.right - 48.0,
            top: a.top + 7.0,
            bottom: a.bottom - 7.0,
        };
        let over = self.over(Part::Keys(d));
        let (back, front) = match (over, keys.is_some() || now.is_some()) {
            (true, _) => (pen.tint(), DARK),
            (_, true) => (GROOVE, WHITE),
            _ => (TILE, GREY),
        };
        pen.rounded(back, of(button), 11.0);
        let words = match (now, keys) {
            (Some(_), _) => "Press the keys".into(),
            (_, Some(k)) => k.write(),
            _ => "Add keys".into(),
        };
        pen.text(&words, &texts.label, front, of(button));
        if keys.is_some() {
            let c = if self.over(Part::NoKeys(d)) { WHITE } else { GREY };
            pen.sign(sign::CROSS, false, c, a.right - 26.0, a.middle().1);
        }
    }

    fn over(&self, p: Part) -> bool {
        self.hover == Some(Touch::Part(p)) && self.held.is_none_or(|h| h == Touch::Part(p))
    }

    fn draw(&self, f: &Facts, ink: &mut Ink, t: &ID2D1RenderTarget, scale: f32) -> Result<()> {
        let room = self.n.room;
        let (start, end) = room.page(self.section);
        // where the colours show, from the top left to the bottom right
        let area = match self.section {
            Section::Player => rect(start, 66.0, end, 220.0),
            _ => rect(start, 66.0, end, 176.0),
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
        if self.section.is_list() {
            let all: Vec<_> = f.pictures.iter().map(|(_, e)| Some(e.clone())).collect();
            ink.collect_icons(t, &all)?;
        }
        ink.accent = f.accent;
        let mut pen = Pen::new(ink, t, world, 9.0)?;
        let texts = &pen.ink.texts;
        pen.rounded(BACK, rect(-1.0, -1.0, room.wide + 1.0, room.high + 1.0), 0.0);
        // the names leave before their room does
        let names = (room.side * 2.0 - 1.0).max(0.0);
        pen.text("Island", &texts.title, thin(WHITE, names), rect(60.0, 17.0, 180.0, 47.0));
        let list = parts(self.section, self.n);
        let place = |p: Part| list.iter().find(|(o, _)| *o == p).map(|(_, a)| *a);

        // the names of the pages
        if let Some(a) = place(Part::Section(Section::Look)) {
            let top = self.marks.section.now();
            pen.rounded(GROOVE, rect(a.left, top, a.right, top + a.bottom - a.top), 11.0);
        }
        let home = self.section.home();
        for s in Section::SIDE.concat() {
            let Some(a) = place(Part::Section(s)) else { continue };
            if self.over(Part::Section(s)) && s != home {
                pen.rounded(TILE, of(a), 11.0);
            }
            let sign = match s {
                Section::Look => sign::LOOK,
                Section::Activity => sign::GOING,
                Section::Privacy => sign::PRIVACY,
                Section::Apps => sign::APPS,
                Section::History => sign::HISTORY,
                Section::Shelf => sign::SHELF,
                Section::Updates => sign::UPDATES,
                Section::General => sign::GEAR,
                Section::Keys => sign::KEYS,
                _ => sign::MUSIC,
            };
            let c = if s == home { WHITE } else { GREY };
            pen.sign(sign, false, c, a.left + 18.0, a.middle().1);
            if names > 0.0 {
                let r = rect(a.left + 40.0, a.top, a.right - 4.0, a.bottom);
                pen.text(s.name(), &texts.artist, thin(c, names), r);
            }
        }
        if let Some(a) = place(Part::Fold) {
            if self.over(Part::Fold) {
                pen.rounded(TILE, of(a), 11.0);
            }
            pen.sign(sign::FOLD, false, GREY, a.middle().0, a.middle().1);
        }
        let foot = rect(start, room.high - 32.0, end, room.high - 10.0);
        if !self.section.is_list() {
            pen.text("Changes apply right away.", &texts.time, FAINT, foot);
        }

        if self.n.opened == Opened::List {
            let title = rect(start, 14.0, end, 52.0);
            pen.text(home.name(), &texts.heading, WHITE, title);
        }
        let tabs = self.section.tabs();
        let cells: Vec<_> = tabs.iter().filter_map(|s| place(Part::Tab(*s))).collect();
        let words: Vec<_> = tabs.iter().map(|s| s.tab()).collect();
        pen.choices(&cells, &words, self.marks.tab.now(), |i| self.over(Part::Tab(tabs[i])));

        let toggle = |pen: &Pen, t: Toggle, words: &str, about: &str| {
            let Some(a) = place(Part::Toggle(t)) else { return };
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
        let choose = |pen: &Pen, all: &[Part], names: &[&str], at: f32| {
            let cells: Vec<_> = all.iter().filter_map(|p| place(*p)).collect();
            pen.choices(&cells, names, at, |i| self.over(all[i]));
        };
        let label = |pen: &Pen, words: &str, y: f32| {
            pen.text(words, &texts.artist, GREY, rect(start + 2.0, y, end, y + 24.0));
        };
        let pick = |pen: &Pen, p: Pick| {
            let all: Vec<_> = (0..p.names().len()).map(|i| Part::Pick(p, i)).collect();
            choose(pen, &all, p.names(), self.marks.picks[p as usize].now());
        };
        // with a word before it
        let before = |pen: &Pen, words: &str, p: Pick| {
            let Some(a) = place(Part::Pick(p, 0)) else { return };
            let y = a.middle().1;
            let r = rect(start + 2.0, y - 12.0, a.left - 6.0, y + 12.0);
            pen.text(words, &texts.artist, WHITE, r);
        };
        let small = |pen: &Pen, part: Part, words: &str, on: f32, room: f32| {
            let Some(a) = place(part) else { return };
            pen.rounded(if self.over(part) { GROOVE } else { TILE }, of(a), 13.0);
            let r = rect(a.left + 14.0 + room, a.top, a.right - 50.0, a.bottom);
            pen.text(words, &texts.artist, WHITE, r);
            pen.switch(on, a.right - 12.0, a.middle().1);
        };
        // something to do, with a button at its right end
        let row = |pen: &Pen, part: Part, words: &str, about: &str, go: &str| {
            let Some(a) = place(part) else { return };
            let r = rect(start, a.top - 7.0, end, a.bottom + 7.0);
            pen.rounded(TILE, r, 13.0);
            let mut left = start + 16.0;
            if part == Part::Check {
                // the island's own icon
                let (x, y) = (left, r.top + 23.0);
                pen.rounded(CORAL, rect(x, y - 9.0, x + 30.0, y + 9.0), 9.0);
                pen.rounded(WHITE, rect(x + 5.0, y - 4.5, x + 14.0, y + 4.5), 4.5);
                for (at, high) in [(17.0, 4.5), (20.5, 9.5), (24.0, 6.0)] {
                    let bar = rect(x + at, y - high / 2.0, x + at + 2.0, y + high / 2.0);
                    pen.rounded(WHITE, bar, 1.0);
                }
                left += 2.0;
                left += 40.0;
            }
            let right = a.left - 8.0;
            let top = rect(left, r.top + 4.0, right, r.top + 25.0);
            pen.text(words, &texts.small_title, WHITE, top);
            let below = rect(left, r.top + 23.0, right, r.bottom - 4.0);
            pen.text(about, &texts.time, GREY, below);
            let over = self.over(part);
            pen.rounded(if over { pen.tint() } else { GROOVE }, of(a), 11.0);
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
                    let over = self.over(Part::Look(look));
                    pen.rounded(if over { GROOVE } else { TILE }, of(a), 14.0);
                    let near = 1.0 - (self.marks.look.now() - i as f32).abs().min(1.0);
                    pen.line_box(of(a), 14.0, 1.6, thin(pen.tint(), near));
                    pen.small_screen(look, a.middle().0, a.top + 16.0);
                    let r = rect(a.left, a.bottom - 32.0, a.right, a.bottom - 8.0);
                    pen.text(words, &texts.label, WHITE, r);
                }
                before(&pen, "Tabs", Pick::Tabs);
                pick(&pen, Pick::Tabs);
                let about = "On the small island, while nothing else is going on";
                toggle(&pen, Toggle::Clock, "Show the time", about);
                before(&pen, "Accent", Pick::Accent);
                let now = self.marks.picks[Pick::Accent as usize].now();
                for (i, a) in Accent::ALL.iter().enumerate() {
                    let part = Part::Pick(Pick::Accent, i);
                    let Some(at) = place(part) else { continue };
                    let c = match *a {
                        Accent::Windows => f.accents[0],
                        Accent::Song => f.accents[1],
                        own => own.own().unwrap_or(PEACH),
                    };
                    let (x, y) = at.middle();
                    let round = |r: f32| rect(x - r, y - r, x + r, y + r);
                    pen.pill(full(c), round(if self.over(part) { 11.0 } else { 9.5 }));
                    let near = 1.0 - (now - i as f32).abs().min(1.0);
                    pen.line_box(round(14.0), 14.0, 1.6, thin(WHITE, near));
                    match a {
                        Accent::Windows => {
                            for (x, y) in [(-1.0, -1.0), (0.0, -1.0), (-1.0, 0.0), (0.0, 0.0)]
                                .map(|(i, j)| (x + 0.5 + 4.5 * i, y + 0.5 + 4.5 * j))
                            {
                                pen.rounded(DARK, rect(x, y, x + 3.5, y + 3.5), 0.5);
                            }
                        }
                        Accent::Song => pen.sign(sign::MUSIC, true, DARK, x, y),
                        _ => {}
                    }
                    if i == set.accent as usize {
                        let left = start + 96.0 + 34.0 * Accent::ALL.len() as f32 + 10.0;
                        let words = &rect(left, y - 12.0, end, y + 12.0);
                        pen.text(Accent::NAMES[i], &texts.artist, GREY, *words);
                    }
                }
                if f.screens.len() > 1 {
                    let cells: Vec<_> =
                        (0..f.screens.len()).filter_map(|i| place(Part::Screen(i))).collect();
                    let mut names: Vec<_> = (0..cells.len())
                        .map(|i| {
                            let main = if f.screens[i].main { " (main)" } else { "" };
                            format!("{}{main}", i + 1)
                        })
                        .collect();
                    let count = cells.len();
                    let cells: Vec<_> = cells.into_iter().chain(place(Part::Follow)).collect();
                    names.push("Goes with you".into());
                    let names: Vec<_> = names.iter().map(String::as_str).collect();
                    let y = cells[0].middle().1;
                    let r = rect(start + 2.0, y - 12.0, start + 96.0, y + 12.0);
                    pen.text("Screen", &texts.artist, WHITE, r);
                    let at = self.marks.screen.now().min(cells.len() as f32 - 1.0);
                    pen.choices(&cells, &names, at, |i| {
                        self.over(if i < count { Part::Screen(i) } else { Part::Follow })
                    });
                }
            }
            Section::Songs => {
                let about = "Without this, only when you open the island";
                toggle(&pen, Toggle::Song, "Show the song while it plays", about);
                let about = "Cover and title, even if the song is hidden otherwise";
                toggle(&pen, Toggle::Peek, "Show a new song for a moment", about);
                let all = [Paused::Leaves, Paused::Lingers, Paused::Stays].map(Part::Paused);
                let names = ["Leaves", "Waits 8 seconds", "Stays"];
                choose(&pen, &all, &names, self.marks.paused.now());
                label(&pen, "A song you pause", 192.0);
                let all = [false, true].map(Part::Own);
                let names = ["The PC", "The app that plays"];
                choose(&pen, &all, &names, self.marks.own.now());
                label(&pen, "Scrolling changes the volume of", 280.0);
            }
            Section::Small => {
                pen.rounded(full(island::flow::BLACK), area, 18.0);
                for (p, words) in [
                    (Pick::First, "Left"),
                    (Pick::Middlemost, "Middle"),
                    (Pick::Last, "Right"),
                    (Pick::Names, "The title"),
                ] {
                    before(&pen, words, p);
                    pick(&pen, p);
                }
                let about = if set.small.contains(&Thing::Words) {
                    "Songs without lyrics show their title instead."
                } else {
                    "Put the lyrics here, or how far the song is."
                };
                pen.text(about, &texts.time, GREY, rect(start + 2.0, 428.0, end, 450.0));
            }
            Section::Lyrics => {
                pen.rounded(full(island::flow::BLACK), area, 18.0);
                pick(&pen, Pick::Sung);
                for (t, words) in
                    [(Toggle::Along, "On the small island"), (Toggle::Within, "In the open player")]
                {
                    small(&pen, Part::Toggle(t), words, self.marks.switches[t.slot()].now(), 0.0);
                }
                label(&pen, "Ask for them at", 300.0);
                pick(&pen, Pick::Lines);
                let asks = Toggle::Along.of(set) || Toggle::Within.of(set);
                let about = |who: Lines, own: &'static str| match set.lines {
                    _ if !asks => "Nothing is asked while they’re off",
                    l if l == Lines::Both || l == who => own,
                    _ => "Isn’t asked",
                };
                let own = "Gets the title, who sings it and its length. Has the most songs";
                row(&pen, Part::Site(0), "lrclib.net", about(Lines::Lrclib, own), "Visit");
                let own = "Gets the same. Knows when each word is sung more often";
                row(&pen, Part::Site(1), "Lastwave Lyrics", about(Lines::Lastwave, own), "Visit");
            }
            Section::Titles => {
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
                choose(&pen, &all, &names, self.marks.titles.now());
                let about = match set.titles.when {
                    When::Never => "What doesn’t fit ends in dots.",
                    When::Once => "Once for each new song, then they rest.",
                    When::Every => "The title rests this long before it glides by again.",
                };
                pen.text(about, &texts.time, GREY, rect(start + 2.0, 308.0, end, 330.0));
            }
            Section::Colours => {
                colours(&pen);
                let words = match set.from {
                    From::Cover => "The cover’s colours, behind the song",
                    From::Accent => "Your accent colour, behind the song",
                };
                pen.text(words, &texts.label, WHITE, area);
                let all = [Colours::Flow, Colours::Still, Colours::Off].map(Part::Colours);
                let names = ["Flowing", "Still", "Off"];
                choose(&pen, &all, &names, self.marks.colours.now());
                pick(&pen, Pick::From);
                label(&pen, "They come from", 352.0);
            }
            Section::Bars => {
                pen.rounded(full(island::flow::BLACK), area, 18.0);
                let (small, large) = set.bars.amount.counts();
                let (accent, row) = match &f.playing {
                    Some(p) => (p.what.accent, p.wave.clone()),
                    None => (PEACH, spread(&wave(self.flowed as f64, 0.95), large)),
                };
                let y = area.top + 55.0;
                let r = rect(start + 36.0, y - 27.0, start + 250.0, y + 27.0);
                let c = pen.bar_tint(set.bars, accent);
                pen.bars(&row, r, set.bars, c)?;
                let r = rect(end - 104.0, y - 17.0, end - 52.0, y + 17.0);
                pen.bars(&spread(&row, small), r, set.bars, c)?;
                let all = [Amount::Few, Amount::Normal, Amount::Many].map(Part::Amount);
                let names = ["Few", "Some", "Many"];
                choose(&pen, &all, &names, self.marks.amount.now());
                let all = [false, true].map(Part::Below);
                let names = ["From the middle", "From the bottom"];
                choose(&pen, &all, &names, self.marks.below.now());
                for (p, words) in [
                    (Pick::Drawn, "Drawn as"),
                    (Pick::Paint, "Coloured"),
                    (Pick::Hears, "They hear"),
                ] {
                    before(&pen, words, p);
                    pick(&pen, p);
                }
                let about = match set.hears {
                    Hears::Player => {
                        "A call or a game doesn’t move them. Before Windows 10 version 2004, it’s the whole PC."
                    }
                    Hears::Everything => "They move to any sound, also to a call or a game.",
                };
                pen.text(about, &texts.time, GREY, rect(start + 2.0, 460.0, end, 482.0));
            }
            Section::Activity => {
                let about = "Claude Code and Codex, once they’re connected under Apps";
                toggle(&pen, Toggle::Chats, "Show whose turn it is", about);
                let about = "On the page of a chat. It’s never saved";
                toggle(&pen, Toggle::Said, "What you ask and what they answer", about);
                let about = "A timer beside the song, or whoever needs you";
                toggle(&pen, Toggle::Second, "A second island", about);
                let about = "Drag it, two fingers on a touchpad, or Shift and the wheel";
                toggle(&pen, Toggle::Swipe, "Swipe to the next one", about);
                let all = [Turns::Open, Turns::Note, Turns::Quiet].map(Part::Turns);
                let names = ["Opens its page", "A few words", "Nothing"];
                choose(&pen, &all, &names, self.marks.turns.now());
                label(&pen, "When it’s your turn", 288.0);
                label(&pen, "How long a chat stays after that", 362.0);
                pick(&pen, Pick::Pair);
                label(&pen, "The second island is", 434.0);
            }
            Section::Privacy => self.privacy(&mut pen, &list)?,
            Section::Apps | Section::History => {}
            Section::Player => {
                colours(&pen);
                shown = pen.see;
                for (e, words) in [
                    (Extra::Bars, "Moving bars"),
                    (Extra::Volume, "Volume"),
                    (Extra::Progress, "Progress"),
                    (Extra::Modes, "Shuffle, repeat"),
                    (Extra::Genius, "Genius button"),
                    (Extra::Icon, "App icon"),
                ] {
                    let t = Toggle::Extra(e);
                    small(&pen, Part::Toggle(t), words, self.marks.switches[t.slot()].now(), 0.0);
                }
                for (p, words) in [
                    (Pick::Corner, "Corner"),
                    (Pick::Foot, "At the bottom"),
                    (Pick::Cover, "Cover"),
                    (Pick::Hand, "Cover side"),
                ] {
                    before(&pen, words, p);
                    pick(&pen, p);
                }
            }
            Section::Shelf => {
                let about = "They stay in their folder as well";
                toggle(&pen, Toggle::Screenshots, "Keep new screenshots on the shelf", about);
                let about = "Click a link’s note to open it";
                toggle(&pen, Toggle::Copied, "Show copied colours and links", about);
                let r = rect(start + 2.0, 184.0, end, 214.0);
                pen.text("Timers to choose from, in minutes", &texts.artist, WHITE, r);
                label(&pen, "A round of focus, in minutes", 330.0);
                let timers = set.timers.iter().take(5).enumerate();
                let rounds = set.focus.iter().enumerate().map(|(i, m)| (ROUNDS + i, m));
                for (i, m) in timers.chain(rounds) {
                    let (Some(a), Some(b)) = (place(Part::Less(i)), place(Part::More(i))) else {
                        continue;
                    };
                    let n = if i >= ROUNDS { 2 } else { set.timers.len().min(5) } as f32;
                    let half = (end - start - 10.0 * (n - 1.0)) / n / 2.0;
                    let middle = (a.left + b.right) / 2.0;
                    let top = a.bottom - 80.0;
                    pen.rounded(TILE, rect(middle - half, top, middle + half, top + 88.0), 14.0);
                    let r = rect(middle - half, top + 8.0, middle + half, top + 46.0);
                    let words = match i {
                        ROUNDS => format!("{m} of work"),
                        i if i > ROUNDS => format!("{m} of a break"),
                        _ => m.to_string(),
                    };
                    pen.text(&words, &texts.note, WHITE, r);
                    for (part, a, up) in [(Part::Less(i), a, false), (Part::More(i), b, true)] {
                        let c = if self.over(part) { pen.tint() } else { GROOVE };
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
                toggle(&pen, Toggle::Start, "Start with Windows", about);
                let about = "A short note when it goes on or off";
                toggle(&pen, Toggle::Caps, "Show Caps Lock", about);
                let about = "On the page with the controls";
                toggle(&pen, Toggle::Mixer, "A volume for each app", about);
                let about = "It can show how far things are, and ask you something";
                toggle(&pen, Toggle::Commands, "Listen to the island command", about);
                let about = "Who was on the island, and what for. It stays on this PC";
                toggle(&pen, Toggle::History, "Keep a history", about);
                for (part, words, about, go) in [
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
                    (
                        Part::Reset,
                        "Start over",
                        "Everything here back to how it came. The shelf and the history stay",
                        if self.sure == Some(Part::Reset) { "Sure?" } else { "Reset" },
                    ),
                ] {
                    row(&pen, part, words, about, go);
                }
            }
            Section::Keys => {
                let about = "They work wherever you are, also while the island is out of sight.";
                label(&pen, about, 66.0);
                pen.clip(rect(0.0, KEYS - 4.0, room.wide, room.high));
                for (i, (name, all)) in Deed::GROUPS.iter().enumerate() {
                    let y = deeds(&self.n, i);
                    let r = rect(start + 2.0, y + 6.0, end, y + 28.0);
                    pen.text(name, &texts.artist, GREY, r);
                    for d in *all {
                        let a = deed(&self.n, *d);
                        if a.bottom > KEYS - 10.0 && a.top < room.high {
                            self.deed(&pen, f, *d, a);
                        }
                    }
                }
                pen.unclip();
                self.scrolled(&pen, KEYS);
            }
            Section::Mouse => {
                label(&pen, "Once it’s open", 66.0);
                for (i, (key, words)) in [
                    ("Tab", "The next page, with Shift the one before"),
                    ("Arrows", "From button to button, and along a bar"),
                    ("Enter", "Press the button"),
                    ("Space", "Play or pause"),
                    ("Esc", "Close it, and go on where you were"),
                ]
                .into_iter()
                .enumerate()
                {
                    let y = 98.0 + 36.0 * i as f32;
                    let cap = rect(start, y, start + 74.0, y + 28.0);
                    pen.rounded(TILE, cap, 8.0);
                    pen.text(key, &texts.label, WHITE, cap);
                    pen.text(words, &texts.artist, GREY, rect(start + 90.0, y, end, y + 28.0));
                }
                let about = "On the page with the clock, just type a timer. These windows know the same keys.";
                pen.text(about, &texts.time, FAINT, rect(start + 2.0, 278.0, end, 302.0));
                pick(&pen, Pick::Wheel);
                label(&pen, "The wheel, on a song", 314.0);
                pick(&pen, Pick::Middle);
                label(&pen, "A click with the wheel", 394.0);
            }
            Section::Hiding => {
                let all = [false, true].map(Part::Hides);
                let names = ["Always there", "Only on hover"];
                choose(&pen, &all, &names, self.marks.hides.now());
                let about = "A question, your turn, a timer, or something that’s done";
                toggle(&pen, Toggle::Comes, "Come out when it needs you", about);
                let about =
                    "Take the handle that comes out below it, and push it up as fast as you like";
                toggle(&pen, Toggle::Throws, "Throw it up to get rid of it", about);
                for (i, words) in [
                    "To bring it back, rest the pointer at the top edge, where it was.",
                    "To hide it for an hour, right-click it.",
                    "To always have it there again, pull it down.",
                ]
                .into_iter()
                .enumerate()
                {
                    let y = 276.0 + 24.0 * i as f32;
                    pen.text(words, &texts.artist, GREY, rect(start + 2.0, y, end, y + 24.0));
                }
            }
            Section::Updates => {
                let (about, go) = &f.update;
                let words = format!("Island {}", Version::this());
                row(&pen, Part::Check, &words, about, go);
                let about = "Opens the page of this version";
                row(&pen, Part::News, "What’s new", about, "Show");
                let about = "It’s open source under the MIT licence";
                row(&pen, Part::Licences, "Licences", about, "Open");
                let about = "Opens a page on GitHub, where you say what happened";
                row(&pen, Part::Report, "Something’s wrong?", about, "Tell us");
                if f.updates {
                    let all = [Updates::Alone, Updates::Tell, Updates::Off].map(Part::Updates);
                    let names = ["Install", "Tell me", "Never look"];
                    choose(&pen, &all, &names, self.marks.updates.now());
                    label(&pen, "When there’s a new version", 200.0);
                    let about = match set.updates {
                        Updates::Alone => "Installs it by itself while nothing is going on.",
                        Updates::Tell => "A note says so, and a click on it installs it.",
                        Updates::Off => "You can still look for one up here.",
                    };
                    pen.text(about, &texts.time, GREY, rect(start + 2.0, 268.0, end, 290.0));
                }
            }
        }
        let moves = (1.0 - self.marks.colours.now()).clamp(0.0, 1.0);
        for (d, track) in dials(self.section, room) {
            pen.settle();
            pen.see *= match d {
                // what's off has nothing to set
                Dial::Strength | Dial::Waves => 0.35 + 0.65 * on,
                Dial::Speed => 0.35 + 0.65 * moves,
                Dial::After => 0.35 + 0.65 * self.marks.hides.now().clamp(0.0, 1.0),
                Dial::Glide => 0.35 + 0.65 * self.marks.titles.now().min(1.0),
                Dial::Every => 0.35 + 0.65 * (self.marks.titles.now() - 1.0).max(0.0),
                _ => 1.0,
            };
            let r = rect(start + 2.0, track.y - 12.0, track.left - 8.0, track.y + 12.0);
            let every = format!("Every {:.0} s", set.titles.every);
            let stays = match set.stays {
                0.0 => "Not at all".to_string(),
                m => format!("{m:.0} min"),
            };
            let after = format!("After {:.1} s", set.after);
            let size = format!("Size {:.0}%", set.size * 100.0);
            let notes = format!("Notes {:.1} s", set.notes);
            let wide = format!("Width {:.0}", set.wide);
            let early = match set.early {
                0.0 => "On time".to_string(),
                s if s > 0.0 => format!("{s:.1} s earlier"),
                s => format!("{:.1} s later", -s),
            };
            let words = match d {
                Dial::Wide => &wide,
                Dial::Early => &early,
                Dial::Notes => &notes,
                Dial::After => &after,
                Dial::Size => &size,
                Dial::Every => &every,
                Dial::Stays => &stays,
                _ => d.name(),
            };
            pen.text(words, &texts.artist, WHITE, r);
            let is = |t: Option<Touch>| matches!(t, Some(Touch::Dial(o, _)) if o == d);
            let over = is(self.held) || (self.held.is_none() && is(self.hover));
            if matches!(d, Dial::Place | Dial::Early) {
                // a place rather than an amount, so nothing fills up
                pen.groove(track, 0.0, pen.tint(), over);
                let x = track.left + (track.right - track.left) * d.of(set);
                pen.pill(pen.tint(), rect(x - 14.0, track.y - 5.0, x + 14.0, track.y + 5.0));
            } else {
                pen.groove(track, d.of(set), pen.tint(), over);
            }
        }
        match (self.section, self.n.opened) {
            (Section::Apps | Section::History, Opened::Entry) => {
                self.one_entry(&mut pen, f, &list)?
            }
            (Section::Apps, Opened::Card { .. }) => self.one_app(&mut pen, f, &list)?,
            (Section::Apps, _) => self.directory(&mut pen, f, &list)?,
            (Section::History, _) => self.history(&mut pen, f, &list)?,
            _ => {}
        }
        pen.settle();
        if let Some(a) = self.focus.and_then(|t| self.ring(t, &list)) {
            let r = rect(a.left - 3.0, a.top - 3.0, a.right + 3.0, a.bottom + 3.0);
            pen.line_box(r, 14.0, 1.8, pen.tint());
        }
        // folded in, the names come out one by one
        if let Some(Touch::Part(Part::Section(s))) = self.hover
            && room.side < 0.5
            && let Some(a) = place(Part::Section(s))
        {
            pen.settle();
            let wide = pen.ink.measure(s.name()) + 24.0;
            let r = rect(a.right + 8.0, a.top + 2.0, a.right + 8.0 + wide, a.bottom - 2.0);
            pen.rounded([0.2, 0.2, 0.22, 1.0], r, 9.0);
            pen.text(s.name(), &texts.label, WHITE, r);
        }
        pen.settle();
        if shown > 0.0 {
            let playing = Some(f.playing.clone().unwrap_or_else(|| sample(f.palette, set)));
            let volume = f.volume.or(Some(Volume { percent: 60, muted: false }));
            let player = Layout::of(None, false, set, true);
            let words = Some(self.sung(set));
            let (extras, bars) = (set.extras, set.bars);
            let rest = Scene::empty(NO_POSE);
            let scene = Scene { playing, volume, extras, bars, player, words, ..rest };
            let high =
                scene.playing.as_ref().map_or(0.0, |p| Page::Player(scene.layout(p)).height());
            // also when there is more to it
            let by = (area.bottom - area.top - 16.0) / high.max(1.0);
            let by = by.min(0.8);
            let left = (area.left + area.right - WIDTH * by) / 2.0;
            let top = (area.top + area.bottom - high * by) / 2.0;
            ink.preview(t, then(stretch(by, left, top), world), shown, &scene)?;
        }
        if self.section == Section::Small {
            let playing = Some(f.playing.clone().unwrap_or_else(|| sample(f.palette, set)));
            let (small, words) = (Small::new(set, true), Some(self.sung(set)));
            let (extras, bars) = (set.extras, set.bars);
            let scene = Scene { playing, small, words, extras, bars, ..Scene::empty(NO_POSE) };
            let by = ((area.right - area.left - 24.0) / small.wide).min(1.25);
            let (x, y) = ((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0);
            // it's black on black without an outline
            let mut pen = Pen::new(ink, t, world, 9.0)?;
            let (half, high) = (small.wide * by / 2.0, 20.0 * by);
            pen.rounded(TILE, rect(x - half, y - high, x + half, y + high), 17.0 * by);
            pen.settle();
            let at = then(stretch(by, x - half, y - high), world);
            ink.preview_small(t, at, &scene)?;
        }
        if self.section == Section::Lyrics {
            let y = (area.top + area.bottom) / 2.0;
            let by = 1.3;
            let half = (area.right - area.left - 32.0) / 2.0 / by;
            let at = then(stretch(by, (area.left + area.right) / 2.0, y), world);
            ink.preview_words(t, at, rect(-half, -21.0, half, 21.0), &self.sung(set))?;
        }
        Ok(())
    }

    /// A few words that light up like those of a song.
    fn sung(&self, set: &Settings) -> Verse {
        let l = Lyrics::sample();
        // nothing moves without motion, but one is lit
        let time = if self.time > 0.0 { self.time % 10.5 } else { 4.0 };
        Verse::new(&l, l.moment(time), set.sung)
    }

    /// Around what the Tab key is at.
    fn ring(&self, t: Touch, list: &[(Part, Area)]) -> Option<Area> {
        match t {
            Touch::Part(p) => list.iter().find(|(o, _)| *o == p).map(|(_, a)| *a),
            Touch::Dial(d, _) => {
                let all = dials(self.section, self.n.room);
                let (_, t) = all.into_iter().find(|(o, _)| *o == d)?;
                let (top, bottom) = (t.y - 9.0, t.y + 9.0);
                Some(Area { left: t.left - 6.0, top, right: t.right + 6.0, bottom })
            }
        }
    }

    /// All apps, the ones that were there first.
    fn directory(&self, pen: &mut Pen, f: &Facts, list: &[(Part, Area)]) -> Result<()> {
        let n = &self.n;
        let place = |p: Part| list.iter().find(|(o, _)| *o == p).map(|(_, a)| *a);
        let texts = &pen.ink.texts;
        if let Some(a) = place(Part::Search) {
            let words = &self.lists.words;
            pen.rounded(if self.over(Part::Search) { GROOVE } else { TILE }, of(a), 13.0);
            pen.sign(sign::SEARCH, false, GREY, a.left + 21.0, a.middle().1);
            let left = a.left + 40.0;
            let r = rect(left, a.top, a.right - 34.0, a.bottom);
            if words.is_empty() {
                pen.text("Search apps", &texts.artist, GREY, r);
            } else {
                pen.text(words, &texts.artist, WHITE, r);
                let x = (left + pen.ink.measure(words) + 1.0).min(r.right);
                pen.line((x, a.top + 10.0), (x, a.bottom - 10.0), 1.4, pen.tint());
                pen.sign(sign::CROSS, false, GREY, a.right - 19.0, a.middle().1);
            }
        }
        let choose = |pen: &Pen, all: &[Part], names: &[&str], at: f32| {
            let cells: Vec<_> = all.iter().filter_map(|p| place(*p)).collect();
            pen.choices(&cells, names, at, |i| self.over(all[i]));
        };
        let all = [Who::All, Who::NoBrowsers, Who::Picked].map(Part::Who);
        let names = ["Every app", "No browsers", "Only picked"];
        choose(pen, &all, &names, self.marks.who.now());
        let names = ["All", "Music", "Video", "Browsers", "Tools"];
        choose(pen, &KINDS.map(Part::Kind), &names, self.marks.kind.now());
        let (left, right) = n.room.page(Section::Apps);
        let what = match f.settings.apps.who {
            Who::All => "Everyone may, except those you take off",
            Who::NoBrowsers => "Browsers only if you add them",
            Who::Picked => "Only those you add",
        };
        if right - left > 700.0 {
            pen.text(what, &texts.time_right, GREY, rect(left + 450.0, 112.0, right, 144.0));
        }

        let shown = apps::found(&f.cards, self.lists.kind, &self.lists.words);
        pen.clip(rect(0.0, CARDS - 6.0, n.room.wide, n.room.high));
        if shown.is_empty() {
            let words = format!(
                "Nobody here is called “{}”. Play something, and its app shows up.",
                self.lists.words.trim()
            );
            pen.text(&words, &texts.artist, GREY, rect(left + 2.0, CARDS, right, CARDS + 34.0));
        }
        for (others, words) in [(false, "On your PC"), (true, "Works with the island")] {
            if let Some(y) = heading(n, others) {
                pen.text(words, &texts.title, WHITE, rect(left + 2.0, y - 2.0, right, y + 26.0));
            }
        }
        for (i, at) in shown.iter().enumerate() {
            let a = card(n, i);
            if a.bottom < CARDS - 6.0 || a.top > n.room.high {
                continue;
            }
            let c = &f.cards[*at];
            let over = self.over(Part::Card(i));
            pen.rounded(if over { GROOVE } else { TILE }, of(a), 16.0);
            let b = add(a);
            let x = a.left + 70.0;
            // one line of words sits a little lower than two
            let short = pen.ink.measure_small(&c.about) * 1.05 < b.left - 10.0 - x;
            let y = a.top + if short { 8.0 } else { 0.0 };
            pen.text(
                &c.name,
                &texts.small_title,
                WHITE,
                rect(x, y + 10.0, b.left - 10.0, y + 30.0),
            );
            let r = rect(x, y + 31.0, b.left - 10.0, y + 66.0);
            pen.text(&c.about, &texts.about, GREY, r);
            let (over, on) = (self.over(Part::Add(i)), f.is_on(c));
            let (mx, my) = b.middle();
            if on {
                let back = if over { pen.tint() } else { thin(pen.tint(), 0.16) };
                pen.rounded(back, of(b), 10.0);
                let c = if over { DARK } else { pen.tint() };
                pen.line((mx - 5.5, my + 0.5), (mx - 1.5, my + 4.5), 1.8, c);
                pen.line((mx - 1.5, my + 4.5), (mx + 6.0, my - 4.0), 1.8, c);
            } else {
                if over {
                    pen.rounded(pen.tint(), of(b), 10.0);
                } else {
                    pen.line_box(of(b), 10.0, 1.0, GROOVE);
                }
                let c = if over { DARK } else { WHITE };
                pen.line((mx - 5.5, my), (mx + 5.5, my), 1.6, c);
                pen.line((mx, my - 5.5), (mx, my + 5.5), 1.6, c);
            }
            tile(pen, f, &c.logo, sign_of(c.kind), a.left + 36.0, my, 44.0)?;
        }
        pen.unclip();
        self.scrolled(pen, CARDS);
        Ok(())
    }

    /// What it looks at, saves and sends.
    fn privacy(&self, pen: &mut Pen, list: &[(Part, Area)]) -> Result<()> {
        let texts = &pen.ink.texts;
        let (start, end) = self.n.room.page(Section::Privacy);
        let rows = [
            (
                Part::Log,
                sign::HISTORY,
                "Who was on the island",
                "The history lists them all",
                "History",
            ),
            (Part::Files, sign::FOLDER, "Everything it saves", "In one folder, as text", "Open"),
        ];
        for (part, sign, words, about, go) in rows {
            let Some((_, a)) = list.iter().find(|(p, _)| *p == part) else { continue };
            pen.rounded(TILE, rect(start, a.top - 7.0, end, a.bottom + 7.0), 13.0);
            pen.sign(sign, true, pen.tint(), start + 26.0, a.middle().1);
            let (left, right) = (start + 52.0, a.left - 8.0);
            let r = rect(left, a.top - 3.0, right, a.top + 18.0);
            pen.text(words, &texts.small_title, WHITE, r);
            let r = rect(left, a.top + 16.0, right, a.bottom + 3.0);
            pen.text(about, &texts.time, GREY, r);
            let over = self.over(part);
            pen.rounded(if over { pen.tint() } else { GROOVE }, of(*a), 11.0);
            pen.text(go, &texts.label, if over { DARK } else { WHITE }, of(*a));
        }
        pen.clip(rect(0.0, WORDS - 4.0, self.n.room.wide, self.n.room.high));
        let top = WORDS - self.n.scroll;
        let mut all = Vec::new();
        policy(pen.ink, self.n.room, |line, y| all.push((line, y)));
        for (line, y) in all {
            let y = top + y;
            if y > self.n.room.high || y < WORDS - 160.0 {
                continue;
            }
            match line {
                Policy::Words(words) => {
                    pen.text(words, &texts.about, WHITE, rect(start + 2.0, y, end - 8.0, y + 80.0));
                }
                Policy::Heading(words) => {
                    pen.text(words, &texts.title, WHITE, rect(start + 2.0, y, end, y + 28.0));
                }
                Policy::Item(item) => {
                    let (x, side) = (start + 18.0, 17.0);
                    let tile = rect(x - side, y + 1.0, x + side, y + 1.0 + 2.0 * side);
                    pen.rounded(TILE, tile, 10.0);
                    pen.sign(sign_about(item.sign), false, pen.tint(), x, y + 1.0 + side);
                    let left = start + ASIDE;
                    let r = rect(left, y, end - 8.0, y + 20.0);
                    pen.text(item.title, &texts.small_title, WHITE, r);
                    let r = rect(left, y + 20.0, end - 8.0, y + 160.0);
                    pen.text(item.text, &texts.about, GREY, r);
                }
            }
        }
        pen.unclip();
        self.scrolled(pen, WORDS);
        Ok(())
    }

    /// Where in the list this is.
    fn scrolled(&self, pen: &Pen, top: f32) {
        let (room, longest) = (self.n.room, longest(self.section, &self.n));
        if longest <= 0.0 {
            return;
        }
        let high = room.high - top - 16.0;
        let long = (high * high / (high + longest)).max(28.0);
        let y = top + (high - long) * (self.n.scroll / longest).clamp(0.0, 1.0);
        let r = rect(room.wide - 11.0, y, room.wide - 7.0, y + long);
        pen.rounded(GROOVE, r, 2.0);
    }

    fn head(&self, pen: &mut Pen, place: Option<Area>) {
        let Some(a) = place else { return };
        pen.rounded(if self.over(Part::Back) { GROOVE } else { TILE }, of(a), 11.0);
        pen.sign(sign::BACK, false, WHITE, a.middle().0, a.middle().1);
        let words = if self.lists.entry.is_some() && self.lists.card.is_some() {
            self.lists.card.as_ref().map_or("", |c| c.0.as_str())
        } else {
            self.section.name()
        };
        let r = rect(a.right + 12.0, a.top, a.right + 400.0, a.bottom);
        pen.text(words, &pen.ink.texts.artist, GREY, r);
    }

    /// One app: whether it may be there, and what it did.
    fn one_app(&self, pen: &mut Pen, f: &Facts, list: &[(Part, Area)]) -> Result<()> {
        let Some(c) = self.lists.card(f) else { return Ok(()) };
        let place = |p: Part| list.iter().find(|(o, _)| *o == p).map(|(_, a)| *a);
        let texts = &pen.ink.texts;
        self.head(pen, place(Part::Back));
        let (left, right) = self.n.room.page(Section::Apps);
        pen.text(&c.name, &texts.heading, WHITE, rect(left + 72.0, 66.0, right, 98.0));
        pen.text(&c.about, &texts.artist, GREY, rect(left + 72.0, 98.0, right, 120.0));
        tile(pen, f, &c.logo, sign_of(c.kind), left + 28.0, 93.0, 56.0)?;
        if let Some(a) = place(Part::Flip) {
            pen.rounded(if self.over(Part::Flip) { GROOVE } else { TILE }, of(a), 13.0);
            let (words, about) = if c.kind == Kind::Tool {
                (
                    "May use the island",
                    "Show how far it is, ask you something, and add to the shelf",
                )
            } else {
                ("May show its songs", "And be controlled from the island")
            };
            pen.text(
                words,
                &texts.small_title,
                WHITE,
                rect(a.left + 16.0, a.top + 4.0, a.right - 62.0, a.top + 25.0),
            );
            pen.text(
                about,
                &texts.time,
                GREY,
                rect(a.left + 16.0, a.top + 23.0, a.right - 62.0, a.bottom - 4.0),
            );
            pen.switch(self.marks.flip.now(), a.right - 14.0, a.middle().1);
        }
        if let Some(a) = place(Part::Connect) {
            pen.rounded(TILE, rect(left, a.top - 7.0, right, a.bottom + 7.0), 13.0);
            let Some(agent) = f.agent(c) else { return Ok(()) };
            let name = agent.program();
            let codex = agent == Agent::Codex;
            let (words, about, go) = match f.link(agent) {
                Link::On if codex => (
                    "Connected".into(),
                    "Allow it once in Codex as well, with /hooks",
                    "Disconnect",
                ),
                Link::On => {
                    ("Connected".into(), "It asks here, and shows whose turn it is", "Disconnect")
                }
                Link::Old => (
                    format!("{name} can do more now"),
                    "Adds a few more hooks, which show whose turn it is",
                    "Update",
                ),
                Link::Off => (
                    format!("Connect {name}"),
                    "Adds hooks to its settings, and keeps a copy of how they were",
                    "Connect",
                ),
                Link::Missing => {
                    (format!("{name} isn’t on this PC"), "Once it is, connect it here", "")
                }
                Link::Broken => (
                    "Its settings can’t be read".into(),
                    "There’s a mistake in the file, so it stays as it is",
                    "",
                ),
            };
            let x = left + 16.0;
            pen.text(
                &words,
                &texts.small_title,
                WHITE,
                rect(x, a.top - 3.0, a.left - 8.0, a.top + 18.0),
            );
            pen.text(about, &texts.time, GREY, rect(x, a.top + 16.0, a.left - 8.0, a.bottom + 3.0));
            if !go.is_empty() {
                let over = self.over(Part::Connect);
                pen.rounded(if over { pen.tint() } else { GROOVE }, of(a), 11.0);
                pen.text(go, &texts.label, if over { DARK } else { WHITE }, of(a));
            }
        }
        let y = first_entry(&self.n) - 32.0;
        let nothing = !matches!(self.n.opened, Opened::Card { lately: 1.., .. });
        let words = if nothing { "It wasn’t on the island lately" } else { "Lately" };
        pen.text(words, &texts.artist, GREY, rect(left + 2.0, y, right, y + 24.0));
        for (i, (_, e)) in self.lists.entries(self.section, f).enumerate() {
            let Some(a) = place(Part::Entry(i)) else { break };
            self.line(pen, f, e, i, a)?;
        }
        Ok(())
    }

    /// Everyone who was there, newest first.
    fn history(&self, pen: &mut Pen, f: &Facts, list: &[(Part, Area)]) -> Result<()> {
        let place = |p: Part| list.iter().find(|(o, _)| *o == p).map(|(_, a)| *a);
        let texts = &pen.ink.texts;
        let all = Which::ALL.map(Part::Which);
        let cells: Vec<_> = all.iter().filter_map(|p| place(*p)).collect();
        let names = ["Everything", "Questions", "Shown", "Mic, camera"];
        pen.choices(&cells, &names, self.marks.which.now(), |i| self.over(all[i]));
        if let Some(a) = place(Part::Clear).filter(|_| !f.history.is_empty()) {
            let over = self.over(Part::Clear);
            let sure = self.sure == Some(Part::Clear);
            pen.rounded(
                if sure {
                    pen.tint()
                } else if over {
                    GROOVE
                } else {
                    TILE
                },
                of(a),
                11.0,
            );
            let words = if sure { "Sure?" } else { "Clear" };
            pen.text(words, &texts.label, if sure { DARK } else { WHITE }, of(a));
        }
        let (left, right) = self.n.room.page(Section::History);
        if self.n.entries == 0 {
            let words = if !f.settings.history {
                "The history is off. You can turn it on under General."
            } else if f.history.is_empty() {
                "Nobody was here yet. Whoever shows or asks something is listed from now on."
            } else {
                "Nothing like that happened yet."
            };
            pen.text(words, &texts.artist, GREY, rect(left + 2.0, ENTRIES, right, ENTRIES + 30.0));
        }
        pen.clip(rect(0.0, ENTRIES - 4.0, self.n.room.wide, self.n.room.high));
        for (i, (_, e)) in self.lists.entries(self.section, f).enumerate() {
            let a = entry(&self.n, i);
            if a.bottom < ENTRIES - 4.0 {
                continue;
            }
            if a.top > self.n.room.high {
                break;
            }
            self.line(pen, f, e, i, a)?;
        }
        pen.unclip();
        self.scrolled(pen, ENTRIES);
        Ok(())
    }

    /// One line of the history.
    fn line(&self, pen: &Pen, f: &Facts, e: &Entry, i: usize, a: Area) -> Result<()> {
        let texts = &pen.ink.texts;
        pen.rounded(if self.over(Part::Entry(i)) { GROOVE } else { TILE }, of(a), 13.0);
        let y = a.middle().1;
        let when = history::when(others::wall_clock(e.at), others::wall_clock(f.minute * 60 + 59));
        let right = a.right - 16.0;
        pen.text(&when, &texts.time_right, GREY, rect(right - 110.0, a.top, right, a.bottom));
        let left = result(pen, e, right - 116.0, y);
        let x = a.left + 54.0;
        // whose it is, unless the words say so
        let words = said_of(e);
        let words = if e.times > 1 { format!("{words}  ×{}", e.times) } else { words };
        let mut below = vec![e.right.as_str()];
        below.extend([e.detail.as_str()].into_iter().filter(|t| !t.is_empty()));
        pen.text(
            &words,
            &texts.small_title,
            WHITE,
            rect(x, a.top + 6.0, left - 10.0, a.top + 28.0),
        );
        let below = below.join("  ·  ");
        pen.text(&below, &texts.time, GREY, rect(x, a.top + 27.0, left - 10.0, a.bottom - 5.0));
        tile(pen, f, &e.logo, sign_for(e), a.left + 28.0, y, 32.0)
    }

    /// Everything that's known about one of them.
    fn one_entry(&self, pen: &mut Pen, f: &Facts, list: &[(Part, Area)]) -> Result<()> {
        let Some(e) = self.lists.entry(f) else { return Ok(()) };
        let back = list.iter().find(|(p, _)| *p == Part::Back).map(|(_, a)| *a);
        let texts = &pen.ink.texts;
        self.head(pen, back);
        let (left, right) = self.n.room.page(self.section);
        pen.text(&said_of(e), &texts.heading, WHITE, rect(left + 72.0, 66.0, right, 98.0));
        let at = others::wall_clock(e.at);
        let when = history::when(at, others::wall_clock(f.minute * 60 + 59));
        pen.text(&when, &texts.artist, GREY, rect(left + 72.0, 98.0, right, 120.0));
        tile(pen, f, &e.logo, sign_for(e), left + 28.0, 93.0, 56.0)?;
        let mut y = 138.0;
        if !e.detail.is_empty() {
            pen.rounded([0.0, 0.0, 0.0, 0.45], rect(left, y, right, y + 104.0), 13.0);
            let r = rect(left + 16.0, y + 13.0, right - 16.0, y + 94.0);
            pen.text(&e.detail, &texts.code, WHITE, r);
            y += 118.0;
        }
        let times = if e.times > 1 {
            format!("{} times, the last one then", e.times)
        } else {
            String::new()
        };
        let all = [
            ("Who", e.who.as_str()),
            ("Permission", &e.right),
            ("Where", &e.folder),
            ("Its own rules", &e.mode),
            ("Came through", &e.through),
            ("How often", &times),
        ];
        let some: Vec<_> = all.into_iter().filter(|(_, v)| !v.is_empty()).collect();
        let high = 34.0 * (some.len() + 1) as f32;
        pen.rounded(TILE, rect(left, y, right, y + high + 8.0), 13.0);
        y += 4.0;
        for (name, value) in some {
            pen.text(name, &texts.artist, GREY, rect(left + 16.0, y, left + 140.0, y + 34.0));
            pen.text(value, &texts.artist, WHITE, rect(left + 146.0, y, right - 16.0, y + 34.0));
            y += 34.0;
        }
        pen.text(
            "What came of it",
            &texts.artist,
            GREY,
            rect(left + 16.0, y, left + 140.0, y + 34.0),
        );
        let wide = pen.ink.measure_small(came(e)) + 20.0;
        result(pen, e, left + 146.0 + wide, y + 17.0);
        Ok(())
    }
}

/// A piece of the words about privacy.
enum Policy {
    Words(&'static str),
    Heading(&'static str),
    Item(&'static Item),
}

/// What's left of the text beside the icons.
const ASIDE: f32 = 50.0;

/// Tells where each of them goes, and returns how high they are together.
fn policy(ink: &Ink, room: Room, mut put: impl FnMut(Policy, f32)) -> f32 {
    let (start, end) = room.page(Section::Privacy);
    let wide = end - 8.0 - start;
    let high = |words: &str, wide: f32| 16.0 * ink.measure_about(words, wide) as f32;
    put(Policy::Words(privacy::INTRO), 4.0);
    let mut y = 4.0 + high(privacy::INTRO, wide - 2.0) + 16.0;
    for (title, items) in privacy::GROUPS {
        put(Policy::Heading(title), y);
        y += 38.0;
        for item in items {
            put(Policy::Item(item), y);
            y += (20.0 + high(item.text, wide - ASIDE)).max(36.0) + 16.0;
        }
        y += 10.0;
    }
    y - 16.0
}

fn sign_about(s: Sign) -> char {
    match s {
        Sign::Music => sign::MUSIC,
        Sign::Microphone => sign::MICROPHONE,
        Sign::Copy => sign::COPY,
        Sign::Photo => sign::PHOTO,
        Sign::Chat => sign::CHAT,
        Sign::Pc => sign::PC,
        Sign::History => sign::HISTORY,
        Sign::Shelf => sign::SHELF,
        Sign::Folder => sign::FOLDER,
        Sign::Update => sign::UPDATES,
        Sign::Words => sign::WORDS,
        Sign::Globe => sign::GLOBE,
        Sign::Shield => sign::SHIELD,
    }
}

/// `Spotify showed its songs`, unless the words say whose they are.
fn said_of(e: &Entry) -> String {
    let own = matches!(e.kind, history::Kind::Asked | history::Kind::Told);
    let mut letters = e.what.chars();
    match letters.next() {
        _ if e.what.starts_with(&e.who) => e.what.clone(),
        Some(first) if !own => format!("{} {}{}", e.who, first.to_lowercase(), letters.as_str()),
        _ => format!("{}: {}", e.who, e.what),
    }
}

/// What came of it, in a word or two.
fn came(e: &Entry) -> &str {
    match (e.end.as_str(), e.kind) {
        ("", history::Kind::Asked) => "Waiting",
        ("", _) => "Going on",
        (end, _) => end,
    }
}

/// The same on a pill that ends at `right`. Returns where it starts.
fn result(pen: &Pen, e: &Entry, right: f32, y: f32) -> f32 {
    const GOOD: Paint = [0.42, 0.86, 0.55, 1.0];
    const BAD: Paint = [1.0, 0.47, 0.43, 1.0];
    let c = match e.tone() {
        Some(true) => GOOD,
        Some(false) => BAD,
        None if e.end.is_empty() => pen.tint(),
        None => WHITE,
    };
    let words = came(e);
    let left = right - (pen.ink.measure_small(words) + 20.0).min(150.0);
    let r = rect(left, y - 11.0, right, y + 11.0);
    pen.rounded(thin(c, 0.14), r, 11.0);
    pen.text(words, &pen.ink.texts.time_middle, c, r);
    left
}

fn sign_of(kind: Kind) -> char {
    match kind {
        Kind::Music => sign::MUSIC,
        Kind::Video => sign::VIDEO,
        Kind::Browser => sign::GLOBE,
        Kind::Tool => sign::TERMINAL,
    }
}

fn sign_for(e: &Entry) -> char {
    match e.kind {
        history::Kind::Played => sign::MUSIC,
        history::Kind::Listened => sign::MICROPHONE,
        history::Kind::Watched => sign::CAMERA,
        _ => sign::TERMINAL,
    }
}

/// Someone's icon on a tile, with `x` and `y` in its middle. What's drawn after
/// it has arrived already, so it comes last.
fn tile(pen: &Pen, f: &Facts, logo: &str, or: char, x: f32, y: f32, side: f32) -> Result<()> {
    let half = side / 2.0;
    pen.rounded(TILE, rect(x - half, y - half, x + half, y + half), side * 0.26);
    match f.emblem(logo) {
        Some(e) => pen.emblem(&e, x, y, side * 0.56),
        None => {
            pen.sign(or, side > 40.0, GREY, x, y);
            Ok(())
        }
    }
}

/// Something to show while nothing plays.
fn sample(palette: [Colour; 4], set: &Settings) -> Playing {
    let timeline = Timeline { position: 0.0, at: 0.0, length: 214.0, rate: 1.0, seekable: true };
    Playing {
        name: "Your song".into(),
        shape: set.cover,
        turned: 0.0,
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
        bars: Dance::still().small(0.4, 1.0, set.bars.amount.counts().0),
        wave: Dance::still().row(0.4, 1.0, set.bars.amount.counts().1),
        slides: [None; 3],
        fresh: 1.0,
        badge: None,
    }
}

#[cfg(test)]
mod tests {
    use island::update::{Able, Status};

    use super::*;
    use island::apps::Apps;
    use island::marks::Mark;

    const NOW: u64 = 1_798_121_109;

    fn press(key: u16) -> Event {
        Event::Key(key, Shortcut { win: false, ctrl: false, alt: false, shift: false, key })
    }

    fn entries() -> Vec<Entry> {
        use history::Kind::*;
        let entry =
            |ago: u64, kind, who: &str, logo: &str, what: &str, detail: &str, end: &str| Entry {
                logo: logo.into(),
                detail: detail.into(),
                end: end.into(),
                ..Entry::new(NOW - ago, kind, who, what)
            };
        let claude = |ago, what: &str, right: &str, detail: &str, end: &str| Entry {
            folder: r"C:\Users\me\code\shop".into(),
            right: right.into(),
            mode: "Asks before it does something".into(),
            through: "claude in WindowsTerminal".into(),
            ..entry(ago, Asked, "Claude", "claude", what, detail, end)
        };
        let long = "git log --since=yesterday --pretty=format:'%h %an %s' --no-merges -- src tests assets && cargo test --release --all-targets -- --test-threads=1";
        let mut list = vec![
            claude(4, "Claude wants to run, in shop", "Run commands", long, ""),
            claude(
                400,
                "Claude wants to run, in shop",
                "Run commands",
                "npm test",
                history::ALLOWED,
            ),
            entry(700, Told, "npm", "npm", "npm build", "", history::DONE),
            claude(
                900,
                "Claude wants to change, in shop",
                "Change files",
                r"C:\Users\me\code\shop\src\cart.ts",
                history::IN_TERMINAL,
            ),
            claude(
                1000,
                "Claude wants to run, in shop",
                "Run commands",
                "rm -rf node_modules",
                history::DENIED,
            ),
            entry(2000, Listened, "Zoom", "", "Used the microphone", "", "42 min"),
            entry(2100, Watched, "Zoom", "", "Used the camera", "", "12 min"),
            entry(
                90_000,
                Played,
                "Spotify",
                "Spotify.exe",
                "Showed its songs",
                "Your song, And who sings it",
                history::SHOWN,
            ),
            entry(
                200_000,
                Did,
                "Terminal",
                "",
                "Put 2 files on the shelf",
                "a.png, b.pdf",
                history::DONE,
            ),
        ];
        list[2].times = 3;
        let more = |i| {
            entry(
                300_000 + i * 9000,
                Told,
                "Docker",
                "docker",
                "docker compose",
                "",
                history::FAILED,
            )
        };
        list.extend((0..12u64).map(more));
        list
    }

    fn facts() -> Facts {
        let screen = |main| Screen {
            name: "x".into(),
            area: [0, 0, 1920, 1080],
            scale: 1.0,
            place: 0.5,
            main,
        };
        Facts {
            settings: Settings::default(),
            starts: true,
            screens: vec![screen(true), screen(false)],
            screen: 0,
            cards: apps::directory(
                &Apps { without: vec!["Chrome".into()], ..Apps::default() },
                &["Spotify.exe".into(), "Chrome".into(), "Harp.exe".into()],
                &[("Claude".into(), "claude".into()), ("npm".into(), "npm".into())],
                &["npm".into()],
            ),
            pictures: Vec::new(),
            history: Rc::new((1..).zip(entries()).collect()),
            minute: NOW / 60,
            links: [Link::On, Link::Off],
            playing: None,
            volume: None,
            update: ("Version 1.3.0 is ready to install".into(), "Install"),
            updates: true,
            keys_taken: [false; Deed::COUNT],
            accent: PEACH,
            accents: [[0.4, 0.65, 0.95], [0.95, 0.5, 0.6]],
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
        let main = |timer, on| Menu::main(&[1, 5, 10, 25], timer, on, on, on);
        let menus = [
            ("menu", main(false, false)),
            ("menu-timer", main(true, true)),
            ("menu-file", Menu::file(true)),
        ];
        for (name, menu) in menus {
            let mut m = MenuWindow::open(menu, PEACH, false).unwrap();
            m.hover = m.menu.after(None, false);
            m.draw(9.0).unwrap();
            save(name, &mut m.easel.sheet);
        }
        let f = facts();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        let show = |s: &mut SettingsWindow, f: &Facts, name: &str| {
            s.dirty = true;
            s.frame(f).unwrap();
            save(name, &mut s.easel.sheet);
        };
        for section in Section::ALL {
            s.section = section;
            s.hover = parts(section, s.counts(&f)).last().map(|(p, _)| Touch::Part(*p));
            show(&mut s, &f, &format!("{section:?}").to_lowercase());
        }
        let claude = Lists { card: Some(("Claude".into(), Kind::Tool)), ..Lists::default() };
        let codex = Lists { card: Some(("ChatGPT".into(), Kind::Tool)), ..Lists::default() };
        let one = Lists { entry: Some(1), ..Lists::default() };
        let some = Lists { words: "music".into(), ..Lists::default() };
        s.hover = None;
        for (name, section, lists) in [
            ("app", Section::Apps, claude),
            ("app-codex", Section::Apps, codex),
            ("entry", Section::History, one),
            ("found", Section::Apps, some),
        ] {
            (s.section, s.lists) = (section, lists);
            show(&mut s, &f, name);
        }
        s.lists = Lists::default();
        s.section = Section::Privacy;
        for (name, by) in [("privacy-2", 480.0), ("privacy-end", 1e6)] {
            s.scroll_by(by);
            show(&mut s, &f, name);
        }
        s.scroll_by(-1e6);
        let update = Status::default().words(Able::Store);
        s.section = Section::Updates;
        show(&mut s, &Facts { update, updates: false, ..facts() }, "updates-store");
        (s.section, s.lists) = (Section::Apps, Lists::default());
        let mut folded = facts();
        folded.settings.sidebar = false;
        s.hover = Some(Touch::Part(Part::Section(Section::Player)));
        show(&mut s, &folded, "folded");
        s.easel.sheet = Sheet::new(SIZE { cx: LEAST.0 as i32, cy: LEAST.1 as i32 }).unwrap();
        for (name, by) in [("narrow", 0.0), ("narrow-scrolled", 300.0), ("narrow-end", 1e6)] {
            s.scroll_by(by);
            show(&mut s, &f, name);
        }
        // and every mark there is
        let card =
            |m: Mark| Card { name: m.name.into(), logo: m.name.into(), ..f.cards[0].clone() };
        for (i, some) in Mark::all().collect::<Vec<_>>().chunks(24).enumerate() {
            s.easel.sheet = Sheet::new(SIZE { cx: 1300, cy: 800 }).unwrap();
            s.scroll_by(-1e6);
            let cards = some.iter().map(|m| card(*m)).collect();
            show(&mut s, &Facts { cards, ..facts() }, &format!("marks-{i}"));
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
        assert_eq!(click(750, 100), (None, Some(Wish::Click(Part::Look(Look::Floating)))));
        // the player, and its songs
        assert_eq!(click(60, 108), (None, None));
        assert_eq!(click(536, 34), (None, None));
        assert_eq!(click(300, 90), (None, Some(Wish::Click(Part::Toggle(Toggle::Song)))));
        assert_eq!(click(800, 236), (None, Some(Wish::Click(Part::Paused(Paused::Stays)))));
        // what's on the small island, and the colours
        assert_eq!(click(449, 34), (None, None));
        let words = Wish::Click(Part::Pick(Pick::Middlemost, 2));
        assert_eq!(click(569, 254), (None, Some(words)));
        assert_eq!(click(797, 34), (None, None));
        let (down, up) = click(616, 256);
        assert!(matches!(down, Some(Wish::Dial(Dial::Strength, p)) if (0.4..0.6).contains(&p)));
        assert_eq!(up, Some(Wish::Set(Dial::Strength)));
    }

    #[test]
    fn the_keyboard_is_enough() {
        let mut f = facts();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        let mut act = |f: &Facts, keys: &[(VIRTUAL_KEY, &str)]| {
            let mut wish = None;
            for (k, held) in keys {
                let on = |w| held.contains(w);
                let (win, ctrl, alt, shift) = (on("win"), on("ctrl"), on("alt"), on("shift"));
                let e = Event::Key(k.0, Shortcut { win, ctrl, alt, shift, key: k.0 });
                wish = s.handle(e).unwrap();
            }
            s.frame(f).unwrap();
            (wish, s.section, s.focus)
        };
        let part = |p| Some(Touch::Part(p));
        act(&f, &[]);
        assert_eq!(act(&f, &[(VK_TAB, "")]).2, part(Part::Tab(Section::Look)));
        assert_eq!(act(&f, &[(VK_TAB, ""); 2]).2, part(Part::Look(Look::Edge)));
        let (wish, ..) = act(&f, &[(VK_RIGHT, ""), (VK_SPACE, "")]);
        assert_eq!(wish, Some(Wish::Click(Part::Look(Look::Floating))));
        let (wish, _, focus) = act(&f, &[(VK_TAB, ""), (VK_TAB, ""), (VK_LEFT, "")]);
        assert!(matches!(focus, Some(Touch::Dial(Dial::Pace, _))), "{focus:?}");
        assert!(matches!(wish, Some(Wish::Step(Dial::Pace, p)) if p < Dial::Pace.of(&f.settings)));
        // round to the names of the pages
        let back = [(VK_TAB, "shift"); 6];
        assert_eq!(act(&f, &back).2, part(Part::Section(Section::Privacy)));
        let (_, section, focus) = act(&f, &[(VK_RETURN, "")]);
        assert_eq!((section, focus), (Section::Privacy, part(Part::Section(Section::Privacy))));
        assert_eq!(act(&f, &[(VK_TAB, "ctrl")]).1, Section::Look);
        // what was chosen on a page isn't any more on the next
        let to = [(VK_TAB, "ctrl"); Section::Apps as usize];
        assert_eq!(act(&f, &to).1, Section::Apps);
        let on = |f: &Option<Touch>| matches!(f, Some(Touch::Part(Part::Kind(_))));
        assert!((0..20).any(|_| on(&act(&f, &[(VK_TAB, "")]).2)));
        assert_eq!(act(&f, &[(VK_TAB, "ctrl")]).2, None);
        let to = [(VK_TAB, "ctrl"); Section::ALL.len() - 1 - Section::Apps as usize];
        assert_eq!(act(&f, &to).1, Section::Look);
        // new keys: the first half of them is not enough
        let to = [(VK_TAB, "ctrl"); Section::Keys as usize];
        assert_eq!(act(&f, &to).1, Section::Keys);
        // past the two tabs
        act(&f, &[(VK_TAB, ""); 3]);
        let (wish, ..) = act(&f, &[(VK_RETURN, "")]);
        assert_eq!(wish, Some(Wish::Click(Part::Keys(Deed::Open))));
        assert_eq!(act(&f, &[(VK_CONTROL, "ctrl"), (VK_K, "")]).0, None);
        let keys = Shortcut::parse("Ctrl + Alt + K");
        let new = |keys| Some(Wish::Keys(Deed::Open, keys));
        assert_eq!(act(&f, &[(VK_K, "ctrl alt")]).0, new(keys));
        // and back out of it
        f.settings.keys.set(Deed::Open, keys);
        act(&f, &[(VK_RETURN, "")]);
        assert_eq!(act(&f, &[(VK_ESCAPE, "")]).0, new(keys));
        assert_eq!(act(&f, &[(VK_RETURN, ""), (VK_DELETE, "")]).0, new(None));
        assert_eq!(act(&f, &[(VK_ESCAPE, "")]).0, Some(Wish::Close));
    }

    #[test]
    fn keys_that_are_no_good_are_turned_down() {
        let mut f = facts();
        let key = |text: &str| Shortcut::parse(text).unwrap();
        let (play, open) = (Deed::Toggle, key("Win + Alt + I"));
        f.settings.keys.set(Deed::Next, Some(key("Ctrl + Alt + N")));
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        s.section = Section::Keys;
        s.frame(&f).unwrap();
        let tried = |s: &mut SettingsWindow, k: Shortcut, again: bool| {
            let e = if again { Event::Again(k.key, k) } else { Event::Key(k.key, k) };
            let wish = s.handle(e).unwrap();
            s.frame(&f).unwrap();
            (wish, s.records.clone().and_then(|r| r.tried).map(|(_, no)| no))
        };
        // nothing is being chosen yet
        assert_eq!(tried(&mut s, open, false), (None, None));
        s.click(Part::Keys(play));
        let bare = |k: Shortcut| Shortcut { win: false, ctrl: false, alt: false, ..k };
        assert_eq!(tried(&mut s, bare(open), false), (None, Some(No::Wrong(Wrong::Alone))));
        let copy = Shortcut { ctrl: true, key: VK_C.0, ..bare(open) };
        assert_eq!(tried(&mut s, copy, false), (None, Some(No::Wrong(Wrong::Common))));
        let quit = Shortcut { alt: true, key: VK_F4.0, ..bare(open) };
        assert_eq!(tried(&mut s, quit, false), (None, Some(No::Wrong(Wrong::Windows))));
        // others have these, and holding them down isn't pressing them twice
        assert_eq!(tried(&mut s, open, false), (None, Some(No::Has(Deed::Open))));
        assert_eq!(tried(&mut s, open, true), (None, Some(No::Has(Deed::Open))));
        let next = key("Ctrl + Alt + N");
        assert_eq!(tried(&mut s, next, false), (None, Some(No::Has(Deed::Next))));
        assert_eq!(tried(&mut s, open, false), (None, Some(No::Has(Deed::Open))));
        assert_eq!(tried(&mut s, open, false), (Some(Wish::Keys(play, Some(open))), None));
        // a click elsewhere leaves everything as it is
        s.click(Part::Keys(play));
        assert!(s.chooses_keys());
        assert_eq!(s.click(Part::Section(Section::Look)), None);
        assert!(!s.chooses_keys() && s.section == Section::Look);
    }

    #[test]
    fn the_directory_opens_and_goes_back() {
        let f = facts();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        let mut act = |e: &[Event]| {
            let wish = e.iter().filter_map(|e| s.handle(*e).unwrap()).last();
            s.frame(&f).unwrap();
            (wish, s.lists.clone(), s.marks.scroll.now())
        };
        let click = |p: (f32, f32)| {
            let (x, y) = (p.0 as i32, p.1 as i32);
            [Event::Down(x, y), Event::Up(x, y)]
        };
        let n = Counts { mine: 5, cards: 50, ..Counts::default() };
        act(&click((60.0, 224.0)));
        // take off the first, and add it again
        let (wish, ..) = act(&click(add(card(&n, 0)).middle()));
        assert_eq!(wish, Some(Wish::Flip("Spotify.exe".into(), Kind::Music)));
        let (_, lists, scroll) = act(&[Event::Wheel(-2.0)]);
        assert_eq!((lists, scroll), (Lists::default(), 220.0));
        let (_, lists, scroll) = act(&"net\u{8}tf".chars().map(Event::Typed).collect::<Vec<_>>());
        assert_eq!((lists.words.as_str(), scroll), ("netf", 0.0));
        let (_, lists, _) = act(&[press(VK_RETURN.0)]);
        assert_eq!(lists.card, Some(("Netflix".into(), Kind::Video)));
        // letters are for the list only
        let (_, lists, _) = act(&[Event::Typed('x'), press(VK_ESCAPE.0)]);
        assert_eq!((lists.card, lists.words.as_str()), (None, "netf"));
        let (wish, lists, _) = act(&[press(VK_ESCAPE.0)]);
        assert_eq!((wish, lists), (None, Lists::default()));
        // the same with the Tab key at the search
        act(&[press(VK_TAB.0)]);
        act(&"netf".chars().map(Event::Typed).collect::<Vec<_>>());
        let (_, lists, _) = act(&[press(VK_RETURN.0)]);
        assert_eq!(lists.card, Some(("Netflix".into(), Kind::Video)));
        act(&[press(VK_ESCAPE.0), press(VK_ESCAPE.0)]);
        assert_eq!(act(&[press(VK_ESCAPE.0)]).0, Some(Wish::Close));
        // what was opened further down leads back to there
        act(&click((60.0, 224.0)));
        act(&[Event::Wheel(-2.0)]);
        let (_, lists, scroll) = act(&click((300.0, 400.0)));
        assert!(lists.card.is_some() && scroll == 0.0);
        let (_, lists, scroll) = act(&[press(VK_ESCAPE.0)]);
        assert_eq!((lists.card, scroll), (None, 220.0));
        // the history, and one line of it
        act(&click((60.0, 258.0)));
        let (_, lists, _) = act(&click((500.0, ENTRIES + 58.0 + 20.0)));
        assert_eq!(lists.entry, Some(2));
        let (_, lists, _) = act(&click((220.0, 34.0)));
        assert_eq!(lists.entry, None);
        // clearing it takes two clicks
        assert_eq!(act(&click((890.0, 84.0))).0, None);
        assert_eq!(act(&click((890.0, 84.0))).0, Some(Wish::Click(Part::Clear)));
    }

    #[test]
    fn a_page_fades_into_the_next() {
        let f = facts();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, true).unwrap();
        let old = s.easel.sheet.copy().unwrap();
        s.click(Part::Section(Section::General));
        assert!(s.before.is_some());
        s.frame(&f).unwrap();
        std::thread::sleep(std::time::Duration::from_secs_f32(FADES));
        s.frame(&f).unwrap();
        assert!(s.before.is_none());
        // half of each, and only where it should
        let mut new = s.easel.sheet.copy().unwrap();
        let clear = new.copy().unwrap();
        new.keep(&old, (300, 0), 0.5);
        let all = |s: &mut Sheet| crate::win::canvas::as_file(&mut [s], [0; 3]);
        let [mut old, mut clear] = [old, clear];
        let (a, b, both) = (all(&mut old), all(&mut clear), all(&mut new));
        assert!(a != b && both != a && both != b);
        let near = |i: usize| (a[i] as i32 + b[i] as i32) / 2 - both[i] as i32;
        assert!((54..both.len()).all(|i| both[i] == b[i] || near(i).abs() <= 1));
    }

    #[test]
    fn a_menu_answers_once() {
        let mut m =
            MenuWindow::open(Menu::main(&[5], false, false, false, false), PEACH, false).unwrap();
        m.handle(press(VK_DOWN.0));
        assert_eq!(m.handle(press(VK_RETURN.0)), Some(Act::Timer(5)));
        assert_eq!(m.handle(press(VK_RETURN.0)), None);
        assert_eq!(m.frame().unwrap(), None);
    }
}
