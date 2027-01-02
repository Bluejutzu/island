//! The menu, the settings window and what buttons do, drawn with the island's own ink.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use island::chats::agents::Agent;
use island::connect::allies::Ally;
use island::connect::feeds::Feed;
use island::connect::github::{self, Tell, Watch, repository};
use island::day::weather::{At, NAME, PLACES, Place, land, search, town};
use island::day::zones::{CITIES, City};
use island::desk::typed::{Did, Typed};
use island::music::adlibs::Heard;
use island::music::censor::censored;
use island::music::lyrics::Lyrics;
use island::music::next::Heart;
use island::music::outputs;
use island::music::song::{Colour, PEACH, Repeat, Song, Timeline, wave};
use island::music::spectrum::{Dance, spread};
use island::pc::apps::{self, Card, Kind, Only, Who};
use island::pc::toasts;
use island::program::history::{self, Entry, Id, Which};
use island::program::update;
use island::setup::keys::{Deed, Shortcut, Wrong};
use island::setup::panel::*;
use island::setup::privacy::{self, Item, Sign};
use island::setup::profiles::{APPS, Profile, Uses};
use island::setup::settings::{
    self, Accent, Black, Censor, Colours, Drawn, Extra, From, Lines, Look, Settings, Thing, Tile,
    moved, same_app,
};
use island::shape::ease::{ACCEL, DECEL, Glide, ease};
use island::shape::flow::Flow;
use island::shape::motion::Pose;
use island::shape::places::{Area, Layout, Page, Small, Tab, Track, WIDTH};
use island::shape::title::{Ride, When};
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
use windows_numerics::Matrix3x2;

use super::canvas::{Sheet, draw, properties};
use super::ink::*;
use super::screens::{self, Screen};
use crate::win::day::now;
use crate::win::music::next;
use crate::win::music::sound::Volume;
use crate::win::pc::others;
use crate::win::program::rounds;
use crate::win::program::store::Link;

/// Room for the menu's shadow.
/// What the window is called.
const TITLE: &str = "Island settings";
const AROUND: f32 = 26.0;
/// Room for the shadow of what a button does, and how high that is.
const EDGE: f32 = 12.0;
const TIP: f32 = 28.0;
const OPENS: f32 = 0.22;
const CLOSES: f32 = 0.11;
/// Seconds in which one page becomes another.
const FADES: f32 = 0.16;
/// Until everything in the menu has arrived.
const ARRIVED: f32 = 1.1;
/// It comes in quicker than on the island.
const HURRY: f32 = 2.4;
/// A row the pointer is on.
const LIT: Paint = [1.0, 1.0, 1.0, 0.15];
const BACK: Paint = [0.067, 0.067, 0.075, 1.0];
/// The icon's colour.
const CORAL: Paint = [0.98, 0.53, 0.40, 1.0];
/// Behind the words of what deletes or resets everything, and under the pointer.
const DANGER: Paint = [0.76, 0.16, 0.17, 1.0];
const ALARM: Paint = [0.88, 0.20, 0.21, 1.0];
const FINE: Paint = [0.16, 0.48, 0.29, 1.0];
/// How long a button shows how it went, in seconds.
const ENDED: f32 = 1.6;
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
        // its buttons and its own menu wait inside until someone is done with them
        WM_NCLBUTTONDOWN | WM_NCRBUTTONDOWN | WM_NCRBUTTONUP | WM_CONTEXTMENU | WM_SYSCOMMAND => {
            return rounds::apart(|| unsafe { DefWindowProcW(window, message, w, l) });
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
                    let t = unsafe { self.factory.CreateDCRenderTarget(&properties(false))? };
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
    pub const PIPETTE: char = '\u{EF3C}';
    pub const TEXT: char = '\u{E8E9}';
    pub const CALENDAR: char = '\u{E787}';
    pub const CLOCK: char = '\u{E916}';
    pub const KEYS: char = '\u{E765}';
    pub const CUP: char = '\u{EC32}';
    pub const HIDE: char = '\u{ED1A}';
    pub const SHOW: char = '\u{E7B3}';
    pub const GEAR: char = '\u{E713}';
    pub const POWER: char = '\u{E7E8}';
    pub const OPEN: char = '\u{E8A7}';
    pub const BIN: char = '\u{E74D}';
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
    pub const CLOUD: char = '\u{E753}';
    pub const PRIVACY: char = '\u{E72E}';
    pub const SHIELD: char = '\u{EA18}';
    pub const PHOTO: char = '\u{E91B}';
    pub const CHAT: char = '\u{E8BD}';
    pub const CODE: char = '\u{E943}';
    pub const PC: char = '\u{E7F8}';
    pub const WORDS: char = '\u{E8D2}';
}

/// Beside the name of a page.
fn sign_on(s: Section) -> char {
    match s {
        Section::Find => sign::SEARCH,
        Section::Look => sign::LOOK,
        Section::Small => '\u{E8F9}',
        Section::Beside => '\u{ED35}',
        Section::Overview => '\u{F246}',
        Section::Pages => '\u{E7C4}',
        Section::Profiles => '\u{E748}',
        Section::Hiding => sign::HIDE,
        Section::Player => '\u{E768}',
        Section::Large => '\u{E740}',
        Section::Songs => sign::MUSIC,
        Section::Lyrics => '\u{E90B}',
        Section::Colours => '\u{E790}',
        Section::Bars => '\u{F61F}',
        Section::Wraps => '\u{E9D2}',
        Section::Spotify => '\u{E95A}',
        Section::Weather => sign::CLOUD,
        Section::Calendar => sign::CALENDAR,
        Section::Timers => sign::CLOCK,
        Section::Shelf => sign::SHELF,
        Section::Loads => '\u{E896}',
        Section::Tools => '\u{E945}',
        Section::Apps => sign::APPS,
        Section::Chats => sign::CHAT,
        Section::GitHub => '\u{EF90}',
        Section::Changes => sign::CODE,

        Section::Notifications => '\u{EA8F}',
        Section::History => sign::HISTORY,
        Section::General => sign::GEAR,
        Section::Sound => '\u{E767}',
        Section::Keys => sign::KEYS,
        Section::Mouse => '\u{E962}',
        Section::Updates => '\u{E895}',
        Section::Sources => sign::GLOBE,
        Section::Privacy => sign::PRIVACY,
    }
}

/// At the left of a row. Those without one have a picture of their own there.
fn sign_at(row: Line) -> Option<char> {
    Some(match row {
        Line::Go(s, ..) => sign_on(s),
        Line::App(f) => return sign_at(Line::Do(Part::Feed(f))),
        Line::Accents => '\u{E790}',
        Line::Toggle(t, ..) => match t {
            Toggle::Song | Toggle::OnlySongs => sign::MUSIC,
            Toggle::Peek | Toggle::Details => '\u{E890}',
            Toggle::Screenshots => sign::PHOTO,
            Toggle::Copied | Toggle::Clipboard => '\u{E77F}',
            Toggle::Start => sign::POWER,
            Toggle::Commands => sign::TERMINAL,
            Toggle::Caps => sign::KEYS,
            Toggle::Links => '\u{E71B}',
            Toggle::Mixer => '\u{E9E9}',
            Toggle::Outputs => '\u{E7F6}',
            Toggle::History => sign::HISTORY,
            Toggle::Chats => '\u{E99A}',
            Toggle::Said => sign::CHAT,
            Toggle::Replies => '\u{ED15}',
            Toggle::Second => '\u{ED35}',
            Toggle::Swipe => '\u{E8AB}',
            Toggle::Centred => '\u{E8E3}',
            Toggle::Comes | Toggle::Toasts | Toggle::Chimes => '\u{EA8F}',
            Toggle::Throws => '\u{E898}',
            Toggle::Clock => '\u{E823}',
            Toggle::Home => '\u{E80F}',
            Toggle::Along => '\u{E8F9}',
            Toggle::Within | Toggle::Reads => '\u{E90B}',
            Toggle::Calls => '\u{E8F2}',
            Toggle::Aside => '\u{EA37}',
            Toggle::Gives => '\u{F61F}',
            Toggle::Intro => '\u{E8EC}',
            Toggle::Big => '\u{E740}',
            Toggle::Weather => sign::CLOUD,
            Toggle::Sky => '\u{E8F9}',
            Toggle::Rain => '\u{EB42}',
            Toggle::Outside => '\u{ED39}',
            Toggle::Texts => sign::TEXT,
            Toggle::Notebook => '\u{E70B}',
            Toggle::Loads => '\u{E896}',
            Toggle::KeepsLoads | Toggle::KeepsWords => sign::SHELF,
            Toggle::InCall => '\u{E778}',
            Toggle::Listening => '\u{E9F9}',
            Toggle::Wraps => '\u{F133}',
            Toggle::Faces | Toggle::KeepsPictures => '\u{E8B9}',
            Toggle::Cloud => '\u{E895}',
            Toggle::Smileys => '\u{E76E}',
            Toggle::Tips => '\u{E946}',
            Toggle::Performance => '\u{EC4A}',
            Toggle::Doings => '\u{E77B}',
            Toggle::Bots => '\u{E99A}',
            Toggle::Runs => '\u{E9F5}',
            Toggle::Slider => '\u{E767}',
            Toggle::Inside => sign::OPEN,
            Toggle::Badges => '\u{EB9F}',
            Toggle::Syntax => sign::CODE,
            Toggle::Agenda => sign::CALENDAR,
            Toggle::Google => '\u{E710}',
            Toggle::Maps => '\u{E819}',
            Toggle::ToastWords => '\u{E8BD}',
            Toggle::Rates => '\u{E8EF}',
            Toggle::Seeks => sign::SEARCH,
            Toggle::Missed => '\u{E91C}',
            Toggle::Acts => '\u{E73E}',
            Toggle::Extra(e) => match e {
                Extra::Bars => '\u{F61F}',
                Extra::Volume => '\u{E767}',
                Extra::Progress => '\u{EDA2}',
                Extra::Modes => '\u{E8B1}',
                Extra::Genius => '\u{EA80}',
                Extra::Stats => '\u{E9D2}',
                Extra::Icon => '\u{ECAA}',
                Extra::Large => '\u{E740}',
                Extra::Like => '\u{EB51}',
            },
            Toggle::Page(t) => match t {
                Tab::Music => sign::MUSIC,
                Tab::Shelf => sign::SHELF,
                Tab::Clock => sign::CLOCK,
                Tab::Controls => '\u{E9E9}',
                Tab::Busy => '\u{E950}',
                _ => '\u{E768}',
            },
        },
        Line::Pick(p, ..) | Line::Show(p, ..) => match p {
            Pick::Accent | Pick::Colours | Pick::Paint | Pick::Tones | Pick::Dye => '\u{E790}',
            Pick::Tabs => '\u{E712}',
            Pick::Cover => '\u{E93C}',
            Pick::Names => '\u{E8EC}',
            Pick::First | Pick::Left => '\u{E8E4}',
            Pick::Middlemost => '\u{E8E3}',
            Pick::Last | Pick::Right => '\u{E8E2}',
            Pick::Corner => '\u{E744}',
            Pick::Foot => '\u{E75B}',
            Pick::Hand => '\u{E90C}',
            Pick::Sung => '\u{E793}',
            Pick::Lines => sign::SEARCH,
            Pick::From => '\u{EF3C}',
            Pick::Black => '\u{E745}',
            Pick::Drawn => '\u{F61F}',
            Pick::Hears => '\u{F270}',
            Pick::Pair => '\u{E71B}',
            Pick::Wheel => '\u{E8CB}',
            Pick::Middle => '\u{E962}',
            Pick::Screen => '\u{E7F4}',
            Pick::Paused => '\u{E769}',
            Pick::Turns => '\u{EA8F}',
            Pick::Hides => sign::SHOW,
            Pick::Titles => '\u{EDE1}',
            Pick::Own => '\u{E767}',
            Pick::Below => '\u{E898}',
            Pick::Updates => '\u{E896}',
            Pick::Who => sign::APPS,
            Pick::Adlibs => '\u{E8F2}',
            Pick::Censor => '\u{E734}',
            Pick::Next => '\u{E893}',
            Pick::Near => '\u{F272}',
            Pick::Degrees => '\u{E9CA}',
            Pick::Deal => '\u{F246}',
            Pick::Edge => '\u{E90E}',
            Pick::Times => sign::CLOCK,
            Pick::Profile => '\u{E748}',
            Pick::Motion => '\u{F4A5}',
            Pick::Kept => '\u{F738}',
            Pick::Behind => sign::HIDE,
            Pick::Code => sign::COPY,
            Pick::PlayerCloses | Pick::PageCloses => '\u{E73F}',
            Pick::Rings => '\u{E781}',
            Pick::Beside => '\u{EA42}',
            Pick::Sight => sign::CALENDAR,
            Pick::Opens => '\u{E819}',
            Pick::Gauges => '\u{E9D9}',
            Pick::Pulls => '\u{EF90}',
            Pick::Reviews => '\u{E890}',
            Pick::Checks => '\u{E9D5}',
            Pick::Pushes => '\u{E898}',
            Pick::Releases => '\u{E8EC}',
            Pick::Issues => '\u{E783}',
            Pick::Stars => '\u{E734}',
        },
        Line::Dial(d, ..) | Line::Count(d, ..) => match d {
            Dial::Bounce => '\u{E78A}',
            Dial::Pace | Dial::Speed | Dial::Glide => '\u{EC4A}',
            Dial::Strength => '\u{E793}',
            Dial::Waves => '\u{E9D2}',
            Dial::Lively | Dial::Bars => '\u{F61F}',
            Dial::Every | Dial::Soon | Dial::After | Dial::Ahead => '\u{E823}',
            Dial::Early | Dial::SongEarly | Dial::Stays | Dial::Notes => sign::CLOCK,
            Dial::PlayerFor | Dial::PageFor => sign::CLOCK,
            Dial::Size => '\u{E744}',
            Dial::Place | Dial::Wide | Dial::Roomy => '\u{E8AB}',
            Dial::Letters => sign::TEXT,
            Dial::Loud => '\u{E767}',
        },
        Line::Do(p) => match p {
            Part::Hear | Part::Wrap | Part::Week => '\u{E768}',
            Part::Guide => '\u{E7BE}',
            Part::File | Part::Written => '\u{E8A5}',
            Part::Reset => '\u{E777}',
            Part::Backup => '\u{E896}',
            Part::RecoveryKey => '\u{E8D7}',
            Part::Passkey => '\u{E928}',
            Part::Restore => '\u{E898}',
            Part::Cloud => sign::CLOUD,
            Part::Fetch => '\u{EBD3}',
            Part::Wipe => sign::BIN,
            Part::Browse | Part::BrowseFor | Part::OpenLook => sign::FOLDER,
            Part::Unwatch | Part::Unprofile | Part::Unweek => sign::BIN,
            Part::Site(_) => '\u{E90B}',
            Part::Origin(_) => '\u{E9D2}',
            Part::Report => '\u{E789}',
            Part::News => '\u{F4A5}',
            Part::Licences => '\u{E8F1}',
            Part::Here | Part::Location => '\u{F272}',
            Part::Spotify => '\u{E95A}',
            Part::Google => sign::CALENDAR,
            Part::Feed(Feed::Obs) => '\u{E714}',
            Part::Feed(Feed::Ntfy) => '\u{EA8F}',
            Part::Feed(Feed::Home) => '\u{E80F}',
            Part::Feed(Feed::GitLab) => '\u{EF90}',
            Part::Feed(Feed::Microsoft) => sign::CALENDAR,
            Part::Feed(Feed::Twitch) => '\u{E93E}',
            Part::Dashboard | Part::Towns | Part::Steps(_) => sign::GLOBE,
            Part::Address => '\u{E71B}',
            Part::Rename => '\u{E70F}',
            Part::NewProfile | Part::Calendar => '\u{E710}',
            Part::CopyLook => sign::COPY,
            Part::PasteLook => '\u{E77F}',
            Part::SaveLook => '\u{E896}',
            Part::Banners => '\u{EA8F}',
            Part::GitHub => '\u{EF90}',
            Part::Again => '\u{E72C}',
            Part::Gh => sign::TERMINAL,
            Part::Repos => '\u{E8D7}',
            Part::Colour => sign::PIPETTE,
            Part::Text => '\u{EF20}',
            Part::Forecasts => sign::CLOUD,
            _ => return None,
        },
        Line::City(_) => sign::CLOCK,
        Line::Snippet(_) => sign::TEXT,
        Line::Find(_) => sign::SEARCH,
        Line::Profile(_) => '\u{E748}',
        _ => return None,
    })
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
                            Act::Colour => sign::PIPETTE,
                            Act::Text => sign::TEXT,
                            Act::Hide => sign::CLOCK,
                            Act::Tuck(hides) => {
                                if *hides {
                                    sign::HIDE
                                } else {
                                    sign::SHOW
                                }
                            }
                            Act::ShowAgain | Act::Peek => sign::SHOW,
                            Act::Profile(_) => sign::LOOK,
                            Act::Settings => sign::GEAR,
                            Act::Quit => sign::POWER,
                            Act::Open | Act::Press => sign::OPEN,
                            Act::ShowInFolder => sign::FOLDER,
                            Act::Copy | Act::Convert(_) => sign::COPY,
                            Act::Zip | Act::ZipAll => sign::SHELF,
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

/// What a button does, below the pointer that rests on it. It takes a while to make,
/// so there's one for all of them.
pub struct TipWindow {
    window: HWND,
    easel: Easel,
    words: &'static str,
    at: POINT,
    opened: Instant,
    motion: bool,
    /// How much of it is there already.
    part: f32,
}

impl TipWindow {
    pub fn new() -> Result<Self> {
        let easel = Easel::new(1.0, 1.0, 1.0)?;
        let extra =
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
        let window = make("Island tip", WS_POPUP, extra, NO_AREA)?;
        let (at, opened) = (POINT::default(), Instant::now());
        Ok(Self { window, easel, words: "", at, opened, motion: false, part: 0.0 })
    }

    /// Says this from now on, or nothing. Returns whether it still comes in.
    pub fn say(&mut self, words: Option<&'static str>, motion: bool) -> Result<bool> {
        let words = words.unwrap_or_default();
        if words != self.words {
            let _ = unsafe { ShowWindow(self.window, SW_HIDE) };
            self.words = words;
            if !words.is_empty() {
                (self.opened, self.motion, self.part) = (Instant::now(), motion, 0.0);
                self.place()?;
                self.draw()?;
                self.frame()?;
                // above the island, which is on top of everything too
                let keep = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW;
                unsafe { SetWindowPos(self.window, Some(HWND_TOPMOST), 0, 0, 0, 0, keep)? };
            }
        }
        if words.is_empty() {
            return Ok(false);
        }
        self.frame()
    }

    /// Below the pointer, or above it where there's no room.
    fn place(&mut self) -> Result<()> {
        let (x, y) = screens::pointer().unwrap_or_default();
        let screen = screens::at(x, y);
        let (area, scale) = screen.map_or(([0, 0, 1 << 20, 1 << 20], 1.0), |s| (s.area, s.scale));
        let wide = (self.easel.ink.wide(self.words) + 24.0).ceil();
        self.easel.scale = scale;
        self.easel.sheet = Sheet::new(Easel::pixels(wide + 2.0 * EDGE, TIP + 2.0 * EDGE, scale))?;
        let px = |v: f32| (v * scale).round() as i32;
        let below = y + px(24.0);
        let top = if below + px(TIP) > area[3] { y - px(TIP + 8.0) } else { below };
        let left = (x - px(wide) / 2).min(area[2] - px(wide + 4.0)).max(area[0] + px(4.0));
        self.at = POINT { x: left - px(EDGE), y: top - px(EDGE) };
        Ok(())
    }

    fn frame(&mut self) -> Result<bool> {
        if self.part < 1.0 {
            let age = self.opened.elapsed().as_secs_f32();
            self.part = if self.motion { (age / CLOSES).min(1.0) } else { 1.0 };
            let seen = ease(DECEL, self.part);
            self.easel.sheet.give_to(self.window, self.at, None, (seen * 255.0) as u8)?;
        }
        Ok(self.part < 1.0)
    }

    fn draw(&mut self) -> Result<()> {
        let words = self.words;
        let wide = self.easel.sheet.size.cx as f32 / self.easel.scale - 2.0 * EDGE;
        self.easel.draw(|ink, t, scale| {
            let world = then(stretch(1.0, EDGE, EDGE), stretch(scale, 0.0, 0.0));
            let pen = Pen::new(ink, t, world, 9.0)?;
            for i in 1..=4 {
                let by = i as f32 * 2.0;
                let r = rect(-by, 2.0 - by, wide + by, TIP + 2.0 + by);
                pen.rounded([0.0, 0.0, 0.0, 0.06], r, 9.0 + by);
            }
            let r = rect(0.0, 0.0, wide, TIP);
            pen.rounded([0.2, 0.2, 0.22, 1.0], r, 9.0);
            pen.text(words, &pen.ink.texts.label, WHITE, r);
            Ok(())
        })
    }
}

impl Drop for TipWindow {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.window) };
    }
}

/// How it's going with GitHub.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct HubFacts {
    pub link: next::Link,
    /// With the island's own app, not with the command line.
    pub own: bool,
    /// What to type on GitHub's page, while someone signs in there.
    pub code: String,
    /// Who's signed in.
    pub me: String,
    /// In the order of the settings.
    pub watched: Vec<Watched>,
    /// Others there are to choose from.
    pub others: Vec<String>,
}

/// One of the repositories someone chose.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Watched {
    pub about: String,
    pub icon: Option<Emblem>,
    pub branches: Vec<String>,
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
    /// The one the island is on, or 0 while it goes along. They count from 1.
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
    pub links: [Link; Agent::ALL.len()],
    pub palette: [Colour; 4],
    /// Of switches and marks, and what Windows' and the song's would be.
    pub accent: Colour,
    pub accents: [Colour; 2],
    /// Only while a page that shows it is open.
    pub playing: Option<Playing>,
    /// What's sung in it, if the island knows that anyway.
    pub voices: Option<Voices>,
    pub volume: Option<Volume>,
    /// How it's going with new versions, and what a click does about it.
    pub update: (String, &'static str),
    pub updating: Work,
    /// It isn't a release, which the badge says.
    pub dev: bool,
    /// Whether the island sees to them itself.
    pub updates: bool,
    /// The town Windows says the PC is in, or nothing if it doesn't say. `None`
    /// until someone asked.
    pub here: Option<String>,
    /// Whether Spotify tells what's next.
    pub spotify: next::Link,
    /// And whether someone's calendar at Google is here.
    pub google: next::Link,
    pub only_main: bool,
    pub backup: BackupFacts,
    /// The same for those that tell something by themselves, and where they are.
    pub feeds: [(next::Link, String); Feed::ALL.len()],
    /// And whether songs can be liked there, once it said so.
    pub likes: Option<bool>,
    /// The programs the island stays over, and others that run: their files and
    /// what they're called.
    ///
    /// On the page with the profiles they're those of the one that's folded out.
    pub over: Vec<(String, String)>,
    pub running: Vec<(String, String)>,
    /// What was just changed, and whether that can be taken back or done again.
    pub bar: Option<(String, Option<bool>)>,
    pub profile: Option<usize>,
    /// What each calendar is called, how it's going with it, and its colour.
    pub calendars: Vec<(String, String, [f32; 4])>,
    /// What sound can come out of, whose that is, and whether it may be switched to.
    pub outputs: Vec<(outputs::Kind, String, String, bool)>,
    /// Apps that sent a notification, Windows' names for them, and whether theirs show.
    pub senders: Vec<(String, String, bool)>,
    /// Windows doesn't let the island see those.
    pub refused: bool,
    /// What each saved text is called and how it begins.
    pub snippets: Vec<(String, String)>,
    pub hub: HubFacts,
    /// What a new repository tells. In the settings here it's what the one tells that's
    /// folded out.
    pub tells: [Tell; 7],
}

/// How it's going with backups: the button whose work goes on, and why the last one didn't.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BackupFacts {
    pub goes: Option<Part>,
    pub why: Option<(Part, &'static str)>,
    /// Whether the key was ever copied, and whether a passkey opens them too.
    pub copied: bool,
    pub passkey: bool,
    /// When the cloud last had the same as this PC, and whether another one has since.
    pub cloud: Option<String>,
    pub taken: bool,
}

impl Facts {
    /// Claude Code and Codex have to be told of the island as well.
    fn agent(&self, c: &Card) -> Option<Agent> {
        c.ally().and_then(|a| if let Ally::Agent(a) = a { Some(a) } else { None })
    }

    fn link(&self, a: Agent) -> Link {
        self.links[a as usize]
    }

    /// Whether what this button began is still going on.
    fn work(&self, p: Part) -> Work {
        let waits = |l: next::Link| if l == next::Link::Waits { Work::Goes } else { Work::Rests };
        match p {
            Part::Spotify => waits(self.spotify),
            Part::Google => waits(self.google),
            Part::Feed(feed) => waits(self.feeds[feed as usize].0),
            Part::GitHub => waits(self.hub.link),
            Part::Check => self.updating,
            _ if self.backup.goes == Some(p) => Work::Goes,
            _ => Work::Rests,
        }
    }

    /// Which of the things to pick it is.
    fn now(&self, p: Pick) -> usize {
        if p == Pick::Screen { self.screen } else { p.of(&self.settings) }
    }

    /// What they're called.
    fn names(&self, p: Pick) -> Vec<String> {
        let mut all: Vec<_> = p.names().iter().map(|n| n.to_string()).collect();
        if p == Pick::Screen {
            all.extend(self.screens.iter().enumerate().map(|(i, s)| {
                format!("Screen {}{}", i + 1, if s.main { ", the main one" } else { "" })
            }));
        }
        if p == Pick::Profile {
            all.extend(self.settings.profiles.iter().map(|p| p.name.clone()));
        }
        all
    }

    fn named(&self, p: Pick, i: usize) -> String {
        self.names(p).into_iter().nth(i).unwrap_or_default()
    }

    fn emblem(&self, logo: &str) -> Option<Emblem> {
        let picture = self.pictures.iter().find(|(l, _)| l == logo).map(|(_, e)| e.clone());
        picture.or_else(|| apps::mark(logo).map(Emblem::Mark))
    }
}

/// What was asked for in the settings window.
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// The island stays over this program, or doesn't any more.
    Over(String, bool),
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
    /// These are the places to have the weather of from now on.
    Places(Vec<Place>),
    /// And these the cards of the overview.
    Tiles(Vec<Tile>),
    /// And these the towns with a clock on the overview.
    Clocks(Vec<City>),
    /// These are the repositories from now on, and what they tell.
    Watches(Vec<Watch>),
    /// These are the profiles from now on, with this one in use.
    Profiles(Vec<Profile>, Uses),
    /// Someone wants to pick the file of an app for this profile.
    BrowseFor(usize),
    Close,
}

struct Marks {
    /// How far down the name of the page is.
    section: Glide,
    /// How far the names are scrolled.
    names: Glide,
    picks: [Glide; Pick::ALL.len()],
    look: Glide,
    kind: Glide,
    which: Glide,
    side: Glide,
    scroll: Glide,
    switches: [Glide; Toggle::COUNT],
    outputs: [Glide; outputs::MOST],
    senders: [Glide; toasts::MOST],
    /// Of the app that's open.
    flip: Glide,
    /// How far what was just changed is out.
    bar: Glide,
}

impl Marks {
    fn all(&mut self) -> impl Iterator<Item = &mut Glide> {
        let Self {
            section,
            names,
            picks,
            look,
            kind,
            which,
            side,
            scroll,
            switches,
            outputs,
            senders,
            flip,
            bar,
        } = self;
        [section, look]
            .into_iter()
            .chain([kind, which, side, scroll, flip, names, bar])
            .chain(switches)
            .chain(outputs)
            .chain(senders)
            .chain(picks)
    }

    fn aim(&mut self, section: Section, f: &Facts) {
        let s = &f.settings;
        // the search stays above the others, and has a mark of its own
        if section != Section::Find {
            self.section.aim(section.top());
        }
        for p in Pick::ALL {
            self.picks[p as usize].aim(f.now(p) as f32);
        }
        self.look.aim(s.look as usize as f32);
        for t in Toggle::all() {
            let on = if t == Toggle::Start { f.starts } else { t.of(s) };
            self.switches[t.slot()].aim(on as u8 as f32);
        }
        for (glide, (.., on)) in self.outputs.iter_mut().zip(&f.outputs) {
            glide.aim(*on as u8 as f32);
        }
        for (glide, (.., on)) in self.senders.iter_mut().zip(&f.senders) {
            glide.aim(*on as u8 as f32);
        }
        self.side.aim(s.sidebar as u8 as f32);
    }
}

/// How a button feels. It lights up below the pointer, and gives way when it's pressed.
struct Feel {
    part: Part,
    warm: Glide,
    push: Glide,
}

/// Somewhere between two colours.
fn mix(a: Paint, b: Paint, by: f32) -> Paint {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * by)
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
    words: Typed,
    kind: Only,
    which: Which,
    card: Option<(String, Kind)>,
    entry: Option<Id>,
    /// Places that fit the words, a new name for one there is, and how high the
    /// one is held that's dragged to another line.
    found: Vec<(String, &'static str, At, &'static str)>,
    /// Someone clicked where to look for a town.
    finds: bool,
    names: Option<(usize, Typed)>,
    pulled: f32,
    /// The profile that's folded out.
    profile: Option<usize>,
    /// The same for a repository.
    watch: Option<usize>,
}

/// So many repositories are suggested.
const SUGGESTED: usize = 5;

impl Lists {
    /// Repositories to add: the one that was typed, and those of whoever is signed in.
    fn repositories(&self, f: &Facts) -> Vec<String> {
        let (all, words) = (&f.settings.watches, self.words.trim().to_lowercase());
        if f.hub.link != next::Link::On || !(self.finds || all.is_empty()) {
            return Vec::new();
        }
        let others = f.hub.others.iter().filter(|n| n.to_lowercase().contains(&words)).cloned();
        let mut list: Vec<String> = Vec::new();
        for name in repository(&self.words).into_iter().chain(others) {
            let same = |n: &str| n.eq_ignore_ascii_case(&name);
            if !all.iter().any(|w| same(&w.name)) && !list.iter().any(|n| same(n)) {
                list.push(name);
            }
        }
        list.truncate(SUGGESTED);
        list
    }

    /// Where to have the weather of, by its name or two numbers.
    fn find_places(&mut self) {
        let point = At::parse(&self.words).map(|at| {
            let near = town(at);
            let (name, zone) = near.map_or(("There", ""), |t| (t.name, t.zone));
            (name.into(), land(at), at, zone)
        });
        let towns =
            search(&self.words, 5).into_iter().map(|t| (t.name.into(), t.land, t.at, t.zone));
        self.found = point.into_iter().chain(towns).collect();
    }

    fn card<'a>(&self, f: &'a Facts) -> Option<&'a Card> {
        let (name, kind) = self.card.as_ref()?;
        f.cards.iter().find(|c| c.name == *name && (c.kind == *kind))
    }

    /// The app a page is about.
    fn app<'a>(&self, section: Section, f: &'a Facts) -> Option<&'a Card> {
        let of = |ally| f.cards.iter().find(|c| c.ally() == Some(ally));
        match section {
            Section::GitHub => of(Ally::GitHub),
            Section::Spotify => of(Ally::Spotify),
            _ => self.card(f),
        }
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
        let has = |e: &Entry| self.words.is_empty() || e.has(&self.words);
        let fits = move |e: &Entry| {
            card.map_or_else(|| self.which.fits(e.kind) && has(e), |c| c.name == e.who)
        };
        f.history.iter().filter(move |(_, e)| fits(e))
    }

    fn counts(&self, section: Section, f: &Facts, room: Room, scroll: f32) -> Counts {
        let found = apps::found(&f.cards, self.kind, &self.words);
        let opened = match (self.entry(f), self.card(f)) {
            (Some(_), _) if section.is_list() => Opened::Entry,
            (None, Some(c)) if section == Section::Apps => {
                let connects = f.agent(c).is_some();
                let feed = match c.ally() {
                    Some(Ally::Feed(feed)) => Some(feed),
                    _ => None,
                };
                let most = lately(connects, feed, room);
                let lately = self.entries(section, f).take(most).count();
                Opened::Card { connects, feed, lately }
            }
            _ => Opened::List,
        };
        Counts {
            screens: f.screens.len(),
            changed: changed(&f.settings),
            over: f.over.len(),
            running: f.running.len(),
            timers: f.settings.timers.len(),
            joined: found.iter().filter(|i| f.cards[**i].joined).count(),
            mine: found.iter().filter(|i| f.cards[**i].seen && !f.cards[**i].joined).count(),
            allies: (0..)
                .zip(found.iter().take(128))
                .fold(0, |all, (at, i)| all | (f.cards[*i].ally().is_some() as u128) << at),
            cards: found.len(),
            entries: if section == Section::History { self.entries(section, f).count() } else { 0 },
            opened,
            places: f.settings.places.len(),
            here: f.settings.places.contains(&Place::Here),
            tiles: f.settings.cards.len(),
            found: match section {
                Section::GitHub => self.repositories(f).len(),
                _ => self.found.len(),
            },
            linked: f.hub.link == next::Link::On,
            own: f.hub.own,
            watches: f.settings.watches.len(),
            watch: self.watch,
            branches: self.watch.and_then(|i| f.hub.watched.get(i)).map_or(0, |w| w.branches.len()),
            calendars: f.calendars.len(),
            google: f.google == next::Link::On,
            only_main: f.only_main,
            outputs: f.outputs.len(),
            senders: f.senders.len(),
            snippets: f.snippets.len(),
            clocks: f.settings.clocks.len(),
            words: 0.0,
            scroll,
            names: 0.0,
            store: !f.updates,
            profiles: f.settings.profiles.len(),
            profile: self.profile,
            with: if section == Section::Profiles { f.over.len() } else { 0 },
            undo: f.bar.as_ref().and_then(|b| b.1),
            open: None,
            hits: Hits::default(),
            small: Small { holes: true, ..Small::new(&f.settings, true, None) },
            keyed: Deed::ALL
                .iter()
                .fold(0, |all, d| all | (f.settings.keys.of(*d).is_some() as u64) << *d as u32),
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
    /// The one the pointer is on, and those it just left.
    feels: Vec<Feel>,
    /// The button that's done with what it began, whether that went well, and when.
    ended: Option<(Part, bool, Instant)>,
    /// The pointer is over the names of the pages.
    aside: bool,
    /// Where the Tab key is.
    focus: Option<Touch>,
    /// What's folded out.
    open: Option<Pick>,
    /// The next keys are for this.
    records: Option<Records>,
    flowed: f32,
    last: Instant,
    seen: Option<Facts>,
    /// What was just changed, also while that goes away.
    bar: (String, Option<bool>),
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
        let window = make(TITLE, style, WS_EX_APPWINDOW, r)?;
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
            names: rest(0.0),
            picks: [rest(0.0); Pick::ALL.len()],
            look: rest(0.0),
            kind: rest(0.0),
            which: rest(0.0),
            side: rest(0.0),
            scroll: rest(0.0),
            switches: [rest(0.0); Toggle::COUNT],
            outputs: [rest(0.0); outputs::MOST],
            senders: [rest(0.0); toasts::MOST],
            flip: rest(0.0),
            bar: rest(0.0),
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
            feels: Vec::new(),
            ended: None,
            aside: false,
            focus: None,
            open: None,
            records: None,
            flowed: 20.0,
            last: Instant::now(),
            seen: None,
            bar: Default::default(),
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

    pub fn section(&self) -> Section {
        self.section
    }

    /// What the pointer is on, and whether it holds something.
    pub fn over(&self) -> (Option<Part>, bool) {
        let part = match self.hover {
            Some(Touch::Part(p)) => Some(p),
            _ => None,
        };
        (part, self.held.is_some() || self.grab.is_some())
    }

    /// Which profile is folded out.
    pub fn profile(&self) -> Option<usize> {
        self.lists.profile
    }

    /// The same for a repository, whose choices are on show then.
    pub fn watch(&self) -> Option<usize> {
        self.lists.watch.filter(|_| self.section == Section::GitHub)
    }

    pub fn moves(&mut self, motion: bool) {
        self.motion = motion;
    }

    pub fn shows_player(&self) -> bool {
        use Section::{Bars, Lyrics, Player, Small};
        matches!(self.section, Player | Small | Bars | Lyrics)
    }

    /// This button is done with what it began.
    pub fn ended(&mut self, part: Part, well: bool) {
        self.ended = Some((part, well, Instant::now()));
        self.dirty = true;
    }

    /// Lets the buttons light up and give way. True while one of them still does.
    fn feel(&mut self, dt: f32) -> bool {
        let over = match self.hover {
            Some(Touch::Part(p)) if self.held.is_none_or(|h| h == Touch::Part(p)) => Some(p),
            _ => None,
        };
        if let Some(part) = over.filter(|p| !self.feels.iter().any(|f| f.part == *p)) {
            let rest = Glide::resting(0.0);
            self.feels.push(Feel { part, warm: rest, push: rest });
        }
        let held = self.held.is_some();
        for f in &mut self.feels {
            let on = over == Some(f.part);
            f.warm.aim(on as u8 as f32);
            f.push.aim((on && held) as u8 as f32);
            // it has to answer quicker than a page
            for g in [&mut f.warm, &mut f.push] {
                g.step(dt.min(0.025) * 2.0);
                if !self.motion {
                    g.jump();
                }
            }
        }
        self.feels.retain(|f| f.warm.to() > 0.0 || f.warm.moving() || f.push.moving());
        self.ended = self.ended.filter(|(.., at)| at.elapsed().as_secs_f32() < ENDED);
        self.ended.is_some() || self.feels.iter().any(|f| f.warm.moving() || f.push.moving())
    }

    /// The page of this app, which is one of those to connect.
    pub fn show_app(&mut self, name: &str) {
        let card = self
            .seen
            .as_ref()
            .and_then(|f| f.cards.iter().find(|c| c.name == name && c.ally().is_some()).cloned());
        if let Some(c) = card {
            self.click(Part::Section(Section::Apps));
            self.open_app(&c);
        }
        self.dirty = true;
    }

    fn open_app(&mut self, c: &Card) {
        self.left_at = self.marks.scroll.to();
        self.lists.card = Some((c.name.clone(), c.kind));
        self.marks.flip.aim(c.on as u8 as f32);
        self.marks.flip.jump();
        self.turn_page(0.0);
    }

    /// To this page, if it isn't open already.
    pub fn go_to(&mut self, section: Section) {
        if self.section != section {
            self.click(Part::Section(section));
        }
        self.dirty = true;
    }

    /// The places in this order, also here until everyone knows.
    fn set_places(&mut self, how: impl FnOnce(&mut Vec<Place>)) -> Option<Wish> {
        let all = &mut self.seen.as_mut()?.settings.places;
        let before = all.clone();
        how(all);
        (*all != before).then(|| Wish::Places(all.clone()))
    }

    /// The same with the cards of the overview.
    fn set_tiles(&mut self, how: impl FnOnce(&mut Vec<Tile>)) -> Option<Wish> {
        let all = &mut self.seen.as_mut()?.settings.cards;
        let before = all.clone();
        how(all);
        (*all != before).then(|| Wish::Tiles(all.clone()))
    }

    /// And with the towns that have a clock.
    fn set_clocks(&mut self, how: impl FnOnce(&mut Vec<City>)) -> Option<Wish> {
        let all = &mut self.seen.as_mut()?.settings.clocks;
        let before = all.clone();
        how(all);
        (*all != before).then(|| Wish::Clocks(all.clone()))
    }

    /// And with the repositories.
    fn set_watches(&mut self, how: impl FnOnce(&mut Vec<Watch>)) -> Option<Wish> {
        let all = &mut self.seen.as_mut()?.settings.watches;
        let before = all.clone();
        how(all);
        (*all != before).then(|| Wish::Watches(all.clone()))
    }

    /// What the one that's folded out tells of this.
    fn set_tell(&mut self, matter: usize, to: Tell) -> Option<Wish> {
        let i = self.watch()?;
        self.set_watches(|all| {
            if let Some(w) = all.get_mut(i) {
                w.tells[matter] = to;
            }
        })
    }

    fn move_line(&mut self, from: usize, to: usize) -> Option<Wish> {
        if self.section == Section::Overview {
            return self.set_tiles(|all| *all = moved(all, from, to));
        }
        self.set_places(|all| {
            if from < all.len() && to < all.len() {
                let p = all.remove(from);
                all.insert(to, p);
            }
        })
    }

    /// The profiles and which one is in use, also here until everyone knows.
    fn set_profiles(&mut self, how: impl FnOnce(&mut Vec<Profile>, &mut Uses)) -> Option<Wish> {
        let s = &mut self.seen.as_mut()?.settings;
        how(&mut s.profiles, &mut s.uses);
        Some(Wish::Profiles(s.profiles.clone(), s.uses))
    }

    /// Puts an app into the profile that's folded out, or takes it out.
    fn set_app(&mut self, file: String, on: bool) -> Option<Wish> {
        let i = self.lists.profile?;
        self.set_profiles(|all, _| {
            let Some(p) = all.get_mut(i) else { return };
            p.apps.retain(|a| !same_app(a, &file));
            if on && p.apps.len() < APPS {
                p.apps.push(file);
            }
        })
    }

    /// Done with a new name for a profile or a place.
    fn name_place(&mut self) -> Option<Wish> {
        let (i, new) = self.lists.names.take()?;
        if self.section == Section::Profiles {
            let new = Profile::named(new.trim()).trim_end().to_owned();
            let all = &self.seen.as_ref()?.settings.profiles;
            let free = all.iter().enumerate().all(|(j, p)| j == i || p.name != new);
            let new = Some(new).filter(|n| !n.is_empty() && free)?;
            return self.set_profiles(|all, _| {
                if let Some(p) = all.get_mut(i) {
                    p.name = new;
                }
            });
        }
        let new = Place::named(new.trim());
        self.set_places(|all| {
            if let Some(Place::Set { name, .. }) = all.get_mut(i).filter(|_| !new.is_empty()) {
                *name = new;
            }
        })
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
        let words = if about { policy(&self.easel.ink, n.room, |_, _, _| {}) } else { 0.0 };
        let hits = match self.section {
            Section::Find => Hits::of(&self.lists.words, &n),
            _ => Hits::default(),
        };
        Counts { words, hits, open: self.open, names: self.marks.names.now(), ..n }
    }

    /// Where something belongs that was just changed. It may have been found from
    /// elsewhere.
    pub fn page_of(&self, dial: Option<Dial>, part: Option<Part>) -> Section {
        let hits = self.seen.as_ref().map(|f| self.counts(f).hits);
        hits.and_then(|h| h.page_of(dial, part)).unwrap_or(self.section)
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
        self.open = None;
        // what stays on the next page keeps the focus
        let section = self.section;
        let stays = |t: &Touch| match t {
            Touch::Part(Part::Section(_)) => true,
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

    fn scroll_names(&mut self, by: f32) {
        let to = self.marks.names.to() + by;
        self.marks.names.aim(to.clamp(0.0, longest_names(self.room())));
    }

    /// A name in the sidebar that was out of sight, with some room around it.
    fn see_name(&mut self, s: Section) {
        if s == Section::Find {
            return;
        }
        let (least, most) = (s.top() + 46.0 - self.room().high, s.top() - NAMES - GROUP);
        let now = self.marks.names.to();
        let to = now.clamp(least.max(0.0).min(most.max(0.0)), most.max(0.0));
        self.scroll_names(to - now);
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

    /// Folds in what there was to pick, and is back at the row it came from.
    fn fold(&mut self) -> bool {
        let Some(p) = self.open.take() else { return false };
        self.focus = self.focus.map(|_| Touch::Part(Part::Open(p)));
        true
    }

    /// Clicks on the lists that need no one else. What's left is for the island.
    fn click(&mut self, p: Part) -> Option<Wish> {
        // it shows how it went, not what it would do now
        let over = |at: Instant| at.elapsed().as_secs_f32() >= ENDED;
        if self.ended.is_some_and(|(e, _, at)| e == p && !over(at)) {
            return None;
        }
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
            Part::Section(s) | Part::Go(s) => {
                // a click on the one that's open goes back to its start
                self.lists = Lists::default();
                self.section = s;
                self.left_at = 0.0;
                if let Some(c) = self.lists.app(s, &f) {
                    self.marks.flip.aim(c.on as u8 as f32);
                    self.marks.flip.jump();
                }
                self.turn_page(0.0);
                self.see_name(s);
            }
            Part::Open(p) => {
                self.open = Some(p);
                // the keyboard starts at what it is now
                self.focus = self.focus.map(|_| Touch::Part(Part::Pick(p, f.now(p))));
            }
            Part::Pick(pick, i) if self.watch().is_some() && pick.tells().is_some() => {
                self.fold();
                return self.set_tell(pick.tells()?, *Tell::ALL.get(i)?);
            }
            Part::UsualPick(pick) if self.watch().is_some() && pick.tells().is_some() => {
                let matter = pick.tells()?;
                return self.set_tell(matter, Tell::USUAL[matter]);
            }
            Part::Pick(..) if self.fold() => return Some(Wish::Click(p)),
            Part::Step(d, up) => return Some(Wish::Step(d, d.next(&f.settings, up))),
            Part::Back => _ = self.back(),
            Part::Search => self.look_for(Typed::default()),
            Part::Find => {
                self.lists.words.clear();
                self.lists.found.clear();
                self.lists.finds = true;
            }
            Part::Found(i) if self.section == Section::GitHub => {
                let new = Watch::new(self.lists.repositories(&f).get(i)?)?;
                let tells = f.tells;
                self.lists.words.clear();
                (self.focus, self.lists.finds) = (None, false);
                return self.set_watches(|all| {
                    if all.len() < github::MOST {
                        all.push(Watch { tells, ..new });
                    }
                });
            }
            Part::Watch(i) => {
                let open = self.lists.watch != Some(i);
                self.lists.watch = open.then_some(i);
            }
            Part::Unwatch if self.sure.is_none() => self.sure = Some(p),
            Part::Unwatch => {
                (self.sure, self.focus) = (None, None);
                let i = self.lists.watch.take()?;
                return self.set_watches(|all| {
                    if i < all.len() {
                        all.remove(i);
                    }
                });
            }
            Part::Branch(i) => {
                let open = self.lists.watch?;
                let all = &f.hub.watched.get(open)?.branches;
                let name = all.get(i)?;
                return self.set_watches(|list| {
                    if let Some(w) = list.get_mut(open) {
                        w.flip(name, all);
                    }
                });
            }
            Part::Found(i) => {
                let (name, _, at, zone) = self.lists.found.get(i)?.clone();
                (self.lists.words, self.lists.found) = Default::default();
                (self.focus, self.lists.finds) = (None, false);
                if self.section == Section::Overview {
                    let city = City { name, zone: zone.into() };
                    return self.set_clocks(|all| {
                        if !city.zone.is_empty() && !all.contains(&city) {
                            all.push(city);
                        }
                    });
                }
                let there = |p: &Place| matches!(p, Place::Set { at: o, .. } if *o == at);
                return self.set_places(|all| {
                    if !all.iter().any(there) {
                        all.push(Place::Set { at, name });
                    }
                });
            }
            Part::Leaves(i) => {
                self.focus = None;
                return f.over.get(i).map(|(file, _)| Wish::Over(file.clone(), false));
            }
            Part::Stays(i) => {
                self.focus = None;
                return f.running.get(i).map(|(file, _)| Wish::Over(file.clone(), true));
            }
            Part::Profile(i) => {
                let open = self.lists.profile != Some(i);
                self.lists.profile = open.then_some(i);
            }
            Part::Rename => {
                let i = self.lists.profile?;
                let name = f.settings.profiles.get(i)?.name.clone();
                self.lists.names = Some((i, Typed::marked(name)));
                self.scroll_by(-1e6);
            }
            Part::Unprofile if self.sure.is_none() => self.sure = Some(p),
            Part::Unprofile => {
                self.sure = None;
                self.focus = None;
                let i = self.lists.profile.take()?;
                return self.set_profiles(|all, uses| {
                    if i < all.len() {
                        all.remove(i);
                    }
                    *uses = match *uses {
                        Uses::One(j) if j == i => Uses::None,
                        Uses::One(j) if j > i => Uses::One(j - 1),
                        other => other,
                    };
                });
            }
            Part::NewProfile => {
                let i = f.settings.profiles.len();
                let is = |n: &String| f.settings.profiles.iter().any(|p| p.name == *n);
                let name = (1..).map(|n| format!("Profile {n}")).find(|n| !is(n))?;
                self.lists.profile = Some(i);
                self.lists.names = Some((i, Typed::marked(name.clone())));
                return self.set_profiles(|all, _| {
                    all.push(Profile { name, ..Profile::default() });
                });
            }
            Part::Without(i) => {
                self.focus = None;
                let file = f.over.get(i)?.0.clone();
                return self.set_app(file, false);
            }
            Part::With(i) => {
                self.focus = None;
                let file = f.running.get(i)?.0.clone();
                return self.set_app(file, true);
            }
            Part::BrowseFor => return self.lists.profile.map(Wish::BrowseFor),
            Part::Here => return self.set_places(|all| all.push(Place::Here)),
            Part::Unclock(i) => {
                self.focus = None;
                return self.set_clocks(|all| {
                    if i < all.len() {
                        all.remove(i);
                    }
                });
            }
            Part::Unplace(i) => {
                self.focus = None;
                return self.set_places(|all| {
                    if i < all.len() {
                        all.remove(i);
                    }
                });
            }
            Part::Untile(i) => {
                self.focus = None;
                return self.set_tiles(|all| {
                    if i < all.len() {
                        all.remove(i);
                    }
                });
            }
            Part::Wide(i) => {
                return self.set_tiles(|all| {
                    if may_turn(all, i) {
                        all[i].wide = !all[i].wide;
                    }
                });
            }
            Part::Place(i) => {
                // wherever the PC is has the name of the town there
                if let Some(Place::Set { name, .. }) = f.settings.places.get(i) {
                    self.lists.names = Some((i, Typed::marked(name.clone())));
                }
            }
            Part::Grip(_) => {}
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
                // some have a page of their own
                let page = match c.ally() {
                    Some(Ally::Spotify) => Section::Spotify,
                    Some(Ally::Google) => Section::Calendar,
                    Some(Ally::GitHub) => Section::GitHub,
                    None if matches!(p, Part::Add(_)) => {
                        return Some(Wish::Flip(c.id.clone(), c.kind));
                    }
                    _ => {
                        self.open_app(c);
                        return None;
                    }
                };
                return self.click(Part::Go(page));
            }
            Part::App(feed) => self.show_app(feed.name()),
            Part::Flip => {
                let c = self.lists.app(self.section, &f)?;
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
                self.see_name(self.section);
                self.turn_page(0.0);
            }
            Part::Usual(d) => return Some(Wish::Step(d, d.usual())),
            Part::UsualPick(p) => return Some(Wish::Click(Part::UsualPick(p))),
            Part::Clear | Part::Reset | Part::Delete | Part::Restore | Part::Fetch | Part::Wipe
                if self.sure.is_none() =>
            {
                self.sure = Some(p);
            }
            Part::Clear | Part::Reset | Part::Delete | Part::Restore | Part::Fetch | Part::Wipe => {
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
        if let Touch::Part(Part::Section(s)) = to {
            self.see_name(s);
        }
        // on a list it may be out of sight
        let lists = match to {
            Touch::Part(Part::Card(_) | Part::Add(_)) => Some(CARDS),
            Touch::Part(Part::Entry(_)) if self.section == Section::History => Some(ENTRIES),
            // with the words above the first of them
            Touch::Part(Part::Keys(_) | Part::NoKeys(_)) => Some(KEYS + 42.0),
            Touch::Part(Part::Section(_) | Part::Fold) => None,
            _ if n.open.is_none() && !self.section.is_list() => Some(upper(self.section) + 38.0),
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

    fn look_for(&mut self, words: Typed) {
        self.lists.words = words;
        self.marks.scroll.aim(0.0);
    }

    /// What's left to do after a key in a text box. True if there are other words now.
    fn after_key(&mut self, did: Did, most: usize) -> bool {
        match did {
            Did::Nothing | Did::Moved => false,
            Did::Changed => true,
            Did::Copied(words, cut) => {
                others::copy_words(self.window, &words);
                cut
            }
            Did::Pastes => {
                let text = others::pasted(self.window).unwrap_or_default();
                let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
                if let Some((_, name)) = &mut self.lists.names {
                    return name.insert(&words, most) == Did::Changed;
                }
                match repository(&text).filter(|_| self.section == Section::GitHub) {
                    // one at a time, so it takes the place of what was there
                    Some(name) => {
                        self.lists.words.write('\u{1}', most);
                        self.lists.words.insert(&name, most) == Did::Changed
                    }
                    None => self.lists.words.insert(&words, most) == Did::Changed,
                }
            }
        }
    }

    /// Other places or repositories fit now, so to where they are.
    fn see_found(&mut self) {
        if self.section != Section::GitHub {
            self.lists.find_places();
        }
        if let Some(f) = &self.seen {
            let n = Counts { scroll: 0.0, ..self.counts(f) };
            let line = laid(self.section, &n).into_iter().find(|(l, _)| matches!(l, Line::Find(_)));
            let top = line.map_or(0.0, |(_, a)| a.top - upper(self.section));
            let now = self.marks.scroll.to();
            self.marks.scroll.aim(now.clamp((top - 220.0).max(0.0), top));
        }
    }

    /// The best of what was found: an app, or the page a setting is on.
    fn open_first(&mut self) -> Option<Wish> {
        if self.section == Section::Apps {
            return self.click(Part::Card(0));
        }
        if self.section == Section::History {
            return self.click(Part::Entry(0));
        }
        let n = self.counts(self.seen.as_ref()?);
        let all = rows(self.section, &n);
        if let [Line::Crumb(_), Line::App(feed), ..] = all[..] {
            return self.click(Part::App(feed));
        }
        let to = all.into_iter().find_map(|row| match row {
            Line::Crumb(s) | Line::Go(s, ..) => Some(s),
            _ => None,
        })?;
        self.click(Part::Go(to))
    }

    pub fn handle(&mut self, e: Event) -> Result<Option<Wish>> {
        self.dirty = true;
        let lists = match self.section {
            Section::Apps => self.lists.card.is_none(),
            Section::History => self.lists.entry.is_none(),
            s => s == Section::Find,
        };
        const FIND: Touch = Touch::Part(Part::Find);
        let seen = self.seen.as_ref().map(|f| &f.settings);
        let finds = self.open.is_none()
            && match self.section {
                Section::Weather => seen.is_some_and(|s| s.places.len() < PLACES),
                // there, someone who types may as well look for a setting
                Section::Overview => {
                    let asked = self.lists.finds || self.focus == Some(FIND);
                    asked && seen.is_some_and(|s| s.clocks.len() < CITIES)
                }
                Section::GitHub => {
                    let asked = self.lists.finds || self.focus == Some(FIND);
                    asked && seen.is_some_and(|s| s.watches.len() < github::MOST)
                }
                _ => false,
            };
        let hub = self.section == Section::GitHub;
        // the names there are longer than those of towns
        let most = match self.lists.names {
            Some(_) => NAME,
            None if hub => 140,
            None => 40,
        };
        // the text box that has the keys, if there's one
        const SEARCH: Touch = Touch::Part(Part::Search);
        let typing = match &mut self.lists.names {
            Some((_, name)) => Some(name),
            None if finds && self.focus.is_none_or(|t| t == FIND) => Some(&mut self.lists.words),
            None if lists && self.focus.is_none_or(|t| t == SEARCH) => Some(&mut self.lists.words),
            None => None,
        };
        if let (Event::Key(k, held) | Event::Again(k, held), Some(text)) = (&e, typing)
            && !held.alt
        {
            // that comes as something typed as well
            if held.ctrl && matches!(VIRTUAL_KEY(*k), VK_Z | VK_Y) && text.has_steps() {
                return Ok(None);
            }
            let did = text.press(*k, held.ctrl, held.shift);
            if did != Did::Nothing {
                if self.after_key(did, most) && self.lists.names.is_none() {
                    if finds {
                        self.see_found();
                    } else {
                        self.marks.scroll.aim(0.0);
                    }
                }
                return Ok(None);
            }
        }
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
            Event::Move(_, y) if let Some(Touch::Part(Part::Grip(i))) = self.held => {
                self.lists.pulled = y as f32 / self.easel.scale;
                let Some(f) = &self.seen else { return Ok(None) };
                let to = dropped(self.section, &self.counts(f), self.lists.pulled);
                self.held = Some(Touch::Part(Part::Grip(to)));
                self.hover = self.held;
                self.move_line(i, to)
            }
            Event::Move(x, y) => {
                self.aside = x as f32 / self.easel.scale < self.room().aside() + 8.0;
                self.hover = self.find(x, y);
                let Some(Touch::Dial(d, _)) = self.held else { return Ok(None) };
                let Some(f) = &self.seen else { return Ok(None) };
                let all = dials(self.section, &self.counts(f));
                let track = all.into_iter().find(|(o, _)| *o == d);
                track.map(|(_, t)| Wish::Dial(d, t.along(x as f32 / self.easel.scale)))
            }
            Event::Leave => {
                (self.hover, self.aside) = (None, false);
                None
            }
            Event::Down(x, y) => {
                self.focus = None;
                // from here on, Ctrl and Z is about the settings again
                self.lists.words.settle();
                self.held = self.find(x, y);
                if self.held.is_none() {
                    // next to what's folded out
                    self.open = None;
                }
                if let Some(Touch::Part(Part::Grip(_))) = self.held {
                    self.lists.pulled = y as f32 / self.easel.scale;
                }
                match self.held {
                    // a click anywhere else is done with a name
                    held if self.lists.names.as_ref().is_some_and(|(i, _)| {
                        let own = [Part::Place(*i), Part::Profile(*i)].map(Touch::Part);
                        held.is_none_or(|h| !own.contains(&h))
                    }) =>
                    {
                        self.name_place()
                    }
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
                self.open = None;
                if self.aside {
                    self.scroll_names(by * -110.0);
                } else {
                    self.scroll_by(by * -110.0);
                }
                None
            }
            Event::Typed(c) if let Some((_, name)) = &mut self.lists.names => {
                let did = name.write(c, most);
                self.after_key(did, most);
                None
            }
            Event::Key(k, _) | Event::Again(k, _)
                if self.lists.names.is_some()
                    && matches!(VIRTUAL_KEY(k), VK_RETURN | VK_ESCAPE | VK_SPACE | VK_TAB) =>
            {
                match VIRTUAL_KEY(k) {
                    VK_ESCAPE => self.lists.names = None,
                    VK_SPACE => {}
                    _ => return Ok(self.name_place()),
                }
                None
            }
            Event::Behind if self.lists.names.is_some() => self.name_place(),
            Event::Typed(c) if finds && self.focus.is_none_or(|t| t == FIND || c != ' ') => {
                let did = self.lists.words.write(c, most);
                if self.after_key(did, most) {
                    self.see_found();
                }
                None
            }
            // a button that has the focus takes the space bar
            Event::Typed(' ') if self.focus.is_some_and(|t| t != Touch::Part(Part::Search)) => None,
            Event::Typed(c) if lists => {
                let did = self.lists.words.write(c, most);
                if self.after_key(did, most) {
                    self.marks.scroll.aim(0.0);
                }
                None
            }
            // on every other page, letters look through all of them
            Event::Typed(c)
                if !finds
                    && self.section != Section::Apps
                    && self.records.is_none()
                    && !c.is_control()
                    && c != ' ' =>
            {
                self.click(Part::Section(Section::Find));
                self.lists.words.write(c, most);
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
                    VK_Z | VK_Y if held.ctrl => {
                        let again = VIRTUAL_KEY(k) == VK_Y || held.shift;
                        let part = if again { Part::Redo } else { Part::Undo };
                        return Ok(Some(Wish::Click(part)));
                    }
                    VK_F if held.ctrl => _ = self.click(Part::Section(Section::Find)),
                    VK_TAB if held.ctrl => self.beside(held.shift),
                    VK_TAB => self.go_on(held.shift),
                    VK_RETURN | VK_SPACE if self.focus.is_some() => {
                        return Ok(match self.focus {
                            Some(Touch::Part(Part::Search)) => {
                                // the space goes into the words, and Enter opens the first
                                let opens = VIRTUAL_KEY(k) == VK_RETURN;
                                let found = opens && !self.lists.words.is_empty();
                                if found { self.open_first() } else { None }
                            }
                            Some(FIND) if !self.lists.words.is_empty() => {
                                if VIRTUAL_KEY(k) == VK_RETURN {
                                    self.click(Part::Found(0))
                                } else {
                                    None
                                }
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
                            (Some(Touch::Part(Part::Grip(i))), Some(f))
                                if matches!(key, VK_UP | VK_DOWN) =>
                            {
                                let to = if less { i.saturating_sub(1) } else { i + 1 };
                                let n = match self.section {
                                    Section::Overview => f.settings.cards.len(),
                                    _ => f.settings.places.len(),
                                };
                                let to = to.min(n.saturating_sub(1));
                                self.focus = Some(Touch::Part(Part::Grip(to)));
                                return Ok(self.move_line(i, to));
                            }
                            _ => self.go_on(less),
                        }
                    }
                    VK_ESCAPE if hub && finds && !self.lists.words.is_empty() => {
                        self.click(Part::Find);
                    }
                    VK_ESCAPE if self.fold() || self.back() => {}
                    VK_ESCAPE if lists && !self.lists.words.is_empty() => {
                        self.look_for(Typed::default());
                    }
                    VK_ESCAPE if finds && !self.lists.words.is_empty() => {
                        self.click(Part::Find);
                    }
                    VK_ESCAPE => return Ok(Some(Wish::Close)),
                    VK_RETURN if finds && (hub || !self.lists.found.is_empty()) => {
                        return Ok(self.click(Part::Found(0)));
                    }
                    VK_RETURN if lists && !self.lists.words.is_empty() => {
                        return Ok(self.open_first());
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
        self.scroll_names(0.0);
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
        let kind = KINDS.iter().position(|k| *k == self.lists.kind);
        self.marks.kind.aim(kind.unwrap_or(0) as f32);
        self.marks.which.aim(self.lists.which as usize as f32);
        if let Some(c) = self.lists.app(self.section, facts) {
            self.marks.flip.aim(c.on as u8 as f32);
        }
        if let Some(bar) = &facts.bar {
            self.bar = bar.clone();
        }
        self.marks.bar.aim(facts.bar.is_some() as u8 as f32);
        if !self.motion {
            self.marks.all().for_each(Glide::jump);
        }
        self.marks.all().for_each(|g| g.step(dt.min(0.05)));
        let age = self.since.elapsed().as_secs_f32();
        let feels = self.feel(dt);
        let moving = feels || self.before.is_some() || self.marks.all().any(|g| g.moving());
        let coloured = matches!(self.section, Section::Colours | Section::Player)
            && facts.settings.colours == Colours::Flow;
        // the bars dance even when nothing plays, so there's something to judge
        let glides = self.section == Section::Songs && facts.settings.titles.when != When::Never;
        let (set, words) = (&facts.settings, matches!(self.section, Section::Lyrics));
        let words = words
            || self.section == Section::Small
            || self.section == Section::Player && Toggle::Within.of(set);
        let bars = self.section == Section::Bars;
        let works = match self.section {
            Section::Spotify
            | Section::Calendar
            | Section::GitHub
            | Section::Apps
            | Section::Updates
            | Section::Find => {
                let all = [Part::Spotify, Part::Google, Part::GitHub, Part::Check];
                let feeds = Feed::ALL.map(Part::Feed);
                all.into_iter().chain(feeds).any(|p| facts.work(p) == Work::Goes)
            }
            _ => false,
        };
        let flows = self.motion && (coloured || glides || words || bars || works);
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
            bar: &self.bar,
            section: self.section,
            lists: &self.lists,
            sure: self.sure,
            feels: &self.feels,
            ended: self.ended.map(|(p, well, at)| (p, well, at.elapsed().as_secs_f32())),
            motion: self.motion,
            aside: self.aside,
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
    bar: &'a (String, Option<bool>),
    section: Section,
    lists: &'a Lists,
    sure: Option<Part>,
    feels: &'a [Feel],
    /// The button that's done, whether that went well, and for how many seconds.
    ended: Option<(Part, bool, f32)>,
    motion: bool,
    aside: bool,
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
            Section::Player => rect(start, 74.0, end, 244.0),
            Section::Small => rect(start, 74.0, end, 264.0),
            _ => rect(start, 74.0, end, 194.0),
        };
        let coloured = matches!(self.section, Section::Colours | Section::Player);
        let set = &f.settings;
        let world = stretch(scale, 0.0, 0.0);
        let on = (2.0 - self.marks.picks[Pick::Colours as usize].now()).clamp(0.0, 1.0);
        let preview = if coloured && on > 0.0 {
            let (wide, high) = (area.right - area.left, area.bottom - area.top);
            let time = if set.colours == Colours::Still { 20.0 } else { self.flowed };
            let flow = Flow {
                colours: f.palette,
                time,
                strength: set.strength,
                waves: set.waves,
                turned: (set.black == Black::Bottom) as u8 as f32,
                then: None,
            };
            Some(ink.flow_brush(t, flow, 0, (wide, high), (area.left, area.top), on)?)
        } else {
            None
        };
        let apps = matches!(self.section, Section::Hiding | Section::Notifications);
        if self.section.is_list() || apps {
            let all: Vec<_> = f.pictures.iter().map(|(_, e)| Some(e.clone())).collect();
            ink.collect_icons(t, &all)?;
        } else if self.section == Section::GitHub {
            let all: Vec<_> = f.hub.watched.iter().map(|w| w.icon.clone()).collect();
            ink.collect_icons(t, &all)?;
        }
        ink.accent = f.accent;
        let mut pen = Pen::new(ink, t, world, 9.0)?;
        let texts = &pen.ink.texts;
        pen.rounded(BACK, rect(-1.0, -1.0, room.wide + 1.0, room.high + 1.0), 0.0);
        // the names leave before their room does
        let names = (room.side * 2.0 - 1.0).max(0.0);
        pen.text("Island", &texts.title, thin(WHITE, names), rect(60.0, 17.0, 180.0, 47.0));
        if f.dev {
            let badge = rect(122.0, 23.0, 158.0, 41.0);
            pen.rounded(thin(pen.tint(), names), badge, 9.0);
            pen.text("Dev", &texts.label, thin(DARK, names), badge);
        }
        // what folds out comes last, on top of everything
        let still = Counts { open: None, ..self.n };
        let list = parts(self.section, still);
        let place = |p: Part| list.iter().find(|(o, _)| *o == p).map(|(_, a)| *a);

        // the names of the pages
        let (now, aside) = (self.section, room.aside());
        for s in Section::ALL {
            let a = named(s, &self.n);
            if s == Section::Look {
                // from here on they're scrolled, with one mark for all of them
                pen.clip(rect(0.0, NAMES - 4.0, aside + 8.0, room.high));
                if now != Section::Find {
                    let top = self.marks.section.now() - self.n.names;
                    pen.rounded(GROOVE, rect(a.left, top, a.right, top + 32.0), 9.0);
                }
            }
            if let Some((words, _)) = Section::GROUPS.iter().find(|(_, first)| *first == s) {
                let r = rect(a.left + 10.0, a.top - GROUP, a.right, a.top - 4.0);
                pen.text(words, &texts.time, thin(QUIET, names), r);
                // folded in, a line is enough
                let (x, y) = (a.left + 18.0, a.top - 12.0);
                let line = thin(WHITE, 0.14 * (1.0 - room.side * 2.0).max(0.0));
                pen.rounded(line, rect(x - 9.0, y, x + 9.0, y + 1.0), 0.0);
            }
            let over = self.over(Part::Section(s));
            if s == Section::Find {
                pen.rounded(if over || now == s { GROOVE } else { TILE }, of(a), 9.0);
            } else if over && s != now {
                pen.rounded(TILE, of(a), 9.0);
            }
            let c = if s == now { WHITE } else { GREY };
            pen.sign(sign_on(s), false, c, a.left + 18.0, a.middle().1);
            if names > 0.0 {
                let r = rect(a.left + 40.0, a.top, a.right - 4.0, a.bottom);
                pen.text(s.name(), &texts.artist, thin(c, names), r);
            }
        }
        pen.unclip();
        let (longest, high) = (longest_names(room), room.high - NAMES - 8.0);
        if longest > 0.0 {
            let long = high * high / (high + longest);
            let y = NAMES + (high - long) * (self.n.names / longest).clamp(0.0, 1.0);
            let c = if self.aside { GROOVE } else { TILE };
            pen.rounded(c, rect(aside + 5.0, y, aside + 8.0, y + long), 1.5);
        }
        if let Some(a) = place(Part::Fold) {
            if self.over(Part::Fold) {
                pen.rounded(TILE, of(a), 11.0);
            }
            pen.sign(sign::FOLD, false, GREY, a.middle().0, a.middle().1);
        }
        if self.n.opened == Opened::List {
            pen.text(now.name(), &texts.heading, WHITE, rect(start, 6.0, end, 38.0));
            let about = match now {
                Section::Keys => {
                    "They work wherever you are, also while the island is out of sight."
                }
                s => s.about(),
            };
            pen.text(about, &texts.artist, QUIET, rect(start, 35.0, end, 57.0));
        }

        let colours = |pen: &Pen| {
            pen.rounded(full(island::shape::flow::BLACK), area, 18.0);
            if let Some(brush) = &preview {
                unsafe { brush.SetOpacity(pen.see) };
                let round = D2D1_ROUNDED_RECT { rect: area, radiusX: 18.0, radiusY: 18.0 };
                unsafe { t.FillRoundedRectangle(&round, brush) };
            }
        };
        let mut shown = 0.0;
        match self.section {
            Section::Player => {
                colours(&pen);
                shown = pen.see;
            }
            Section::Colours => {
                colours(&pen);
                let words = match set.from {
                    From::Cover => "The cover’s colours, behind the song",
                    From::Accent => "Your accent colour, behind the song",
                };
                pen.text(words, &texts.label, WHITE, area);
            }
            Section::Small => {
                pen.rounded(full(island::shape::flow::BLACK), area, 18.0);
                self.chosen_spot(&pen, f, rect(start, 220.0, end, 248.0));
                if let Some(a) = place(Part::UsualSmall) {
                    let (x, y) = a.middle();
                    let over = self.over(Part::UsualSmall);
                    if over {
                        pen.rounded(LIT, of(a), 9.0);
                    }
                    pen.back_arrow(x, y, if over { pen.tint() } else { GREY });
                }
            }
            Section::Lyrics => pen.rounded(full(island::shape::flow::BLACK), area, 18.0),
            Section::Songs => {
                pen.rounded(full(island::shape::flow::BLACK), area, 18.0);
                let words = "A title that is much too long to fit in here";
                let (words, room) = (words, 171.0);
                let wide = pen.ink.wide(words);
                let left = (area.left + area.right - room) / 2.0;
                let y = (area.top + area.bottom) / 2.0;
                let r = rect(left, y - 10.0, left + room, y + 10.0);
                let glides = set.titles.when != When::Never && self.time > 0.0;
                // here it comes round again soon, or there'd be nothing to judge
                let ride = Ride { wide, pace: set.titles.pace, first: 1.0, again: Some(1.5) };
                let slide = ride.at(self.time, None).0;
                let slide = glides.then_some(slide);
                pen.name(words, &texts.small_title, WHITE, r, slide)?;
            }
            Section::Bars => {
                pen.rounded(full(island::shape::flow::BLACK), area, 18.0);
                let (small, large) = set.bars.counts();
                let (accent, row) = match &f.playing {
                    Some(p) => (p.what.accent, p.wave.clone()),
                    None => (PEACH, spread(&wave(self.flowed as f64, 0.95), large)),
                };
                let y = (area.top + area.bottom) / 2.0;
                let r = rect(start + 36.0, y - 27.0, start + 250.0, y + 27.0);
                let c = pen.bar_tint(set.bars, accent);
                pen.bars(&row, r, set.bars, c)?;
                let half = 5.2 * small as f32;
                let r = rect(end - 78.0 - half, y - 17.0, end - 78.0 + half, y + 17.0);
                pen.bars(&spread(&row, small), r, set.bars, c)?;
            }
            Section::Find => {
                let hint = "What would you like to change? Just type, “joined” for example";
                self.search(&pen, place(Part::Search), hint);
            }
            Section::Privacy => self.privacy(&mut pen, &list)?,
            Section::Keys => {
                pen.clip(rect(0.0, KEYS - 4.0, room.wide, room.high));
                for (i, (name, all)) in Deed::GROUPS.iter().enumerate() {
                    let y = deeds(&self.n, i);
                    let r = rect(start + 2.0, y + 4.0, end, y + 28.0);
                    pen.text(name, &texts.group, WHITE, r);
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
            _ => {}
        }
        let rows = laid(self.section, &still);
        if !rows.is_empty() {
            let top = first_row(self.section, &self.n);
            pen.clip(rect(0.0, top - 3.0, room.wide, room.high));
            let held = match self.held {
                Some(Touch::Part(Part::Grip(i))) if self.section == Section::Overview => {
                    Some(Line::Tile(i))
                }
                Some(Touch::Part(Part::Grip(i))) => Some(Line::Place(i)),
                _ => None,
            };
            // what folds out of a row is on its card, with a thin line in between
            let mut boxes: Vec<Area> = Vec::new();
            for (row, a) in rows.iter().filter(|(row, _)| row.boxed()) {
                match boxes.last_mut().filter(|b| (b.bottom - a.top).abs() < 0.5) {
                    Some(b) => {
                        b.bottom = a.bottom;
                        let left = a.left + if matches!(row, Line::Find(_)) { 0.0 } else { IN };
                        let thin = rect(left, a.top - 0.5, a.right - 18.0, a.top + 0.5);
                        pen.rounded([1.0, 1.0, 1.0, 0.07], thin, 0.0);
                    }
                    None => boxes.push(*a),
                }
            }
            for b in boxes {
                pen.rounded(TILE, of(b), 14.0);
            }
            let mut pulled = None;
            for (row, a) in rows {
                if held == Some(row) {
                    // it's on top of the others
                    let half = (a.bottom - a.top) / 2.0;
                    let y = self.lists.pulled;
                    pulled = Some((row, Area { top: y - half, bottom: y + half, ..a }));
                    pen.rounded([0.0, 0.0, 0.0, 0.18], of(a), 0.0);
                } else if a.bottom > top - 3.0 && a.top < room.high {
                    pen.see *= if lacks(row, set).is_none() { 1.0 } else { 0.56 };
                    self.row(&pen, f, row, a);
                    pen.settle();
                }
            }
            if let Some((row, a)) = pulled {
                pen.rounded([0.16, 0.16, 0.18, 1.0], of(a), 14.0);
                self.row(&pen, f, row, a);
                pen.line_box(of(a), 14.0, 1.6, pen.tint());
            }
            pen.unclip();
            // those scroll on their own, below these
            if !self.section.is_list() {
                self.scrolled(&pen, top);
            }
        }
        match (self.section, self.n.opened) {
            (Section::Apps | Section::History, Opened::Entry) => {
                self.one_entry(&mut pen, f, &list)?
            }
            (Section::Apps, Opened::Card { .. }) => self.one_app(&mut pen, f, &list)?,
            (Section::GitHub | Section::Spotify, _) => self.allowed(&pen, f, &list),
            (Section::Apps, _) => self.directory(&mut pen, f, &list)?,
            (Section::History, _) => self.history(&mut pen, f, &list)?,
            _ => {}
        }
        pen.settle();
        if let Some(a) =
            self.focus.filter(|_| self.open().is_none()).and_then(|t| self.ring(t, &list))
        {
            let r = rect(a.left - 3.0, a.top - 3.0, a.right + 3.0, a.bottom + 3.0);
            pen.line_box(r, 14.0, 1.8, pen.tint());
        }
        // folded in, the names come out one by one
        if let Some(Touch::Part(Part::Section(s))) = self.hover
            && room.side < 0.5
            && let Some(a) = place(Part::Section(s))
        {
            pen.settle();
            let wide = pen.ink.wide(s.name()) + 24.0;
            let r = rect(a.right + 8.0, a.top + 2.0, a.right + 8.0 + wide, a.bottom - 2.0);
            pen.rounded([0.2, 0.2, 0.22, 1.0], r, 9.0);
            pen.text(s.name(), &texts.label, WHITE, r);
        }
        pen.settle();
        if shown > 0.0 {
            let playing = Some(f.playing.clone().unwrap_or_else(|| sample(f.palette, set)));
            let volume = f.volume.or(Some(Volume { percent: 60, muted: false }));
            let player = Layout::of(None, false, set, true);
            let words = self.sung(f);
            let (extras, bars) = (set.extras, set.bars);
            let rest = Scene::empty(NO_POSE);
            let heart = if extras.has(Extra::Like) { Heart::On } else { Heart::Gone };
            let scene = Scene { playing, volume, extras, heart, bars, player, words, ..rest };
            let high =
                scene.playing.as_ref().map_or(0.0, |p| Page::Player(scene.layout(p)).height());
            // also when there is more to it
            let by = (area.bottom - area.top - 16.0) / high.max(1.0);
            let by = by.min(0.8);
            let left = (area.left + area.right - WIDTH * by) / 2.0;
            let top = (area.top + area.bottom - high * by) / 2.0;
            ink.preview(t, then(stretch(by, left, top), world), shown, &scene)?;
        }
        let (x, y) = ((area.left + area.right) / 2.0, (area.top + area.bottom) / 2.0);
        let room = area.right - area.left - 24.0;
        if self.section == Section::Small {
            let (at, by) = island(&self.n);
            self.small(ink, t, world, f, at, self.n.small, by)?;
        }
        if self.section == Section::Lyrics {
            let (small, large) = (Toggle::Along.of(set), Toggle::Within.of(set));
            if small {
                let y = if large { area.top + 34.0 } else { y };
                let most = if large { room.min(set.wide) } else { room };
                let small = Small::wider(set, true, self.sung(f).open, set.roomy);
                let by = (most / small.wide).min(1.25);
                self.small(ink, t, world, f, (x, y), small, by)?;
            }
            if let Some(v) = self.sung(f).player.filter(|_| large || !small) {
                let (y, by) = if small { (area.bottom - 34.0, 1.0) } else { (y, 1.3) };
                let half = (room - 8.0) / 2.0 / by;
                let at = then(stretch(by, x, y), world);
                ink.preview_words(t, at, rect(-half, -21.0, half, 21.0), &v)?;
            }
        }
        self.changed(&Pen::new(ink, t, world, 9.0)?);
        if let Some((p, a)) = self.open() {
            self.folded(&Pen::new(ink, t, world, 9.0)?, f, p, a);
        }
        Ok(())
    }

    /// What was just changed, which comes up from the lower edge.
    fn changed(&self, pen: &Pen) {
        let out = self.marks.bar.now().clamp(0.0, 1.0);
        if out <= 0.01 {
            return;
        }
        let down = (1.0 - out) * 74.0;
        let [all, button] =
            bar(self.n.room).map(|a| Area { top: a.top + down, bottom: a.bottom + down, ..a });
        for i in 1..=5 {
            let by = i as f32 * 2.0;
            let r = rect(all.left - by, all.top - by + 4.0, all.right + by, all.bottom + by + 4.0);
            pen.rounded([0.0, 0.0, 0.0, 0.07], r, 14.0 + by);
        }
        pen.rounded([0.19, 0.19, 0.215, 1.0], of(all), 14.0);
        pen.line_box(of(all), 14.0, 1.0, GROOVE);
        let texts = &pen.ink.texts;
        let (words, back) = self.bar;
        let right = if back.is_some() { button.left - 8.0 } else { all.right - 16.0 };
        pen.text(words, &texts.artist, WHITE, rect(all.left + 18.0, all.top, right, all.bottom));
        if let Some(again) = back {
            let over = self.over(if *again { Part::Redo } else { Part::Undo });
            pen.rounded(if over { pen.tint() } else { LIT }, of(button), 10.0);
            let word = if *again { "Redo" } else { "Undo" };
            pen.text(word, &texts.label, if over { DARK } else { WHITE }, of(button));
        }
    }

    fn open(&self) -> Option<(Pick, Area)> {
        folded(self.section, &self.n)
    }

    /// Everything there is to pick, with a tick at what it is now.
    fn folded(&self, pen: &Pen, f: &Facts, p: Pick, a: Area) {
        for i in 1..=5 {
            let by = i as f32 * 2.0;
            let r = rect(a.left - by, a.top - by + 4.0, a.right + by, a.bottom + by + 4.0);
            pen.rounded([0.0, 0.0, 0.0, 0.07], r, 13.0 + by);
        }
        pen.rounded([0.165, 0.165, 0.185, 1.0], of(a), 13.0);
        pen.line_box(of(a), 13.0, 1.0, GROOVE);
        let now = f.now(p);
        for (part, a) in parts(self.section, self.n) {
            let Part::Pick(_, i) = part else { continue };
            if self.over(part) || self.focus == Some(Touch::Part(part)) {
                pen.rounded(GROOVE, of(a), 9.0);
            }
            let r = rect(a.left + 8.0, a.top, a.right - 30.0, a.bottom);
            // those on the overview can't be added again
            let adds = p == Pick::Deal;
            let gone =
                |c| c == settings::Card::Nothing || f.settings.cards.iter().any(|t| t.card == c);
            let now = i == now && !adds;
            let c = match now {
                true => WHITE,
                _ if adds && gone(settings::Card::ALL[i]) => thin(WHITE, 0.35),
                _ => thin(WHITE, 0.78),
            };
            pen.text(&f.named(p, i), &pen.ink.texts.artist, c, r);
            if now {
                let (x, y) = (a.right - 17.0, a.middle().1);
                pen.line((x - 5.0, y + 0.5), (x - 1.5, y + 4.0), 1.8, pen.tint());
                pen.line((x - 1.5, y + 4.0), (x + 5.5, y - 3.5), 1.8, pen.tint());
            }
        }
    }

    /// The words at the left of a row, up to `right`.
    fn says(&self, pen: &Pen, a: Area, left: f32, right: f32, name: &str, about: &str) {
        let texts = &pen.ink.texts;
        let y = a.middle().1;
        if about.is_empty() {
            pen.text(name, &texts.small_title, WHITE, rect(left, y - 12.0, right, y + 11.0));
            return;
        }
        pen.text(name, &texts.small_title, WHITE, rect(left, y - 22.0, right, y - 1.0));
        pen.text(about, &texts.said, QUIET, rect(left, y - 1.0, right, y + 21.0));
    }

    /// What's picked, with the arrow that folds the others out.
    fn chosen(&self, pen: &Pen, f: &Facts, p: Pick, v: Area) {
        let texts = &pen.ink.texts;
        let open = self.n.open == Some(p);
        let over = open || self.over(Part::Open(p));
        pen.rounded(if over { LIT } else { [1.0, 1.0, 1.0, 0.10] }, of(v), 10.0);
        pen.line_box(of(v), 10.0, 1.0, if open { pen.tint() } else { GROOVE });
        let r = rect(v.left + 14.0, v.top, v.right - 30.0, v.bottom);
        pen.text(&f.named(p, f.now(p)), &texts.artist, WHITE, r);
        let (x, y) = (v.right - 18.0, v.middle().1);
        let up = if open { -2.5 } else { 2.5 };
        pen.line((x - 4.5, y - up), (x, y + up), 1.8, WHITE);
        pen.line((x, y + up), (x + 4.5, y - up), 1.8, WHITE);
    }

    /// One line of a page.
    fn row(&self, pen: &Pen, f: &Facts, row: Line, a: Area) {
        self.line_of(pen, f, row, a);
        // back to how it came
        if let Some((part, a)) = usual(row, a, &self.n) {
            let (x, y) = a.middle();
            let over = self.over(part);
            if over {
                pen.rounded(LIT, of(a), 9.0);
            }
            pen.back_arrow(x, y, if over { pen.tint() } else { GREY });
        }
    }

    fn line_of(&self, pen: &Pen, f: &Facts, row: Line, a: Area) {
        let (set, texts) = (&f.settings, &pen.ink.texts);
        let (left, y) = (a.left + IN, a.middle().1);
        let x = a.left + IN / 2.0;
        // the box is there already
        let back = |over: bool| {
            if over {
                let r = rect(a.left + 5.0, a.top + 5.0, a.right - 5.0, a.bottom - 5.0);
                pen.rounded([1.0, 1.0, 1.0, 0.08], r, 10.0);
            }
        };
        let grip = |over: bool| {
            let c = if over { WHITE } else { GREY };
            for dy in [-4.5, 0.0, 4.5] {
                pen.line((x - 6.0, y + dy), (x + 6.0, y + dy), 1.6, c);
            }
        };
        // what it waits for says more than what it would do
        let lacks = lacks(row, set);
        // what it's called makes room for the arrow
        let undo = usual(row, a, &self.n).map(|(_, a)| a);
        let sign = |pen: &Pen| {
            if let Some(s) = sign_at(row) {
                let y = if matches!(row, Line::Show(..)) { y - 48.0 } else { y };
                pen.sign(s, true, thin(WHITE, 0.86), x, y);
            }
        };
        match row {
            Line::Head(words) => {
                let r = rect(a.left + 2.0, a.bottom - 32.0, a.right, a.bottom - 8.0);
                pen.text(words, &texts.group, WHITE, r);
            }
            Line::Crumb(s) => {
                let r = rect(a.left + 2.0, a.bottom - 32.0, a.right, a.bottom - 8.0);
                let words = s.path();
                let c = if self.over(Part::Go(s)) { pen.tint() } else { WHITE };
                pen.text(&words, &texts.group, c, r);
                let (x, y) = (r.left + pen.ink.wide(&words) * 1.09 + 12.0, a.bottom - 20.0);
                pen.line((x, y - 4.0), (x + 4.0, y), 1.6, c);
                pen.line((x + 4.0, y), (x, y + 4.0), 1.6, c);
            }
            Line::Go(..) | Line::App(_) => {
                let (to, (name, about)) = match row {
                    Line::Go(s, name, about) => (Part::Go(s), (name, about)),
                    Line::App(feed) => (Part::App(feed), row.says()),
                    _ => return,
                };
                let over = self.over(to);
                back(over);
                sign(pen);
                self.says(pen, a, left, a.right - 44.0, name, about);
                let (x, c) = (a.right - 24.0, if over { WHITE } else { GREY });
                pen.line((x - 2.5, y - 5.0), (x + 2.5, y), 1.8, c);
                pen.line((x + 2.5, y), (x - 2.5, y + 5.0), 1.8, c);
            }
            Line::Note(words) => {
                pen.text(words, &texts.artist, GREY, rect(a.left + 2.0, a.top, a.right, a.bottom))
            }
            Line::Toggle(t, name, about) => {
                back(self.over(Part::Toggle(t)));
                sign(pen);
                self.says(pen, a, left, a.right - 106.0, name, lacks.unwrap_or(about));
                let on = self.marks.switches[t.slot()].now();
                let r = rect(a.right - 106.0, y - 11.0, a.right - 68.0, y + 11.0);
                let (word, c) = if on > 0.5 { ("On", WHITE) } else { ("Off", GREY) };
                pen.text(word, &texts.value, c, r);
                pen.large_switch(on, a.right - 16.0, y);
            }
            Line::Pick(p, name, about) => {
                sign(pen);
                let v = value(a);
                let right = undo.map_or(v.left - 10.0, |a| a.left);
                let stars = match set.censor {
                    Censor::Off => "Everything as it’s sung".into(),
                    c => format!("“Bullshit” shows as “{}”", censored("Bullshit", c)),
                };
                let about = if p == Pick::Censor { &stars } else { about };
                let about = lacks.unwrap_or(about);
                self.says(pen, a, left, right, name, about);
                self.chosen(pen, f, p, v);
            }
            Line::Show(p, name, about) => {
                let top = Area { bottom: a.bottom - 96.0, ..a };
                let right = undo.map_or(a.right - 18.0, |a| a.left);
                sign(pen);
                self.says(pen, top, left, right, name, lacks.unwrap_or(about));
                let now = self.marks.picks[p as usize].now();
                for (i, a) in pictures(a, p.names().len()).into_iter().enumerate() {
                    let over = self.over(Part::Pick(p, i));
                    let near = 1.0 - (now - i as f32).abs().min(1.0);
                    pen.rounded([1.0, 1.0, 1.0, if over { 0.13 } else { 0.06 }], of(a), 11.0);
                    pen.line_box(of(a), 11.0, 1.0, thin(WHITE, 0.10));
                    pen.line_box(of(a), 11.0, 1.8, thin(pen.tint(), near));
                    self.picture(pen, set, p, i, (a.middle().0, a.top + 31.0));
                    let r = rect(a.left, a.bottom - 28.0, a.right, a.bottom - 5.0);
                    pen.text(p.names()[i], &texts.label, thin(WHITE, 0.75 + 0.25 * near), r);
                }
            }
            Line::Count(d, name, about) => {
                sign(pen);
                let [less, more] = steps(a);
                let right = undo.map_or(less.left - 10.0, |a| a.left);
                self.says(pen, a, left, right, name, lacks.unwrap_or(about));
                let all = rect(less.left, less.top, more.right, more.bottom);
                pen.rounded([1.0, 1.0, 1.0, 0.10], all, 10.0);
                pen.line_box(all, 10.0, 1.0, GROOVE);
                let r = rect(less.right, less.top, more.left, more.bottom);
                pen.text(&d.words(set), &texts.label, WHITE, r);
                // nothing happens at either end
                let ends = [d.of(set) <= 0.001, d.of(set) >= 0.999];
                for (up, at) in [(false, less), (true, more)] {
                    self.step(pen, Part::Step(d, up), at, up, ends[up as usize]);
                }
            }
            Line::Dial(d, name, about) => {
                sign(pen);
                let v = value(a);
                let track = Track { left: v.left - 70.0, right: v.right - 74.0, y: y - 7.0 };
                let right = undo.map_or(track.left - 10.0, |a| a.left);
                self.says(pen, a, left, right, name, lacks.unwrap_or(about));
                let r = rect(track.right + 8.0, y - 18.0, a.right - 16.0, y + 4.0);
                pen.text(&d.words(set), &texts.value, WHITE, r);
                let is = |t: Option<Touch>| matches!(t, Some(Touch::Dial(o, _)) if o == d);
                let over = is(self.held) || (self.held.is_none() && is(self.hover));
                let at = |part: f32| track.left + (track.right - track.left) * part;
                // a place rather than an amount fills nothing up
                let part = if d == Dial::Place { 0.0 } else { d.of(set) };
                pen.groove(track, part, pen.tint(), over);
                // where it was at first
                if undo.is_some() {
                    let (x, y) = (at(d.usual()), track.y);
                    pen.rounded(GREY, rect(x - 1.0, y + 7.0, x + 1.0, y + 12.0), 1.0);
                }
                let y = track.y;
                let (from, to) = d.ends(set);
                let below = rect(track.left, y + 9.0, track.right, y + 26.0);
                pen.text(from, &texts.end, QUIET, below);
                pen.text(to, &texts.end_right, QUIET, below);
                let (x, r) = (at(d.of(set)), if over { 9.5 } else { 8.5 });
                pen.pill(WHITE, rect(x - r, y - r, x + r, y + r));
                pen.pill(DARK, rect(x - 3.0, y - 3.0, x + 3.0, y + 3.0));
            }
            Line::Do(p) => {
                sign(pen);
                let (name, about, go) = self.does(f, p);
                if p == Part::Check {
                    // the island's own icon
                    let from = x - 15.0;
                    pen.rounded(CORAL, rect(from, y - 9.0, from + 30.0, y + 9.0), 9.0);
                    let hole = rect(from + 5.0, y - 4.5, from + 14.0, y + 4.5);
                    pen.rounded(WHITE, hole, 4.5);
                    for (at, high) in [(17.0, 4.5), (20.5, 9.5), (24.0, 6.0)] {
                        let x = from + at;
                        let bar = rect(x, y - high / 2.0, x + 2.0, y + high / 2.0);
                        pen.rounded(WHITE, bar, 1.0);
                    }
                }
                let b = button(a);
                self.says(pen, a, left, b.left - 10.0, &name, lacks.unwrap_or(about));
                let leaves = go == "Disconnect";
                let gone = self.sure == Some(p) && matches!(p, Part::Restore | Part::Fetch)
                    || go == "Replace"
                    || matches!(
                        p,
                        Part::Wipe | Part::Reset | Part::Unprofile | Part::Unwatch | Part::Unweek
                    );
                if gone || leaves {
                    return self.danger(pen, p, b, go);
                }
                self.button(pen, p, b, go, f.work(p), [GROOVE, pen.tint()]);
            }
            Line::Looks => {
                let half = (a.right - a.left - 12.0) / 2.0;
                let all = [
                    (Look::Edge, "Grows from the edge", Area { right: a.left + half, ..a }),
                    (Look::Floating, "Floats", Area { left: a.right - half, ..a }),
                ];
                for (i, (look, words, a)) in all.into_iter().enumerate() {
                    let over = self.over(Part::Look(look));
                    pen.rounded(if over { LIT } else { TILE }, of(a), 14.0);
                    let near = 1.0 - (self.marks.look.now() - i as f32).abs().min(1.0);
                    pen.line_box(of(a), 14.0, 1.6, thin(pen.tint(), near));
                    pen.small_screen(look, a.middle().0, a.top + 17.0);
                    let r = rect(a.left, a.bottom - 38.0, a.right, a.bottom - 12.0);
                    pen.text(words, &texts.label, WHITE, r);
                }
            }
            Line::Accents => {
                sign(pen);
                let about = Accent::NAMES[set.accent as usize];
                self.says(pen, a, left, dot(a, 0).left - 10.0, "Accent colour", about);
                let now = self.marks.picks[Pick::Accent as usize].now();
                for (i, accent) in Accent::ALL.iter().enumerate() {
                    let c = match *accent {
                        Accent::Windows => f.accents[0],
                        Accent::Song => f.accents[1],
                        own => own.own().unwrap_or(PEACH),
                    };
                    let (x, y) = dot(a, i).middle();
                    let round = |r: f32| rect(x - r, y - r, x + r, y + r);
                    let over = self.over(Part::Pick(Pick::Accent, i));
                    pen.pill(full(c), round(if over { 11.0 } else { 9.5 }));
                    let near = 1.0 - (now - i as f32).abs().min(1.0);
                    pen.line_box(round(14.0), 14.0, 1.6, thin(WHITE, near));
                    match accent {
                        Accent::Windows => {
                            for (i, j) in [(-1.0, -1.0), (0.0, -1.0), (-1.0, 0.0), (0.0, 0.0)] {
                                let (x, y) = (x + 0.5 + 4.5 * i, y + 0.5 + 4.5 * j);
                                pen.rounded(DARK, rect(x, y, x + 3.5, y + 3.5), 0.5);
                            }
                        }
                        Accent::Song => pen.sign(sign::MUSIC, true, DARK, x, y),
                        _ => {}
                    }
                }
            }
            Line::Timers | Line::Rounds => {
                for (i, a) in tiles(row, &self.n, a) {
                    pen.rounded(TILE, of(a), 14.0);
                    let m = set.timers.get(i).or(set.focus.get(i.wrapping_sub(ROUNDS)));
                    let m = m.map_or(0, |m| *m);
                    let words = match i {
                        ROUNDS => format!("{m} min of work"),
                        i if i > ROUNDS => format!("{m} min of a break"),
                        _ => format!("{m} min"),
                    };
                    let r = rect(a.left, a.top + 8.0, a.right, a.bottom - 46.0);
                    pen.text(&words, &texts.note, WHITE, r);
                    let (x, y) = (a.middle().0, a.bottom - 24.0);
                    for (part, left, up) in
                        [(Part::Less(i), x - 35.0, false), (Part::More(i), x + 3.0, true)]
                    {
                        let a = Area { left, top: y - 16.0, right: left + 32.0, bottom: y + 16.0 };
                        pen.rounded(GROOVE, of(a), 9.0);
                        self.step(pen, part, a, up, false);
                    }
                }
            }
            Line::Place(i) => {
                let Some(place) = set.places.get(i) else { return };
                back(self.over(Part::Place(i)) && *place != Place::Here);
                if self.n.places > 1 {
                    grip(self.over(Part::Grip(i)));
                } else {
                    pen.sign('\u{E819}', true, thin(WHITE, 0.86), x, y);
                }
                let c = if self.over(Part::Unplace(i)) { WHITE } else { GREY };
                pen.sign(sign::CROSS, false, c, a.right - 24.0, y);
                let right = a.right - 48.0;
                let names = self.lists.names.as_ref().filter(|(n, _)| *n == i);
                if let Some((_, name)) = names {
                    pen.line_box(of(a), 14.0, 1.4, pen.tint());
                    let r = rect(left, y - 12.0, right, y + 12.0);
                    pen.typed_line(name, &texts.small_title, r, 9.0);
                    return;
                }
                let (name, about) = match place {
                    Place::Here => {
                        let about = match f.here.as_deref() {
                            Some("") => "Windows doesn’t say where that is",
                            Some(town) => town,
                            None => "Moves along with your PC",
                        };
                        ("Where you are", about)
                    }
                    Place::Set { at, name } => (name.as_str(), land(*at)),
                };
                self.says(pen, a, left, right, name, about);
            }
            Line::Tile(i) => {
                let Some(tile) = set.cards.get(i) else { return };
                back(false);
                if self.n.tiles > 1 {
                    grip(self.over(Part::Grip(i)));
                    let c = if self.over(Part::Untile(i)) { WHITE } else { GREY };
                    pen.sign(sign::CROSS, false, c, a.right - 24.0, y);
                }
                let (w, may) = (width(a), may_turn(&set.cards, i));
                let over = may && self.over(Part::Wide(i));
                pen.rounded(if over { LIT } else { [1.0, 1.0, 1.0, 0.10] }, of(w), 9.0);
                pen.line_box(of(w), 9.0, 1.0, GROOVE);
                // what it looks like there
                let c = if !may { thin(GREY, 0.6) } else { WHITE };
                let r = rect(w.left + 12.0, y - 5.0, w.left + 34.0, y + 5.0);
                if tile.wide {
                    pen.rounded(c, r, 3.0);
                } else {
                    pen.rounded(c, rect(r.left, r.top, r.left + 10.0, r.bottom), 3.0);
                    pen.rounded(thin(c, 0.3), rect(r.left + 12.0, r.top, r.right, r.bottom), 3.0);
                }
                let words = rect(w.left + 42.0, w.top, w.right - 4.0, w.bottom);
                pen.text(if tile.wide { "Wide" } else { "Narrow" }, &texts.artist, c, words);
                self.says(
                    pen,
                    a,
                    left,
                    w.left - 10.0,
                    settings::Card::NAMES[tile.card as usize],
                    "",
                );
            }
            Line::Calendar(i) => {
                let Some((name, about, colour)) = f.calendars.get(i) else { return };
                let round = if self.over(Part::Shade(i)) { 9.0 } else { 7.0 };
                pen.dot(*colour, x, y, round);
                let c = if self.over(Part::Uncalendar(i)) { WHITE } else { GREY };
                pen.sign(sign::CROSS, false, c, a.right - 24.0, y);
                self.says(pen, a, left, a.right - 48.0, name, about);
            }
            Line::Output(i) => {
                let Some((kind, name, about, on)) = f.outputs.get(i) else { return };
                back(self.over(Part::Output(i)));
                let now = self.marks.outputs[i].now();
                let c = if *on { WHITE } else { GREY };
                pen.sign(plays(*kind), true, c, x, y);
                self.says(pen, a, left, a.right - 70.0, name, about);
                pen.large_switch(now, a.right - 16.0, y);
            }
            Line::Sender(i) => {
                let Some((name, app, on)) = f.senders.get(i) else { return };
                back(self.over(Part::Sender(i)));
                let _ = tile(pen, f, app, sign::APPS, a.left + 29.0, y, 32.0);
                let c = if *on { WHITE } else { GREY };
                let r = rect(a.left + 58.0, y - 12.0, a.right - 70.0, y + 11.0);
                pen.text(name, &texts.small_title, c, r);
                pen.large_switch(self.marks.senders[i].now(), a.right - 16.0, y);
            }
            Line::Snippet(i) => {
                let Some((name, text)) = f.snippets.get(i) else { return };
                sign(pen);
                let cross = if self.over(Part::Unsnip(i)) { WHITE } else { GREY };
                pen.sign(sign::CROSS, false, cross, a.right - 24.0, y);
                self.says(pen, a, left, a.right - 48.0, name, text);
            }
            Line::City(i) => {
                let Some(c) = set.clocks.get(i) else { return };
                sign(pen);
                let cross = if self.over(Part::Unclock(i)) { WHITE } else { GREY };
                pen.sign(sign::CROSS, false, cross, a.right - 24.0, y);
                let time = now::clock_there(&c.zone).unwrap_or_default();
                self.says(pen, a, left, a.right - 48.0, &c.name, &time);
            }
            Line::Find(_) => {
                back(self.over(Part::Find));
                sign(pen);
                let words = &self.lists.words;
                let r = rect(left, a.top, a.right - 40.0, a.bottom);
                if self.lists.finds {
                    pen.line_box(of(a), 14.0, 1.4, pen.tint());
                }
                if words.is_empty() {
                    let hint = rect(r.left + 5.0, r.top, r.right, r.bottom);
                    let words = match self.section {
                        Section::GitHub => "Add one: owner/name, or paste its link",
                        _ => "Type a town to add it",
                    };
                    pen.text(words, &texts.artist, GREY, hint);
                    if self.lists.finds {
                        pen.line((left, y - 9.0), (left, y + 9.0), 1.4, pen.tint());
                    }
                } else {
                    pen.typed_line(words, &texts.artist, r, 9.0);
                    pen.sign(sign::CROSS, false, GREY, a.right - 24.0, y);
                }
            }
            Line::Profile(i) => {
                let Some(p) = set.profiles.get(i) else { return };
                let over = self.over(Part::Profile(i));
                back(over);
                sign(pen);
                let (right, c) = (a.right - 44.0, if over { WHITE } else { GREY });
                let (x, up) = (a.right - 24.0, if self.n.profile == Some(i) { -2.5 } else { 2.5 });
                pen.line((x - 5.0, y - up), (x, y + up), 1.8, c);
                pen.line((x, y + up), (x + 5.0, y - up), 1.8, c);
                if let Some((_, name)) = self.lists.names.as_ref().filter(|(n, _)| *n == i) {
                    pen.line_box(of(a), 14.0, 1.4, pen.tint());
                    let r = rect(left, y - 12.0, right, y + 12.0);
                    pen.typed_line(name, &texts.small_title, r, 9.0);
                    return;
                }
                let right = if f.profile == Some(i) {
                    let wide = pen.ink.measure_label("In use") + 24.0;
                    let r = rect(right - wide, y - 12.0, right, y + 12.0);
                    pen.rounded(thin(pen.tint(), 0.22), r, 12.0);
                    pen.text("In use", &texts.label, pen.tint(), r);
                    r.left - 10.0
                } else {
                    right
                };
                self.says(pen, a, left, right, &p.name, &p.about());
            }
            Line::Watch(i) => {
                let (Some(w), Some(known)) = (set.watches.get(i), f.hub.watched.get(i)) else {
                    return;
                };
                let over = self.over(Part::Watch(i));
                back(over);
                let c = if over { WHITE } else { GREY };
                let (end, up) = (a.right - 24.0, if self.n.watch == Some(i) { -2.5 } else { 2.5 });
                pen.line((end - 5.0, y - up), (end, y + up), 1.8, c);
                pen.line((end, y + up), (end + 5.0, y - up), 1.8, c);
                let icon = rect(x - 15.0, y - 15.0, x + 15.0, y + 15.0);
                let short = w.name.rsplit('/').next().unwrap_or(&w.name);
                pen.likeness(known.icon.as_ref(), short, icon, 8.0);
                self.says(pen, a, left, a.right - 44.0, &w.name, &known.about);
            }
            Line::Branch(i) => {
                let Some(open) = self.n.watch else { return };
                let name = f.hub.watched.get(open).and_then(|w| w.branches.get(i));
                let (Some(w), Some(name)) = (set.watches.get(open), name) else { return };
                let over = self.over(Part::Branch(i));
                back(over);
                let on = w.hears(name);
                let c = if on || over { WHITE } else { GREY };
                let r = rect(left + 24.0, a.top, a.right - 60.0, a.bottom);
                pen.text(name, &texts.artist, c, r);
                let (x, r) = (left + 8.0, 8.0);
                let ring = rect(x - r, y - r, x + r, y + r);
                if on {
                    pen.pill(pen.tint(), ring);
                    pen.line((x - 3.6, y + 0.2), (x - 0.9, y + 2.9), 1.8, DARK);
                    pen.line((x - 0.9, y + 2.9), (x + 3.8, y - 2.8), 1.8, DARK);
                } else {
                    pen.line_box(ring, r, 1.5, c);
                }
            }
            Line::Over(i) | Line::Runs(i) | Line::With(i) | Line::RunsFor(i) => {
                let on = matches!(row, Line::Over(_) | Line::With(_));
                let all = if on { &f.over } else { &f.running };
                let Some((file, name)) = all.get(i) else { return };
                // those of a profile stand a little further in
                let own = matches!(row, Line::With(_) | Line::RunsFor(_));
                let a = Area { left: a.left + if own { 16.0 } else { 0.0 }, ..a };
                let over = self.over(match row {
                    Line::Over(_) => Part::Leaves(i),
                    Line::Runs(_) => Part::Stays(i),
                    Line::With(_) => Part::Without(i),
                    _ => Part::With(i),
                });
                let c = thin(WHITE, if own && !on && !over { 0.62 } else { 1.0 });
                back(over && !on);
                // without a picture there's still a sign
                let _ = tile(pen, f, file, sign::APPS, a.left + 29.0, y, 32.0);
                let left = a.left + 58.0;
                let r = rect(left, y - 12.0, a.right - 230.0, y + 11.0);
                pen.text(name, &texts.small_title, c, r);
                let short = file.rsplit('\\').next().unwrap_or(file);
                let r = rect(a.right - 230.0, y - 12.0, a.right - 46.0, y + 11.0);
                pen.text(short, &texts.time_right, GREY, r);
                let x = a.right - 24.0;
                if on {
                    pen.sign(sign::CROSS, false, if over { WHITE } else { GREY }, x, y);
                } else {
                    let c = if over { pen.tint() } else { GREY };
                    pen.line((x - 5.0, y), (x + 5.0, y), 1.7, c);
                    pen.line((x, y - 5.0), (x, y + 5.0), 1.7, c);
                }
            }
            Line::Found(_, i) => {
                let over = self.over(Part::Found(i));
                let (x, c) = (a.right - 24.0, if over { pen.tint() } else { GREY });
                if self.section == Section::GitHub {
                    let all = self.lists.repositories(f);
                    let Some(name) = all.get(i) else { return };
                    back(over);
                    let r = rect(left, a.top, a.right - 46.0, a.bottom);
                    pen.text(name, &texts.small_title, WHITE, r);
                    pen.line((x - 5.0, y), (x + 5.0, y), 1.7, c);
                    pen.line((x, y - 5.0), (x, y + 5.0), 1.7, c);
                    return;
                }
                let Some((name, land, ..)) = self.lists.found.get(i) else { return };
                back(over);
                let r = rect(left, a.top, a.right - 230.0, a.bottom);
                pen.text(name, &texts.small_title, WHITE, r);
                let r = rect(a.right - 230.0, a.top, a.right - 46.0, a.bottom);
                pen.text(land, &texts.time_right, GREY, r);
                pen.line((x - 5.0, y), (x + 5.0, y), 1.7, c);
                pen.line((x, y - 5.0), (x, y + 5.0), 1.7, c);
            }
            Line::Known => {
                back(false);
                for (i, (key, words)) in [
                    ("Tab", "The next page, with Shift the one before"),
                    ("Arrows", "From button to button, and along a bar"),
                    ("Enter", "Press the button"),
                    ("Space", "Play or pause, or preview a file"),
                    ("Esc", "Close it, and go on where you were"),
                ]
                .into_iter()
                .enumerate()
                {
                    let y = a.top + 10.0 + 35.0 * i as f32;
                    let cap = rect(a.left + 14.0, y + 3.0, a.left + 86.0, y + 31.0);
                    pen.rounded(GROOVE, cap, 8.0);
                    pen.text(key, &texts.label, WHITE, cap);
                    let r = rect(a.left + 102.0, y + 3.0, a.right - 10.0, y + 31.0);
                    pen.text(words, &texts.artist, WHITE, r);
                }
            }
        }
    }

    /// A button for what can't be undone. It's red, whatever the accent colour is.
    fn danger(&self, pen: &Pen, p: Part, a: Area, words: &str) {
        let sure = self.sure == Some(p);
        let now = if sure { ALARM } else { DANGER };
        self.button(pen, p, a, words, Work::Rests, [now, ALARM]);
        if sure {
            pen.line_box(of(a), 11.0, 1.6, WHITE);
        }
    }

    /// A button with words on it, in one colour at rest and another below the pointer. A
    /// ring turns as long as it takes, and then there's how it went.
    fn button(&self, pen: &Pen, p: Part, a: Area, words: &str, work: Work, colours: [Paint; 2]) {
        let label = &pen.ink.texts.label;
        let feel = self.feels.iter().find(|f| f.part == p);
        let (warm, push) = feel.map_or((0.0, 0.0), |f| (f.warm.now(), f.push.now()));
        let ended = self.ended.filter(|(e, ..)| *e == p).map(|(_, well, age)| (well, age));
        let give = 1.6 * push;
        let (mut x, y) = a.middle();
        if let Some((false, age)) = ended.filter(|_| self.motion) {
            // it shakes its head
            x += (age * 42.0).sin() * 5.0 * (1.0 - age / 0.45).max(0.0);
        }
        let (wide, high) = ((a.right - a.left) / 2.0 - give, (a.bottom - a.top) / 2.0 - give);
        let r = rect(x - wide, y - high, x + wide, y + high);
        let words_on = if colours[1] == ALARM { WHITE } else { mix(WHITE, DARK, warm) };
        // how much of how it went is there
        let (well, shown, drawn) = ended.map_or((true, 0.0, 0.0), |(well, age)| {
            let left = ((ENDED - age) / 0.3).clamp(0.0, 1.0);
            let drawn = if self.motion { ease(DECEL, age / 0.4) } else { 1.0 };
            (well, (drawn * 1.6).min(left), drawn)
        });
        let back = mix(colours[0], colours[1], warm);
        pen.rounded(mix(back, if well { FINE } else { DANGER }, shown), r, 10.0);
        if shown > 0.0 {
            let c = thin(WHITE, shown);
            let stroke = |from: (f32, f32), to: (f32, f32), part: f32| {
                let part = part.clamp(0.0, 1.0);
                let end = (from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part);
                if part > 0.0 {
                    pen.line((x + from.0, y + from.1), (x + end.0, y + end.1), 2.2, c);
                }
            };
            let (first, second) = (drawn * 3.0, drawn * 1.5 - 0.5);
            if well {
                stroke((-7.0, 0.5), (-2.0, 5.5), first);
                stroke((-2.0, 5.5), (7.5, -5.0), second);
            } else {
                stroke((-5.5, -5.5), (5.5, 5.5), first);
                stroke((5.5, -5.5), (-5.5, 5.5), second);
            }
        }
        let c = thin(words_on, 1.0 - shown);
        match work {
            Work::Rests => pen.text(words, label, c, r),
            // what's here so far fills it
            Work::Gets(part) => {
                let edge = r.left + (r.right - r.left) * part as f32 / 100.0;
                if edge - r.left > 1.0 {
                    let full = rect(r.left, r.top, edge.max(r.left + 20.0), r.bottom);
                    pen.rounded(thin(pen.tint(), 0.42), full, 10.0);
                }
                pen.text(&format!("{part}%"), label, WHITE, r);
            }
            Work::Goes => {
                // without a way back there's nothing else to say
                let alone = p == Part::Check;
                let at = if alone { x } else { r.left + 15.0 };
                let far = 6.5;
                pen.line_box(rect(at - far, y - far, at + far, y + far), far, 1.8, thin(c, 0.22));
                let from = self.time as f32 * 5.4;
                let dot = |i: usize| {
                    let (sin, cos) = (from + i as f32 * 0.2).sin_cos();
                    (at + sin * far, y - cos * far)
                };
                (0..8).for_each(|i| pen.line(dot(i), dot(i + 1), 1.8, c));
                if !alone {
                    pen.text(words, label, c, rect(r.left + 24.0, r.top, r.right, r.bottom));
                }
            }
        }
    }

    /// What one of a few looks like, around a point.
    fn picture(&self, pen: &Pen, set: &Settings, p: Pick, i: usize, (x, y): (f32, f32)) {
        let tint = pen.tint();
        match (p, i) {
            (Pick::Pair, i) => {
                let (dark, half) = ([0.0, 0.0, 0.0, 0.5], 66.0);
                pen.rounded(dark, rect(x - half, y - 21.0, x + half, y + 21.0), 7.0);
                let (top, bottom) = (y - 9.0, y + 9.0);
                if i == 0 {
                    pen.pill(WHITE, rect(x - 42.0, top, x + 14.0, bottom));
                    pen.pill(tint, rect(x + 22.0, top, x + 48.0, bottom));
                } else {
                    // one shape, with the colours of both
                    pen.pill(tint, rect(x + 4.0, top, x + 42.0, bottom));
                    pen.pill(WHITE, rect(x - 42.0, top, x + 20.0, bottom));
                    for i in 0..12 {
                        let left = x + 2.0 + 1.5 * i as f32;
                        let c = thin(tint, (i + 1) as f32 / 12.0);
                        pen.rounded(c, rect(left, top, left + 1.5, bottom), 0.0);
                    }
                    pen.rounded(tint, rect(x + 19.5, top, x + 30.0, bottom), 0.0);
                }
            }
            (Pick::Cover, i) => {
                let r = rect(x - 18.0, y - 18.0, x + 18.0, y + 18.0);
                match i {
                    0 => pen.rounded(tint, r, 8.0),
                    1 => pen.pill(tint, r),
                    _ => {
                        pen.pill([0.0, 0.0, 0.0, 0.75], r);
                        for by in [15.0, 12.0] {
                            let ring = rect(x - by, y - by, x + by, y + by);
                            pen.line_box(ring, by, 0.8, thin(WHITE, 0.3));
                        }
                        pen.pill(tint, rect(x - 8.0, y - 8.0, x + 8.0, y + 8.0));
                        pen.pill(DARK, rect(x - 2.0, y - 2.0, x + 2.0, y + 2.0));
                        return;
                    }
                }
                pen.sign(sign::MUSIC, false, DARK, x, y);
            }
            (_, i) => {
                let bars = island::setup::settings::Bars { drawn: Drawn::ALL[i], ..set.bars };
                let r = rect(x - 38.0, y - 17.0, x + 38.0, y + 17.0);
                let row = [0.35, 0.7, 0.5, 1.0, 0.6, 0.85, 0.4, 0.65, 0.3];
                // a picture that's missing is no reason to stop
                let _ = pen.bars(&row, r, bars, tint);
            }
        }
    }

    /// One of the two buttons beside a number.
    fn step(&self, pen: &Pen, part: Part, a: Area, up: bool, ends: bool) {
        let over = self.over(part) && !ends;
        if over {
            pen.rounded(pen.tint(), of(a), 10.0);
        }
        let c = match (over, ends) {
            (true, _) => DARK,
            (_, true) => FAINT,
            _ => WHITE,
        };
        let (x, y) = a.middle();
        pen.line((x - 4.5, y), (x + 4.5, y), 1.7, c);
        if up {
            pen.line((x, y - 4.5), (x, y + 4.5), 1.7, c);
        }
    }

    /// What a button at the end of a row is for, and what it says.
    fn does<'b>(&self, f: &'b Facts, p: Part) -> (String, &'b str, &'static str) {
        let set = &f.settings;
        let asks = Toggle::Along.of(set) || Toggle::Within.of(set);
        let site = |who: Lines, own: &'static str| match set.lines {
            _ if !asks => "Nothing is asked while they’re off",
            l if l == Lines::Both || l == who => own,
            _ => "Isn’t asked",
        };
        let why = f.backup.why.filter(|(of, _)| *of == p).map(|(_, why)| why);
        let (name, about, go) = match p {
            Part::GitHub => match f.hub.link {
                next::Link::On => {
                    let me = &f.hub.me;
                    let name =
                        if me.is_empty() { "GitHub".into() } else { format!("GitHub, {me}") };
                    return (name, "Connected. It looks once a minute", "Disconnect");
                }
                next::Link::Waits if f.hub.code.is_empty() => {
                    ("GitHub", "Asking GitHub …", "Cancel")
                }
                next::Link::Waits => {
                    let name = format!("Your code is {}", f.hub.code);
                    return (name, "It’s copied. Paste it on the page in your browser", "Cancel");
                }
                next::Link::No(why) => ("GitHub", why, "Connect"),
                next::Link::Off => ("GitHub", "You sign in on its own page", "Connect"),
            },
            Part::Gh => {
                ("Use GitHub’s command line", "If you’re signed in with gh on this PC", "Use it")
            }
            Part::Repos => (
                "Choose what it may see",
                "Private repositories show once you’ve picked them on GitHub",
                "Choose",
            ),
            Part::Again => (
                "Sign in again",
                "If it’s another account now, or something is missing",
                "Reauthorize",
            ),
            Part::Unwatch => (
                "Take it off the island",
                "Nothing changes on GitHub",
                if self.sure == Some(p) { "Sure?" } else { "Remove" },
            ),
            Part::Check => {
                return (format!("Island {}", update::name()), &f.update.0, f.update.1);
            }
            Part::News => ("What’s new", "Opens the page of this version", "Show"),
            Part::Licences => ("Licences", "It’s open source under the MIT licence", "Open"),
            Part::Written => (
                "Open the log",
                "What went wrong, and more if it’s detailed. Send it along if you tell us",
                "Open",
            ),
            Part::Report => (
                "Something’s wrong?",
                "Opens a page on GitHub, where you say what happened",
                "Tell us",
            ),
            Part::Site(0) => {
                let own = "Gets the title, who sings it and its length. Has the most songs";
                ("lrclib.net", site(Lines::Lrclib, own), "Visit")
            }
            Part::Site(_) => {
                let own = "Gets the same. Knows when each word is sung more often";
                ("Lastwave Lyrics", site(Lines::Lastwave, own), "Visit")
            }
            Part::Origin(s) => (s.name(), s.about(), "Visit"),
            Part::Here => ("Where you are", "Moves along with your PC", "Add"),
            Part::Location => {
                let no = f.here.as_deref() == Some("");
                let about = if no {
                    "It’s off for desktop apps, or Windows can’t tell"
                } else {
                    "Windows decides who may know it"
                };
                ("Location in Windows", about, "Open")
            }
            Part::Banners => {
                let about = if f.refused {
                    "Windows doesn’t let the island see them. Allow it there"
                } else {
                    "It shows its own as well. You can turn its banners off there"
                };
                ("Notifications in Windows", about, "Open")
            }
            Part::Spotify => match f.spotify {
                next::Link::On if f.likes == Some(true) => {
                    ("Spotify", "Connected. It tells what’s next, and likes songs", "Disconnect")
                }
                next::Link::On if f.likes.is_some() && f.settings.extras.has(Extra::Like) => {
                    ("Spotify", "Connect it again to like songs too", "Connect")
                }
                next::Link::On => ("Spotify", "Connected. It tells what’s next", "Disconnect"),
                next::Link::Waits => ("Spotify", "Say yes in your browser", "Cancel"),
                next::Link::No(why) => ("Spotify", why, "Connect"),
                next::Link::Off => ("Spotify", "Knows your queue, once you connect it", "Connect"),
            },
            Part::Google => match f.google {
                next::Link::On => {
                    ("Google Calendar", "Connected. You can change your events here", "Disconnect")
                }
                next::Link::Waits => ("Google Calendar", "Say yes in your browser", "Cancel"),
                next::Link::No(why) => ("Google Calendar", why, "Connect"),
                next::Link::Off => ("Google Calendar", "See and change your events", "Connect"),
            },
            Part::Feed(feed) => {
                let (link, at) = &f.feeds[feed as usize];
                let (about, go) = match (link, feed) {
                    (next::Link::On, Feed::Obs) => {
                        ("Connected. It shows while you record or stream", "Disconnect")
                    }
                    (next::Link::On, _) => ("Connected", "Disconnect"),
                    (next::Link::Waits, Feed::Home | Feed::Microsoft | Feed::Twitch) => {
                        ("Say yes in your browser", "Cancel")
                    }
                    (next::Link::Waits, _) => ("Trying to reach it …", "Cancel"),
                    (next::Link::No(why), _) => (*why, "Connect"),
                    (_, Feed::Obs) => ("It finds the one on this PC by itself", "Connect"),
                    (_, Feed::Ntfy) => ("Copy the address of a topic first, then", "Connect"),
                    (_, Feed::Home | Feed::Microsoft | Feed::Twitch) => {
                        ("You sign in in your browser", "Connect")
                    }
                    (_, Feed::GitLab) => ("With a token that may only read", "Connect"),
                };
                let on = *link == next::Link::On && !at.is_empty();
                let name = match feed {
                    Feed::Microsoft => "Outlook and To Do".to_owned(),
                    _ if on => format!("{}, {at}", feed.name()),
                    _ => feed.name().into(),
                };
                return (name, about, go);
            }
            Part::Steps(Feed::Ntfy) => {
                ("New to ntfy?", "How to choose a topic and send a first message", "Show me")
            }
            Part::Steps(_) => (
                "New to Home Assistant?",
                "What to install, and how to get it on the island",
                "Show me",
            ),
            Part::Dashboard => (
                "An app of your own there",
                "If Spotify doesn’t let you in. Copy its Client ID, then connect",
                "Open",
            ),
            Part::Address => ("Its redirect address", island::music::next::BACK, "Copy"),
            Part::Forecasts => {
                ("Open-Meteo", "The forecasts. Gets these places and nothing about you", "Visit")
            }
            Part::Towns => ("GeoNames", "The names of towns, in a list on your PC", "Visit"),
            Part::Browse => ("Another app", "Pick the file of its program", "Browse"),
            Part::BrowseFor => {
                ("An app that isn’t running", "Pick the file of its program", "Browse")
            }
            Part::Rename => ("Name", "What this profile is called", "Rename"),
            Part::Unprofile => (
                "Delete this profile",
                "Your usual look and hiding stay as they are",
                if self.sure == Some(p) { "Sure?" } else { "Delete" },
            ),
            Part::NewProfile => ("New profile", "Another look for some of your apps", "Add"),
            Part::CopyLook => ("Send your look as a code", "Paste it into any chat", "Copy"),
            Part::PasteLook => ("Use a look from a code", "Copy the code first, then", "Paste"),
            Part::SaveLook => ("Save your look as a file", "To keep it, or to send it", "Save"),
            Part::OpenLook => {
                ("Use a look from a file", "The one you saved, or a friend’s", "Open")
            }
            Part::Calendar => ("Add a calendar", "Copy its link first, then", "Paste"),
            Part::Colour => ("Pick a colour", "From anywhere on the screen, and copy it", "Pick"),
            Part::Text => (
                "Copy text from the screen",
                "Drag a box around it, even in a picture. It’s read on your PC",
                "Drag a box",
            ),
            Part::Week => ("Your week", "The songs and artists you listened to most", "Show"),
            Part::Unweek => {
                ("Delete what was counted", "The list of the week and the wraps", "Delete")
            }
            Part::Wrap => ("Your wrap", "The last week and month, in colour", "Show"),
            Part::Hear => ("Hear it", "What a timer sounds like, for a few seconds", "Play"),
            Part::Guide => ("Show me around", "The introduction from the first start", "Show"),
            Part::File => {
                ("Settings file", "Everything here as text, except what’s personal", "Open")
            }
            Part::Backup => {
                let about = match &f.backup {
                    b if b.goes == Some(p) => "Packing it all up …",
                    b if b.copied || b.passkey => "Settings, notes, history and more, encrypted",
                    _ => "Settings, notes, history and more. Copy your key as well",
                };
                ("Save a backup", why.unwrap_or(about), "Save")
            }
            Part::RecoveryKey => {
                ("Recovery key", "Opens every backup. Keep it in your password manager", "Copy")
            }
            Part::Passkey => {
                let (about, go) = match &f.backup {
                    b if b.goes == Some(p) => {
                        ("Follow Windows. It asks twice, to try it out", "Add")
                    }
                    b if b.passkey => ("It’s on your phone or security key", "Remove"),
                    _ => ("From your phone or a security key, next to the key above", "Add"),
                };
                ("Open backups with a passkey", why.unwrap_or(about), go)
            }
            Part::Restore => {
                let (about, go) = match &f.backup {
                    _ if self.sure == Some(p) => ("It replaces what’s here now", "Sure?"),
                    b if b.goes == Some(p) => ("Opening it …", "Open"),
                    _ => ("Copy its recovery key first, or use your passkey", "Open"),
                };
                ("Restore a backup", why.unwrap_or(about), go)
            }
            Part::Cloud => {
                let about = match &f.backup {
                    b if b.goes == Some(p) => "Saving …",
                    b if !b.copied && !b.passkey => "Copy your key as well, or nobody can open it",
                    BackupFacts { cloud: Some(when), .. } => when,
                    _ => "So it’s safe if something happens to this PC",
                };
                let go = if f.backup.taken { "Replace" } else { "Save" };
                ("Save to the cloud", why.unwrap_or(about), go)
            }
            Part::Fetch => {
                let (about, go) = match &f.backup {
                    _ if self.sure == Some(p) => ("It replaces what’s here now", "Sure?"),
                    b if b.goes == Some(p) => ("Looking for it …", "Restore"),
                    _ => ("Copy your recovery key first, or use your passkey", "Restore"),
                };
                ("Restore from the cloud", why.unwrap_or(about), go)
            }
            Part::Wipe => {
                let about = "What’s on your PCs stays. It no longer saves every day";
                let go = if self.sure == Some(p) { "Sure?" } else { "Delete" };
                ("Delete from the cloud", why.unwrap_or(about), go)
            }
            _ => (
                "Reset all settings",
                "Everything back to how it came. The shelf and the history stay",
                if self.sure == Some(Part::Reset) { "Sure?" } else { "Reset all" },
            ),
        };
        (name.into(), about, go)
    }

    /// What's sung right now, or a few words that light up the same way.
    fn sung(&self, f: &Facts) -> Voices {
        if let Some(v) = &f.voices {
            return v.clone();
        }
        let h = Heard::new(&Lyrics::sample(), &f.settings);
        // nothing moves without motion, but one is lit
        let time = if self.time > 0.0 { self.time % 12.0 } else { 4.0 };
        Voices::at(&h, time, &f.settings, self.time > 0.0)
    }

    /// What the three places of the small island look like to click.
    fn spots(&self, pen: &Pen) {
        for (i, (p, a)) in spots(&self.n).into_iter().enumerate() {
            let part = Part::Open(p);
            let feel = self.feels.iter().find(|f| f.part == part);
            let (warm, push) = feel.map_or((0.0, 0.0), |f| (f.warm.now(), f.push.now()));
            let chosen = self.n.open == Some(p) || self.focus == Some(Touch::Part(part));
            let warm = if chosen { 1.0 } else { warm };
            let r = rect(a.left + push, a.top + push, a.right - push, a.bottom - push);
            let round = 10.0 * island(&self.n).1;
            pen.rounded(thin(WHITE, 0.04 + 0.1 * warm), r, round);
            let line = if chosen { pen.tint() } else { thin(WHITE, 0.14 + 0.2 * warm) };
            pen.line_box(r, round, if chosen { 1.6 } else { 1.0 }, line);
            if self.n.small.things[i] == Thing::Nothing {
                let ((x, y), c) = (a.middle(), thin(WHITE, 0.6 + 0.4 * warm));
                pen.line((x - 7.0, y), (x + 7.0, y), 1.8, c);
                pen.line((x, y - 7.0), (x, y + 7.0), 1.8, c);
            }
        }
    }

    /// Which place the pointer or the Tab key is at, and what's there.
    fn chosen_spot(&self, pen: &Pen, f: &Facts, r: Common::D2D_RECT_F) {
        let is = |p: Pick| {
            let part = Part::Open(p);
            self.n.open == Some(p) || self.over(part) || self.focus == Some(Touch::Part(part))
        };
        let texts = &pen.ink.texts;
        // what's folded out stays what it's about
        let at = self
            .n
            .open
            .or([Pick::First, Pick::Middlemost, Pick::Last].into_iter().find(|p| is(*p)));
        match at.and_then(|p| Some((name_of(None, Some(Part::Pick(p, 0)))?, f.names(p), f.now(p))))
        {
            Some((name, names, now)) => {
                let now = names.get(now).map_or("", |n| n);
                pen.text(&format!("{} · {}", name, now), &texts.label, WHITE, r);
            }
            None => pen.text("Click a part of it to choose what’s there", &texts.label, GREY, r),
        }
    }

    /// The small island around a point of a page, so much larger than it is.
    #[allow(clippy::too_many_arguments)]
    fn small(
        &self,
        ink: &mut Ink,
        t: &ID2D1RenderTarget,
        world: Matrix3x2,
        f: &Facts,
        (x, y): (f32, f32),
        small: Small,
        by: f32,
    ) -> Result<()> {
        let set = &f.settings;
        let playing = Some(f.playing.clone().unwrap_or_else(|| sample(f.palette, set)));
        let (extras, bars, words) = (set.extras, set.bars, self.sung(f));
        let scene = Scene { playing, small, words, extras, bars, ..Scene::empty(NO_POSE) };
        // it's black on black without an outline
        let mut pen = Pen::new(ink, t, world, 9.0)?;
        let (half, high) = (small.wide * by / 2.0, 20.0 * by);
        pen.rounded(TILE, rect(x - half, y - high, x + half, y + high), 17.0 * by);
        if small.holes {
            self.spots(&pen);
        }
        pen.settle();
        let at = then(stretch(by, x - half, y - high), world);
        ink.preview_small(t, at, &scene)
    }

    /// Around what the Tab key is at.
    fn ring(&self, t: Touch, list: &[(Part, Area)]) -> Option<Area> {
        match t {
            Touch::Part(p) => list.iter().find(|(o, _)| *o == p).map(|(_, a)| *a),
            Touch::Dial(d, _) => {
                let all = dials(self.section, &Counts { open: None, ..self.n });
                let (_, t) = all.into_iter().find(|(o, _)| *o == d)?;
                let (top, bottom) = (t.y - 9.0, t.y + 9.0);
                Some(Area { left: t.left - 6.0, top, right: t.right + 6.0, bottom })
            }
        }
    }

    /// What to look for, on a page that does.
    fn search(&self, pen: &Pen, a: Option<Area>, hint: &str) {
        let Some(a) = a else { return };
        let (texts, words) = (&pen.ink.texts, &self.lists.words);
        pen.rounded(if self.over(Part::Search) { GROOVE } else { TILE }, of(a), 13.0);
        pen.sign(sign::SEARCH, false, GREY, a.left + 21.0, a.middle().1);
        let left = a.left + 40.0;
        let r = rect(left, a.top, a.right - 34.0, a.bottom);
        if words.is_empty() {
            pen.text(hint, &texts.artist, GREY, r);
            if self.section == Section::Find {
                let x = left - 3.0;
                pen.line((x, a.top + 10.0), (x, a.bottom - 10.0), 1.4, pen.tint());
            }
        } else {
            pen.typed_line(words, &texts.artist, r, (a.bottom - a.top) / 2.0 - 10.0);
            pen.sign(sign::CROSS, false, GREY, a.right - 19.0, a.middle().1);
        }
    }

    /// All apps, the ones that were there first.
    fn directory(&self, pen: &mut Pen, f: &Facts, list: &[(Part, Area)]) -> Result<()> {
        let n = &self.n;
        let place = |p: Part| list.iter().find(|(o, _)| *o == p).map(|(_, a)| *a);
        let texts = &pen.ink.texts;
        self.search(pen, place(Part::Search), "Search apps");
        let choose = |pen: &Pen, all: &[Part], names: &[&str], at: f32| {
            let cells: Vec<_> = all.iter().filter_map(|p| place(*p)).collect();
            pen.choices(&cells, names, at, |i| self.over(all[i]));
        };
        self.chosen(pen, f, Pick::Who, who(n.room));
        let names = ["All", "Connections", "Music", "Video", "Browsers", "Tools"];
        choose(pen, &KINDS.map(Part::Kind), &names, self.marks.kind.now());
        let (left, right) = n.room.page(Section::Apps);
        let what = match f.settings.apps.who {
            Who::All => "Everyone may, except those you take off",
            Who::NoBrowsers => "Browsers only if you add them",
            Who::Picked => "Only those you add",
        };
        if right - left > 780.0 {
            pen.text(what, &texts.time_right, GREY, rect(left + 540.0, 112.0, right, 144.0));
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
        for (group, words) in GROUPS.into_iter().enumerate() {
            if let Some(y) = heading(n, group) {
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
            let (mx, my) = b.middle();
            tile(pen, f, &c.logo, sign_of(c.kind), a.left + 36.0, my, 44.0)?;
            let ally = c.ally().is_some();
            let end = if ally { a.right - 14.0 } else { b.left - 10.0 };
            // one line of words sits a little lower than two
            let short = pen.ink.measure_small(&c.about) * 1.05 < end - x;
            let y = a.top + if short { 8.0 } else { 0.0 };
            pen.text(&c.about, &texts.about, GREY, rect(x, y + 31.0, end, y + 66.0));
            let name = |right: f32| rect(x, y + 10.0, right, y + 30.0);
            if ally {
                // a word says more than a tick, as there's also the switch on its page
                let (words, c_of) = match (c.on, c.joined) {
                    (false, _) => ("Off", GREY),
                    (_, true) => ("Connected", pen.tint()),
                    _ => ("Connect", WHITE),
                };
                let wide = pen.ink.measure_small(words) * 1.05 + 20.0;
                let r = rect(end - wide, y + 9.0, end, y + 31.0);
                match words {
                    "Connected" => pen.rounded(thin(pen.tint(), 0.16), r, 8.0),
                    _ => pen.line_box(r, 8.0, 1.0, if over { QUIET } else { GROOVE }),
                }
                pen.text(words, &texts.label, c_of, r);
                pen.text(&c.name, &texts.small_title, WHITE, name(r.left - 8.0));
                continue;
            }
            pen.text(&c.name, &texts.small_title, WHITE, name(end));
            let over = self.over(Part::Add(i));
            if c.on {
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
                "Which apps used the island",
                "The history lists every time",
                "History",
            ),
            (
                Part::Files,
                sign::FOLDER,
                "Everything it saves",
                "In one folder, what’s personal encrypted",
                "Open",
            ),
            (
                Part::Delete,
                sign::BIN,
                "Delete everything it saved",
                "Settings, history, connections and the shelf’s list. Your files stay",
                if self.sure == Some(Part::Delete) { "Sure?" } else { "Delete all" },
            ),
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
            if part == Part::Delete {
                self.danger(pen, part, *a, go);
                continue;
            }
            self.button(pen, part, *a, go, Work::Rests, [GROOVE, pen.tint()]);
        }
        pen.clip(rect(0.0, WORDS - 4.0, self.n.room.wide, self.n.room.high));
        let top = WORDS - self.n.scroll;
        let mut all = Vec::new();
        policy(pen.ink, self.n.room, |line, y, end| all.push((line, y, end)));
        for (line, y, end_at) in all {
            // a little more, or the last line may count as one too many
            let (y, foot) = (top + y, top + end_at + 1.0);
            if y > self.n.room.high || foot < WORDS - 4.0 {
                continue;
            }
            match line {
                Policy::Words(words) => {
                    pen.text(words, &texts.about, WHITE, rect(start + 2.0, y, end - 8.0, foot));
                }
                Policy::Heading(words) => {
                    pen.text(words, &texts.title, WHITE, rect(start + 2.0, y, end, foot));
                }
                Policy::Item(item) => {
                    let (x, side) = (start + 18.0, 17.0);
                    let tile = rect(x - side, y + 1.0, x + side, y + 1.0 + 2.0 * side);
                    pen.rounded(TILE, tile, 10.0);
                    pen.sign(sign_about(item.sign), false, pen.tint(), x, y + 1.0 + side);
                    let left = start + ASIDE;
                    let r = rect(left, y, end - 8.0, y + 20.0);
                    pen.text(item.title, &texts.small_title, WHITE, r);
                    let r = rect(left, y + 20.0, end - 8.0, foot);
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

    /// Which app it is, and whether it may be there.
    fn top_of_app(&self, pen: &mut Pen, f: &Facts, list: &[(Part, Area)]) -> Result<()> {
        let Some(c) = self.lists.app(self.section, f) else { return Ok(()) };
        let place = |p: Part| list.iter().find(|(o, _)| *o == p).map(|(_, a)| *a);
        let texts = &pen.ink.texts;
        self.head(pen, place(Part::Back));
        let (left, right) = self.n.room.page(self.section);
        pen.text(&c.name, &texts.heading, WHITE, rect(left + 72.0, 66.0, right, 98.0));
        pen.text(&c.about, &texts.artist, GREY, rect(left + 72.0, 98.0, right, 120.0));
        tile(pen, f, &c.logo, sign_of(c.kind), left + 28.0, 93.0, 56.0)?;
        self.allowed(pen, f, list);
        Ok(())
    }

    /// The switch for whether an app may be there.
    fn allowed(&self, pen: &Pen, f: &Facts, list: &[(Part, Area)]) {
        let Some(c) = self.lists.app(self.section, f) else { return };
        let texts = &pen.ink.texts;
        if let Some(&(_, a)) = list.iter().find(|(p, _)| *p == Part::Flip) {
            pen.rounded(if self.over(Part::Flip) { GROOVE } else { TILE }, of(a), 13.0);
            let (words, about) = match (c.ally(), c.kind) {
                (Some(Ally::GitHub), _) => {
                    ("May use the island", "A page of its own, notes, and checks while they run")
                }
                (Some(Ally::Feed(_)), Kind::Tool) => {
                    ("May use the island", "While it’s off, nothing from it shows")
                }
                (_, Kind::Tool) => (
                    "May use the island",
                    "Show how far it is, ask you something, and add to the shelf",
                ),
                (_, Kind::Video) => ("May show its videos", "And be controlled from the island"),
                _ => ("May show its songs", "And be controlled from the island"),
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
    }

    /// One app, and what it did.
    fn one_app(&self, pen: &mut Pen, f: &Facts, list: &[(Part, Area)]) -> Result<()> {
        let Some(c) = self.lists.card(f) else { return Ok(()) };
        self.top_of_app(pen, f, list)?;
        let place = |p: Part| list.iter().find(|(o, _)| *o == p).map(|(_, a)| *a);
        let texts = &pen.ink.texts;
        let (left, right) = self.n.room.page(Section::Apps);
        if let Some(a) = place(Part::Connect) {
            pen.rounded(TILE, rect(left, a.top - 7.0, right, a.bottom + 7.0), 13.0);
            let Some(agent) = f.agent(c) else { return Ok(()) };
            let name = agent.program();
            let (codex, copilot) = (agent == Agent::Codex, agent == Agent::Copilot);
            let (words, about, go) = match f.link(agent) {
                Link::On if codex => (
                    "Connected".into(),
                    "Allow it once in Codex as well, with /hooks",
                    "Disconnect",
                ),
                Link::On if copilot => (
                    "Connected".into(),
                    "Shows whose turn it is, from the next time you start it",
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
                Link::Off if copilot => (
                    format!("Connect {name}"),
                    "Adds a file with hooks to its folder. It still asks in the terminal",
                    "Connect",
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
                if go == "Disconnect" {
                    self.danger(pen, Part::Connect, a, go);
                } else {
                    let colours = [GROOVE, pen.tint()];
                    self.button(pen, Part::Connect, a, go, Work::Rests, colours);
                }
            }
        }
        let y = first_entry(&self.n) - 32.0;
        let nothing = !matches!(self.n.opened, Opened::Card { lately: 1.., .. });
        let words = if nothing { "It wasn’t on the island lately" } else { "Lately" };
        if y + 24.0 < self.n.room.high {
            pen.text(words, &texts.artist, GREY, rect(left + 2.0, y, right, y + 24.0));
        }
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
        self.search(pen, place(Part::Search), "Look for an app, a folder or a command");
        let names = ["Everything", "Questions", "Shown", "Mic, camera"];
        pen.choices(&cells, &names, self.marks.which.now(), |i| self.over(all[i]));
        if let Some(a) = place(Part::Clear).filter(|_| !f.history.is_empty()) {
            let words = if self.sure == Some(Part::Clear) { "Sure?" } else { "Clear" };
            self.danger(pen, Part::Clear, a, words);
        }
        let (left, right) = self.n.room.page(Section::History);
        if self.n.entries == 0 {
            let words = if !f.settings.history {
                "The history is off. Once it’s on, whoever uses the island is listed here."
            } else if f.history.is_empty() {
                "Nobody was here yet. Whoever shows or asks something is listed from now on."
            } else if !self.lists.words.is_empty() {
                "Nothing in the history has these words."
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
        if !e.detail.is_empty() {
            below.push(&e.detail);
        }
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
            ("Who", &e.who),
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

/// Tells from where to where each of them goes, and returns how high they are together.
fn policy(ink: &Ink, room: Room, mut put: impl FnMut(Policy, f32, f32)) -> f32 {
    let (start, end) = room.page(Section::Privacy);
    let wide = end - 8.0 - start;
    let high = |words: &str, wide: f32| 16.0 * ink.measure_about(words, wide) as f32;
    let mut y = 4.0 + high(privacy::INTRO, wide - 2.0);
    put(Policy::Words(privacy::INTRO), 4.0, y);
    y += 16.0;
    for (title, items) in privacy::GROUPS {
        put(Policy::Heading(title), y, y + 28.0);
        y += 38.0;
        for item in items {
            let end = y + (20.0 + high(item.text, wide - ASIDE)).max(36.0);
            put(Policy::Item(item), y, end);
            y = end + 16.0;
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
        Sign::Lock => sign::PRIVACY,
    }
}

/// `Spotify showed its songs`, unless the words say whose they are.
fn said_of(e: &Entry) -> String {
    if matches!(e.kind, history::Kind::Asked | history::Kind::Told) {
        let named = e.what.starts_with(&e.who);
        return if named { e.what.clone() } else { format!("{}: {}", e.who, e.what) };
    }
    let mut letters = e.what.chars();
    let first = letters.next().map(|c| c.to_lowercase().to_string()).unwrap_or_default();
    format!("{} {first}{}", e.who, letters.as_str())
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
            video: false,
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
            spot: Default::default(),
        },
        position: 74.0,
        left: "−2:20".into(),
        end: String::new(),
        part: 74.0 / 214.0,
        bars: Dance::still().small(0.4, 1.0, set.bars.counts().0),
        wave: Dance::still().row(0.4, 1.0, set.bars.counts().1),
        slides: [None; 3],
        fresh: 1.0,
        badge: None,
    }
}

#[cfg(test)]
mod tests {
    use island::program::update::{Able, Status};

    use super::*;
    use island::pc::apps::Apps;
    use island::pc::marks::Mark;
    use island::setup::settings::{Spot, Thing};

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
            work: [0, 0, 1920, 1080],
            scale: 1.0,
            edge: Default::default(),
            place: 0.5,
            main,
        };
        Facts {
            calendars: vec![
                ("Work".into(), "12 meetings in the next days".into(), [0.36, 0.7, 1.0, 1.0]),
                (
                    "calendar.example.com".into(),
                    "No answer. It tries again soon".into(),
                    [1.0, 0.54, 0.4, 1.0],
                ),
            ],
            snippets: vec![
                (";mail".into(), "sam@example.com".into()),
                (";sign".into(), "Best wishes, Sam".into()),
            ],
            outputs: vec![
                (
                    outputs::Kind::Headphones,
                    "Headphones".into(),
                    "Sound comes out of it now".into(),
                    true,
                ),
                (
                    outputs::Kind::Screen,
                    "LG ULTRAGEAR+".into(),
                    "NVIDIA High Definition Audio".into(),
                    false,
                ),
            ],
            senders: vec![
                ("Discord".into(), "Discord".into(), true),
                ("Mail".into(), "mail!App".into(), false),
                ("WhatsApp".into(), "chat!App".into(), true),
            ],
            refused: false,
            over: vec![(r"C:\VLC\vlc.exe".into(), "VLC media player".into())],
            running: vec![
                (r"C:\Chrome\chrome.exe".into(), "Google Chrome".into()),
                (r"C:\Code\Code.exe".into(), "Visual Studio Code".into()),
            ],
            settings: Settings { song_early: Some(0.4), ..Settings::default() },
            starts: true,
            screens: vec![screen(true), screen(false)],
            screen: 1,
            cards: apps::directory(
                &Apps { without: vec!["Chrome".into()], ..Apps::default() },
                &["Spotify.exe".into(), "Chrome".into(), "Harp.exe".into()],
                &[("Claude".into(), "claude".into()), ("npm".into(), "npm".into())],
                &["npm".into()],
                &[Ally::Agent(Agent::Claude), Ally::Agent(Agent::Copilot)],
            ),
            pictures: Vec::new(),
            history: Rc::new((1..).zip(entries()).collect()),
            minute: NOW / 60,
            links: [Link::On, Link::Off, Link::On],
            playing: None,
            voices: None,
            volume: None,
            update: ("Version 1.3.0 is ready to install".into(), "Install"),
            updating: Work::Rests,
            updates: true,
            dev: false,
            here: Some("Porto".into()),
            bar: None,
            profile: None,
            hub: HubFacts::default(),
            tells: Tell::USUAL,
            spotify: next::Link::Off,
            google: next::Link::Off,
            only_main: false,
            backup: BackupFacts::default(),
            feeds: Default::default(),
            likes: None,
            keys_taken: [false; Deed::COUNT],
            accent: PEACH,
            accents: [[0.4, 0.65, 0.95], [0.95, 0.5, 0.6]],
            palette: [[1.0, 0.54, 0.36], [0.55, 0.25, 0.75], [0.95, 0.3, 0.5], [0.16, 0.45, 0.75]],
        }
    }

    fn watches() -> Vec<Watch> {
        ["quay/harbour", "quay/lighthouse"].into_iter().filter_map(Watch::new).collect()
    }

    fn connected() -> HubFacts {
        let watched = |about: &str, all: &[&str]| Watched {
            about: about.to_owned(),
            icon: None,
            branches: all.iter().map(|b| b.to_string()).collect(),
        };
        HubFacts {
            link: next::Link::On,
            own: true,
            code: String::new(),
            me: "sam".into(),
            watched: vec![
                watched("mira pushed to main", &["main", "winter-hours", "maps"]),
                watched("GitHub doesn’t show this one to you", &[]),
            ],
            others: ["quay/harbour", "quay/tide-tables", "sam/maps", "sam/old-maps"]
                .map(String::from)
                .to_vec(),
        }
    }

    #[test]
    fn repositories_come_and_go() {
        let mut f = facts();
        f.hub = connected();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        s.section = Section::GitHub;
        s.frame(&f).unwrap();
        let names = |w: Option<Wish>| match w {
            Some(Wish::Watches(all)) => all.into_iter().map(|w| w.name).collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        };
        // the ones there are come by themselves at first
        assert_eq!(names(s.click(Part::Found(1))), ["quay/tide-tables"]);
        f.settings.watches = watches();
        s.frame(&f).unwrap();
        assert_eq!(s.counts(&f).found, 0);
        // then someone types a part of its name, or all of one that isn't theirs
        s.click(Part::Find);
        for c in "maps".chars() {
            s.handle(Event::Typed(c)).unwrap();
        }
        assert_eq!((s.section, s.counts(&f).found), (Section::GitHub, 2));
        s.lists.words = "else/where".into();
        let all = names(s.handle(press(VK_RETURN.0)).unwrap());
        assert_eq!(all, ["quay/harbour", "quay/lighthouse", "else/where"]);
        // one says less than the others, and hears one branch
        s.frame(&f).unwrap();
        s.click(Part::Watch(0));
        s.frame(&f).unwrap();
        let pushes = Pick::ALL.into_iter().find(|p| p.tells() == Some(1)).unwrap();
        s.click(Part::Open(pushes));
        match s.click(Part::Pick(pushes, 2)) {
            Some(Wish::Watches(all)) => {
                assert_eq!((all[0].tells[1], all[1].tells), (Tell::Off, f.settings.tells));
            }
            other => panic!("{other:?}"),
        }
        s.frame(&f).unwrap();
        match s.click(Part::Branch(1)) {
            Some(Wish::Watches(all)) => {
                let w = &all[0];
                assert!(w.hears("main") != w.hears("winter-hours") || !w.hears("maps"));
            }
            other => panic!("{other:?}"),
        }
        // and leaves after a second click
        s.frame(&f).unwrap();
        assert_eq!(s.click(Part::Unwatch), None);
        assert_eq!(names(s.click(Part::Unwatch)), ["quay/lighthouse"]);
    }

    /// Pictures of the menu and of every page: cargo test panel -- --ignored
    #[test]
    #[ignore]
    fn panel_pictures() {
        std::fs::create_dir_all("pictures").unwrap();
        let save = |name: &str, sheet: &mut Sheet| {
            let to = format!("pictures/panel-{name}.bmp");
            std::fs::write(to, crate::win::draw::canvas::as_file(&mut [sheet], [0xD8, 0xC8, 0xC0]))
                .unwrap();
        };
        let some = ["None", "Gaming", "Work", "Music"].map(|n| (Uses::None, n.to_string()));
        let some = &some[..];
        let main = |timer, on| Menu::main(&[1, 5, 10, 25], timer, on, on, on, some);
        let menus = [
            ("menu", main(0, false)),
            ("menu-timer", main(1, true)),
            ("menu-timers", main(2, true)),
            ("menu-file", Menu::file(&island::desk::shelf::becomes("a.png".as_ref()), true, true)),
            ("menu-film", Menu::file(&[], true, false)),
        ];
        for (name, menu) in menus {
            let mut m = MenuWindow::open(menu, PEACH, false).unwrap();
            m.hover = m.menu.after(None, false);
            m.draw(9.0).unwrap();
            save(name, &mut m.easel.sheet);
        }
        let mut tip = TipWindow::new().unwrap();
        for (name, words) in [("tip", "Add an event"), ("tip-long", "Drag this to take all files")]
        {
            tip.say(Some(words), false).unwrap();
            save(name, &mut tip.easel.sheet);
        }
        let f = facts();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        let show = |s: &mut SettingsWindow, f: &Facts, name: &str| {
            s.dirty = true;
            s.see_name(s.section);
            s.marks.names.jump();
            s.frame(f).unwrap();
            save(name, &mut s.easel.sheet);
        };
        for section in Section::ALL {
            s.section = section;
            s.hover = parts(section, s.counts(&f)).last().map(|(p, _)| Touch::Part(*p));
            show(&mut s, &f, &format!("{section:?}").to_lowercase());
        }
        // what was changed has a way back
        let mut other = facts();
        other.settings.timers = vec![3, 7, 20];
        for d in Dial::ALL {
            d.set(&mut other.settings, 0.8);
        }
        for p in [Pick::Drawn, Pick::Colours, Pick::Tabs, Pick::Titles] {
            p.set(&mut other.settings, 2);
        }
        for section in [Section::Look, Section::Bars, Section::Colours, Section::Shelf] {
            s.section = section;
            s.hover = parts(section, s.counts(&other))
                .into_iter()
                .map(|(p, _)| Touch::Part(p))
                .find(|t| matches!(t, Touch::Part(Part::Usual(_) | Part::UsualTimes(_))));
            show(&mut s, &other, &format!("{section:?}-changed").to_lowercase());
        }
        // a button from the first look to the end of what it began
        let mut works = facts();
        works.spotify = next::Link::Waits;
        works.google = next::Link::Waits;
        works.hub.link = next::Link::Waits;
        works.updating = Work::Goes;
        let pages = [Section::Spotify, Section::Calendar, Section::GitHub, Section::Updates];
        for section in pages {
            (s.section, s.hover) = (section, None);
            show(&mut s, &works, &format!("{section:?}-waits").to_lowercase());
        }
        (works.google, works.only_main) = (next::Link::On, true);
        s.section = Section::Calendar;
        show(&mut s, &works, "calendar-google");
        works.feeds = [
            (next::Link::On, String::new()),
            (next::Link::On, "ntfy.sh/front-door".into()),
            (next::Link::Waits, String::new()),
            (next::Link::No("GitLab doesn’t take that token. Make another one"), String::new()),
            (next::Link::On, String::new()),
            (next::Link::Off, String::new()),
        ];
        s.section = Section::Apps;
        for (feed, name) in Feed::ALL.into_iter().map(|f| (f, f.word())) {
            let kind = if feed == Feed::Twitch { Kind::Video } else { Kind::Tool };
            s.lists = Lists { card: Some((feed.name().into(), kind)), ..Lists::default() };
            show(&mut s, &works, &format!("app-{name}"));
        }
        s.lists = Lists::default();
        s.section = Section::Updates;
        works.updating = Work::Gets(42);
        show(&mut s, &works, "updates-loads");
        for (name, well) in [("updates-done", true), ("updates-failed", false)] {
            let at = Instant::now() - Duration::from_millis(600);
            s.ended = Some((Part::Check, well, at));
            show(&mut s, &f, name);
        }
        s.ended = None;
        for (name, held) in [("updates-over", false), ("updates-held", true)] {
            s.hover = Some(Touch::Part(Part::Check));
            s.held = s.hover.filter(|_| held);
            show(&mut s, &f, name);
        }
        s.held = None;
        // what was found, and nothing at all
        for (name, words) in
            [("find-joined", "joined"), ("find-lyrics", "lyrics"), ("find-no", "xyz")]
        {
            (s.section, s.hover) = (Section::Find, None);
            s.lists.words = words.into();
            show(&mut s, &f, name);
        }
        s.lists = Lists::default();
        for (name, section, p) in [
            ("reset-sure", Section::General, Part::Reset),
            ("delete-sure", Section::Privacy, Part::Delete),
            ("restore-sure", Section::General, Part::Restore),
            ("wipe-sure", Section::General, Part::Wipe),
        ] {
            (s.section, s.hover, s.sure) = (section, None, Some(p));
            s.scroll_by(1e6 * (section == Section::General) as u8 as f32);
            show(&mut s, &f, name);
            s.scroll_by(-1e6);
        }
        s.sure = None;
        for section in
            [Section::Player, Section::Pages, Section::Lyrics, Section::GitHub, Section::General]
        {
            s.section = section;
            s.scroll_by(1e6);
            show(&mut s, &f, &format!("{section:?}-end").to_lowercase());
            s.scroll_by(-1e6);
        }
        for (name, goes, why, passkey) in [
            ("backup-waits", Some(Part::Passkey), None, false),
            (
                "cloud-taken",
                None,
                Some((Part::Cloud, "Another PC saved there since. Restore that, or replace it")),
                true,
            ),
            (
                "backup-failed",
                None,
                Some((Part::Restore, "Copy the recovery key of this backup first")),
                true,
            ),
        ] {
            let mut backed = facts();
            let cloud = Some("Up to date as of 5 h ago".into());
            let taken = name == "cloud-taken";
            backed.backup = BackupFacts { goes, why, copied: true, passkey, cloud, taken };
            (s.section, s.hover) = (Section::General, None);
            s.scroll_by(1e6);
            show(&mut s, &backed, name);
            s.scroll_by(-1e6);
        }
        let mut told = facts();
        told.settings.toasts = true;
        (s.section, s.hover) = (Section::Notifications, None);
        show(&mut s, &told, "notifications-on");
        told.refused = true;
        show(&mut s, &told, "notifications-refused");
        // the song after this one, and where that's from
        let mut then = facts();
        then.settings.next = island::setup::settings::Next::End;
        (s.section, s.hover) = (Section::Spotify, None);
        s.scroll_by(1e6);
        show(&mut s, &then, "spotify-next");
        s.scroll_by(-1e6);
        // a profile with its apps, and what was just changed
        let mut uses = facts();
        uses.settings.uses = Uses::One(1);
        uses.profile = Some(1);
        uses.bar = Some(("Size changed in Work".into(), Some(false)));
        s.section = Section::Profiles;
        s.lists.profile = Some(1);
        show(&mut s, &uses, "profiles-open");
        s.lists.profile = None;
        s.lists.words = "npm".into();
        s.section = Section::History;
        show(&mut s, &f, "history-found");
        s.lists = Lists::default();
        // places to be moved about, and others to be found
        let mut sky = facts();
        let (porto, sydney) = (search("porto", 1)[0].at, search("sydney", 1)[0].at);
        let set = |at, name: &str| Place::Set { at, name: name.into() };
        sky.settings.places = vec![Place::Here, set(porto, "Grandma"), set(sydney, "Sydney")];
        sky.settings.weather = true;
        s.section = Section::Weather;
        s.hover = None;
        s.lists.words = "spring".into();
        s.lists.find_places();
        show(&mut s, &sky, "weather-found");
        s.lists = Lists { names: Some((1, Typed::marked("Grandma".into()))), ..Lists::default() };
        show(&mut s, &sky, "weather-named");
        s.lists = Lists { pulled: 250.0, ..Lists::default() };
        s.held = Some(Touch::Part(Part::Grip(1)));
        show(&mut s, &sky, "weather-dragged");
        s.held = None;
        s.lists = Lists { words: "san".into(), finds: true, ..Lists::default() };
        s.lists.find_places();
        s.section = Section::Overview;
        sky.settings.clocks = City::list("Tokyo = Tokyo Standard Time; Porto = GMT Standard Time");
        show(&mut s, &sky, "overview-found");
        s.lists = Lists { pulled: 210.0, ..Lists::default() };
        sky.settings.cards = [settings::Card::Weather, settings::Card::Song, settings::Card::Busy]
            .map(|card| Tile { card, wide: card == settings::Card::Weather })
            .to_vec();
        s.held = Some(Touch::Part(Part::Grip(1)));
        show(&mut s, &sky, "overview-dragged");
        s.held = None;
        s.lists = Lists::default();
        s.click(Part::Open(Pick::Deal));
        show(&mut s, &sky, "overview-open");
        s.open = None;
        sky.settings.cards.iter_mut().for_each(|t| t.wide = true);
        sky.settings.cards.push(Tile { card: settings::Card::Time, wide: true });
        show(&mut s, &sky, "overview-full");
        // repositories on GitHub: signing in, looking for one, and what one tells
        let mut hub = facts();
        s.section = Section::GitHub;
        show(&mut s, &hub, "github-off");
        (hub.hub.link, hub.hub.code) = (next::Link::Waits, "WXYZ-1234".into());
        show(&mut s, &hub, "github-code");
        hub.hub = connected();
        s.frame(&hub).unwrap();
        show(&mut s, &hub, "github-new");
        hub.settings.watches = watches();
        show(&mut s, &hub, "github-on");
        s.lists = Lists { words: "maps".into(), finds: true, ..Lists::default() };
        show(&mut s, &hub, "github-found");
        s.lists = Lists { watch: Some(0), ..Lists::default() };
        s.sure = Some(Part::Unwatch);
        show(&mut s, &hub, "github-open");
        s.scroll_by(1e6);
        show(&mut s, &hub, "github-end");
        s.scroll_by(-1e6);
        (s.lists, s.sure) = (Lists::default(), None);
        // lyrics everywhere, with what's called out in its own place
        let mut sings = facts();
        sings.settings.small = [Thing::Cover, Thing::Words, Thing::Bars];
        sings.settings.adlibs = island::setup::settings::Adlibs::Apart;
        sings.settings.censor = Censor::Lean;
        s.section = Section::Lyrics;
        show(&mut s, &sings, "lyrics-small");
        sings.settings.foot = Spot::Words;
        show(&mut s, &sings, "lyrics-both");
        s.section = Section::Small;
        show(&mut s, &sings, "small-lyrics");
        // places with nothing there, and the pointer on one of them
        let mut less = facts();
        less.settings.small = [Thing::Nothing, Thing::Title, Thing::Nothing];
        less.settings.wide = 600.0;
        s.hover = Some(Touch::Part(Part::Open(Pick::First)));
        show(&mut s, &less, "small-less");
        // what folds out, also where there's no room below, and rows further down
        for (name, section, p, by) in [
            ("open-pages", Section::Pages, Pick::Tabs, 0.0),
            ("open-screen", Section::Look, Pick::Screen, 1e6),
            ("open-player", Section::Player, Pick::Corner, 0.0),
            ("open-small", Section::Small, Pick::Last, 0.0),
        ] {
            (s.section, s.hover) = (section, None);
            s.scroll_by(-1e6);
            s.scroll_by(by);
            s.frame(&f).unwrap();
            s.open = Some(p);
            show(&mut s, &f, name);
            s.open = None;
        }
        s.scroll_by(-1e6);
        let claude = Lists { card: Some(("Claude".into(), Kind::Tool)), ..Lists::default() };
        let codex = Lists { card: Some(("ChatGPT".into(), Kind::Tool)), ..Lists::default() };
        let copilot = Lists { card: Some(("Copilot".into(), Kind::Tool)), ..Lists::default() };
        let one = Lists { entry: Some(1), ..Lists::default() };
        let some = Lists { words: "music".into(), ..Lists::default() };
        s.hover = None;
        for (name, section, lists) in [
            ("app", Section::Apps, claude),
            ("app-codex", Section::Apps, codex),
            ("app-copilot", Section::Apps, copilot),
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
        show(&mut s, &Facts { dev: true, ..facts() }, "updates-dev");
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
        s.scroll_by(-1e6);
        for (name, section) in [
            ("narrow-small", Section::Small),
            ("narrow-music", Section::Spotify),
            ("narrow-history", Section::History),
            ("narrow-apps", Section::Apps),
        ] {
            s.section = section;
            show(&mut s, &f, name);
        }
        for feed in [Feed::Home, Feed::Ntfy] {
            let card = Some((feed.name().into(), Kind::Tool));
            (s.section, s.lists) = (Section::Apps, Lists { card, ..Lists::default() });
            show(&mut s, &f, &format!("narrow-{}", feed.word()));
        }
        (s.section, s.lists) = (Section::Apps, Lists::default());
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
    fn a_button_does_nothing_while_it_shows_how_it_went() {
        let f = facts();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        s.click(Part::Section(Section::Spotify));
        let wish = |p| Some(Wish::Click(p));
        for well in [true, false] {
            s.ended(Part::Spotify, well);
            assert_eq!(s.click(Part::Spotify), None);
            // the others go on
            assert_eq!(s.click(Part::Dashboard), wish(Part::Dashboard));
            s.ended = Some((Part::Spotify, well, Instant::now() - Duration::from_secs(2)));
            assert_eq!(s.click(Part::Spotify), wish(Part::Spotify));
        }
    }

    #[test]
    fn a_click_changes_the_page_and_asks_for_things() {
        let f = facts();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        // wherever something is right now
        let mut click = |p: Part| {
            s.frame(&f).unwrap();
            let all = parts(s.section, s.counts(&f));
            let (_, a) = all.into_iter().find(|(o, _)| *o == p).unwrap_or_else(|| panic!("{p:?}"));
            let (x, y) = (a.middle().0 as i32, a.middle().1 as i32);
            assert_eq!(s.handle(Event::Down(x, y)).unwrap(), None);
            s.handle(Event::Up(x, y)).unwrap()
        };
        let floats = Part::Look(Look::Floating);
        assert_eq!(click(floats), Some(Wish::Click(floats)));
        // the player, and its songs
        assert_eq!(click(Part::Section(Section::Player)), None);
        assert_eq!(click(Part::Section(Section::Songs)), None);
        let song = Part::Toggle(Toggle::Song);
        assert_eq!(click(song), Some(Wish::Click(song)));
        // what there is to pick folds out first, and in again
        for _ in 0..2 {
            assert_eq!(click(Part::Open(Pick::Paused)), None);
            let stays = Part::Pick(Pick::Paused, 2);
            assert_eq!(click(stays), Some(Wish::Click(stays)));
        }
        // a number goes up by one
        assert_eq!(click(Part::Section(Section::Bars)), None);
        let more = Dial::Bars.next(&f.settings, true);
        assert_eq!(click(Part::Step(Dial::Bars, true)), Some(Wish::Step(Dial::Bars, more)));
        // and a bar is dragged
        assert_eq!(click(Part::Section(Section::Colours)), None);
        s.frame(&f).unwrap();
        let (_, t) = dials(s.section, &s.counts(&f))[0];
        let (x, y) = (((t.left + t.right) / 2.0) as i32, t.y as i32);
        let down = s.handle(Event::Down(x, y)).unwrap();
        assert!(matches!(down, Some(Wish::Dial(Dial::Strength, p)) if (0.4..0.6).contains(&p)));
        assert_eq!(s.handle(Event::Up(x, y)).unwrap(), Some(Wish::Set(Dial::Strength)));
    }

    #[test]
    fn what_folds_out_folds_in_again() {
        let f = facts();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        s.click(Part::Section(Section::Small));
        let open = |s: &mut SettingsWindow| {
            s.click(Part::Open(Pick::Last));
            s.frame(&f).unwrap();
            assert_eq!(s.open, Some(Pick::Last));
        };
        // a click next to it does nothing else
        open(&mut s);
        let (x, y) = (60, Section::Hiding.top() as i32 + 10);
        assert_eq!(s.handle(Event::Down(x, y)).unwrap(), None);
        assert_eq!(s.handle(Event::Up(x, y)).unwrap(), None);
        assert_eq!((s.open, s.section), (None, Section::Small));
        // nor does the wheel, and Escape doesn't close the window yet
        open(&mut s);
        s.handle(Event::Wheel(-1.0)).unwrap();
        assert_eq!(s.open, None);
        open(&mut s);
        assert_eq!(s.handle(press(VK_ESCAPE.0)).unwrap(), None);
        assert_eq!(s.open, None);
        assert_eq!(s.handle(press(VK_ESCAPE.0)).unwrap(), Some(Wish::Close));
        // with the keys it starts at what it is, and ends where it was
        s.focus = Some(Touch::Part(Part::Open(Pick::Last)));
        let mut act = |k: VIRTUAL_KEY| {
            let wish = s.handle(press(k.0)).unwrap();
            s.frame(&f).unwrap();
            (wish, s.focus)
        };
        let now = Pick::Last.of(&f.settings);
        let at = |i| Some(Touch::Part(Part::Pick(Pick::Last, i)));
        assert_eq!(act(VK_RETURN), (None, at(now)));
        let next = (now + 1) % Pick::Last.names().len();
        assert_eq!(act(VK_DOWN), (None, at(next)));
        let wish = Some(Wish::Click(Part::Pick(Pick::Last, next)));
        assert_eq!(act(VK_SPACE), (wish, Some(Touch::Part(Part::Open(Pick::Last)))));
    }

    #[test]
    fn typing_looks_for_a_setting_that_works_right_there() {
        let f = facts();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        s.click(Part::Section(Section::Bars));
        for c in "joined".chars() {
            s.handle(Event::Typed(c)).unwrap();
            s.frame(&f).unwrap();
        }
        assert_eq!((s.section, &*s.lists.words), (Section::Find, "joined"));
        let joined = Part::Pick(Pick::Pair, 1);
        let all = parts(s.section, s.counts(&f));
        let (_, a) = all.into_iter().find(|(p, _)| *p == joined).unwrap();
        let (x, y) = (a.middle().0 as i32, a.middle().1 as i32);
        s.handle(Event::Down(x, y)).unwrap();
        assert_eq!(s.handle(Event::Up(x, y)).unwrap(), Some(Wish::Click(joined)));
        assert_eq!(s.page_of(None, Some(joined)), Section::Beside);
        // Enter goes to its page, and the words are gone
        assert_eq!(s.handle(press(VK_RETURN.0)).unwrap(), None);
        assert_eq!((s.section, &*s.lists.words), (Section::Beside, ""));
    }

    #[test]
    fn the_usual_keys_work_in_a_text_box() {
        let f = facts();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        s.frame(&f).unwrap();
        let mut keys = |k: VIRTUAL_KEY, ctrl, c: Option<char>| {
            let held = Shortcut { win: false, ctrl, alt: false, shift: false, key: k.0 };
            let wish = s.handle(Event::Key(k.0, held)).unwrap();
            if let Some(c) = c {
                assert_eq!(s.handle(Event::Typed(c)).unwrap(), None);
            }
            s.frame(&f).unwrap();
            (s.lists.words.to_string(), wish)
        };
        for c in "bars".chars() {
            keys(VK_B, false, Some(c));
        }
        assert_eq!(keys(VK_A, true, Some('\u{1}')).0, "bars");
        assert_eq!(keys(VK_T, false, Some('t')).0, "t");
        assert_eq!(keys(VK_HOME, false, None).0, "t");
        assert_eq!(keys(VK_A, false, Some('a')).0, "at");
        assert_eq!(keys(VK_DELETE, false, None).0, "a");
        // back to all of what was there
        for _ in 0..3 {
            keys(VK_Z, true, Some('\u{1a}'));
        }
        assert_eq!(keys(VK_HOME, false, None), ("bars".into(), None));
        // after a click somewhere it's about the settings again
        s.handle(Event::Down(1, 1)).unwrap();
        s.handle(Event::Up(1, 1)).unwrap();
        let undo = Shortcut { win: false, ctrl: true, alt: false, shift: false, key: VK_Z.0 };
        let wish = s.handle(Event::Key(VK_Z.0, undo)).unwrap();
        assert_eq!(wish, Some(Wish::Click(Part::Undo)));
    }

    #[test]
    fn places_are_found_named_and_moved() {
        let mut f = facts();
        f.settings.weather = true;
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        s.section = Section::Weather;
        s.frame(&f).unwrap();
        let key = |k: VIRTUAL_KEY| {
            let none = Shortcut { win: false, ctrl: false, alt: false, shift: false, key: k.0 };
            Event::Key(k.0, none)
        };
        let mut act = |f: &mut Facts, events: Vec<Event>| {
            for e in events {
                match s.handle(e).unwrap() {
                    Some(Wish::Places(all)) => f.settings.places = all,
                    None => {}
                    other => panic!("{other:?}"),
                }
                s.frame(f).unwrap();
            }
            let at = |p: Part| {
                let n = s.counts(f);
                let a = parts(s.section, n).into_iter().find(|(o, _)| *o == p);
                a.map(|(_, a)| (a.middle().0 as i32, a.middle().1 as i32))
            };
            [Part::Grip(0), Part::Grip(1), Part::Place(0), Part::Unplace(0)].map(at)
        };
        let typed = |w: &str| w.chars().map(Event::Typed).collect::<Vec<_>>();
        let names = |f: &Facts| -> Vec<String> {
            let name = |p: &Place| match p {
                Place::Here => "here".into(),
                Place::Set { name, .. } => name.clone(),
            };
            f.settings.places.iter().map(name).collect()
        };
        act(&mut f, typed("sydn"));
        act(&mut f, vec![key(VK_RETURN)]);
        assert_eq!(names(&f), ["here", "Sydney"]);
        // the same one again changes nothing
        act(&mut f, typed("sydney"));
        let at = act(&mut f, vec![key(VK_RETURN)]);
        assert_eq!(names(&f).len(), 2);
        // pulled past the other one
        let ((x, y), (_, to)) = (at[0].unwrap(), at[1].unwrap());
        let drag = [Event::Down(x, y), Event::Move(x, to), Event::Up(x, to)];
        let at = act(&mut f, drag.into());
        assert_eq!(names(&f), ["Sydney", "here"]);
        // with a name of its own
        let (x, y) = at[2].unwrap();
        act(&mut f, vec![Event::Down(x, y), Event::Up(x, y)]);
        act(&mut f, typed(&"\u{8}".repeat(6)));
        act(&mut f, typed("Mum; dad"));
        let at = act(&mut f, vec![key(VK_RETURN)]);
        assert_eq!(names(&f), ["Mum dad", "here"]);
        let (x, y) = at[3].unwrap();
        act(&mut f, vec![Event::Down(x, y), Event::Up(x, y)]);
        assert_eq!(names(&f), ["here"]);
    }

    #[test]
    fn cards_are_dragged_made_wide_and_removed() {
        let mut f = facts();
        let cards = "overview = time, weather, song, timer, going, shelf, notes, pc";
        f.settings.cards = Settings::parse(cards).cards;
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        s.section = Section::Overview;
        s.frame(&f).unwrap();
        let mut act = |f: &mut Facts, from: Part, to: Part| {
            let n = s.counts(f);
            let at = |p: Part| {
                let (x, y) = parts(s.section, n).iter().find(|(o, _)| *o == p).unwrap().1.middle();
                (x as i32, y as i32)
            };
            let ((x, y), (_, to)) = (at(from), at(to));
            for e in [Event::Down(x, y), Event::Move(x, to), Event::Up(x, to)] {
                if let Some(Wish::Tiles(all)) = s.handle(e).unwrap() {
                    f.settings.cards = all;
                }
                s.frame(f).unwrap();
            }
            let all = f.settings.cards.iter();
            all.map(|t| (t.card.word(), t.wide)).take(3).collect::<Vec<_>>()
        };
        let all = act(&mut f, Part::Grip(0), Part::Grip(1));
        assert_eq!(all, [("weather", false), ("time", false), ("song", false)]);
        // all four rows are full, so none can get wide until there's room
        assert!(!act(&mut f, Part::Wide(0), Part::Wide(0))[0].1);
        act(&mut f, Part::Untile(1), Part::Untile(1));
        let all = act(&mut f, Part::Wide(0), Part::Wide(0));
        assert_eq!(all, [("weather", true), ("song", false), ("timer", false)]);
        assert!(!act(&mut f, Part::Wide(0), Part::Wide(0))[0].1);
    }

    #[test]
    fn a_town_gets_a_clock() {
        let mut f = facts();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        s.section = Section::Overview;
        s.frame(&f).unwrap();
        let n = s.counts(&f);
        let there = parts(s.section, n).into_iter().find(|(p, _)| *p == Part::Find);
        let (x, y) = there.map(|(_, a)| a.middle()).unwrap();
        assert_eq!(s.click(Part::Find), None);
        for c in "tokyo".chars() {
            assert_eq!(s.handle(Event::Typed(c)).unwrap(), None);
        }
        assert_eq!((s.section, &*s.lists.words), (Section::Overview, "tokyo"));
        let tokyo = City::list("Tokyo = Tokyo Standard Time");
        assert_eq!(s.click(Part::Found(0)), Some(Wish::Clocks(tokyo.clone())));
        f.settings.clocks = tokyo;
        s.frame(&f).unwrap();
        assert_eq!(s.click(Part::Unclock(0)), Some(Wish::Clocks(Vec::new())));
        // without a click there, letters look for a setting
        assert!(x > 0.0 && y > 0.0);
        s.handle(Event::Typed('j')).unwrap();
        assert_eq!(s.section, Section::Find);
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
        assert_eq!(act(&f, &[(VK_TAB, "")]).2, part(Part::Look(Look::Edge)));
        let (wish, ..) = act(&f, &[(VK_RIGHT, ""), (VK_SPACE, "")]);
        assert_eq!(wish, Some(Wish::Click(Part::Look(Look::Floating))));
        let (wish, _, focus) = act(&f, &[(VK_TAB, ""), (VK_TAB, ""), (VK_TAB, ""), (VK_LEFT, "")]);
        assert!(matches!(focus, Some(Touch::Dial(Dial::Place, _))), "{focus:?}");
        assert!(
            matches!(wish, Some(Wish::Step(Dial::Place, p)) if p < Dial::Place.of(&f.settings))
        );
        // round to the names of the pages
        let back = [(VK_TAB, "shift"); 5];
        assert_eq!(act(&f, &back).2, part(Part::Section(Section::Privacy)));
        let (_, section, focus) = act(&f, &[(VK_RETURN, "")]);
        assert_eq!((section, focus), (Section::Privacy, part(Part::Section(Section::Privacy))));
        assert_eq!(act(&f, &[(VK_TAB, "ctrl")]).1, Section::Find);
        // what was chosen on a page isn't any more on the next
        let to = [(VK_TAB, "ctrl"); Section::Apps as usize];
        assert_eq!(act(&f, &to).1, Section::Apps);
        let on = |f: &Option<Touch>| matches!(f, Some(Touch::Part(Part::Kind(_))));
        assert!((0..20).any(|_| on(&act(&f, &[(VK_TAB, "")]).2)));
        assert_eq!(act(&f, &[(VK_TAB, "ctrl")]).2, None);
        let to = [(VK_TAB, "ctrl"); Section::ALL.len() - 1 - Section::Apps as usize];
        assert_eq!(act(&f, &to).1, Section::Find);
        // new keys: the first half of them is not enough
        let to = [(VK_TAB, "ctrl"); Section::Keys as usize];
        assert_eq!(act(&f, &to).1, Section::Keys);
        act(&f, &[(VK_TAB, "")]);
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
        let n = Counts { joined: 2, mine: 4, cards: 60, ..Counts::default() };
        // both are further down the sidebar
        let down = [Event::Move(60, 300), Event::Wheel(99.0), Event::Wheel(-4.0)];
        let [apps, log] =
            [Section::Apps, Section::History].map(|s| click((60.0, s.top() + 16.0 - 440.0)));
        act(&down);
        act(&apps);
        // take off one that only shows something
        let (wish, ..) = act(&click(add(card(&n, 4)).middle()));
        assert_eq!(wish, Some(Wish::Flip("Harp.exe".into(), Kind::Music)));
        let (_, lists, scroll) = act(&[Event::Move(600, 400), Event::Wheel(-2.0)]);
        assert_eq!((lists, scroll), (Lists::default(), 220.0));
        let (_, lists, scroll) = act(&"net\u{8}tf".chars().map(Event::Typed).collect::<Vec<_>>());
        assert_eq!((&*lists.words, scroll), ("netf", 0.0));
        let (_, lists, _) = act(&[press(VK_RETURN.0)]);
        assert_eq!(lists.card, Some(("Netflix".into(), Kind::Video)));
        // letters are for the list only
        let (_, lists, _) = act(&[Event::Typed('x'), press(VK_ESCAPE.0)]);
        assert_eq!((lists.card, &*lists.words), (None, "netf"));
        let (wish, lists, _) = act(&[press(VK_ESCAPE.0)]);
        assert_eq!((wish, lists), (None, Lists::default()));
        // the same with the Tab key at the search
        act(&[press(VK_TAB.0)]);
        act(&"netf".chars().map(Event::Typed).collect::<Vec<_>>());
        let (_, lists, _) = act(&[press(VK_RETURN.0)]);
        assert_eq!(lists.card, Some(("Netflix".into(), Kind::Video)));
        act(&[press(VK_ESCAPE.0), press(VK_ESCAPE.0)]);
        assert_eq!(act(&[press(VK_ESCAPE.0)]).0, Some(Wish::Close));
        // this one has a page of its own
        act(&down);
        act(&apps);
        act(&"github".chars().map(Event::Typed).collect::<Vec<_>>());
        let (wish, lists, _) = act(&[press(VK_RETURN.0)]);
        assert_eq!((wish, lists), (None, Lists::default()));
        let (wish, ..) = act(&click((400.0, 95.0)));
        assert_eq!(wish, Some(Wish::Flip("GitHub".into(), Kind::Tool)));
        assert_eq!(act(&[press(VK_ESCAPE.0)]).0, Some(Wish::Close));
        // what was opened further down leads back to there
        act(&down);
        act(&apps);
        act(&[Event::Move(600, 400), Event::Wheel(-2.0)]);
        let (_, lists, scroll) = act(&click(card(&Counts { scroll: 220.0, ..n }, 5).middle()));
        assert!(lists.card.is_some() && scroll == 0.0);
        let (_, lists, scroll) = act(&[press(VK_ESCAPE.0)]);
        assert_eq!((lists.card, scroll), (None, 220.0));
        // the history, and one line of it
        act(&down);
        act(&log);
        let (_, lists, _) = act(&click((500.0, ENTRIES + 58.0 + 20.0)));
        assert_eq!(lists.entry, Some(2));
        let (_, lists, _) = act(&click((248.0, 34.0)));
        assert_eq!(lists.entry, None);
        // clearing it takes two clicks
        let all = parts(Section::History, Counts { entries: 21, ..n });
        let clear = all.into_iter().find(|(p, _)| *p == Part::Clear).unwrap().1.middle();
        assert_eq!(act(&click(clear)).0, None);
        assert_eq!(act(&click(clear)).0, Some(Wish::Click(Part::Clear)));
    }

    /// Wherever someone comes from, each app has one page.
    #[test]
    fn every_way_to_an_app_leads_to_its_page() {
        let f = facts();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        for a in Ally::ALL {
            let page = match a {
                Ally::Spotify => Section::Spotify,
                Ally::Google => Section::Calendar,
                Ally::GitHub => Section::GitHub,
                _ => Section::Apps,
            };
            let is = |s: &SettingsWindow| {
                let open = s.lists.card.as_ref().map(|(name, _)| name.as_str());
                let own = (page == Section::Apps).then_some(a.app());
                assert_eq!((s.section, open), (page, own));
                // with its button there
                let button = match a {
                    Ally::Spotify => Part::Spotify,
                    Ally::Google => Part::Google,
                    Ally::GitHub => Part::GitHub,
                    Ally::Feed(feed) => Part::Feed(feed),
                    Ally::Agent(_) => Part::Connect,
                };
                let n = s.counts(&f);
                let n = Counts { room: Room { high: 9e3, ..n.room }, ..n };
                assert!(parts(s.section, n).iter().any(|(p, _)| *p == button), "{a:?}");
            };
            // its card, which only says what there is to do
            s.click(Part::Section(Section::Apps));
            let at = apps::found(&f.cards, Only::All, "");
            let i = at.iter().position(|i| f.cards[*i].ally() == Some(a)).unwrap();
            assert_eq!(s.click(Part::Card(i)), None);
            is(&s);
            // its name and Enter
            s.click(Part::Section(Section::Apps));
            a.app().chars().for_each(|c| _ = s.handle(Event::Typed(c)).unwrap());
            s.handle(press(VK_RETURN.0)).unwrap();
            is(&s);
            // notes and links
            if page == Section::Apps {
                s.click(Part::Section(Section::General));
                s.show_app(a.app());
                is(&s);
            }
            // the search of all settings
            if let Ally::Feed(feed) = a {
                s.click(Part::Section(Section::Find));
                a.app().chars().for_each(|c| _ = s.handle(Event::Typed(c)).unwrap());
                s.handle(press(VK_RETURN.0)).unwrap();
                is(&s);
                s.click(Part::Section(Section::General));
                s.click(Part::App(feed));
                is(&s);
            }
        }
        // below Outlook in the calendar as well
        s.click(Part::Section(Section::Calendar));
        let n = s.counts(&f);
        let n = Counts { room: Room { high: 9e3, ..n.room }, ..n };
        let leads = |(p, _): &(Part, Area)| *p == Part::App(Feed::Microsoft);
        assert!(parts(Section::Calendar, n).iter().any(leads));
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
        let all = |s: &mut Sheet| crate::win::draw::canvas::as_file(&mut [s], [0; 3]);
        let [mut old, mut clear] = [old, clear];
        let (a, b, both) = (all(&mut old), all(&mut clear), all(&mut new));
        assert!(a != b && both != a && both != b);
        let near = |i: usize| (a[i] as i32 + b[i] as i32) / 2 - both[i] as i32;
        assert!((54..both.len()).all(|i| both[i] == b[i] || near(i).abs() <= 1));
    }

    #[test]
    fn profiles_and_changes_are_a_click_away() {
        let mut f = facts();
        let mut s = SettingsWindow::open(&f.screens[0], HICON::default(), &f, false).unwrap();
        let names = |w: &Option<Wish>| match w {
            Some(Wish::Profiles(all, uses)) => {
                (all.iter().map(|p| p.name.clone()).collect::<Vec<_>>().join(" "), *uses)
            }
            other => panic!("{other:?}"),
        };
        s.click(Part::Section(Section::Profiles));
        f.settings.uses = Uses::One(2);
        s.frame(&f).unwrap();
        // a new one gets its name right away
        assert_eq!(names(&s.click(Part::NewProfile)).0, "Gaming Work Music Profile 1");
        s.handle(press(VK_END.0)).unwrap();
        s.handle(Event::Typed('\u{8}')).unwrap();
        s.handle(Event::Typed('X')).unwrap();
        let named = s.handle(press(VK_RETURN.0)).unwrap();
        assert_eq!(names(&named).0, "Gaming Work Music Profile X");
        // all of it is marked, so whoever types starts over
        s.click(Part::NewProfile);
        s.handle(Event::Typed('X')).unwrap();
        assert_eq!(
            names(&s.handle(press(VK_RETURN.0)).unwrap()).0,
            "Gaming Work Music Profile X X"
        );
        // apps come and go, and the one in use stays that
        s.frame(&f).unwrap();
        s.lists.profile = Some(0);
        match s.click(Part::With(0)) {
            Some(Wish::Profiles(all, _)) => assert_eq!(all[0].apps.len(), 2),
            other => panic!("{other:?}"),
        }
        s.frame(&f).unwrap();
        assert_eq!(s.click(Part::Unprofile), None);
        assert_eq!(names(&s.click(Part::Unprofile)), ("Work Music".into(), Uses::One(1)));
        let undo = Shortcut { win: false, ctrl: true, alt: false, shift: false, key: VK_Z.0 };
        let wish = s.handle(Event::Key(VK_Z.0, undo)).unwrap();
        assert_eq!(wish, Some(Wish::Click(Part::Undo)));
    }

    #[test]
    fn a_menu_answers_once() {
        let mut m =
            MenuWindow::open(Menu::main(&[5], 0, false, false, false, &[]), PEACH, false).unwrap();
        m.handle(press(VK_DOWN.0));
        assert_eq!(m.handle(press(VK_RETURN.0)), Some(Act::Timer(5)));
        assert_eq!(m.handle(press(VK_RETURN.0)), None);
        assert_eq!(m.frame().unwrap(), None);
    }
}
