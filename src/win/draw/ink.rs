//! What's written and drawn on the island.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::mem::ManuallyDrop;
use std::sync::Arc;

use island::chats::agents::Agent;
use island::chats::offer::About;
use island::chats::turn::{self, Kind, TurnFace};
use island::connect::diff::{self, Fate, Paints, Token};
use island::connect::github::{Run, Stand};
use island::connect::post::{self, Block};
use island::day::timer::Face;
use island::day::weather::{DAYS, Forecast, HOURS, Sky, burns, degrees, says};
use island::desk::typed::Typed;
use island::music::adlibs::{Heard, Place, Shown};
use island::music::lyrics::{Lyrics, Moment};
use island::music::next::Heart;
use island::music::outputs::Kind as Plays;
use island::music::song::{Colour, Cover, PEACH, Repeat, Song, clock};
use island::music::stats::{Goal, Kind as Sort, Sheet, grouped, short};
use island::music::waves::{BARS, Wave};
use island::music::week::{lasted, often};
use island::music::wraps::{Sheet as Leaf, Wrap};
use island::pc::badge::is_round;
use island::pc::load::{Load, percent, speed};
use island::pc::marks::{Mark, Piece};
use island::pc::power::Power;
use island::program::slips::Line;
use island::program::talk::Question;
use island::program::tasks::{State, TaskFace};
use island::setup::settings::{
    Bars, Beside, Card, Drawn, Dye, Edge, Extras, Look, Paint as Paint2, Pair, Settings, Shape,
    Spot, Sung, Thing,
};
use island::setup::tour::{self, Press};
use island::shape::brain::{Asking, Big, IDLE, MORE, SIDE, SIGN, SKY, View, art, side};
use island::shape::ease::{DECEL, LETTERS, SPRING, STAGGER, ease};
use island::shape::flow::{BLACK, Flow, Meeting, mix};
use island::shape::large::{CALL, COVER, HIGH, ROW, THEN, Verses, WIDE, WORDS, names};
use island::shape::motion::{Art, Pose, Side};
use island::shape::places::{
    self, ABOVE, ARROW, ASKED, ASKS, Area, BANNER, BARS_WIDE, Back, Board, Button, Cards, Chat,
    DETAIL, End, Hit, Hub, Inner, Inside, JOIN, Knows, LINE, LINKS, Layout, MUTE, PAGE, Page, Pane,
    Panel, Panes, Quick, SMALL, SPOKEN, STEP, STRIP, Slider, Small, Step, TABS, Tab, Track, VERSE,
    WIDTH, area, track,
};
use island::shape::slime::{BELOW, HANDLE, Splash};
use island::shape::title::{GAP, Slide};
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::core::{BOOL, HSTRING, Interface, PCWSTR, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::win::desk::carry::{Picture, Shows};
use crate::win::music::faces::Face as Likeness;
use crate::win::music::next::Coming;
use crate::win::music::sound::Volume;

mod agenda;
mod busy;

pub use agenda::{AgendaFace, ChartFace, DayFace, EntryFace, EventFace, PieceFace, Pin, REMINDER};
pub use busy::BusyFace;

/// Red, green, blue and opacity.
pub type Paint = [f32; 4];

pub const WHITE: Paint = [1.0, 1.0, 1.0, 1.0];
pub const GREY: Paint = [1.0, 1.0, 1.0, 0.66];
/// What explains something, a little clearer than what's only beside it.
pub const QUIET: Paint = [1.0, 1.0, 1.0, 0.74];
pub const FAINT: Paint = [1.0, 1.0, 1.0, 0.34];
/// How bright words are that nobody has sung yet, and how soft the way there is.
const DIM: f32 = 0.38;
/// For what isn't as important, on top of colours.
const SOFTER: Paint = [1.0, 1.0, 1.0, 0.6];
const SOFT: f32 = 14.0;
pub const GROOVE: Paint = [1.0, 1.0, 1.0, 0.16];
pub const TILE: Paint = [1.0, 1.0, 1.0, 0.09];
/// On top of peach.
pub const DARK: Paint = [0.12, 0.08, 0.06, 1.0];
/// The one of a timer, and of a task without an icon.
const RING: f32 = 8.0;
pub const AMBER: Paint = [1.0, 0.694, 0.29, 1.0];
const GREEN: Paint = [0.42, 0.85, 0.55, 1.0];
/// Of the tour, always.
const BLUE: Paint = [0.13, 0.39, 0.95, 1.0];
const BLACKEST: Paint = [0.0, 0.0, 0.0, 1.0];
/// Genius' own.
const YELLOW: Paint = [1.0, 1.0, 0.392, 1.0];
/// Of rain that's likely.
const RAIN: Paint = [0.45, 0.72, 1.0, 1.0];
/// Of Spotify, whose streams are counted.
const SPOTIFY: Paint = [0.118, 0.843, 0.376, 1.0];
const RED: Paint = [1.0, 0.49, 0.455, 1.0];
/// A pull request that's in.
const MERGED: Paint = [0.74, 0.58, 1.0, 1.0];

pub const fn full(c: Colour) -> Paint {
    [c[0], c[1], c[2], 1.0]
}

pub fn thin(c: Paint, by: f32) -> Paint {
    [c[0], c[1], c[2], c[3] * by]
}

fn sign_of(step: Kind) -> char {
    match step {
        Kind::Run => sign::TERMINAL,
        Kind::Read => sign::PAGE,
        Kind::Look => sign::SEARCH,
        Kind::Change => sign::PEN,
        Kind::Web => sign::GLOBE,
        Kind::Helper => sign::HELPER,
        Kind::Plan => sign::PLAN,
        Kind::Other => sign::STEP,
    }
}

/// The colour of whose turn it is.
fn tone(state: State) -> Paint {
    match state {
        State::Busy => full(PEACH),
        State::Waiting => AMBER,
        State::Done => GREEN,
        State::Failed => RED,
    }
}

/// The colour of a cover, bright enough to be told apart on any other.
fn shown(c: Colour) -> Colour {
    let high = c.iter().copied().fold(0.05, f32::max);
    c.map(|v| v * (0.62 / high).max(1.0))
}

/// Everything in `world` moved sideways, as what comes after `then`.
fn aside(world: Matrix3x2, by: f32) -> Matrix3x2 {
    Matrix3x2 { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, m31: by * world.m11, m32: 0.0 }
}

/// Room for how far a task is, at its right end. Some of them need more.
const COUNTER: f32 = 48.0;

pub fn plays(k: Plays) -> char {
    match k {
        Plays::Speakers => sign::SPEAKERS,
        Plays::Headphones => sign::HEADPHONES,
        Plays::Screen => sign::SCREEN,
    }
}

/// Signs from Windows' own icon font.
mod sign {
    pub const MUSIC: char = '\u{E8D6}';
    pub const SHELF: char = '\u{E7B8}';
    pub const CLOCK: char = '\u{E916}';
    pub const CONTROLS: char = '\u{E9E9}';
    pub const SHUFFLE: char = '\u{E8B1}';
    pub const REPEAT: char = '\u{E8EE}';
    pub const REPEAT_ONE: char = '\u{E8ED}';
    pub const LINK: char = '\u{E71B}';
    pub const HEADPHONES: char = '\u{E7F6}';
    pub const SPEAKERS: char = '\u{E7F5}';
    pub const SCREEN: char = '\u{E7F4}';
    pub const CAMERA: char = '\u{E722}';
    pub const MICROPHONE: char = '\u{E720}';
    pub const SUN: char = '\u{E706}';
    pub const CUP: char = '\u{EC32}';
    pub const PHOTO: char = '\u{E91B}';
    pub const POINTER: char = '\u{E962}';
    pub const LOOK: char = '\u{E771}';
    pub const MENU: char = '\u{E700}';
    pub const APP: char = '\u{E767}';
    pub const HOME: char = '\u{E80F}';
    pub const RESTART: char = '\u{E72C}';
    pub const UPDATE: char = '\u{E896}';
    pub const WORDS: char = '\u{E8BD}';
    pub const PINNED: char = '\u{E840}';
    pub const UNPINNED: char = '\u{E718}';
    pub const GOING: char = '\u{E7C4}';
    pub const GLOBE: char = '\u{E774}';
    pub const TERMINAL: char = '\u{E756}';
    pub const PAGE: char = '\u{E8A5}';
    pub const SEARCH: char = '\u{E721}';
    pub const PEN: char = '\u{E70F}';
    pub const HELPER: char = '\u{E77B}';
    pub const PLAN: char = '\u{E9D5}';
    pub const STEP: char = '\u{E945}';
    pub const CLOUD: char = '\u{E753}';
    pub const CALENDAR: char = '\u{E787}';
    pub const PLUS: char = '\u{E710}';
    pub const TICK: char = '\u{E73E}';
    pub const COPY: char = '\u{E8C8}';
    pub const SUM: char = '\u{E8EF}';
    pub const PIPETTE: char = '\u{EF3C}';
    pub const TEXT: char = '\u{E8E9}';
    pub const PROCESSOR: char = '\u{EEA1}';
    pub const MEMORY: char = '\u{EEA0}';
    pub const DISK: char = '\u{EDA2}';
    pub const NETWORK: char = '\u{EC27}';
    pub const SAVE: char = '\u{E74E}';
    pub const PIN: char = '\u{E7B7}';
    pub const BIN: char = '\u{E74D}';
    pub const CROSS: char = '\u{E711}';
    pub const HEART: char = '\u{EB51}';
    pub const HEART_FULL: char = '\u{EB52}';
}

/// Everything there is to see. When it's the same as before, nothing is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    pub pose: Pose,
    pub art: Art,
    /// The islands to the right and left of it.
    pub sides: [Side; 2],
    /// A shape is moving, so its content may stick out.
    pub moving: bool,
    pub view: View,
    /// How visible each view is, from 0 to 1, by its slot.
    pub seen: [f32; View::COUNT],
    /// Seconds since `view` came up, for things that arrive one by one.
    pub age: f32,
    /// The song's colours, and how much of them.
    pub flow: Option<Flow>,
    pub tint: f32,
    pub playing: Option<Playing>,
    pub extras: Extras,
    pub heart: Heart,
    /// How the bars look.
    pub bars: Bars,
    pub accent: Colour,
    /// How the second island sits next to the first.
    pub pair: Pair,
    /// How far it's moved, so that all islands together are in the middle.
    pub shift: f32,
    /// The words of the song, in the player and on the small island.
    pub words: Voices,
    /// What's where on the small island and in the player.
    pub small: Small,
    pub player: Layout,
    /// How much of a new version is here, and how much of that shows.
    pub load: (f32, f32),
    /// While it's thrown, held or on its way back.
    pub bent: Option<Splash>,
    pub timer: Option<Face>,
    /// The others, on the same page.
    pub timers: Vec<Face>,
    /// What another program is busy with.
    pub task: Option<TaskFace>,
    pub task_by: Option<Emblem>,
    /// What's on the island to the right of this one, and to the left.
    pub second: Option<Second>,
    pub left: Option<Second>,
    /// The things going on that are in sight on their page, and how many there
    /// are.
    pub going: Vec<Going>,
    /// The chat that can be brought back.
    pub closed: Option<String>,
    /// Someone missed notifications.
    pub misses: bool,
    pub chat: Option<ChatFace>,
    pub stats: Option<StatsFace>,
    pub weather: Option<WeatherFace>,
    /// The same in short, beside the time or alone.
    pub sky: Option<SkyFace>,
    pub count: usize,
    /// How far the content was pulled aside, and from where the next one comes in.
    pub pulled: f32,
    pub turn: Turn,
    /// One dot for each thing going on, where the marked one is, and how much of
    /// them shows.
    pub acts: (usize, f32, f32),
    pub asked: Option<Asked>,
    pub asked_by: Option<Emblem>,
    pub volume: Option<Volume>,
    /// The app that plays, when its volume is the one to change.
    pub own: Option<AppFace>,
    /// What the bar that shows for a moment is about, also while it fades out.
    pub level: Slider,
    pub light: Option<u8>,
    pub note: Option<Note>,
    pub shelf: Option<ShelfFace>,
    pub peek: Option<PeekFace>,
    pub clock: Option<ClockFace>,
    pub controls: Option<Controls>,
    pub home: Option<HomeFace>,
    pub busy: Option<BusyFace>,
    /// A list on the shelf or another page.
    pub board: Option<BoardFace>,
    pub wrap: Option<WrapFace>,
    pub hub: Option<HubFace>,
    pub inside: Option<InsideFace>,
    pub agenda: Option<AgendaFace>,
    pub event: Option<EventFace>,
    pub slip: Option<SlipFace>,
    /// A call or a meeting on the small island.
    pub call: Option<CallFace>,
    pub quick: Option<QuickFace>,
    pub large: Option<LargeFace>,
    /// The time, while it shows, and whether it does on the small island.
    pub ticks: bool,
    pub now: Option<Now>,
    /// What the arrow keys are at.
    pub ring: Option<Area>,
    pub guide: Option<Guide>,
    pub tour: Option<TourFace>,
    /// Where the mark behind the chosen tab is, counted in tabs.
    pub tab: f32,
    /// How far the tabs are out, from 0, where they're only dots, to 1.
    pub strip: f32,
    /// How much larger the pages are, up to 1, and what makes them so.
    pub big: f32,
    pub bigs: Big,
    /// Someone is listening or watching, and something is on the shelf.
    pub dots: [f32; 3],
    /// There's nothing of the tabs until they come out.
    pub bare: bool,
    /// How much of the handle below shows, and whether the pointer is on it.
    pub handle: (f32, f32),
    /// What the pointer is on, and whether the button is down on it.
    pub hover: Option<Hit>,
    pub pressed: bool,
}

impl Scene {
    /// A shape with nothing on it.
    pub fn empty(pose: Pose) -> Self {
        Self {
            pose,
            art: art(View::Rest, pose, Small::default()),
            sides: [side(pose, View::Rest, None, Small::default(), false, Edge::Top); 2],
            moving: false,
            view: View::Rest,
            seen: [0.0; View::COUNT],
            age: 9.0,
            flow: None,
            tint: 0.0,
            playing: None,
            extras: Extras::default(),
            heart: Heart::Gone,
            bars: Bars::default(),
            accent: PEACH,
            pair: Pair::Apart,
            shift: 0.0,
            words: Voices::default(),
            small: Small::default(),
            player: Layout::default(),
            load: (0.0, 0.0),
            bent: None,
            timer: None,
            timers: Vec::new(),
            task: None,
            task_by: None,
            second: None,
            left: None,
            home: None,
            busy: None,
            board: None,
            wrap: None,
            hub: None,
            inside: None,
            agenda: None,
            event: None,
            slip: None,
            call: None,
            quick: None,
            large: None,
            ticks: false,
            going: Vec::new(),
            closed: None,
            misses: false,
            chat: None,
            stats: None,
            weather: None,
            sky: None,
            count: 0,
            pulled: 0.0,
            turn: Turn::default(),
            acts: (0, 0.0, 0.0),
            asked_by: None,
            asked: None,
            volume: None,
            own: None,
            level: Slider::Volume,
            light: None,
            note: None,
            shelf: None,
            peek: None,
            clock: None,
            controls: None,
            guide: None,
            tour: None,
            now: None,
            ring: None,
            tab: 0.0,
            strip: 0.0,
            big: 0.0,
            bigs: Big::No,
            dots: [0.0; 3],
            bare: false,
            handle: (0.0, 0.0),
            hover: None,
            pressed: false,
        }
    }

    /// The page with what's going on.
    pub fn going_page(&self) -> Page {
        Page::Going(self.going.len(), self.closed.is_some(), self.misses)
    }

    /// How the player is laid out for what plays.
    pub fn layout(&self, p: &Playing) -> Layout {
        let length = p.what.timeline.map(|t| t.length);
        let layout = Layout::new(length, self.volume.is_some(), self.extras);
        let Layout { corner, foot, hand, times, .. } = self.player;
        let (words, heart) = (self.words.player.is_some(), self.heart != Heart::Gone);
        Layout { words, heart, corner, foot, hand, times, ..layout }
    }

    /// How far aside the small view in this slot is.
    fn along(&self, slot: usize) -> f32 {
        if !matches!(slot, 1 | 2 | 14 | 23) {
            return 0.0;
        }
        let Turn { from, left } = self.turn;
        if slot == self.view.slot() {
            self.pulled + from * left * 44.0
        } else {
            // makes place for the next one
            -from * (1.0 - left) * 44.0
        }
    }

    fn over(&self, b: Button) -> bool {
        self.hover == Some(Hit::Button(b))
    }

    fn over_bar(&self, s: Slider) -> bool {
        matches!(self.hover, Some(Hit::Bar(on, _)) if on == s)
    }
}

/// One thing that's going on makes place for the next.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Turn {
    /// 1 when the next one comes from the right, -1 from the left.
    pub from: f32,
    /// How far it still has to go, from 1 to 0.
    pub left: f32,
}

/// One chat, looked at more closely.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatFace {
    pub task: TaskFace,
    pub by: Option<Emblem>,
    /// What the program with the chat is called, if its window can be found.
    pub home: Option<String>,
    pub known: About,
    pub turn: TurnFace,
    pub size: Chat,
    /// How many lines there are of what was asked, of the answer, and of what it asks below
    /// that. And how many of the answer were scrolled by.
    pub lines: [usize; 3],
    pub scrolled: f32,
}

/// The weather somewhere.
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherFace {
    pub size: places::Weather,
    pub name: String,
    pub forecast: Option<Forecast>,
    pub fahrenheit: bool,
    /// What the hours and days in it are called.
    pub hours: Vec<String>,
    pub days: Vec<String>,
    /// When it rises and sets.
    pub sun: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SkyFace {
    pub code: u8,
    pub day: bool,
    pub warm: String,
}

/// The overview, except for the time, the song and the weather.
#[derive(Clone, Debug, PartialEq)]
pub struct HomeFace {
    pub cards: Cards,
    /// Where they are right now, and the one that's carried, which is above the others.
    pub at: Vec<Area>,
    pub lifted: Option<usize>,
    pub weather: Option<WeatherFace>,
    pub timer: Option<Face>,
    /// How many things are going on, and what the first is called and does.
    pub going: (usize, String, String),
    pub files: (usize, String),
    pub batteries: Vec<(String, u8)>,
    pub clocks: Vec<TownFace>,
    pub load: Load,
    /// What scripts show, and what the first of that is called.
    pub yours: Vec<Line>,
    pub title: String,
    /// The next meeting, the notes, and what was listened to.
    pub more: [(String, String); 3],
}

/// A card that a script fills.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SlipFace {
    pub size: places::Slip,
    pub by: Option<Emblem>,
    pub title: String,
    pub about: String,
    pub lines: Vec<Line>,
}

/// What time it is in another town.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TownFace {
    pub name: String,
    pub time: String,
    /// `Tomorrow` or `Yesterday`, or nothing if it's today there as well.
    pub day: &'static str,
    /// The sun may be up.
    pub light: bool,
}

/// A page that's a list.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BoardFace {
    pub board: Board,
    pub rows: Vec<RowFace>,
    /// What's being written.
    pub typed: Option<Typed>,
    /// What comes of that: `= 96`, or when it's said again.
    pub comes: String,
    /// In its upper corner.
    pub head: String,
    /// What it says without any rows.
    pub empty: [&'static str; 2],
    /// The voice note that's being recorded, whose time is its heading.
    pub hears: Option<Spoken>,
}

/// The bar to type into, and what came of that.
#[derive(Clone, Debug, PartialEq)]
pub struct QuickFace {
    pub size: Quick,
    pub typed: Typed,
    pub items: Vec<ItemFace>,
    pub picked: usize,
    /// What it says before anything is typed, and while nothing comes of it.
    pub hints: [&'static str; 2],
}

impl QuickFace {
    pub const HINTS: [&'static str; 2] =
        ["Type anything", "12*8, 5 km in miles, time in Tokyo, tea 5 min, call Sam at 6"];
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ItemFace {
    pub icon: ItemIcon,
    pub title: String,
    pub about: String,
    /// What Enter does with it, or which keys do the same.
    pub does: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ItemIcon {
    #[default]
    Sum,
    Clock,
    Day,
    /// Whether the sun is up.
    Sky(bool),
    Swatch([u8; 3]),
    Deed,
    Note,
    /// Its words are someone's own.
    Snippet,
    Save,
    /// The same, as it's the name of a playlist.
    List,
    /// And these are words of someone's own too.
    Kept,
    Copied,
    Setting,
}

/// One of its lines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RowFace {
    pub icon: RowIcon,
    pub title: String,
    pub about: String,
    /// At its right end.
    pub text: String,
    pub done: bool,
    /// Its time has come.
    pub soon: bool,
    pub pinned: bool,
    /// On the button there, or what kind of sign that is.
    pub end: &'static str,
    pub voice: Option<VoiceFace>,
}

/// A voice note that can be played.
#[derive(Clone, Debug, PartialEq)]
pub struct VoiceFace {
    pub bars: Wave,
    /// How far it is, from 0 to 1.
    pub part: f32,
    pub plays: bool,
    /// It's played or paused, so its time is where that is.
    pub counts: bool,
    pub text: String,
    pub fast: &'static str,
}

/// One that's recorded right now.
#[derive(Clone, Debug, PartialEq)]
pub struct Spoken {
    /// How loud it was, with the last one at the end.
    pub bars: Vec<f32>,
    /// How far the next one is, from 0 to 1.
    pub on: f32,
}

#[derive(Clone, Debug, Default)]
pub enum RowIcon {
    #[default]
    Words,
    Link,
    Swatch([u8; 3]),
    Tick(bool),
    Photo(Option<Arc<Picture>>),
    Ring(f32),
    Rank(usize),
    /// What an app looks like and is called, or nothing below another one of it.
    App(Option<Emblem>, String),
}

impl PartialEq for RowIcon {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Photo(a), Self::Photo(b)) => a.is_some() == b.is_some(),
            (Self::Swatch(a), Self::Swatch(b)) => a == b,
            (Self::Tick(a), Self::Tick(b)) => a == b,
            (Self::Ring(a), Self::Ring(b)) => a == b,
            (Self::Rank(a), Self::Rank(b)) => a == b,
            (Self::App(a, b), Self::App(c, d)) => a == c && b == d,
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

/// A call, a meeting that can be joined, or a voice note that's being recorded.
#[derive(Clone, Debug, PartialEq)]
pub struct CallFace {
    pub task: TaskFace,
    pub by: Option<Emblem>,
    /// Whether the microphone is off, for a call.
    pub muted: Option<bool>,
    /// Its button ends it.
    pub stops: bool,
    /// What's heard, instead of its name.
    pub hears: Option<Spoken>,
}

/// What a small island always shows.
/// So many of the last looks fit on a small island.
pub const MOMENTS: usize = 12;

#[derive(Clone, Debug, PartialEq)]
pub enum Pinned {
    Time(String),
    Day(String),
    Weather(SkyFace),
    Battery(u8, bool),
    /// How busy these are, as soon as that's known.
    Processor(Option<u8>, [Option<f32>; MOMENTS]),
    Memory(Option<u8>),
    /// What comes in and goes out each second.
    Network(Option<(u64, u64)>),
}

impl Pinned {
    fn wide(&self) -> f32 {
        match self {
            // digits are a little wider than what's between them
            Self::Time(words) => 30.0 + 8.0 * words.chars().count() as f32,
            Self::Day(words) => 32.0 + 7.0 * words.chars().count() as f32,
            Self::Weather(_) => 84.0,
            Self::Battery(..) => 92.0,
            // the same for all numbers, so it stays in place
            Self::Processor(..) => 122.0,
            Self::Memory(_) => 84.0,
            Self::Network(_) => 102.0,
        }
    }
}

/// What's known about a song, an album or an artist.
#[derive(Clone, Debug)]
pub struct StatsFace {
    pub size: places::Stats,
    pub sheet: Option<Arc<Sheet>>,
    pub picture: Option<Arc<Picture>>,
    /// The same blurred.
    pub soft: Option<Arc<Picture>>,
    /// And once more, fading away to both sides.
    pub faded: Option<Arc<Picture>>,
    /// Those beside its lines, by where they're from.
    pub icons: Vec<(String, Arc<Picture>)>,
    /// Nobody answered yet.
    pub looks: bool,
}

impl PartialEq for StatsFace {
    fn eq(&self, other: &Self) -> bool {
        let same = match (&self.sheet, &other.sheet) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_some() == b.is_some(),
        };
        same && (self.size, self.looks) == (other.size, other.looks)
            && self.picture.is_some() == other.picture.is_some()
            && self.icons.len() == other.icons.len()
    }
}

/// On both sides of a name that's alone on its island.
pub const NAMED: f32 = 16.0;
/// How wide its island can get.
pub const NAME: f32 = 220.0;
/// Where the microphone is on the island of a call.
pub const TALKS: (f32, f32) = (38.0, 62.0);
/// Where the title of the next song starts there.
const COMES: f32 = 46.0;

/// Something that's going on besides what's in the middle.
#[derive(Clone, Debug, PartialEq)]
pub enum Second {
    /// What it is comes from `playing`.
    Song,
    Timer(Face),
    Task(TaskFace, Option<Emblem>),
    Call(CallFace),
    /// What a song is called while it's already being sung: the words, how wide
    /// they are and how far they've gone.
    Name(String, f32, f32),
    /// A new version is here and only needs a restart.
    Restart,
    /// It's always there.
    Always(Pinned),
    /// The song after this one, and how wide its title is.
    Next(Coming, f32),
}

impl Second {
    /// How wide its island is.
    pub fn wide(&self) -> f32 {
        match self {
            Self::Name(_, wide, _) => (wide + 2.0 * NAMED).clamp(72.0, NAME),
            Self::Restart => SIGN,
            // digits are a little wider than what's between them
            Self::Call(c) => TALKS.1 + 18.0 + 8.0 * c.task.text.chars().count() as f32,
            Self::Always(p) => p.wide(),
            Self::Next(_, wide) => (wide + COMES + 18.0).clamp(104.0, NAME),
            _ => SIDE,
        }
    }
}

/// The same with a line of its own.
#[derive(Clone, Debug, PartialEq)]
pub struct Going {
    pub what: Second,
    pub title: String,
    pub about: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Playing {
    pub what: Song,
    /// Seconds into the song and the part of the bar that's filled, 0 to 1.
    pub position: f32,
    pub part: f32,
    /// What's left of it, and what's at the end of its progress.
    pub left: String,
    pub end: String,
    pub bars: Vec<f32>,
    pub wave: Vec<f32>,
    /// The title on the small island, and the title and artist on the large one,
    /// when they're too long and glide.
    pub slides: [Option<Slide>; 3],
    /// Fades in the title and cover of a new song.
    pub fresh: f32,
    pub badge: Option<Badge>,
    /// What it's called on the small island.
    pub name: String,
    /// Of its cover, and how far that has turned.
    pub shape: Shape,
    pub turned: f32,
}

/// The lines of a song around the one that's sung.
#[derive(Clone, Debug, PartialEq)]
pub struct Verse {
    pub lines: Vec<String>,
    /// How far each is from where it's sung: the first one, and the rest below.
    pub from: f32,
    /// Which of them is sung.
    pub now: usize,
    /// How many letters of the one that's sung are, if that's known.
    pub sung: Option<f32>,
    /// Which letters are the word right now, and how far it has popped up.
    pub word: Option<(usize, usize, f32)>,
    /// How far along that line is.
    pub along: f32,
    pub how: Sung,
}

impl Verse {
    pub fn new(l: &Lyrics, m: Moment, how: Sung) -> Self {
        let first = m.at.floor();
        let line = |i: usize| {
            let i = first as isize + i as isize;
            usize::try_from(i).map_or(String::new(), |i| l.words(i).to_owned())
        };
        // nobody has to know when each word comes
        let how = if l.has_beats() { how } else { Sung::Line };
        let known = how != Sung::Line;
        Self {
            lines: (0..3).map(line).collect(),
            from: step(first - m.at, 40.0),
            now: (m.at.ceil() - first) as usize,
            sung: m.sung.filter(|_| known).map(|s| step(s, 10.0)),
            word: m.word.filter(|_| how == Sung::One).map(|(a, b, t)| {
                let up = (t / 0.11).clamp(0.0, 1.0);
                (a, b, step(up, 12.0))
            }),
            along: if m.sung.is_some() && known { 0.0 } else { step(m.along, 240.0) },
            how,
        }
    }

    /// Each line with how far it is from its place, and whether it's sung.
    fn around(&self) -> impl Iterator<Item = (&str, f32, bool)> {
        let from = |i: usize| self.from + i as f32;
        self.lines.iter().enumerate().map(move |(i, l)| (l.as_str(), from(i), i == self.now))
    }
}

/// The big player, apart from what the small one has as well.
#[derive(Clone, Debug, PartialEq)]
pub struct LargeFace {
    pub layout: Layout,
    /// All the words, once they're known, or why there are none.
    pub verses: Option<Arc<Verses>>,
    pub why: &'static str,
    /// The line that's sung, on its way from the last, and how many of its letters are.
    pub at: f32,
    pub now: Option<usize>,
    pub sung: Option<f32>,
    /// How much of what's called out behind the lines around it is out.
    pub calls: Vec<(usize, f32)>,
    /// How far someone looks ahead or back, and whether they do.
    pub looks: f32,
    pub browses: bool,
    /// The line the pointer is on.
    pub over: Option<usize>,
    /// What comes next.
    pub then: Option<String>,
}

/// Something that's called out behind the words, or about to be.
#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub words: String,
    /// How much of it shows, and how many of its letters are out.
    pub seen: f32,
    pub sung: f32,
}

/// The words of the song right now, the way each place has them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Voices {
    pub player: Option<Verse>,
    pub small: Option<Verse>,
    pub call: Option<Call>,
    /// How far there's room for that, and for how many letters, if the song has any.
    pub open: Option<(f32, usize)>,
}

impl Voices {
    /// Without `motion` they go from line to line and word to word, with nothing
    /// in between.
    pub fn at(h: &Heard, time: f64, s: &Settings, motion: bool) -> Self {
        let how = s.sung;
        let verse = |l: &Lyrics| {
            let m = l.moment(time);
            if motion {
                return Some(Verse::new(l, m, how));
            }
            let sung = m.sung.map(|n| m.word.map_or(n, |(_, to, _)| to as f32));
            let word = m.word.map(|(a, b, _)| (a, b, 9.0));
            Some(Verse::new(l, Moment { at: m.at.ceil(), sung, word, ..m }, how))
        };
        let place = h.called(time);
        let call = place.and_then(|p| p.call).map(|c| {
            let words = h.small.echoes[c.which].line.words.clone();
            let all = words.chars().count() as f32;
            let whole = |v: f32, all: f32| if motion || v <= 0.0 { v } else { all };
            Call {
                words,
                seen: step(whole(c.seen, 1.0), 30.0),
                sung: step(whole(c.sung, all), 10.0),
            }
        });
        let open = place.map(|p| Self::room(p, motion));
        Self { player: verse(&h.player.words), small: verse(&h.small.words), call, open }
    }

    pub fn room(p: Place, motion: bool) -> (f32, usize) {
        (if motion { step(p.open, 60.0) } else { p.open.ceil() }, p.letters)
    }
}

/// Rounded to that many steps, as finer ones only draw the same again.
pub fn step(v: f32, steps: f32) -> f32 {
    (v * steps).round() / steps
}

/// How a verse is laid out.
#[derive(Clone, Copy, PartialEq)]
enum Rows {
    /// Only the line that's sung.
    One,
    /// The next one is below it.
    Two { centred: bool },
}

/// The icon of the app that plays, on the corner of the cover.
#[derive(Clone, Debug)]
pub struct Badge {
    pub picture: Arc<Picture>,
    pub seen: f32,
}

impl PartialEq for Badge {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.picture, &other.picture) && self.seen == other.seen
    }
}

/// An app with a volume of its own.
#[derive(Clone, Debug)]
pub struct AppFace {
    pub name: String,
    pub picture: Option<Arc<Picture>>,
    pub volume: Volume,
}

impl PartialEq for AppFace {
    fn eq(&self, other: &Self) -> bool {
        (&self.name, self.volume) == (&other.name, other.volume)
            && self.picture.is_some() == other.picture.is_some()
    }
}

/// The page about GitHub.
#[derive(Clone, Debug, PartialEq)]
pub struct HubFace {
    pub size: Hub,
    /// The icon and name of each repository, and whether it's the one that's looked at
    /// if there is one.
    pub repos: Vec<(Option<Emblem>, String, Option<bool>)>,
    pub head: String,
    pub rows: Vec<HubRow>,
    pub side: Option<HubSide>,
    /// What it says as long as there's nothing to show.
    pub empty: [&'static str; 2],
}

/// What something on GitHub is, which looks the same wherever it's said.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum What {
    #[default]
    Nothing,
    /// How it stands, if that's known, and whether it's only a draft.
    Pull(Option<Stand>, bool),
    Commit,
    Branch,
    /// All that a pull request changes, and what was said about it.
    Changes,
    Words,
    Actions,
}

impl What {
    fn paint(self) -> Paint {
        match self {
            Self::Pull(Some(Stand::Open), false) => GREEN,
            Self::Pull(Some(Stand::Merged), _) => MERGED,
            Self::Pull(Some(Stand::Closed), _) => RED,
            Self::Commit | Self::Branch => RAIN,
            _ => QUIET,
        }
    }
}

/// A pull request, or a branch someone pushed to.
#[derive(Clone, Debug, PartialEq)]
pub struct HubRow {
    pub what: What,
    pub by: Option<Emblem>,
    pub name: String,
    pub title: String,
    pub about: String,
    /// It waits for you.
    pub yours: bool,
    pub run: Run,
    pub part: f32,
    /// How many checks are done, or how long ago it was.
    pub count: String,
    /// Those that are new and gone, if there's room for them.
    pub lines: Option<(u64, u64)>,
    pub people: Vec<Emblem>,
}

/// One of the repositories, next to the lines on the big island.
#[derive(Clone, Debug, PartialEq)]
pub struct HubSide {
    pub icon: Option<Emblem>,
    pub name: String,
    pub whose: String,
    pub version: Option<String>,
    pub branches: Vec<HubBranch>,
    /// Open pull requests and issues, and stars.
    pub counts: [u64; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct HubBranch {
    pub by: Option<Emblem>,
    pub person: String,
    pub name: String,
    pub words: String,
    pub run: Run,
    pub when: String,
}

impl HubFace {
    fn emblems(&self) -> impl Iterator<Item = &Emblem> {
        let rows = self.rows.iter().flat_map(|r| r.by.iter().chain(&r.people));
        let side = self.side.iter();
        let side =
            side.flat_map(|s| s.icon.iter().chain(s.branches.iter().filter_map(|b| b.by.as_ref())));
        self.repos.iter().filter_map(|(e, ..)| e.as_ref()).chain(rows).chain(side)
    }
}

/// How far something is that someone can do on GitHub.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    #[default]
    Usual,
    /// Whether they're sure.
    Sure,
    Busy,
    No,
}

/// Something on that page looked at more closely.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InsideFace {
    pub size: Inside,
    pub by: Option<Emblem>,
    pub name: String,
    pub title: String,
    /// What it is, in its colour.
    pub what: What,
    pub label: String,
    pub about: String,
    pub lines: (u64, u64),
    pub checks: Run,
    pub rows: Vec<CommitFace>,
    pub leaves: Vec<LeafFace>,
    pub steps: Vec<StepFace>,
    /// The pull request on the right, and how far that's folded from 0 to 1.
    pub pull: (What, String),
    pub fold: f32,
    pub talk: Option<TalkFace>,
    /// Where the list is, from 0 to 1, if there's more of it.
    pub at: Option<(f32, f32)>,
    pub sheet: Option<CodeFace>,
    pub person: Option<PersonFace>,
    /// What to do with it, and how far that is.
    pub acts: Vec<(&'static str, Stage)>,
    pub dye: Dye,
    pub beside: Beside,
    /// What it says as long as there's nothing to show.
    pub empty: [&'static str; 2],
}

impl InsideFace {
    fn emblems(&self) -> impl Iterator<Item = &Emblem> {
        let rows = self.rows.iter().filter_map(|r| r.by.as_ref());
        let talk = self.talk.iter().flat_map(|t| &t.blocks).filter_map(|b| b.by.as_ref());
        self.by.iter().chain(rows).chain(talk)
    }
}

/// A commit, all of the changes, or what Actions did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CommitFace {
    /// Its sign, if there's nobody to show.
    pub what: What,
    pub by: Option<Emblem>,
    pub name: String,
    pub run: Run,
    pub idle: bool,
    pub words: String,
    pub about: String,
    pub when: String,
    /// The pull request it came with, or how long it took.
    pub foot: String,
    pub pull: bool,
    pub lines: (u64, u64),
}

/// A job, which can be open, or one of its steps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepFace {
    pub name: String,
    pub run: Run,
    pub idle: bool,
    pub when: String,
    pub open: Option<bool>,
}

/// What was said that's in sight.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TalkFace {
    pub blocks: Vec<BlockFace>,
    pub at: Option<(f32, f32)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlockFace {
    pub block: Block,
    /// From the top of what's in sight.
    pub top: f32,
    pub high: f32,
    pub by: Option<Emblem>,
    pub when: String,
}

/// A file or a folder.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LeafFace {
    pub deep: usize,
    pub name: String,
    pub fate: Option<Fate>,
    pub lines: (u64, u64),
    /// It's the one next to the list.
    pub on: bool,
}

/// The lines of a file that are in sight.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CodeFace {
    pub name: String,
    pub folders: String,
    pub lines: (u64, u64),
    pub rows: Vec<CodeRow>,
    /// How much of the first one is scrolled away.
    pub gone: f32,
    /// How many letters the longest number has, or none without any.
    pub digits: usize,
    pub at: Option<(f32, f32)>,
    pub empty: &'static str,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CodeRow {
    pub side: diff::Side,
    /// Which line it is, unless it's the rest of the one above.
    pub number: Option<usize>,
    /// The places from the left, and what's there.
    pub pieces: Vec<(usize, Token, String)>,
    pub marked: Option<(usize, usize)>,
}

impl CodeRow {
    /// As much of a row as fits, in pieces of one colour each.
    pub fn of(rows: &[diff::Row], cut: &diff::Cut, colours: bool) -> Self {
        let r = &rows[cut.row];
        let place = |to: usize| r.text[cut.from..to].iter().map(|c| diff::wide(*c)).sum();
        let ends = r.tokens.iter().skip(1).map(|(at, _)| *at).chain([r.text.len()]);
        let all: Vec<_> = match colours && !r.tokens.is_empty() {
            true => r.tokens.iter().zip(ends).map(|((at, t), end)| (*at, end, *t)).collect(),
            false => vec![(0, r.text.len(), Token::Plain)],
        };
        let pieces = all.into_iter().filter_map(|(from, to, token)| {
            let (from, to) = (from.max(cut.from), to.min(cut.to));
            let words: String = r.text.get(from..to)?.iter().collect();
            (!words.trim().is_empty()).then(|| (place(from), token, words))
        });
        let (first, last) = (r.marked.start.max(cut.from), r.marked.end.min(cut.to));
        Self {
            side: r.side,
            number: (cut.from == 0 && r.number > 0).then_some(r.number),
            pieces: pieces.collect(),
            marked: (first < last).then(|| (place(first), place(last))),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PersonFace {
    pub login: String,
    pub about: String,
    pub counts: [u64; 2],
    pub since: String,
}

/// The icon of whoever something is from.
#[derive(Clone, Debug)]
pub enum Emblem {
    Mark(Mark),
    Picture(Arc<Picture>),
}

impl PartialEq for Emblem {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Mark(a), Self::Mark(b)) => a.name == b.name,
            (Self::Picture(a), Self::Picture(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Emblem {
    fn picture(&self) -> Option<&Arc<Picture>> {
        if let Self::Picture(p) = self { Some(p) } else { None }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub words: String,
    pub icon: Icon,
    /// Takes the place of the icon, which leaves a dot at its corner.
    pub by: Option<Emblem>,
    /// Where it comes from, at its right end.
    pub from: Option<Source>,
}

/// Such as a repository, and the mark of the site it's on.
#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub name: String,
    pub mark: Option<Mark>,
}

#[derive(Clone, Debug)]
pub enum Icon {
    Battery(Power),
    Microphone,
    Camera,
    Headphones(u8),
    /// Sound comes out of something else.
    Output(Plays),
    Swatch([u8; 3]),
    Link,
    /// A new screenshot, as soon as there's a picture of it.
    Photo(Option<Arc<Picture>>),
    Shelf,
    Look,
    /// Read from the screen.
    Text,
    /// Caps Lock, on or off.
    Caps(bool),
    /// Something another program was busy with went well, or not.
    Ended(bool),
    /// What it just wanted to say.
    Words,
    Clock,
    Update,
    /// This version is new here.
    New,
    Restart,
    Weather(Sky),
}

impl PartialEq for Icon {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Photo(a), Self::Photo(b)) => a.is_some() == b.is_some(),
            (Self::Battery(a), Self::Battery(b)) => a == b,
            (Self::Headphones(a), Self::Headphones(b)) => a == b,
            (Self::Output(a), Self::Output(b)) => a == b,
            (Self::Swatch(a), Self::Swatch(b)) => a == b,
            (Self::Caps(a), Self::Caps(b)) | (Self::Ended(a), Self::Ended(b)) => a == b,
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

/// A question another program waits to have answered.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    pub question: Question,
    pub lines: usize,
    /// How many more come after it.
    pub waiting: usize,
}

impl Asked {
    pub fn size(&self) -> Asking {
        self.question.size(self.lines)
    }
}

/// A file on the shelf up close.
#[derive(Clone, Debug, PartialEq)]
pub struct PeekFace {
    pub name: String,
    pub about: String,
    pub others: bool,
    pub shows: Shows,
}

#[derive(Clone, Debug)]
pub struct File {
    pub name: String,
    pub picture: Option<Arc<Picture>>,
}

impl PartialEq for File {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.picture.is_some() == other.picture.is_some()
    }
}

/// A cover or an artist in a look back, and how much of it is there already.
#[derive(Clone, Debug)]
pub struct Portrait {
    pub face: Likeness,
    pub seen: f32,
}

impl PartialEq for Portrait {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.face.small, &other.face.small) && self.seen == other.seen
    }
}

/// A page of a look back.
#[derive(Clone, Debug, PartialEq)]
pub struct WrapFace {
    pub size: Back,
    pub sheet: Leaf,
    /// `None` while there's too little.
    pub wrap: Option<Arc<Wrap>>,
    pub words: WrapWords,
    /// The pictures of its songs and artists, as far as there are any.
    pub faces: [Vec<Option<Portrait>>; 2],
    /// The page before this one, while it leaves, and whether this one comes after it.
    pub old: Option<Leaf>,
    pub on: bool,
    /// For what's always on the move.
    pub time: f32,
}

/// Its days and hours the way they're written where you live.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WrapWords {
    pub when: String,
    /// The hour and the day with the most music.
    pub hour: String,
    pub day: String,
    /// Below the hours, and below the days of a week.
    pub hours: [String; 4],
    pub days: Vec<String>,
    /// Each of the days, for the race.
    pub each: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShelfFace {
    pub panes: Panes,
    pub files: Vec<File>,
    pub count: usize,
    /// Files are held over the island right now.
    pub dropping: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ClockFace {
    /// What's being typed, or `None` when nobody is.
    pub typed: Option<Typed>,
    /// It was entered but makes no sense.
    pub wrong: bool,
    pub presets: Vec<u32>,
    /// Some run already, and this goes back to them.
    pub back: bool,
}

/// The time the way it's written where you live.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Now {
    pub time: String,
    /// The day in full, and as short as it gets.
    pub date: String,
    pub day: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Controls {
    /// Muted, and who listens.
    pub microphone: Option<(bool, Option<String>)>,
    pub awake: bool,
    /// What sound can come out of, and whether it does.
    pub outputs: Vec<(String, Plays, bool)>,
    pub apps: Vec<AppFace>,
    pub batteries: Vec<(String, u8)>,
}

/// The first run. Everything that glides is a number of places along.
/// An app the guide connects.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkFace {
    pub name: &'static str,
    pub about: &'static str,
    /// From 0 to 1.
    pub on: f32,
    /// It's on this PC.
    pub can: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Guide {
    pub step: Step,
    pub dot: f32,
    pub look: Look,
    pub colours: f32,
    pub levels: [f32; 3],
    pub switches: [f32; 4],
    pub links: [LinkFace; LINKS],
    /// Seconds the strip of music apps has been going by.
    pub drift: f32,
}

/// What the tour says and what it's about, measured from the middle of the
/// screen's upper edge.
#[derive(Clone, Debug, PartialEq)]
pub struct TourFace {
    pub says: (f32, f32),
    pub ring: Area,
    pub seen: f32,
    pub title: String,
    pub words: String,
    pub count: (usize, usize),
    pub last: bool,
    pub over: Option<Press>,
    pub age: f32,
}

impl TourFace {
    /// All of the places it takes up.
    pub fn reach(&self) -> Area {
        let (r, says) = (self.ring, self.says);
        Area {
            left: r.left.min(says.0) - 14.0,
            top: r.top.min(says.1) - 14.0,
            right: r.right.max(says.0 + tour::WIDE) + 14.0,
            bottom: r.bottom.max(says.1 + tour::HIGH) + 14.0,
        }
    }
}

pub struct Texts {
    write: IDWriteFactory,
    pub title: IDWriteTextFormat,
    pub small_title: IDWriteTextFormat,
    /// A line of the big player, and what's called out below it.
    pub verse: IDWriteTextFormat,
    pub call: IDWriteTextFormat,
    pub artist: IDWriteTextFormat,
    pub time: IDWriteTextFormat,
    pub tiny: IDWriteTextFormat,
    pub time_right: IDWriteTextFormat,
    pub time_middle: IDWriteTextFormat,
    /// In the settings: above what belongs together, what a row is for, what it's
    /// set to, and the two ends of a bar.
    pub group: IDWriteTextFormat,
    pub said: IDWriteTextFormat,
    pub value: IDWriteTextFormat,
    pub end: IDWriteTextFormat,
    pub end_right: IDWriteTextFormat,
    pub note: IDWriteTextFormat,
    pub hint: IDWriteTextFormat,
    pub big: IDWriteTextFormat,
    pub huge: IDWriteTextFormat,
    pub label: IDWriteTextFormat,
    /// A line of a song.
    pub number: IDWriteTextFormat,
    pub heading: IDWriteTextFormat,
    /// Goes on in the next line.
    pub long: IDWriteTextFormat,
    /// The same, but smaller, and in letters of the same width.
    pub about: IDWriteTextFormat,
    pub code: IDWriteTextFormat,
    /// A line of it in a change, and its number.
    pub small_code: IDWriteTextFormat,
    /// What letters of the same width are called.
    mono: HSTRING,
    code_number: IDWriteTextFormat,
    pub signs: IDWriteTextFormat,
    pub small_signs: IDWriteTextFormat,
}

/// The cover at the size it's drawn, so it stays sharp.
struct Print {
    cover: u64,
    side: usize,
    bitmap: ID2D1Bitmap,
}

pub struct Ink {
    factory: ID2D1Factory,
    /// What a moving shape's content is cut to. Has to outlive the drawing.
    mask: Option<(ID2D1Layer, Option<ID2D1Geometry>)>,
    prints: [Option<Print>; 2],
    /// The large one, only while the big player shows.
    print: Option<Print>,
    /// Of the song after that.
    coming: Option<Print>,
    /// The song's colours, and how large that picture is.
    flow: [Option<(D2D_SIZE_U, ID2D1Bitmap)>; 2],
    pictures: Vec<(Arc<Picture>, ID2D1Bitmap)>,
    round: ID2D1StrokeStyle,
    /// The marks drawn so far, by name.
    marks: RefCell<HashMap<&'static str, ID2D1PathGeometry>>,
    pub texts: Texts,
    /// How wide a letter of a change is, as all of them are the same.
    letter: f32,
    /// The colour of switches and marks.
    pub accent: Colour,
}

/// What to fill: the first island as it is and as it's bent, the second one, and
/// both in one once they're joined.
pub struct Shapes {
    pub edge: Edge,
    pub mask: ID2D1PathGeometry,
    pub first: ID2D1PathGeometry,
    pub sides: [Option<ID2D1PathGeometry>; 2],
    pub joined: Option<ID2D1PathGeometry>,
}

/// Paints with one brush in one place.
pub struct Pen<'a> {
    pub ink: &'a Ink,
    t: &'a ID2D1RenderTarget,
    brush: ID2D1SolidColorBrush,
    /// How visible everything is right now.
    pub see: f32,
    /// Where the current view is, and how visible all of it is.
    place: Matrix3x2,
    seen: f32,
    age: f32,
}

pub fn rect(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F { left, top, right, bottom }
}

pub fn of(a: Area) -> D2D_RECT_F {
    rect(a.left, a.top, a.right, a.bottom)
}

/// First `inner`, then `o`.
pub fn then(i: Matrix3x2, o: Matrix3x2) -> Matrix3x2 {
    Matrix3x2 {
        m11: i.m11 * o.m11 + i.m12 * o.m21,
        m12: i.m11 * o.m12 + i.m12 * o.m22,
        m21: i.m21 * o.m11 + i.m22 * o.m21,
        m22: i.m21 * o.m12 + i.m22 * o.m22,
        m31: i.m31 * o.m11 + i.m32 * o.m21 + o.m31,
        m32: i.m31 * o.m12 + i.m32 * o.m22 + o.m32,
    }
}

fn outline(factory: &ID2D1Factory, mark: Mark) -> Result<ID2D1PathGeometry> {
    let at = |(x, y): (f32, f32)| Vector2 { x, y };
    unsafe {
        let path = factory.CreatePathGeometry()?;
        let sink = path.Open()?;
        sink.SetFillMode(D2D1_FILL_MODE_WINDING);
        let mut open = false;
        for p in mark.pieces() {
            if open && matches!(p, Piece::Start(_)) {
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            }
            match p {
                Piece::Start(to) => sink.BeginFigure(at(to), D2D1_FIGURE_BEGIN_FILLED),
                Piece::Line(to) => sink.AddLine(at(to)),
                Piece::Curve(a, b, c) => {
                    let (point1, point2, point3) = (at(a), at(b), at(c));
                    sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1, point2, point3 });
                }
                Piece::Arc { size, turned, large, clockwise, to } => {
                    sink.AddArc(&D2D1_ARC_SEGMENT {
                        point: at(to),
                        size: D2D_SIZE_F { width: size.0, height: size.1 },
                        rotationAngle: turned,
                        sweepDirection: if clockwise {
                            D2D1_SWEEP_DIRECTION_CLOCKWISE
                        } else {
                            D2D1_SWEEP_DIRECTION_COUNTER_CLOCKWISE
                        },
                        arcSize: if large { D2D1_ARC_SIZE_LARGE } else { D2D1_ARC_SIZE_SMALL },
                    });
                }
                Piece::Close => sink.EndFigure(D2D1_FIGURE_END_CLOSED),
            }
            open = p != Piece::Close;
        }
        if open {
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        }
        sink.Close()?;
        Ok(path)
    }
}

/// What a timer is called.
pub fn timer_name(face: &Face) -> &str {
    if face.label.is_empty() { "Timer" } else { &face.label }
}

/// Where the title of a task begins, after its ring.
fn before(task: &TaskFace) -> f32 {
    if task.logo.is_some() { 44.0 } else { 40.0 }
}

pub fn stretch(by: f32, x: f32, y: f32) -> Matrix3x2 {
    Matrix3x2 { m11: by, m12: 0.0, m21: 0.0, m22: by, m31: x, m32: y }
}

/// Turned and scaled around a point, then moved down.
fn around(x: f32, y: f32, by: f32, degrees: f32, down: f32) -> Matrix3x2 {
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (c, s) = (cos * by, sin * by);
    Matrix3x2 {
        m11: c,
        m12: s,
        m21: -s,
        m22: c,
        m31: x - x * c + y * s,
        m32: y - x * s - y * c + down,
    }
}

/// Copies pixels to the graphics card.
fn upload(t: &ID2D1RenderTarget, w: u32, h: u32, pixels: &[[u8; 4]]) -> Result<ID2D1Bitmap> {
    let kind = D2D1_BITMAP_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.0,
        dpiY: 96.0,
    };
    let size = D2D_SIZE_U { width: w, height: h };
    unsafe { t.CreateBitmap(size, Some(pixels.as_ptr().cast()), w * 4, &kind) }
}

/// A brush that paints a picture stretched over a place.
fn picture_brush(
    t: &ID2D1RenderTarget,
    bitmap: &ID2D1Bitmap,
    to: Matrix3x2,
    opacity: f32,
) -> Result<ID2D1BitmapBrush> {
    let kind = D2D1_BITMAP_BRUSH_PROPERTIES {
        extendModeX: D2D1_EXTEND_MODE_CLAMP,
        extendModeY: D2D1_EXTEND_MODE_CLAMP,
        interpolationMode: D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
    };
    let how = D2D1_BRUSH_PROPERTIES { opacity, transform: to };
    unsafe { t.CreateBitmapBrush(bitmap, Some(&kind), Some(&how)) }
}

impl Ink {
    pub fn new(factory: &ID2D1Factory) -> Result<Self> {
        unsafe {
            let round = factory.CreateStrokeStyle(
                &D2D1_STROKE_STYLE_PROPERTIES {
                    lineJoin: D2D1_LINE_JOIN_ROUND,
                    startCap: D2D1_CAP_STYLE_ROUND,
                    endCap: D2D1_CAP_STYLE_ROUND,
                    miterLimit: 1.0,
                    ..Default::default()
                },
                None,
            )?;
            let texts = Texts::new()?;
            Ok(Self {
                letter: texts.width(&"0".repeat(40), &texts.small_code)? / 40.0,
                factory: factory.clone(),
                mask: None,
                prints: [None, None],
                print: None,
                coming: None,
                flow: [None, None],
                marks: RefCell::default(),
                pictures: Vec::new(),
                round,
                texts,
                accent: PEACH,
            })
        }
    }

    /// The graphics driver restarted, and took the pictures with it.
    pub fn forget(&mut self) {
        self.mask = None;
        self.prints = [None, None];
        self.print = None;
        self.coming = None;
        self.flow = [None, None];
        self.pictures.clear();
    }

    /// How wide a task is with everything on it.
    pub fn measure_task(&self, task: &TaskFace) -> f32 {
        self.wide(&task.words).min(220.0) + before(task) + 14.0 + self.counter(task) + 1.0
    }

    fn counter(&self, task: &TaskFace) -> f32 {
        // as wide with every digit, so it holds still while it counts
        let text: String =
            task.text.chars().map(|c| if c.is_ascii_digit() { '0' } else { c }).collect();
        (self.texts.width(&text, &self.texts.number).unwrap_or(0.0) + 10.0).max(COUNTER)
    }

    /// How many lines the details of a question take.
    pub fn measure_lines(&self, words: &str) -> usize {
        self.measure_long(words, WIDTH - 44.0)
    }

    fn measure_long(&self, words: &str, wide: f32) -> usize {
        let long = &self.texts.long;
        let lines = |l: IDWriteTextLayout| unsafe {
            l.SetMaxWidth(wide)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            Ok(m.lineCount as usize)
        };
        if words.is_empty() {
            0
        } else {
            self.texts.layout(words, long).and_then(lines).unwrap_or(99)
        }
    }

    /// How many lines something typed takes. None that fit into one count as many.
    pub fn measure_typed(&self, words: &str) -> usize {
        let fits = |w: f32| w <= TYPED;
        if self.texts.width(words, &self.texts.title).is_ok_and(fits) {
            return 1;
        }
        let lines = |l: IDWriteTextLayout| unsafe {
            l.SetMaxWidth(TYPED)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            Ok(m.lineCount as usize)
        };
        self.texts.layout(words, &self.texts.long).and_then(lines).unwrap_or(2).clamp(2, 16)
    }

    /// How many lines words of a page take in a place this wide, just as they are.
    pub fn measure_about(&self, words: &str, wide: f32) -> usize {
        let lines = |l: IDWriteTextLayout| unsafe {
            l.SetMaxWidth(wide)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            Ok(m.lineCount as usize)
        };
        self.texts.layout(words, &self.texts.about).and_then(lines).unwrap_or(3)
    }

    /// How high a piece of what someone wrote is.
    pub fn measure_block(&self, b: &Block, wide: f32) -> f32 {
        let lines = |l: IDWriteTextLayout| unsafe {
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            Ok(m.height)
        };
        match b.shape {
            post::Shape::Rule => 1.0,
            post::Shape::Who => 22.0,
            post::Shape::Fact(_) => 18.0,
            s => {
                let more = if s == post::Shape::Code { 14.0 } else { 0.0 };
                self.texts.block(b, wide).and_then(lines).unwrap_or(17.0) + more
            }
        }
    }

    /// How many lines a description takes.
    pub fn measure_words(&self, words: &str) -> usize {
        let lines = |l: IDWriteTextLayout| unsafe {
            l.SetMaxWidth(WIDTH - 40.0)?;
            let mut m = DWRITE_TEXT_METRICS::default();
            l.GetMetrics(&mut m)?;
            Ok(m.lineCount as usize)
        };
        self.texts.layout(words, &self.texts.long).and_then(lines).unwrap_or(0)
    }

    /// The same for a small line.
    pub fn measure_small(&self, words: &str) -> f32 {
        self.texts.width(words, &self.texts.time).unwrap_or(60.0)
    }

    /// How wide the words on a button are.
    pub fn measure_label(&self, words: &str) -> f32 {
        self.texts.width(words, &self.texts.label).unwrap_or(60.0)
    }

    /// How many lines what was asked and answered in a chat take, and what it asks below that.
    pub fn measure_chat(&self, turn: &TurnFace, large: bool) -> [usize; 3] {
        let (left, right) = Chat { large, ..Chat::default() }.sides();
        let wide = right - left;
        let asked = if turn.asked.is_empty() {
            0
        } else {
            self.measure_about(&turn.asked, wide - 12.0).clamp(1, ASKED + large as usize)
        };
        let asks = turn.offer.as_ref().map(|o| self.measure_long(&o.asks, wide - 4.0));
        let asks = asks.map_or(0, |n| n.clamp(1, ASKS));
        [asked, self.measure_long(&turn.answer, wide - 4.0), asks]
    }

    /// How wide a note is, with its icon.
    pub fn measure_note(&self, n: &Note) -> f32 {
        let from = self.measure_source(n);
        self.wide(&n.words).min(300.0).min(376.0 - from) + from + 64.0
    }

    /// The same for where it comes from, with the room before it.
    fn measure_source(&self, n: &Note) -> f32 {
        let mark = |s: &Source| if s.mark.is_some() { 20.0 } else { 0.0 };
        n.from.as_ref().map_or(0.0, |s| 12.0 + mark(s) + self.wide(&s.name).ceil().min(110.0))
    }

    /// How wide the words of a note are.
    pub fn wide(&self, words: &str) -> f32 {
        self.texts.width(words, &self.texts.small_title).unwrap_or(200.0)
    }

    /// How far from the left code starts, after its numbers.
    fn gutter(&self, digits: usize, beside: Beside) -> f32 {
        let signs = if beside == Beside::Signs && digits > 0 { 2.0 } else { 0.0 };
        12.0 + self.letter * (digits as f32 + signs) + if digits > 0 { 12.0 } else { 0.0 }
    }

    /// How many letters fit in a line of code.
    pub fn places(&self, wide: f32, digits: usize, beside: Beside) -> usize {
        ((wide - self.gutter(digits, beside) - 12.0) / self.letter).max(1.0) as usize
    }

    /// How wide the song's title is on the small and on the large island, and the
    /// artist.
    pub fn measure_song(&self, title: &str, artist: &str) -> [f32; 3] {
        let t = &self.texts;
        [(title, &t.small_title), (title, &t.title), (artist, &t.artist)]
            .map(|(words, format)| t.width(words, format).unwrap_or(0.0).ceil())
    }

    /// All the words of a song, broken into lines that fit when they're this large.
    pub fn verses(&self, s: &Shown, size: f32) -> Verses {
        let measure = |words: &str, call: bool| {
            let format = if call { &self.texts.call } else { &self.texts.verse };
            let ends = self.texts.letters(words, format).unwrap_or_default();
            ends.into_iter().skip(1).collect()
        };
        Verses::new(s, WORDS.right - WORDS.left, size, &measure)
    }

    /// The song's colours, for a place this large with its top left corner at `at`.
    pub fn flow_brush(
        &mut self,
        t: &ID2D1RenderTarget,
        flow: Flow,
        // the island's own, or those beside it
        which: usize,
        (width, height): (f32, f32),
        at: (f32, f32),
        seen: f32,
    ) -> Result<ID2D1BitmapBrush> {
        let (across, down) = Flow::size(width, height);
        let pixels = flow.pixels(width, height, seen);
        let size = D2D_SIZE_U { width: across as u32, height: down as u32 };
        let bitmap = match &self.flow[which] {
            // much cheaper than a new one every time
            Some((s, b)) if *s == size => {
                unsafe { b.CopyFromMemory(None, pixels.as_ptr().cast(), size.width * 4)? };
                b
            }
            _ => {
                let new = upload(t, size.width, size.height, &pixels)?;
                &self.flow[which].insert((size, new)).1
            }
        };
        let to = Matrix3x2 {
            m11: width / across as f32,
            m12: 0.0,
            m21: 0.0,
            m22: height / down as f32,
            m31: at.0,
            m32: at.1,
        };
        picture_brush(t, bitmap, to, 1.0)
    }

    /// The player on its own, in a place that isn't the island.
    pub fn preview(
        &mut self,
        t: &ID2D1RenderTarget,
        place: Matrix3x2,
        seen: f32,
        scene: &Scene,
    ) -> Result<()> {
        let Some(p) = &scene.playing else { return Ok(()) };
        self.print(t, p, place.m11, false)?;
        self.collect(t, scene)?;
        let mut pen = Pen::new(self, t, place, 9.0)?;
        (pen.seen, pen.see) = (seen, seen);
        let l = scene.layout(p);
        pen.player(p, View::Open(Page::Player(l)), scene)?;
        pen.see = seen;
        pen.cover(p, l.cover(), 20.0, 72.0)
    }

    /// The same for the small island.
    pub fn preview_small(
        &mut self,
        t: &ID2D1RenderTarget,
        place: Matrix3x2,
        scene: &Scene,
    ) -> Result<()> {
        let Some(p) = &scene.playing else { return Ok(()) };
        self.print(t, p, place.m11, false)?;
        self.collect(t, scene)?;
        let mut pen = Pen::new(self, t, place, 9.0)?;
        pen.song(p, scene)?;
        let cover = scene.small.of(Thing::Cover);
        cover.map_or(Ok(()), |(x, _)| pen.cover(p, x, 6.0, 28.0))
    }

    /// Only the words of a song, for the settings.
    pub fn preview_words(
        &mut self,
        t: &ID2D1RenderTarget,
        place: Matrix3x2,
        r: D2D_RECT_F,
        v: &Verse,
    ) -> Result<()> {
        Pen::new(self, t, place, 9.0)?.verse(v, r, Rows::Two { centred: true }, None)
    }

    /// `world` places units on the screen's pixels, `scale` of them to a unit.
    /// `middle` is the middle of the island in units. `side` is the shape of
    /// the second island while that's out, or of both once they're joined.
    pub fn draw(
        &mut self,
        t: &ID2D1RenderTarget,
        shapes: &Shapes,
        scene: &Scene,
        world: Matrix3x2,
        middle: f32,
    ) -> Result<()> {
        let Shapes { edge, mask: shape, first, sides, joined } = shapes;
        let (edge, hung) = (*edge, edge.hung(scene.pose));
        let moved = |a: Area| Area { left: a.left + middle, right: a.right + middle, ..a };
        // from a place as it hangs from the top
        let turned = |a: Area| moved(edge.turn_area(scene.pose, a));
        self.accent = scene.accent;
        unsafe {
            let brush = t.CreateSolidColorBrush(&solid(full(BLACK)), None)?;
            t.SetTransform(&world);
            let Pose { width, height, gap, .. } = scene.pose;
            let colours = scene.flow.filter(|_| scene.tint > 0.0);
            // the next song has some of its own
            let theirs = scene.second.as_ref().and_then(|s| match s {
                Second::Next(c, _) => Some(c.palette),
                _ => None,
            });
            let alone = sides.iter().enumerate().filter(|_| joined.is_none());
            for (i, side) in alone.filter_map(|(i, s)| Some((i, s.as_ref()?))) {
                match (colours, theirs) {
                    (Some(flow), Some(colours)) if i == 0 && scene.bent.is_none() => {
                        let s = scene.sides[0];
                        let flow = Flow { colours, time: flow.time + 9.0, ..flow };
                        let a = moved(edge.beside(scene.pose, s, 1.0));
                        let (at, see) = ((a.left, a.top), scene.tint * s.clear(scene.pose, edge));
                        let brush = self.flow_brush(t, flow, 1, (s.width, s.height), at, see)?;
                        t.FillGeometry(side, &brush, None);
                    }
                    _ => t.FillGeometry(side, &brush, None),
                }
            }
            let whole = joined.as_ref().unwrap_or(first);
            if let Some(mut flow) = colours {
                // painted only once, or its soft edge would get harder
                // joined, they flow on into those beside it
                let long = |s: Side| edge.hung(s.pose(scene.pose)).width / 2.0;
                let [right, left] = scene.sides.map(|s| match joined {
                    Some(_) if s.out() => (s.x + long(s)).max(hung.width / 2.0),
                    _ => hung.width / 2.0,
                });
                let wide = left + right;
                if let (Some(colours), Some(_)) = (theirs, joined)
                    && right > width / 2.0
                    && !edge.sideways()
                {
                    // in the middle of the neck between them
                    let s = scene.sides[0];
                    let meet = left + (width / 2.0 + s.x - s.width / 2.0) / 2.0;
                    flow.then = Some(Meeting { colours, at: meet / wide, soft: 44.0 / wide });
                }
                let a = match scene.bent {
                    // they spread along with everything else
                    Some(b) => {
                        let (by, low) = b.size();
                        let left = b.at(-left, 0.0).0.min(-hung.width / 2.0 * by);
                        let high = (gap + hung.height) * low.max(1.0) + 8.0;
                        Area::new(left, 0.0, b.at(right, 0.0).0, high)
                    }
                    None => Area::new(-left, gap, right, gap + hung.height),
                };
                let a = turned(a);
                let (at, size) = ((a.left, a.top), (a.right - a.left, a.bottom - a.top));
                let brush = self.flow_brush(t, flow, 0, size, at, scene.tint)?;
                t.FillGeometry(whole, &brush, None);
            } else {
                t.FillGeometry(whole, &brush, None);
            }
            // the bare lip and the small island fill up, pages have other things to say
            let (part, strong) = scene.load;
            let strong = strong * (1.0 - (height - 46.0) / 30.0).clamp(0.0, 1.0);
            if strong > 0.0 && scene.bent.is_none() {
                let out = scene.pose.shoulder.max(0.0);
                let half = hung.width / 2.0 + out;
                let all = turned(Area::new(-half, 0.0, half, gap + hung.height + 1.0));
                fill_up(t, &first.cast()?, all, part, strong)?;
            }
            let (seen, on) = scene.handle;
            let left = scene.bent.map_or(1.0, |b| b.seen());
            if seen * left > 0.0 {
                let bottom = gap + hung.height;
                let bottom = scene.bent.map_or(bottom, |b| b.at(0.0, bottom).1);
                let top = bottom + BELOW - 4.0 * (1.0 - seen);
                let (wide, high) = (HANDLE.0 + 6.0 * on, HANDLE.1);
                let paint = |c: Paint, r: D2D_RECT_F, round: f32| -> Result<()> {
                    let brush = t.CreateSolidColorBrush(&solid(c), None)?;
                    let r = D2D1_ROUNDED_RECT { rect: r, radiusX: round, radiusY: round };
                    t.FillRoundedRectangle(&r, &brush);
                    Ok(())
                };
                let around = |x: f32, a: f32, b: f32| {
                    let a = turned(Area::new(-x, top + a, x, top + b));
                    rect(a.left, a.top, a.right, a.bottom)
                };
                // too faint to see, but clicks don't fall through it
                paint([0.0, 0.0, 0.0, 0.012], around(wide / 2.0 + 8.0, -BELOW, high + 5.0), 6.0)?;
                paint(thin(full(BLACK), seen * left), around(wide / 2.0, 0.0, high), high / 2.0)?;
                let line = thin(WHITE, (0.5 + 0.4 * on) * seen * left);
                let half = wide / 2.0 - 12.0;
                paint(line, around(half, high / 2.0 - 1.75, high / 2.0 + 1.75), 1.75)?;
            }
            let bare = scene.seen.iter().chain(&scene.dots).all(|s| *s <= 0.0);
            let bare = bare && scene.tour.is_none();
            if bare && sides.iter().all(Option::is_none) {
                return Ok(());
            }
            if let Some(p) = &scene.playing {
                self.print(t, p, world.m11, scene.seen[21] > 0.0)?;
            }
            if let Some(Second::Next(Coming { cover: Some(cover), .. }, _)) = &scene.second {
                reprint(&mut self.coming, t, cover, 28.0 * world.m11)?;
            }
            self.collect(t, scene)?;
            if scene.bent.is_none() {
                self.behind(t, &first.cast()?, scene, middle)?;
            }
            t.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            // what's written gets squashed as well, and soon can't be read
            let (world, clear) = match scene.bent {
                Some(b) => {
                    let ((wide, low), rise) = (b.size(), b.rise());
                    let squash = |x: f32, y: f32| {
                        let (along, deep) = edge.back(scene.pose, (x - middle, y));
                        let to = (along * wide, (deep - rise) * low);
                        let (x, y) = edge.turn(scene.pose, to);
                        (x + middle, y)
                    };
                    let (o, x, y) = (squash(0.0, 0.0), squash(1.0, 0.0), squash(0.0, 1.0));
                    let to = Matrix3x2 {
                        m11: x.0 - o.0,
                        m12: 0.0,
                        m21: 0.0,
                        m22: y.1 - o.1,
                        m31: o.0,
                        m32: o.1,
                    };
                    (then(to, world), b.seen())
                }
                None => (world, 1.0),
            };
            if clear <= 0.0 && scene.tour.is_none() {
                return Ok(());
            }
            t.SetTransform(&world);
            self.mask = None;
            if scene.moving || scene.bent.is_some() {
                self.mask = Some((t.CreateLayer(None)?, Some(shape.cast()?)));
            }
            // only what's inside these bounds gets wiped the next time
            let bounds = rect(middle - width / 2.0, gap, middle + width / 2.0, gap + height);
            t.PushAxisAlignedClip(&bounds, D2D1_ANTIALIAS_MODE_ALIASED);
            if let Some((layer, shape)) = &self.mask {
                let mut mask = D2D1_LAYER_PARAMETERS {
                    contentBounds: rect(-1e6, -1e6, 1e6, 1e6),
                    geometricMask: ManuallyDrop::new(shape.clone()),
                    maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
                    maskTransform: stretch(1.0, 0.0, 0.0),
                    opacity: clear,
                    ..Default::default()
                };
                t.PushLayer(&mask, layer);
                ManuallyDrop::drop(&mut mask.geometricMask);
            }
            let mut pen = Pen { ink: self, t, brush, see: 1.0, place: world, seen: 1.0, age: 9.0 };
            let done = pen.contents(scene, world, middle);
            t.SetTransform(&world);
            if self.mask.is_some() {
                t.PopLayer();
            }
            t.PopAxisAlignedClip();
            done?;
            for (i, second) in [&scene.second, &scene.left].into_iter().enumerate() {
                let (Some(second), true) = (second, sides[i].is_some()) else { continue };
                let (side, sign) = (scene.sides[i], if i == 0 { 1.0 } else { -1.0 });
                let (a, width) = (moved(edge.beside(scene.pose, side, sign)), side.width);
                let bounds = rect(a.left, a.top, a.right, a.bottom);
                t.PushAxisAlignedClip(&bounds, D2D1_ANTIALIAS_MODE_ALIASED);
                let brush = t.CreateSolidColorBrush(&solid(WHITE), None)?;
                // arrives as it gets clear of the first one
                let read = clear;
                let see = side.clear(scene.pose, edge) * read;
                let place = then(stretch(1.0, a.left, a.middle().1 - 20.0), world);
                t.SetTransform(&place);
                let mut pen = Pen { ink: self, t, brush, see, place, seen: see, age: 9.0 };
                let done = match second {
                    Second::Timer(face) => pen.small_timer(face, width),
                    Second::Task(task, by) => pen.small_task(task, by.as_ref(), width),
                    Second::Song => pen.small_song(scene, width),
                    Second::Call(c) => pen.small_call(c, width),
                    Second::Restart => {
                        pen.sign(sign::RESTART, true, GREEN, width / 2.0, 20.0);
                        Ok(())
                    }
                    Second::Always(p) => {
                        pen.pinned(p, width);
                        Ok(())
                    }
                    Second::Next(c, _) => pen.coming(c, width),
                    Second::Name(name, wide, gone) => {
                        let r = rect(NAMED, 10.0, width - NAMED, 30.0);
                        let slide = (*wide > r.right - r.left).then_some((*wide, *gone));
                        let slide = slide.map(|(wide, gone)| Slide { wide, gone });
                        pen.name(name, &pen.ink.texts.small_title, WHITE, r, slide)
                    }
                };
                t.SetTransform(&world);
                t.PopAxisAlignedClip();
                done?;
            }
            if let Some(f) = &scene.tour {
                let brush = t.CreateSolidColorBrush(&solid(WHITE), None)?;
                let place = then(stretch(1.0, middle, 0.0), world);
                t.SetTransform(&place);
                let (see, seen, age) = (f.seen, f.seen, f.age);
                let done = Pen { ink: self, t, brush, see, place, seen, age }.tour(f);
                t.SetTransform(&world);
                done?;
            }
            Ok(())
        }
    }

    /// The small pictures of files, as long as they're on show.
    /// The picture of an artist behind their page. It reaches into every corner of
    /// the island, blurred where it ends, and fades into the colours below.
    fn behind(
        &self,
        t: &ID2D1RenderTarget,
        shape: &ID2D1Geometry,
        scene: &Scene,
        middle: f32,
    ) -> Result<()> {
        let seen = |view: View| {
            let slot = view.slot();
            (scene.seen[slot], if scene.view.slot() == slot { scene.age } else { 9.0 })
        };
        let page = scene.stats.as_ref().filter(|f| f.size.kind == Sort::Artist);
        if let Some(f) = page.filter(|f| f.sheet.is_some()) {
            let (see, age) = seen(View::Open(Page::Stats(f.size)));
            let see = see * ease(DECEL, (age / LETTERS).min(1.0));
            let zoom = 1.0 + (places::Fit::of(PAGE).zoom - 1.0) * scene.big;
            let all = [&f.faded, &f.soft].map(Option::as_ref);
            return self.portrait(t, shape, scene, middle, (all, see, f.size.from, zoom, 0.0));
        }
        // the artist someone listened to most, behind all of them
        let Some(f) = &scene.wrap else { return Ok(()) };
        let (see, age) = seen(View::Open(Page::Wrap(f.size)));
        let there = match (f.sheet, f.old) {
            (Leaf::Artists, _) => ease(DECEL, ((age - 0.08) / 0.6).clamp(0.0, 1.0)),
            (_, Some(Leaf::Artists)) => 1.0 - (age / 0.3).min(1.0),
            _ => 0.0,
        };
        let Some(Some(p)) = f.faces[1].first() else { return Ok(()) };
        let zoom = 1.0 + (places::Fit::of(places::BACK).zoom - 1.0) * scene.big;
        let all = [&p.face.large, &p.face.soft].map(Option::as_ref);
        self.portrait(t, shape, scene, middle, (all, see * there * p.seen, 0.0, zoom, 0.34))
    }

    /// Somebody across the top of the island: the picture that fades to both sides and the
    /// blurred one, how much of it is seen, how far the page is down, how large it is, and
    /// how much darker than usual.
    fn portrait(
        &self,
        t: &ID2D1RenderTarget,
        shape: &ID2D1Geometry,
        scene: &Scene,
        middle: f32,
        (all, see, from, zoom, dark): ([Option<&Arc<Picture>>; 2], f32, f32, f32, f32),
    ) -> Result<()> {
        let kept = |p: Option<&Arc<Picture>>| {
            let p = p?;
            self.pictures.iter().find(|(o, _)| Arc::ptr_eq(o, p))
        };
        let (Some((p, sharp)), Some((q, soft))) = (kept(all[0]), kept(all[1])) else {
            return Ok(());
        };
        if see <= 0.0 {
            return Ok(());
        }
        let Pose { width, gap, .. } = scene.pose;
        let foot = (BANNER - from).max(STRIP);
        let part = ((BANNER - foot) / (BANNER - STRIP)).clamp(0.0, 1.0);
        let (foot, high) = (foot * zoom, BANNER * zoom);
        // faces are in the upper half
        let tall = p.height as f32 * width / p.width.max(1) as f32;
        let up = (tall - high).max(0.0) * 0.3 + high - foot;
        let to =
            |p: &Picture| stretch(width / p.width.max(1) as f32, middle - width / 2.0, gap - up);
        let mix = |a: f32, b: f32| a + (b - a) * part;
        let down = |c: Paint, stops: [(f32, f32); 4]| -> Result<ID2D1LinearGradientBrush> {
            let stops = stops.map(|(position, much)| D2D1_GRADIENT_STOP {
                position,
                color: solid(thin(c, much * see)),
            });
            let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                startPoint: Vector2 { x: 0.0, y: gap },
                endPoint: Vector2 { x: 0.0, y: gap + foot + mix(34.0, 4.0) * zoom },
            };
            unsafe {
                let (gamma, clamp) = (D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP);
                let stops = t.CreateGradientStopCollection(&stops, gamma, clamp)?;
                t.CreateLinearGradientBrush(&ends, None, &stops)
            }
        };
        let fades = [(0.0, 1.0), (0.3, 1.0), (0.65, mix(0.6, 0.95)), (1.0, 0.0)];
        let fades = down(WHITE, fades)?;
        let clear = (1.0 - part * 1.5).max(0.0);
        unsafe {
            t.FillGeometry(shape, &picture_brush(t, soft, to(q), 1.0)?, &fades);
            if clear > 0.0 {
                t.FillGeometry(shape, &picture_brush(t, sharp, to(p), clear)?, &fades);
            }
            // what's written on it can be read on any picture
            let (top, upper) = (mix(0.2, 0.4) + dark, mix(0.1, 0.4) + dark);
            let shade = [(0.0, top), (0.3, upper), (0.7, 0.4 + dark / 2.0), (1.0, 0.0)];
            t.FillGeometry(shape, &down(full(BLACK), shade)?, None);
        }
        Ok(())
    }

    fn collect(&mut self, t: &ID2D1RenderTarget, scene: &Scene) -> Result<()> {
        let note = scene.note.as_ref().and_then(|n| match &n.icon {
            Icon::Photo(p) => p.as_ref(),
            _ => None,
        });
        let files = scene.shelf.iter().flat_map(|s| &s.files).filter_map(|f| f.picture.as_ref());
        let badge = scene.playing.as_ref().and_then(|p| p.badge.as_ref()).map(|b| &b.picture);
        let apps = scene.controls.iter().flat_map(|c| &c.apps).chain(&scene.own);
        let apps = apps.filter_map(|a| a.picture.as_ref());
        let by = [scene.note.as_ref().and_then(|n| n.by.as_ref()), scene.task_by.as_ref()];
        let call = scene.call.as_ref().and_then(|c| c.by.as_ref());
        let by = by.into_iter().chain([scene.asked_by.as_ref(), call]).flatten();
        let more = scene.going.iter().map(|g| &g.what).chain(&scene.second).chain(&scene.left);
        let more = more.filter_map(|s| match s {
            Second::Task(_, by) | Second::Call(CallFace { by, .. }) => by.as_ref(),
            _ => None,
        });
        let chat = scene.chat.iter().filter_map(|c| c.by.as_ref());
        let hub = scene.hub.iter().flat_map(HubFace::emblems);
        let inside = scene.inside.iter().flat_map(InsideFace::emblems);
        let slip = scene.slip.iter().filter_map(|s| s.by.as_ref());
        let by = by.chain(slip);
        let by = by.chain(chat).chain(more).chain(hub).chain(inside).filter_map(Emblem::picture);
        let page = scene.stats.iter().flat_map(|s| {
            s.picture.iter().chain(&s.soft).chain(&s.faded).chain(s.icons.iter().map(|(_, p)| p))
        });
        let rows = scene.board.iter().flat_map(|b| &b.rows).filter_map(|r| match &r.icon {
            RowIcon::Photo(p) => p.as_ref(),
            _ => None,
        });
        let faces = scene.wrap.iter().flat_map(|w| w.faces.iter().flatten().flatten());
        let faces = faces.flat_map(|p| p.face.all());
        let maps = scene.agenda.iter().filter_map(AgendaFace::picture);
        let maps = maps.chain(scene.event.iter().filter_map(EventFace::picture));
        let peek = scene.peek.iter().filter_map(|p| p.shows.picture());
        let files = files.chain(peek).chain(page).chain(rows).chain(faces).chain(maps);
        let want: Vec<_> = files.chain(note).chain(badge).chain(apps).chain(by).collect();
        self.keep(t, &want)
    }

    pub fn collect_icons(&mut self, t: &ID2D1RenderTarget, all: &[Option<Emblem>]) -> Result<()> {
        let want: Vec<_> = all.iter().flatten().filter_map(Emblem::picture).collect();
        self.keep(t, &want)
    }

    fn keep(&mut self, t: &ID2D1RenderTarget, want: &[&Arc<Picture>]) -> Result<()> {
        self.pictures.retain(|(p, _)| want.iter().any(|w| Arc::ptr_eq(w, p)));
        for p in want {
            if !self.pictures.iter().any(|(have, _)| Arc::ptr_eq(have, p)) {
                self.pictures.push(((*p).clone(), upload(t, p.width, p.height, &p.pixels)?));
            }
        }
        Ok(())
    }

    /// Makes sure both sizes of the cover are ready.
    fn print(
        &mut self,
        t: &ID2D1RenderTarget,
        playing: &Playing,
        scale: f32,
        large: bool,
    ) -> Result<()> {
        let Some(cover) = &playing.what.cover else { return Ok(()) };
        for (slot, units) in self.prints.iter_mut().zip([28.0, 72.0]) {
            reprint(slot, t, cover, units * scale)?;
        }
        if large {
            reprint(&mut self.print, t, cover, (COVER.right - COVER.left) * scale)?;
        } else {
            self.print = None;
        }
        Ok(())
    }
}

/// Makes sure a cover is ready, this many pixels large.
fn reprint(
    slot: &mut Option<Print>,
    t: &ID2D1RenderTarget,
    cover: &Cover,
    side: f32,
) -> Result<()> {
    let side = (side.round() as usize).clamp(1, cover.side);
    if slot.as_ref().is_none_or(|p| p.cover != cover.id || p.side != side) {
        let (_, pixels) = cover.shrunk(side);
        let bitmap = upload(t, side as u32, side as u32, &pixels)?;
        *slot = Some(Print { cover: cover.id, side, bitmap });
    }
    Ok(())
}

fn solid(c: Paint) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: c[0], g: c[1], b: c[2], a: c[3] }
}

/// Fills a shape green up to `part` of the way, with a brighter edge.
fn fill_up(
    t: &ID2D1RenderTarget,
    shape: &ID2D1Geometry,
    a: Area,
    part: f32,
    strong: f32,
) -> Result<()> {
    /// How long the edge is, and how many strips it's made of.
    const EDGE: f32 = 36.0;
    const STRIPS: usize = 24;
    let end = a.left + (a.right - a.left) * part;
    // at the end all of it is the same
    let last = 1.0 - ((part - 0.9) / 0.1).clamp(0.0, 1.0);
    let step = EDGE / STRIPS as f32;
    let strip = |from: f32, to: f32, by: f32| unsafe {
        let (from, to) = (from.max(a.left), to.min(a.right));
        if to > from {
            let r = rect(from, a.top, to, a.bottom);
            t.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_ALIASED);
            let brush = t.CreateSolidColorBrush(&solid(thin(GREEN, by * strong)), None);
            brush.map(|b| t.FillGeometry(shape, &b, None)).ok();
            t.PopAxisAlignedClip();
        }
    };
    strip(a.left, end - EDGE, 0.44);
    for i in 0..STRIPS {
        let along = (i as f32 + 0.5) / STRIPS as f32;
        let from = end - EDGE + step * i as f32;
        strip(from, from + step, 0.44 + 0.34 * along * along * last);
    }
    Ok(())
}

impl<'a> Pen<'a> {
    /// Outside of the island, for something that opened `age` seconds ago.
    pub fn new(ink: &'a Ink, t: &'a ID2D1RenderTarget, world: Matrix3x2, age: f32) -> Result<Self> {
        unsafe {
            let brush = t.CreateSolidColorBrush(&solid(WHITE), None)?;
            t.SetTransform(&world);
            t.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Self { ink, t, brush, see: 1.0, place: world, seen: 1.0, age })
        }
    }

    pub fn tint(&self) -> Paint {
        full(self.ink.accent)
    }

    /// The colour of a song's bars.
    pub fn bar_tint(&self, how: Bars, song: Colour) -> Paint {
        match how.paint {
            Paint2::Song => full(song),
            Paint2::White => thin(WHITE, 0.92),
            Paint2::Accent => self.tint(),
        }
    }

    /// On or off, up to `right`, with `y` in the middle.
    pub fn switch(&self, on: f32, right: f32, y: f32) {
        let x = right - 32.0;
        self.pill(GROOVE, rect(x, y - 9.0, right, y + 9.0));
        self.pill(thin(self.tint(), on), rect(x, y - 9.0, right, y + 9.0));
        self.dot(full(mix([1.0; 3], BLACK, on)), x + 9.0 + 14.0 * on, y, 6.5);
    }

    /// The one in the settings, where there's more room. Without its colour it has
    /// an edge, so it doesn't only differ by that.
    pub fn large_switch(&self, on: f32, right: f32, y: f32) {
        let r = rect(right - 42.0, y - 11.0, right, y + 11.0);
        self.pill([1.0, 1.0, 1.0, 0.08], r);
        self.line_box(r, 11.0, 1.4, thin(WHITE, 0.55 * (1.0 - on)));
        self.pill(thin(self.tint(), on), r);
        let c = full(mix([1.0; 3], BLACK, on));
        self.dot(c, right - 31.0 + 20.0 * on, y, 6.0 + 1.5 * on);
    }

    /// A small screen with an island on it, around `x`.
    pub fn small_screen(&self, look: Look, x: f32, top: f32) {
        self.rounded([0.0, 0.0, 0.0, 0.5], rect(x - 44.0, top, x + 44.0, top + 44.0), 6.0);
        if look == Look::Edge {
            self.rounded(WHITE, rect(x - 17.0, top, x + 17.0, top + 11.0), 5.0);
            self.rounded(WHITE, rect(x - 17.0, top, x + 17.0, top + 5.0), 0.0);
        } else {
            self.pill(WHITE, rect(x - 17.0, top + 5.0, x + 17.0, top + 16.0));
        }
    }

    /// One of a few, next to each other. The mark is `at` of them along.
    pub fn choices(&self, cells: &[Area], names: &[&str], at: f32, over: impl Fn(usize) -> bool) {
        let (Some(first), Some(last)) = (cells.first(), cells.last()) else { return };
        self.rounded(TILE, rect(first.left, first.top, last.right, last.bottom), 13.0);
        let wide = first.right - first.left;
        let left = first.left + wide * at;
        let mark = rect(left + 3.0, first.top + 3.0, left + wide - 3.0, first.bottom - 3.0);
        self.rounded([1.0, 1.0, 1.0, 0.24], mark, 10.5);
        for (i, (a, words)) in cells.iter().zip(names).enumerate() {
            let near = 1.0 - (at - i as f32).abs().min(1.0);
            let lift: f32 = if over(i) { 0.9 } else { 0.66 };
            self.text(words, &self.ink.texts.label, thin(WHITE, lift.max(near)), of(*a));
        }
    }

    /// A bar to drag along, filled up to `part`.
    pub fn groove(&self, t: Track, part: f32, c: Paint, over: bool) {
        let half = if over { 4.0 } else { 3.0 };
        self.pill(GROOVE, rect(t.left, t.y - half, t.right, t.y + half));
        if part > 0.0 {
            // the round end needs some length to be round
            let to = (t.left + (t.right - t.left) * part).max(t.left + 2.0 * half);
            self.pill(c, rect(t.left, t.y - half, to, t.y + half));
        }
    }

    fn contents(&mut self, scene: &Scene, world: Matrix3x2, middle: f32) -> Result<()> {
        let Pose { width, height, gap, .. } = scene.pose;
        // each view keeps its own size in the middle of the changing shape, and
        // arrives slightly smaller
        let place = |w: f32, h: f32, top: f32, seen: f32| {
            let zoom = 0.92 + 0.08 * seen;
            let x = middle - w / 2.0 + w / 2.0 * (1.0 - zoom);
            then(stretch(zoom, x, top + h / 2.0 * (1.0 - zoom)), world)
        };
        let now = scene.view.slot();
        // the view that's leaving had all its things long ago
        let age = |slot: usize| if slot == now { scene.age } else { 9.0 };
        for (slot, seen) in scene.seen.into_iter().enumerate().filter(|(_, s)| *s > 0.0) {
            self.age = age(slot);
            // pages stay put while others come and go around them
            let top = |h: f32| gap + if h <= 46.0 { (height - h) / 2.0 } else { 0.0 };
            let along = scene.along(slot);
            let at = |s: &mut Self, w: f32, h: f32| {
                let to = aside(world, along);
                let paged = matches!(slot, 7..=12 | 16 | 18..=20 | 22 | 25..=27 | 31);
                if !paged || scene.big <= 0.0 {
                    return s.enter(then(place(w, h, top(h), seen), to), seen);
                }
                // on the big island they are larger, and in its middle
                let high = match scene.view {
                    View::Open(page) if slot == now => page.height(),
                    _ => h,
                };
                let f = places::Fit::of(high);
                let zoom = (1.0 + (f.zoom - 1.0) * scene.big) * (0.92 + 0.08 * seen);
                let y = gap + f.top * scene.big + high * f.zoom / 2.0 * 0.08 * (1.0 - seen);
                let place = then(stretch(zoom, middle - w / 2.0 * zoom, y), world);
                s.enter(then(place, to), seen)
            };
            match slot {
                2 => {
                    at(self, 124.0, 40.0);
                    if let Some(face) = &scene.timer {
                        self.small_timer(face, 124.0)?;
                    }
                }
                3 => {
                    at(self, 304.0, 46.0);
                    self.level(scene)?;
                }
                4 => {
                    if let Some(n) = &scene.note {
                        let wide = self.ink.measure_note(n);
                        at(self, wide, 40.0);
                        self.note(n, wide)?;
                    }
                }
                5 => {
                    at(self, 350.0, 92.0);
                    if let Some(face) = &scene.timer {
                        self.open_timer(face, scene, View::Rang);
                    }
                }
                7 => {
                    at(self, WIDTH, 78.0);
                    let texts = &self.ink.texts;
                    let now = scene.now.clone().unwrap_or_default();
                    self.text(&now.time, &texts.big, WHITE, rect(26.0, 10.0, 210.0, 50.0));
                    self.text(&now.date, &texts.time, GREY, rect(27.0, 47.0, 240.0, 67.0));
                    let words = "Nothing playing";
                    self.text(words, &texts.number, WHITE, rect(210.0, 19.0, 414.0, 41.0));
                    let hint = "Start something in any app";
                    self.text(hint, &texts.time_right, GREY, rect(240.0, 39.0, 414.0, 59.0));
                }
                8 => {
                    if let Some(s) = &scene.shelf {
                        at(self, WIDTH, 142.0);
                        self.shelf(s, scene)?;
                    }
                }
                9 => {
                    if let Some(face) = &scene.timer {
                        let others = scene.timers.len();
                        let page = Page::Running { stopwatch: face.stopwatch, others };
                        at(self, WIDTH, page.height());
                        self.open_timer(face, scene, View::Open(page));
                        self.other_timers(scene, View::Open(page))?;
                    }
                }
                10 => {
                    if let Some(c) = &scene.clock {
                        at(self, WIDTH, 114.0);
                        self.clock(c, scene);
                    }
                }
                11 => {
                    if let Some(c) = &scene.controls {
                        at(self, WIDTH, 150.0);
                        self.controls(c, scene)?;
                    }
                }
                12 => {
                    let page = scene.going_page();
                    at(self, WIDTH, page.height());
                    self.going(scene)?;
                }
                16 => {
                    if let Some(c) = &scene.chat {
                        at(self, WIDTH, Page::Chat(c.size).height());
                        self.chat(c, scene)?;
                    }
                }
                18 => {
                    if let Some(s) = &scene.stats {
                        at(self, WIDTH, places::PAGE);
                        self.stats(s, scene)?;
                    }
                }
                19 => {
                    if let Some(w) = &scene.weather {
                        at(self, WIDTH, Page::Weather(w.size).height());
                        self.weather(w, scene);
                    }
                }
                17 => {
                    let time = if scene.ticks { IDLE } else { 0.0 };
                    let wide = match scene.sky {
                        Some(_) if time > 0.0 => time + MORE,
                        Some(_) => SKY,
                        None => time,
                    };
                    at(self, wide, 34.0);
                    let texts = &self.ink.texts;
                    if let Some(now) = scene.now.as_ref().filter(|_| scene.ticks) {
                        let r = rect(18.0, 0.0, IDLE - 18.0, 34.0);
                        self.text(&now.time, &texts.small_title, WHITE, r);
                        self.text(&now.day, &texts.time_right, GREY, r);
                    }
                    if let Some(s) = &scene.sky {
                        self.sky(Sky::of(s.code), s.day, (wide - 57.0, 17.0), 0.9, 0.0);
                        let r = rect(wide - 44.0, 0.0, wide - 6.0, 34.0);
                        self.text(&s.warm, &texts.small_title, WHITE, r);
                    }
                }
                32 => {
                    if let Some(s) = &scene.slip {
                        at(self, WIDTH, s.size.height());
                        self.slip(s, scene)?;
                    }
                }
                20 => {
                    if let Some(h) = &scene.home {
                        at(self, WIDTH, Page::Home(h.cards).height());
                        self.home(h, scene)?;
                    }
                }
                13 => {
                    if let Some(g) = &scene.guide {
                        at(self, WIDTH, g.step.height());
                        self.guide(g, scene)?;
                    }
                }
                14 => {
                    if let Some(task) = &scene.task {
                        let wide = self.ink.measure_task(task);
                        at(self, wide, 40.0);
                        let words =
                            rect(before(task), 0.0, wide - 14.0 - self.ink.counter(task), 40.0);
                        self.text(&task.words, &self.ink.texts.small_title, WHITE, words);
                        self.small_task(task, scene.task_by.as_ref(), wide)?;
                    }
                }
                22 => {
                    if let Some(b) = &scene.board {
                        at(self, WIDTH, b.board.height());
                        self.board(b, scene)?;
                    }
                }
                23 => {
                    if let Some(c) = &scene.call {
                        let wide = self.ink.measure_task(&c.task);
                        let joins = c.muted.is_none();
                        let wide = wide + if c.stops { SPOKEN } else { 0.0 };
                        let all = wide + if joins { JOIN } else { MUTE };
                        at(self, all, 40.0);
                        let end = wide - 14.0 - self.ink.counter(&c.task);
                        let words = rect(before(&c.task), 0.0, end, 40.0);
                        match &c.hears {
                            Some(h) => {
                                let r = rect(words.left + 2.0, 10.0, end - 4.0, 30.0);
                                self.hears(h, r, WHITE);
                            }
                            None => {
                                let title = &self.ink.texts.small_title;
                                self.text(&c.task.words, title, WHITE, words);
                            }
                        }
                        self.small_task(&c.task, c.by.as_ref(), wide)?;
                        self.call_button(c, View::Call(all, joins), scene);
                    }
                }
                24 => {
                    if let Some(q) = &scene.quick {
                        at(self, WIDTH, q.size.height());
                        self.quick(q, scene)?;
                    }
                }
                26 => {
                    if let Some(h) = &scene.hub {
                        at(self, WIDTH, Page::Hub(h.size).height());
                        self.hub(h, scene)?;
                    }
                }
                27 => {
                    if let Some(i) = &scene.inside {
                        at(self, WIDTH, Page::Inside(i.size).height());
                        self.inside(i, scene);
                    }
                }
                28 => {
                    if let Some(a) = &scene.agenda {
                        at(self, WIDTH, Page::Agenda(a.size).height());
                        self.agenda(a, scene);
                    }
                }
                30 => {
                    if let Some(b) = &scene.busy {
                        at(self, WIDTH, Page::Busy(b.size).height());
                        self.busy(b, scene)?;
                    }
                }
                29 => {
                    if let Some(e) = &scene.event {
                        at(self, WIDTH, Page::Event(e.size).height());
                        self.event(e, scene);
                    }
                }
                31 => {
                    if let Some(p) = &scene.peek {
                        at(self, WIDTH, places::PAGE);
                        self.peek(p, scene)?;
                    }
                }
                25 => {
                    if let Some(w) = &scene.wrap {
                        at(self, WIDTH, places::BACK);
                        self.wrap(w, scene);
                    }
                }
                15 => {
                    if let Some(a) = &scene.asked {
                        at(self, WIDTH, places::asks_height(a.size()));
                        self.question(a, scene)?;
                    }
                }
                _ => {}
            }
        }
        // the pages, wherever their number is
        let pages = scene.seen[6..13]
            .iter()
            .chain([&scene.seen[16], &scene.seen[18]])
            .chain(&scene.seen[19..21])
            .chain([&scene.seen[22], &scene.seen[31]])
            .chain(&scene.seen[25..28]);
        let large = [&scene.seen[21]].into_iter().filter(|_| scene.bigs == Big::Island);
        let pages = pages.chain(large).filter(|_| scene.bigs != Big::Player);
        let tabs = pages.copied().fold(0.0, f32::max);
        if tabs > 0.0 {
            // hangs on to the bottom edge
            let top = gap + height - TABS;
            self.enter(then(stretch(1.0, middle - WIDTH / 2.0, top), world), tabs);
            self.tabs(scene);
        }
        // the big player has one of its own
        if scene.bigs != Big::No && !matches!(scene.view, View::Open(Page::Large(_))) {
            self.enter(then(stretch(1.0, middle - WIDE / 2.0, gap), world), scene.big);
            let c = if scene.over(Button::Smaller) { WHITE } else { thin(WHITE, 0.45) };
            self.corners(places::SMALLER.middle(), false, c);
        }
        self.dots(scene, world, middle);
        self.acts(scene, world, middle);
        if let Some(a) = scene.ring {
            // measured from where the shape ends up, as clicks are
            let wide = match scene.view {
                View::Open(_) if scene.bigs != Big::No => WIDE,
                View::Open(page) => page.width(),
                _ => WIDTH,
            };
            self.enter(then(stretch(1.0, middle - wide / 2.0, gap), world), 1.0);
            let r = rect(a.left - 1.0, a.top - 1.0, a.right + 1.0, a.bottom + 1.0);
            let round = ((a.bottom - a.top) / 2.0 + 1.0).min(13.0);
            self.line_box(r, round, 1.6, self.tint());
        }
        let Some(p) = &scene.playing else { return Ok(()) };
        let (song, player) = (scene.seen[1], scene.seen[6]);
        if song > 0.0 {
            let zoom = 0.92 + 0.08 * song;
            // stays where it is while the island grows a little around it
            let (left, top) =
                (middle - scene.small.wide / 2.0 * zoom, gap + height / 2.0 - 20.0 * zoom);
            let left = left + scene.along(1);
            self.enter(then(stretch(zoom, left, top), world), song);
            self.song(p, scene)?;
        }
        if player > 0.0 {
            let page = Page::Player(scene.layout(p));
            self.enter(place(WIDTH, page.height(), gap, player), player);
            self.player(p, View::Open(page), scene)?;
        }
        let large = scene.seen[21];
        if let Some(f) = scene.large.as_ref().filter(|_| large > 0.0) {
            self.enter(place(WIDE, HIGH, gap, large), large);
            self.large(f, p, scene)?;
        }
        self.enter(world, song.max(player).max(large));
        let art = scene.art;
        // there may be none on the small island
        if self.see > 0.0 && art.side > 2.0 {
            let along = scene.along(1) * (1.0 - player.max(large));
            self.cover(p, middle - width / 2.0 + art.x + along, gap + art.y, art.side)?;
        }
        Ok(())
    }

    /// One dot for each thing going on, along the lower edge.
    fn acts(&mut self, scene: &Scene, world: Matrix3x2, middle: f32) {
        let (count, at, seen) = scene.acts;
        if count < 2 || seen <= 0.0 {
            return;
        }
        let Pose { height, gap, .. } = scene.pose;
        self.enter(world, seen);
        let first = middle - (count as f32 - 1.0) * 3.0;
        for i in 0..count {
            let near = 1.0 - (at - i as f32).abs().min(1.0);
            let c = thin(WHITE, 0.35 + 0.6 * near);
            self.dot(c, first + 6.0 * i as f32, gap + height - 3.6, 1.2 + 0.3 * near);
        }
    }

    fn enter(&mut self, place: Matrix3x2, seen: f32) {
        (self.place, self.seen, self.see) = (place, seen, seen);
        unsafe { self.t.SetTransform(&place) };
    }

    /// What's drawn next is the `i`th to arrive: from a little lower down.
    pub fn arrive(&mut self, i: usize) {
        let part = ease(DECEL, (self.age - 0.05 - STAGGER * i as f32) / 0.5);
        self.see = self.seen * (part * 1.5).min(1.0);
        let place = then(stretch(1.0, 0.0, 14.0 * (1.0 - part)), self.place);
        unsafe { self.t.SetTransform(&place) };
    }

    /// The same for icons, which spring up.
    fn spring(&mut self, i: usize, x: f32, y: f32, turned: f32) {
        let t = ((self.age - 0.05 - 0.05 * i as f32) / 0.6).clamp(0.0, 1.0);
        let part = ease(SPRING, t);
        self.see = self.seen * (t * 4.0).min(1.0);
        let how = around(x, y, 0.6 + 0.4 * part, turned * part, 18.0 * (1.0 - part));
        unsafe { self.t.SetTransform(&then(how, self.place)) };
    }

    /// Only what's in there shows from here on, until `unclip`.
    pub fn clip(&mut self, r: D2D_RECT_F) {
        self.settle();
        unsafe { self.t.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_ALIASED) };
    }

    pub fn unclip(&mut self) {
        self.settle();
        unsafe { self.t.PopAxisAlignedClip() };
    }

    /// The same for what goes on further down, which fades out there. Ends with `unfade`.
    fn fade(&mut self, r: D2D_RECT_F, by: f32) -> Result<()> {
        let stop = |position: f32, much: f32| D2D1_GRADIENT_STOP {
            position,
            color: solid(thin(WHITE, much)),
        };
        let stops = [stop(0.0, 1.0), stop(1.0 - by / (r.bottom - r.top), 1.0), stop(1.0, 0.0)];
        let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2 { x: r.left, y: r.top },
            endPoint: Vector2 { x: r.left, y: r.bottom },
        };
        unsafe {
            let (gamma, clamp) = (D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP);
            let stops = self.t.CreateGradientStopCollection(&stops, gamma, clamp)?;
            let brush = self.t.CreateLinearGradientBrush(&ends, None, &stops)?;
            let layer = self.t.CreateLayer(None)?;
            let mut mask = D2D1_LAYER_PARAMETERS {
                contentBounds: r,
                maskTransform: stretch(1.0, 0.0, 0.0),
                opacity: 1.0,
                opacityBrush: ManuallyDrop::new(Some(brush.cast()?)),
                ..Default::default()
            };
            self.clip(r);
            self.t.PushLayer(&mask, &layer);
            ManuallyDrop::drop(&mut mask.opacityBrush);
        }
        Ok(())
    }

    fn unfade(&mut self) {
        unsafe { self.t.PopLayer() };
        self.unclip();
    }

    pub fn settle(&mut self) {
        self.see = self.seen;
        unsafe { self.t.SetTransform(&self.place) };
    }

    fn colour(&self, c: Paint) -> &ID2D1SolidColorBrush {
        unsafe { self.brush.SetColor(&solid(thin(c, self.see))) };
        &self.brush
    }

    /// The same, but not see-through: closer to black instead.
    fn plain(&self, c: Paint) -> &ID2D1SolidColorBrush {
        let c = mix(BLACK, [c[0], c[1], c[2]], c[3] * self.see);
        unsafe { self.brush.SetColor(&solid(full(c))) };
        &self.brush
    }

    pub fn text(&self, words: &str, format: &IDWriteTextFormat, c: Paint, r: D2D_RECT_F) {
        let words: Vec<u16> = words.encode_utf16().collect();
        let options = D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
        let measure = DWRITE_MEASURING_MODE_NATURAL;
        unsafe { self.t.DrawText(&words, format, &r, self.colour(c), options, measure) };
    }

    /// The same for a name that may be too long, which then glides by and fades at
    /// both ends.
    pub fn name(
        &self,
        words: &str,
        format: &IDWriteTextFormat,
        c: Paint,
        r: D2D_RECT_F,
        slide: Option<Slide>,
    ) -> Result<()> {
        let Some(s) = slide else {
            self.text(words, format, c, r);
            return Ok(());
        };
        let stop = |position: f32, by: f32| D2D1_GRADIENT_STOP {
            position,
            color: solid(thin(c, self.see * by)),
        };
        let wide = r.right - r.left;
        let stops = [
            stop(0.0, 1.0 - s.leaving()),
            stop(12.0 / wide, 1.0),
            stop(1.0 - 20.0 / wide, 1.0),
            stop(1.0, 0.0),
        ];
        let ends = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: Vector2 { x: r.left, y: 0.0 },
            endPoint: Vector2 { x: r.right, y: 0.0 },
        };
        let words: Vec<u16> = words.encode_utf16().collect();
        unsafe {
            let (gamma, clamp) = (D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP);
            let stops = self.t.CreateGradientStopCollection(&stops, gamma, clamp)?;
            let brush = self.t.CreateLinearGradientBrush(&ends, None, &stops)?;
            // emoji bring their own colours, which don't fade
            self.t.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_ALIASED);
            let first = r.left - s.gone;
            for left in [first, first + s.wide + GAP] {
                if left < r.right && left + s.wide > r.left {
                    let r = rect(left, r.top, left + s.wide + 4.0, r.bottom);
                    let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
                    let measure = DWRITE_MEASURING_MODE_NATURAL;
                    self.t.DrawText(&words, format, &r, &brush, options, measure);
                }
            }
            self.t.PopAxisAlignedClip();
        }
        Ok(())
    }

    /// Dancing bars that fill a place from side to side.
    pub fn bars(&self, heights: &[f32], r: D2D_RECT_F, how: Bars, c: Paint) -> Result<()> {
        let step = (r.right - r.left) / (heights.len() as f32 - 0.52);
        let high = r.bottom - r.top;
        let half = 0.24 * step;
        let x = |i: usize| r.left + step * i as f32 + half;
        match how.drawn {
            Drawn::Bars => {
                for (i, h) in heights.iter().enumerate() {
                    let gone = high * (1.0 - h);
                    let (top, bottom) =
                        if how.below { (gone, 0.0) } else { (gone / 2.0, gone / 2.0) };
                    let (left, right) = (x(i) - half, x(i) + half);
                    self.pill(c, rect(left, r.top + top, right, r.bottom - bottom));
                }
            }
            Drawn::Dots => {
                // from the bottom they jump, otherwise they grow
                for (i, h) in heights.iter().enumerate() {
                    let (y, size) = if how.below {
                        (r.bottom - half - (high - 2.0 * half) * h, half * 1.15)
                    } else {
                        ((r.top + r.bottom) / 2.0, half * (0.55 + 1.35 * h))
                    };
                    self.dot(c, x(i), y, size);
                }
            }
            Drawn::Line => {
                let points: Vec<_> = heights
                    .iter()
                    .enumerate()
                    .map(|(i, h)| {
                        let up = if i % 2 == 0 { -0.5 } else { 0.5 };
                        let y = if how.below {
                            r.bottom - 1.0 - (high - 2.0) * h
                        } else {
                            (r.top + r.bottom) / 2.0 + (high - 2.0) * h * up
                        };
                        Vector2 { x: x(i), y }
                    })
                    .collect();
                let wide = if high > 24.0 { 2.4 } else { 1.8 };
                self.curve(&points, wide, c)?;
            }
        }
        Ok(())
    }

    /// A soft line through all of these, from left to right.
    fn curve(&self, points: &[Vector2], wide: f32, c: Paint) -> Result<()> {
        let Some(first) = points.first() else { return Ok(()) };
        unsafe {
            let path = self.ink.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(*first, D2D1_FIGURE_BEGIN_HOLLOW);
            for w in points.windows(2) {
                let middle = (w[0].x + w[1].x) / 2.0;
                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: Vector2 { x: middle, y: w[0].y },
                    point2: Vector2 { x: middle, y: w[1].y },
                    point3: w[1],
                });
            }
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            self.t.DrawGeometry(&path, self.colour(c), wide, &self.ink.round);
        }
        Ok(())
    }

    pub fn sign(&self, sign: char, large: bool, c: Paint, x: f32, y: f32) {
        let texts = &self.ink.texts;
        let format = if large { &texts.signs } else { &texts.small_signs };
        let words = [sign as u16];
        let r = rect(x - 20.0, y - 20.0, x + 20.0, y + 20.0);
        let (options, measure) = (D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
        unsafe { self.t.DrawText(&words, format, &r, self.colour(c), options, measure) };
    }

    pub fn line(&self, from: (f32, f32), to: (f32, f32), wide: f32, c: Paint) {
        let at = |p: (f32, f32)| Vector2 { x: p.0, y: p.1 };
        unsafe { self.t.DrawLine(at(from), at(to), self.colour(c), wide, &self.ink.round) };
    }

    pub fn pill(&self, c: Paint, r: D2D_RECT_F) {
        let radius = ((r.right - r.left) / 2.0).min((r.bottom - r.top) / 2.0);
        self.rounded(c, r, radius);
    }

    pub fn rounded(&self, c: Paint, rect: D2D_RECT_F, radius: f32) {
        let r = D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius };
        unsafe { self.t.FillRoundedRectangle(&r, self.colour(c)) };
    }

    pub fn dot(&self, c: Paint, x: f32, y: f32, r: f32) {
        self.rounded(c, rect(x - r, y - r, x + r, y + r), r);
    }

    /// A button with words on it, which gives a little when pressed.
    fn button(&self, b: Button, words: &str, back: Paint, ink: Paint, view: View, scene: &Scene) {
        let Some(a) = area(view, b) else { return };
        let r = self.back(b, a, back, scene);
        self.text(words, &self.ink.texts.label, ink, r);
    }

    /// Only its background. Returns where that ended up.
    fn back(&self, b: Button, a: Area, back: Paint, scene: &Scene) -> D2D_RECT_F {
        let over = scene.over(b);
        let give = if over && scene.pressed { 2.0 } else { 0.0 };
        let r = rect(a.left + give, a.top + give, a.right - give, a.bottom - give);
        let round = ((a.bottom - a.top) / 2.0).min(14.0);
        self.rounded(back, r, round);
        if over {
            self.rounded(TILE, r, round);
        }
        r
    }

    /// A bar to drag along, filled up to `part`.
    fn bar(&self, view: View, s: Slider, part: f32, c: Paint, scene: &Scene) {
        let Some(t) = track(view, s) else { return };
        // where a song is shows even at its start
        let part = if s == Slider::Progress { part.max(1e-3) } else { part };
        self.groove(t, part, c, scene.over_bar(s));
    }

    /// From its left edge, with `y` in the middle.
    fn speaker(&self, x: f32, y: f32, v: &Volume, c: Paint) -> Result<()> {
        let level = v.part();
        let edge = [(0.0, -2.5), (3.0, -2.5), (7.0, -6.0), (7.0, 6.0), (3.0, 2.5), (0.0, 2.5)];
        self.shape(&edge.map(|(dx, dy)| (x + dx, y + dy)), 1.6, c)?;
        if level <= 0.0 {
            self.line((x + 11.5, y - 2.5), (x + 16.5, y + 2.5), 1.7, c);
            self.line((x + 16.5, y - 2.5), (x + 11.5, y + 2.5), 1.7, c);
            return Ok(());
        }
        let side = std::f32::consts::FRAC_PI_2;
        for (r, from) in [(4.5, 0.0), (9.0, 0.45)] {
            if level > from {
                self.arc(x + 7.0, y, r, side - 0.8, side + 0.8, 1.7, c)?;
            }
        }
        Ok(())
    }

    fn level(&self, scene: &Scene) -> Result<()> {
        let light = scene.level == Slider::Light;
        let own = scene.own.as_ref().filter(|_| scene.level == Slider::Own);
        let slider = match own {
            _ if light => Slider::Light,
            Some(_) => Slider::Own,
            None => Slider::Volume,
        };
        let view = View::Level(slider);
        let (part, number) = match (own.map(|o| o.volume).or(scene.volume), scene.light) {
            (_, Some(p)) if light => (p as f32 / 100.0, p.to_string()),
            (Some(v), _) => (v.part(), v.words()),
            _ => (0.0, "Off".into()),
        };
        if light {
            self.sign(sign::SUN, true, WHITE, 29.0, 23.0);
        } else if let Some(p) = own.and_then(|o| o.picture.as_ref()) {
            self.picture(p, rect(17.0, 12.0, 39.0, 34.0), 0.0)?;
        } else if let Some(v) = &scene.volume {
            self.speaker(20.0, 23.0, v, WHITE)?;
        }
        self.bar(view, slider, part, WHITE, scene);
        self.text(&number, &self.ink.texts.number, WHITE, rect(250.0, 0.0, 286.0, 46.0));
        Ok(())
    }

    fn battery(&self, x: f32, y: f32, percent: u8, c: Paint) {
        self.line_box(rect(x, y - 7.0, x + 26.0, y + 7.0), 4.0, 1.5, thin(c, 0.5));
        self.rounded(thin(c, 0.5), rect(x + 27.0, y - 2.5, x + 29.0, y + 2.5), 1.0);
        let to = x + 3.0 + 20.0 * (percent as f32 / 100.0).max(0.1);
        self.rounded(c, rect(x + 3.0, y - 4.0, to, y + 4.0), 1.6);
    }

    fn line_circle(&self, x: f32, y: f32, r: f32, wide: f32, c: Paint) {
        let whole = D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: r, radiusY: r };
        unsafe { self.t.DrawEllipse(&whole, self.colour(c), wide, None) };
    }

    pub fn line_box(&self, r: D2D_RECT_F, radius: f32, wide: f32, c: Paint) {
        let h = wide / 2.0;
        let rect = rect(r.left + h, r.top + h, r.right - h, r.bottom - h);
        let r = D2D1_ROUNDED_RECT { rect, radiusX: radius - h, radiusY: radius - h };
        unsafe { self.t.DrawRoundedRectangle(&r, self.colour(c), wide, None) };
    }

    fn note(&self, n: &Note, wide: f32) -> Result<()> {
        let mut left = 46.0;
        match &n.icon {
            icon if let Some(by) = &n.by => {
                self.emblem(by, 28.0, 20.0, 22.0)?;
                let c = match icon {
                    Icon::Microphone => Some(AMBER),
                    Icon::Camera | Icon::Ended(true) => Some(GREEN),
                    Icon::Ended(false) => Some(RED),
                    _ => None,
                };
                if let Some(c) = c {
                    self.dot(full(BLACK), 38.0, 29.0, 6.5);
                    self.dot(c, 38.0, 29.0, 4.5);
                }
            }
            Icon::Battery(p) => {
                let c = if p.plugged {
                    GREEN
                } else if p.low() {
                    RED
                } else {
                    WHITE
                };
                self.battery(16.0, 20.0, p.percent, c);
                left = 54.0;
            }
            Icon::Headphones(_) => self.sign(sign::HEADPHONES, true, WHITE, 28.0, 20.0),
            Icon::Output(k) => self.sign(plays(*k), true, WHITE, 28.0, 20.0),
            Icon::Text => self.sign(sign::TEXT, true, WHITE, 28.0, 20.0),
            Icon::Microphone => self.sign(sign::MICROPHONE, true, AMBER, 28.0, 20.0),
            Icon::Camera => self.sign(sign::CAMERA, true, GREEN, 28.0, 20.0),
            Icon::Link => self.sign(sign::LINK, true, WHITE, 28.0, 20.0),
            Icon::Shelf => self.sign(sign::SHELF, true, WHITE, 28.0, 20.0),
            Icon::Look => self.sign(sign::LOOK, true, WHITE, 28.0, 20.0),
            Icon::Caps(on) => {
                let c = if *on { self.tint() } else { [1.0, 1.0, 1.0, 0.45] };
                let arrow = [
                    (28.0, 11.0),
                    (35.0, 18.5),
                    (31.0, 18.5),
                    (31.0, 23.5),
                    (25.0, 23.5),
                    (25.0, 18.5),
                    (21.0, 18.5),
                ];
                self.shape(&arrow, 1.6, c)?;
                self.line((25.0, 28.0), (31.0, 28.0), 2.2, c);
            }
            Icon::Ended(true) => {
                self.line((21.0, 20.5), (26.0, 25.5), 2.4, GREEN);
                self.line((26.0, 25.5), (35.5, 15.0), 2.4, GREEN);
            }
            Icon::Ended(false) => {
                self.line((22.0, 14.0), (34.0, 26.0), 2.4, RED);
                self.line((34.0, 14.0), (22.0, 26.0), 2.4, RED);
            }
            Icon::Words => self.sign(sign::WORDS, true, WHITE, 28.0, 20.0),
            Icon::Weather(sky) => self.sky(*sky, true, (28.0, 20.0), 1.0, 0.0),
            Icon::Clock => self.sign(sign::CLOCK, true, WHITE, 28.0, 20.0),
            Icon::Restart => self.sign(sign::RESTART, true, GREEN, 28.0, 20.0),
            Icon::Update => self.sign(sign::UPDATE, true, self.tint(), 28.0, 20.0),
            Icon::New => {
                for (x, y, long) in [(26.0, 21.5, 8.5), (35.5, 13.0, 4.5)] {
                    let star: [_; 8] = std::array::from_fn(|i| {
                        let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                        let far = if i % 2 == 0 { long } else { long * 0.3 };
                        (x + sin * far, y - cos * far)
                    });
                    self.shape(&star, 0.6, self.tint())?;
                }
            }
            Icon::Swatch(c) => {
                let c = c.map(|v| v as f32 / 255.0);
                self.rounded(full(c), rect(16.0, 9.0, 38.0, 31.0), 6.0);
                self.line_box(rect(16.0, 9.0, 38.0, 31.0), 6.0, 1.0, GROOVE);
            }
            Icon::Photo(Some(p)) => self.picture(p, rect(12.0, 7.0, 40.0, 33.0), 4.0)?,
            Icon::Photo(None) => self.sign(sign::PHOTO, true, WHITE, 28.0, 20.0),
        }
        let format = &self.ink.texts.small_title;
        let mut end = wide - 6.0;
        if let Some(s) = &n.from {
            let start = wide - 18.0 - self.ink.measure_source(n) + 12.0;
            let mut name = start;
            if let Some(m) = s.mark {
                self.mark(m, GREY, start + 7.0, 20.0, 14.0)?;
                name += 20.0;
            }
            self.text(&s.name, format, GREY, rect(name, 0.0, wide - 15.0, 40.0));
            end = start - 8.0;
        }
        self.text(&n.words, format, WHITE, rect(left, 0.0, end, 40.0));
        Ok(())
    }

    pub fn emblem(&self, e: &Emblem, x: f32, y: f32, side: f32) -> Result<()> {
        let half = side / 2.0;
        match e {
            Emblem::Mark(m) => self.mark(*m, full(m.colour), x, y, side),
            Emblem::Picture(p) => {
                self.picture(p, rect(x - half, y - half, x + half, y + half), 0.0)
            }
        }
    }

    fn mark(&self, m: Mark, c: Paint, x: f32, y: f32, side: f32) -> Result<()> {
        let mut all = self.ink.marks.borrow_mut();
        let path = match all.entry(m.name) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => e.insert(outline(&self.ink.factory, m)?),
        };
        let place = stretch(side / 24.0, x - side / 2.0, y - side / 2.0);
        unsafe {
            self.t.SetTransform(&then(place, self.place));
            self.t.FillGeometry(&*path, self.colour(c), None);
            self.t.SetTransform(&self.place);
        }
        Ok(())
    }

    /// As large as fits, without stretching it.
    fn picture(&self, p: &Arc<Picture>, r: D2D_RECT_F, radius: f32) -> Result<()> {
        let Some((_, bitmap)) = self.ink.pictures.iter().find(|(have, _)| Arc::ptr_eq(have, p))
        else {
            return Ok(());
        };
        let (wide, high) = (r.right - r.left, r.bottom - r.top);
        let (w, h) = (p.width as f32, p.height as f32);
        let by = (wide / w).min(high / h);
        let (left, top) = (r.left + (wide - w * by) / 2.0, r.top + (high - h * by) / 2.0);
        let brush = picture_brush(self.t, bitmap, stretch(by, left, top), self.see)?;
        let rect = rect(left, top, left + w * by, top + h * by);
        let r = D2D1_ROUNDED_RECT { rect, radiusX: radius, radiusY: radius };
        unsafe { self.t.FillRoundedRectangle(&r, &brush) };
        Ok(())
    }

    /// A picture that fills a shape, turned around its middle.
    fn portrait(&self, p: &Arc<Picture>, r: D2D_RECT_F, radius: f32, turned: f32, see: f32) {
        let have = self.ink.pictures.iter().find(|(have, _)| Arc::ptr_eq(have, p));
        let Some((_, bitmap)) = have.filter(|_| see > 0.0) else { return };
        let (w, h) = (p.width as f32, p.height as f32);
        let by = ((r.right - r.left) / w).max((r.bottom - r.top) / h);
        let (sin, cos) = (turned * std::f32::consts::TAU).sin_cos();
        let (c, s) = (cos * by, sin * by);
        let (x, y) = ((r.left + r.right) / 2.0, (r.top + r.bottom) / 2.0);
        let to = Matrix3x2 {
            m11: c,
            m12: s,
            m21: -s,
            m22: c,
            m31: x - (w * c - h * s) / 2.0,
            m32: y - (w * s + h * c) / 2.0,
        };
        let shape = D2D1_ROUNDED_RECT { rect: r, radiusX: radius, radiusY: radius };
        if let Ok(brush) = picture_brush(self.t, bitmap, to, self.see * see) {
            unsafe { self.t.FillRoundedRectangle(&shape, &brush) };
        }
    }

    /// Part of a circle, for what's left of the time or how far something is.
    fn ring(&self, part: f32, c: Paint, x: f32, y: f32, r: f32) -> Result<()> {
        let whole = D2D1_ELLIPSE { point: Vector2 { x, y }, radiusX: r, radiusY: r };
        unsafe { self.t.DrawEllipse(&whole, self.colour(thin(c, 0.27)), 2.8, None) };
        let part = part.clamp(0.0, 0.9999);
        if part > 0.0 {
            self.arc(x, y, r, 0.0, part * std::f32::consts::TAU, 2.8, c)?;
        }
        Ok(())
    }

    /// Without its title.
    fn small_task(&self, task: &TaskFace, by: Option<&Emblem>, wide: f32) -> Result<()> {
        let c = tone(task.state);
        // the ring makes room for an icon
        self.ring(task.part, c, 22.0, 20.0, if by.is_some() { 12.5 } else { RING })?;
        if let Some(by) = by {
            self.emblem(by, 22.0, 20.0, 13.5)?;
        }
        self.text(&task.text, &self.ink.texts.number, c, rect(34.0, 0.0, wide - 14.0, 40.0));
        Ok(())
    }

    /// Who it's with, whether they can hear you, and for how long.
    fn small_call(&self, c: &CallFace, wide: f32) -> Result<()> {
        match &c.by {
            Some(by) => self.emblem(by, 23.0, 20.0, 20.0)?,
            None => self.sign(sign::APP, true, GREY, 23.0, 20.0),
        }
        let muted = c.muted == Some(true);
        let ink = if muted { RED } else { GREEN };
        self.microphone(((TALKS.0 + TALKS.1) / 2.0, 20.0), muted, ink);
        let r = rect(TALKS.1, 0.0, wide - 14.0, 40.0);
        self.text(&c.task.text, &self.ink.texts.number, WHITE, r);
        Ok(())
    }

    /// The cover and the bars, or a sign when they're off.
    fn small_song(&mut self, scene: &Scene, wide: f32) -> Result<()> {
        let Some(p) = &scene.playing else { return Ok(()) };
        self.cover(p, 8.0, 6.0, 28.0)?;
        let c = full(p.what.accent);
        if p.bars.is_empty() {
            self.sign(sign::MUSIC, false, c, wide - 27.0, 20.0);
        } else {
            let r = rect(wide - 41.0, 11.0, wide - 14.0, 29.0);
            self.bars(&p.bars, r, scene.bars, self.bar_tint(scene.bars, p.what.accent))?;
        }
        Ok(())
    }

    /// The song after this one: its cover, and its title below a small word.
    fn coming(&mut self, c: &Coming, wide: f32) -> Result<()> {
        let r = rect(8.0, 6.0, 36.0, 34.0);
        let shape = tile(&self.ink.factory, r, 6.2, None)?;
        let print = self.ink.coming.as_ref();
        match print.filter(|p| c.cover.as_ref().is_some_and(|c| c.id == p.cover)) {
            Some(p) => {
                let to = stretch(28.0 / p.side as f32, r.left, r.top);
                let brush = picture_brush(self.t, &p.bitmap, to, self.see)?;
                unsafe { self.t.FillGeometry(&shape, &brush, None) };
            }
            None => {
                unsafe { self.t.FillGeometry(&shape, self.colour(GROOVE), None) };
                self.sign(sign::MUSIC, false, GREY, 22.0, 20.0);
            }
        }
        let texts = &self.ink.texts;
        let end = wide - 12.0;
        self.text("Next", &texts.tiny, thin(WHITE, 0.6), rect(COMES, 4.0, end, 17.0));
        self.text(&c.title, &texts.small_title, WHITE, rect(COMES, 14.0, end, 35.0));
        Ok(())
    }

    fn pinned(&self, p: &Pinned, wide: f32) {
        let (texts, all) = (&self.ink.texts, rect(0.0, 0.0, wide, 40.0));
        match p {
            Pinned::Time(words) => self.text(words, &texts.note, WHITE, all),
            Pinned::Day(words) => self.text(words, &texts.note, thin(WHITE, 0.75), all),
            Pinned::Weather(s) => {
                self.sky(Sky::of(s.code), s.day, (24.0, 20.0), 0.9, 0.0);
                self.text(&s.warm, &texts.small_title, WHITE, rect(39.0, 0.0, wide, 40.0));
            }
            Pinned::Battery(percent, plugged) => {
                let c = match percent {
                    _ if *plugged => GREEN,
                    0..=20 => RED,
                    _ => WHITE,
                };
                self.battery(13.0, 20.0, *percent, c);
                let r = rect(40.0, 0.0, wide - 11.0, 40.0);
                self.text(&format!("{percent}%"), &texts.number, c, r);
            }
            Pinned::Processor(part, past) => {
                self.sign(sign::PROCESSOR, false, GREY, 24.0, 20.0);
                for (i, v) in past.iter().enumerate() {
                    let Some(v) = v else { continue };
                    let (left, high) = (38.0 + 3.0 * i as f32, (16.0 * v).max(2.0));
                    self.rounded(self.tint(), rect(left, 28.0 - high, left + 2.0, 28.0), 1.0);
                }
                let r = rect(74.0, 0.0, wide - 14.0, 40.0);
                self.text(&percent(*part), &texts.number, busy(*part), r);
            }
            Pinned::Memory(part) => {
                self.sign(sign::MEMORY, false, GREY, 24.0, 20.0);
                let r = rect(36.0, 0.0, wide - 14.0, 36.0);
                self.text(&percent(*part), &texts.number, busy(*part), r);
                let bar = |to| rect(40.0, 28.0, to, 31.0);
                self.rounded(GROOVE, bar(wide - 14.0), 1.5);
                if let Some(p) = part.filter(|p| *p > 0) {
                    let c = if p >= BUSY { AMBER } else { self.tint() };
                    let to = 40.0 + (wide - 54.0) * p as f32 / 100.0;
                    self.rounded(c, bar(to.max(43.0)), 1.5);
                }
            }
            Pinned::Network(net) => {
                let (down, up) = net.unzip();
                for (way, much, c, y) in [("↓", down, WHITE, 13.0), ("↑", up, GREY, 27.0)] {
                    let line = |left| rect(left, y - 9.0, wide - 14.0, y + 9.0);
                    self.text(way, &texts.time, GREY, line(16.0));
                    self.text(&speed(much), &texts.time_right, c, line(26.0));
                }
            }
        }
    }

    /// A bit of everything, each on a card that leads to its page.
    fn home(&mut self, h: &HomeFace, scene: &Scene) -> Result<()> {
        let mut all: Vec<_> = h.cards.all().collect();
        all.sort_by_key(|(i, _)| h.lifted == Some(*i));
        for (i, card) in all {
            let over = scene.over(Button::Card(i)) || h.lifted == Some(i);
            let a = h.at.get(i).copied().unwrap_or(h.cards.place(i));
            self.arrive(i);
            let grey = if over { 1.0 } else { 0.6 };
            if h.lifted == Some(i) {
                // what's below it doesn't shine through
                for by in [6.0, 3.0] {
                    let r = rect(a.left - by, a.top - by + 3.0, a.right + by, a.bottom + by + 3.0);
                    self.rounded([0.0, 0.0, 0.0, 0.25], r, 16.0 + by);
                }
                self.rounded([0.0, 0.0, 0.0, 1.0], of(a), 16.0);
            }
            let r = self.back(Button::Card(i), a, thin(TILE, grey), scene);
            let (y, x) = ((r.top + r.bottom) / 2.0, r.left + 34.0);
            let texts = &self.ink.texts;
            let end = r.right - 12.0;
            // a sign or picture, and two lines beside it
            let lines = |pen: &Self, left: f32, end: f32, title: &str, about: &str| {
                let texts = &pen.ink.texts;
                pen.text(title, &texts.small_title, WHITE, rect(left, y - 21.0, end, y + 1.0));
                pen.text(about, &texts.time, GREY, rect(left, y + 1.0, end, y + 20.0));
            };
            // the same with what someone else wrote
            let own = |pen: &Self, left: f32, title: &str, about: &str| {
                let texts = &pen.ink.texts;
                pen.text(title, &texts.small_title, WHITE, rect(left, y - 21.0, end, y + 1.0));
                pen.text(about, &texts.time, GREY, rect(left, y + 1.0, end, y + 20.0));
            };
            match card {
                Card::Nothing => {}
                Card::Time => {
                    let now = scene.now.clone().unwrap_or_default();
                    let left = r.left + 16.0;
                    self.text(&now.time, &texts.big, WHITE, rect(left, y - 34.0, end, y + 10.0));
                    self.text(
                        &now.date,
                        &texts.time,
                        GREY,
                        rect(left + 1.0, y + 9.0, end, y + 29.0),
                    );
                }
                Card::Weather => {
                    let Some(w) = &h.weather else { continue };
                    let Some(f) = &w.forecast else {
                        self.sign(sign::CLOUD, true, GREY, x, y);
                        let about = match w.size.knows {
                            Knows::Looks => "Looking at the sky …",
                            Knows::Nowhere => "Choose a town",
                            _ => "Nobody knows right now",
                        };
                        own(self, r.left + 60.0, &w.name, about);
                        continue;
                    };
                    self.sky(Sky::of(f.code), f.day, (x, y), 1.5, grey);
                    let left = r.left + 64.0;
                    // a wide one has room for what's coming
                    let coming = if r.right - r.left > 300.0 { 4 } else { 0 };
                    let coming: Vec<_> =
                        f.hours.iter().zip(&w.hours).skip(1).take(coming).collect();
                    let first = end - 46.0 * coming.len() as f32;
                    for (i, (h, name)) in coming.iter().enumerate() {
                        let x = first + 46.0 * (i as f32 + 0.5);
                        let line = |y: f32| rect(x - 23.0, y - 11.0, x + 23.0, y + 11.0);
                        self.text(name, &texts.time_middle, GREY, line(y - 23.0));
                        self.sky(Sky::of(h.code), h.day, (x, y), 0.7, grey);
                        let warm = degrees(h.warm, w.fahrenheit);
                        self.text(&warm, &texts.label, WHITE, line(y + 23.0));
                    }
                    let end = first;
                    let warm = degrees(f.warm, w.fahrenheit);
                    self.text(&warm, &texts.big, WHITE, rect(left, y - 34.0, end, y + 10.0));
                    let about = match f.days.first() {
                        Some(d) if texts.width(&warm, &texts.big).is_ok() => {
                            let [low, high] = [d.low, d.high].map(|v| degrees(v, w.fahrenheit));
                            format!("{low} – {high}, {}", w.name)
                        }
                        _ => w.name.clone(),
                    };
                    self.text(&about, &texts.time, GREY, rect(left + 1.0, y + 9.0, end, y + 29.0));
                }
                Card::Song => match scene.playing.as_ref().filter(|_| h.cards.plays) {
                    Some(p) => {
                        self.cover(p, r.left + 14.0, y - 28.0, 56.0)?;
                        let c = if scene.over(Button::Toggle) { WHITE } else { thin(WHITE, 0.8) };
                        self.icon(Button::Toggle, p.what.playing, c, r.right - 28.0, y, 0.72)?;
                        let (left, end) = (r.left + 82.0, r.right - 48.0);
                        let (title, by) = (rect(left, y - 21.0, end, y + 1.0), &p.what.artist);
                        self.text(&p.what.title, &texts.small_title, WHITE, title);
                        self.text(by, &texts.time, GREY, rect(left, y + 1.0, end, y + 20.0));
                    }
                    None => {
                        self.sign(sign::MUSIC, true, GREY, x, y);
                        lines(self, r.left + 60.0, end, "Nothing playing", "Start something");
                    }
                },
                Card::Timer => match &h.timer {
                    Some(face) => {
                        self.ring(face.part, AMBER, x, y, 14.0)?;
                        let left = r.left + 62.0;
                        self.text(
                            &face.text,
                            &texts.big,
                            AMBER,
                            rect(left, y - 34.0, end, y + 10.0),
                        );
                        let below = rect(left + 1.0, y + 9.0, end, y + 29.0);
                        self.text(timer_name(face), &texts.time, GREY, below);
                    }
                    None => {
                        self.sign(sign::CLOCK, true, GREY, x, y);
                        lines(self, r.left + 60.0, end, "No timer", "Start one");
                    }
                },
                Card::Going => {
                    let (count, title, about) = &h.going;
                    self.sign(sign::GOING, true, if *count > 0 { self.tint() } else { GREY }, x, y);
                    let more = match count {
                        0 => "Chats, songs, timers".into(),
                        1 => about.clone(),
                        n => format!("and {} more", n - 1),
                    };
                    let title = if *count == 0 { "Nothing going on" } else { title.as_str() };
                    own(self, r.left + 60.0, title, &more);
                }
                Card::Shelf => {
                    let (count, name) = &h.files;
                    self.sign(sign::SHELF, true, if *count > 0 { self.tint() } else { GREY }, x, y);
                    let title = match count {
                        0 => "Empty shelf".into(),
                        1 => "One file".into(),
                        n => format!("{n} files"),
                    };
                    let none = "Drop files on the island";
                    let about = if *count == 0 { none } else { name.as_str() };
                    own(self, r.left + 60.0, &title, about);
                }
                Card::Meeting | Card::Notes | Card::Week => {
                    let (i, sign) = match card {
                        Card::Meeting => (0, sign::CALENDAR),
                        Card::Notes => (1, sign::PEN),
                        _ => (2, sign::MUSIC),
                    };
                    let (title, about) = &h.more[i];
                    self.sign(sign, true, self.tint(), x, y);
                    own(self, r.left + 60.0, title, about);
                }
                Card::Clocks => match h.clocks.as_slice() {
                    [] => {
                        self.sign(sign::CLOCK, true, GREY, x, y);
                        lines(self, r.left + 60.0, end, "World clocks", "Choose a town");
                    }
                    [c] => {
                        self.sky(Sky::Clear, c.light, (x, y), 1.3, grey);
                        let left = r.left + 62.0;
                        let above = rect(left, y - 34.0, end, y + 10.0);
                        self.text(&c.time, &texts.big, WHITE, above);
                        let below = rect(left + 1.0, y + 9.0, end, y + 29.0);
                        if c.day.is_empty() {
                            self.text(&c.name, &texts.time, GREY, below);
                        } else {
                            let words = format!("{}, {}", c.name, c.day);
                            self.text(&words, &texts.time, GREY, below);
                        }
                    }
                    all => {
                        let n = all.len().min(3);
                        for (i, c) in all.iter().take(3).enumerate() {
                            let y = y + 23.0 * (i as f32 - (n as f32 - 1.0) / 2.0);
                            self.sky(Sky::Clear, c.light, (r.left + 24.0, y), 0.62, grey);
                            let wide =
                                |words: &str| texts.width(words, &texts.time).unwrap_or(50.0);
                            let mut left = end - wide(&c.time) - 2.0;
                            let at = |left, right| rect(left, y - 11.0, right, y + 11.0);
                            self.text(&c.time, &texts.time, WHITE, at(left, end));
                            if !c.day.is_empty() {
                                let right = left - 4.0;
                                left = right - wide(c.day) - 2.0;
                                self.text(c.day, &texts.time, GREY, at(left, right));
                            }
                            let r = at(r.left + 42.0, left - 6.0);
                            self.text(&c.name, &texts.time, thin(WHITE, 0.8), r);
                        }
                    }
                },
                Card::Busy => {
                    let at = |i: f32| y + 23.0 * (i - 1.0);
                    let parts = [("Processor", h.load.cpu), ("Memory", h.load.memory)];
                    for (i, (name, part)) in parts.into_iter().enumerate() {
                        let y = at(i as f32);
                        let (left, right) = (r.left + 16.0, end - 38.0);
                        let words = rect(left, y - 11.0, left + 70.0, y + 11.0);
                        self.text(name, &texts.time, thin(WHITE, 0.8), words);
                        let bar = |to| rect(left + 74.0, y - 2.0, to, y + 2.0);
                        self.rounded(GROOVE, bar(right), 2.0);
                        if let Some(p) = part.filter(|p| *p > 0) {
                            let wide = (right - left - 74.0) * p as f32 / 100.0;
                            let c = if p >= BUSY { AMBER } else { self.tint() };
                            self.rounded(c, bar(left + 74.0 + wide.max(4.0)), 2.0);
                        }
                        let number = rect(right, y - 11.0, end - 2.0, y + 11.0);
                        self.text(&percent(part), &texts.time_right, busy(part), number);
                    }
                    let y = at(2.0);
                    let middle = (r.left + end) / 2.0 + 2.0;
                    let ways = [
                        ("↓", h.load.net.map(|n| n.0), r.left + 16.0),
                        ("↑", h.load.net.map(|n| n.1), middle),
                    ];
                    for (way, bytes, left) in ways {
                        let words = format!("{way} {}", speed(bytes));
                        let r = rect(left, y - 11.0, left + 88.0, y + 11.0);
                        self.text(&words, &texts.time, thin(WHITE, 0.8), r);
                    }
                }
                Card::Yours => match h.yours.as_slice() {
                    [] => {
                        self.sign(sign::TERMINAL, true, GREY, x, y);
                        lines(self, r.left + 60.0, end, "No cards yet", "From island show");
                    }
                    [one] if one.part.is_none() && !one.value.is_empty() => {
                        let left = r.left + 16.0;
                        let above = rect(left, y - 30.0, end, y + 8.0);
                        self.text(&one.value, &texts.title, WHITE, above);
                        let below = rect(left, y + 9.0, end, y + 29.0);
                        let words = format!("{}, {}", h.title, one.name);
                        let words = if one.name == h.title { &one.name } else { &words };
                        self.text(words, &texts.time, GREY, below);
                    }
                    all => {
                        let room = self.slip_room(all);
                        for (i, l) in all.iter().enumerate() {
                            let y = y + 23.0 * (i as f32 - (all.len() as f32 - 1.0) / 2.0);
                            self.slip_line(l, room, rect(r.left + 16.0, y - 11.0, end, y + 11.0));
                        }
                    }
                },
                Card::Batteries => {
                    if h.batteries.is_empty() {
                        self.sign(sign::HEADPHONES, true, GREY, x, y);
                        lines(self, r.left + 60.0, end, "No batteries", "Headphones and others");
                    }
                    let n = h.batteries.len().min(3);
                    for (i, (name, percent)) in h.batteries.iter().take(3).enumerate() {
                        let y = y + 23.0 * (i as f32 - (n as f32 - 1.0) / 2.0);
                        let c = if *percent <= 20 { RED } else { WHITE };
                        self.battery(r.left + 16.0, y, *percent, c);
                        let words = format!("{name}, {percent}%");
                        let r = rect(r.left + 54.0, y - 11.0, end, y + 11.0);
                        self.text(&words, &texts.time, thin(WHITE, 0.8), r);
                    }
                }
            }
        }
        self.settle();
        Ok(())
    }

    /// The microphone of a call, or the way into one.
    fn call_button(&self, call: &CallFace, view: View, scene: &Scene) {
        if call.stops {
            return self.button(Button::Join, "Stop", thin(RED, 0.25), RED, view, scene);
        }
        let Some(muted) = call.muted else {
            return self.button(Button::Join, "Join", GREEN, full(BLACK), view, scene);
        };
        let Some(a) = area(view, Button::Microphone) else { return };
        let over = scene.over(Button::Microphone);
        let back = if muted { thin(RED, 0.25) } else { thin(TILE, 0.8) };
        self.back(Button::Microphone, a, back, scene);
        let c = if muted {
            RED
        } else if over {
            WHITE
        } else {
            thin(WHITE, 0.8)
        };
        self.microphone(a.middle(), muted, c);
    }

    /// With a line through it while it's off.
    fn microphone(&self, (x, y): (f32, f32), muted: bool, c: Paint) {
        self.sign(sign::MICROPHONE, false, c, x, y);
        if muted {
            self.line((x - 7.0, y - 7.0), (x + 7.0, y + 7.0), 1.6, c);
        }
    }

    /// Large words on one line, no wider than there's room. Returns how wide they are.
    fn grand(&self, words: &str, by: f32, (x, y): (f32, f32), room: f32, c: Paint) -> f32 {
        let huge = &self.ink.texts.huge;
        let wide = self.ink.texts.width(words, huge).unwrap_or(room).max(1.0) + 2.0;
        let by = by.min(room / wide).max(0.42);
        unsafe {
            let mut now = Matrix3x2::default();
            self.t.GetTransform(&mut now);
            self.t.SetTransform(&then(stretch(by, x, y), now));
            self.text(words, huge, c, rect(0.0, -30.0, room / by, 30.0));
            self.t.SetTransform(&now);
        }
        (wide * by).min(room)
    }

    /// One page of a look back at a week or a month.
    fn wrap(&mut self, f: &WrapFace, scene: &Scene) {
        let view = View::Open(Page::Wrap(f.size));
        let soft = thin(WHITE, 0.72);
        let glass = thin(WHITE, 0.13);
        for (month, name) in [(false, "Week"), (true, "Month")] {
            let (b, a) = (Button::Span(month), Back::span(month));
            let now = month == f.size.month;
            let back =
                if now { thin(WHITE, 0.2) } else { thin(WHITE, 0.1 * scene.over(b) as u8 as f32) };
            self.pill(back, of(a));
            let c = if now || scene.over(b) { WHITE } else { soft };
            self.text(name, &self.ink.texts.hint, c, of(a));
        }
        self.text(&f.words.when, &self.ink.texts.time_right, soft, rect(170.0, 11.0, 384.0, 35.0));
        if let Some(a) = area(view, Button::Leave) {
            self.back(Button::Leave, a, thin(TILE, 0.0), scene);
            self.cross(a.middle(), if scene.over(Button::Leave) { WHITE } else { soft });
        }
        let Some(w) = &f.wrap else {
            self.arrive(0);
            let texts = &self.ink.texts;
            self.text("Not enough music yet", &texts.note, WHITE, rect(20.0, 118.0, 420.0, 142.0));
            let about = "There’s a wrap once five songs played, and a new one every Monday";
            self.text(about, &texts.hint, soft, rect(20.0, 144.0, 420.0, 166.0));
            self.settle();
            return;
        };
        self.turn_sheets(f, w);
        // where one is, and on to the others
        let (many, y) = (f.size.sheets, places::BACK - 22.0);
        let long = (300.0 + 4.0) / many as f32;
        for i in 0..many {
            let left = 70.0 + long * i as f32;
            let r = rect(left, y - 1.5, left + long - 4.0, y + 1.5);
            self.pill(thin(WHITE, 0.28), r);
            // this one fills up, or empties when going back
            let part = match i.cmp(&f.size.at) {
                Ordering::Less => 1.0,
                Ordering::Equal if f.on || f.old.is_none() => ease(DECEL, self.age / 0.6),
                Ordering::Equal => 1.0,
                Ordering::Greater if i == f.size.at + 1 && !f.on && f.old.is_some() => {
                    1.0 - ease(DECEL, self.age / 0.6)
                }
                Ordering::Greater => 0.0,
            };
            if part > 0.02 {
                self.pill(WHITE, rect(r.left, r.top, r.left + (long - 4.0) * part, r.bottom));
            }
        }
        for (next, sign) in [(false, -1.0), (true, 1.0)] {
            let b = Button::Turn(next);
            let Some(a) = area(view, b) else { continue };
            self.back(b, a, glass, scene);
            let ((x, y), c) = (a.middle(), if scene.over(b) { WHITE } else { soft });
            self.line((x - 2.5 * sign, y - 5.0), (x + 2.5 * sign, y), 1.8, c);
            self.line((x + 2.5 * sign, y), (x - 2.5 * sign, y + 5.0), 1.8, c);
        }
    }

    /// The page that shows, and while it comes in the one that has to go.
    fn turn_sheets(&mut self, f: &WrapFace, w: &Wrap) {
        let (place, seen, age) = (self.place, self.seen, self.age);
        let way = if f.on { 1.0 } else { -1.0 };
        self.clip(rect(0.0, 40.0, WIDTH, places::BACK - 36.0));
        let mut late = 0.0;
        if let Some(old) = f.old {
            late = 0.08;
            let gone = age / 0.3;
            if gone < 1.0 {
                let gone = gone * gone;
                let by = 1.0 - 0.08 * gone;
                let x = WIDTH / 2.0 * (1.0 - by) - way * 110.0 * gone;
                self.enter(then(stretch(by, x, 150.0 * (1.0 - by)), place), seen * (1.0 - gone));
                self.age = 9.0;
                self.shapes(old, f, w);
                self.settle();
                self.wrap_sheet(old, f, w);
            }
            let come = ease(DECEL, (age - late) / 0.6);
            let x = way * 90.0 * (1.0 - come);
            self.enter(then(stretch(1.0, x, 0.0), place), seen * (come * 2.0).min(1.0));
        }
        self.age = age - late;
        self.shapes(f.sheet, f, w);
        self.settle();
        self.wrap_sheet(f.sheet, f, w);
        self.enter(place, seen);
        self.unclip();
        self.age = age;
    }

    /// What's on the move behind the words of a page.
    fn shapes(&mut self, sheet: Leaf, f: &WrapFace, w: &Wrap) {
        let (time, come) = (f.time, ease(DECEL, self.age / 1.1));
        // some number that's always the same for the same one
        let any = |i: usize, n: usize| {
            ((i as f64 * 12.9898 + n as f64 * 78.233).sin() * 43758.5453).rem_euclid(1.0) as f32
        };
        let circle = |part: f32| (part * std::f32::consts::TAU).sin_cos();
        match sheet {
            // rings that go out from the records, or from the middle of the last page
            Leaf::Opening | Leaf::Song | Leaf::Sum => {
                let (x, y, first, last, strength) = match sheet {
                    Leaf::Opening => (330.0, 158.0, 40.0, 210.0, 0.2),
                    Leaf::Song => (92.0, 152.0, 66.0, 150.0, 0.26),
                    _ => (220.0, 40.0, 60.0, 260.0, 0.12),
                };
                for i in 0..5 {
                    let part = (time * 0.07 + i as f32 / 5.0).fract();
                    let r = first + (last - first) * part * come;
                    let c = thin(WHITE, strength * (1.0 - part) * (part * 6.0).min(1.0) * come);
                    self.circle(c, (x, y), r, 1.6);
                }
            }
            // a clock with a mark for each minute
            Leaf::Total => {
                let (x, y, now) = (352.0, 116.0, (time * 0.05).fract());
                for i in 0..60 {
                    let part = i as f32 / 60.0;
                    if part > come {
                        break;
                    }
                    let (sin, cos) = circle(part);
                    // lights up as the hand goes by, and fades again
                    let since = (now - part).rem_euclid(1.0);
                    let c = thin(WHITE, 0.12 + 0.5 * (1.0 - since * 3.0).max(0.0));
                    let (near, far) = (if i % 5 == 0 { 44.0 } else { 49.0 }, 57.0);
                    let at = |r: f32| (x + sin * r, y - cos * r);
                    self.line(at(near), at(far), if i % 5 == 0 { 2.4 } else { 1.4 }, c);
                }
            }
            Leaf::Facts | Leaf::Hours => {
                for i in 0..6 {
                    let (sin, cos) = circle(time * (0.012 + 0.014 * any(i, 1)) + any(i, 2));
                    let (x, y) = (40.0 + 360.0 * any(i, 3) + 34.0 * sin, 150.0 + 80.0 * cos);
                    self.dot(thin(WHITE, 0.05), x, y, (26.0 + 40.0 * any(i, 4)) * come);
                }
            }
            // flies out from the middle, and then keeps falling slowly
            Leaf::Kind => {
                for i in 0..46 {
                    let (sin, cos) = circle(any(i, 5));
                    let far = ease(DECEL, (self.age - 0.35 - 0.1 * any(i, 6)) / 1.6);
                    if far <= 0.0 {
                        continue;
                    }
                    let (wide, high) = (90.0 + 190.0 * any(i, 7), 40.0 + 110.0 * any(i, 8));
                    let sway = circle(time * (0.05 + 0.08 * any(i, 9)) + any(i, 10));
                    let x = 200.0 + sin * wide * far + 7.0 * sway.0;
                    let fall = 150.0 + cos * high * far + 9.0 * time * (0.3 + 0.5 * any(i, 11));
                    let y = 34.0 + (fall - 34.0).rem_euclid(240.0);
                    let all = [&w.songs, &w.artists][i % 2];
                    let c = all.get(i % all.len().max(1)).map_or([1.0; 3], |t| t.1);
                    let c = if i % 5 == 0 { WHITE } else { full(shown(c)) };
                    // no wall of colour behind the words
                    let words = if x < 330.0 && (80.0..200.0).contains(&y) { 0.35 } else { 0.9 };
                    let (sin, cos) = circle(any(i, 12) + time * 0.06 * (any(i, 13) - 0.5));
                    let half = 3.0 + 3.0 * any(i, 14);
                    let (dx, dy) = (sin * half, cos * half);
                    self.line((x - dx, y - dy), (x + dx, y + dy), 4.0, thin(c, words * far));
                }
            }
            Leaf::Songs | Leaf::Artists | Leaf::Colours => {}
        }
    }

    /// The same as `arrive`, but after that many seconds.
    fn arrive_at(&mut self, after: f32) {
        self.arrive_by(after, 14.0);
    }

    fn arrive_by(&mut self, after: f32, down: f32) {
        let part = ease(DECEL, (self.age - 0.05 - after) / 0.5);
        self.see = self.seen * (part * 1.5).min(1.0);
        let place = then(stretch(1.0, 0.0, down * (1.0 - part)), self.place);
        unsafe { self.t.SetTransform(&place) };
    }

    /// Large words that come up letter by letter, or digits that roll to where they
    /// stop. Returns how wide they are.
    fn risen(&mut self, words: &str, by: f32, (x, y): (f32, f32), room: f32, after: f32) -> f32 {
        self.settle();
        let since = self.age - after;
        let letters: Vec<(usize, char)> = words.char_indices().collect();
        let each = (0.5 / letters.len().max(1) as f32).min(0.045);
        // some letters only look right together
        let apart =
            letters.iter().all(|(_, c)| *c < '\u{250}' || ('\u{2000}'..'\u{2070}').contains(c));
        if since > 1.7 || !apart || letters.len() > 40 {
            return self.grand(words, by, (x, y), room, WHITE);
        }
        let huge = self.ink.texts.huge.clone();
        let wide = self.ink.texts.width(words, &huge).unwrap_or(room).max(1.0) + 2.0;
        let by = by.min(room / wide).max(0.42);
        let base = then(stretch(by, x, y), self.place);
        unsafe {
            self.t.SetTransform(&base);
            let window = rect(-4.0, -20.0, (room / by).min(wide + 8.0), 29.0);
            self.t.PushAxisAlignedClip(&window, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        }
        let digits = letters.iter().any(|(_, c)| c.is_ascii_digit());
        for (i, (at, c)) in letters.iter().enumerate() {
            let left = self.ink.texts.width(&words[..*at], &huge).unwrap_or(0.0);
            let part = (since - each * i as f32) / if digits { 1.3 } else { 0.6 };
            if part <= 0.0 {
                continue;
            }
            let place = |down: f32| then(stretch(1.0, left, down), base);
            let r = rect(0.0, -30.0, 70.0, 30.0);
            if let Some(d) = c.to_digit(10).filter(|_| digits) {
                // further right goes round more often
                let all = (d + 10 * (1 + i as u32 / 2)) as f32;
                let at = all * ease(DECEL, part);
                for k in 0..2 {
                    let n = at.floor() + k as f32;
                    unsafe { self.t.SetTransform(&place(54.0 * (n - at))) };
                    self.text(&(n as u32 % 10).to_string(), &huge, WHITE, r);
                }
            } else {
                unsafe { self.t.SetTransform(&place(54.0 * (1.0 - ease(DECEL, part)))) };
                self.text(&c.to_string(), &huge, WHITE, r);
            }
        }
        unsafe {
            self.t.SetTransform(&self.place);
            self.t.PopAxisAlignedClip();
        }
        (wide * by).min(room)
    }

    /// A record in the colour of a song or with its cover, as far round as it is by now.
    fn record(
        &self,
        c: [f32; 3],
        cover: Option<&Portrait>,
        (x, y): (f32, f32),
        r: f32,
        turned: f32,
    ) {
        self.dot(full(BLACK), x, y, r);
        for i in 1..5 {
            self.circle(thin(WHITE, 0.09), (x, y), r * (0.42 + 0.115 * i as f32), 1.0);
        }
        // the light on it
        for half in [0.0, 0.5] {
            for i in 0..7 {
                let (sin, cos) =
                    ((turned + half + 0.008 * i as f32) * std::f32::consts::TAU).sin_cos();
                let at = |r: f32| (x + sin * r, y - cos * r);
                let c = thin(WHITE, 0.10 - 0.012 * (i as f32 - 3.0).abs() * 2.0);
                self.line(at(r * 0.46), at(r * 0.93), 1.6 * r / 66.0, c);
            }
        }
        self.dot(full(shown(c)), x, y, r * 0.4);
        let (sin, cos) = (turned * std::f32::consts::TAU).sin_cos();
        let seen = cover.map_or(0.0, |p| p.seen);
        let mark = thin(full(BLACK), 0.35 * (1.0 - seen));
        self.dot(mark, x + sin * r * 0.26, y - cos * r * 0.26, r * 0.05);
        if let Some(p) = cover {
            let half = r * 0.48;
            let all = rect(x - half, y - half, x + half, y + half);
            self.portrait(&p.face.small, all, half, turned, p.seen);
        }
        self.dot(full(BLACK), x, y, r * 0.06);
    }

    fn wrap_sheet(&mut self, sheet: Leaf, f: &WrapFace, w: &Wrap) {
        let soft = thin(WHITE, 0.72);
        let glass = thin(WHITE, 0.13);
        let month = f.size.month;
        let portrait = |list: usize, i: usize| f.faces[list].get(i).and_then(Option::as_ref);
        let either = |a: &'static str, b: &'static str| if month { b } else { a };
        let head = |s: &mut Self, words: &str| {
            s.arrive(0);
            s.text(words, &s.ink.texts.artist, soft, rect(20.0, 48.0, 420.0, 70.0));
        };
        let tile = |s: &Self, r: D2D_RECT_F, value: &str, name: &str| {
            s.rounded(glass, r, 14.0);
            let (left, wide) = (r.left + 13.0, r.right - r.left - 24.0);
            let y = (r.top + r.bottom) / 2.0;
            s.grand(value, 0.5, (left, y - 9.0), wide, WHITE);
            s.text(name, &s.ink.texts.time, soft, rect(left, y + 5.0, r.right - 4.0, y + 23.0));
        };
        match sheet {
            Leaf::Opening => {
                let places = [
                    (294.0, 148.0, 50.0),
                    (384.0, 104.0, 37.0),
                    (371.0, 196.0, 43.0),
                    (301.0, 227.0, 22.0),
                    (424.0, 148.0, 15.0),
                ];
                for (i, ((_, c), (x, y, r))) in w.songs.iter().zip(places).enumerate().rev() {
                    let part = (self.age - 0.12 - 0.09 * i as f32) / 0.8;
                    let come = ease(SPRING, part.clamp(0.0, 1.0));
                    self.see = self.seen * (part * 4.0).clamp(0.0, 1.0);
                    let x = x + 170.0 * (1.0 - come);
                    let turned = f.time * 0.12 + 0.2 * i as f32 - (1.0 - come);
                    self.record(*c, portrait(0, i), (x, y), r, turned);
                }
                let all = [either("Your week", "Your month"), "in music"];

                let texts = &self.ink.texts;
                let wide = |words: &str| texts.width(words, &texts.huge).unwrap_or(214.0) + 2.0;
                let by = all.iter().map(|w| 214.0 / wide(w)).fold(1.0, f32::min);
                for (i, words) in all.iter().enumerate() {
                    let at = (18.0, 128.0 + 48.0 * i as f32);
                    self.risen(words, by, at, 214.0, 0.25 + 0.22 * i as f32);
                }
                self.arrive_at(0.75);
                let words = &f.words.when;
                self.text(words, &self.ink.texts.artist, soft, rect(20.0, 206.0, 240.0, 228.0));
            }
            Leaf::Total => {
                let words = if w.whole { "You listened for" } else { "So far you listened for" };
                head(self, words);
                let minutes = (w.total / 60.0).round() as u64;
                let wide = self.risen(&grouped(minutes), 1.65, (18.0, 108.0), 290.0, 0.1);
                self.arrive_at(0.6);
                self.text(
                    "minutes",
                    &self.ink.texts.title,
                    WHITE,
                    rect(wide + 28.0, 108.0, 420.0, 134.0),
                );
                self.arrive_at(0.75);
                let below = w.compares().unwrap_or_else(|| match month {
                    false => "That was your week in music".into(),
                    true => "That was your month in music".into(),
                });
                self.text(&below, &self.ink.texts.artist, soft, rect(20.0, 149.0, 420.0, 173.0));
                let days = w.each.iter().filter(|s| **s > 0.0).count();
                let all =
                    [(w.count[0], "Songs"), (w.count[1], "Artists"), (days, "Days with music")];
                for (i, (n, name)) in all.into_iter().enumerate() {
                    self.arrive_by(0.85 + 0.1 * i as f32, 40.0);
                    let left = 20.0 + 136.0 * i as f32;
                    let r = rect(left, 188.0, left + 128.0, 250.0);
                    tile(self, r, &grouped(n as u64), name);
                }
            }
            Leaf::Song => {
                let Some((t, c)) = w.songs.first() else { return };
                // rolls in, and goes on turning
                let part = ((self.age - 0.05) / 0.9).clamp(0.0, 1.0);
                let come = ease(SPRING, part);
                self.see = self.seen * (part * 5.0).min(1.0);
                let turned = f.time * 0.18 - (1.0 - come) * 0.9;
                // with a cover, the record comes out from behind that
                let cover = portrait(0, 0).and_then(|p| Some((p.face.large.as_ref()?, p.seen)));
                let part = cover.map_or(0.0, |(_, seen)| seen);
                let to = |a: f32, b: f32| a + (b - a) * part;
                let out = ease(SPRING, ((self.age - 0.5) / 0.8).clamp(0.0, 1.0));
                let left = 170.0 * (1.0 - come);
                let at = (to(92.0, 80.0 + 30.0 * out) - left, 152.0);
                self.record(*c, portrait(0, 0), at, to(66.0, 54.0), turned);
                if let Some((p, seen)) = cover {
                    let r = rect(20.0 - left, 93.0, 138.0 - left, 211.0);
                    self.portrait(p, r, 12.0, 0.0, seen);
                }
                self.arrive_at(0.35);
                let words = either("Your song of the week", "Your song of the month");
                self.text(words, &self.ink.texts.artist, soft, rect(180.0, 86.0, 424.0, 108.0));
                self.risen(&t.name, 0.72, (180.0, 130.0), 240.0, 0.5);
                self.arrive_at(0.85);
                self.text(&t.by, &self.ink.texts.artist, WHITE, rect(180.0, 150.0, 420.0, 172.0));
                self.arrive_at(1.0);
                let words = format!("{}, {}", often(t.times), lasted(t.seconds));
                self.text(&words, &self.ink.texts.artist, soft, rect(180.0, 184.0, 420.0, 206.0));
            }
            Leaf::Songs | Leaf::Artists => {
                let songs = sheet == Leaf::Songs;
                let list = if songs { &w.songs } else { &w.artists };
                head(self, if songs { "Your songs" } else { "Your artists" });
                // the artists run for their places, day by day
                let along = ((self.age - 0.55) / 2.8).clamp(0.0, 1.0);
                let along = along * along * (3.0 - 2.0 * along);
                let days = w.race.iter().filter(|d| d.iter().any(|s| *s > 0.0)).count();
                let runs = !songs && list.len() > 1 && days > 1 && along < 1.0;
                let stands = if runs { w.standing(along) } else { Vec::new() };
                let now =
                    |i: usize| stands.get(i).copied().unwrap_or((list[i].0.seconds, i as f32));
                if runs {
                    let day = (along * f.words.each.len() as f32) as usize;
                    if let Some(day) = f.words.each.get(day) {
                        let texts = &self.ink.texts;
                        let r = rect(260.0, 48.0, 420.0, 70.0);
                        self.text(day, &texts.time_right, WHITE, r);
                    }
                }
                let most = (0..list.len()).map(|i| now(i).0).fold(1.0, f32::max);
                // all of them make room, even if one has no picture
                let faces = &f.faces[!songs as usize];
                let room = faces.iter().flatten().map(|p| p.seen).fold(0.0, f32::max);
                for (i, (t, c)) in list.iter().enumerate() {
                    let (seconds, place) = now(i);
                    // the songs from the last to the first
                    let last = list.len() - 1 - i;
                    let after = if songs { 0.1 + 0.16 * last as f32 } else { 0.06 * i as f32 };
                    self.arrive_by(after, if songs { 30.0 } else { 14.0 });
                    let y = 74.0 + 36.0 * place;
                    // as long as it played, next to the first one
                    let grown = ease(DECEL, (self.age - after - 0.1) / 0.7);
                    let part = (0.24 + 0.76 * seconds / most) * grown;
                    self.rounded(glass, rect(48.0, y, 420.0, y + 32.0), 10.0);
                    let end = 48.0 + 372.0 * part;
                    self.rounded(thin(full(shown(*c)), 0.62), rect(48.0, y, end, y + 32.0), 10.0);
                    if room > 0.0 {
                        let (r, round) = (rect(53.0, y + 4.0, 77.0, y + 28.0), [12.0, 6.0]);
                        let round = round[songs as usize];
                        self.rounded(thin(WHITE, 0.2 * room), r, round);
                        if let Some(p) = portrait(!songs as usize, i) {
                            self.portrait(&p.face.small, r, round, 0.0, p.seen);
                        }
                    }
                    let start = 60.0 + 26.0 * room;
                    let texts = &self.ink.texts;
                    self.text(
                        &(place.round() as usize + 1).to_string(),
                        &texts.note,
                        WHITE,
                        rect(16.0, y, 44.0, y + 32.0),
                    );
                    let text = if songs { often(t.times) } else { lasted(seconds) };
                    let right = 408.0 - texts.width(&text, &texts.time_right).unwrap_or(80.0);
                    self.text(
                        &text,
                        &texts.time_right,
                        WHITE,
                        rect(right - 4.0, y, 409.0, y + 32.0),
                    );
                    let name = texts.width(&t.name, &texts.artist).unwrap_or(0.0) + 2.0;
                    let r = rect(start, y, right - 10.0, y + 32.0);
                    self.text(&t.name, &texts.artist, WHITE, r);
                    if start + name + 60.0 < right && !t.by.is_empty() {
                        let r = rect(start + 8.0 + name, y + 1.0, right - 10.0, y + 32.0);
                        self.text(&t.by, &texts.time, soft, r);
                    }
                }
            }
            Leaf::Hours => {
                head(self, "Most of it plays at");
                self.risen(&f.words.hour, 1.0, (18.0, 91.0), 200.0, 0.15);
                self.arrive_at(0.5);
                let (_, long) = w.day();
                let words = format!("{}, {}", f.words.day, lasted(long));
                let texts = &self.ink.texts;
                self.text(
                    "Your day with the most",
                    &texts.time_right,
                    soft,
                    rect(200.0, 76.0, 420.0, 94.0),
                );
                self.text(&words, &texts.time_right, WHITE, rect(200.0, 93.0, 420.0, 113.0));
                self.settle();
                let (most, best) = (w.hours.iter().copied().fold(1.0, f32::max), w.hour());
                for (i, s) in w.hours.iter().enumerate() {
                    let left = 20.0 + 16.8 * i as f32;
                    let up = ((self.age - 0.3 - 0.025 * i as f32) / 0.7).clamp(0.0, 1.0);
                    // and a wave goes through them now and then
                    let far = (f.time * 0.12).fract() * 40.0 - 6.0 - i as f32;
                    let wave = 1.0 + 0.07 * (-far * far / 6.0).exp();
                    let high = 4.0 + 90.0 * s / most * ease(SPRING, up) * wave;
                    let c = if i == best { WHITE } else { thin(WHITE, 0.4) };
                    self.pill(c, rect(left, 228.0 - high, left + 12.6, 228.0));
                }
                for (i, h) in f.words.hours.iter().enumerate() {
                    let left = 20.0 + 100.8 * i as f32;
                    self.text(h, &self.ink.texts.time, soft, rect(left, 233.0, left + 90.0, 250.0));
                }
            }
            Leaf::Facts => {
                head(self, "A closer look");
                for (i, (value, name)) in w.facts().iter().enumerate() {
                    self.arrive_by(0.1 + 0.13 * i as f32, 44.0);
                    let (left, top) = (20.0 + 204.0 * (i % 2) as f32, 76.0 + 90.0 * (i / 2) as f32);
                    tile(self, rect(left, top, left + 196.0, top + 82.0), value, name);
                }
            }
            Leaf::Colours => {
                head(self, either("The colours of your week", "The colours of your month"));
                let n = w.stripes.len().max(1) as f32;
                let (gap, named) = (if n > 12.0 { 3.0 } else { 8.0 }, !f.words.days.is_empty());
                let wide = (400.0 - gap * (n - 1.0)) / n;
                let (top, foot) = (78.0, if named { 228.0 } else { 250.0 });
                for (i, day) in w.stripes.iter().enumerate() {
                    let after = 0.9 * i as f32 / n;
                    self.arrive_at(after);
                    let left = 20.0 + (wide + gap) * i as f32;
                    let place = rect(left, top, left + wide, foot);
                    let round = (wide / 2.0).min(10.0);
                    self.rounded(glass, place, round);
                    let mut y = top;
                    let total: f32 = day.iter().map(|(_, s)| s).sum();
                    let long = (foot - top) * ease(DECEL, (self.age - 0.1 - after) / 0.9);
                    for (n, (c, s)) in day.iter().enumerate() {
                        let end = y + long * s / total;
                        // round only where the day starts and ends
                        let (r, c) = (rect(left, y, left + wide, end), full(shown(*c)));
                        let (first, last) = (n == 0, n + 1 == day.len());
                        self.rounded(
                            c,
                            r,
                            if first || last { round.min((end - y) / 2.0) } else { 0.0 },
                        );
                        let half = (y + end) / 2.0;
                        if first && !last {
                            self.rounded(c, rect(left, half, left + wide, end), 0.0);
                        } else if last && !first {
                            self.rounded(c, rect(left, y, left + wide, half), 0.0);
                        }
                        y = end;
                    }
                    if let Some(name) = f.words.days.get(i) {
                        let r = rect(left - 6.0, 233.0, left + wide + 6.0, 251.0);
                        self.text(name, &self.ink.texts.time_middle, soft, r);
                    }
                }
            }
            Leaf::Kind => {
                let (name, why) = w.kind.says();
                self.arrive(0);
                let words = either("This week you were", "This month you were");
                let texts = &self.ink.texts;
                self.text(words, &texts.artist, soft, rect(20.0, 92.0, 420.0, 114.0));
                self.risen(name, 1.15, (18.0, 142.0), 400.0, 0.3);
                self.arrive_at(0.8);
                self.text(why, &self.ink.texts.artist, WHITE, rect(20.0, 172.0, 424.0, 196.0));
            }
            Leaf::Sum => {
                head(self, either("Your week at a glance", "Your month at a glance"));
                for (i, (name, list)) in
                    [("Songs", &w.songs), ("Artists", &w.artists)].into_iter().enumerate()
                {
                    let after = 0.1 + 0.14 * i as f32;
                    self.arrive_by(after, 40.0);
                    let left = 20.0 + 204.0 * i as f32;
                    self.rounded(glass, rect(left, 76.0, left + 196.0, 182.0), 14.0);
                    let r = rect(left + 13.0, 81.0, left + 184.0, 101.0);
                    self.text(name, &self.ink.texts.time, soft, r);
                    for (n, (t, c)) in list.iter().take(3).enumerate() {
                        self.arrive_by(after + 0.2 + 0.08 * n as f32, 20.0);
                        let y = 113.0 + 24.0 * n as f32;
                        let p = portrait(i, n);
                        let part = p.map_or(0.0, |p| p.seen);
                        self.dot(full(shown(*c)), left + 19.0, y, 5.0 + 4.0 * part);
                        if let Some(p) = p {
                            let r = rect(left + 9.0, y - 10.0, left + 29.0, y + 10.0);
                            self.portrait(&p.face.small, r, [5.0, 10.0][i], 0.0, p.seen);
                        }
                        let r = rect(left + 33.0 + 4.0 * part, y - 11.0, left + 188.0, y + 11.0);
                        self.text(&t.name, &self.ink.texts.artist, WHITE, r);
                    }
                }
                let minutes = grouped((w.total / 60.0).round() as u64);
                let all = [
                    (minutes, "minutes"),
                    (f.words.hour.clone(), "Your hour"),
                    (w.kind.says().0.into(), "Your style"),
                ];
                for (i, (value, name)) in all.into_iter().enumerate() {
                    self.arrive_by(0.45 + 0.1 * i as f32, 40.0);
                    let left = [20.0, 134.0, 248.0][i];
                    let right = [126.0, 240.0, 420.0][i];
                    tile(self, rect(left, 190.0, right, 250.0), &value, name);
                }
            }
        }
    }

    fn circle(&self, c: Paint, (x, y): (f32, f32), r: f32, wide: f32) {
        self.line_box(rect(x - r, y - r, x + r, y + r), r, wide, c);
    }

    /// The names of the lists that share a page, with this one marked.
    fn heads(&self, panes: Panes, pane: Pane, scene: &Scene) {
        for (p, a) in panes.heads(pane.tab()) {
            let (now, over) = (p == pane, scene.over(Button::Pane(p)));
            let back = if now { GROOVE } else { thin(TILE, if over { 1.0 } else { 0.0 }) };
            self.pill(back, of(a));
            let c = if now || over { WHITE } else { GREY };
            self.text(p.name(), &self.ink.texts.hint, c, of(a));
        }
    }

    /// One of the lists: notes, what was copied, downloads and so on.
    fn board(&mut self, b: &BoardFace, scene: &Scene) -> Result<()> {
        let (board, view) = (b.board, View::Open(Page::Board(b.board)));
        self.heads(board.panes, board.pane, scene);
        let texts = &self.ink.texts;
        let leaves = area(view, Button::Leave);
        let right = leaves.map_or(420.0, |a| a.left - 8.0);
        if !board.records {
            self.text(&b.head, &texts.time_right, GREY, rect(170.0, 11.0, right, 35.0));
        }
        if let Some(a) = leaves {
            let over = scene.over(Button::Leave);
            self.back(Button::Leave, a, thin(TILE, 0.0), scene);
            self.cross(a.middle(), if over { WHITE } else { GREY });
        }
        self.button(Button::Clear, "Clear", TILE, GREY, view, scene);
        self.button(Button::Folder, "Folder", TILE, GREY, view, scene);
        if let Some(a) = area(view, Button::Write) {
            self.arrive(0);
            let r = of(a);
            let edge = if b.typed.is_some() { self.tint() } else { GROOVE };
            self.rounded(TILE, r, 12.0);
            self.line_box(r, 12.0, 1.4, edge);
            let end = if b.comes.is_empty() {
                r.right
            } else {
                let wide = self.ink.wide(&b.comes).min(200.0);
                let at = rect(r.right - 14.0 - wide, r.top, r.right - 14.0, r.bottom);
                self.text(&b.comes, &self.ink.texts.small_title, self.tint(), at);
                at.left - 2.0
            };
            self.field(
                b.typed.as_ref(),
                if board.pane == Pane::Notes { "A note, or call Sam at 6" } else { "Search" },
                rect(r.left, r.top, end, r.bottom),
            );
        }
        if let Some(h) = b.hears.as_ref().filter(|_| board.records) {
            let line = area(view, Button::Record).map_or(382.0, |a| a.left - 6.0);
            let r = Board::hears();
            self.rounded(TILE, rect(16.0, r.top - 7.0, line, r.bottom + 7.0), 12.0);
            if let Some(a) = area(view, Button::Delete) {
                let over = scene.over(Button::Delete);
                let (x, y) = a.middle();
                self.sign(sign::BIN, false, if over { RED } else { GREY }, x, y);
            }
            let time = rect(58.0, r.top - 7.0, r.left - 4.0, r.bottom + 7.0);
            self.text(&b.head, &self.ink.texts.small_title, RED, time);
            self.hears(h, of(r), WHITE);
        }
        if let Some(a) = area(view, Button::Record) {
            let back = if board.records { thin(RED, 0.25) } else { TILE };
            self.back(Button::Record, a, back, scene);
            let (x, y) = a.middle();
            if board.records {
                self.rounded(RED, rect(x - 5.5, y - 5.5, x + 5.5, y + 5.5), 3.0);
            } else {
                let c = if scene.over(Button::Record) { WHITE } else { GREY };
                self.sign(sign::MICROPHONE, false, c, x, y);
            }
        }
        if b.rows.is_empty() {
            let top = board.height() - 54.0;
            let texts = &self.ink.texts;
            self.text(b.empty[0], &texts.note, WHITE, rect(20.0, top, 420.0, top + 24.0));
            self.text(b.empty[1], &texts.hint, GREY, rect(20.0, top + 24.0, 420.0, top + 44.0));
        }
        for (i, row) in b.rows.iter().enumerate() {
            let Some(a) = area(view, Button::Row(i)) else { continue };
            self.arrive(i + 1);
            self.row(i, row, a, view, scene)?;
        }
        self.settle();
        Ok(())
    }

    /// A picture of someone or something, or the first letter until it's there.
    pub fn likeness(&self, by: Option<&Emblem>, name: &str, r: D2D_RECT_F, round: f32) {
        match by.and_then(Emblem::picture) {
            Some(p) => self.portrait(p, r, round, 0.0, 1.0),
            None => {
                self.rounded(GROOVE, r, round);
                let first = name.chars().next().unwrap_or('?').to_uppercase().to_string();
                self.text(&first, &self.ink.texts.hint, GREY, r);
            }
        }
    }

    /// How its checks went, on the corner of a picture.
    fn fate(&self, run: Run, x: f32, y: f32) {
        let c = match run {
            Run::None => return,
            Run::Busy => AMBER,
            Run::Passed => GREEN,
            Run::Failed => RED,
        };
        self.dot(full(BLACK), x, y, 5.5);
        self.dot(c, x, y, 3.8);
    }

    /// The repositories on GitHub: who waits for what, and on the big island one of them
    /// next to that.
    fn hub(&mut self, h: &HubFace, scene: &Scene) -> Result<()> {
        let (size, view) = (h.size, View::Open(Page::Hub(h.size)));
        let (left, right) = size.sides();
        let texts = &self.ink.texts;
        if size.repos == 0 {
            let y = size.empty();
            self.text(h.empty[0], &texts.note, WHITE, rect(0.0, y + 16.0, WIDTH, y + 40.0));
            self.text(h.empty[1], &texts.hint, GREY, rect(0.0, y + 40.0, WIDTH, y + 60.0));
            self.button(Button::Repos, "Repositories", TILE, WHITE, view, scene);
            return Ok(());
        }
        for (i, (icon, name, on)) in h.repos.iter().enumerate() {
            let Some(a) = area(view, Button::Repo(i)) else { continue };
            let ((x, y), over) = (a.middle(), scene.over(Button::Repo(i)));
            if *on == Some(true) || over {
                self.rounded(if over { GROOVE } else { TILE }, of(a), 9.0);
            }
            if *on == Some(false) && !over {
                self.see = self.seen * 0.45;
            }
            self.likeness(icon.as_ref(), name, rect(x - 11.0, y - 11.0, x + 11.0, y + 11.0), 6.0);
            self.see = self.seen;
        }
        let end = if size.large { right - 8.0 } else { size.actions().left - 4.0 };
        self.text(&h.head, &texts.time_right, GREY, rect(left + 226.0, 7.0, end, 37.0));
        if !size.large {
            let (a, over) = (size.actions(), scene.over(Button::Actions));
            if over {
                self.back(Button::Actions, a, TILE, scene);
            }
            let c = if over { WHITE } else { thin(WHITE, 0.8) };
            self.glyph(What::Actions, c, a.middle().0, a.middle().1);
        }
        if h.rows.is_empty() {
            let r = rect(left + 8.0, 44.0, right, 68.0);
            self.text(h.empty[0], &texts.small_title, WHITE, r);
            self.text(h.empty[1], &texts.time, GREY, rect(r.left, 66.0, right, 88.0));
        }
        for (i, row) in h.rows.iter().enumerate() {
            let a = size.row(i);
            self.arrive(i + 1);
            if scene.over(Button::Row(i)) {
                self.back(Button::Row(i), a, thin(TILE, 0.4), scene);
            }
            let texts = &self.ink.texts;
            let (x, y) = (a.left + 24.0, a.middle().1);
            let r = rect(x - 14.0, y - 14.0, x + 14.0, y + 14.0);
            self.likeness(row.by.as_ref(), &row.name, r, 14.0);
            let busy = row.run == Run::Busy;
            if !busy {
                self.fate(row.run, x + 10.5, y + 10.5);
            }
            // whoever gave a review, over each other, ends where the count begins
            let mut end = a.right - if row.lines.is_some() { 84.0 } else { 66.0 };
            for by in row.people.iter().rev() {
                let r = rect(end - 20.0, y - 10.0, end, y + 10.0);
                self.dot(full(BLACK), end - 10.0, y, 11.5);
                self.likeness(Some(by), "", r, 10.0);
                end -= 14.0;
            }
            let words = a.left + 48.0;
            let end = if row.people.is_empty() { end } else { end - 12.0 };
            let r = rect(words, y - 20.0, end, y + 1.0);
            self.text(&row.title, &texts.small_title, WHITE, r);
            let c = if row.yours { self.tint() } else { GREY };
            self.glyph(row.what, c, words + 6.0, y + 9.5);
            self.text(&row.about, &texts.time, c, rect(words + 17.0, y - 1.0, end, y + 19.0));
            if busy {
                let (y, r) = if row.lines.is_some() { (y - 9.0, 5.0) } else { (y, 6.5) };
                self.ring(row.part, AMBER, a.right - 52.0, y, r)?;
            }
            let c = if busy { AMBER } else { GREY };
            let count = |top: f32, bottom: f32| rect(a.right - 64.0, top, a.right - 8.0, bottom);
            match row.lines {
                Some((new, gone)) => {
                    self.text(&row.count, &texts.time_right, c, count(y - 19.0, y + 1.0));
                    // there's little room
                    let few = |n: u64| match n {
                        0..10_000 => n.to_string(),
                        _ => format!("{}k", n / 1000),
                    };
                    let (new, gone) = (few(new), few(gone));
                    let wide = self.ink.wide(&format!("−{gone}")).min(40.0);
                    let r = count(y - 1.0, y + 19.0);
                    self.text(&format!("−{gone}"), &texts.time_right, thin(RED, 0.85), r);
                    let r = rect(r.left - 20.0, r.top, r.right - wide, r.bottom);
                    self.text(&format!("+{new}"), &texts.time_right, thin(GREEN, 0.85), r);
                }
                None => self.text(&row.count, &texts.time_right, c, count(y - 11.0, y + 11.0)),
            }
        }
        self.settle();
        let Some(s) = &h.side else { return Ok(()) };
        self.arrive(1);
        self.repository(s, view, scene);
        self.settle();
        Ok(())
    }

    /// Everything about one of them.
    fn repository(&self, s: &HubSide, view: View, scene: &Scene) {
        let (texts, r) = (&self.ink.texts, of(Hub::SIDE));
        self.rounded(thin(TILE, 0.75), r, 16.0);
        if let Some(a) = area(view, Button::Site) {
            if scene.over(Button::Site) {
                self.back(Button::Site, a, thin(TILE, 0.4), scene);
            }
            let (x, y) = (a.left + 28.0, a.middle().1);
            let icon = rect(x - 19.0, y - 19.0, x + 19.0, y + 19.0);
            self.likeness(s.icon.as_ref(), &s.name, icon, 9.0);
            let left = x + 31.0;
            self.text(&s.name, &texts.title, WHITE, rect(left, y - 22.0, a.right - 6.0, y + 2.0));
            self.text(&s.whose, &texts.time, GREY, rect(left, y, a.right - 6.0, y + 20.0));
        }
        let left = r.left + 18.0;
        let label = if s.version.is_some() { "Latest version" } else { "No version yet" };
        self.text(label, &texts.time, GREY, rect(left, 74.0, r.right - 18.0, 102.0));
        if let (Some(tag), Some(a)) = (&s.version, area(view, Button::Version)) {
            let r = self.back(Button::Version, a, TILE, scene);
            self.text(tag, &texts.label, WHITE, r);
        }
        self.text("Branches", &texts.time, GREY, rect(left, 112.0, r.right, 134.0));
        if let Some(a) = area(view, Button::Actions) {
            let r = self.back(Button::Actions, a, TILE, scene);
            self.glyph(What::Actions, WHITE, r.left + 17.0, a.middle().1);
            self.text(
                "Actions",
                &texts.time_middle,
                WHITE,
                rect(r.left + 22.0, r.top, r.right, r.bottom),
            );
        }
        for (i, b) in s.branches.iter().enumerate() {
            let Some(a) = area(view, Button::Branch(i)) else { continue };
            if scene.over(Button::Branch(i)) {
                self.back(Button::Branch(i), a, thin(TILE, 0.4), scene);
            }
            let (x, y) = (a.left + 22.0, a.middle().1);
            let face = rect(x - 11.0, y - 11.0, x + 11.0, y + 11.0);
            self.likeness(b.by.as_ref(), &b.person, face, 11.0);
            self.fate(b.run, x + 8.5, y + 8.5);
            let (left, right) = (a.left + 42.0, a.right - 58.0);
            self.text(&b.name, &texts.small_title, WHITE, rect(left, y - 18.0, right, y + 1.0));
            self.text(&b.words, &texts.time, GREY, rect(left, y - 1.0, right, y + 17.0));
            let r = rect(right, a.top, a.right - 10.0, a.bottom);
            self.text(&b.when, &texts.time_right, GREY, r);
        }
        let wide = (r.right - r.left - 24.0) / 3.0;
        for (i, name) in ["Open pulls", "Issues", "Stars"].into_iter().enumerate() {
            let x = r.left + 12.0 + wide * i as f32;
            let count = short(s.counts[i]);
            self.text(&count, &texts.label, WHITE, rect(x, 333.0, x + wide, 353.0));
            self.text(name, &texts.time_middle, GREY, rect(x, 352.0, x + wide, 371.0));
        }
    }

    /// One of the pull requests, a commit in it, what that changed, or who did it.
    fn inside(&mut self, i: &InsideFace, scene: &Scene) {
        let (size, view) = (i.size, View::Open(Page::Inside(i.size)));
        let (left, right) = size.sides();
        let there = |b| area(view, b);
        for b in [Button::Before, Button::Site, Button::Person, Button::Fold] {
            let Some(a) = there(b) else { continue };
            let over = scene.over(b);
            if over {
                self.back(b, a, TILE, scene);
            }
            let ((x, y), c) = (a.middle(), if over { WHITE } else { thin(WHITE, 0.8) });
            match b {
                Button::Before => {
                    self.line((x + 2.5, y - 5.5), (x - 3.0, y), 1.7, c);
                    self.line((x - 3.0, y), (x + 2.5, y + 5.5), 1.7, c);
                }
                Button::Site => self.sign(sign::GLOBE, false, c, x, y),
                // where the pull request goes, and where it comes back from
                Button::Fold => {
                    let to = if size.panel == Panel::Open { 1.5 } else { -1.5 };
                    let y = if size.panel == Panel::Open { y } else { a.top + 20.0 };
                    for x in [x - 2.5, x + 2.5] {
                        self.line((x - to, y - 4.0), (x + to, y), 1.6, c);
                        self.line((x + to, y), (x - to, y + 4.0), 1.6, c);
                    }
                }
                _ => {}
            }
        }
        let texts = &self.ink.texts;
        let is_person = size.inner == Inner::Person;
        let mut words = left + 42.0;
        if !is_person && size.person {
            let (x, y) = (left + 52.0, 26.0);
            let face = rect(x - 13.0, y - 13.0, x + 13.0, y + 13.0);
            self.likeness(i.by.as_ref(), &i.name, face, 13.0);
            words = left + 76.0;
        }
        let mut end = there(Button::Site).map_or(right, |a| a.left) - 8.0;
        if let Some(a) = there(Button::Checks) {
            let r = self.back(Button::Checks, a, TILE, scene);
            self.state(i.checks, false, a.left + 15.0, a.middle().1, 6.5);
            let r = rect(r.left + 22.0, r.top, r.right - 5.0, r.bottom);
            self.text("Checks", &texts.time_middle, WHITE, r);
            end = a.left - 10.0;
        }
        let small = !size.both();
        let paints = Paints::of(i.dye);
        // there's more room for the title if they're below it
        let mut foot = end;
        // but what it is comes first
        let label = texts.width(&i.label, &texts.time).unwrap_or(0.0) + 32.0;
        if i.lines != (0, 0) && !(size.panel == Panel::Open && end - words - label < 90.0) {
            foot = self.lines_of(i.lines, &paints, end, if small { 35.0 } else { 26.0 }) - 10.0;
            end = if small { end } else { foot };
        }
        if is_person {
            self.text("Profile", &texts.small_title, GREY, rect(words, 10.0, end, 42.0));
        } else {
            self.text(&i.title, &texts.small_title, WHITE, rect(words, 5.0, end, 25.0));
            let mut from = words;
            if i.what != What::Nothing {
                from = self.chip(i.what, &i.label, words, 35.0, foot - words) + 8.0;
            }
            if foot - from > 50.0 {
                self.text(&i.about, &texts.time, GREY, rect(from, 25.0, foot, 45.0));
            }
        }
        let lists = i.rows.is_empty() && i.leaves.is_empty() && i.steps.is_empty();
        let nothing = lists && i.sheet.is_none() && size.inner != Inner::Words;
        if let Some(p) = &i.person {
            self.person(p, i);
        } else if nothing {
            let y = if size.large { 180.0 } else { 52.0 };
            self.text(i.empty[0], &texts.note, WHITE, rect(left, y, right, y + 24.0));
            self.text(i.empty[1], &texts.hint, GREY, rect(left, y + 24.0, right, y + 44.0));
        }
        for (n, row) in i.rows.iter().enumerate() {
            let a = size.row(n);
            self.arrive(n + 1);
            if scene.over(Button::Row(n)) {
                self.back(Button::Row(n), a, thin(TILE, 0.4), scene);
            }
            let texts = &self.ink.texts;
            let maker = Button::Face(n);
            if let Some(a) = there(maker).filter(|_| scene.over(maker)) {
                self.back(maker, a, TILE, scene);
            }
            let (x, y) = (a.left + 24.0, a.middle().1);
            match row.what {
                What::Actions => self.state(row.run, row.idle, x, y, 10.0),
                What::Nothing => {
                    let face = rect(x - 13.0, y - 13.0, x + 13.0, y + 13.0);
                    self.likeness(row.by.as_ref(), &row.name, face, 13.0);
                    self.fate(row.run, x + 9.5, y + 9.5);
                }
                what => {
                    self.dot(TILE, x, y, 13.0);
                    self.glyph(what, WHITE, x, y);
                }
            }
            let (from, to) =
                (a.left + 48.0, a.right - if row.what == What::Actions { 96.0 } else { 70.0 });
            self.text(&row.words, &texts.small_title, WHITE, rect(from, y - 20.0, to, y + 1.0));
            self.text(&row.about, &texts.time, GREY, rect(from, y - 1.0, to, y + 19.0));
            let end = a.right - 10.0;
            let high = if row.foot.is_empty() { y - 11.0 } else { y - 20.0 };
            let r = rect(to, high, end, high + 22.0);
            self.text(&row.when, &texts.time_right, GREY, r);
            if !row.foot.is_empty() {
                let r = rect(to, y - 1.0, end, y + 19.0);
                self.text(&row.foot, &texts.time_right, GREY, r);
                if row.pull {
                    let wide = texts.width(&row.foot, &texts.time).unwrap_or(24.0);
                    self.glyph(What::Pull(None, false), GREY, end - wide - 10.0, y + 9.5);
                }
            }
            if row.lines != (0, 0) {
                self.lines_of(row.lines, &paints, end, y);
            }
        }
        for (n, step) in i.steps.iter().enumerate() {
            self.arrive(n / 3 + 1);
            self.step(step, n, size, scene);
        }
        for (n, leaf) in i.leaves.iter().enumerate() {
            self.arrive(n / 3 + 1);
            self.leaf(leaf, n, i, &paints, scene);
        }
        for (n, (words, stage)) in i.acts.iter().enumerate() {
            let (back, ink) = match stage {
                Stage::Usual => (TILE, WHITE),
                Stage::Sure => (GREEN, full(BLACK)),
                Stage::Busy => (TILE, GREY),
                Stage::No => (TILE, RED),
            };
            self.button(Button::Act(n), words, back, ink, view, scene);
        }
        self.settle();
        if let Some(at) = i.at {
            let (first, last) = (size.row(0), size.row(size.rows.max(1) - 1));
            self.thumb(at, first.right + 4.0, first.top + 4.0, last.bottom - 4.0);
        }
        if let (Some(c), Some(a)) = (&i.sheet, size.sheet()) {
            self.code(c, a, i, &paints);
        }
        match (&i.talk, size.talk()) {
            (Some(t), Some(a)) if size.inner == Inner::Words => self.talk(t, a, 0.0, 1.0),
            _ if size.panel != Panel::None => self.panel(i),
            _ => {}
        }
    }

    /// The pull request on the right, or what's left of it.
    fn panel(&mut self, i: &InsideFace) {
        let (texts, fold) = (&self.ink.texts, i.fold.clamp(0.0, 1.0));
        let (p, s) = (Inside::PANEL, of(Inside::STRIP));
        if fold > 0.0 {
            self.see = self.seen * fold;
            if i.size.panel == Panel::Folded {
                self.rounded(thin(TILE, 0.75), s, 14.0);
            }
            let x = (s.left + s.right) / 2.0;
            self.glyph(i.pull.0, i.pull.0.paint(), x, s.top + 48.0);
            // along the strip, from top to bottom
            let y = s.top + 130.0;
            let turned = then(around(x, y, 1.0, 90.0, 0.0), self.place);
            unsafe { self.t.SetTransform(&turned) };
            let r = rect(x - 66.0, y - 10.0, x + 66.0, y + 10.0);
            self.text("Description", &texts.time, GREY, r);
            self.settle();
        }
        if fold < 1.0 {
            let (away, seen) = (36.0 * fold, (1.0 - 2.0 * fold).max(0.0));
            self.see = self.seen * seen;
            unsafe { self.t.SetTransform(&then(stretch(1.0, away, 0.0), self.place)) };
            self.rounded(thin(TILE, 0.75), of(p), 16.0);
            self.chip(i.pull.0, &i.pull.1, p.left + 42.0, 29.0, p.right - p.left - 84.0);
            self.settle();
            if let Some(t) = &i.talk {
                self.talk(t, Inside::TALK, away, seen);
            }
        }
    }

    /// What someone wrote, moved to the right and only partly in sight if it's to be.
    fn talk(&mut self, t: &TalkFace, a: Area, away: f32, seen: f32) {
        self.clip(rect(a.left - 4.0, a.top, a.right + 4.0, a.bottom));
        self.see = self.seen * seen;
        unsafe { self.t.SetTransform(&then(stretch(1.0, away, 0.0), self.place)) };
        for b in &t.blocks {
            self.block(b, a);
        }
        self.unclip();
        if let Some(at) = t.at.filter(|_| seen >= 1.0) {
            self.thumb(at, a.right + 9.0, a.top, a.bottom);
        }
    }

    fn block(&self, f: &BlockFace, a: Area) {
        let (texts, b) = (&self.ink.texts, &f.block);
        let (y, bottom) = (a.top + f.top, a.top + f.top + f.high);
        let left = a.left + b.shape.inset();
        match b.shape {
            post::Shape::Rule => return self.flat(TILE, rect(a.left, y, a.right, y + 1.0)),
            post::Shape::Who => {
                let face = rect(a.left, y + 1.0, a.left + 20.0, y + 21.0);
                self.likeness(f.by.as_ref(), &b.by.name, face, 10.0);
                let end = a.right - texts.width(&f.when, &texts.time).unwrap_or(30.0) - 10.0;
                let wide = self.ink.wide(&b.by.name).min(end - left);
                self.text(
                    &b.by.name,
                    &texts.small_title,
                    WHITE,
                    rect(left, y, left + wide + 2.0, bottom),
                );
                self.text(&b.text, &texts.time, GREY, rect(left + wide + 6.0, y, end, bottom));
                return self.text(&f.when, &texts.time_right, GREY, rect(end, y, a.right, bottom));
            }
            post::Shape::Fact(run) => {
                let (x, y) = (a.left + 8.0, y + 9.0);
                match b.mark.as_str() {
                    "branch" => self.glyph(What::Branch, GREY, x, y),
                    "file" => self.glyph(What::Changes, GREY, x, y),
                    "label" => self.line_circle(x, y, 3.5, 1.4, GREY),
                    _ => self.state(run, false, x, y, 6.5),
                }
                return self.text(
                    &b.text,
                    &texts.time,
                    QUIET,
                    rect(left, y - 9.0, a.right, y + 9.0),
                );
            }
            post::Shape::Quote => {
                self.pill(FAINT, rect(a.left + 1.0, y, a.left + 3.5, bottom));
            }
            post::Shape::Code => self.rounded(TILE, rect(a.left, y, a.right, bottom), 8.0),
            post::Shape::Point(_) => {
                let (x, y) = (left - 10.0, y + 8.5);
                match b.mark.as_str() {
                    "☐" | "☑" => {
                        self.rounded(FAINT, rect(x - 5.0, y - 5.0, x + 5.0, y + 5.0), 3.0);
                        if b.mark == "☑" {
                            self.line((x - 2.6, y + 0.2), (x - 0.7, y + 2.1), 1.5, WHITE);
                            self.line((x - 0.7, y + 2.1), (x + 2.8, y - 2.0), 1.5, WHITE);
                        }
                    }
                    mark => {
                        let r = rect(left - 16.0, y - 8.5, left, y + 8.5);
                        self.text(mark, &texts.time, GREY, r);
                    }
                }
            }
            _ => {}
        }
        let Ok(l) = texts.block(b, a.right - a.left) else { return };
        let top = if b.shape == post::Shape::Code { y + 7.0 } else { y };
        // what's code within a line has something below it
        for (from, to) in &b.code {
            let mut all = [DWRITE_HIT_TEST_METRICS::default(); 8];
            let mut many = 0;
            let of = unsafe {
                l.HitTestTextRange(*from, to - from, left, top, Some(&mut all), &mut many)
            };
            for m in all.iter().take(if of.is_ok() { many as usize } else { 0 }) {
                let r = rect(m.left - 2.0, m.top + 1.0, m.left + m.width + 2.0, m.top + 16.0);
                self.rounded(TILE, r, 3.5);
            }
        }
        let c = match b.shape {
            post::Shape::Title | post::Shape::Head => WHITE,
            post::Shape::Quote => GREY,
            _ if b.ours => GREY,
            _ => thin(WHITE, 0.86),
        };
        let (at, options) = (Vector2 { x: left, y: top }, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        unsafe { self.t.DrawTextLayout(at, &l, self.colour(c), options) };
    }

    /// What something is, in a few words. Returns where that ends.
    fn chip(&self, what: What, words: &str, x: f32, y: f32, most: f32) -> f32 {
        let (texts, c) = (&self.ink.texts, what.paint());
        let wide = texts.width(words, &texts.time).unwrap_or(80.0) + 32.0;
        let end = x + wide.min(most.max(24.0));
        self.pill(thin(c, 0.13), rect(x, y - 9.0, end, y + 9.0));
        self.glyph(what, c, x + 12.0, y);
        self.text(words, &texts.time, c, rect(x + 22.0, y - 10.0, end - 7.0, y + 9.0));
        end
    }

    /// The sign for it, as people know it from GitHub.
    fn glyph(&self, what: What, c: Paint, x: f32, y: f32) {
        let line = |from: (f32, f32), to: (f32, f32)| {
            self.line((x + from.0, y + from.1), (x + to.0, y + to.1), 1.4, c);
        };
        let ring = |dx: f32, dy: f32| self.line_circle(x + dx, y + dy, 1.7, 1.3, c);
        match what {
            What::Nothing => {}
            What::Pull(..) => {
                ring(-3.8, -3.8);
                ring(-3.8, 3.8);
                line((-3.8, -2.0), (-3.8, 2.0));
                ring(3.8, 3.8);
                line((3.8, 2.0), (3.8, -3.6));
                line((3.8, -3.6), (0.6, -3.6));
                line((0.6, -3.6), (2.2, -5.4));
                line((0.6, -3.6), (2.2, -1.8));
            }
            What::Commit => {
                self.line_circle(x, y, 2.7, 1.4, c);
                line((-6.0, 0.0), (-2.8, 0.0));
                line((2.8, 0.0), (6.0, 0.0));
            }
            What::Branch => {
                ring(-3.2, -3.8);
                ring(-3.2, 3.8);
                line((-3.2, -2.0), (-3.2, 2.0));
                ring(3.6, -3.8);
                line((3.6, -2.0), (3.2, 0.2));
                line((3.2, 0.2), (-3.0, 1.0));
            }
            What::Changes => {
                line((-3.0, -3.0), (3.0, -3.0));
                line((0.0, -6.0), (0.0, 0.0));
                line((-3.0, 4.0), (3.0, 4.0));
            }
            What::Words => {
                line((-5.0, -3.8), (5.0, -3.8));
                line((-5.0, 0.0), (5.0, 0.0));
                line((-5.0, 3.8), (1.0, 3.8));
            }
            What::Actions => {
                self.line_circle(x, y, 5.8, 1.3, c);
                line((-1.4, -2.4), (2.4, 0.0));
                line((2.4, 0.0), (-1.4, 2.4));
                line((-1.4, 2.4), (-1.4, -2.4));
            }
        }
    }

    /// How something went, or that it goes on.
    fn state(&self, run: Run, idle: bool, x: f32, y: f32, r: f32) {
        let p = r / 10.0;
        let line = |from: (f32, f32), to: (f32, f32), c| {
            self.line(
                (x + p * from.0, y + p * from.1),
                (x + p * to.0, y + p * to.1),
                1.2 + 0.5 * p,
                c,
            );
        };
        match run {
            Run::Passed => {
                self.dot(thin(GREEN, 0.2), x, y, r);
                line((-4.0, 0.5), (-1.2, 3.2), GREEN);
                line((-1.2, 3.2), (4.2, -3.2), GREEN);
            }
            Run::Failed => {
                self.dot(thin(RED, 0.2), x, y, r);
                line((-3.2, -3.2), (3.2, 3.2), RED);
                line((3.2, -3.2), (-3.2, 3.2), RED);
            }
            Run::Busy => {
                self.dot(thin(AMBER, 0.2), x, y, r);
                self.dot(AMBER, x, y, 3.6 * p);
            }
            Run::None => {
                self.dot(TILE, x, y, r);
                line((-3.2, 0.0), (3.2, 0.0), if idle { GREY } else { FAINT });
            }
        }
    }

    /// A job of Actions, or a step below it.
    fn step(&self, s: &StepFace, n: usize, size: Inside, scene: &Scene) {
        let (texts, a, b) = (&self.ink.texts, size.row(n), Button::Row(n));
        if s.open.is_some() && scene.over(b) {
            self.back(b, a, thin(TILE, 0.4), scene);
        }
        let (mut x, y) = (a.left + 14.0, a.middle().1);
        if let Some(open) = s.open {
            let (from, middle, to) = match open {
                true => ((-3.5, -2.0), (0.0, 2.0), (3.5, -2.0)),
                false => ((-2.0, -3.5), (2.0, 0.0), (-2.0, 3.5)),
            };
            let at = |p: (f32, f32)| (x + p.0, y + p.1);
            self.line(at(from), at(middle), 1.4, GREY);
            self.line(at(middle), at(to), 1.4, GREY);
            x += 19.0;
        } else {
            x += 42.0;
        }
        self.state(s.run, s.idle, x, y, if s.open.is_some() { 8.0 } else { 6.0 });
        let format = if s.open.is_some() { &texts.said } else { &texts.time };
        let c = match (s.open, s.run) {
            (Some(_), _) | (_, Run::Failed) => WHITE,
            _ => GREY,
        };
        let end = a.right - 100.0;
        self.text(&s.name, format, c, rect(x + 15.0, a.top, end, a.bottom));
        self.text(&s.when, &texts.time_right, GREY, rect(end, a.top, a.right - 10.0, a.bottom));
    }

    /// How many lines are new and gone, up to `end`. Returns where that starts.
    fn lines_of(&self, (new, gone): (u64, u64), p: &Paints, end: f32, y: f32) -> f32 {
        let texts = &self.ink.texts;
        let mut end = end;
        for (n, sign, c) in [(gone, '−', p.gone), (new, '+', p.new)] {
            if n == 0 {
                continue;
            }
            let words = match n {
                0..10_000 => format!("{sign}{n}"),
                _ => format!("{sign}{}k", n / 1000),
            };
            let wide = texts.width(&words, &texts.time).unwrap_or(30.0);
            let r = rect(end - wide - 2.0, y - 10.0, end, y + 10.0);
            self.text(&words, &texts.time_right, full(c), r);
            end = r.left - 5.0;
        }
        end
    }

    /// Where a list is that has more than what's in sight.
    fn thumb(&self, (from, to): (f32, f32), x: f32, top: f32, bottom: f32) {
        let high = bottom - top;
        let from = (top + high * from).min(bottom - 16.0);
        let to = (top + high * to).max(from + 16.0);
        self.pill(FAINT, rect(x - 1.5, from, x + 1.5, to));
    }

    fn leaf(&self, l: &LeafFace, n: usize, i: &InsideFace, p: &Paints, scene: &Scene) {
        let (texts, a, b) = (&self.ink.texts, i.size.row(n), Button::Row(n));
        if l.on || scene.over(b) {
            self.back(b, a, if l.on { TILE } else { thin(TILE, 0.4) }, scene);
        }
        let (x, y) = (a.left + 12.0 + 12.0 * l.deep as f32, a.middle().1);
        let Some(fate) = l.fate else {
            // a folder, always open
            self.line((x - 3.5, y - 2.0), (x, y + 2.0), 1.4, FAINT);
            self.line((x, y + 2.0), (x + 3.5, y - 2.0), 1.4, FAINT);
            let r = rect(x + 10.0, a.top, a.right - 8.0, a.bottom);
            return self.text(&l.name, &texts.time, GREY, r);
        };
        let mut end = a.right - 10.0;
        let (sign, c) = match fate {
            Fate::Changed => ("", GREY),
            Fate::Added => ("A", full(p.new)),
            Fate::Removed => ("D", full(p.gone)),
            Fate::Renamed => ("R", AMBER),
        };
        if !sign.is_empty() {
            self.text(sign, &texts.time_right, c, rect(end - 14.0, a.top, end, a.bottom));
            end -= 18.0;
        }
        if !i.size.both() {
            end = self.lines_of(l.lines, p, end, y);
        }
        let c = if l.on { WHITE } else { thin(WHITE, 0.86) };
        // in line with the names of the folders next to it
        let from = if l.deep > 0 { x - 2.0 } else { x - 4.0 };
        self.text(&l.name, &texts.said, c, rect(from, a.top, end - 4.0, a.bottom));
    }

    /// The lines of a file, those that are new and gone on their colours.
    fn code(&mut self, c: &CodeFace, a: Area, i: &InsideFace, p: &Paints) {
        const HIGH: f32 = Inside::CODE;
        let Some((lines, fits)) = i.size.lines() else { return };
        // the island's colours don't get in the way of those in there
        self.rounded([0.03, 0.03, 0.035, 0.86], of(a), 12.0);
        if i.size.large {
            let texts = &self.ink.texts;
            let y = a.top + Inside::NAME / 2.0;
            let end = self.lines_of(c.lines, p, a.right - 14.0, y) - 8.0;
            let wide = texts.width(&c.name, &texts.said).unwrap_or(100.0) + 2.0;
            let (top, bottom) = (y - 11.0, y + 11.0);
            self.text(&c.name, &texts.said, WHITE, rect(a.left + 14.0, top, end, bottom));
            let from = a.left + 22.0 + wide;
            if end - from > 40.0 {
                self.text(&c.folders, &texts.time, FAINT, rect(from, top, end, bottom));
            }
        }
        if c.rows.is_empty() {
            let y = (lines.top + lines.bottom) / 2.0;
            let r = rect(a.left + 10.0, y - 12.0, a.right - 10.0, y + 12.0);
            return self.text(c.empty, &self.ink.texts.hint, GREY, r);
        }
        self.clip(rect(lines.left, lines.top, lines.right, lines.top + HIGH * fits as f32));
        let letter = self.ink.letter;
        let from = lines.left + self.ink.gutter(c.digits, i.beside);
        let mut skips = Vec::new();
        for (n, row) in c.rows.iter().enumerate() {
            let y = lines.top + HIGH * (n as f32 - c.gone);
            let texts = &self.ink.texts;
            let whole = rect(lines.left, y, lines.right, y + HIGH);
            let own = match row.side {
                diff::Side::New => Some(p.new),
                diff::Side::Gone => Some(p.gone),
                diff::Side::Skip | diff::Side::Rest => {
                    skips.push((row.side, row.number.unwrap_or(0), whole));
                    continue;
                }
                _ => None,
            };
            let mut ink = thin(WHITE, 0.36);
            if let Some(own) = own {
                self.flat(thin(full(own), 0.15), whole);
                if let Some((first, last)) = row.marked {
                    let at = |place: usize| from + letter * place as f32;
                    self.rounded(thin(full(own), 0.3), rect(at(first), y, at(last), y + HIGH), 3.0);
                }
                if i.beside == Beside::Bars {
                    self.flat(full(own), rect(lines.left, y, lines.left + 3.0, y + HIGH));
                }
                ink = thin(full(own), 0.9);
            }
            if let Some(number) = row.number {
                let end = lines.left + 12.0 + letter * c.digits as f32;
                let r = rect(lines.left, y, end + 0.5, y + HIGH);
                self.text(&number.to_string(), &texts.code_number, ink, r);
                if i.beside == Beside::Signs && own.is_some() {
                    let sign = if row.side == diff::Side::New { "+" } else { "−" };
                    let r = rect(end + 8.0, y, end + 8.0 + letter * 2.0, y + HIGH);
                    self.text(sign, &texts.small_code, ink, r);
                }
            }
            for (place, token, words) in &row.pieces {
                let r = rect(from + letter * *place as f32, y, lines.right - 4.0, y + HIGH);
                self.text(words, &texts.small_code, full(p.token(*token)), r);
            }
        }
        for (side, number, r) in skips {
            let words = match (side, number) {
                (diff::Side::Rest, _) => "The rest is on GitHub".to_owned(),
                (_, 1) => "1 unchanged line".to_owned(),
                (_, n) => format!("{n} unchanged lines"),
            };
            self.flat(thin(WHITE, 0.055), r);
            let r = rect(lines.left + 12.0, r.top, lines.right - 8.0, r.bottom);
            self.text(&words, &self.ink.texts.end, thin(WHITE, 0.5), r);
        }
        self.unclip();
        if let Some(at) = c.at {
            self.thumb(at, a.right - 5.0, lines.top, lines.bottom);
        }
    }

    fn flat(&self, c: Paint, r: D2D_RECT_F) {
        unsafe { self.t.FillRectangle(&r, self.colour(c)) };
    }

    /// Who someone is. There's no way on from here.
    fn person(&self, p: &PersonFace, i: &InsideFace) {
        let texts = &self.ink.texts;
        self.likeness(i.by.as_ref(), &i.name, rect(24.0, 54.0, 96.0, 126.0), 36.0);
        let (left, right) = (114.0, WIDTH - 24.0);
        self.text(&i.title, &texts.title, WHITE, rect(left, 50.0, right, 74.0));
        self.text(&p.login, &texts.time, GREY, rect(left, 72.0, right, 92.0));
        if !p.about.is_empty() {
            let r = rect(left, 95.0, right, 127.0);
            self.text(&p.about, &texts.about, thin(WHITE, 0.86), r);
        }
        let of = |n: u64, one: &str, many: &str| match n {
            1 => one.to_owned(),
            _ => format!("{} {many}", short(n)),
        };
        let [repos, followers] = p.counts;
        let mut all = vec![
            of(repos, "1 repository", "repositories"),
            of(followers, "1 follower", "followers"),
        ];
        if !p.since.is_empty() {
            all.push(format!("Since {}", p.since));
        }
        let r = rect(left, 136.0, right, 156.0);
        self.text(&all.join(" · "), &texts.time, GREY, r);
    }

    /// The bar to type into, with what came of that below.
    fn quick(&mut self, q: &QuickFace, scene: &Scene) -> Result<()> {
        let texts = &self.ink.texts;
        let (left, foot) = (48.0, q.size.typed());
        self.sign(sign::SEARCH, true, GREY, 30.0, 28.0);
        let many = q.size.lines > 1;
        let format = if many { &texts.long } else { &texts.title };
        if q.typed.is_empty() {
            let r = rect(left + 6.0, 10.0, left + TYPED, 46.0);
            self.text(q.hints[0], &texts.title, thin(WHITE, 0.35), r);
        }
        if many {
            self.typed_lines(&q.typed, format, rect(left, 18.0, left + TYPED, foot))?;
        } else {
            self.typed_line(&q.typed, format, rect(left, 10.0, left + TYPED + 4.0, 46.0), 10.0);
        }
        if q.items.is_empty() {
            let r = rect(left, foot - 4.0, WIDTH - 20.0, foot + 18.0);
            self.text(q.hints[1], &texts.time, GREY, r);
        }
        let view = View::Quick(q.size);
        for (i, item) in q.items.iter().enumerate() {
            let b = Button::Found(i);
            let Some(a) = area(view, b) else { continue };
            let (large, picked) = (i == 0 && q.size.large, i == q.picked);
            if large || picked || scene.over(b) {
                self.back(b, a, if picked { GROOVE } else { TILE }, scene);
            }
            self.item(item, a, large, picked);
        }
        Ok(())
    }

    fn item(&self, item: &ItemFace, a: Area, large: bool, picked: bool) {
        let texts = &self.ink.texts;
        let (x, y) = (a.left + if large { 32.0 } else { 18.0 }, a.middle().1);
        let c = if picked || large { WHITE } else { thin(WHITE, 0.7) };
        if large && !matches!(item.icon, ItemIcon::Swatch(_) | ItemIcon::Sky(_)) {
            self.dot(thin(self.tint(), 0.2), x, y, 18.0);
        }
        let ink = if large { self.tint() } else { c };
        match item.icon {
            ItemIcon::Sum => self.sign(sign::SUM, true, ink, x, y),
            ItemIcon::Clock => self.sign(sign::CLOCK, true, ink, x, y),
            ItemIcon::Day => self.sign(sign::CALENDAR, true, ink, x, y),
            ItemIcon::Sky(day) => {
                let tile = if picked { 1.7 } else { 1.0 };
                self.sky(Sky::Clear, day, (x, y), 1.4, tile);
            }
            ItemIcon::Swatch(c) => {
                let c = c.map(|v| v as f32 / 255.0);
                self.dot(GROOVE, x, y, 18.0);
                self.dot(full(c), x, y, 16.5);
            }
            ItemIcon::Deed => self.sign(sign::STEP, true, ink, x, y),
            ItemIcon::Note => self.sign(sign::PEN, true, ink, x, y),
            ItemIcon::Snippet => self.sign(sign::TEXT, true, ink, x, y),
            ItemIcon::Save => self.sign(sign::SAVE, true, ink, x, y),
            ItemIcon::List => self.sign(sign::MUSIC, true, ink, x, y),
            ItemIcon::Kept => self.sign(sign::PAGE, true, ink, x, y),
            ItemIcon::Copied => self.sign(sign::COPY, true, ink, x, y),
            ItemIcon::Setting => self.sign(sign::CONTROLS, true, ink, x, y),
        }

        let wide = texts.width(&item.does, &texts.time).unwrap_or(60.0);
        let right = a.right - 14.0;
        let end = if large && picked && !item.does.is_empty() {
            // what Enter does with it
            let r = rect(right - wide - 22.0, y - 14.0, right, y + 14.0);
            self.rounded(self.tint(), r, 14.0);
            self.text(&item.does, &texts.time_middle, DARK, r);
            r.left - 10.0
        } else {
            let r = rect(right - wide - 1.0, a.top, right + 1.0, a.bottom);
            self.text(&item.does, &texts.time, GREY, r);
            r.left - 10.0
        };
        if large {
            let left = a.left + 62.0;
            self.text(&item.about, &texts.time, GREY, rect(left, a.top + 9.0, end, a.top + 27.0));
            // the longest ones are written smaller
            let fits = texts.width(&item.title, &texts.heading).is_ok_and(|w| w < end - left);
            let format = if fits { &texts.heading } else { &texts.title };
            let r = rect(left, a.top + 26.0, end, a.bottom - 8.0);
            self.text(&item.title, format, WHITE, r);
        } else {
            let r = rect(a.left + 36.0, a.top, end, a.bottom);
            self.text(&item.title, &texts.small_title, c, r);
        }
    }

    /// What's typed, or a hint.
    fn field(&self, typed: Option<&Typed>, hint: &str, r: D2D_RECT_F) {
        let texts = &self.ink.texts;
        let inside = rect(r.left + 14.0, r.top, r.right - 14.0, r.bottom);
        let Some(typed) = typed else {
            return self.text(hint, &texts.artist, GREY, inside);
        };
        if typed.is_empty() {
            let after = rect(inside.left + 5.0, inside.top, inside.right, inside.bottom);
            self.text(hint, &texts.artist, GREY, after);
        }
        self.typed_line(typed, &texts.small_title, inside, (r.bottom - r.top) / 2.0 - 10.0);
    }

    /// What's typed on one line, with the cursor in sight, which goes this far up and
    /// down, and what's marked.
    pub fn typed_line(&self, t: &Typed, format: &IDWriteTextFormat, r: D2D_RECT_F, high: f32) {
        let wide = |words: &str| self.ink.texts.width(words, format).unwrap_or(0.0);
        let (mut from, room) = (0, r.right - r.left);
        while wide(&t[from..t.cursor()]) > room {
            from += t[from..].chars().next().map_or(1, char::len_utf8);
        }
        let x = |at: usize| r.left + wide(&t[from..at.max(from)]).min(room);
        let (y, marks) = ((r.top + r.bottom) / 2.0, t.marks());
        if !marks.is_empty() {
            let behind = rect(x(marks.start), y - high, x(marks.end) + 1.0, y + high);
            self.rounded(thin(self.tint(), MARKED), behind, 3.0);
        }
        self.text(&t[from..], format, WHITE, r);
        let x = x(t.cursor()) + 1.5;
        self.line((x, y - high), (x, y + high), 1.5, self.tint());
    }

    /// The same on as many lines as it takes.
    fn typed_lines(&self, t: &Typed, format: &IDWriteTextFormat, r: D2D_RECT_F) -> Result<()> {
        let l = self.ink.texts.layout(t, format)?;
        let at = |i: usize| t[..i].encode_utf16().count() as u32;
        let marks = t.marks();
        let (from, to) = (at(marks.start), at(marks.end));
        let (mut x, mut y, mut m) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        let (mut all, mut many) = ([DWRITE_HIT_TEST_METRICS::default(); 40], 0);
        unsafe {
            l.SetMaxWidth(r.right - r.left)?;
            l.HitTestTextPosition(at(t.cursor()), false, &mut x, &mut y, &mut m)?;
            if from < to {
                l.HitTestTextRange(from, to - from, r.left, r.top, Some(&mut all), &mut many)?;
            }
        }
        for m in &all[..many as usize] {
            let behind = rect(m.left, m.top, m.left + m.width, m.top + LINE);
            self.rounded(thin(self.tint(), MARKED), behind, 3.0);
        }
        self.text(t, format, WHITE, r);
        let (x, y) = (r.left + x.min(r.right - r.left) + 1.5, r.top + y);
        self.line((x, y), (x, y + 20.0), 1.5, self.tint());
        Ok(())
    }

    fn cross(&self, (x, y): (f32, f32), c: Paint) {
        self.line((x - 4.0, y - 4.0), (x + 4.0, y + 4.0), 1.6, c);
        self.line((x - 4.0, y + 4.0), (x + 4.0, y - 4.0), 1.6, c);
    }

    /// What's heard right now: it comes in at the right and wanders to the left. Where
    /// nothing was heard yet, or nobody speaks, there are dots.
    fn hears(&self, h: &Spoken, r: D2D_RECT_F, c: Paint) {
        let (step, wide, high) = (4.5, 2.5, r.bottom - r.top);
        let y = (r.top + r.bottom) / 2.0;
        for i in 0.. {
            let x = r.right - step * (i as f32 + h.on);
            if x < r.left {
                break;
            }
            let loud = h.bars.len().checked_sub(i + 1).map(|i| h.bars[i]);
            // it grows while it comes in
            let grown = if i == 0 { h.on } else { 1.0 };
            let tall = (high * loud.unwrap_or(0.0) * grown).max(wide) / 2.0;
            let near = ((x - r.left) / 24.0).min(1.0);
            let c = thin(c, if loud.is_some() { 0.3 + 0.7 * near } else { 0.25 });
            self.pill(c, rect(x - wide / 2.0, y - tall, x + wide / 2.0, y + tall));
        }
    }

    /// A voice note in its line, after the circle to tick it off.
    fn voice(&self, i: usize, v: &VoiceFace, row: &RowFace, view: View, scene: &Scene) {
        let View::Open(Page::Board(b)) = view else { return };
        let (Some(t), Some(play)) = (b.voice(i), area(view, Button::RowEnd(i))) else { return };
        let texts = &self.ink.texts;
        let fades = if row.done { 0.45 } else { 1.0 };
        let over = scene.over(Button::RowEnd(i));
        let (x, y) = play.middle();
        self.back(Button::RowEnd(i), play, if v.counts { self.tint() } else { GROOVE }, scene);
        let c = if v.counts { full(BLACK) } else { thin(WHITE, if over { 1.0 } else { fades }) };
        let _ = self.icon(Button::Toggle, v.plays, c, x, y, 0.55);
        let step = (t.right - t.left) / BARS as f32;
        let at = t.left + (t.right - t.left) * v.part;
        for (i, high) in v.bars.iter().enumerate() {
            let x = t.left + step * (i as f32 + 0.5);
            let tall = (22.0 * *high as f32 / 100.0).max(2.4) / 2.0;
            let c = match v.counts && x <= at {
                true => self.tint(),
                false => thin(WHITE, 0.38 * fades),
            };
            self.pill(c, rect(x - 1.2, y - tall, x + 1.2, y + tall));
        }
        if v.counts || scene.over_bar(Slider::Voice(i)) {
            self.dot(if v.counts { self.tint() } else { WHITE }, at, y, 5.0);
        }
        let c = if v.counts { WHITE } else { thin(WHITE, 0.8 * fades) };
        let time = rect(t.right + 10.0, y - 12.0, t.right + 56.0, y + 12.0);
        self.text(&v.text, &texts.time, c, time);
        match area(view, Button::Faster).filter(|_| b.ends[i] == End::Plays) {
            Some(a) => {
                self.back(Button::Faster, a, GROOVE, scene);
                self.text(v.fast, &texts.hint, WHITE, of(a));
            }
            None => {
                let said = rect(t.right + 52.0, y - 12.0, 418.0, y + 12.0);
                self.text(&row.text, &texts.time_right, thin(GREY, fades), said);
            }
        }
    }

    fn row(&self, i: usize, row: &RowFace, a: Area, view: View, scene: &Scene) -> Result<()> {
        let over = scene.over(Button::Row(i));
        if over {
            self.back(Button::Row(i), a, thin(TILE, 0.4), scene);
        }
        let texts = &self.ink.texts;
        let (x, y) = (a.left + 24.0, a.middle().1);
        let left = a.left + 48.0;
        match &row.icon {
            RowIcon::Words => self.sign(sign::PAGE, true, GREY, x, y),
            RowIcon::Link => self.sign(sign::LINK, true, GREY, x, y),
            RowIcon::Swatch(c) => {
                let c = c.map(|v| v as f32 / 255.0);
                let r = rect(x - 11.0, y - 11.0, x + 11.0, y + 11.0);
                self.rounded(full(c), r, 6.0);
                self.line_box(r, 6.0, 1.0, GROOVE);
            }
            RowIcon::Tick(done) => {
                let r = rect(x - 8.5, y - 8.5, x + 8.5, y + 8.5);
                if *done {
                    self.rounded(self.tint(), r, 8.5);
                    let dark = full(BLACK);
                    self.line((x - 3.8, y + 0.2), (x - 1.0, y + 3.0), 1.8, dark);
                    self.line((x - 1.0, y + 3.0), (x + 4.0, y - 3.0), 1.8, dark);
                } else {
                    self.line_box(r, 8.5, 1.5, if over { WHITE } else { GREY });
                }
            }
            RowIcon::Photo(Some(p)) => {
                self.picture(p, rect(x - 16.0, y - 16.0, x + 16.0, y + 16.0), 4.0)?;
            }
            RowIcon::Photo(None) => self.sign(sign::PAGE, true, GREY, x, y),
            RowIcon::Ring(part) => {
                self.ring(*part, self.tint(), x, y, 10.0)?;
            }
            RowIcon::Rank(n) => {
                let c = if *n <= 3 { self.tint() } else { GREY };
                let r = rect(x - 20.0, a.top, x + 20.0, a.bottom);
                self.text(&n.to_string(), &texts.label, c, r);
            }
            RowIcon::App(_, name) if name.is_empty() => {}
            RowIcon::App(by, name) => {
                self.likeness(by.as_ref(), name, rect(x - 13.0, y - 13.0, x + 13.0, y + 13.0), 7.0);
            }
        }
        if let Some(v) = &row.voice {
            self.voice(i, v, row, view, scene);
            return Ok(());
        }
        // a time with its day is longer than a number
        let wide = match row.icon {
            RowIcon::Tick(_) => self.ink.wide(&row.text).min(170.0),
            _ => 80.0,
        };
        let right = a.right - if row.text.is_empty() { 8.0 } else { wide + 12.0 };
        let c = if row.done { FAINT } else { WHITE };
        if row.about.is_empty() {
            self.text(&row.title, &texts.small_title, c, rect(left, a.top, right, a.bottom));
            if row.done {
                let wide = self.ink.wide(&row.title).min(right - left);
                self.line((left, y + 1.0), (left + wide, y + 1.0), 1.2, GREY);
            }
        } else {
            self.text(&row.title, &texts.small_title, c, rect(left, y - 20.0, right, y + 1.0));
            self.text(&row.about, &texts.time, GREY, rect(left, y - 1.0, right, y + 19.0));
        }
        let r = rect(a.right - 10.0 - wide, a.top, a.right - 10.0, a.bottom);
        let c = if row.soon { self.tint() } else { GREY };
        self.text(&row.text, &texts.number, c, r);
        let end = Button::RowEnd(i);
        let Some(b) = area(view, end) else { return Ok(()) };
        let over = scene.over(end);
        let kind = if let View::Open(Page::Board(b)) = view { b.ends[i] } else { End::Nothing };
        if kind == End::Word {
            let joins = row.end == "Join";
            let (back, c) = if joins { (GREEN, full(BLACK)) } else { (GROOVE, WHITE) };
            self.button(end, row.end, back, c, view, scene);
            return Ok(());
        }
        if let Some(a) = area(view, Button::Pin(i)) {
            let over = scene.over(Button::Pin(i));
            self.back(Button::Pin(i), a, thin(TILE, 0.0), scene);
            let (x, y) = a.middle();
            let lasts = !matches!(view, View::Open(Page::Board(b)) if b.pane == Pane::Missed);
            match row.pinned {
                _ if !lasts => {
                    self.sign(sign::CLOCK, false, if over { WHITE } else { GREY }, x, y);
                }
                true => self.sign(sign::PINNED, false, self.tint(), x, y),
                false => self.sign(sign::UNPINNED, false, if over { WHITE } else { GREY }, x, y),
            }
        }
        self.back(end, b, thin(TILE, 0.0), scene);
        let c = if over { WHITE } else { GREY };
        let (x, y) = b.middle();
        match row.end {
            "add" => self.sign(sign::PLUS, false, c, x, y),
            "copy" => self.sign(sign::COPY, false, c, x, y),
            "done" => self.sign(sign::TICK, false, self.tint(), x, y),
            _ => self.cross((x, y), c),
        }
        Ok(())
    }

    /// Everything that's going on, with a line for each.
    fn going(&mut self, scene: &Scene) -> Result<()> {
        let view = View::Open(scene.going_page());
        let down = if scene.misses { places::HEADS } else { 0.0 };
        if scene.misses {
            self.heads(Panes::going(), Pane::Now, scene);
        }
        let texts = &self.ink.texts;
        if let (Some(title), Some(a)) = (&scene.closed, area(view, Button::Reopen)) {
            let r = rect(20.0, a.top + 4.0, a.left - 8.0, a.bottom);
            self.text(&format!("Closed: {title}"), &texts.time, GREY, r);
            self.button(Button::Reopen, "Bring back", TILE, WHITE, view, scene);
        }
        if scene.going.is_empty() {
            self.text(
                "Nothing going on",
                &texts.note,
                WHITE,
                rect(0.0, 18.0 + down, WIDTH, 42.0 + down),
            );
            let hint = "Songs, timers, Claude, Codex and your terminal show up here";
            self.text(hint, &texts.hint, GREY, rect(0.0, 42.0 + down, WIDTH, 62.0 + down));
            return Ok(());
        }
        for (i, g) in scene.going.iter().enumerate() {
            let (Some(a), Some(end)) = (area(view, Button::Going(i)), area(view, Button::End(i)))
            else {
                continue;
            };
            self.arrive(i);
            if scene.over(Button::Going(i)) {
                self.back(Button::Going(i), a, TILE, scene);
            }
            let (x, y) = (a.left + 25.0, a.middle().1);
            let c = match &g.what {
                Second::Song => {
                    if let Some(p) = &scene.playing {
                        self.cover(p, x - 15.0, y - 15.0, 30.0)?;
                    }
                    GREY
                }
                Second::Timer(face) => {
                    self.ring(face.part, AMBER, x, y, 10.0)?;
                    AMBER
                }
                Second::Task(task, by) | Second::Call(CallFace { task, by, .. }) => {
                    let c = tone(task.state);
                    self.ring(task.part, c, x, y, if by.is_some() { 14.0 } else { 10.0 })?;
                    if let Some(by) = by {
                        self.emblem(by, x, y, 15.0)?;
                    }
                    c
                }
                // these never have a line of their own
                _ => GREY,
            };
            let texts = &self.ink.texts;
            let right = if g.text.is_empty() { a.right - 8.0 } else { a.right - 72.0 };
            let r = rect(a.left + 52.0, a.top + 4.0, right, a.top + 25.0);
            self.text(&g.title, &texts.small_title, WHITE, r);
            let r = rect(a.left + 52.0, a.top + 23.0, right, a.bottom - 3.0);
            self.text(&g.about, &texts.time, GREY, r);
            let r = rect(a.right - 70.0, a.top, a.right - 8.0, a.bottom);
            self.text(&g.text, &texts.number, c, r);
            let over = scene.over(Button::End(i));
            self.back(Button::End(i), end, if over { TILE } else { thin(TILE, 0.0) }, scene);
            let (x, y) = end.middle();
            let c = if over { WHITE } else { GREY };
            if g.what == Second::Song {
                let playing = scene.playing.as_ref().is_some_and(|p| p.what.playing);
                self.icon(Button::Toggle, playing, c, x, y, 0.62)?;
            } else {
                self.line((x - 4.5, y - 4.5), (x + 4.5, y + 4.5), 1.7, c);
                self.line((x - 4.5, y + 4.5), (x + 4.5, y - 4.5), 1.7, c);
            }
        }
        self.settle();
        Ok(())
    }

    /// What one of the agents did since it was asked, and what it says.
    fn chat(&mut self, chat: &ChatFace, scene: &Scene) -> Result<()> {
        let ChatFace { task, by, known, turn, size, .. } = chat;
        let view = View::Open(Page::Chat(*size));
        let c = tone(task.state);
        let (left, side) = size.sides();
        let last = if size.window { Button::Window } else { Button::Forget };
        let end = area(view, last).map_or(side, |a| a.left - 6.0);
        self.arrive(0);
        self.ring(task.part, c, left + 38.0, 31.0, 14.0)?;
        if let Some(by) = by {
            self.emblem(by, left + 38.0, 31.0, 15.0)?;
        }
        for b in [Button::List, Button::Window, Button::Forget] {
            let Some(a) = area(view, b) else { continue };
            let over = scene.over(b);
            self.back(b, a, if over { TILE } else { thin(TILE, 0.0) }, scene);
            let (x, y) = a.middle();
            let c = if over { WHITE } else { GREY };
            match b {
                Button::List => {
                    self.line((x + 2.5, y - 5.5), (x - 3.0, y), 1.7, c);
                    self.line((x - 3.0, y), (x + 2.5, y + 5.5), 1.7, c);
                }
                // out of its corner
                Button::Window => {
                    self.line((x - 4.5, y + 4.5), (x + 4.5, y - 4.5), 1.7, c);
                    self.line((x - 2.5, y - 4.5), (x + 4.5, y - 4.5), 1.7, c);
                    self.line((x + 4.5, y - 4.5), (x + 4.5, y + 2.5), 1.7, c);
                }
                _ => {
                    self.line((x - 4.5, y - 4.5), (x + 4.5, y + 4.5), 1.7, c);
                    self.line((x - 4.5, y + 4.5), (x + 4.5, y - 4.5), 1.7, c);
                }
            }
        }
        let texts = &self.ink.texts;
        let word = match task.state {
            State::Busy => "Working",
            State::Waiting => "Needs you",
            State::Done => "Your turn",
            State::Failed => "Stopped",
        };
        let wide = self.ink.measure_small(word) + 20.0;
        let r = rect(end - wide, 20.0, end, 42.0);
        self.rounded(thin(c, 0.16), r, 11.0);
        self.text(word, &texts.time_middle, c, r);
        let request = known.pull.as_ref().zip(area(view, Button::Request));
        let right = request.as_ref().map_or(end - wide, |(_, a)| a.left) - 8.0;
        let start = left + 64.0;
        self.text(&task.title, &texts.small_title, WHITE, rect(start, 12.0, right, 33.0));
        let mut about = turn.about.to_owned();
        if size.large && !known.branch.is_empty() {
            about += if about.is_empty() { "" } else { "  ·  " };
            about += &known.branch;
        }
        self.text(&about, &texts.time, GREY, rect(start, 31.0, right, 49.0));
        if let Some((p, a)) = request {
            let r = self.back(Button::Request, a, TILE, scene);
            let words = format!("#{} · {}", p.number, p.state);
            self.text(&words, &self.ink.texts.time_middle, WHITE, r);
        }

        let failed = format!("{} went wrong", turn.failed);
        let lines = match (turn.added, turn.removed) {
            (0, 0) => "0".into(),
            (a, 0) => format!("+{a}"),
            (0, r) => format!("−{r}"),
            (a, r) => format!("+{a} −{r}"),
        };
        let (steps, changed) = (turn.count.to_string(), turn.changed.to_string());
        let mut numbers = vec![
            (turn.took.as_str(), "Took"),
            (&steps, if turn.failed > 0 { &failed } else { "Steps" }),
            (&changed, "Files changed"),
            (&lines, "Lines"),
        ];
        if size.large {
            // it's above the files there
            numbers.remove(2);
        }
        for (i, (value, name)) in numbers.into_iter().enumerate() {
            self.arrive(1 + i);
            let a = size.number(i);
            let texts = &self.ink.texts;
            self.rounded(TILE, rect(a.left, a.top, a.right, a.bottom), 13.0);
            let ink = if value == "0" { GREY } else { WHITE };
            let r = rect(a.left + 4.0, a.top + 5.0, a.right - 4.0, a.top + 26.0);
            self.text(value, &texts.label, ink, r);
            let ink = if i == 1 && turn.failed > 0 { tone(State::Failed) } else { GREY };
            let r = rect(a.left + 4.0, a.top + 24.0, a.right - 4.0, a.bottom - 4.0);
            self.text(name, &texts.time_middle, ink, r);
        }

        self.arrive(5);
        if size.asked > 0 {
            let (top, high) = (size.asked_at(), SMALL * size.asked as f32);
            let bar = rect(left, top + 2.0, left + 2.5, top + high - 1.0);
            self.rounded(thin(c, 0.7), bar, 1.2);
            let r = rect(left + 12.0, top, side, top + high + 1.0);
            self.text(&turn.asked, &self.ink.texts.about, GREY, r);
        }
        if size.answer > 0 {
            let (top, high) = (size.answer_at(), LINE * size.answer as f32);
            self.clip(rect(left - 20.0, top, side + 20.0, top + high));
            self.arrive(6);
            let y = top - LINE * chat.scrolled;
            let all = chat.lines[1] as f32;
            let r = rect(left, y, side - 4.0, y + LINE * all + 1.0);
            self.text(&turn.answer, &self.ink.texts.long, WHITE, r);
            self.unclip();
            if chat.lines[1] > size.answer {
                let long = high * size.answer as f32 / all;
                let y = top + high * chat.scrolled / all;
                self.rounded(GROOVE, rect(side + 7.0, y, side + 10.0, y + long), 1.5);
            }
        }
        for (i, s) in turn.steps.iter().take(size.steps).enumerate() {
            self.arrive(6 + i);
            let y = size.steps_at() + STEP * (i as f32 + 0.5);
            self.did(s, (i == 0).then_some(c), (left, side), y);
        }
        if size.large {
            self.lists(turn, *size, c);
        }
        if size.files {
            self.arrive(9);
            let y = size.files_at() + 9.0;
            self.sign(sign_of(Kind::Change), false, GREY, 30.0, y);
            let r = rect(48.0, y - 9.0, WIDTH - 20.0, y + 9.0);
            self.text(&turn.files, &self.ink.texts.time, GREY, r);
        }
        if let Some(o) = &turn.offer {
            self.arrive(10);
            let (top, high) = (size.asks_at(), LINE * size.asks as f32);
            let r = rect(left, top, side, top + high + 1.0);
            self.text(&o.asks, &self.ink.texts.long, WHITE, r);
            for i in 0..size.replies {
                let b = Button::Reply(i);
                let Some(a) = area(view, b) else { continue };
                let (back, ink) = if i == 0 { (self.tint(), DARK) } else { (GROOVE, WHITE) };
                let r = self.back(b, a, back, scene);
                match o.answers.get(i).filter(|_| o.there) {
                    Some(words) => self.text(words, &self.ink.texts.label, ink, r),
                    None => self.text("Answer in Claude", &self.ink.texts.label, ink, r),
                }
            }
        }
        self.settle();
        // what the arrow does
        if let Some(a) = area(view, Button::Window).filter(|_| scene.over(Button::Window)) {
            let words = match &chat.home {
                Some(h) if !h.is_empty() => format!("Go to {h}"),
                _ => "Go to its window".to_owned(),
            };
            let wide = self.ink.measure_small(&words) + 20.0;
            let r = rect(a.right - wide, a.bottom + 1.0, a.right, a.bottom + 23.0);
            self.rounded([0.2, 0.2, 0.22, 1.0], r, 9.0);
            self.text(&words, &self.ink.texts.time_middle, WHITE, r);
        }
        Ok(())
    }

    /// One of its steps. The one it's at has a colour.
    fn did(&self, s: &turn::StepFace, now: Option<Paint>, (left, right): (f32, f32), y: f32) {
        let ink = match now {
            _ if s.failed => tone(State::Failed),
            Some(_) => WHITE,
            None => GREY,
        };
        self.sign(sign_of(s.kind), false, now.unwrap_or(ink), left + 10.0, y);
        let texts = &self.ink.texts;
        let r = rect(left + 28.0, y - 11.0, right - 56.0, y + 11.0);
        self.text(&s.words, &texts.artist, ink, r);
        let words = if s.failed { "Failed" } else { &s.text };
        let r = rect(right - 54.0, y - 11.0, right - 2.0, y + 11.0);
        self.text(words, &texts.time_right, if s.failed { ink } else { GREY }, r);
    }

    /// Its plan, the files and the steps, beside what was said on the big island.
    fn lists(&mut self, turn: &TurnFace, size: Chat, c: Paint) {
        let (left, right) = Chat::LISTS;
        let tops = size.lists();
        let head = |pen: &Self, words: &str, count: &str, top: f32| {
            let texts = &pen.ink.texts;
            pen.text(words, &texts.small_title, WHITE, rect(left, top, right - 60.0, top + 20.0));
            pen.text(count, &texts.time_right, GREY, rect(right - 60.0, top, right, top + 20.0));
        };
        let line = |top: f32, i: usize| top + places::HEAD + places::LISTED * (i as f32 + 0.5);
        if size.plan > 0 {
            self.arrive(4);
            let done = turn.plan.iter().filter(|(s, _)| *s == turn::Stand::Done).count();
            head(self, "Plan", &format!("{done} of {}", turn.plan.len()), tops[0]);
            // what comes next is in sight, with the last one that's done
            let next = turn.plan.iter().position(|(s, _)| *s != turn::Stand::Done);
            let next = next.unwrap_or(turn.plan.len()).saturating_sub(1);
            let from = next.min(turn.plan.len() - size.plan);
            for (i, (stand, words)) in turn.plan[from..].iter().take(size.plan).enumerate() {
                let (x, y) = (left + 7.0, line(tops[0], i));
                let ink = match stand {
                    turn::Stand::Done => {
                        self.line((x - 4.0, y + 0.5), (x - 1.0, y + 3.5), 1.7, GREEN);
                        self.line((x - 1.0, y + 3.5), (x + 4.5, y - 3.0), 1.7, GREEN);
                        GREY
                    }
                    turn::Stand::Busy => {
                        self.dot(c, x, y, 4.0);
                        WHITE
                    }
                    turn::Stand::Open => {
                        let r = rect(x - 4.0, y - 4.0, x + 4.0, y + 4.0);
                        self.line_box(r, 4.0, 1.3, GREY);
                        GREY
                    }
                };
                let r = rect(left + 22.0, y - 10.0, right, y + 10.0);
                self.text(words, &self.ink.texts.artist, ink, r);
            }
        }
        if size.changes > 0 {
            self.arrive(5);
            head(self, "Files changed", &turn.changed.to_string(), tops[1]);
            for (i, f) in turn.changes.iter().take(size.changes).enumerate() {
                let y = line(tops[1], i);
                let lines = match (f.added, f.removed) {
                    (0, 0) => String::new(),
                    (a, 0) => format!("+{a}"),
                    (0, r) => format!("−{r}"),
                    (a, r) => format!("+{a} −{r}"),
                };
                let texts = &self.ink.texts;
                let r = rect(left, y - 10.0, right - 78.0, y + 10.0);
                self.text(&f.name(), &texts.artist, GREY, r);
                let r = rect(right - 76.0, y - 10.0, right, y + 10.0);
                self.text(&lines, &texts.time_right, GREY, r);
            }
        }
        if size.beside > 0 {
            self.arrive(6);
            head(self, "Steps", "", tops[2]);
            for (i, s) in turn.steps.iter().take(size.beside).enumerate() {
                self.did(s, None, (left - 3.0, right + 2.0), line(tops[2], i));
            }
        }
    }

    /// Everything known about a song, an album or an artist, and the way back.
    fn stats(&mut self, f: &StatsFace, scene: &Scene) -> Result<()> {
        let size = f.size;
        let artist = size.kind == Sort::Artist;
        let Some(sheet) = &f.sheet else {
            let words = if f.looks { "Looking it up …" } else { "Nobody knows this one" };
            let y = PAGE / 2.0;
            self.text(words, &self.ink.texts.hint, GREY, rect(20.0, y - 12.0, 420.0, y + 12.0));
            if !f.looks {
                let r = rect(20.0, y + 10.0, 420.0, y + 32.0);
                let words = "Or there’s no internet right now";
                self.text(words, &self.ink.texts.time_middle, thin(WHITE, 0.45), r);
            }
            self.strip(None, 0.0, scene);
            return Ok(());
        };
        let from = size.from;
        let r = rect(0.0, STRIP, WIDTH, PAGE);
        let below = (size.most() - from).min(36.0);
        if below > 0.0 {
            self.fade(r, below)?
        } else {
            self.clip(r)
        }
        if from < BANNER && !artist {
            self.arrive(0);
            self.front(f, sheet, from, scene)?;
        }
        let (mut entry, mut links) = (0, size.links());
        links.retain(|(_, a)| a.bottom > 0.0 && a.top < PAGE);
        let link = |b: Button| links.iter().find(|(o, _)| *o == b).map(|(_, a)| *a);
        for (n, (p, y)) in size.parts().into_iter().enumerate() {
            let y = y - from;
            self.arrive(1 + n);
            let texts = &self.ink.texts;
            let head = |words: &str| {
                let r = rect(20.0, y + 4.0, WIDTH - 20.0, y + ABOVE - 2.0);
                self.text(words, &texts.small_title, WHITE, r);
            };
            match p {
                places::Part::Streams => {
                    let number = sheet.streams.map(|s| grouped(s.all));
                    let c = if number.is_some() { WHITE } else { thin(WHITE, 0.4) };
                    let number = number.as_deref().unwrap_or("…");
                    self.text(number, &texts.big, c, rect(20.0, y - 4.0, WIDTH - 20.0, y + 34.0));
                    let r = rect(20.0, y + 33.0, WIDTH - 20.0, y + 50.0);
                    self.text(&sheet.streamed(), &texts.time, GREY, r);
                }
                places::Part::Facts => {
                    let count = sheet.facts.len() as f32;
                    let wide = (WIDTH - 40.0 - 8.0 * (count - 1.0)) / count;
                    for (i, (value, name)) in sheet.facts.iter().enumerate() {
                        let left = 20.0 + (wide + 8.0) * i as f32;
                        self.rounded(TILE, rect(left, y, left + wide, y + 46.0), 13.0);
                        let r = rect(left + 4.0, y + 5.0, left + wide - 4.0, y + 26.0);
                        self.text(value, &texts.label, WHITE, r);
                        let r = rect(left + 4.0, y + 24.0, left + wide - 4.0, y + 42.0);
                        self.text(name, &texts.time_middle, GREY, r);
                    }
                }
                places::Part::List(i) => {
                    let Some((name, list)) = sheet.lists.get(i) else { continue };
                    head(name);
                    for e in list {
                        let b = Button::Entry(entry);
                        entry += 1;
                        let Some(a) = link(b) else { continue };
                        let over = scene.over(b);
                        if over {
                            self.rounded(TILE, of(a), 10.0);
                        }
                        let mut left = 20.0;
                        if !e.about.is_empty() {
                            let r = rect(12.0, a.top, 42.0, a.bottom);
                            self.text(&e.about, &texts.time_middle, GREY, r);
                            left = 46.0;
                        }
                        let y = a.middle().1;
                        if !e.picture.is_empty() {
                            // people are round
                            let person = matches!(e.to, Goal::Artist(_));
                            let place = rect(left, y - 12.5, left + 25.0, y + 12.5);
                            let round = if person { 12.5 } else { 5.0 };
                            self.rounded(TILE, place, round);
                            if let Some((_, p)) = f.icons.iter().find(|(at, _)| *at == e.picture) {
                                self.picture(p, place, round)?;
                            }
                            left += 35.0;
                        }
                        let mut right = WIDTH - 112.0;
                        if !e.of.is_empty() {
                            // somebody else's song, right after its name
                            let wide = |t: &str| texts.width(t, &texts.time).unwrap_or(0.0) + 16.0;
                            let name = texts.width(&e.name, &texts.artist).unwrap_or(0.0) + 2.0;
                            let (long, short) = (format!("Feature · {}", e.of), "Feature");
                            let fits = left + name + 8.0 + wide(&long) <= right;
                            let words = if fits { &*long } else { short };
                            let wide = wide(words);
                            let start = (left + name + 8.0).min(right - wide);
                            self.rounded(TILE, rect(start, y - 9.0, start + wide, y + 9.0), 9.0);
                            let r = rect(start + 7.0, y - 9.0, start + wide, y + 9.0);
                            self.text(words, &texts.time, GREY, r);
                            right = start - 6.0;
                        }
                        self.text(
                            &e.name,
                            &texts.artist,
                            WHITE,
                            rect(left, a.top, right, a.bottom),
                        );
                        let r = rect(WIDTH - 110.0, a.top, WIDTH - 40.0, a.bottom);
                        self.text(&e.text, &texts.time_right, GREY, r);
                        self.onward(WIDTH - 28.0, a.middle().1, over);
                    }
                }
                places::Part::Words => {
                    head(if artist { "Who that is" } else { "About it" });
                    let top = y + ABOVE;
                    let r = rect(20.0, top, WIDTH - 20.0, top + LINE * size.words as f32 + 1.0);
                    self.text(&sheet.words, &texts.long, GREY, r);
                }
                places::Part::Sources => {
                    head("Where this is from");
                    for (i, (s, _)) in sheet.sources.iter().enumerate() {
                        let Some(a) = link(Button::Source(i)) else { continue };
                        let over = scene.over(Button::Source(i));
                        if over {
                            self.rounded(TILE, of(a), 10.0);
                        }
                        let r = rect(20.0, a.top + 2.0, WIDTH - 50.0, a.top + 21.0);
                        self.text(s.name(), &texts.artist, WHITE, r);
                        let r = rect(20.0, a.top + 19.0, WIDTH - 50.0, a.bottom - 3.0);
                        self.text(s.about(), &texts.time, GREY, r);
                        // out of the island
                        let (x, y) = (WIDTH - 29.0, a.middle().1);
                        let c = if over { WHITE } else { GREY };
                        self.line((x - 4.0, y + 4.0), (x + 4.0, y - 4.0), 1.6, c);
                        self.line((x - 2.0, y - 4.0), (x + 4.0, y - 4.0), 1.6, c);
                        self.line((x + 4.0, y - 4.0), (x + 4.0, y + 2.0), 1.6, c);
                    }
                }
            }
        }
        if below > 0.0 {
            self.unfade()
        } else {
            self.unclip()
        }
        if artist {
            self.arrive(0);
            self.banner(f, sheet, from)?;
        }
        self.settle();
        let gone = ((from - 26.0) / 24.0).clamp(0.0, 1.0);
        self.strip((!artist).then_some(sheet), if artist { 0.0 } else { gone }, scene);
        if size.most() > 0.0 {
            let room = PAGE - STRIP - 8.0;
            let long = (room * PAGE / size.long()).max(24.0);
            let y = STRIP + 4.0 + (room - long) * (from / size.most()).clamp(0.0, 1.0);
            self.rounded(GROOVE, rect(WIDTH - 8.0, y, WIDTH - 5.0, y + long), 1.5);
        }
        Ok(())
    }

    /// Leads to another page inside the island.
    fn onward(&self, x: f32, y: f32, over: bool) {
        let c = if over { WHITE } else { thin(WHITE, 0.35) };
        self.line((x - 2.0, y - 4.5), (x + 2.5, y), 1.6, c);
        self.line((x + 2.5, y), (x - 2.0, y + 4.5), 1.6, c);
    }

    /// Back on the left, out on the right, and the name once that's scrolled away.
    fn strip(&self, sheet: Option<&Arc<Sheet>>, gone: f32, scene: &Scene) {
        if let Some(sheet) = sheet.filter(|_| gone > 0.0) {
            let r = rect(50.0, 6.0, WIDTH - 50.0, 38.0);
            self.text(&sheet.name, &self.ink.texts.note, thin(WHITE, gone), r);
        }
        let view = scene.stats.as_ref().map(|s| View::Open(Page::Stats(s.size)));
        for b in [Button::Before, Button::Leave] {
            let Some(a) = view.and_then(|v| area(v, b)) else { continue };
            let over = scene.over(b);
            // readable on any picture
            self.pill(thin(full(BLACK), 0.45 * (1.0 - gone)), of(a));
            self.back(b, a, if over { TILE } else { thin(TILE, 0.0) }, scene);
            let ((x, y), c) = (a.middle(), if over { WHITE } else { thin(WHITE, 0.8) });
            if b == Button::Before {
                self.line((x + 2.5, y - 5.5), (x - 3.0, y), 1.7, c);
                self.line((x - 3.0, y), (x + 2.5, y + 5.5), 1.7, c);
            } else {
                self.line((x - 4.5, y - 4.5), (x + 4.5, y + 4.5), 1.7, c);
                self.line((x - 4.5, y + 4.5), (x + 4.5, y - 4.5), 1.7, c);
            }
        }
    }

    /// The cover of a song or an album, its name and whoever made it.
    fn front(&self, f: &StatsFace, sheet: &Sheet, from: f32, scene: &Scene) -> Result<()> {
        let y = 48.0 - from;
        let place = rect(20.0, y, 92.0, y + 72.0);
        self.rounded(TILE, place, 14.0);
        if let Some(p) = &f.picture {
            self.picture(p, place, 14.0)?;
        }
        let texts = &self.ink.texts;
        let kind = if f.size.kind == Sort::Album { "Album" } else { "Song" };
        self.text(kind, &texts.time, GREY, rect(108.0, y - 2.0, 420.0, y + 15.0));
        self.text(&sheet.name, &texts.title, WHITE, rect(108.0, y + 14.0, 420.0, y + 38.0));
        if let Some(by) = &sheet.by {
            let over = scene.over(Button::By);
            let c = if over { WHITE } else { GREY };
            self.text(&by.name, &texts.artist, c, rect(108.0, y + 40.0, 396.0, y + 62.0));
            let wide = texts.width(&by.name, &texts.artist).unwrap_or(0.0).min(288.0);
            self.onward(108.0 + wide + 10.0, y + 51.5, over);
        }
        Ok(())
    }

    /// The picture of an artist in small, and the name as large as it fits, on the
    /// large one that's behind all of it. What's below pushes that together until
    /// only a strip is left.
    fn banner(&self, f: &StatsFace, sheet: &Sheet, from: f32) -> Result<()> {
        let texts = &self.ink.texts;
        let foot = (BANNER - from).max(STRIP);
        let part = ((BANNER - foot) / (BANNER - STRIP)).clamp(0.0, 1.0);
        let to = |a: f32, b: f32| a + (b - a) * part;
        let small = sheet.listeners.map(|l| format!("{} listeners a month", grouped(l)));
        let wide = texts.width(&sheet.name, &texts.huge).unwrap_or(WIDTH).max(1.0) + 1.0;
        // how large the name is there and in the strip, and how much of it fits
        let (large, room) = ((324.0 / wide).clamp(0.5, 1.0), 324.0);
        let (little, narrow) = ((290.0 / wide).clamp(0.3, 0.36), 290.0);
        let start = (WIDTH - 34.0 - (wide * little).min(narrow)) / 2.0;
        let (x, y, r) = (to(52.0, start + 13.0), to(foot - 40.0, 22.0), to(32.0, 13.0));
        let place = rect(x - r, y - r, x + r, y + r);
        self.rounded(GROOVE, place, r);
        if let Some(p) = &f.picture {
            self.picture(p, place, r)?;
        }
        let middle = if small.is_some() { foot - 50.0 } else { foot - 40.0 };
        let (by, left) = (to(large, little), to(96.0, start + 34.0));
        unsafe {
            let mut now = Matrix3x2::default();
            self.t.GetTransform(&mut now);
            self.t.SetTransform(&then(stretch(by, left, to(middle, 21.5)), now));
            let r = rect(0.0, -29.0, to(room, narrow) / by, 29.0);
            self.text(&sheet.name, &texts.huge, WHITE, r);
            self.t.SetTransform(&now);
        }
        let seen = 0.8 * (1.0 - part * 4.0);
        if let Some(words) = small.filter(|_| seen > 0.0) {
            let r = rect(left + 1.0, foot - 22.0, WIDTH - 20.0, foot - 4.0);
            self.text(&words, &texts.time, thin(WHITE, seen), r);
        }
        Ok(())
    }

    /// A small picture of the weather, about 20 wide.
    fn sky(&self, sky: Sky, day: bool, (x, y): (f32, f32), by: f32, tile: f32) {
        const SUN: Paint = [1.0, 0.78, 0.28, 1.0];
        const MOON: Paint = [0.85, 0.88, 0.98, 1.0];
        const CLOUD: Paint = [0.80, 0.83, 0.88, 1.0];
        const BEHIND: Paint = [0.50, 0.53, 0.60, 1.0];
        // what it's drawn on, with so much of a tile's grey
        let [r, g, b, _] = full(island::shape::flow::BLACK);
        let lift = |v: f32| v + (1.0 - v) * TILE[3] * tile;
        let night = [lift(r), lift(g), lift(b), 1.0];
        let at = |dx: f32, dy: f32| (x + dx * by, y + dy * by);
        let dot = |c: Paint, dx: f32, dy: f32, r: f32| {
            let (x, y) = at(dx, dy);
            self.dot(c, x, y, r * by);
        };
        let light = |dx: f32, dy: f32, r: f32| {
            if !day {
                dot(MOON, dx, dy, r * 1.4);
                return dot(night, dx + r * 0.75, dy - r * 0.55, r * 1.2);
            }
            dot(SUN, dx, dy, r);
            for i in 0..8 {
                let (sin, cos) = (i as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                let ray = |far: f32| at(dx + cos * r * far, dy + sin * r * far);
                self.line(ray(1.55), ray(2.0), 1.6 * by, SUN);
            }
        };
        // with a little more around it, it cuts itself out of what's behind
        let cloud = |c: Paint, dx: f32, dy: f32, more: f32| {
            dot(c, dx - 4.6, dy + 1.4, 3.9 + more);
            dot(c, dx + 0.4, dy - 1.4, 5.4 + more);
            dot(c, dx + 5.4, dy + 1.8, 3.6 + more);
            let ((left, top), (right, bottom)) = (at(dx - 4.6, dy), at(dx + 5.4, dy + 5.4 + more));
            self.rounded(c, rect(left, top, right, bottom), 0.0);
        };
        match sky {
            Sky::Clear => light(0.0, 0.0, 4.8),
            Sky::Fair => {
                light(-3.6, -3.2, 3.7);
                cloud(night, 1.4, 1.8, 1.4);
                cloud(CLOUD, 1.4, 1.8, 0.0);
            }
            Sky::Cloudy => {
                cloud(BEHIND, 3.0, -3.4, 0.0);
                cloud(night, -1.4, 1.2, 1.4);
                cloud(CLOUD, -1.4, 1.2, 0.0);
            }
            Sky::Fog => {
                cloud(CLOUD, 0.0, -3.4, 0.0);
                self.line(at(-7.0, 5.4), at(7.0, 5.4), 1.7 * by, BEHIND);
                self.line(at(-4.6, 8.8), at(4.6, 8.8), 1.7 * by, BEHIND);
            }
            Sky::Rain => {
                cloud(CLOUD, 0.0, -3.4, 0.0);
                for dx in [-4.4, 0.4, 5.2] {
                    self.line(at(dx, 4.8), at(dx - 1.6, 8.8), 1.8 * by, RAIN);
                }
            }
            Sky::Snow => {
                cloud(CLOUD, 0.0, -3.4, 0.0);
                for (dx, dy) in [(-4.6, 5.4), (0.3, 8.0), (5.0, 5.4)] {
                    dot(WHITE, dx, dy, 1.35);
                }
            }
            Sky::Storm => {
                cloud(BEHIND, 0.0, -3.4, 0.0);
                for (from, to) in [
                    ((1.8, 1.4), (-1.6, 5.4)),
                    ((-1.6, 5.4), (1.8, 5.4)),
                    ((1.8, 5.4), (-1.2, 9.6)),
                ] {
                    self.line(at(from.0, from.1), at(to.0, to.1), 1.9 * by, SUN);
                }
            }
        }
    }

    /// The widest of what they say beside a bar, so that bars below each other are
    /// as long.
    fn slip_room(&self, all: &[Line]) -> f32 {
        let texts = &self.ink.texts;
        let wide = |l: &Line| texts.width(&l.value, &texts.time).unwrap_or(0.0);
        all.iter().filter(|l| l.part.is_some()).map(wide).fold(0.0, f32::max)
    }

    /// A name, its bar if it has one, and what it says at the end.
    fn slip_line(&self, l: &Line, room: f32, r: D2D_RECT_F) {
        let texts = &self.ink.texts;
        let all = r.right - r.left;
        let wide = texts.width(&l.value, &texts.time).unwrap_or(0.0).min(all * 0.6);
        let value = rect(r.right - wide - 2.0, r.top, r.right, r.bottom);
        self.text(&l.value, &texts.time_right, WHITE, value);
        let Some(part) = l.part else {
            let name = rect(r.left, r.top, value.left - 8.0, r.bottom);
            return self.text(&l.name, &texts.time, thin(WHITE, 0.8), name);
        };
        let (left, right) = (r.left + all * 0.4, r.right - room.min(all * 0.6) - 12.0);
        self.text(
            &l.name,
            &texts.time,
            thin(WHITE, 0.8),
            rect(r.left, r.top, left - 6.0, r.bottom),
        );
        let y = (r.top + r.bottom) / 2.0;
        if right - left > 12.0 {
            self.rounded(GROOVE, rect(left, y - 2.0, right, y + 2.0), 2.0);
            if part > 0.0 {
                let to = left + ((right - left) * part).max(4.0);
                self.rounded(self.tint(), rect(left, y - 2.0, to, y + 2.0), 2.0);
            }
        }
    }

    /// The page of a card that a script fills.
    fn slip(&mut self, s: &SlipFace, scene: &Scene) -> Result<()> {
        let view = View::Open(Page::Slip(s.size));
        if s.size.lines == 0 {
            let texts = &self.ink.texts;
            self.text("No cards yet", &texts.hint, GREY, rect(20.0, 18.0, 420.0, 42.0));
            let words = "island show in a terminal makes one";
            self.text(words, &texts.time_middle, thin(WHITE, 0.45), rect(20.0, 42.0, 420.0, 64.0));
            return Ok(());
        }
        for b in [Button::Turn(false), Button::Turn(true), Button::Site, Button::Forget] {
            let Some(a) = area(view, b) else { continue };
            let ((x, y), over) = (a.middle(), scene.over(b));
            if over {
                self.back(b, a, TILE, scene);
            }
            let c = if over { WHITE } else { GREY };
            match b {
                Button::Turn(next) => {
                    let by = if next { 2.4 } else { -2.4 };
                    self.line((x - by, y - 5.0), (x + by, y), 1.7, c);
                    self.line((x + by, y), (x - by, y + 5.0), 1.7, c);
                }
                Button::Site => self.sign(sign::GLOBE, false, c, x, y),
                _ => {
                    self.line((x - 4.0, y - 4.0), (x + 4.0, y + 4.0), 1.6, c);
                    self.line((x + 4.0, y - 4.0), (x - 4.0, y + 4.0), 1.6, c);
                }
            }
        }
        self.arrive(0);
        match &s.by {
            Some(e) => self.emblem(e, 36.0, 30.0, 26.0)?,
            None => self.sign(sign::TERMINAL, true, self.tint(), 36.0, 30.0),
        }
        let (texts, end) = (&self.ink.texts, s.size.end());
        self.text(&s.title, &texts.title, WHITE, rect(62.0, 9.0, end, 33.0));
        self.text(&s.about, &texts.time, GREY, rect(62.0, 32.0, end, 50.0));
        let room = self.slip_room(&s.lines);
        for (i, l) in s.lines.iter().enumerate() {
            self.arrive(i + 1);
            let a = s.size.line(i);
            self.slip_line(l, room, rect(a.left + 8.0, a.top, a.right - 8.0, a.bottom));
        }
        self.settle();
        Ok(())
    }

    /// The page with the weather of one place.
    fn weather(&mut self, w: &WeatherFace, scene: &Scene) {
        let view = View::Open(Page::Weather(w.size));
        let high = Page::Weather(w.size).height();
        for next in [false, true] {
            let Some(a) = area(view, Button::Turn(next)) else { continue };
            let ((x, y), over) = (a.middle(), scene.over(Button::Turn(next)));
            if over {
                self.rounded(GROOVE, of(a), 10.0);
            }
            let (c, by) = (if over { WHITE } else { GREY }, if next { 2.4 } else { -2.4 });
            self.line((x - by, y - 5.0), (x + by, y), 1.7, c);
            self.line((x + by, y), (x - by, y + 5.0), 1.7, c);
        }
        let end = if w.size.others { 352.0 } else { WIDTH - 20.0 };
        let Some(f) = &w.forecast else {
            let texts = &self.ink.texts;
            if w.size.knows == Knows::Nowhere {
                self.text(&w.name, &texts.title, WHITE, rect(20.0, 16.0, end, 42.0));
                let about = "Choose a town, or let desktop apps have your location";
                self.text(about, &texts.time, GREY, rect(20.0, 44.0, WIDTH - 20.0, 62.0));
                for (b, words) in
                    [(Button::Town, "Choose a town"), (Button::Allow, "Windows settings")]
                {
                    let Some(a) = area(view, b) else { continue };
                    let over = scene.over(b);
                    self.rounded(if over { self.tint() } else { TILE }, of(a), 13.0);
                    self.text(words, &texts.label, if over { DARK } else { WHITE }, of(a));
                }
                return;
            }
            self.text(&w.name, &texts.title, WHITE, rect(20.0, 16.0, end, 42.0));
            let (y, looks) = (high / 2.0, w.size.knows == Knows::Looks);
            let words = if looks { "Looking at the sky …" } else { "Nobody knows right now" };
            self.text(words, &texts.hint, GREY, rect(20.0, y - 12.0, 420.0, y + 12.0));
            if !looks {
                let r = rect(20.0, y + 10.0, 420.0, y + 32.0);
                let words = "There may be no internet";
                self.text(words, &texts.time_middle, thin(WHITE, 0.45), r);
            }
            return;
        };
        self.arrive(0);
        self.sky(Sky::of(f.code), f.day, (44.0, 43.0), 1.9, 0.0);
        let (texts, now) = (&self.ink.texts, degrees(f.warm, w.fahrenheit));
        let left = 74.0 + texts.width(&now, &texts.huge).unwrap_or(70.0) + 12.0;
        self.text(&now, &texts.huge, WHITE, rect(74.0, 14.0, left, 72.0));
        self.text(&w.name, &texts.title, WHITE, rect(left, 19.0, end, 44.0));
        let warns = f.warns();
        let feels = degrees(f.feels, w.fahrenheit);
        let about = match &warns {
            Some(words) => words.clone(),
            None => format!("{}, feels like {feels}", says(f.code, f.day)),
        };
        let c = if warns.is_some() { RAIN } else { GREY };
        self.text(&about, &texts.time, c, rect(left, 43.0, WIDTH - 20.0, 61.0));

        self.arrive(1);
        self.rounded(TILE, rect(16.0, 84.0, 424.0, 166.0), 16.0);
        let texts = &self.ink.texts;
        for (i, (h, name)) in f.hours.iter().zip(&w.hours).enumerate() {
            let x = 20.0 + 400.0 / HOURS as f32 * (i as f32 + 0.5);
            let line = |top: f32, bottom: f32| rect(x - 28.0, top, x + 28.0, bottom);
            self.text(name, &texts.time_middle, GREY, line(89.0, 105.0));
            self.sky(Sky::of(h.code), h.day, (x, 117.0), 0.85, 1.0);
            // less than that rarely comes
            if h.wet >= 20 {
                self.text(&format!("{}%", h.wet), &texts.time_middle, RAIN, line(127.0, 143.0));
            }
            self.text(&degrees(h.warm, w.fahrenheit), &texts.label, WHITE, line(142.0, 161.0));
        }
        self.arrive(2);
        self.rounded(TILE, rect(16.0, 174.0, 424.0, 238.0), 16.0);
        let texts = &self.ink.texts;
        for (i, (d, name)) in f.days.iter().zip(&w.days).enumerate() {
            let x = 20.0 + 400.0 / DAYS as f32 * (i as f32 + 0.5);
            self.text(name, &texts.time_middle, GREY, rect(x - 36.0, 179.0, x + 36.0, 195.0));
            self.sky(Sky::of(d.code), true, (x - 15.0, 214.0), 0.95, 1.0);
            let r = rect(x + 3.0, 198.0, x + 38.0, 216.0);
            self.text(&degrees(d.high, w.fahrenheit), &texts.artist, WHITE, r);
            let r = rect(x + 3.0, 215.0, x + 38.0, 231.0);
            self.text(&degrees(d.low, w.fahrenheit), &texts.time, GREY, r);
        }
        if w.size.outside {
            self.arrive(3);
            self.rounded(TILE, rect(16.0, 246.0, 424.0, 302.0), 16.0);
            let none = || ("–".to_owned(), "");
            let lasts = f.sun.and_then(|s| s.lasts()).unwrap_or_default();
            let (uv, burns) = f.uv.map_or(none(), |v| (format!("{}", v.round()), burns(v)));
            let air = f.air.map(|a| a.says(w.fahrenheit));
            let (air, good) = air.map_or(none(), |(n, word)| (n.to_string(), word));
            let whose = if w.fahrenheit { "Air quality (US)" } else { "Air quality (EU)" };
            let all =
                [("Daylight", &w.sun, &*lasts), ("UV today", &uv, burns), (whose, &air, good)];
            let texts = &self.ink.texts;
            for (i, (name, value, word)) in all.into_iter().enumerate() {
                let x = 20.0 + 400.0 / 3.0 * (i as f32 + 0.5);
                let line = |top: f32, bottom: f32| rect(x - 66.0, top, x + 66.0, bottom);
                self.text(name, &texts.time_middle, GREY, line(250.0, 266.0));
                self.text(value, &texts.label, WHITE, line(265.0, 284.0));
                self.text(word, &texts.time_middle, GREY, line(282.0, 298.0));
            }
        }
        if let Some(a) = area(view, Button::Forecasts) {
            let c = if scene.over(Button::Forecasts) { WHITE } else { thin(WHITE, 0.4) };
            self.text("Open-Meteo", &texts.time_right, c, of(a));
        }
    }

    fn question(&self, a: &Asked, scene: &Scene) -> Result<()> {
        let (texts, q, view) = (&self.ink.texts, &a.question, View::Asks(a.size()));
        let more = if a.waiting > 0 { 60.0 } else { 0.0 };
        let left = if q.logo.is_some() { 52.0 } else { 22.0 };
        if let Some(by) = &scene.asked_by {
            self.emblem(by, 33.0, 26.5, 21.0)?;
        }
        let r = rect(left, 13.0, WIDTH - 22.0 - more, 39.0);
        self.text(&q.title, &texts.title, WHITE, r);
        if a.waiting > 0 {
            let r = rect(WIDTH - 82.0, 13.0, WIDTH - 22.0, 39.0);
            self.text(&format!("+{}", a.waiting), &texts.time_right, GREY, r);
        }
        let r = rect(22.0, DETAIL, WIDTH - 22.0, DETAIL + LINE * a.lines as f32 + 1.0);
        self.text(&q.detail, &texts.long, GREY, r);
        for (i, words) in q.answers.iter().enumerate() {
            let (back, ink) = if i == 0 { (self.tint(), DARK) } else { (GROOVE, WHITE) };
            self.button(Button::Answer(i), words, back, ink, view, scene);
        }
        Ok(())
    }

    fn small_timer(&self, face: &Face, wide: f32) -> Result<()> {
        self.ring(face.part, AMBER, 22.0, 20.0, RING)?;
        let c = if face.held { thin(AMBER, 0.6) } else { AMBER };
        self.text(&face.text, &self.ink.texts.number, c, rect(34.0, 0.0, wide - 14.0, 40.0));
        Ok(())
    }

    fn open_timer(&self, face: &Face, scene: &Scene, view: View) {
        let texts = &self.ink.texts;
        // the one that rings has no room for that
        let another = area(view, Button::Another).filter(|_| view != View::Rang);
        let right = another.map_or(230.0, |a| a.left - 8.0);
        self.text(timer_name(face), &texts.artist, GREY, rect(20.0, 14.0, right, 34.0));
        self.text(&face.text, &texts.big, AMBER, rect(20.0, 33.0, right, 75.0));
        if let Some(a) = another {
            self.back(Button::Another, a, GROOVE, scene);
            let (x, y) = a.middle();
            self.sign(sign::PLUS, false, WHITE, x, y);
        }
        let light = [1.0, 0.78, 0.486, 1.0];
        let back = thin(AMBER, 0.2);
        self.button(Button::AddMinute, "+1 min", back, light, view, scene);
        let words = if face.held { "Go on" } else { "Pause" };
        self.button(Button::Hold, words, back, light, view, scene);
        self.button(Button::StopTimer, "Stop", GROOVE, WHITE, view, scene);
    }

    fn other_timers(&self, scene: &Scene, view: View) -> Result<()> {
        for (i, face) in scene.timers.iter().enumerate() {
            let (Some(a), Some(end)) =
                (area(view, Button::Other(i)), area(view, Button::EndOther(i)))
            else {
                continue;
            };
            if scene.over(Button::Other(i)) {
                self.back(Button::Other(i), a, TILE, scene);
            }
            let texts = &self.ink.texts;
            let c = if face.held { thin(AMBER, 0.6) } else { AMBER };
            self.ring(face.part, c, a.left + 18.0, a.middle().1, RING)?;
            let r = rect(a.left + 36.0, a.top, a.right - 84.0, a.bottom);
            self.text(timer_name(face), &texts.small_title, WHITE, r);
            let r = rect(a.right - 80.0, a.top, a.right - 8.0, a.bottom);
            self.text(&face.text, &texts.number, c, r);
            let over = scene.over(Button::EndOther(i));
            self.back(Button::EndOther(i), end, if over { TILE } else { thin(TILE, 0.0) }, scene);
            self.cross(end.middle(), if over { WHITE } else { GREY });
        }
        Ok(())
    }

    fn clock(&mut self, c: &ClockFace, scene: &Scene) {
        let view = View::Open(Page::Clock(c.presets.len(), c.back));
        if c.back {
            self.turns(Button::Before, false, view, scene);
        }
        self.arrive(0);
        if let Some(a) = area(view, Button::Field) {
            let r = of(a);
            let edge = match &c.typed {
                _ if c.wrong => RED,
                Some(_) => self.tint(),
                None => GROOVE,
            };
            self.rounded(TILE, r, 12.0);
            self.line_box(r, 12.0, 1.4, edge);
            let hint = if c.back {
                "“tea 5”, “90s”"
            } else {
                "“tea 5”, “90s”, “sleep 30”"
            };
            self.field(c.typed.as_ref(), hint, r);
        }
        self.arrive(1);
        self.button(Button::Focus, "Focus", GROOVE, WHITE, view, scene);
        self.button(Button::Stopwatch, "Stopwatch", GROOVE, WHITE, view, scene);
        for (i, minutes) in c.presets.iter().enumerate() {
            self.arrive(2 + i);
            let words = format!("{minutes} min");
            self.button(Button::Preset(i), &words, TILE, WHITE, view, scene);
        }
        self.settle();
    }

    fn peek(&mut self, p: &PeekFace, scene: &Scene) -> Result<()> {
        let view = View::Open(Page::Peek(p.others));
        let texts = &self.ink.texts;
        self.turns(Button::Before, false, view, scene);
        self.turns(Button::Turn(false), false, view, scene);
        self.turns(Button::Turn(true), true, view, scene);
        let end = if p.others { 350.0 } else { 420.0 };
        self.text(&p.name, &texts.small_title, WHITE, rect(52.0, 8.0, end, 28.0));
        self.text(&p.about, &texts.time, GREY, rect(52.0, 26.0, end, 45.0));
        let r = self.back(Button::Peeked, places::PEEK, thin(TILE, 0.5), scene);
        let (x, y) = places::PEEK.middle();
        self.arrive(0);
        match &p.shows {
            Shows::Waits => {}
            Shows::Picture(p) => {
                // small ones stay as small as they are
                let half = (p.width as f32 / 2.0, p.height as f32 / 2.0);
                let wide = half.0.min((r.right - r.left) / 2.0 - 8.0);
                let high = half.1.min((r.bottom - r.top) / 2.0 - 8.0);
                self.picture(p, rect(x - wide, y - high, x + wide, y + high), 8.0)?;
            }
            Shows::Text(lines) => {
                for (i, line) in lines.iter().enumerate() {
                    let top = r.top + 12.0 + 15.4 * i as f32;
                    let r = rect(r.left + 14.0, top, r.right - 14.0, top + 15.4);
                    self.text(line, &texts.small_code, WHITE, r);
                }
            }
            Shows::Icon(p) => {
                self.picture(p, rect(x - 48.0, y - 48.0, x + 48.0, y + 48.0), 0.0)?;
            }
            Shows::Nothing => {
                let r = rect(r.left, y - 12.0, r.right, y + 12.0);
                self.text("There’s nothing to see of this one", &texts.hint, GREY, r);
            }
        }
        self.settle();
        Ok(())
    }

    fn shelf(&mut self, s: &ShelfFace, scene: &Scene) -> Result<()> {
        let view = View::Open(Page::Shelf(s.files.len(), s.panes));
        let texts = &self.ink.texts;
        let shares = !s.panes.heads(Tab::Shelf).is_empty();
        self.heads(s.panes, Pane::Files, scene);
        if s.files.is_empty() {
            self.arrive(0);
            let down = if shares { 26.0 } else { 0.0 };
            let rect = |l: f32, t: f32, r: f32, b: f32| rect(l, t + down, r, b + down);
            let r = rect(20.0, 16.0, 420.0, 92.0);
            self.rounded(if s.dropping { GROOVE } else { TILE }, r, 16.0);
            let (words, hint) = if s.dropping {
                ("Let go to keep them here", "The files stay where they are")
            } else {
                ("Drop files here", "Then drag them out wherever you need them")
            };
            self.text(words, &texts.note, WHITE, rect(20.0, 30.0, 420.0, 54.0));
            self.text(hint, &texts.hint, GREY, rect(20.0, 54.0, 420.0, 74.0));
            self.settle();
            return Ok(());
        }
        let count = match s.count {
            _ if s.dropping => "Let go to keep them here".into(),
            1 => "1 file".into(),
            n if n > s.files.len() => format!("{n} files, scroll for more"),
            n => format!("{n} files"),
        };
        if shares {
            let count = if s.dropping { "Let go" } else { count.split(',').next().unwrap_or("") };
            let r = rect(300.0, 11.0, 354.0, 35.0);
            if s.panes.heads(Tab::Shelf).last().is_some_and(|(_, a)| a.right < 300.0) {
                self.text(count, &texts.time_right, GREY, r);
            }
        } else if let Some(a) = area(view, Button::All) {
            if scene.over(Button::All) {
                self.pill(TILE, of(a));
            }
            self.text(&count, &texts.small_title, WHITE, rect(20.0, 11.0, 260.0, 35.0));
        }
        self.button(Button::Clear, "Clear", TILE, GREY, view, scene);
        for (i, f) in s.files.iter().enumerate() {
            let Some(a) = area(view, Button::Tile(i)) else { continue };
            self.arrive(i);
            let over = scene.over(Button::Tile(i)) || scene.over(Button::Remove(i));
            self.rounded(if over { GROOVE } else { TILE }, of(a), 12.0);
            match &f.picture {
                Some(p) => {
                    let r = rect(a.left + 6.0, a.top + 6.0, a.right - 6.0, a.top + 66.0);
                    self.picture(p, r, 5.0)?;
                }
                None => self.sign(sign::SHELF, true, FAINT, a.middle().0, a.top + 36.0),
            }
            let r = rect(a.left + 5.0, a.top + 68.0, a.right - 5.0, a.bottom - 4.0);
            self.text(&f.name, &texts.time_middle, GREY, r);
            if over && let Some(x) = area(view, Button::Remove(i)) {
                let (cx, cy) = x.middle();
                let c = if scene.over(Button::Remove(i)) {
                    [0.45, 0.45, 0.47, 1.0]
                } else {
                    [0.2, 0.2, 0.21, 1.0]
                };
                self.dot(c, cx, cy, 9.0);
                self.line((cx - 2.8, cy - 2.8), (cx + 2.8, cy + 2.8), 1.5, WHITE);
                self.line((cx - 2.8, cy + 2.8), (cx + 2.8, cy - 2.8), 1.5, WHITE);
            }
        }
        self.settle();
        Ok(())
    }

    fn controls(&mut self, c: &Controls, scene: &Scene) -> Result<()> {
        let page = Page::Controls {
            volume: scene.volume.is_some(),
            light: scene.light.is_some(),
            outputs: c.outputs.len(),
            apps: c.apps.len(),
            microphone: c.microphone.is_some(),
            gadgets: !c.batteries.is_empty(),
        };
        let view = View::Open(page);
        let texts = &self.ink.texts;
        let mut row = 0;
        let number = |t: island::shape::places::Track| rect(380.0, t.y - 12.0, 420.0, t.y + 12.0);
        if let (Some(v), Some(t)) = (&scene.volume, track(view, Slider::Volume)) {
            self.arrive(row);
            row += 1;
            let c = if scene.over(Button::Mute) { WHITE } else { GREY };
            self.speaker(22.0, t.y, v, c)?;
            self.bar(view, Slider::Volume, v.part(), WHITE, scene);
            self.text(&v.words(), &texts.number, WHITE, number(t));
        }
        if !c.outputs.is_empty() {
            self.arrive(row);
            row += 1;
        }
        for (i, (name, kind, on)) in c.outputs.iter().enumerate() {
            let Some(a) = area(view, Button::Output(i)) else { continue };
            let (tint, over) = (self.tint(), scene.over(Button::Output(i)));
            self.back(Button::Output(i), a, if *on { thin(tint, 0.26) } else { TILE }, scene);
            let c = if *on { tint } else { GREY };
            self.sign(plays(*kind), false, c, a.left + 18.0, a.middle().1);
            let r = rect(a.left + 34.0, a.top + 5.0, a.right - 8.0, a.bottom - 5.0);
            self.text(name, &texts.time, if *on || over { WHITE } else { GREY }, r);
        }
        if let (Some(p), Some(t)) = (scene.light, track(view, Slider::Light)) {
            self.arrive(row);
            row += 1;
            self.sign(sign::SUN, true, GREY, 31.0, t.y);
            self.bar(view, Slider::Light, p as f32 / 100.0, WHITE, scene);
            self.text(&p.to_string(), &texts.number, WHITE, number(t));
        }
        for (i, app) in c.apps.iter().enumerate() {
            let Some(t) = track(view, Slider::App(i)) else { continue };
            self.arrive(row);
            row += 1;
            let see = self.see;
            // one that's off steps back
            self.see *= if app.volume.muted { 0.45 } else { 1.0 };
            match &app.picture {
                Some(p) => self.picture(p, rect(21.0, t.y - 10.0, 41.0, t.y + 10.0), 0.0)?,
                None => self.sign(sign::APP, true, GREY, 31.0, t.y),
            }
            let c = if scene.over(Button::App(i)) { WHITE } else { GREY };
            let words = rect(50.0, t.y - 12.0, 140.0, t.y + 12.0);
            self.text(&app.name, &texts.time, c, words);
            self.text(&app.volume.words(), &texts.number, GREY, number(t));
            self.see = see;
            self.bar(view, Slider::App(i), app.volume.part(), GREY, scene);
        }
        let chip = |s: &Self,
                    b: Button,
                    sign: char,
                    on: Option<Paint>,
                    title: &str,
                    about: &str| {
            let Some(a) = area(view, b) else { return };
            s.back(b, a, on.map_or(TILE, |c| thin(c, 0.26)), scene);
            s.sign(sign, true, on.unwrap_or(GREY), a.left + 23.0, (a.top + a.bottom) / 2.0);
            let left = a.left + 44.0;
            s.text(
                title,
                &texts.small_title,
                WHITE,
                rect(left, a.top + 3., a.right - 8., a.top + 23.),
            );
            s.text(about, &texts.time, GREY, rect(left, a.top + 21., a.right - 8., a.bottom - 3.));
        };
        self.arrive(row);
        if let Some(a) = area(view, Button::Colour) {
            self.back(Button::Colour, a, TILE, scene);
            let c = if scene.over(Button::Colour) { WHITE } else { GREY };
            self.sign(sign::PIPETTE, true, c, (a.left + a.right) / 2.0, a.middle().1);
        }
        if let Some((muted, by)) = &c.microphone {
            let about = match by {
                _ if *muted => "Off for every app".into(),
                Some(app) => format!("{app} is listening"),
                None => "Nobody is listening".into(),
            };
            let on = if *muted { Some(RED) } else { by.as_ref().map(|_| AMBER) };
            chip(self, Button::Microphone, sign::MICROPHONE, on, "Microphone", &about);
            if *muted && let Some(a) = area(view, Button::Microphone) {
                let (x, y) = (a.left + 23.0, (a.top + a.bottom) / 2.0);
                self.line((x - 7.0, y - 7.0), (x + 7.0, y + 7.0), 1.7, RED);
            }
        }
        self.arrive(row + 1);
        let about = if c.awake { "The screen stays on" } else { "Sleeps as usual" };
        chip(self, Button::Awake, sign::CUP, c.awake.then_some(self.tint()), "Keep awake", about);
        let y = page.batteries();
        let wide = 400.0 / c.batteries.len().clamp(1, 3) as f32;
        for (i, (name, percent)) in c.batteries.iter().take(3).enumerate() {
            self.arrive(row + 2 + i);
            let left = 20.0 + wide * i as f32;
            let c = if *percent <= 20 { RED } else { GREY };
            self.battery(left, y, *percent, c);
            let r = rect(left + 38.0, y - 12.0, left + wide - 8.0, y + 12.0);
            self.text(&format!("{name}, {percent}%"), &texts.time, GREY, r);
        }
        self.settle();
        Ok(())
    }

    /// Dots along the bottom edge that grow into the tabs.
    fn tabs(&self, scene: &Scene) {
        let out = scene.strip;
        let between = |small: f32, large: f32| small + (large - small) * out;
        let y = between(30.0, 15.0);
        let open = scene.tab;
        let x = |i: f32| WIDTH / 2.0 + Tab::along(i, between(13.0, Tab::apart()), open);
        let (wide, high) = (between(14.0, 48.0) / 2.0, between(4.0, 28.0) / 2.0);
        let hint = if scene.bare { out } else { 1.0 };
        let mark = thin(WHITE, between(0.7, GROOVE[3]) * hint);
        let along = x(scene.tab);
        self.pill(mark, rect(along - wide, y - high, along + wide, y + high));
        for (i, t) in Tab::all().enumerate() {
            let sign = match t {
                Tab::Hub => None,
                Tab::Home => Some(sign::HOME),
                Tab::Music => Some(sign::MUSIC),
                Tab::Going => Some(sign::GOING),
                Tab::Shelf => Some(sign::SHELF),
                Tab::Clock => Some(sign::CLOCK),
                Tab::Controls => Some(sign::CONTROLS),
                Tab::Busy => Some(sign::PROCESSOR),
                Tab::Weather => Some(sign::CLOUD),
                Tab::Calendar => Some(sign::CALENDAR),
                Tab::Yours => Some(sign::TERMINAL),
            };
            // the marked one is longer, so the others make room for it
            let room = 5.0 * (1.0 - out) * (i as f32 - scene.tab).clamp(-1.0, 1.0);
            let x = x(i as f32) + room;
            let near = 1.0 - (scene.tab - i as f32).abs().min(1.0);
            let seen = Tab::seen(i as f32, open);
            // the marked one is a dot already
            self.dot(thin(WHITE, 0.34 * hint * seen * (1.0 - out) * (1.0 - near)), x, y, 2.0);
            let lift: f32 = if scene.over(Button::Tab(t)) { 0.8 } else { 0.5 };
            let there = ((out - 0.35) / 0.65).max(0.0);
            let c = thin(WHITE, lift.max(near) * there * seen);
            match (sign, Mark::named("github")) {
                (Some(sign), _) => self.sign(sign, false, c, x, y),
                (None, Some(m)) => _ = self.mark(m, c, x, y, 16.0),
                _ => {}
            }
        }
        // there's more on that side
        let (before, after) = (Tab::first(open), Tab::after(open));
        let next = Tab::count() as f32 - after;
        for (much, i, x, way) in
            [(before, before - 1.0, ARROW, -2.0), (after, next, WIDTH - ARROW, 2.0)]
        {
            let over = Tab::all().nth(i.round().max(0.0) as usize).map(Button::Tab);
            let lift = if over.is_some_and(|b| scene.over(b)) { 0.9 } else { 0.5 };
            let c = thin(WHITE, lift * much.min(1.0) * ((out - 0.35) / 0.65).max(0.0));
            self.line((x - way, y - 4.5), (x + way, y), 1.6, c);
            self.line((x + way, y), (x - way, y + 4.5), 1.6, c);
        }
    }

    fn dots(&mut self, scene: &Scene, world: Matrix3x2, middle: f32) {
        let Pose { width, height, gap, .. } = scene.pose;
        let y = gap + height / 2.0;
        let inset = if scene.view == View::Rest { 12.0 } else { 7.5 };
        let r = (height / 6.0).clamp(1.8, 2.4);
        let [listening, watching, shelf] = scene.dots;
        for (seen, c, x) in [
            (listening * (1.0 - watching), AMBER, middle + width / 2.0 - inset),
            (watching, GREEN, middle + width / 2.0 - inset),
            (shelf, GREY, middle - width / 2.0 + inset),
        ] {
            if seen > 0.0 {
                self.enter(world, seen);
                self.dot(c, x, y, r);
            }
        }
    }

    fn song(&mut self, p: &Playing, scene: &Scene) -> Result<()> {
        let texts = &self.ink.texts;
        for (t, (left, right)) in scene.small.things.into_iter().zip(scene.small.spans()) {
            let r = rect(left, 0.0, right, 40.0);
            self.see = self.seen;
            match t {
                Thing::Title => {
                    self.see *= p.fresh;
                    self.name(&p.name, &texts.small_title, WHITE, r, p.slides[0])?;
                }
                Thing::Words => {
                    let Some(v) = &scene.words.small else { continue };
                    // while nobody sings, there's room for what it's called
                    let titled = scene.small.of(Thing::Title).is_some();
                    let rest = (!titled).then_some((p.name.as_str(), p.slides[0]));
                    self.see *= p.fresh;
                    self.verse(v, r, Rows::One, rest)?;
                }
                Thing::Bars => {
                    // they make room for what's called out, and are at the end
                    // of it otherwise
                    let call = scene.words.call.as_ref().filter(|_| scene.small.calls > 0.0);
                    let first = scene.small.things[0] == Thing::Bars;
                    let from = if first { left } else { right - BARS_WIDE };
                    let r = rect(from, 11.0, from + BARS_WIDE, 29.0);
                    let c = self.bar_tint(scene.bars, p.what.accent);
                    // one after the other, as they share the room
                    self.see *= (1.0 - 2.0 * scene.small.calls).max(0.0);
                    if scene.small.bars {
                        self.bars(&p.bars, r, scene.bars, c)?;
                    }
                    if let Some(call) = call {
                        self.see = self.seen * (2.0 * call.seen - 1.0).max(0.0);
                        // it isn't squeezed while its place opens
                        let wide =
                            Small { calls: 1.0, ..scene.small }.of(t).map_or(0.0, |s| s.1 - s.0);
                        let from = if first { left } else { right - wide };
                        let r = rect(from, 8.0, from + wide, 32.0);
                        self.sweep(&call.words, &texts.artist, c, r, true, Some(call.sung), 0.0)?;
                    }
                }
                Thing::Time => {
                    self.text(&clock(p.position), &texts.time_middle, thin(WHITE, 0.72), r);
                }
                Thing::Left => self.text(&p.left, &texts.time_middle, thin(WHITE, 0.72), r),
                Thing::Cover | Thing::Nothing => {}
            }
        }
        self.see = self.seen;
        Ok(())
    }

    /// The buttons that both players have.
    fn steer(&mut self, p: &Playing, view: View, scene: &Scene) -> Result<()> {
        let accent = full(p.what.accent);
        for (button, can) in [
            (Button::Previous, p.what.previous),
            (Button::Toggle, p.what.toggle),
            (Button::Next, p.what.next),
        ] {
            let Some(a) = area(view, button) else { continue };
            let ((x, y), over) = (a.middle(), can && scene.over(button));
            if over {
                self.pill(GROOVE, of(a));
            }
            let c = if can { WHITE } else { FAINT };
            let press = if over && scene.pressed { 0.86 } else { 1.0 };
            self.icon(button, p.what.playing, c, x, y, press)?;
        }
        if let Some(a) = area(view, Button::Genius) {
            let ((x, y), over) = (a.middle(), scene.over(Button::Genius));
            let by = if over && scene.pressed { 0.64 } else { 0.72 };
            let c = if over { YELLOW } else { thin(WHITE, 0.45) };
            if let Some(m) = Mark::named("genius") {
                self.mark(m, c, x, y, 24.0 * by)?;
            }
        }
        if let Some(a) = area(view, Button::Stats) {
            let ((x, y), over) = (a.middle(), scene.over(Button::Stats));
            let by = if over && scene.pressed { 0.9 } else { 1.0 };
            let c = if over { SPOTIFY } else { thin(WHITE, 0.45) };
            for (i, high) in [6.0, 14.0, 10.0].into_iter().enumerate() {
                let x = x + (i as f32 - 1.0) * 5.0 * by;
                self.line((x, y + 6.0 * by), (x, y + (7.0 - high) * by), 2.6 * by, c);
            }
        }
        if let Some(a) = area(view, Button::Like) {
            let ((x, y), known) = (a.middle(), scene.heart != Heart::Asks);
            if known && scene.over(Button::Like) {
                self.pill(GROOVE, of(a));
            }
            let (sign, c) = match scene.heart {
                Heart::On => (sign::HEART_FULL, accent),
                Heart::Off => (sign::HEART, GREY),
                _ => (sign::HEART, FAINT),
            };
            // the big one has less room for it
            self.sign(sign, a.bottom - a.top > 24.0, c, x, y);
        }
        if let Some(a) = area(view, Button::Playlists) {
            let (x, y) = a.middle();
            if scene.over(Button::Playlists) {
                self.pill(GROOVE, of(a));
            }
            self.sign(sign::PLUS, false, GREY, x, y);
        }
        let repeat = p.what.repeat;
        let again = if repeat == Some(Repeat::One) { sign::REPEAT_ONE } else { sign::REPEAT };
        for (button, sign, on) in [
            (Button::Shuffle, sign::SHUFFLE, p.what.shuffle),
            (Button::Repeat, again, repeat.map(|r| r != Repeat::Off)),
        ] {
            let (Some(on), Some(a)) = (on, area(view, button)) else { continue };
            if scene.over(button) {
                self.pill(GROOVE, of(a));
            }
            let (x, y) = a.middle();
            self.sign(sign, true, if on { accent } else { GREY }, x, y);
            if on {
                self.dot(accent, x, y + 13.0, 1.6);
            }
        }
        Ok(())
    }

    /// The big player. Its cover is drawn on its own, as it travels there.
    fn large(&mut self, f: &LargeFace, p: &Playing, scene: &Scene) -> Result<()> {
        let view = View::Open(Page::Large(f.layout));
        let texts = &self.ink.texts;
        let accent = full(p.what.accent);
        let (left, right) = (COVER.left, COVER.right);
        self.see = self.seen * p.fresh;
        let [_, title, artist] = p.slides;
        let end = names(area(view, Button::Like).is_some());
        self.name(&p.what.title, &texts.title, WHITE, rect(left, 242.0, end, 266.0), title)?;
        self.name(&p.what.artist, &texts.artist, SOFTER, rect(left, 266.0, end, 287.0), artist)?;
        self.see = self.seen;
        if let Some(t) = track(view, Slider::Progress) {
            self.bar(view, Slider::Progress, p.part, accent, scene);
            let r = rect(left, t.y + 6.0, right, t.y + 24.0);
            if !p.end.is_empty() {
                let c = if scene.over(Button::Times) { WHITE } else { SOFTER };
                self.text(&clock(p.position), &texts.time, SOFTER, r);
                self.text(&p.end, &texts.time_right, c, r);
            }
        }
        self.steer(p, view, scene)?;
        if let Some(a) = area(view, Button::Smaller) {
            let c = if scene.over(Button::Smaller) { WHITE } else { thin(WHITE, 0.45) };
            self.corners(a.middle(), false, c);
        }
        let volume = scene.own.as_ref().map(|o| o.volume).or(scene.volume);
        if let (Some(v), Some(t)) = (&volume, track(view, Slider::Volume)) {
            let c = if scene.over(Button::Mute) { WHITE } else { SOFTER };
            self.speaker(t.left - 23.0, t.y, v, c)?;
            self.bar(view, Slider::Volume, v.part(), WHITE, scene);
        }
        if let Some(title) = &f.then {
            let a = THEN;
            let over = scene.over(Button::Then);
            let r = rect(a.left, a.top, a.right, a.bottom);
            let c = if over { WHITE } else { SOFTER };
            self.text("Next", &texts.time, thin(WHITE, 0.42), r);
            self.text(title, &texts.time, c, rect(a.left + 32.0, a.top, a.right, a.bottom));
        }
        match &f.verses {
            Some(v) if !v.lines.is_empty() => self.verses(f, v, p)?,
            _ => {
                // the music instead
                let y = (WORDS.top + WORDS.bottom) / 2.0;
                let r = rect(WORDS.left + 40.0, y - 64.0, WORDS.right - 40.0, y + 48.0);
                self.bars(&p.wave, r, scene.bars, self.bar_tint(scene.bars, p.what.accent))?;
                let r = rect(WORDS.left, y + 66.0, WORDS.right, y + 88.0);
                self.text(f.why, &texts.hint, thin(WHITE, 0.5), r);
            }
        }
        self.see = self.seen;
        Ok(())
    }

    /// All the words of a song, around the line that's sung.
    fn verses(&mut self, f: &LargeFace, v: &Verses, p: &Playing) -> Result<()> {
        let seen = self.see * p.fresh;
        let (by, room) = (v.size, (WORDS.right - WORDS.left) / v.size);
        self.clip(rect(WORDS.left - 12.0, 0.0, WORDS.right + 8.0, HIGH));
        let scrolled = v.scrolled(f.at) + f.looks;
        for (i, l) in v.lines.iter().enumerate() {
            let top = l.top - scrolled;
            if top + l.high < WORDS.top - 8.0 || top > WORDS.bottom + 8.0 {
                continue;
            }
            // how much it's the one that's sung
            let near = (1.0 - (i as f32 - f.at).abs()).clamp(0.0, 1.0);
            let past = i as f32 <= f.at - 0.5;
            // whoever looks around wants to read all of them
            let rest = if past { 0.26 } else { 0.46 } + if f.browses { 0.2 } else { 0.0 };
            let rest = if f.over == Some(i) { 0.85 } else { rest };
            let sung = f.sung.filter(|_| f.now == Some(i));
            let bright = if sung.is_some() { 1.0 } else { rest + (1.0 - rest) * near };
            // it grows a little from its left end
            let zoom = 0.955 + 0.045 * near;
            let format = &self.ink.texts.verse;
            // from here on in units of the words, around their middle
            let half = ROW * l.words.len().max(1) as f32 / 2.0;
            let middle = top + half * by;
            let grown = then(stretch(zoom * by, WORDS.left, middle), self.place);
            unsafe { self.t.SetTransform(&grown) };
            if l.words.is_empty() {
                self.see = seen * bright * Verses::seen(middle);
                self.text("♪", format, WHITE, rect(0.0, -half, room, half));
            }
            for (n, row) in l.words.iter().enumerate() {
                let y = ROW * n as f32 - half;
                self.see = seen * bright * Verses::seen(middle + (y + ROW / 2.0) * by);
                let wide = self.ink.texts.width(&row.words, format)?.max(1.0);
                let end = match sung.map(|s| row.lit(s)) {
                    Some(n) if n >= row.letters() as f32 => None,
                    Some(n) => {
                        let x = self.ink.texts.until(&row.words, n, format)?;
                        Some(x * (wide + SOFT) / wide)
                    }
                    None => None,
                };
                let r = rect(-4.0, y, room + 8.0, y + ROW);
                self.glow(&row.words, format, WHITE, r, (0.0, wide), end);
            }
            // what's called out is smaller, and in the colour of the song
            let lit = f.calls.iter().find(|(n, _)| *n == i).map(|(_, lit)| *lit);
            let format = &self.ink.texts.call;
            for (n, row) in l.calls.iter().enumerate() {
                let y = half + CALL * n as f32;
                let see = if lit.is_some() { near.max(0.55) } else { rest * 0.9 };
                self.see = seen * see * Verses::seen(middle + (y + CALL / 2.0) * by);
                let wide = self.ink.texts.width(&row.words, format)?.max(1.0);
                let end = match lit.map(|s| row.lit(s)) {
                    Some(n) if n < row.letters() as f32 => {
                        let x = self.ink.texts.until(&row.words, n, format)?;
                        Some(x * (wide + SOFT) / wide)
                    }
                    _ => None,
                };
                let c = full(p.what.accent);
                let r = rect(-4.0, y, room + 8.0, y + CALL);
                self.glow(&row.words, format, c, r, (1.0, wide), end);
            }
        }
        unsafe { self.t.SetTransform(&self.place) };
        self.unclip();
        self.see = seen;
        Ok(())
    }

    /// Two corners that point out to grow, or in to shrink.
    fn corners(&self, (x, y): (f32, f32), out: bool, c: Paint) {
        for s in [1.0, -1.0] {
            let at = |d: f32| (x + d * s, y - d * s);
            let (tip, end) = if out { (6.2, 1.8) } else { (1.6, 6.4) };
            let arm = if out { -4.4 } else { 4.4 };
            let (tx, ty) = at(tip);
            self.line((tx, ty), at(end), 1.6, c);
            self.line((tx, ty), (tx + arm * s, ty), 1.6, c);
            self.line((tx, ty), (tx, ty - arm * s), 1.6, c);
        }
    }

    /// The words of a song around the line that's sung. `rest` stands in for a
    /// line where nobody sings.
    fn verse(
        &mut self,
        v: &Verse,
        r: D2D_RECT_F,
        rows: Rows,
        rest: Option<(&str, Option<Slide>)>,
    ) -> Result<()> {
        let texts = &self.ink.texts;
        let (format, seen) = (&texts.small_title, self.see);
        let middle = (r.top + r.bottom) / 2.0;
        let (first, centred) = match rows {
            Rows::One => (middle, false),
            Rows::Two { centred } => (middle - VERSE / 2.0, centred),
        };
        let one = v.how == Sung::One;
        for (words, from, now) in v.around() {
            let beats = now && v.sung.is_some();
            let see = match rows {
                Rows::One => 1.0 - from.abs() * 1.1,
                Rows::Two { .. } if from < 0.0 => 1.0 + 1.6 * from,
                // it lights up by its words
                Rows::Two { .. } if beats => 1.0,
                Rows::Two { .. } if from < 1.0 => 1.0 - 0.62 * from,
                Rows::Two { .. } => 0.38 * (2.0 - from),
            };
            if see <= 0.0 || one && !now {
                continue;
            }
            self.see = seen * see.min(1.0);
            let y = first + (VERSE + 1.0) * from;
            let line = rect(r.left, y - 12.0, r.right, y + 12.0);
            match rest {
                _ if !words.is_empty() => {}
                Some((name, slide)) => {
                    self.name(name, format, WHITE, line, slide)?;
                    continue;
                }
                None => {
                    self.sweep("♪", format, GREY, line, centred, None, 0.0)?;
                    continue;
                }
            }
            if one && beats {
                self.see = seen;
                let Some((a, b, up)) = v.word else { continue };
                let word: String = words.chars().skip(a).take(b - a).collect();
                let format = if rows == Rows::One { &texts.title } else { &texts.heading };
                let wide = self.ink.texts.width(&word, format)?;
                let fits = ((r.right - r.left) / wide.max(1.0)).min(1.0);
                let by = fits * (0.8 + 0.2 * ease(DECEL, up));
                let x = (r.left + r.right) / 2.0;
                self.see *= 0.35 + 0.65 * up;
                let place = then(around(x, middle, by, 0.0, 0.0), self.place);
                unsafe { self.t.SetTransform(&place) };
                let half = wide / 2.0 + 2.0;
                let r = rect(x - wide / 2.0, middle - 20.0, x + half, middle + 20.0);
                self.text(&word, format, WHITE, r);
                unsafe { self.t.SetTransform(&self.place) };
                continue;
            }
            let along = if now { v.along } else { 0.0 };
            let sung = v.sung.filter(|_| now);
            self.sweep(words, format, WHITE, line, centred, sung, along)?;
        }
        self.see = seen;
        Ok(())
    }

    /// A line that lights up from its start to the letter that's `sung`. If it's
    /// too long it goes along with that, or is `along` its way.
    #[allow(clippy::too_many_arguments)]
    fn sweep(
        &self,
        words: &str,
        format: &IDWriteTextFormat,
        c: Paint,
        r: D2D_RECT_F,
        centred: bool,
        sung: Option<f32>,
        along: f32,
    ) -> Result<()> {
        let (wide, room) = (self.ink.texts.width(words, format)?.max(1.0), r.right - r.left);
        let over = (wide - room).max(0.0);
        let lit = sung.map(|n| self.ink.texts.until(words, n, format)).transpose()?;
        let gone = match lit {
            Some(x) => (x - room * 0.45).clamp(0.0, over),
            None => over * ((along - 0.15) / 0.7).clamp(0.0, 1.0),
        };
        let left = match over > 0.0 {
            true => r.left - gone,
            false if centred => (r.left + r.right - wide) / 2.0,
            false => r.left,
        };
        // the soft end is before the first letter at first, and past the last one
        // once all of it is sung
        let end = lit.map(|x| left + x * (wide + SOFT) / wide);
        self.glow(words, format, c, r, (left, wide), end);
        Ok(())
    }

    /// A line of words that starts at `left` and is `wide`, which can be further
    /// than its room goes. It's lit up to `end`.
    fn glow(
        &self,
        words: &str,
        format: &IDWriteTextFormat,
        c: Paint,
        r: D2D_RECT_F,
        (left, wide): (f32, f32),
        end: Option<f32>,
    ) {
        if left >= r.right || left + wide <= r.left {
            return;
        }
        let light =
            |x: f32| end.map_or(1.0, |e| DIM + (1.0 - DIM) * ((e - x) / SOFT).clamp(0.0, 1.0));
        let before = ((r.left - left) / 12.0).clamp(0.0, 1.0);
        let after = ((left + wide - r.right) / 20.0).clamp(0.0, 1.0);
        let fade = |x: f32| {
            let a = 1.0 - before * (1.0 - (x - r.left) / 12.0).clamp(0.0, 1.0);
            let b = 1.0 - after * (1.0 - (r.right - x) / 20.0).clamp(0.0, 1.0);
            a * b
        };
        let e = end.unwrap_or(r.left);
        let mut at = [r.left, r.left + 12.0, e - SOFT, e, r.right - 20.0, r.right];
        at.iter_mut().for_each(|x| *x = x.clamp(r.left, r.right));
        at.sort_by(f32::total_cmp);
        let bright = |x: f32| light(x) * fade(x);
        let line = rect(left, r.top, left + wide + 4.0, r.bottom);
        let words: Vec<u16> = words.encode_utf16().collect();
        let strip = |from: f32, to: f32, see: f32| unsafe {
            if see > 0.01 && to > from && to > left && from < left + wide + 1.0 {
                let r = rect(from, r.top - 4.0, to, r.bottom + 4.0);
                self.t.PushAxisAlignedClip(&r, D2D1_ANTIALIAS_MODE_ALIASED);
                let brush = self.colour(thin(c, see));
                let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
                let measure = DWRITE_MEASURING_MODE_NATURAL;
                self.t.DrawText(&words, format, &line, brush, options, measure);
                self.t.PopAxisAlignedClip();
            }
        };
        // where it gets darker, in thin strips next to each other
        for (from, to) in at.windows(2).map(|w| (w[0], w[1])) {
            let slope = (bright(from + 0.01) - bright(to - 0.01)).abs();
            let count = if slope < 0.02 { 1.0 } else { ((to - from) / 1.5).ceil() };
            let wide = (to - from) / count;
            for i in 0..count as usize {
                let x = from + wide * i as f32;
                strip(x, x + wide, bright(x + wide / 2.0));
            }
        }
    }

    fn player(&mut self, p: &Playing, view: View, scene: &Scene) -> Result<()> {
        let texts = &self.ink.texts;
        let accent = full(p.what.accent);
        self.see = self.seen * p.fresh;
        let l = scene.layout(p);
        let ((left, right), [_, title, artist]) = (l.names(), p.slides);
        let line = |top: f32, bottom: f32| rect(left, top, right, bottom);
        if p.what.artist.is_empty() {
            self.name(&p.what.title, &texts.title, WHITE, line(20.0, 92.0), title)?;
        } else {
            self.name(&p.what.title, &texts.title, WHITE, line(31.0, 57.0), title)?;
            self.name(&p.what.artist, &texts.artist, GREY, line(57.0, 79.0), artist)?;
        }
        self.see = self.seen;
        // the sound, and how loud it is
        let ((left, right), y) = (l.beside(), l.right().0);
        match l.corner() {
            Spot::Bars => {
                let r = rect(left, y - 19.0, right, y + 19.0);
                self.bars(&p.wave, r, scene.bars, self.bar_tint(scene.bars, p.what.accent))?;
            }
            Spot::Words => {
                let r = rect(left, y - VERSE, right, y + VERSE);
                let v = scene.words.player.as_ref();
                v.map(|v| self.verse(v, r, Rows::Two { centred: false }, None)).transpose()?;
            }
            Spot::Nothing => {}
        }
        self.see = self.seen;
        let volume = scene.own.as_ref().map(|o| o.volume).or(scene.volume);
        if let (Some(v), Some(t)) = (&volume, track(view, Slider::Volume)) {
            let c = if scene.over(Button::Mute) { WHITE } else { GREY };
            self.speaker(309.0 + l.aside(), t.y, v, c)?;
            self.bar(view, Slider::Volume, v.part(), WHITE, scene);
        }
        if let Some(t) = track(view, Slider::Progress) {
            self.bar(view, Slider::Progress, p.part, accent, scene);
            if !p.end.is_empty() {
                let start = rect(20.0, t.y - 10.0, t.left, t.y + 10.0);
                self.text(&clock(p.position), &texts.time, GREY, start);
                let end = rect(t.right, t.y - 10.0, WIDTH - 20.0, t.y + 10.0);
                let c = if scene.over(Button::Times) { WHITE } else { GREY };
                self.text(&p.end, &texts.time_right, c, end);
            }
        }
        self.steer(p, view, scene)?;
        if let Some(a) = area(view, Button::Larger) {
            let c = if scene.over(Button::Larger) { WHITE } else { thin(WHITE, 0.45) };
            self.corners(a.middle(), true, c);
        }
        let top = Page::Player(l).height() - 51.0;
        match (l.foot(), &scene.words.player) {
            (Spot::Words, Some(v)) => {
                let r = rect(20.0, top - 1.0, WIDTH - 20.0, top + 2.0 * VERSE - 1.0);
                self.verse(v, r, Rows::Two { centred: true }, None)?;
            }
            (Spot::Bars, _) => {
                let r = rect(32.0, top + 2.0, WIDTH - 32.0, top + 36.0);
                self.bars(&p.wave, r, scene.bars, self.bar_tint(scene.bars, p.what.accent))?;
            }
            _ => {}
        }
        self.see = self.seen;
        Ok(())
    }

    fn guide(&mut self, g: &Guide, scene: &Scene) -> Result<()> {
        let view = View::Guide(g.step);
        let texts = &self.ink.texts;
        let line = |s: &Self, words: &str, y: f32| {
            s.text(words, &texts.hint, GREY, rect(16.0, y, WIDTH - 16.0, y + 20.0));
        };
        match g.step {
            Step::Welcome => {
                let icons = [
                    (sign::MUSIC, WIDTH / 2.0 - 46.0, 40.0, -14.0, WHITE),
                    (sign::SHELF, WIDTH / 2.0, 32.0, 0.0, self.tint()),
                    (sign::CLOCK, WIDTH / 2.0 + 46.0, 40.0, 14.0, WHITE),
                ];
                for (i, (sign, x, y, turned, c)) in icons.into_iter().enumerate() {
                    self.spring(i, x, y, turned);
                    self.rounded(GROOVE, rect(x - 17.0, y - 17.0, x + 17.0, y + 17.0), 11.0);
                    self.sign(sign, true, c, x, y);
                }
                self.heading("Welcome to your island", 66.0)?;
                self.arrive(4);
                line(self, "Make it yours in a few clicks. You can change it all later.", 101.0);
            }
            Step::Look => {
                self.heading("Where should it sit?", 14.0)?;
                self.arrive(2);
                line(self, "It changes right away, so look up.", 48.0);
                for (i, (look, words)) in
                    [(Look::Edge, "Grows from the edge"), (Look::Floating, "Floats")]
                        .into_iter()
                        .enumerate()
                {
                    let Some(a) = area(view, Button::Pick(i)) else { continue };
                    self.arrive(3 + i);
                    let on = g.look == look;
                    let r = self.back(Button::Pick(i), a, if on { GROOVE } else { TILE }, scene);
                    if on {
                        self.line_box(r, 14.0, 1.6, self.tint());
                    }
                    self.small_screen(look, a.middle().0, r.top + 10.0);
                    let words_at = rect(r.left, r.bottom - 28.0, r.right, r.bottom - 6.0);
                    self.text(words, &texts.label, WHITE, words_at);
                }
            }
            Step::Colours => {
                self.heading("How should songs look?", 14.0)?;
                self.arrive(2);
                line(self, "The cover’s colours, behind the song. This is a preview.", 48.0);
                self.arrive(3);
                let cells: Vec<_> = (0..3).filter_map(|i| area(view, Button::Pick(i))).collect();
                let names = ["Flowing", "Still", "Off"];
                self.choices(&cells, &names, g.colours, |i| scene.over(Button::Pick(i)));
                // what isn't on has nothing to set
                let on = (2.0 - g.colours).clamp(0.0, 1.0);
                let flows = (1.0 - g.colours).clamp(0.0, 1.0);
                let sliders = [
                    (Slider::Strength, "Strength", on),
                    (Slider::Speed, "Speed", flows),
                    (Slider::Waves, "Waves", on),
                ];
                for (i, (slider, words, on)) in sliders.into_iter().enumerate() {
                    let Some(t) = track(view, slider) else { continue };
                    self.arrive(4 + i);
                    self.see *= 0.35 + 0.65 * on;
                    let r = rect(26.0, t.y - 11.0, t.left - 8.0, t.y + 11.0);
                    self.text(words, &texts.artist, WHITE, r);
                    self.bar(view, slider, g.levels[i], self.tint(), scene);
                }
            }
            Step::Shows => {
                self.heading("What should it show?", 14.0)?;
                self.arrive(2);
                line(self, "Timers, volume and calls always get their place.", 48.0);
                let names = ["Songs", "New screenshots", "Copied colours", "Start with Windows"];
                for (i, words) in names.into_iter().enumerate() {
                    let Some(a) = area(view, Button::Switch(i)) else { continue };
                    self.arrive(3 + i);
                    let r = self.back(Button::Switch(i), a, TILE, scene);
                    let left = rect(r.left + 14.0, r.top, r.right - 50.0, r.bottom);
                    self.text(words, &texts.artist, WHITE, left);
                    self.switch(g.switches[i], a.right - 14.0, a.middle().1);
                }
            }
            Step::Apps => self.links(g, scene)?,
            Step::Done => {
                self.heading("That’s it", 14.0)?;
                let tips = [
                    (sign::POINTER, "Click it to open, swipe it for what else is going on"),
                    (sign::CONTROLS, "Scroll on it to change the volume"),
                    (sign::SHELF, "Drop files on it, then drag them out again"),
                    (sign::MENU, "Right-click it for timers, hiding and the settings"),
                ];
                for (i, (sign, words)) in tips.into_iter().enumerate() {
                    let y = 70.0 + 30.0 * i as f32;
                    self.spring(i + 2, 64.0, y, 0.0);
                    self.sign(sign, true, self.tint(), 64.0, y);
                    self.arrive(3 + i);
                    self.text(words, &texts.artist, WHITE, rect(92.0, y - 12.0, 424.0, y + 12.0));
                }
            }
        }
        self.settle();
        // the footer stays while the steps change above it
        let y = g.step.height() - 30.0;
        let mut x = WIDTH / 2.0 - (14.0 * Step::ALL.len() as f32 + 4.0) / 2.0;
        for i in 0..Step::ALL.len() {
            let near = 1.0 - (g.dot - i as f32).abs().min(1.0);
            let wide = 6.0 + 12.0 * near;
            let c = [mix([1.0; 3], self.ink.accent, near), [0.3 + 0.7 * near; 3]];
            let c = [c[0][0], c[0][1], c[0][2], c[1][0]];
            self.pill(c, rect(x, y - 3.0, x + wide, y + 3.0));
            x += wide + 8.0;
        }
        let back = if g.step == Step::Welcome { "Skip" } else { "Back" };
        let over = scene.over(Button::Back);
        let quiet = if over { TILE } else { thin(TILE, 0.0) };
        self.button(Button::Back, back, quiet, if over { WHITE } else { GREY }, view, scene);
        let go = match g.step {
            Step::Welcome => "Start",
            Step::Done => "Try it out",
            _ => "Continue",
        };
        self.button(Button::Go, go, self.tint(), DARK, view, scene);
        Ok(())
    }

    /// On top of everything, and blue whatever else the island's colours are.
    fn tour(&mut self, f: &TourFace) -> Result<()> {
        let r = f.ring;
        let ring = rect(r.left - 4.0, r.top - 4.0, r.right + 4.0, r.bottom + 4.0);
        self.line_box(ring, ((ring.bottom - ring.top) / 2.0).min(24.0), 2.0, BLUE);
        let place = self.place;
        let says = then(stretch(1.0, f.says.0, f.says.1), place);
        self.enter(says, f.seen);
        let (wide, high) = (tour::WIDE, tour::HIGH);
        for i in 1..=5 {
            let by = 2.0 * i as f32;
            let r = rect(-by, 3.0 - by, wide + by, high + 3.0 + by);
            self.rounded(thin(BLACKEST, 0.05), r, 16.0 + by);
        }
        self.rounded(BLUE, rect(0.0, 0.0, wide, high), 16.0);
        let texts = &self.ink.texts;
        let count = format!("{} / {}", f.count.0, f.count.1);
        self.text(&count, &texts.time_right, QUIET, rect(200.0, 12.0, wide - 14.0, 30.0));
        self.arrive(0);
        self.text(&f.title, &texts.group, WHITE, rect(14.0, 10.0, wide - 56.0, 32.0));
        self.arrive(1);
        self.text(&f.words, &texts.about, WHITE, rect(14.0, 35.0, wide - 14.0, 71.0));
        self.settle();
        let (skip, next) = (tour::SKIP, tour::NEXT);
        if !f.last {
            let c = if f.over == Some(Press::Skip) { WHITE } else { QUIET };
            let r = rect(skip.left + 6.0, skip.top, skip.right, skip.bottom);
            self.text("Stop the tour", &texts.said, c, r);
        }
        let over = f.over == Some(Press::Next);
        let back = if over { WHITE } else { thin(WHITE, 0.9) };
        self.pill(back, rect(next.left, next.top, next.right, next.bottom));
        let words = if f.last { "Done" } else { "Continue" };
        self.text(words, &texts.label, BLUE, rect(next.left, next.top, next.right, next.bottom));
        Ok(())
    }

    /// The apps to connect, as glass over the song's colours.
    fn links(&mut self, g: &Guide, scene: &Scene) -> Result<()> {
        let view = View::Guide(Step::Apps);
        self.heading("Connect your apps", 14.0)?;
        self.arrive(2);
        let words = "Music apps work by themselves. The others you choose here.";
        self.text(words, &self.ink.texts.hint, GREY, rect(16.0, 46.0, WIDTH - 16.0, 66.0));
        // music apps drift by, and fade at both ends
        let all = ["spotify", "applemusic", "youtubemusic", "tidal", "soundcloud", "vlc", "plex"];
        let all: Vec<_> = all.into_iter().filter_map(Mark::named).collect();
        let (apart, whole) = (46.0, 46.0 * all.len() as f32);
        // twice, so there's always one on its way in
        for i in 0..all.len() * 2 {
            let x = (apart * i as f32 - g.drift * 9.0).rem_euclid(whole * 2.0) - apart;
            let edge = ((x - 18.0).min(WIDTH - 18.0 - x) / 60.0).clamp(0.0, 1.0);
            if edge <= 0.0 {
                continue;
            }
            let come = ease(DECEL, (self.age - 0.25 - 0.0006 * x) / 0.7);
            let bob = 1.6 * (g.drift * 1.3 + i as f32 * 0.9).sin();
            let y = 91.0 + bob + 12.0 * (1.0 - come);
            self.settle();
            self.see = self.seen * edge * come;
            self.rounded(thin(TILE, 0.8), rect(x - 15.0, y - 15.0, x + 15.0, y + 15.0), 10.0);
            let m = all[i % all.len()];
            self.mark(m, thin(full(m.colour), 0.85), x, y, 15.0)?;
        }
        let browsers = ["chrome", "firefox"].map(Mark::named);
        for (i, link) in g.links.iter().enumerate() {
            let Some(a) = area(view, Button::Link(i)) else { continue };
            let (x, y) = (a.left + 29.0, a.middle().1);
            let agent = [Agent::Claude, Agent::Codex].get(i);
            let mark = agent.and_then(|a| Mark::named(a.mark()));
            // each in its own colour, as soon as it's connected
            let own = match i {
                2 => [0.36, 0.62, 1.0],
                3 => [0.42, 0.85, 0.55],
                _ => mark.map_or(self.ink.accent, |m| m.colour),
            };
            let come = ((self.age - 0.3 - 0.09 * i as f32) / 0.65).clamp(0.0, 1.0);
            let part = ease(SPRING, come);
            let sleeps = if link.can { 1.0 } else { 0.5 };
            self.see = self.seen * (come * 2.5).min(1.0) * sleeps;
            let (cx, cy) = a.middle();
            let how = around(cx, cy, 0.9 + 0.1 * part, 0.0, 22.0 * (1.0 - part));
            unsafe { self.t.SetTransform(&then(how, self.place)) };
            let stay = self.place;
            self.place = then(how, self.place);
            let r = self.back(Button::Link(i), a, [1.0, 1.0, 1.0, 0.075], scene);
            self.rounded(thin(full(own), 0.2 * link.on), r, 14.0);
            // light falls on its upper edge
            self.line_box(r, 14.0, 1.0, [1.0, 1.0, 1.0, 0.1 + 0.06 * link.on]);
            self.rounded(
                [1.0, 1.0, 1.0, 0.2],
                rect(r.left + 15.0, r.top + 0.2, r.right - 15.0, r.top + 1.0),
                0.4,
            );
            match (i, mark) {
                (_, Some(m)) => {
                    let turned = 1.0 + 0.12 * (link.on * std::f32::consts::PI).sin();
                    self.mark(m, full(m.colour), x, y, 23.0 * turned)?;
                }
                (2, _) if browsers.iter().all(Option::is_some) => {
                    for (m, (dx, dy)) in browsers.iter().flatten().zip([(-4.0, -4.0), (5.0, 5.0)]) {
                        self.mark(*m, full(m.colour), x + dx, y + dy, 15.0)?;
                    }
                }
                (2, _) => self.sign(sign::GLOBE, true, full(own), x, y),
                _ => self.sign(sign::TERMINAL, true, full(own), x, y),
            }
            let texts = &self.ink.texts;
            let (left, right) = (a.left + 54.0, a.right - 32.0);
            let r = rect(left, a.top + 8.0, right, a.top + 30.0);
            self.text(link.name, &texts.small_title, WHITE, r);
            let r = rect(left, a.top + 28.0, a.right - 8.0, a.bottom - 7.0);
            self.text(link.about, &texts.time, GREY, r);
            let (x, y) = (a.right - 18.0, a.top + 19.0);
            self.line_circle(x, y, 7.0, 1.4, thin(GROOVE, 1.0 + 0.5 * (1.0 - link.on)));
            if link.on > 0.0 {
                self.dot(thin(full(own), link.on), x, y, 7.6 * link.on);
                let c = thin(DARK, ((link.on - 0.4) / 0.6).max(0.0));
                self.line((x - 3.2, y + 0.2), (x - 0.9, y + 2.6), 1.7, c);
                self.line((x - 0.9, y + 2.6), (x + 3.4, y - 2.4), 1.7, c);
            }
            self.place = stay;
        }
        self.settle();
        Ok(())
    }

    /// Letter by letter, each turning upright as it lands.
    fn heading(&mut self, words: &str, top: f32) -> Result<()> {
        let (words, format) = (words, &self.ink.texts.heading);
        let starts = self.ink.texts.letters(words, format)?;
        let whole = starts.last().copied().unwrap_or(0.0);
        let left = (WIDTH - whole) / 2.0;
        for (i, letter) in words.chars().enumerate() {
            let part = ease(DECEL, (self.age - 0.05 - LETTERS * i as f32) / 0.6);
            if part <= 0.0 || letter == ' ' {
                continue;
            }
            let (x, end) = (left + starts[i], left + starts[i + 1]);
            self.see = self.seen * (part * 1.4).min(1.0);
            let how =
                around((x + end) / 2.0, top + 16.0, 1.0, 4.0 * (1.0 - part), 10.0 * (1.0 - part));
            unsafe { self.t.SetTransform(&then(how, self.place)) };
            let mut buffer = [0u16; 2];
            let r = rect(x, top, end + 20.0, top + 32.0);
            let (options, measure) = (D2D1_DRAW_TEXT_OPTIONS_NONE, DWRITE_MEASURING_MODE_NATURAL);
            let one = letter.encode_utf16(&mut buffer);
            unsafe { self.t.DrawText(one, format, &r, self.colour(WHITE), options, measure) };
        }
        self.settle();
        Ok(())
    }

    /// A shape with corners, softened by an outline of the same colour.
    fn shape(&self, corners: &[(f32, f32)], soft: f32, c: Paint) -> Result<()> {
        let at = |i: usize| Vector2 { x: corners[i].0, y: corners[i].1 };
        unsafe {
            let path = self.ink.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(at(0), D2D1_FIGURE_BEGIN_FILLED);
            (1..corners.len()).for_each(|i| sink.AddLine(at(i)));
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            sink.Close()?;
            // fill and outline overlap, so this one can't be see-through
            let brush = self.plain(c);
            self.t.FillGeometry(&path, brush, None);
            self.t.DrawGeometry(&path, brush, soft, &self.ink.round);
        }
        Ok(())
    }

    /// A circle that turns back to where it began.
    pub fn back_arrow(&self, x: f32, y: f32, c: Paint) {
        let (r, from) = (5.6, -0.9);
        // a missing curve is no reason to show nothing else
        let _ = self.arc(x, y, r, from, 4.2, 1.6, c);
        let (sin, cos) = f32::sin_cos(from);
        let (x, y) = (x + r * sin, y - r * cos);
        self.line((x, y), (x - 0.4, y - 4.2), 1.6, c);
        self.line((x, y), (x + 4.2, y + 0.3), 1.6, c);
    }

    /// Part of a circle, in radians clockwise from the top.
    #[allow(clippy::too_many_arguments)]
    fn arc(&self, x: f32, y: f32, r: f32, from: f32, to: f32, wide: f32, c: Paint) -> Result<()> {
        // curves of at most a quarter each, which can't be told from the real thing
        let parts = ((to - from) / std::f32::consts::FRAC_PI_2).ceil().max(1.0);
        let step = (to - from) / parts;
        let reach = r * 4.0 / 3.0 * (step / 4.0).tan();
        let at = |angle: f32, along: f32| Vector2 {
            x: x + r * angle.sin() + along * angle.cos(),
            y: y - r * angle.cos() + along * angle.sin(),
        };
        unsafe {
            let path = self.ink.factory.CreatePathGeometry()?;
            let sink = path.Open()?;
            sink.BeginFigure(at(from, 0.0), D2D1_FIGURE_BEGIN_HOLLOW);
            for i in 0..parts as i32 {
                let (a, b) = (from + step * i as f32, from + step * (i + 1) as f32);
                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: at(a, reach),
                    point2: at(b, -reach),
                    point3: at(b, 0.0),
                });
            }
            sink.EndFigure(D2D1_FIGURE_END_OPEN);
            sink.Close()?;
            self.t.DrawGeometry(&path, self.colour(c), wide, &self.ink.round);
        }
        Ok(())
    }

    fn icon(&self, b: Button, playing: bool, c: Paint, x: f32, y: f32, by: f32) -> Result<()> {
        // a triangle from its flat side to its tip, with softened corners
        let triangle = |flat: f32, tip: f32, half: f32| {
            let corner = |dx: f32, dy: f32| (x + dx * by, y + dy * by);
            let corners = [corner(flat, -half), corner(tip, 0.0), corner(flat, half)];
            self.shape(&corners, 2.2 * by, c)
        };
        match b {
            Button::Toggle if playing => {
                for dx in [-8.0, 2.0] {
                    let (l, t) = (x + dx * by, y - 10.0 * by);
                    self.rounded(c, rect(l, t, l + 6.0 * by, t + 20.0 * by), 1.6 * by);
                }
                Ok(())
            }
            Button::Toggle => triangle(-5.6, 8.4, 8.2),
            Button::Next => triangle(-8.6, -0.8, 5.4).and_then(|()| triangle(1.4, 9.2, 5.4)),
            _ => triangle(8.6, 0.8, 5.4).and_then(|()| triangle(-1.4, -9.2, 5.4)),
        }
    }

    fn cover(&mut self, p: &Playing, x: f32, y: f32, side: f32) -> Result<()> {
        let place = rect(x, y, x + side, y + side);
        // a large one isn't a bubble
        let radius = side.min(72.0) * 0.22 + (side - 72.0).max(0.0) * 0.04;
        let badge = p.badge.as_ref().filter(|b| b.seen > 0.0);
        // it grows out of the corner, and hangs over it a little
        let bite = badge.map(|b| {
            let size = match side {
                ..72.0 => 12.0 + (side - 28.0) * 12.0 / 44.0,
                _ => 24.0 + (side - 72.0) * 0.07,
            } * b.seen;
            let (half, gap) = (size / 2.0, (1.1 + side.min(110.0) / 60.0) * b.seen);
            let (cx, cy) = (place.right - half * 0.76, place.bottom - half * 0.76);
            let side = b.picture.width as usize;
            Bite { x: cx, y: cy, half, gap, round: is_round(side, &b.picture.pixels) }
        });
        let (cx, cy) = (x + side / 2.0, y + side / 2.0);
        let (shape, bite) = match p.shape {
            Shape::Rounded => (tile(&self.ink.factory, place, radius, bite)?, bite),
            // the corner is further in, and so is what sits on it
            Shape::Round | Shape::Record => {
                let bite = bite.map(|b| {
                    let out = (side / 2.0 - b.half * 0.3) * std::f32::consts::FRAC_1_SQRT_2;
                    Bite { x: cx + out, y: cy + out, ..b }
                });
                (disc(&self.ink.factory, (cx, cy), side / 2.0, bite)?, bite)
            }
        };
        // the largest side is the open one; anything on the way down uses it too
        let print = match side {
            73.0.. if self.ink.print.is_some() => &self.ink.print,
            _ => &self.ink.prints[(side > 36.0) as usize],
        };
        let print = print.as_ref().filter(|b| Some(b.cover) == p.what.cover.as_ref().map(|c| c.id));
        if print.is_none() || p.fresh * self.see < 1.0 {
            unsafe { self.t.FillGeometry(&shape, self.colour(GROOVE), None) };
            let u = side / 28.0;
            let at = |dx: f32, dy: f32| Vector2 { x: cx + dx * u, y: cy + dy * u };
            unsafe {
                let brush = self.colour(full(p.what.accent));
                let head =
                    D2D1_ELLIPSE { point: at(-1.6, 4.4), radiusX: 3.0 * u, radiusY: 2.5 * u };
                self.t.FillEllipse(&head, brush);
                self.t.DrawLine(at(0.7, 4.2), at(0.7, -6.2), brush, 1.5 * u, &self.ink.round);
                self.t.DrawLine(at(0.7, -6.2), at(4.6, -3.6), brush, 1.5 * u, &self.ink.round);
            }
        }
        if let Some(print) = print {
            let by = side / print.side as f32;
            let see = self.see * p.fresh;
            let to = match p.shape {
                Shape::Record => then(stretch(by, x, y), around(cx, cy, 1.0, p.turned, 0.0)),
                _ => stretch(by, x, y),
            };
            let brush = picture_brush(self.t, &print.bitmap, to, see)?;
            unsafe { self.t.FillGeometry(&shape, &brush, None) };
            if p.shape == Shape::Record {
                let half = side / 2.0;
                self.dot([0.0, 0.0, 0.0, 0.35 * p.fresh], cx, cy, half * 0.36);
                self.dot(thin(full(BLACK), p.fresh), cx, cy, half * 0.17);
            }
        }
        if let (Some(b), Some(at)) = (badge, bite)
            && let Some((_, bitmap)) =
                self.ink.pictures.iter().find(|(p, _)| Arc::ptr_eq(p, &b.picture))
        {
            let to =
                stretch(at.half * 2.0 / b.picture.width as f32, at.x - at.half, at.y - at.half);
            let brush = picture_brush(self.t, bitmap, to, self.see * b.seen)?;
            let r = rect(at.x - at.half, at.y - at.half, at.x + at.half, at.y + at.half);
            unsafe { self.t.FillRectangle(&r, &brush) };
        }
        Ok(())
    }
}

/// What the badge takes out of the cover's corner.
#[derive(Clone, Copy)]
struct Bite {
    x: f32,
    y: f32,
    half: f32,
    gap: f32,
    round: bool,
}

/// A round cover, without what the badge bites off.
fn disc(
    f: &ID2D1Factory,
    (x, y): (f32, f32),
    radius: f32,
    bite: Option<Bite>,
) -> Result<ID2D1PathGeometry> {
    let point = |x: f32, y: f32| Vector2 { x, y };
    // where both circles meet
    let ends = bite.and_then(|b| {
        // a square one needs more room for its corners
        let out = b.half * if b.round { 1.0 } else { 1.2 } + b.gap;
        let (dx, dy) = (b.x - x, b.y - y);
        let far = dx.hypot(dy);
        let along = (radius * radius - out * out + far * far) / (2.0 * far);
        let aside = (radius * radius - along * along).max(0.0).sqrt();
        let at = |side: f32| {
            point(x + (dx * along - dy * side) / far, y + (dy * along + dx * side) / far)
        };
        (aside > 0.0 && b.half > 0.0).then(|| (at(aside), at(-aside), out))
    });
    use std::f32::consts::TAU;
    unsafe {
        let path = f.CreatePathGeometry()?;
        let sink = path.Open()?;
        let angle = |p: Vector2, x: f32, y: f32| (p.y - y).atan2(p.x - x);
        match ends.zip(bite) {
            Some(((from, to, out), b)) => {
                sink.BeginFigure(from, D2D1_FIGURE_BEGIN_FILLED);
                let (start, end) = (angle(from, x, y), angle(to, x, y));
                arc(&sink, (x, y), radius, start, start + (end - start).rem_euclid(TAU));
                // back along the badge
                let (start, end) = (angle(to, b.x, b.y), angle(from, b.x, b.y));
                arc(&sink, (b.x, b.y), out, start, start - (start - end).rem_euclid(TAU));
            }
            None => {
                sink.BeginFigure(point(x + radius, y), D2D1_FIGURE_BEGIN_FILLED);
                arc(&sink, (x, y), radius, 0.0, TAU);
            }
        }
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(path)
    }
}

/// Around a middle, from one angle to another, clockwise from the right.
unsafe fn arc(sink: &ID2D1GeometrySink, (x, y): (f32, f32), r: f32, from: f32, to: f32) {
    let parts = ((to - from).abs().ceil() as usize).max(3);
    let turn = (to - from) / parts as f32;
    let reach = r * 4.0 / 3.0 * (turn / 4.0).tan();
    let at = |a: f32, out: f32| {
        let (sin, cos) = a.sin_cos();
        Vector2 { x: x + r * cos - out * sin, y: y + r * sin + out * cos }
    };
    for i in 0..parts {
        let (a, b) = (from + turn * i as f32, from + turn * (i + 1) as f32);
        let (point1, point2, point3) = (at(a, reach), at(b, -reach), at(b, 0.0));
        unsafe { sink.AddBezier(&D2D1_BEZIER_SEGMENT { point1, point2, point3 }) };
    }
}

/// A rounded square, without its lower right corner where something bites it.
fn tile(
    f: &ID2D1Factory,
    r: D2D_RECT_F,
    radius: f32,
    bite: Option<Bite>,
) -> Result<ID2D1PathGeometry> {
    use std::f32::consts::{FRAC_PI_2 as QUARTER, PI};
    unsafe {
        let path = f.CreatePathGeometry()?;
        let sink = path.Open()?;
        sink.BeginFigure(Vector2 { x: r.left, y: r.top + radius }, D2D1_FIGURE_BEGIN_FILLED);
        let line = |x: f32, y: f32| sink.AddLine(Vector2 { x, y });
        let arc = |x: f32, y: f32, r: f32, from: f32, to: f32| arc(&sink, (x, y), r, from, to);
        arc(r.left + radius, r.top + radius, radius, PI, PI + QUARTER);
        line(r.right - radius, r.top);
        arc(r.right - radius, r.top + radius, radius, -QUARTER, 0.0);
        match bite {
            None => {
                line(r.right, r.bottom - radius);
                arc(r.right - radius, r.bottom - radius, radius, 0.0, QUARTER);
            }
            Some(b) if b.round => {
                let out = b.half + b.gap;
                let (right, down) = ((r.right - b.x) / out, (r.bottom - b.y) / out);
                let from = -QUARTER + right.clamp(0.0, 1.0).asin();
                line(b.x + out * from.cos(), b.y + out * from.sin());
                arc(b.x, b.y, out, from, -PI - down.clamp(0.0, 1.0).asin());
            }
            Some(b) => {
                let (out, corner) = (b.half + b.gap, b.half * 0.44 + b.gap);
                line(r.right, b.y - out);
                line(b.x - out + corner, b.y - out);
                arc(b.x - out + corner, b.y - out + corner, corner, -QUARTER, -PI);
                line(b.x - out, r.bottom);
            }
        }
        line(r.left + radius, r.bottom);
        arc(r.left + radius, r.bottom - radius, radius, QUARTER, PI);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        sink.Close()?;
        Ok(path)
    }
}

/// From here on it's worth a look, in percent.
const BUSY: u8 = 90;

fn busy(part: Option<u8>) -> Paint {
    if part.is_some_and(|p| p >= BUSY) { AMBER } else { WHITE }
}

/// How much of the colour is behind what's marked.
const MARKED: f32 = 0.38;

/// How wide something typed can be.
const TYPED: f32 = WIDTH - 48.0 - 24.0;

impl Texts {
    fn new() -> Result<Self> {
        unsafe {
            let write: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            // Windows 11 has newer cuts of its fonts
            let mut fonts = None;
            write.GetSystemFontCollection(&mut fonts, false)?;
            let first = |names: [PCWSTR; 2]| -> Result<HSTRING> {
                let (mut at, mut there) = (0, BOOL(0));
                if let Some(f) = &fonts {
                    f.FindFamilyName(names[0], &mut at, &mut there)?;
                }
                Ok(names[!there.as_bool() as usize].to_hstring())
            };
            let family = first([w!("Segoe UI Variable Text"), w!("Segoe UI")])?;
            let signs = first([w!("Segoe Fluent Icons"), w!("Segoe MDL2 Assets")])?;
            let from = |family: &HSTRING, size: f32, weight, align| -> Result<IDWriteTextFormat> {
                let normal = (DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
                let f = write.CreateTextFormat(
                    family,
                    None,
                    weight,
                    normal.0,
                    normal.1,
                    size,
                    w!(""),
                )?;
                f.SetTextAlignment(align)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
                let dots = write.CreateEllipsisTrimmingSign(&f)?;
                let trim = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                };
                f.SetTrimming(&trim, &dots)?;
                Ok(f)
            };
            let make = |size: f32, weight, align| from(&family, size, weight, align);
            let long = make(14.0, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)?;
            long.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
            long.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
            // the same for letters of another font, or they'd need more room
            long.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, LINE, LINE * 0.8)?;
            let about = make(12.5, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_TEXT_ALIGNMENT_LEADING)?;
            let mono = first([w!("Cascadia Mono"), w!("Consolas")])?;
            let start = DWRITE_TEXT_ALIGNMENT_LEADING;
            let code = from(&mono, 13.0, DWRITE_FONT_WEIGHT_NORMAL, start)?;
            for (f, line) in [(&about, 16.0), (&code, 19.0)] {
                f.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
                f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)?;
                f.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line, line * 0.8)?;
            }
            let lines = |align| from(&mono, 11.5, DWRITE_FONT_WEIGHT_NORMAL, align);
            let small_code = lines(start)?;
            small_code.SetTrimming(&DWRITE_TRIMMING::default(), None)?;
            let (left, middle, right) = (
                DWRITE_TEXT_ALIGNMENT_LEADING,
                DWRITE_TEXT_ALIGNMENT_CENTER,
                DWRITE_TEXT_ALIGNMENT_TRAILING,
            );
            let normal = DWRITE_FONT_WEIGHT_NORMAL;
            Ok(Self {
                heading: make(23.0, DWRITE_FONT_WEIGHT_BOLD, left)?,
                long,
                about,
                code,
                small_code,
                mono: mono.clone(),
                code_number: lines(right)?,
                signs: from(&signs, 16.0, normal, middle)?,
                small_signs: from(&signs, 14.0, normal, middle)?,
                time_middle: make(12.0, normal, middle)?,
                verse: make(22.0, DWRITE_FONT_WEIGHT_BOLD, left)?,
                call: make(15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, left)?,
                title: make(17.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, left)?,
                small_title: make(14.0, DWRITE_FONT_WEIGHT_MEDIUM, left)?,
                artist: make(14.0, DWRITE_FONT_WEIGHT_NORMAL, left)?,
                time: make(12.0, DWRITE_FONT_WEIGHT_NORMAL, left)?,
                tiny: make(9.5, DWRITE_FONT_WEIGHT_NORMAL, left)?,
                time_right: make(12.0, DWRITE_FONT_WEIGHT_NORMAL, right)?,
                group: make(15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, left)?,
                said: make(13.0, DWRITE_FONT_WEIGHT_NORMAL, left)?,
                value: make(13.0, DWRITE_FONT_WEIGHT_MEDIUM, right)?,
                end: make(11.0, DWRITE_FONT_WEIGHT_NORMAL, left)?,
                end_right: make(11.0, DWRITE_FONT_WEIGHT_NORMAL, right)?,
                note: make(15.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, middle)?,
                hint: make(13.0, DWRITE_FONT_WEIGHT_NORMAL, middle)?,
                huge: make(44.0, DWRITE_FONT_WEIGHT_BOLD, left)?,
                big: make(32.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, left)?,
                label: make(14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, middle)?,
                number: make(14.0, DWRITE_FONT_WEIGHT_SEMI_BOLD, right)?,
                write,
            })
        }
    }

    fn layout(&self, words: &str, format: &IDWriteTextFormat) -> Result<IDWriteTextLayout> {
        let words: Vec<u16> = words.encode_utf16().collect();
        unsafe { self.write.CreateTextLayout(&words, format, 4000.0, 100.0) }
    }

    /// The words of a piece in a place this wide, with what's bold and what's code.
    fn block(&self, b: &Block, wide: f32) -> Result<IDWriteTextLayout> {
        let is_code = b.shape == post::Shape::Code;
        let l = self.layout(&b.text, if is_code { &self.code } else { &self.about })?;
        let all = DWRITE_TEXT_RANGE { startPosition: 0, length: u32::MAX };
        let (size, line, weight) = match b.shape {
            post::Shape::Title => (15.0, 20.0, DWRITE_FONT_WEIGHT_SEMI_BOLD),
            post::Shape::Head => (13.5, 18.0, DWRITE_FONT_WEIGHT_SEMI_BOLD),
            post::Shape::Code => (11.0, 15.0, DWRITE_FONT_WEIGHT_NORMAL),
            _ => (12.5, 17.0, DWRITE_FONT_WEIGHT_NORMAL),
        };
        let sides = b.shape.inset() + if is_code { 10.0 } else { 0.0 };
        unsafe {
            l.SetMaxWidth((wide - sides).max(20.0))?;
            l.SetFontSize(size, all)?;
            l.SetFontWeight(weight, all)?;
            l.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, line, line * 0.78)?;
            for (from, to) in &b.bold {
                let some = DWRITE_TEXT_RANGE { startPosition: *from, length: to - from };
                l.SetFontWeight(DWRITE_FONT_WEIGHT_SEMI_BOLD, some)?;
            }
            for (from, to) in &b.code {
                let some = DWRITE_TEXT_RANGE { startPosition: *from, length: to - from };
                l.SetFontFamilyName(&self.mono, some)?;
                l.SetFontSize(size - 1.5, some)?;
            }
        }
        Ok(l)
    }

    /// How wide the first letters are, also in the middle of one.
    fn until(&self, words: &str, letters: f32, format: &IDWriteTextFormat) -> Result<f32> {
        let whole = letters.max(0.0) as usize;
        let to = |n: usize| {
            let end = words.char_indices().nth(n).map_or(words.len(), |(i, _)| i);
            self.width(&words[..end], format)
        };
        let from = to(whole)?;
        Ok(from + (to(whole + 1)? - from) * letters.fract())
    }

    fn width(&self, words: &str, format: &IDWriteTextFormat) -> Result<f32> {
        let mut m = DWRITE_TEXT_METRICS::default();
        unsafe { self.layout(words, format)?.GetMetrics(&mut m)? };
        Ok(m.widthIncludingTrailingWhitespace)
    }

    /// Where each letter starts, and where the last one ends.
    fn letters(&self, words: &str, format: &IDWriteTextFormat) -> Result<Vec<f32>> {
        let mut list = vec![0.0];
        for (at, c) in words.char_indices() {
            list.push(self.width(&words[..at + c.len_utf8()], format)?);
        }
        Ok(list)
    }
}
