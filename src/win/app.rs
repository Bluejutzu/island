//! The main loop. While something moves it draws once per screen refresh; while
//! nothing does it sleeps, waking only to see where the pointer is.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant, SystemTime};

use island::chats::agents::Agent;
use island::chats::offer::{About, Offer};
use island::connect::allies::Ally;
use island::day::timer::Timer;
use island::day::timers::{self, Timers};
use island::day::weather::{Degrees, Near, Place, SITE, Sky, Sun, Tries, degrees};
use island::day::zones::City;
use island::desk::clip::Clip;
use island::desk::shelf::{self, Shelf};
use island::desk::typed::{Did, Typed};
use island::music::adlibs::Heard;
use island::music::lyrics::{EARLY, LASTWAVE, LRCLIB, Lyrics, Timings, Wanted};
use island::music::next::{CLIENT, Heart, Order, is_client, is_spotify};
use island::music::song::{Colour, Cover, Listening, PEACH, Repeat, Song, clock, lifted, shades};
use island::music::spectrum::Dance;
use island::music::stats::{Goal, Sheet};
use island::music::wraps::Span;
use island::pc::apps::{self, Apps, Who};
use island::pc::gadgets::{self as gadget, Gadget};
use island::pc::live::User;
use island::pc::load::LOOKS;
use island::pc::marks::{Logo, Mark};
use island::pc::power::Power;
use island::program::backup;
use island::program::call::Call;
use island::program::history::{self, Entry, History, Id, Kind};
use island::program::log;
use island::program::slips::Slips;
use island::program::talk::{Question, Reply, Said, clean};
use island::program::tasks::{self, State, TaskFace, Tasks};
use island::program::update::{Able, Newest, Status, Updates, Version};
use island::setup::keys::{Deed, Shortcut, Way, towards};
use island::setup::panel::{
    Act, Dial, Menu, Part, Pick, ROUNDS, Sample, Section, Sings, Toggle, Work, minutes, name_of,
    stepped, stepped_round,
};
use island::setup::profiles::{self, Profile, Steps, Uses, code, decode};
use island::setup::settings::Next as Upcoming;
use island::setup::settings::{
    self, Accent, Adlibs, After, Black, Card, Censor, Closes, Colours, Extra, From, Hears, Lip,
    Look, Middle, Motion, Names, OVER, Settings, Shape, Spot, Sung, Tabs, Thing, Times, Turns,
    Wheel, same_app,
};
use island::setup::tips::{self, Over, Tips};
use island::shape::brain::{
    Asking, Big, Brain, Main, Notice, REACH, Signals, View, art, distance, side,
};
use island::shape::brain::{IDLE, MORE, SKY};
use island::shape::ease::Glide;
use island::shape::flow::{Flow, mix};
use island::shape::large::{self, Verses};
use island::shape::motion::{Body, Fade};
use island::shape::places::{
    self, APPS, Button, Cards, GOING, Hit, Knows, LINKS, Layout, Monitor, PRESETS, Slider, Small,
    Step, Tab,
};
use island::shape::roam::Roam;
use island::shape::slime::{self, Hand, Slime, near_handle, on_handle};
use island::shape::stage::{self, Act as Going, PULL, Stage, Swipe};
use island::shape::title::{self, READ, REST, Ride, Slide, When};
use island::shape::tuck::{self, Tuck, pulled_down};
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HWND};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::Ole::OleInitialize;
use windows::Win32::System::Power::{
    ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
    MOD_SHIFT, MOD_WIN, RegisterHotKey, UnregisterHotKey, VIRTUAL_KEY, VK_CAPITAL, VK_DELETE,
    VK_DOWN, VK_ESCAPE, VK_LBUTTON, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RBUTTON, VK_RETURN, VK_RIGHT,
    VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, Result, w};

use super::chats::offers::{self, Offers};
use super::day::now;
use super::day::weather::{Lookout, Told, is_american};
use super::desk::carry::{self, Picture, Pictures};
use super::desk::pipette::{Pipette, Wants};
use super::desk::zips::{self, Zipper};
use super::draw::canvas::{Canvas, SPREAD};
use super::draw::ink::{
    AppFace, Asked, Badge, BusyFace, ChatFace, ClockFace, Controls, Emblem, File,
    Going as GoingFace, Guide, HomeFace, Icon, LargeFace, LinkFace, MOMENTS, NAME, NAMED, Note,
    Pinned, Playing, QuickFace, Scene, Second, ShelfFace, SkyFace, StatsFace, TALKS, TownFace,
    Turn, Voices, WeatherFace, WrapFace, timer_name,
};
use super::draw::panel::{self, Facts, MenuWindow, SettingsWindow, TipWindow, Wish};
use super::draw::screens::{self, Screen};
use super::draw::tray::Tray;
use super::draw::window::{Event, Windows, take_events};
use super::music::hear::{Hearing, Whom};
use super::music::lyrics::Lookup;
use super::music::media::{Ask, Media};
use super::music::next::{self, Coming, Scout};
use super::music::sound::{self, Sound, Volume};
use super::music::spotify;
use super::music::stats::{Finder, Found};
use super::pc::light::Light;
use super::pc::meter::Meter;
use super::pc::others::{self, Bmux};
use super::pc::over::{self, For, Picker};
use super::pc::watch::{Privacy, Screenshots};
use super::program::crash;
use super::program::package;
use super::program::passkey;
use super::program::pipe::{self, News, Whence};
use super::program::rounds;
use super::program::store::{self, Link, Store};
use super::program::update::{self, Updater};

mod agenda;
mod backups;
mod copied;
mod feeds;
mod hub;
mod inside;
mod links;
mod more;
mod outputs;
mod peek;
mod quick;
mod slips;
mod tiles;
mod toasts;
mod tour;
mod voice;

use hub::Hub;
use links::Links;
use more::More;
use peek::Peek;
use quick::Bar;

const LOOK_AROUND: Duration = Duration::from_millis(500);
const POINTER_CLOSE: Duration = Duration::from_millis(15);
const POINTER_AWAY: Duration = Duration::from_millis(100);
const PAUSE: Duration = Duration::from_secs(60 * 60);
/// The bars dance and the colours flow at this pace, which costs far less than
/// every refresh.
const DANCE: Duration = Duration::from_millis(33);
/// How often the progress bar moves on.
const PROGRESS: Duration = Duration::from_millis(100);

/// Long names glide smoother than that.
const NAMES: Duration = Duration::from_millis(25);
/// The same for words that light up.
const SINGS: Duration = Duration::from_millis(16);
/// How long what was changed in the settings stays open, in seconds.
const PREVIEW: f64 = 4.0;
/// How long it can be taken back with a click. Ctrl and Z do later as well.
const UNDOES: Duration = Duration::from_secs(7);

/// How long a new song shows when songs are hidden otherwise, in seconds.
const PEEK: f64 = 4.0;
/// How old the list of apps with a sound may be when someone scrolls.
const VOICES: Duration = Duration::from_secs(1);
/// The same while the bars know whom to listen to.
const VOICES_LAST: Duration = Duration::from_secs(8);
/// How long the volume shows, in seconds.
const LEVEL_SHOWS: f64 = 1.6;
/// How long a timer keeps ringing, in seconds. It stays on show after that.
const RINGS: f64 = island::music::sounds::LONG as f64;
/// The same when someone only wants to hear it.
const HEARS: f64 = 5.0;
/// How soon the wheel can go on to another song.
const SKIPS: Duration = Duration::from_millis(450);
/// What one notch of the wheel does to the volume and the brightness.
const NOTCH: f32 = 0.04;
/// How far a page scrolls with each of them.
const SCROLLS: f32 = 84.0;
/// By then everything on a page that arrives one by one has.
const ARRIVED: f32 = 1.2;
/// The same for a page of a look back, where artists run for their places.
const LOOKED: f32 = 4.2;
/// The pointer has to go this far, in units, before a file comes along.
const DRAG: f32 = 5.0;
/// This close to it the pointer keeps the island from hiding.
const NEAR: f32 = 24.0;
/// How long the dots of what's going on show after a swipe, in seconds.
const DOTS_SHOW: f64 = 1.4;
/// How long the page of a chat shows that opened by itself.
const SHOWS: f64 = 9.0;
/// A chat that says it waits for you within this many seconds means the same as before.
const TWICE: f64 = 3.0;
/// The view with it.
const CHAT: usize = 16;
const STATS: usize = 18;
const INSIDE: usize = 27;
const LARGE: usize = 21;
/// Where Windows is told who may know where the PC is.
const LOCATION: &str = "ms-settings:privacy-location";
const BANNERS: &str = "ms-settings:notifications";
const MAY_READ: &str = "ms-settings:privacy-notifications";
/// It's said only once in this time that it's going to rain.
const DRY: f64 = 3.0 * 3600.0;
/// The end of the guide's bar for the speed of the colours.
const FASTEST: f32 = 3.0;
/// Seconds after its start before it tells you of something.
const TELLS: f64 = 8.0;
/// Seconds after its start in which nobody asks for the settings.
const SETTLES: f64 = 20.0;
/// How hard keys throw it, from 0 to 1.
const HALF: f32 = 0.5;
const LONGEST_NAME: usize = 40;
/// Taking longer than this for one step shows.
const SLOW: Duration = Duration::from_millis(150);
/// More questions than this can't wait at once.
const QUESTIONS: usize = 8;
/// A question or a note that just came up takes no clicks for this long. They were
/// meant for what was there before.
const TOO_SOON: Duration = Duration::from_millis(600);
/// How often it's checked whether the buttons of a chat can be pressed, and when an answer
/// to that isn't waited for any more.
const OFFER_LOOKS: Duration = Duration::from_millis(1500);
const OFFER_LOST: Duration = Duration::from_secs(10);
/// How often it's checked what the chat that's looked at is called and works on.
const KNOWS: Duration = Duration::from_secs(5);
/// Seconds until the words of the big player go back to the line that's sung.
const BROWSES: Duration = Duration::from_secs(4);
/// The next song is asked for this many seconds before it shows.
const AHEAD: f32 = 6.0;
/// Where the colours stand when they don't flow.
const STILL: f32 = 20.0;
/// To show them before any song has played.
const SAMPLE: [Colour; 4] =
    [[1.0, 0.54, 0.36], [0.55, 0.25, 0.75], [0.95, 0.3, 0.5], [0.16, 0.45, 0.75]];

/// When there's something to draw again.
enum Next {
    Refresh,
    In(Duration),
    Whenever,
}

/// What a click on a note does.
#[derive(Clone, Debug)]
enum Tap {
    Nothing,
    Open(Tab),
    Link(String),
    Update,
    /// Connects it again, or shows why that didn't work.
    Mend(Ally, bool),
    Notes,
    Copied,
    /// The notifications nobody saw yet.
    Missed,
    /// Opens the page of this chat, or brings up where this task runs.
    Task(String),
    /// Opens an app by Windows' name for it.
    App(String),
    /// Shows a file where it is.
    Folder(PathBuf),
    /// The list with downloads, and hiding the browser that has this one.
    Loads,
    Behind(String),
    /// The look back at the week, or the month.
    Wrap(Span),
}

/// The weather somewhere, as far as it's known.
struct Air {
    place: Place,
    near: Near,
    /// Whether the air there was asked for as well.
    outside: bool,
    told: Option<Told>,
    /// When that was asked for, and whether the answer is still to come.
    tries: Tries,
    waits: bool,
}

/// A question, and who wants to know.
struct Waiting {
    question: Question,
    lines: usize,
    from: u64,
    reply: Sender<Reply>,
    /// Its line in the history.
    entry: Option<Id>,
    /// The chat it's about.
    chat: String,
}

/// What can be done about an island that had to start again.
pub const FELL: [&str; 3] = ["All right", "Show the log", "Report it"];
/// Who asks that. Nobody else has this number.
const ITSELF: u64 = u64::MAX;
/// The same for a link that wants something connected.
const LINKED: u64 = u64::MAX - 1;

/// Where a task runs.
struct Home {
    window: isize,
    /// What that program is called.
    name: String,
}

/// The button is down on the small island, which can be a click or a swipe.
struct Pull {
    /// Where the pointer was, and where it was when the content last turned.
    from: i32,
    start: i32,
    /// How far below the edge it was.
    top: f32,
    /// It moved too far for a click.
    far: bool,
    /// On the island to the right of it, 0, or to the left.
    beside: Option<usize>,
    /// On the microphone there.
    talks: bool,
}

#[derive(Clone)]
struct Saying {
    note: Note,
    tap: Tap,
    /// The file whose picture belongs to it.
    file: Option<PathBuf>,
    /// Whose icon it has.
    logo: Option<Logo>,
    /// Someone has to do something about it. What only informs waits until it's over.
    needed: bool,
}

/// A program that makes sound, as it was the last time.
struct Voice {
    path: String,
    name: String,
    volume: Volume,
}

/// What to do with its volume.
#[derive(Clone, Copy)]
enum Loud {
    To(f32),
    /// So many turns of the wheel.
    By(f32),
    /// Off, or on again.
    Mute,
}

/// What comes of a question that can't be shown.
fn unasked(q: &Question) -> &'static str {
    let elsewhere = q.answers.iter().any(|a| a == history::IN_TERMINAL);
    if elsewhere { history::IN_TERMINAL } else { history::NO_ANSWER }
}

/// Which settings aren't the same any more, for the log.
fn tell_changes(how: &str, old: &Settings, new: &Settings) {
    if old != new {
        crash::detail(|| {
            format!("{how}: {}", island::setup::settings::changes(old, new).join(", "))
        });
    }
}

/// Seconds since 1970.
fn unix() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// How many seconds 1970 is before the start of the island, by its own clock.
fn ahead(now: f64) -> f64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64()) - now
}

/// Whether a mouse button is down, or was a moment ago.
fn presses() -> bool {
    [VK_LBUTTON, VK_RBUTTON].iter().any(|b| unsafe { GetAsyncKeyState(b.0 as i32) } != 0)
}

/// Whether Caps Lock is on. That's the only key it asks about.
fn caps_lock() -> bool {
    unsafe { GetKeyState(VK_CAPITAL.0 as i32) & 1 != 0 }
}

/// The island has the keyboard.
struct Keys {
    /// Gets it back afterwards.
    before: HWND,
    /// What the arrows are at.
    at: Option<Hit>,
    /// Where the pointer was then. Moving it takes over.
    pointer: (i32, i32),
}

/// Someone is typing a timer.
struct Typing {
    text: Typed,
    wrong: bool,
    /// Gets the keyboard back afterwards.
    before: HWND,
}

struct Fades {
    views: [Fade; View::COUNT],
    /// The title and cover of a new song.
    fresh: Fade,
    /// The icon of the app that plays.
    badge: Fade,
    dancing: Fade,
    /// The colours behind it all, and new ones taking over.
    tint: Fade,
    hue: Fade,
    dots: [Fade; 3],
    /// One dot for each thing going on.
    acts: Fade,
}

impl Default for Fades {
    fn default() -> Self {
        let [fresh, badge, dancing, tint, hue, acts] = Default::default();
        let (views, dots) = ([Fade::default(); View::COUNT], Default::default());
        Self { views, fresh, badge, dancing, tint, hue, dots, acts }
    }
}

impl Fades {
    fn all(&mut self) -> impl Iterator<Item = &mut Fade> {
        let Self { views, fresh, badge, dancing, tint, hue, dots, acts } = self;
        views.iter_mut().chain([fresh, badge, dancing, tint, hue, acts]).chain(dots)
    }
}

struct Glides {
    tab: Glide,
    /// How far the tabs are out.
    strip: Glide,
    step: Glide,
    colours: Glide,
    switches: [Glide; 4],
    links: [Glide; LINKS],
    /// How far the small island's content was pulled aside.
    pulled: Glide,
    /// The next one comes in, from 0 to 1.
    turn: Glide,
    act: Glide,
    /// The handle to throw it by, and the pointer on that.
    handle: [Glide; 2],
    /// How much of a new version is here, and whether that shows.
    load: [Glide; 2],
    /// Where the song's colours are black: at the top, or at the bottom.
    black: Glide,
    /// How strong those colours are.
    strong: Glide,
    /// The first line of a chat's answer.
    line: Glide,
    /// How far down the page of a song is scrolled.
    page: Glide,
    /// The first line of code in sight.
    code: Glide,
    /// The first hour of the calendar, and the first line of someone's notes in it.
    hours: Glide,
    notes: Glide,
    /// How far down what was said about a pull request is, and how far that's folded.
    talk: Glide,
    fold: Glide,
    /// Where someone looks in the words of the big player, and whether they do.
    look: Glide,
    browse: Glide,
    /// How much wider the small island is for words.
    roomy: Glide,
    /// How much larger the pages are.
    big: Glide,
    /// Whether all islands together are in the middle.
    centred: Glide,
}

impl Looked {
    fn size(&self) -> places::Stats {
        let Some(Some(s)) = &self.sheet else { return places::Stats::default() };
        let mut lists = [0; 3];
        for (n, (_, l)) in lists.iter_mut().zip(&s.lists) {
            *n = l.len();
        }
        places::Stats {
            kind: s.kind,
            found: true,
            by: s.by.is_some(),
            // its place is kept until nobody knows
            streams: s.streams.is_some() || s.waits,
            facts: s.facts.len(),
            lists,
            words: self.words,
            sources: s.sources.len(),
            from: 0.0,
        }
    }

    fn is_whole(&self) -> bool {
        self.sheet.iter().flatten().any(|s| !s.waits)
    }
}

/// What Spotify said about liking the song with this title and artist.
struct Liking {
    title: String,
    artist: String,
    /// It can be liked at all, as far as anyone knows.
    can: bool,
    on: Option<bool>,
    asked: Instant,
}

/// Someone may have liked it in Spotify itself since then.
const LIKED_FOR: Duration = Duration::from_secs(10);

/// What `Timings` are in.
const TIMINGS: &str = "timings.locked";
const TIMERS: &str = "timers.locked";

/// Whether it's the open player, large or not.
fn is_player(view: View) -> bool {
    matches!(view, View::Open(places::Page::Player(_) | places::Page::Large(_)))
}

impl Glides {
    fn all(&mut self) -> impl Iterator<Item = &mut Glide> {
        let Self {
            tab,
            strip,
            step,
            colours,
            switches,
            links,
            pulled,
            turn,
            act,
            handle,
            load,
            black,
            strong,
            line,
            page,
            code,
            hours,
            notes,
            talk,
            fold,
            look,
            browse,
            roomy,
            big,
            centred,
        } = self;
        [
            tab, strip, step, colours, pulled, turn, act, black, strong, line, page, code, hours,
            notes, talk, fold, look, browse, roomy, big, centred,
        ]
        .into_iter()
        .chain(switches)
        .chain(links)
        .chain(handle)
        .chain(load)
    }
}

/// The page of a song, an album or an artist.
struct Looked {
    goal: Goal,
    /// `None` until something is known, and `Some(None)` when there's nothing.
    sheet: Option<Option<Arc<Sheet>>>,
    picture: Option<Arc<Picture>>,
    soft: Option<Arc<Picture>>,
    faded: Option<Arc<Picture>>,
    /// The colours of that picture.
    palette: Option<[Colour; 4]>,
    /// The small ones beside its lines, by where they're from.
    icons: Vec<(String, Arc<Picture>)>,
    /// How many lines its description takes.
    words: usize,
    /// How far down it's scrolled.
    from: f32,
}

/// How far the pointer is from the handle to throw it by.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Reach {
    #[default]
    Far,
    Near,
    On,
}

struct App {
    /// What scripts show.
    slips: Slips,
    /// Notes, downloads, calls, meetings and more of that kind.
    more: More,
    /// GitHub.
    hub: Hub,
    /// The file on the shelf someone looks at.
    peek: Peek,
    zipper: Zipper,
    /// Those that could play a song lately.
    apps: Vec<String>,
    /// The question on show, also while it fades out, and since when. A note has the same.
    asked: Option<Asked>,
    asked_at: Instant,
    awake: bool,
    /// On its way up into the edge, or already there.
    away: bool,
    bmux: Bmux,
    brain: Brain,
    body: Body,
    canvas: Canvas,
    commands: Receiver<News>,
    /// Caps Lock is on.
    caps: bool,
    /// Whose songs the media controls were told to look for.
    counted: Apps,
    drawn: Option<Scene>,
    dropping: bool,
    hearing: Hearing,
    steps: Dance,
    fades: Fades,
    /// How far along the colours are, in their own seconds.
    flowed: f32,
    gadgets: Vec<Gadget>,
    /// Those from before the island started are no news.
    knows_gadgets: bool,
    gadget_news: Receiver<Vec<Gadget>>,
    glides: Glides,
    handle: Reach,
    /// Where the introduction is, and where it was last.
    guide: Option<Step>,
    guide_step: Step,
    touring: Option<tour::Touring>,
    /// What the left button went down on, until it's released, and where the
    /// pointer was then.
    held: Option<Hit>,
    tiles: tiles::Tiles,
    held_at: (i32, i32),
    hover: Option<Hit>,
    /// Tasks that end when whoever started them is gone.
    held_tasks: Vec<(u64, String)>,
    /// The lines of the history that belong to tasks.
    task_lines: Vec<(String, Id)>,
    /// Who uses the microphone and the camera, with their line and since when.
    listeners: [Option<(User, Option<Id>, u64)>; 2],
    history: History,
    /// The same for the settings window, which looks at it often.
    past: Rc<Vec<(Id, Entry)>>,
    links: [Link; Agent::ALL.len()],
    /// It said about these that they're from an older version.
    told_links: [bool; Agent::ALL.len()],
    /// The icons of apps by name or file, once they're there.
    icons: HashMap<String, Option<Arc<Picture>>>,
    last_dance: Option<Instant>,
    last_frame: Option<Instant>,
    /// It quits as soon as it's out of sight.
    leaving: bool,
    /// The bar that showed last.
    level: Slider,
    light: Light,
    listening: Listening,
    /// What's in the middle when there's more than one thing going on.
    stage: Stage,
    swipe: Swipe,
    pull: Option<Pull>,
    /// It's held by its lower edge, or anywhere on the pill, and since when the
    /// hand was looked at.
    hand: Option<(Hand, Instant)>,
    slime: Slime,
    /// It was thrown away, and stays so until someone calls it.
    thrown: bool,
    /// The words of the song, once they were looked for.
    words: Option<(Wanted, Option<Lyrics>)>,
    /// The same the way they're wanted, and what that was.
    heard: Option<(Heard, (Adlibs, Adlibs, Adlibs, Censor))>,
    lookup: Lookup,
    /// How long a record has turned, and how fast it does from 0 to 1.
    spun: f32,
    spin: f32,
    /// Windows' own colour.
    windows_accent: Colour,
    /// The wheel went on to another song just now.
    skipped: Option<Instant>,
    /// Which way the last turn went, and until when the dots show.
    turned: f32,
    dots_until: f64,
    /// The pointer is on the island.
    over: bool,
    /// What's on the islands to the right and left, also while they go back in.
    beside: [Option<Second>; 2],
    /// The first thing in sight on the page with all of them.
    going_from: usize,
    /// The chat that's looked at more closely, how that looks, how many lines its
    /// answer has, and which is the first one in sight.
    chat: Option<String>,
    chat_face: Option<ChatFace>,
    chat_from: usize,
    /// The pages of songs, albums and artists, each opened from the one before.
    looked: Vec<Looked>,
    /// The weather of each place, which of them is looked at, and when it was
    /// last said that it's going to rain.
    airs: Vec<Air>,
    lookout: Lookout,
    picker: Picker,
    pipette: Pipette,
    offers: Offers,
    /// When it was last asked for the buttons in Claude's window, while that isn't answered.
    offers_at: (Instant, bool),
    known_at: Instant,
    meter: Meter,
    /// A page that's in the row although it's left out.
    also: Option<Tab>,
    /// What runs and what it's called, as of when, while the settings show it.
    running: (Vec<String>, Option<Instant>),
    called: HashMap<String, String>,
    place: usize,
    rained: Option<f64>,
    finder: Finder,
    /// Finds the song after this one, which came for the one with this title and
    /// artist, and how wide its title is.
    scout: Scout,
    coming: Option<(String, String, Coming, f32)>,
    order: Order,
    /// How often it was asked for since the song started, and with shuffle or not.
    sought: (u8, Option<bool>),
    /// Whether the song that plays is liked, and whether the player was open just now.
    liking: Option<Liking>,
    hearts: bool,
    /// The player is the big one, and all the words the way they're broken there.
    large: bool,
    /// The whole island is as large as that, whatever page is open.
    wide: bool,
    verses: Option<Arc<Verses>>,
    /// They're being looked for.
    asks_words: bool,
    /// Songs whose words come earlier or later than all others.
    timings: Timings,
    /// Lyrics that went with a shortcut, to bring them back.
    sings: Sings,
    /// Someone looks around in them, since then.
    browses: Option<Instant>,
    /// Where the pointer is on the island, in units.
    spot: (f32, f32),
    /// How wide each task is, and the window it runs in.
    widths: HashMap<String, f32>,
    homes: HashMap<String, Home>,
    /// Seconds the guide's music apps have been drifting by.
    drift: f32,
    /// How wide the title is, small and large, and the artist.
    lengths: [f32; 3],
    media: Media,
    /// The menu, and the file it's about.
    menu: Option<(MenuWindow, Option<PathBuf>)>,
    motion: bool,
    /// Something that shows until this moment.
    notice: Option<(Notice, f64)>,
    /// Which of the voices is the app that plays, when its volume is the one to change.
    own: Option<usize>,
    spotify: spotify::Slider,
    /// Until then a new song shows even if they're hidden.
    peeks_until: f64,
    /// The colours that are going, and the ones that are coming.
    palettes: [[Colour; 4]; 2],
    paused_until: Option<Instant>,
    tuck: Tuck,
    /// A film or a game has the screen.
    taken: bool,
    /// The pointer is on it, or almost.
    near: bool,
    /// Until then it says how to bring it back, and until then something that
    /// matters.
    hint_until: Option<f64>,
    calls_until: f64,
    /// The chat that last said it waits for you, and when.
    waited: (String, f64),
    pictures: Pictures,
    /// `None` until it's ready.
    thumbs: HashMap<PathBuf, Option<Arc<Picture>>>,
    pointer_close: bool,
    /// While something big is open: since when nobody uses it, and whether a mouse
    /// button was down.
    big_since: Option<(f64, bool)>,
    power: Option<Power>,
    privacy: Privacy,
    questions: VecDeque<Waiting>,
    quiet_at: Option<f64>,
    saying: Option<Saying>,
    /// The last one that has to wait for the one on show.
    said_next: Option<Saying>,
    /// Someone has to see it, and a bar took its place for a moment.
    cut_off: Option<Saying>,
    screen: Screen,
    /// All of them, for the settings window.
    screens: Vec<Screen>,
    screenshots: Option<Screenshots>,
    settings: Settings,
    settings_window: Option<SettingsWindow>,
    /// What the button below the pointer does.
    tips: Tips,
    tip: Option<TipWindow>,
    /// The settings without what a profile changes, as they're in the file, and
    /// which profile that is. Another has to be wanted for a moment first.
    base: Settings,
    profile: Option<usize>,
    wanted: (Option<usize>, u8),
    /// How the settings were before, and what was changed last, until when.
    undo: Steps,
    changed: Option<(String, Option<bool>, Instant)>,
    /// What the change that's about to be saved is called.
    named_change: Option<String>,
    shelf: Shelf,
    shown: bool,
    /// When this song came up.
    song_since: f64,
    /// Since when its name is on an island of its own, and whether there's no need
    /// for that any more.
    named: (Option<f64>, bool),
    /// Since when the pointer rests at the lower edge.
    at_edge: Option<Instant>,
    /// The open page lies over the settings, which are still being used.
    lies_over: bool,
    sound: Option<Sound>,
    started: Instant,
    starts: bool,
    store: Store,
    tasks: Tasks,
    /// The one in the middle, also while it fades out.
    task: Option<TaskFace>,
    timers: Timers,
    /// Someone is about to add one.
    adds: bool,
    /// Those that ended while the island was closed, until it said so.
    late: Vec<String>,
    /// The last one, while it fades out.
    old_timer: Option<Timer>,
    tray: Tray,
    typing: Option<Typing>,
    /// What some keys bring up to type into, and how it looked last.
    bar: Option<Bar>,
    old_bar: Option<QuickFace>,
    old_wrap: Option<WrapFace>,
    /// The calendar.
    days: agenda::Days,
    keys: Option<Keys>,
    /// The keys that Windows listens for, and which of them another app has.
    listens: [Option<Shortcut>; Deed::COUNT],
    keys_taken: [bool; Deed::COUNT],
    /// Nobody is choosing keys in the settings.
    hears_keys: bool,
    /// It goes along to the screen the pointer is on.
    roam: Roam,
    updater: Updater,
    /// Another one starts once this one is gone.
    starts_again: bool,
    /// It was just updated, and nobody has heard yet.
    updated: bool,
    /// Why the last one had to stop, until someone answered that.
    fell: Option<String>,
    view: View,
    view_since: Instant,
    /// The programs that make sound, in the order `sound` has them, and when they
    /// were asked.
    voices: Vec<Voice>,
    voices_at: Option<Instant>,
    volume: Option<Volume>,
    // last, so the tray icon goes before the window it belongs to
    windows: Windows,
}

/// What it's started with to put a backup back.
const RESTORED: &str = "--restored";

/// `word` is what it was started with.
pub fn run(word: &str) -> Result<()> {
    let fell = word == crash::FELL;
    let again = fell || word == crash::AGAIN || word == RESTORED;
    unsafe {
        // held until the program ends, so there's never a second one
        let mut only = CreateMutexW(None, false, w!("Local\\IslandIsRunning"))?;
        let mut there = GetLastError() == ERROR_ALREADY_EXISTS;
        // the one that had to stop may not be quite gone
        let since = Instant::now();
        // and Windows takes its time to write down why it closed one
        let patience = Duration::from_secs(if fell { 60 } else { 5 });
        while again && there && since.elapsed() < patience {
            let _ = CloseHandle(only);
            std::thread::sleep(Duration::from_millis(100));
            only = CreateMutexW(None, false, w!("Local\\IslandIsRunning"))?;
            there = GetLastError() == ERROR_ALREADY_EXISTS;
        }
        if there {
            // someone looks for it, and its settings are easier to see
            let looks = word.is_empty().then_some(Said::Settings { again: true });
            if let Some(said) = looks.or(Ally::linked(word).map(Said::Connect)) {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = Call::new().and_then(|mut c| c.say(&said, &Default::default()));
            }
            return Ok(());
        }
        let _ = OleInitialize(None);
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let left = crash::come_back();
    if fell || left.as_ref().is_some_and(|l| l.starts_with("0x")) {
        crash::fell(left.as_deref());
    }
    let mut app = App::new(word == "--updated")?;
    app.fell = left.or((again && word != RESTORED).then(|| "0x0".into()));
    app.more.links.wanted = Ally::linked(word).map(|a| (a, Instant::now()));
    let ran = app.run();
    crash::detail(|| "leaves".into());
    rounds::begin();
    rounds::does("puts everything away");
    let starts_again = app.starts_again;
    drop(app);
    rounds::rest();
    crash::detail(|| "is done".into());
    if starts_again && let Ok(me) = std::env::current_exe() {
        let _ = std::process::Command::new(me).arg(RESTORED).spawn();
    }
    ran
}

/// `now` is the one it's on.
fn find_screen(settings: &Settings, now: Option<&Screen>) -> Option<Screen> {
    let mut screen = match now {
        Some(now) if settings.follows => screens::pick(Some(&now.name)),
        None if settings.follows => {
            screens::pointer().and_then(|(x, y)| screens::at(x, y)).or_else(|| screens::pick(None))
        }
        _ => screens::pick(settings.screen.as_deref()),
    }?;
    screen.scale *= settings.size;
    if settings.texts {
        screen.scale *= screens::text_scale();
    }
    (screen.place, screen.edge) = (settings.place, settings.edge);
    Some(screen)
}

/// What there is before it comes out of the edge.
fn in_edge(settings: &Settings, brain: &Brain) -> Body {
    let (look, edge, view, small) = (settings.look, settings.edge, View::Rest, brain.small);
    let pose = edge.away(look, edge.rests(view, brain.pose(look, view)));
    Body::new(pose, art(view, pose, small), [side(pose, view, None, small, false, edge); 2])
}

fn wants_motion(settings: &Settings) -> bool {
    match settings.motion {
        _ if settings.performance => false,
        Motion::Windows => screens::wants_motion(),
        Motion::Full => true,
        Motion::Less => false,
    }
}

/// Waits for it. Without a compositor that may not wait at all.
fn next_refresh(since: Instant) {
    rounds::does("waits for the screen");
    let _ = unsafe { DwmFlush() };
    if since.elapsed() < Duration::from_millis(2) {
        std::thread::sleep(Duration::from_millis(6));
    }
}

/// A step too small to see, so that not every look is a new picture.
fn step(v: f32, of: f32) -> f32 {
    (v * of).round() / of
}

fn looks_back(view: View) -> bool {
    matches!(view, View::Open(places::Page::Wrap(_)))
}

/// Whether the view's things arrive one by one.
fn arrives(view: View) -> bool {
    let tab = view.tab();
    let page = View::Open(places::Page::Stats(places::Stats::default()));
    matches!(view, View::Guide(_))
        || view.slot() == page.slot()
        || looks_back(view)
        || tab.is_some_and(|t| t != Tab::Music)
}

fn units_of(colours: Colours) -> f32 {
    match colours {
        Colours::Flow => 0.0,
        Colours::Still => 1.0,
        Colours::Off => 2.0,
    }
}

impl App {
    fn new(updated: bool) -> Result<Self> {
        let mut store = Store::new();
        let base = store.read_if_changed().unwrap_or_default();
        let timings = Timings::parse(&store.read(TIMINGS));
        let profile = match base.uses {
            Uses::One(i) => Some(i),
            _ => None,
        };
        let settings = base.with(profile);
        let mut history = store.read_history();
        if let Ok(days) = base.kept.word().parse()
            && history.keep(days, unix())
        {
            store.write_history(&history);
        }
        let screen = find_screen(&settings, None).ok_or_else(Error::from_thread)?;
        let windows = Windows::new()?;
        let window = windows.island;
        let brain = Brain::default();
        let started = Instant::now();
        // a PC without sound still gets its island
        let sound = Sound::new(window).ok();
        // without this only the shelf is missing
        let _ = carry::welcome(window);
        let resting = Glide::resting;
        let now = started.elapsed().as_secs_f64();
        let (timers, late) = Timers::parse(&store.read(TIMERS), now, ahead(now));
        let tasks = Tasks::staying(settings.stays as f64 * 60.0);
        if update::is_installed() {
            let _ = store::start_from_here();
        }
        Ok(Self {
            slips: Slips::default(),
            more: More::new(window, &store),
            hub: Hub::new(window, &store),
            peek: Peek::default(),
            zipper: Zipper::start(store.shelved()),
            apps: Vec::new(),
            asked: None,
            asked_at: started,
            away: false,
            awake: false,
            bmux: Bmux::find(),
            body: in_edge(&settings, &brain),
            brain,
            canvas: Canvas::new(screen.clone())?,
            caps: caps_lock(),
            commands: pipe::start(window),
            counted: settings.apps.clone(),
            drawn: None,
            dropping: false,
            hearing: Hearing::new(),
            steps: Dance::default(),
            fades: Fades::default(),
            flowed: STILL,
            gadgets: Vec::new(),
            knows_gadgets: false,
            gadget_news: super::pc::gadgets::start(window),
            glides: Glides {
                handle: [resting(0.0); 2],
                load: [resting(0.0); 2],
                strong: resting(settings.strength),
                black: resting((settings.black == Black::Bottom) as u8 as f32),
                tab: resting(0.0),
                strip: resting(0.0),
                step: resting(0.0),
                colours: resting(0.0),
                switches: [resting(0.0); 4],
                links: [resting(0.0); LINKS],
                pulled: resting(0.0),
                turn: resting(1.0),
                act: resting(0.0),
                page: Glide::resting(0.0),
                code: Glide::resting(0.0),
                hours: Glide::resting(0.0),
                notes: Glide::resting(0.0),
                talk: Glide::resting(0.0),
                fold: Glide::resting(0.0),
                look: Glide::resting(0.0),
                browse: Glide::resting(0.0),
                roomy: Glide::resting(0.0),
                big: Glide::resting(0.0),
                line: resting(0.0),
                centred: resting(settings.centred as u8 as f32),
            },
            guide: (!settings.guided).then_some(Step::Welcome),
            guide_step: Step::Welcome,
            touring: None,
            held: None,
            tiles: tiles::Tiles::default(),
            held_at: (0, 0),
            held_tasks: Vec::new(),
            task_lines: Vec::new(),
            listeners: [None, None],
            // there from the start, and not only once something new happens
            past: Rc::new(history.listed()),
            links: Agent::ALL.map(store::link),
            told_links: [false; Agent::ALL.len()],
            history,
            hover: None,
            icons: HashMap::new(),
            last_dance: None,
            last_frame: None,
            leaving: false,
            level: Slider::Volume,
            light: Light::start(window, &screen),
            listening: Listening::new(settings.paused.for_long()),
            stage: Stage::default(),
            swipe: Swipe::default(),
            pull: None,
            hand: None,
            slime: Slime::default(),
            thrown: false,
            words: None,
            heard: None,
            lookup: Lookup::new(window),
            windows_accent: store::accent().map_or(PEACH, lifted),
            skipped: None,
            spun: 0.0,
            spin: 0.0,
            turned: 1.0,
            dots_until: 0.0,
            over: false,
            beside: [None, None],
            going_from: 0,
            chat: None,
            chat_face: None,
            chat_from: 0,
            looked: Vec::new(),
            airs: Vec::new(),
            lookout: Lookout::new(window),
            picker: Picker::new(window),
            pipette: Pipette::new(window),
            offers: Offers::new(window),
            offers_at: (started, false),
            known_at: started,
            meter: Meter::new(),
            also: None,
            running: (Vec::new(), None),
            called: HashMap::new(),
            place: 0,
            rained: None,
            finder: Finder::new(window),
            scout: Scout::new(window, store.path.with_file_name("spotify.key")),
            coming: None,
            order: Order::default(),
            sought: (0, None),
            liking: None,
            hearts: false,
            large: false,
            wide: false,
            verses: None,
            asks_words: false,
            timings,
            sings: Sings::default(),
            browses: None,
            spot: (0.0, 0.0),
            widths: HashMap::new(),
            homes: HashMap::new(),
            drift: 0.0,
            lengths: [0.0; 3],
            media: Media::start(window, started, settings.apps.clone()),
            menu: None,
            handle: Reach::Far,
            motion: wants_motion(&settings),
            notice: None,
            own: None,
            spotify: spotify::Slider::new(window),
            peeks_until: 0.0,
            palettes: [SAMPLE; 2],
            paused_until: None,
            tuck: Tuck::default(),
            taken: false,
            near: false,
            hint_until: None,
            calls_until: 0.0,
            waited: (String::new(), 0.0),
            pictures: Pictures::start(window),
            thumbs: HashMap::new(),
            pointer_close: false,
            big_since: None,
            power: screens::power(),
            privacy: Privacy::new(),
            questions: VecDeque::new(),
            quiet_at: None,
            saying: None,
            said_next: None,
            cut_off: None,
            screen,
            screens: Vec::new(),
            screenshots: settings.screenshots.then(Screenshots::new).flatten(),
            settings,
            settings_window: None,
            tips: Tips::default(),
            tip: None,
            base,
            profile,
            wanted: (profile, 0),
            undo: Steps::default(),
            changed: None,
            named_change: None,
            shelf: store.read_shelf(),
            shown: false,
            song_since: 0.0,
            named: (None, true),
            at_edge: None,
            lies_over: false,
            voices: Vec::new(),
            voices_at: None,
            volume: sound.as_ref().and_then(Sound::volume),
            sound,
            started,
            starts: store::starts_with_windows(),
            days: agenda::Days::new(window, &store),
            store,
            tasks,
            task: None,
            timers,
            adds: false,
            late,
            old_timer: None,
            tray: Tray::new(window)?,
            typing: None,
            bar: None,
            old_bar: None,
            old_wrap: None,
            keys: None,
            listens: [None; Deed::COUNT],
            keys_taken: [false; Deed::COUNT],
            hears_keys: true,
            roam: Roam::default(),
            updater: Updater::new(window),
            starts_again: false,
            updated,
            fell: None,
            view: View::Rest,
            view_since: started,
            windows,
        })
    }

    fn run(&mut self) -> Result<()> {
        self.listen();
        self.follow_more();
        self.see_motion();
        let mut look_around = Instant::now();
        loop {
            rounds::begin();
            rounds::does("takes messages");
            let since = Instant::now();
            let mut m = MSG::default();
            while unsafe { PeekMessageW(&mut m, None, 0, 0, PM_REMOVE) }.as_bool() {
                if m.message == WM_QUIT {
                    return Ok(());
                }
                rounds::does(format_args!("handles message {:#06x}", m.message));
                unsafe {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                rounds::does("takes messages");
            }
            for event in take_events() {
                rounds::does(format_args!("handles {}", log::bare(&format!("{event:?}"))));
                if !self.handle(event)? {
                    return Ok(());
                }
            }
            rounds::does("handles the menu and the settings");
            if !self.panel_events()? {
                return Ok(());
            }
            let now = Instant::now();
            if now >= look_around {
                self.look_around()?;
                look_around = now + LOOK_AROUND;
            }
            rounds::does("looks at the timer and the keys");
            self.check_timer();
            self.see_keys();
            self.see_shown()?;
            self.see_caps();
            rounds::does("moves the menu and the settings");
            let panels = self.panels()?;
            let tip = self.say_tip()?;
            rounds::does("moves the island");
            let next = if self.shown { self.frame()? } else { Next::Whenever };
            if since.elapsed() > SLOW {
                let (ms, view) = (since.elapsed().as_millis(), format!("{:?}", self.view));
                crash::detail(|| format!("slow: {ms} ms at once, at {}", log::bare(&view)));
            }
            if self.leaving && !self.shown {
                return Ok(());
            }
            if matches!(next, Next::Refresh) {
                continue;
            }
            self.last_frame = None;
            if matches!(panels, Next::Refresh) || matches!(tip, Next::Refresh) {
                next_refresh(now);
                continue;
            }
            let pointer = if self.pointer_close { POINTER_CLOSE } else { POINTER_AWAY };
            let mut rest = look_around.saturating_duration_since(Instant::now());
            if self.shown {
                rest = rest.min(pointer);
            } else if self.settings.hides || self.thrown {
                rest = rest.min(if self.tuck.is_close() { POINTER_CLOSE } else { POINTER_AWAY });
            }
            for next in [next, panels, tip] {
                if let Next::In(time) = next {
                    rest = rest.min(time);
                }
            }
            if let Some(left) = self.timers.left(self.now()) {
                rest = rest.min(Duration::from_secs_f64(left));
            }
            rounds::rest();
            unsafe {
                let ms = rest.as_millis() as u32 + 1;
                MsgWaitForMultipleObjectsEx(None, ms, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn signals(&self) -> Signals {
        let now = self.now();
        Signals {
            player: self.listening.song(now).map(|s| self.layout(s)),
            large: self.large || self.wide,
            main: self.main().map(|a| match a {
                Going::Song => Main::Song,
                Going::Timer(_) => Main::Timer,
                Going::Task(id) => {
                    let wide = self.widths.get(&id).copied().unwrap_or(180.0);
                    match self.has_button(&id) {
                        Some(joins) => {
                            let more = if joins { places::JOIN } else { places::MUTE }
                                + if id == voice::VOICE { places::SPOKEN } else { 0.0 };
                            Main::Call(wide + more, joins)
                        }
                        None => Main::Task(wide),
                    }
                }
            }),
            going: match self.brain.page_open() {
                Some(Tab::Going) => self.all().len().min(GOING),
                _ => 0,
            },
            closed: !self.tasks.closed().is_empty(),
            misses: self.misses(),
            missed: self.missed_board(),
            chat: self.chat_face.as_ref().map(|c| c.size),
            stats: self.looks(),
            timer: self.timer().map(Timer::is_stopwatch),
            timers: self.timers.len().saturating_sub(1),
            adds: self.adds,
            rang: self.timers.rang().is_some(),
            notice: self.notice.filter(|(_, until)| now < *until).map(|(n, _)| n),
            guide: self.guide,
            asks: self.asks(),
            quick: self.bar.as_ref().map(|b| b.size),
            shelf: self.shelf.in_sight().len(),
            board: self.board(),
            panes: self.panes(),
            peek: self.peek_size(),
            week: self.week_board(),
            wrap: self.wrap_size(),
            agenda: self.agenda_size(),
            monitor: self.monitor(),
            event: self.event_size(),
            dropping: self.dropping,
            presets: self.settings.timers.len().min(PRESETS),
            light: self.light.percent().is_some(),
            volume: self.volume.is_some(),
            outputs: self.outputs().len(),
            apps: if self.settings.mixer { self.voices.len().min(APPS) } else { 0 },
            microphone: self.sound.as_ref().is_some_and(|s| s.microphone_muted().is_some()),
            gadgets: !self.gadgets.is_empty(),
            idle: match (self.ticks(), self.sky().is_some()) {
                (true, true) => Some(IDLE + MORE),
                (true, false) => Some(IDLE),
                (false, true) => Some(SKY),
                (false, false) => None,
            },
            weather: self.weather(self.place),
            hub: self.hub_size(),
            inside: self.inside(),
            cards: self.cards(),
            slip: self.slip_size(),
            home: self.settings.home,
        }
    }

    /// The time is on the small island, and not beside it already.
    fn ticks(&self) -> bool {
        self.settings.clock && !self.pins(Lip::Time)
    }

    fn cards(&self) -> Cards {
        self.cards_of(&self.settings.cards)
    }

    fn cards_of(&self, all: &[settings::Tile]) -> Cards {
        let set = &self.settings;
        let lacks = |c: Card| match c {
            Card::Weather => !set.weather,
            Card::Meeting => !self.has_calendars(),
            Card::Notes => !set.notebook,
            Card::Week => !set.listening,
            _ => false,
        };
        Cards::new(all, lacks, self.listening.song(self.now()).is_some())
    }

    fn home_face(&self) -> HomeFace {
        let cards = self.cards();
        let shows = |c: Card| cards.all().any(|(_, o)| o == c);
        let acts = if shows(Card::Going) { self.all() } else { Vec::new() };
        let first = acts.first().and_then(|a| self.going(a));
        let (title, about) = first.map_or_else(Default::default, |g| (g.title, g.about));
        let own = self.power.map(|p| ("This PC".to_owned(), p.percent));
        let others = self.gadgets.iter().map(|g| (g.name.clone(), g.percent));
        HomeFace {
            cards,
            at: self.tiles.places(cards),
            lifted: self.tiles.lifted(cards),
            weather: shows(Card::Weather).then(|| self.weather_face(0)),
            more: self.home_more(),
            timer: self.timer().filter(|_| shows(Card::Timer)).map(|t| t.face(self.now())),
            going: (acts.len(), title, about),
            files: (
                self.shelf.len(),
                self.shelf.in_sight().first().map(|p| shelf::name(p)).unwrap_or_default(),
            ),
            batteries: if shows(Card::Batteries) {
                own.into_iter().chain(others).collect()
            } else {
                Vec::new()
            },
            clocks: if shows(Card::Clocks) { self.clocks() } else { Vec::new() },
            load: self.meter.now,
            yours: if shows(Card::Yours) { self.slips.short(3) } else { Vec::new() },
            title: self.slips.all().next().map(|s| s.title.clone()).unwrap_or_default(),
        }
    }

    /// What time it is in the towns someone chose.
    fn clocks(&self) -> Vec<TownFace> {
        let face = |c: &City| {
            let there = now::there(&c.zone);
            let day = match there.as_ref().map(now::days_ahead) {
                None | Some(0) => "",
                Some(1..) => "Tomorrow",
                Some(_) => "Yesterday",
            };
            TownFace {
                name: c.name.clone(),
                time: there.as_ref().map_or("?".into(), now::clock),
                day,
                light: there.is_some_and(|t| (6..19).contains(&t.wHour)),
            }
        };
        self.settings.clocks.iter().map(face).collect()
    }

    /// Everything that's going on and could be in the middle.
    fn acts(&self) -> Vec<Going> {
        let now = self.now();
        let shown = self.settings.show_song || now < self.peeks_until;
        let song = (shown && self.listening.active(now)).then_some(Going::Song);
        let timers = self.timers.order().into_iter().map(Going::Timer);
        let tasks = self.tasks.all().iter().map(|t| Going::Task(t.id.clone()));
        song.into_iter().chain(timers).chain(tasks).collect()
    }

    /// The same for their page, where songs always have their line.
    fn all(&self) -> Vec<Going> {
        let mut all = self.acts();
        if !all.contains(&Going::Song) && self.listening.song(self.now()).is_some() {
            all.insert(0, Going::Song);
        }
        all
    }

    fn main(&self) -> Option<Going> {
        let mut acts = self.acts();
        // a new song may have a look even if they're hidden
        let peeks = !self.settings.show_song && acts.first() == Some(&Going::Song);
        let i = if peeks { 0 } else { self.stage.main(&acts)? };
        Some(acts.swap_remove(i))
    }

    fn second(&self) -> Option<Going> {
        let mut acts = self.acts();
        let main = self.main().filter(|_| self.settings.second)?;
        let needs = |a: &Going| match a {
            Going::Task(id) => self.tasks.get(id).is_some_and(|t| t.state == State::Waiting),
            _ => false,
        };
        // whoever waits goes first, and then a call
        let needs = |a: &Going| {
            needs(a) || Self::is_call(a) && !acts.iter().any(|o| *o != main && needs(o))
        };
        let i = self.stage.second(&acts, needs)?;
        Some(acts.swap_remove(i)).filter(|a| *a != main)
    }

    fn second_of(&self, a: &Going) -> Option<Second> {
        let now = self.now();
        Some(match a {
            Going::Song => Second::Song,
            Going::Timer(id) => Second::Timer(self.timers.get(*id)?.face(now)),
            Going::Task(id) => {
                let face = self.tasks.get(id)?.face(now);
                let by = self.emblem(face.logo.as_ref());
                match self.call_beside(id, &face, by.clone()) {
                    Some(call) => Second::Call(call),
                    None => Second::Task(face, by),
                }
            }
        })
    }

    fn going(&self, a: &Going) -> Option<GoingFace> {
        let what = self.second_of(a)?;
        let (title, about, text) = match &what {
            Second::Song => {
                let s = self.listening.last()?;
                (s.title.clone(), s.artist.clone(), String::new())
            }
            Second::Timer(f) => {
                let about = match f {
                    _ if f.held => "Paused",
                    _ if f.stopwatch => "Stopwatch",
                    _ => "Timer",
                };
                (timer_name(f).to_owned(), about.to_owned(), f.text.clone())
            }
            Second::Call(c) => {
                let off = c.muted == Some(true);
                let about = if off { "In a call, microphone off" } else { "In a call" };
                (c.task.title.clone(), about.to_owned(), c.task.text.clone())
            }
            Second::Task(f, _) => {
                let task = match a {
                    Going::Task(id) => self.tasks.get(id),
                    _ => None,
                };
                let title = task.map_or(f.title.as_str(), |t| t.name(self.settings.said));
                (title.into(), f.about.clone(), f.text.clone())
            }
            // these are never on the list
            Second::Name(..) | Second::Restart | Second::Always(_) | Second::Next(..) => {
                return None;
            }
        };
        Some(GoingFace { what, title, about, text })
    }

    /// On to the next thing going on, or back.
    fn turn(&mut self, by: isize) -> bool {
        if !matches!(self.view(), View::Song | View::Timer | View::Task(_) | View::Call(..)) {
            return false;
        }
        let acts = self.acts();
        if !self.stage.turn(&acts, by) {
            return false;
        }
        // whoever looks at another one is done with the new song
        self.peeks_until = 0.0;
        self.turned = by.signum() as f32;
        self.glides.turn = Glide::resting(0.0);
        self.glides.turn.aim(1.0);
        self.glides.pulled = Glide::resting(0.0);
        self.dots_until = self.now() + DOTS_SHOW;
        let view = self.view();
        if view.slot() == self.view.slot() {
            // another one of the same kind
            self.fades.views[view.slot()].again();
        }
        true
    }

    /// Two fingers on a touchpad, or the wheel with Shift.
    fn swiped(&mut self, by: i32) {
        let Some(by) = self.swipe.push(by as f32, self.now()).filter(|_| self.settings.swipe)
        else {
            return;
        };
        match self.view().tab() {
            Some(Tab::Music) if self.turn_wrap(by > 0) => {}
            Some(tab) => {
                if let Some(next) = tab.beside(by) {
                    self.open(next);
                }
            }
            None => _ = self.turn(by),
        }
    }

    /// What's done with a click on one of the things going on.
    fn go_to(&mut self, a: Going) {
        match &a {
            Going::Song => self.open(Tab::Music),
            Going::Timer(id) => self.show_timer(*id),
            Going::Task(id) if self.tasks.get(id).is_some_and(|t| t.chat) => {
                self.open(Tab::Going);
                self.look_at(Some(id.clone()));
            }
            Going::Task(id) if self.go_to_own(id, true) => {}
            Going::Task(id) => {
                if !self.bring_window(id) {
                    self.open(Tab::Going);
                }
            }
        }
        self.stage.pick(a);
    }

    /// Brings what a task runs in to the front, if that's known.
    fn bring_window(&mut self, id: &str) -> bool {
        let home = self.homes.get(id).map_or(0, |h| h.window);
        if home != 0 {
            others::to_front(HWND(home as *mut _));
            self.brain.close();
        }
        home != 0
    }

    /// The page of what's on the small island.
    fn unfold(&mut self, a: Going) {
        match a {
            Going::Song => self.open(Tab::Music),
            Going::Timer(id) => self.show_timer(id),
            Going::Task(id) if self.go_to_own(&id, false) => {}
            Going::Task(id) => {
                self.open(Tab::Going);
                self.look_at(Some(id).filter(|id| self.tasks.get(id).is_some_and(|t| t.chat)));
            }
        }
    }

    /// Goes to the page of a chat, or back to everything that's going on.
    fn look_at(&mut self, chat: Option<String>) {
        if chat != self.chat {
            self.chat_from = 0;
            self.glides.line = Glide::resting(0.0);
        }
        self.chat = chat;
        if let Some(id) = self.chat.clone() {
            self.know(&id, None);
        }
        self.see_chat();
    }

    /// What's on the page of a song right now, if one is open.
    fn looks(&self) -> Option<places::Stats> {
        let page = self.looked.last()?;
        Some(places::Stats { from: self.glides.page.now(), ..page.size() })
    }

    /// Goes on to the page of a song, an album or an artist.
    fn look_up(&mut self, goal: Goal) {
        if self.looked.last().is_some_and(|l| l.goal == goal) {
            return;
        }
        if let Some(l) = self.looked.last_mut() {
            l.from = self.glides.page.now();
        }
        self.finder.ask(goal.clone());
        self.looked.push(Looked {
            goal,
            sheet: None,
            picture: None,
            soft: None,
            faded: None,
            palette: None,
            icons: Vec::new(),
            words: 0,
            from: 0.0,
        });
        self.turn_page();
    }

    /// Shows the last page where it was left.
    fn turn_page(&mut self) {
        self.glides.page = Glide::resting(self.looked.last().map_or(0.0, |l| l.from));
        self.view_since = Instant::now();
        if let Some(k) = &mut self.keys {
            k.at = None;
        }
    }

    /// Back to the page before, or to the player.
    fn look_back(&mut self) {
        self.looked.pop();
        self.turn_page();
        // it may have been left before all of it was there
        if let Some(l) = self.looked.last().filter(|l| !l.is_whole()) {
            self.finder.ask(l.goal.clone());
        }
    }

    /// While the island closes the page stays as it was.
    fn forget_pages(&mut self) {
        let open = self.brain.page_open();
        let gone = self.fades.views[STATS].now() <= 0.0;
        if gone && open != Some(Tab::Music) {
            self.looked.clear();
        }
    }

    /// What to look at, and what's known of it.
    fn air(&self, i: usize) -> Option<&Air> {
        let place = self.settings.places.get(i)?;
        let set = &self.settings;
        let good = |a: &&Air| a.near == set.near && a.outside == set.outside;
        self.airs.iter().filter(good).find(|a| a.place == *place)
    }

    fn weather(&self, place: usize) -> places::Weather {
        let knows = match self.air(place).and_then(|a| a.told.as_ref()) {
            // nobody said where to look
            _ if self.settings.places.is_empty() => Knows::Nowhere,
            None => Knows::Looks,
            Some(Told::Weather(..)) => Knows::Weather,
            Some(Told::Nowhere) => Knows::Nowhere,
            Some(Told::Nothing) => Knows::Nothing,
        };
        let outside = self.settings.outside;
        places::Weather { others: self.settings.places.len() > 1, outside, knows }
    }

    fn fahrenheit(&self) -> bool {
        match self.settings.degrees {
            Degrees::Usual => is_american(),
            other => other == Degrees::Fahrenheit,
        }
    }

    /// The weather for the small island, once it's known and wanted.
    fn sky(&self) -> Option<SkyFace> {
        self.air_face().filter(|_| self.settings.sky && !self.pins(Lip::Weather))
    }

    fn air_face(&self) -> Option<SkyFace> {
        let air = self.air(0).filter(|_| self.settings.weather)?;
        let Some(Told::Weather(f, _)) = &air.told else { return None };
        Some(SkyFace { code: f.code, day: f.day, warm: degrees(f.warm, self.fahrenheit()) })
    }

    fn weather_face(&self, place: usize) -> WeatherFace {
        let size = self.weather(place);
        let told = self.air(place).and_then(|a| a.told.as_ref());
        let (forecast, found) = match told {
            Some(Told::Weather(f, name)) => (Some(f.clone()), name.clone()),
            _ => (None, String::new()),
        };
        let name = match self.settings.places.get(place) {
            Some(Place::Set { name, .. }) => name.clone(),
            _ => found,
        };
        let name = match size.knows {
            Knows::Nowhere if self.settings.places.is_empty() => "No place yet".to_owned(),
            Knows::Nowhere => "Windows doesn’t say where you are".to_owned(),
            _ if name.is_empty() => "Where you are".to_owned(),
            _ => name,
        };
        let hours = forecast.iter().flat_map(|f| &f.hours).map(|h| now::hour(h.hour)).collect();
        let days = forecast.iter().flat_map(|f| &f.days).enumerate();
        let day = |(i, d): (usize, &island::day::weather::Day)| {
            if i == 0 { "Today".into() } else { now::weekday(d.date) }
        };
        let days = days.map(day).collect();
        let sun = match forecast.as_ref().and_then(|f| f.sun) {
            Some(Sun::Rises(from, to)) => format!("{} – {}", now::minute(from), now::minute(to)),
            Some(Sun::Up) => "All day".into(),
            Some(Sun::Down) => "Not today".into(),
            None => "–".into(),
        };
        WeatherFace { size, name, forecast, fahrenheit: self.fahrenheit(), hours, days, sun }
    }

    /// Which place's weather someone wants to know right now.
    fn wants_weather(&self) -> [Option<usize>; 2] {
        let set = &self.settings;
        let looks = self.brain.page_open() == Some(Tab::Weather);
        let home = self.brain.page_open() == Some(Tab::Home) && set.has_card(Card::Weather);
        let first = set.sky || set.rain || home || self.pins(Lip::Weather);
        [first.then_some(0), looks.then_some(self.place)]
    }

    /// Seconds until one of them has to be asked for again.
    fn weather_in(&self) -> Option<f64> {
        let due = |i: usize| match self.air(i) {
            _ if i >= self.settings.places.len() => None,
            None => Some(0.0),
            Some(a) if a.waits => None,
            Some(a) => Some((a.tries.next() - self.now()).max(0.0)),
        };
        let wants = self.wants_weather().into_iter().flatten().filter(|_| self.settings.weather);
        wants.filter_map(due).min_by(f64::total_cmp)
    }

    /// Which pages are in the row at the bottom.
    fn line_up(&mut self) {
        self.see_slips();
        let left_out = |t: &Tab| self.settings.left_out.contains(t);
        match self.brain.page_open() {
            // one that's opened another way has a place there until the island closes
            Some(t) if left_out(&t) => self.also = Some(t),
            None => self.also = None,
            _ => {}
        }
        let (calendar, hub) = (self.has_calendars(), self.has_hub());
        let yours = self.slips.count() > 0 || self.brain.page_open() == Some(Tab::Yours);
        Tab::with(|t| match t {
            Tab::Weather => self.settings.weather,
            Tab::Calendar => calendar,
            Tab::Hub => hub,
            Tab::Yours => yours,
            t => self.also == Some(t) || !left_out(&t),
        });
    }

    /// Asks for what's missing or old.
    fn see_weather(&mut self) {
        self.line_up();
        let gone = match self.brain.page_open() {
            Some(Tab::Calendar) => !self.has_calendars(),
            Some(Tab::Hub) => !self.has_hub(),
            _ => false,
        };
        if gone {
            self.brain.close();
        }
        let set = &self.settings;
        let places = set.places.len();
        self.place = self.place.min(places.saturating_sub(1));
        if !set.weather {
            self.airs.clear();
            if self.brain.page_open() == Some(Tab::Weather) {
                self.brain.close();
            }
            return;
        }
        let (near, outside) = (set.near, set.outside);
        self.airs
            .retain(|a| a.near == near && a.outside == outside && set.places.contains(&a.place));
        if self.weather_in().is_none_or(|s| s > 0.0) {
            return;
        }
        let now = self.now();
        for i in self.wants_weather().into_iter().flatten() {
            let Some(place) = self.settings.places.get(i).cloned() else { continue };
            let good = |a: &&mut Air| a.place == place;
            if let Some(a) = self.airs.iter_mut().find(good) {
                if a.waits || a.tries.next() > now {
                    continue;
                }
                a.tries.ask(now);
                a.waits = true;
            } else {
                let place = place.clone();
                let tries = Tries::new(now);
                self.airs.push(Air { place, near, outside, told: None, tries, waits: true });
            }
            self.lookout.ask(place, near, outside);
        }
    }

    fn hear_weather(&mut self) {
        for ((place, near, outside), told) in self.lookout.found.try_iter().collect::<Vec<_>>() {
            let now = self.now();
            let at = self.settings.places.iter().position(|p| *p == place);
            let looks = at == Some(self.place);
            let good = |a: &&mut Air| a.place == place && a.near == near && a.outside == outside;
            let Some(a) = self.airs.iter_mut().find(good) else { continue };
            a.waits = false;
            let known = matches!(a.told, Some(Told::Weather(..)));
            if matches!(told, Told::Weather(..)) {
                a.tries.came(now);
            }
            if !(known && told == Told::Nothing && a.tries.holds(now)) {
                a.told = Some(told);
            }
            if looks && !known {
                self.view_since = Instant::now();
            }
            if at == Some(0) {
                self.warn_of_rain();
            }
        }
    }

    /// Says so once when it's about to rain at the first place.
    fn warn_of_rain(&mut self) {
        let now = self.now();
        let quiet = !self.settings.rain || self.rained.is_some_and(|t| now - t < DRY);
        let words = match self.air(0).and_then(|a| a.told.as_ref()) {
            Some(Told::Weather(f, _)) if !quiet => f.warns(),
            _ => None,
        };
        // whoever is busy with the island hears of it with the next forecast
        if let Some(words) = words.filter(|_| self.notice.is_none() && !self.shows_around()) {
            self.rained = Some(now);
            let sky = if words.starts_with("Snow") { Sky::Snow } else { Sky::Rain };
            self.say(words, Icon::Weather(sky), Tap::Open(Tab::Weather), None);
        }
    }

    /// The weather of the place before or after this one.
    fn go_place(&mut self, next: bool) {
        let n = self.settings.places.len();
        if n > 1 {
            self.place = (self.place + if next { 1 } else { n - 1 }) % n;
            self.view_since = Instant::now();
        }
    }

    fn hear_stats(&mut self) {
        for (goal, found) in self.finder.found.try_iter().collect::<Vec<_>>() {
            let words = match &found {
                Found::Sheet(s) if !s.words.is_empty() => self.canvas.measure_words(&s.words),
                _ => 0,
            };
            let first = self.looked.last().is_some_and(|l| l.goal == goal && l.sheet.is_none());
            if first {
                self.view_since = Instant::now();
            }
            for l in self.looked.iter_mut().filter(|l| l.goal == goal) {
                match &found {
                    Found::Sheet(s) => (l.sheet, l.words) = (Some(Some(s.clone())), words),
                    Found::Picture(p, soft, faded) => {
                        let (wide, high) = (p.width as usize, p.height as usize);
                        l.palette = Cover::new(wide, high, &p.pixels, false).map(|c| c.palette());
                        (l.picture, l.soft) = (Some(p.clone()), Some(soft.clone()));
                        l.faded = Some(faded.clone());
                    }
                    Found::Icon(at, p) if l.icons.iter().all(|(a, _)| a != at) => {
                        l.icons.push((at.clone(), p.clone()));
                    }
                    Found::Icon(..) => {}
                    Found::Nothing if l.sheet.is_none() => l.sheet = Some(None),
                    Found::Nothing => {}
                }
            }
        }
    }

    /// How the chat that's looked at is getting on.
    fn see_chat(&mut self) {
        let open = self.brain.page_open() == Some(Tab::Going);
        let task = self.chat.as_ref().filter(|_| open).and_then(|id| self.tasks.get(id));
        let Some(t) = task else {
            // while it closes it stays as it was
            if open || self.fades.views[CHAT].now() <= 0.0 {
                (self.chat, self.chat_face) = (None, None);
            }
            return;
        };
        let now = self.now();
        let (said, large) = (self.settings.said, self.wide);
        let (mut task, mut turn) = (t.face(now), t.page(now, said, large));
        task.title = t.name(said).to_owned();
        let known = if said { t.known.clone() } else { About::default() };
        let home = self.homes.get(&t.id).filter(|h| h.window != 0).map(|h| h.name.clone());
        let window = home.is_some();
        // without a window there's nowhere to answer
        turn.offer = turn.offer.filter(|_| window && self.wants_offers());
        let by = self.emblem(task.logo.as_ref());
        let before = self
            .chat_face
            .take()
            .filter(|c| c.turn.asked == turn.asked && c.turn.answer == turn.answer)
            .filter(|c| c.turn.offer == turn.offer && c.size.large == large);
        // only new words have to be measured
        let lines = before.map_or_else(|| self.canvas.measure_chat(&turn, large), |c| c.lines);
        let size = places::Chat::of(&turn, lines, window, large, known.pull.is_some());
        self.chat_from = self.chat_from.min(lines[1] - size.answer);
        self.chat_face = Some(ChatFace { task, by, home, known, turn, size, lines, scrolled: 0.0 });
    }

    /// Looks up what a chat is called and what it works on.
    fn know(&mut self, id: &str, folder: Option<String>) {
        if self.settings.chats && self.settings.said {
            self.known_at = Instant::now();
            self.offers.ask(offers::Want::Know(id.into(), folder));
        }
    }

    fn wants_offers(&self) -> bool {
        self.settings.chats && self.settings.said && self.settings.replies
    }

    fn hear_offers(&mut self) {
        for told in self.offers.told.try_iter().collect::<Vec<_>>() {
            match told {
                offers::Told::Asks(id, offer) => {
                    crash::detail(|| {
                        let n = offer.answers.len();
                        format!("{} asks below its answer, {n} buttons", log::chat(&id))
                    });
                    self.tasks.offer(&id, Some(offer));
                    self.offers_at = (Instant::now(), false);
                    self.asked_at = Instant::now();
                }
                offers::Told::There(id, there) => {
                    self.offers_at.1 = false;
                    if self.tasks.can_answer(&id, there) {
                        crash::detail(|| {
                            let can = if there { "can" } else { "can't" };
                            format!("{}: its buttons {can} be pressed", log::chat(&id))
                        });
                        // a click on what was there before isn't for these
                        self.asked_at = Instant::now();
                        self.held = None;
                    }
                }
                offers::Told::Known(id, about) => self.tasks.know(&id, about),
                offers::Told::Failed(id, offer) => {
                    crash::detail(|| format!("{}: pressing that didn't work", log::chat(&id)));
                    self.tasks.offer(&id, Some(Offer { there: false, ..offer }));
                    self.bring_window(&id);
                }
            }
        }
        self.see_chat();
    }

    fn look_for_buttons(&mut self, id: &str) {
        let home = self.homes.get(id).map_or(0, |h| h.window);
        let offer = self.tasks.get(id).and_then(|t| t.page(0.0, true, false).offer);
        if let Some(offer) = offer.filter(|o| home != 0 && !o.answers.is_empty()) {
            self.offers_at = (Instant::now(), true);
            self.offers.ask(offers::Want::Look(id.into(), home, offer));
        }
    }

    /// Answers what a chat asks, or goes there to do that.
    fn reply(&mut self, i: usize) {
        let Some(id) = self.chat.clone() else { return };
        let home = self.homes.get(&id).map_or(0, |h| h.window);
        let offer = self.chat_face.as_ref().and_then(|c| c.turn.offer.clone());
        match offer.filter(|o| o.there && i < o.answers.len()) {
            Some(offer) => {
                self.tasks.offer(&id, None);
                self.offers.ask(offers::Want::Press(id, home, offer, i));
                self.brain.close();
            }
            None => _ = self.bring_window(&id),
        }
    }

    /// A chat is done or needs you. Its page opens by itself, unless you're busy
    /// with the island or look at the chat already.
    fn announce(&mut self, news: &tasks::News) {
        let id = &news.id;
        let known = self.settings.chats && self.tasks.has(id);
        let waits = news.chat && news.state == State::Waiting;
        // its app has many chats in one window, so it may be another one you look at
        let own = |h: &Home| Agent::ALL.iter().any(|a| h.name == a.app());
        let home = self.homes.get(id).filter(|h| !(waits && own(h))).map_or(0, |h| h.window);
        let there = home != 0 && unsafe { GetForegroundWindow() }.0 as isize == home;
        let alone = self.brain.shows_until().is_some()
            || matches!(
                self.view(),
                View::Rest
                    | View::Song
                    | View::Timer
                    | View::Task(_)
                    | View::Call(..)
                    | View::Note(_)
            );
        let wants = self.settings.turns;
        if waits {
            let now = self.now();
            if known && wants != Turns::Quiet {
                self.stage.pick(Going::Task(id.clone()));
            }
            // it may say so twice, or already ask right here
            let twice = self.waited.0 == *id && now - self.waited.1 < TWICE;
            if twice || self.questions.iter().any(|q| q.chat == *id) {
                return;
            }
            self.waited = (id.clone(), now);
        }
        let opens =
            news.chat && known && wants == Turns::Open && alone && !there && self.can_call();
        crash::detail(|| {
            let how = match () {
                _ if news.chat && wants == Turns::Quiet => "says nothing, as the settings want",
                _ if opens => "opens its page",
                _ if !self.can_call() => self.why_hidden(),
                _ if !news.chat || wants != Turns::Open => "says so in a note",
                _ if !known => "says so in a note, as it isn't on the island",
                _ if there => "says so in a note, as its window is in front",
                _ => "says so in a note, as the island is in use",
            };
            format!("{}: {how}", log::chat(id))
        });
        if news.chat && wants == Turns::Quiet {
            return;
        }
        if opens {
            self.open(Tab::Going);
            self.brain.show(Tab::Going, self.now() + SHOWS);
            self.look_at(Some(id.clone()));
            self.stage.pick(Going::Task(id.clone()));
            return;
        }
        let icon = match news.state {
            State::Done => Icon::Ended(true),
            State::Failed => Icon::Ended(false),
            _ => Icon::Words,
        };
        let tap = Tap::Task(id.clone());
        self.calls_until = self.now() + self.settings.notes as f64;
        let face = match news.state {
            State::Done => ":)",
            State::Failed => ":(",
            State::Waiting => ":o",
            State::Busy => "",
        };
        let words = self.smiling(news.words.to_owned(), face);
        if news.state == State::Waiting {
            self.say_needed(news.logo.clone(), words, icon, tap);
        } else {
            self.say_for(news.logo.clone(), words, icon, tap);
        }
    }

    fn layout(&self, song: &Song) -> Layout {
        let length = song.timeline.map(|t| t.length);
        let words = self.lyrics().is_some();
        let layout = Layout::of(length, self.volume.is_some(), &self.settings, words);
        Layout { heart: self.heart() != Heart::Gone, ..layout }
    }

    /// What's where on the small island.
    fn small(&self) -> Small {
        let h = self.heard();
        let open = h.and_then(|h| h.called(self.sung_to()));
        let calls = open.map(|p| Voices::room(p, self.motion));
        Small::wider(&self.settings, h.is_some(), calls, self.glides.roomy.now())
    }

    /// Makes room for words while there are some.
    fn see_room(&mut self, playing: bool) {
        let more = self.settings.roomy;
        let sings = more > 0.0
            && playing
            && Toggle::Along.of(&self.settings)
            && self.heard().is_some_and(|h| h.small.words.sings(self.sung_to()));
        self.glides.roomy.aim(if sings { more } else { 0.0 });
        if !self.motion {
            self.glides.roomy.jump();
        }
    }

    /// Whether the words of a song have a place at all, or nobody asks for them.
    fn wants_words(&self) -> bool {
        let set = &self.settings;
        self.large && set.reads || Toggle::Along.of(set) || Toggle::Within.of(set)
    }

    /// The words of the song, if they're known and wanted.
    fn lyrics(&self) -> Option<&Lyrics> {
        let song = self.listening.last().filter(|_| self.wants_words())?;
        let (of, words) = self.words.as_ref()?;
        words.as_ref().filter(|_| of.title == song.title && of.artist == song.artist)
    }

    /// Whether someone wrote down the words of this one, as far as that's known.
    fn has_words(&self, song: &Song) -> bool {
        let is = |w: &Wanted| w.title == song.title && w.artist == song.artist;
        self.words.as_ref().is_some_and(|(of, words)| words.is_some() && is(of))
    }

    /// The same, for the player and for the small island.
    fn heard(&self) -> Option<&Heard> {
        self.lyrics().and(self.heard.as_ref()).map(|(h, _)| h)
    }

    /// Takes out what nobody wants to see, once for each song.
    fn hear_words(&mut self) {
        let (player, small, large) = Heard::ways(&self.settings);
        let wanted = (player, small, large, self.settings.censor);
        if self.heard.as_ref().is_some_and(|(_, w)| *w == wanted) {
            return;
        }
        let heard = self.lyrics().map(|l| (Heard::new(l, &self.settings), wanted));
        self.heard = heard;
        self.verses = None;
    }

    /// Looks for the words of a new song.
    fn find_words(&mut self) {
        if !self.wants_words() {
            (self.words, self.heard) = (None, None);
            return;
        }
        let Some(s) = self.listening.last() else { return };
        // without knowing how long it is, they could be of another version
        let Some(length) = s.timeline.map(|t| t.length as f64).filter(|l| *l > 0.0) else {
            return;
        };
        let (from, how) = (self.settings.lines, self.settings.sung);
        let wanted = Wanted::new(&s.title, &s.artist, length, from, how);
        let same = |(w, _): &(Wanted, _)| {
            w.is_same_song(&wanted) && *w == Wanted { length: w.length, ..wanted.clone() }
        };
        if !self.words.as_ref().is_some_and(same) {
            self.lookup.ask(wanted.clone());
            self.asks_words = true;
            // those that are there stay until others are found, unless it's another version
            let old = self.words.take().filter(|(w, _)| w.is_same_song(&wanted));
            self.words = Some((wanted, old.and_then(|(_, l)| l)));
            self.heard = None;
        }
    }

    /// How large the page is that's open.
    fn big(&self, view: View) -> Big {
        use places::{Page, Pane};
        match view {
            View::Open(_) if self.wide => Big::Island,
            // whatever leads on from there
            View::Open(Page::Stats(_) | Page::Wrap(_)) if self.large => Big::Player,
            View::Open(Page::Board(b)) if self.large && b.pane == Pane::Songs => Big::Player,
            _ => Big::No,
        }
    }

    /// What makes it go away again while it's big, and after how many seconds. It's
    /// up to the brain if it opened by itself.
    fn closes(&self) -> Option<(Closes, f32)> {
        let view = self.view();
        let large = matches!(view, View::Open(places::Page::Large(_)));
        let i = match self.big(view) {
            Big::Island => 1,
            Big::Player => 0,
            Big::No if large => 0,
            Big::No => return None,
        };
        let there = self.brain.shows_until().is_none();
        there.then(|| (self.settings.closes[i], self.settings.stays_for[i]))
    }

    /// How that page is made larger, unless it's the big player, which is so by itself.
    fn fit(&self, view: View) -> Option<places::Fit> {
        match view {
            View::Open(places::Page::Large(_)) => None,
            View::Open(page) if self.big(view) != Big::No => Some(places::Fit::of(page.height())),
            _ => None,
        }
    }

    /// Everything as small as usual again.
    fn shrink(&mut self) {
        self.wide = false;
        self.widen(false);
        self.see_chat();
    }

    /// To the big player or back, on the page of the song.
    fn widen(&mut self, on: bool) {
        if self.large != on {
            self.large = on;
            self.stop_browsing();
            // otherwise once it's out of sight, or they'd be gone too early
            if on {
                self.find_words();
            }
        }
    }

    /// Breaks the words into lines, once for each song and size.
    fn see_verses(&mut self) {
        let size = self.settings.letters;
        if !self.large {
            if self.fades.views[LARGE].now() <= 0.0 {
                self.verses = None;
                // they may not be wanted anywhere else
                if self.words.is_some() && !self.wants_words() {
                    self.find_words();
                }
            }
        } else if self.verses.as_ref().is_none_or(|v| v.size != size) {
            let all = self.heard().map(|h| self.canvas.verses(&h.large, size));
            self.verses = all.map(Arc::new);
        }
        if self.browses.is_some_and(|t| t.elapsed() >= BROWSES) {
            self.stop_browsing();
        }
    }

    fn stop_browsing(&mut self) {
        self.browses = None;
        self.glides.browse.aim(0.0);
    }

    /// Looks further ahead or back in the words.
    fn browse(&mut self, by: f32) {
        let (Some(v), Some(f)) = (self.verses.clone(), self.large_face()) else { return };
        let at = v.scrolled(f.at);
        if self.browses.is_none() {
            self.glides.look = Glide::resting(at + f.looks);
            self.glides.browse = Glide::resting(1.0);
        }
        self.browses = Some(Instant::now());
        let (up, down) = v.around(at);
        self.glides.look.aim((self.glides.look.to() + by).clamp(at + up, at + down));
    }

    fn large_face(&self) -> Option<LargeFace> {
        let song = self.listening.last()?;
        let time = self.sung_to();
        let mut m = self.heard().map(|h| h.large.words.moment(time)).unwrap_or_default();
        if !self.motion {
            m.at = m.at.ceil();
        }
        let v = self.verses.as_ref();
        let looks = v.map_or(0.0, |v| {
            (self.glides.look.now() - v.scrolled(m.at)) * self.glides.browse.now()
        });
        let line = m.line();
        let around = line.map_or(0..1, |i| i.saturating_sub(1)..i + 2);
        let calls = around.filter_map(|i| Some((i, step(v?.called(i, time + EARLY), 10.0))));
        Some(LargeFace {
            layout: self.layout(song),
            verses: self.verses.clone().filter(|_| self.settings.reads),
            why: match self.asks_words {
                _ if !self.settings.reads => "",
                true => "Looking for the lyrics",
                false => "Nobody wrote down the lyrics of this one",
            },
            at: step(m.at, 60.0),
            now: line,
            sung: m.sung.filter(|_| self.settings.sung != Sung::Line).map(|s| step(s, 10.0)),
            calls: calls.collect(),
            looks: step(looks, 2.0),
            browses: self.browses.is_some(),
            over: match self.hover {
                Some(Hit::Button(Button::Line(i))) if self.held.is_none() => Some(i),
                _ => None,
            },
            then: self
                .coming
                .as_ref()
                .filter(|c| c.0 == song.title && self.tells_next(song))
                .map(|c| c.2.title.clone()),
        })
    }

    /// A line of the words, or the song after this one, which only the app knows about.
    fn find_words_at(&self, view: View, x: f32, y: f32) -> Option<Hit> {
        if !matches!(view, View::Open(places::Page::Large(_))) {
            return None;
        }
        let f = self.large_face()?;
        if f.then.is_some() && large::THEN.holds(x, y, 0.0) {
            return Some(Hit::Button(Button::Then));
        }
        let v = f.verses?;
        let i = v.at(y, v.scrolled(f.at) + f.looks)?;
        let in_there = (large::WORDS.left - 12.0..large::WORDS.right).contains(&x);
        (in_there && !v.lines[i].words.is_empty()).then_some(Hit::Button(Button::Line(i)))
    }

    /// Where the song is, for its words.
    fn sung_to(&self) -> f64 {
        let at = self.listening.last().map_or(0.0, |s| s.position(self.now()));
        (at + self.early()) as f64
    }

    /// Seconds the words of this song come earlier than the player says.
    fn early(&self) -> f32 {
        self.settings.early + self.song_early().unwrap_or_default()
    }

    /// The part of that which is only about this song, if it has words.
    fn song_early(&self) -> Option<f32> {
        self.lyrics()?;
        self.words.as_ref().map(|(song, _)| self.timings.of(song))
    }

    fn time_song(&mut self, early: f32) {
        if self.song_early().is_none() {
            return;
        }
        if let Some((song, _)) = &self.words {
            self.timings.set(song, early);
            self.store.keep(TIMINGS, &self.timings.write());
        }
    }

    /// The words right now, or the next ones if there `always` should be some.
    fn voices(&self, always: bool) -> Option<Voices> {
        let h = self.heard()?;
        let time = self.sung_to();
        let time = if always { h.player.words.with_words(time) } else { time };
        Some(Voices::at(h, time, &self.settings, self.motion))
    }

    fn accent(&self) -> Colour {
        match self.settings.accent {
            Accent::Windows => self.windows_accent,
            Accent::Song => self.listening.last().map_or(PEACH, |s| lifted(s.accent)),
            own => own.own().unwrap_or(PEACH),
        }
    }

    /// The colours behind a song.
    fn colours_of(&self, s: &Song) -> [Colour; 4] {
        match self.settings.from {
            From::Cover => s.palette,
            From::Accent => shades(self.accent()),
        }
    }

    fn view(&self) -> View {
        if self.slime.is_off() {
            return self.view; // as it was when it was thrown
        }
        if self.away { View::Rest } else { self.brain.view(self.signals()) }
    }

    /// Whoever is in the middle of something gets to finish that first.
    fn asks(&self) -> Option<Asking> {
        let answers = matches!(self.held, None | Some(Hit::Button(Button::Answer(_))));
        let q = self.questions.front().filter(|_| answers && self.typing.is_none())?;
        Some(q.question.size(q.lines))
    }

    /// Follows the pointer, moves everything along and draws it.
    fn frame(&mut self) -> Result<Next> {
        self.follow_pointer();
        self.see_tour();
        if self.hand.is_none() {
            self.slime.let_go(); // however that ended
        }
        if self.notice.is_none_or(|(_, until)| self.now() >= until)
            && let Some(s) = self.cut_off.take()
        {
            self.calls_until = self.now() + self.settings.notes as f64;
            self.say_note(s);
        }
        let view = self.view();
        self.turn_to(view);
        let playing = self.listening.last().is_some_and(|s| s.playing);
        self.aim(view, playing);
        self.aim_tour(view);
        if !self.motion {
            self.body.jump();
            self.fades.all().for_each(Fade::jump);
            self.glides.all().for_each(Glide::jump);
            self.slime.jump();
        }
        self.see_tiles();
        let now = Instant::now();
        if self.moving() {
            // the first frame after a rest has nothing to measure from
            let dt = self.last_frame.map_or(1.0 / 60.0, |t| (now - t).as_secs_f32());
            self.last_frame = Some(now);
            self.body.step(dt, self.settings.feel);
            self.fades.all().for_each(|f| f.step(dt));
            self.glides.all().for_each(|g| g.step(dt));
            self.tiles.step(dt);
            self.slime.step(dt);
            self.step_tour(dt);
        }
        self.dance(view, playing);
        self.see_weather();
        self.see_beside();
        self.see_heart();
        self.find_badge();
        self.find_thumbs();
        self.paint()?;
        if !self.moving() {
            if self.away {
                self.windows.hide();
                (self.shown, self.away) = (false, false);
                if self.roam.leaves() {
                    self.follow_screen()?;
                }
            }
            return Ok(self.next(view, playing));
        }
        next_refresh(now);
        Ok(Next::Refresh)
    }

    /// Notices when another view comes up, whose things then arrive.
    fn turn_to(&mut self, view: View) {
        let same = match (self.view, view) {
            (View::Guide(a), View::Guide(b)) => a == b,
            (a, b) => a.slot() == b.slot(),
        };
        if !same {
            crash::detail(|| format!("shows {}", log::bare(&format!("{view:?}"))));
            self.view_since = Instant::now();
            if matches!(view, View::Asks(_) | View::Note(_)) {
                self.asked_at = Instant::now();
            }
        }
        if let Some(tab) = view.tab() {
            self.glides.tab.aim(tab.at() as f32);
            if self.view.tab().is_none() {
                self.glides.tab.jump();
                self.glides.strip.jump();
            }
        }
        if let View::Guide(step) = view {
            self.guide_step = step;
        }
        if view.tab() != Some(Tab::Clock) && self.view.tab() == Some(Tab::Clock) {
            self.adds = false;
            self.timers.pick(None);
        }
        self.view = view;
        self.turn_board(view);
        let types = matches!(view, View::Open(places::Page::Clock(..)) | View::Quick(_))
            || self.is_writing()
            || self.is_searching()
            || self.is_on_agenda();
        if self.typing.is_some() && !types {
            self.stop_typing();
        }
    }

    fn aim(&mut self, view: View, playing: bool) {
        if self.slime.is_off() {
            return;
        }
        self.glides.line.aim(self.chat_from as f32);
        if !self.brain.is_open() {
            self.wide = false;
            self.widen(false);
        } else if self.wide && matches!(view, View::Open(places::Page::Large(_))) {
            self.widen(true);
        }
        self.glides.centred.aim(self.settings.centred as u8 as f32);
        self.brain.big = self.big(view);
        self.glides.big.aim((self.brain.big != Big::No || self.large) as u8 as f32);
        self.hear_words();
        self.see_verses();
        self.forget_pages();
        self.forget_inside();
        self.follow_days(view);
        self.see_peek();
        self.fit_code();
        self.see_room(playing);
        self.brain.small = self.small();
        self.brain.hint = if self.tour_tabs() { Tabs::Always } else { self.settings.tabs };
        let edge = self.screen.edge;
        let mut pose = edge.rests(view, self.brain.pose(self.settings.look, view));
        if self.away {
            pose = edge.away(self.settings.look, pose);
        }
        self.see_name(view, playing);
        let small = self.brain.small;
        let sides = self.next_to_it().map(|s| {
            let stays = matches!(s, Some(Second::Always(_)));
            let wide = s.map(|s| (self.settings.pair, s.wide())).filter(|_| !self.away);
            side(pose, view, wide, small, stays, edge)
        });
        self.body.aim(pose, art(view, pose, small), sides);
        for (slot, fade) in self.fades.views.iter_mut().enumerate() {
            // the lip has nothing to show
            fade.show(slot == view.slot() && view != View::Rest);
        }
        let music = view == View::Song || is_player(view);
        let coloured = music || self.guide_shows(view);
        // looking back is all about colours, whatever the player looks like
        let back = looks_back(view);
        // a page about a song, an album or an artist has the colours of its picture,
        // and until that's here those of the song it was opened from
        let about = self.is_about(view);
        self.fades.tint.show(back || about || coloured && self.settings.colours != Colours::Off);
        self.glides.strong.aim(if back { 1.0 } else { self.settings.strength });
        let song = self.listening.last().map(|s| self.colours_of(s));
        let page = match view {
            View::Open(places::Page::Hub(_) | places::Page::Inside(_)) => self.hub_colours(),
            _ => self.looked.last().filter(|_| about).and_then(|l| l.palette),
        };
        if let Some(colours) = if back { Some(self.wrap_colours()) } else { page.or(song) } {
            self.blend_to(colours);
        }
        self.fades.fresh.show(true);
        self.fades.badge.show(true);
        self.fades.hue.show(true);
        self.fades.dancing.show(playing);
        let small = !self.away
            && matches!(
                view,
                View::Rest | View::Song | View::Timer | View::Task(_) | View::Call(..)
            );
        let recording = self.records();
        let live = self.privacy.live();
        let [listening, watching, shelf] = &mut self.fades.dots;
        listening.show(small && (live.microphone.is_some() || recording));
        watching.show(small && live.camera.is_some());
        let busy = matches!(view, View::Song | View::Task(_) | View::Call(..));
        shelf.show(small && !busy && !self.shelf.is_empty());
        let s = &self.settings;
        if view.tab().is_some() {
            self.glides.strip.aim(self.brain.tabs() as u8 as f32);
        }
        let [part, shows] = &mut self.glides.load;
        match self.updater.status {
            Status::Loading(_, here) => {
                part.aim(here as f32 / 100.0);
                shows.aim(1.0);
            }
            // it's full for a moment before it goes
            Status::Ready(_) => {
                part.aim(1.0);
                shows.aim((part.now() < 1.0) as u8 as f32);
            }
            _ => {
                shows.aim(0.0);
                if shows.now() <= 0.0 {
                    *part = Glide::resting(0.0);
                }
            }
        }
        let [handle, on] = &mut self.glides.handle;
        handle.aim((self.handle != Reach::Far && !self.away) as u8 as f32);
        on.aim((self.handle == Reach::On) as u8 as f32);
        let acts = self.acts();
        if let Some(i) = self.main().and_then(|m| acts.iter().position(|a| *a == m)) {
            self.glides.act.aim(i as f32);
        }
        let shows = self.over || self.pull.is_some() || self.now() < self.dots_until;
        let pill = matches!(view, View::Song | View::Timer | View::Task(_) | View::Call(..));
        self.fades.acts.show(shows && pill && !self.away && acts.len() > 1);
        let links = self.links_on();
        for (g, on) in self.glides.links.iter_mut().zip(links) {
            g.aim(on as u8 as f32);
        }
        self.glides.step.aim(self.guide_step as usize as f32);
        self.glides.colours.aim(units_of(s.colours));
        self.glides.black.aim((s.black == Black::Bottom) as u8 as f32);
        let switches = [s.show_song, s.screenshots, s.copied, self.starts];
        for (g, on) in self.glides.switches.iter_mut().zip(switches) {
            g.aim(on as u8 as f32);
        }
    }

    fn guide_shows(&self, view: View) -> bool {
        matches!(view, View::Guide(_))
    }

    /// Lets the bars follow only the app with the song, so a call doesn't move them.
    fn hear_player(&mut self) {
        if self.settings.hears == Hears::Everything {
            return self.hearing.listen_to(Whom::Everyone);
        }
        // it may have made no sound yet when it was looked for last
        let old = if self.player_voice().is_some() { VOICES_LAST } else { VOICES };
        if self.voices_at.is_none_or(|t| t.elapsed() > old) {
            if let Some(s) = &mut self.sound {
                s.find_voices(false);
            }
            self.voices_at = Some(Instant::now());
            self.see_voices();
        }
        self.hearing.listen_to(self.player_voice().map_or(Whom::Nobody, Whom::One));
    }

    /// The process that makes the sound of the app with the song.
    fn player_voice(&self) -> Option<u32> {
        let app = &self.listening.last()?.app;
        let all = &self.sound.as_ref()?.voices;
        let mut own = all.iter().filter(|v| apps::plays(app, &v.path));
        own.find(|v| v.active).map(|v| v.process)
    }

    /// A song that's sung before anyone could read its name shows that beside it.
    fn see_name(&mut self, view: View, playing: bool) {
        let now = self.now();
        let since = now - self.song_since;
        match self.named {
            (Some(from), _) if self.name_at(now - from).is_none() || view != View::Song => {
                self.named = (None, true);
            }
            (None, false) => {
                let small = self.small();
                let sung = small.of(Thing::Title).is_none() && small.of(Thing::Words).is_some();
                let time = self.sung_to();
                let starts = self.heard().is_some_and(|h| h.small.words.moment(time).at > -1.0);
                // the player and the small island had it as well
                let read = is_player(view) || since >= self.reads_for();
                if !self.settings.intro || read {
                    self.named.1 = true;
                } else if view == View::Song && playing && sung && starts {
                    self.named = (Some(now), true);
                }
            }
            _ => {}
        }
    }

    /// Seconds it takes to read the name of the song where the words come up.
    fn reads_for(&self) -> f64 {
        let titles = self.settings.titles;
        let room = self.small().title().map_or(f32::MAX, |(left, right)| right - left);
        let long = self.lengths[0] > room && titles.when != When::Never && self.motion;
        // once through, at its own pace
        if long { REST + (self.lengths[0] / titles.pace.max(1.0)) as f64 } else { READ }
    }

    /// How far the name on its own island has gone, until it was there long enough.
    fn name_at(&self, time: f64) -> Option<f32> {
        // its end gets clear of where it fades
        let room = NAME - 2.0 * NAMED;
        let wide = self.lengths[0];
        let gone = title::once(if wide > room { wide + 18.0 } else { wide }, room, time)?;
        Some(if self.motion { step(gone, 8.0) } else { 0.0 })
    }

    /// What someone always wants to see beside the island.
    fn pinned(&self, l: Lip) -> Option<Second> {
        Some(Second::Always(match l {
            Lip::Nothing => return None,
            Lip::Time => Pinned::Time(now::now().time),
            Lip::Day => Pinned::Day(now::now().day),
            Lip::Weather => Pinned::Weather(self.air_face()?),
            // that of a PC without one is no use, but headphones may have one
            Lip::Battery => match (self.power, self.gadgets.first()) {
                (Some(p), _) => Pinned::Battery(p.percent, p.plugged),
                (None, Some(g)) => Pinned::Battery(g.percent, false),
                (None, None) => return None,
            },
            Lip::Processor => {
                let past = self.meter.past.cpu();
                let last = std::array::from_fn(|i| past[LOOKS - MOMENTS + i]);
                Pinned::Processor(self.meter.now.cpu, last)
            }
            Lip::Memory => Pinned::Memory(self.meter.now.memory),
            Lip::Network => Pinned::Network(self.meter.now.net),
        }))
    }

    /// Only asks Windows while someone sees it.
    fn see_load(&mut self) {
        let beside = [Lip::Processor, Lip::Memory, Lip::Network].iter().any(|l| self.pins(*l));
        let page = self.brain.page_open();
        let home = page == Some(Tab::Home) && self.settings.has_card(Card::Busy);
        if beside || home || page == Some(Tab::Busy) {
            self.meter.look(page == Some(Tab::Busy));
        } else {
            self.meter.rest();
        }
    }

    fn monitor(&self) -> Monitor {
        Monitor { style: self.settings.gauges, large: self.wide }
    }

    fn pins(&self, l: Lip) -> bool {
        self.settings.left == l || self.settings.right == l
    }

    /// What belongs on the islands to the right and left of this one right now.
    fn next_to_it(&self) -> [Option<Second>; 2] {
        let going = || self.second().and_then(|a| self.second_of(&a));
        let ready = matches!(self.updater.status, Status::Ready(_));
        let restart = || ready.then_some(Second::Restart);
        if self.guide.is_some() {
            return [None, None];
        }
        let always = || self.pinned(self.settings.right);
        let next = self.next_beside();
        // near the end it only takes that place for a moment
        let (first, last) = match self.settings.next {
            Upcoming::End => (next, None),
            _ => (None, next),
        };
        let right = self.name_beside().or(first).or_else(going).or_else(restart);
        let right = right.or(last).or_else(always);
        [right, self.pinned(self.settings.left)]
    }

    /// The song after this one, while it's time for that.
    fn next_beside(&self) -> Option<Second> {
        let (title, artist, next, wide) = self.coming.as_ref()?;
        let s = self.listening.song(self.now())?;
        // whoever waits for an answer goes first
        let waits = self.tasks.all().iter().any(|t| t.state == State::Waiting);
        let shows = self.tells_next(s) && !waits && (title, artist) == (&s.title, &s.artist);
        if !shows || self.main() != Some(Going::Song) {
            return None;
        }
        let palette = match self.settings.from {
            From::Cover => next.palette,
            From::Accent => shades(self.accent()),
        };
        Some(Second::Next(Coming { palette, ..next.clone() }, *wide))
    }

    /// Whether it's time to say what comes after a song, on the small island and the
    /// large one alike.
    fn tells_next(&self, s: &Song) -> bool {
        match self.settings.next {
            Upcoming::Never => false,
            Upcoming::End => self.left_of(s).is_some_and(|l| l <= self.settings.soon),
            Upcoming::Always => true,
        }
    }

    /// Seconds until a song ends.
    fn left_of(&self, s: &Song) -> Option<f32> {
        let t = s.timeline.filter(|t| t.length > 0.0)?;
        Some(t.length - s.position(self.now()))
    }

    /// Asks for the song after this one once that's needed, and again near its end, as
    /// the queue may have changed since.
    fn see_next(&mut self) {
        let set = &self.settings;
        let Some(s) = self.listening.song(self.now()).filter(|s| s.playing) else { return };
        if self.sought.1 != s.shuffle {
            self.sought = (0, s.shuffle);
        }
        let near = self.left_of(s).is_some_and(|l| l < set.soon + AHEAD);
        let wanted = match set.next {
            _ if s.repeat == Some(Repeat::One) => 0,
            Upcoming::Never => 0,
            _ if near => 2,
            Upcoming::End => 0,
            Upcoming::Always => 1,
        };
        if wanted > self.sought.0 {
            self.sought.0 = wanted;
            self.scout.after(s, self.order.goes_on(s));
        }
    }

    fn hear_next(&mut self) {
        for news in self.scout.news.try_iter().collect::<Vec<_>>() {
            match news {
                next::News::Stays(why) => {
                    self.scout.link = next::Link::On;
                    self.went(Part::Spotify, false);
                    self.say(why.into(), Icon::Ended(false), Tap::Nothing, None);
                }
                next::News::Link(link) => {
                    let was = std::mem::replace(&mut self.scout.link, link);
                    self.see_link(Ally::Spotify, was, link);
                    if link == next::Link::On {
                        self.sought.0 = 0;
                    }
                }
                next::News::Likes(can) => {
                    if self.scout.likes.replace(can) == Some(false) {
                        self.liking = None;
                    }
                }
                next::News::Heart(title, artist, on) => {
                    if let Some(l) = self.liking_of(&title, &artist) {
                        (l.on, l.can) = (on, on.is_some());
                    }
                }
                next::News::Liked(title, artist, how) => {
                    let seen = is_player(self.view());
                    match how {
                        Ok(on) => {
                            if let Some(l) = self.liking_of(&title, &artist) {
                                l.on = Some(on);
                            }
                            let words = if on {
                                "On your liked songs"
                            } else {
                                "Not on your liked songs any more"
                            };
                            if !seen {
                                self.say(words.into(), Icon::Ended(true), Tap::Nothing, None);
                            }
                        }
                        Err(why) => {
                            // it's asked for again
                            self.liking = None;
                            self.say(why.into(), Icon::Ended(false), Tap::Nothing, None);
                        }
                    }
                }
                next::News::Lists(said) => self.hear_lists(said),
                next::News::Added(said) => {
                    let (words, done) = match said {
                        Ok(name) => (format!("Added to {name}"), true),
                        Err(why) => (why.to_owned(), false),
                    };
                    self.say(words, Icon::Ended(done), Tap::Nothing, None);
                }
                next::News::Next(title, artist, next) => {
                    let s = self.listening.last();
                    if s.is_some_and(|s| (&s.title, &s.artist) == (&title, &artist)) {
                        self.coming = next.map(|n| {
                            let wide = self.canvas.measure_song(&n.title, "")[0];
                            (title, artist, n, wide)
                        });
                    }
                }
            }
        }
    }

    fn liking_of(&mut self, title: &str, artist: &str) -> Option<&mut Liking> {
        self.liking.as_mut().filter(|l| (&*l.title, &*l.artist) == (title, artist))
    }

    /// The heart for the song that plays.
    fn heart(&self) -> Heart {
        let Some(s) = self.listening.last().filter(|s| is_spotify(&s.app)) else {
            return Heart::Gone;
        };
        let linked = self.scout.link == next::Link::On && self.scout.likes == Some(true);
        if !linked || !self.settings.extras.has(Extra::Like) {
            return Heart::Gone;
        }
        let known = self.liking.as_ref().filter(|l| (&l.title, &l.artist) == (&s.title, &s.artist));
        match known {
            Some(Liking { can: false, .. }) => Heart::Gone,
            Some(Liking { on: Some(true), .. }) => Heart::On,
            Some(Liking { on: Some(false), .. }) => Heart::Off,
            _ => Heart::Asks,
        }
    }

    /// Asks whether the song is liked, only while the player is open.
    fn see_heart(&mut self) {
        let open = is_player(self.view());
        let opens = open && !std::mem::replace(&mut self.hearts, open);
        let may = self.scout.link == next::Link::On
            && self.scout.likes != Some(false)
            && self.settings.extras.has(Extra::Like);
        if !open || !may {
            self.hearts = open;
            return;
        }
        let Some(s) = self.listening.last().filter(|s| is_spotify(&s.app)).cloned() else { return };
        match self.liking_of(&s.title, &s.artist) {
            Some(l) if !opens || l.asked.elapsed() < LIKED_FOR => return,
            Some(l) => l.asked = Instant::now(),
            None => {
                self.liking = Some(Liking {
                    title: s.title.clone(),
                    artist: s.artist.clone(),
                    can: true,
                    on: None,
                    asked: Instant::now(),
                });
            }
        }
        self.scout.look(&s);
    }

    /// Likes the song that plays, or takes that back.
    fn like(&mut self) {
        let Some(s) = self.listening.last().cloned() else { return };
        if !is_spotify(&s.app) {
            return self.say(next::NOT.into(), Icon::Ended(false), Tap::Nothing, None);
        }
        let on = self.liking_of(&s.title, &s.artist).and_then(|l| {
            l.on = l.on.map(|on| !on);
            l.on
        });
        self.scout.like(&s, on);
    }

    /// Connects Spotify, or lets go of it. That's with the island's own app there, unless
    /// the number of another was copied, now or before.
    fn link_spotify(&mut self) {
        let likes = self.settings.extras.has(Extra::Like);
        let more = likes && self.scout.likes == Some(false);
        if self.scout.link == next::Link::Waits || self.scout.link == next::Link::On && !more {
            return self.scout.unlink();
        }
        let copied = others::pasted(self.windows.island).map(|c| c.trim().to_owned());
        if let Some(id) = copied.filter(|c| is_client(c) && *c != self.settings.client) {
            self.change(|s| s.client = if id == CLIENT { String::new() } else { id });
        }
        self.open_spotify();
    }

    /// Without a look at what was copied, as a page with a link could have done that.
    fn open_spotify(&mut self) {
        let likes = self.settings.extras.has(Extra::Like);
        let own = Some(self.settings.client.as_str()).filter(|c| !c.is_empty());
        let tint = self.accent();
        self.scout.link(own.unwrap_or(CLIENT), likes, tint);
    }

    fn name_beside(&self) -> Option<Second> {
        let waits = |a: &Going| match a {
            Going::Task(id) => self.tasks.get(id).is_some_and(|t| t.state == State::Waiting),
            _ => false,
        };
        let from = self.named.0.filter(|_| !self.second().is_some_and(|a| waits(&a)))?;
        let gone = self.name_at(self.now() - from)?;
        Some(Second::Name(self.name_of(self.listening.last()?), self.lengths[0], gone))
    }

    /// Whether they may. A look back has colours whatever the player looks like.
    fn flowing(&self, view: View) -> bool {
        if self.is_about(view) {
            return self.motion && self.settings.tones == Colours::Flow;
        }
        let colours = self.settings.colours;
        self.motion && (colours == Colours::Flow || colours == Colours::Off && looks_back(view))
    }

    /// Whether the colours are on the move.
    fn flows(&self, view: View, playing: bool) -> bool {
        let there = is_player(view) || self.guide_shows(view) || (view == View::Song && playing);
        self.flowing(view) && (there || looks_back(view) || self.is_about(view))
    }

    /// Whether the page is about a song, an album or an artist, and has colours.
    fn is_about(&self, view: View) -> bool {
        let is = match view {
            View::Open(places::Page::Stats(_)) => true,
            // a repository has those of its icon
            View::Open(places::Page::Hub(_) | places::Page::Inside(_)) => {
                self.hub_colours().is_some()
            }
            _ => false,
        };
        is && self.settings.tones != Colours::Off
    }

    fn dances(&self, view: View, playing: bool) -> bool {
        let there = view == View::Song
            || is_player(view)
            || self.beside[0] == Some(Second::Song) && self.body.sides()[0].out();
        let small = self.small().of(Thing::Bars).is_some();
        let large = self.settings.corner == Spot::Bars || self.settings.foot == Spot::Bars;
        let instead = self.large && self.verses.is_none();
        let bars = there && self.settings.extras.has(Extra::Bars) && (small || large) || instead;
        let turns = there && self.settings.cover == Shape::Record;
        playing && self.motion && (bars || turns || self.previews())
    }

    /// The settings window shows the song as well.
    fn previews(&self) -> bool {
        self.settings_window.as_ref().is_some_and(SettingsWindow::shows_player)
    }

    /// How far the names that are too long have glided, and in how many seconds
    /// they move again.
    fn slides(&self, song: bool, player: bool) -> ([Option<Slide>; 3], Option<f64>) {
        let mut list = [None; 3];
        let mut next: Option<f64> = None;
        let titles = self.settings.titles;
        let glides = titles.when != When::Never && self.motion;
        let Some(s) = self.listening.last().filter(|_| glides) else {
            return (list, next);
        };
        let quiet = self.listening.quiet_since().map(|q| q - self.song_since);
        let wide = |(left, right): (f32, f32)| right - left;
        let small = song.then(|| self.small().title().map_or(f32::MAX, wide));
        let names = || match self.large {
            true => (large::COVER.left, large::names(self.heart() != Heart::Gone)),
            false => self.layout(s).names(),
        };
        let large = player.then(|| wide(names()));
        for (i, room) in [small, large, large].into_iter().enumerate() {
            if room.is_some_and(|r| self.lengths[i] > r) {
                let (wide, pace, again) = (self.lengths[i], titles.pace, titles.again());
                let ride = Ride { wide, pace, first: REST, again };
                let (slide, soon) = ride.at(self.now() - self.song_since, quiet);
                list[i] = Some(Slide { gone: step(slide.gone, 8.0), ..slide });
                next = [next, soon].into_iter().flatten().reduce(f64::min);
            }
        }
        (list, next)
    }

    /// Listens to the sound and lets the colours flow on.
    fn dance(&mut self, view: View, playing: bool) {
        let (dances, flows) = (self.dances(view, playing), self.flows(view, playing));
        let drifts = self.motion && view == View::Guide(Step::Apps);
        self.hearing.listen(dances);
        if dances {
            self.hear_player();
        }
        if !dances && !flows && !drifts {
            self.last_dance = None;
            return;
        }
        let now = Instant::now();
        // one long gap mustn't make the colours jump
        let dt = self.last_dance.map_or(0.0, |t| (now - t).as_secs_f32().min(0.1));
        self.last_dance = Some(now);
        if drifts {
            self.drift = (self.drift + dt) % 10_000.0;
        }
        if flows {
            self.flowed = (self.flowed + dt * self.settings.speed) % 10_000.0;
        }
        // up to speed and down again like a real one
        let to = if playing { 1.0 } else { 0.0 };
        self.spin += (to - self.spin) * (1.0 - (-dt * 4.0).exp());
        self.spun = (self.spun + dt * self.spin) % 10_000.0;
        if dances {
            self.steps.hear(&self.hearing.pitches(), dt, self.settings.bars.lively);
        }
    }

    /// When the picture changes by itself while nothing moves.
    fn next(&self, view: View, playing: bool) -> Next {
        let now = self.now();
        let mut soonest: Option<f64> = None;
        let mut within = |s: f64| soonest = Some(soonest.map_or(s, |m| m.min(s)).max(0.0));
        let drifts = self.motion && view == View::Guide(Step::Apps);
        if self.dances(view, playing) || self.flows(view, playing) || drifts {
            within(DANCE.as_secs_f64());
        }
        let gone = self.listening.last().map_or(0.0, |s| s.position(now) as f64);
        let to_second = 1.0 - gone.fract() + 0.01;
        if let View::Open(places::Page::Player(l) | places::Page::Large(l)) = view
            && playing
            && l.length.is_some()
        {
            within(if self.settings.performance { to_second } else { PROGRESS.as_secs_f64() });
        }
        if let (true, true, Some(h)) = (playing, self.sings(), self.heard()) {
            let (time, small) = (self.sung_to(), view == View::Song);
            let own = match view {
                View::Song => &h.small,
                View::Open(places::Page::Large(_)) => &h.large,
                _ => &h.player,
            };
            let m = own.words.moment(time);
            let calls = |v: &Arc<Verses>| {
                m.line().is_some_and(|i| (i.saturating_sub(1)..=i).any(|i| v.calls(i, time)))
            };
            if self.motion && self.large && self.verses.as_ref().is_some_and(calls) {
                within(SINGS.as_secs_f64());
            }
            if let Some(s) = h.called(time).and_then(|p| p.next).filter(|_| small) {
                let least = if self.motion { SINGS } else { NAMES }.as_secs_f64();
                within(s.max(least));
            }
            within(m.next.unwrap_or(f64::MAX));
            // a line that's too long is on its way to its end
            if self.motion {
                within(if m.moves { SINGS } else { NAMES }.as_secs_f64());
            }
        }
        let counts = |t| self.small().of(t).is_some();
        if view == View::Song && playing && (counts(Thing::Time) || counts(Thing::Left)) {
            within(to_second);
        }
        if let Some(s) = self.timers.changes_in(now) {
            within(s);
        }
        if let Some(until) = self.brain.shows_until() {
            within(until - now);
        }
        if let Some(s) = self.tour_goes_in() {
            within(s);
        }
        if now < self.dots_until {
            within(self.dots_until - now);
        }
        if matches!(view, View::Call(..) | View::Open(places::Page::Board(_)))
            && let Some(s) = self.voice_changes_in()
        {
            within(s);
        }
        let page = view.tab() == Some(Tab::Going);
        if page || matches!(view, View::Task(_) | View::Call(..)) || self.body.sides()[0].out() {
            within(self.tasks.changes_in(now).unwrap_or(f64::MAX));
        }
        if let Some(s) = self.weather_in() {
            within(s.max(1.0));
        }
        let page = matches!(view, View::Open(places::Page::Nothing | places::Page::Home(_)));
        if page || matches!(view, View::Idle(_)) || self.pins(Lip::Time) || self.pins(Lip::Day) {
            within(now::until_next().as_secs_f64());
        }
        if let Some((_, until)) = self.notice.filter(|(_, until)| now < *until) {
            within(until - now);
        }
        if let Some(s) = self.listening.changes_in(now) {
            within(s);
        }
        if let Some(l) =
            self.listening.song(now).filter(|s| s.playing).and_then(|s| self.left_of(s))
            && self.settings.next != Upcoming::Never
        {
            for at in [self.settings.soon + AHEAD, self.settings.soon] {
                if l > at {
                    within((l - at) as f64 + 0.02);
                }
            }
        }
        if let Some(from) = self.named.0 {
            // it glides, or just stays for a while
            let still = self.lengths[0] <= NAME - 2.0 * NAMED || !self.motion;
            within(if still { READ - (now - from) + 0.01 } else { NAMES.as_secs_f64() }.max(0.02));
        }
        if let Some(t) = self.at_edge.filter(|_| self.handle == Reach::Far) {
            within(slime::RESTS - t.elapsed().as_secs_f64() + 0.01);
        }
        let player = is_player(view);
        if let (_, Some(s)) = self.slides(view == View::Song, player) {
            within(s.max(NAMES.as_secs_f64()));
        }
        if now < self.peeks_until {
            within(self.peeks_until - now);
        }
        if let Some(t) = self.browses {
            within(BROWSES.saturating_sub(t.elapsed()).as_secs_f64() + 0.01);
        }
        soonest.map_or(Next::Whenever, |s| Next::In(Duration::from_secs_f64(s.min(3600.0))))
    }

    /// Seconds since the current view came up.
    fn age(&self) -> f32 {
        let since = self.view_since.elapsed().as_secs_f32();
        let long = if looks_back(self.view) { LOOKED } else { ARRIVED };
        if self.motion && arrives(self.view) && since < long { since } else { 9.0 }
    }

    /// Whether the words of the song are on show.
    fn sings(&self) -> bool {
        match self.view {
            View::Song => self.small().of(Thing::Words).is_some(),
            View::Open(places::Page::Player(l)) => {
                l.corner() == Spot::Words || l.foot() == Spot::Words
            }
            View::Open(places::Page::Large(_)) => self.verses.is_some(),
            _ => false,
        }
    }

    fn moving(&mut self) -> bool {
        self.body.moving()
            || self.fades.all().any(|f| f.moving())
            || self.glides.all().any(|g| g.moving())
            || self.tiles.moving()
            || self.slime.moving()
            || self.hand.is_some()
            || self.age() < LOOKED
            || self.tour_moves()
    }

    fn palette(&self) -> [Colour; 4] {
        let [from, to] = self.palettes;
        std::array::from_fn(|i| mix(from[i], to[i], self.fades.hue.now()))
    }

    /// Lets the colours of a new song take over from those of the last one.
    fn blend_to(&mut self, palette: [Colour; 4]) {
        if palette != self.palettes[1] {
            self.palettes = [self.palette(), palette];
            self.fades.hue.again();
        }
    }

    fn thumb(&self, path: &Path) -> Option<Arc<Picture>> {
        self.thumbs.get(path).cloned().flatten()
    }

    fn find_badge(&mut self) {
        if let Some(app) = self.listening.last().map(|s| s.app.clone()) {
            self.find_icon(app);
        }
    }

    /// Asks for the icon of an app, once for each.
    fn find_icon(&mut self, app: String) {
        // those from GitHub come by themselves
        let web = app.starts_with("https://");
        if !app.is_empty() && !web && !self.icons.contains_key(&app) {
            // more than are ever on show at once, or they'd be asked for over and over
            if self.icons.len() >= 256 {
                self.icons.clear();
            }
            let size = (32.0 * self.screen.scale).round() as i32;
            self.pictures.ask_app(app.clone(), size);
            self.icons.insert(app, None);
        }
    }

    fn icon(&self, app: &str) -> Option<Arc<Picture>> {
        self.icons.get(app).cloned().flatten().or_else(|| self.hub.picture(app))
    }

    /// Asks for the pictures that are about to be seen, and lets go of others.
    fn find_thumbs(&mut self) {
        self.find_logos();
        let shelf = self.fades.views[8].now() > 0.0;
        let note = self.saying.as_ref().and_then(|s| s.file.clone());
        let note = note.filter(|_| self.fades.views[4].now() > 0.0);
        let more = self.wants_thumbs();
        if !shelf && note.is_none() && more.is_empty() {
            return;
        }
        let files = self.shelf.in_sight().iter().filter(|_| shelf).cloned();
        let want: Vec<PathBuf> = files.chain(note).chain(more).collect();
        let size = (64.0 * self.screen.scale).ceil() as i32;
        for path in &want {
            if !self.thumbs.contains_key(path) {
                self.pictures.ask(path.clone(), size);
                self.thumbs.insert(path.clone(), None);
            }
        }
        // a few more than fit, so scrolling back is instant
        if self.thumbs.len() > 24 {
            self.thumbs.retain(|p, _| want.contains(p));
        }
    }

    fn playing(&self, song: bool, player: bool) -> Option<Playing> {
        let (time, icon) = (self.now(), self.settings.extras.has(Extra::Icon));
        // what isn't on show is no reason to draw
        self.listening.last().filter(|_| song || player).map(|s| {
            let length = s.timeline.map_or(0.0, |t| t.length);
            let at = s.position(time);
            // from second to second, so it's drawn less often
            let at = if self.settings.performance { at.floor() + 0.5 } else { at };
            let part = match self.held {
                Some(Hit::Bar(Slider::Progress, part)) if player => part,
                _ if player && length > 0.0 => at / length,
                _ => 0.0,
            };
            let level = self.fades.dancing.now();
            // one moment of it, when nothing should move
            let still = Dance::still();
            let (steps, time) = if self.motion { (&self.steps, time) } else { (&still, 0.4) };
            let (few, many) = self.settings.bars.counts();
            // the place below the buttons is three times as wide
            let many = if self.settings.foot == Spot::Bars { many * 5 / 2 } else { many };
            let turns = self.settings.cover == Shape::Record && self.motion;
            let dance = if song { steps.small(time, level, few) } else { Vec::new() };
            let row = if player { steps.row(time, level, many) } else { Vec::new() };
            let position = if player { part * length } else { s.position(time) }.floor();
            let (left, takes) = s.left(position);
            Playing {
                position,
                left: format!("−{}", clock(left)),
                end: match self.settings.times {
                    Times::Length => clock(length),
                    Times::Left => format!("−{}", clock(left)),
                    Times::Until => format!("until {}", self.clock_in(takes)),
                    Times::Nothing => String::new(),
                },
                part: step(part, 640.0),
                bars: dance.into_iter().map(|b| step(b, 36.0)).collect(),
                wave: row.into_iter().map(|b| step(b, 76.0)).collect(),
                slides: self.slides(song, player).0,
                fresh: self.fades.fresh.now(),
                badge: self.icon(&s.app).filter(|_| icon).map(|picture| {
                    let seen = self.fades.badge.now();
                    Badge { picture, seen }
                }),
                name: self.name_of(s),
                shape: self.settings.cover,
                // it slows down and stops with the music
                turned: if turns {
                    step(self.spun * 33.3 / 60.0 * 360.0 % 360.0, 4.0)
                } else {
                    0.0
                },
                what: s.clone(),
            }
        })
    }

    /// What a song is called on the small island.
    fn name_of(&self, s: &Song) -> String {
        match self.settings.names {
            Names::Both if !s.artist.is_empty() => format!("{} · {}", s.title, s.artist),
            _ => s.title.clone(),
        }
    }

    fn measure_names(&mut self) {
        if let Some(s) = self.listening.last() {
            let small = self.canvas.measure_song(&self.name_of(s), "")[0];
            self.lengths = self.canvas.measure_song(&s.title, &s.artist);
            self.lengths[0] = small;
        }
    }

    fn scene(&self) -> Scene {
        let time = self.now();
        let seen = self.fades.views.map(|f| f.now());
        let [
            _,
            song,
            small,
            level,
            note,
            rang,
            player,
            nothing,
            shelf,
            running,
            clock,
            controls,
            going,
            guide,
            task,
            asks,
            chat,
            idle,
            stats,
            weather,
            home,
            large,
            board,
            call,
            quick,
            wrap,
            hub,
            inside,
            agenda,
            event,
            busy,
            peek,
            slip,
        ] = seen.map(|s| s > 0.0);
        let both = player || large;
        // while the button is down only the thing under it reacts
        let still = |h: Hit| if let Hit::Bar(s, _) = h { Hit::Bar(s, 0.0) } else { h };
        let hover = match self.held {
            Some(h @ Hit::Bar(..)) => Some(still(h)),
            Some(h) => self.hover.filter(|o| *o == h),
            None => self.hover.map(still),
        };
        let sides = self.body.sides();
        let [second, left] = &self.beside;
        let second = second.clone().filter(|_| sides[0].out());
        let left = left.clone().filter(|_| sides[1].out());
        let timer = small || rang || running;
        let from = self.going_from;
        let rows: Vec<_> = if going {
            let all = self.all();
            all.iter().skip(from).take(GOING).filter_map(|a| self.going(a)).collect()
        } else {
            Vec::new()
        };
        let beside = second == Some(Second::Song);
        let row = rows.iter().any(|g| g.what == Second::Song);
        let set = &self.settings;
        let tint = self.fades.tint.now();
        Scene {
            extras: self.settings.extras,
            heart: if both { self.heart() } else { Heart::Gone },
            bars: set.bars,
            accent: self.accent(),
            pair: set.pair,
            shift: self.body.shift(self.screen.edge) * self.glides.centred.now(),
            words: self.voices(false).filter(|_| song || player).unwrap_or_default(),
            small: self.brain.small,
            player: Layout::of(None, false, set, true),
            bare: set.tabs == Tabs::Hidden,
            handle: self.glides.handle.each_ref().map(|g| g.now()).into(),
            load: self.glides.load.each_ref().map(|g| g.now()).into(),
            bent: {
                let edge = self.screen.edge;
                let room = SPREAD[edge.sideways() as usize];
                self.slime.splash(edge.hung(self.body.now()), room)
            },
            level: self.level,
            own: self.own.filter(|_| level || both).and_then(|i| self.face(i)),
            pose: self.body.now(),
            art: self.body.art(),
            sides,
            moving: self.body.moving(),
            view: self.view,
            seen,
            age: self.age(),
            flow: (tint > 0.0).then(|| Flow {
                colours: self.palette(),
                time: if self.flowing(self.view) { self.flowed } else { STILL },
                strength: self.glides.strong.now(),
                waves: set.waves,
                turned: self.glides.black.now(),
                then: None,
            }),
            tint,
            playing: self.playing(song || beside || row || home, both),
            large: self.large_face().filter(|_| large),
            timer: self.timer().or(self.old_timer.as_ref()).filter(|_| timer).map(|t| t.face(time)),
            timers: if running {
                let others = self.timers.others().into_iter();
                others.filter_map(|id| Some(self.timers.get(id)?.face(time))).collect()
            } else {
                Vec::new()
            },
            task: self.task.clone().filter(|_| task),
            task_by: self.emblem(self.task.as_ref().and_then(|t| t.logo.as_ref())).filter(|_| task),
            second,
            left,
            home: home.then(|| self.home_face()),
            busy: busy.then(|| BusyFace {
                size: self.monitor(),
                load: self.meter.now,
                past: self.meter.past.clone(),
                close: self.meter.close.clone(),
            }),
            board: board.then(|| self.board_face()),
            hub: hub.then(|| self.hub_face()),
            inside: if inside { self.inside_face() } else { None },
            agenda: agenda.then(|| self.agenda_face()),
            event: if event { self.event_face() } else { None },
            peek: if peek { self.peek_face() } else { None },
            slip: slip.then(|| self.slip_face()),
            wrap: if wrap { self.wrap_face().or_else(|| self.old_wrap.clone()) } else { None },
            call: call.then(|| self.call_face()).flatten(),
            quick: self.quick_face().or_else(|| self.old_bar.clone()).filter(|_| quick),
            count: if going { self.all().len() } else { 0 },
            going: rows,
            closed: self.tasks.closed().first().map(|t| t.name(self.settings.said).into()),
            misses: self.misses(),
            chat: self
                .chat_face
                .clone()
                .filter(|_| chat)
                .map(|c| ChatFace { scrolled: self.glides.line.now(), ..c }),
            stats: self.looked.last().filter(|_| stats).map(|l| StatsFace {
                size: places::Stats { from: self.glides.page.now(), ..l.size() },
                sheet: l.sheet.clone().flatten(),
                picture: l.picture.clone(),
                soft: l.soft.clone(),
                faded: l.faded.clone(),
                icons: l.icons.clone(),
                looks: l.sheet.is_none(),
            }),
            weather: weather.then(|| self.weather_face(self.place)),
            sky: self.sky().filter(|_| idle),
            pulled: self.glides.pulled.now(),
            turn: Turn { from: self.turned, left: 1.0 - self.glides.turn.now() },
            acts: {
                let seen = self.fades.acts.now();
                let count = if seen > 0.0 { self.acts().len() } else { 0 };
                (count, if count > 0 { self.glides.act.now() } else { 0.0 }, seen)
            },
            asked_by: self
                .emblem(self.asked.as_ref().and_then(|a| a.question.logo.as_ref()))
                .filter(|_| asks),
            asked: self.asked.clone().filter(|_| asks),
            volume: self.volume.filter(|_| level || both || controls),
            light: self.light.percent().filter(|_| level || controls),
            note: self.saying.as_ref().filter(|_| note).map(|s| {
                let mut note = s.note.clone();
                if let (Icon::Photo(p), Some(file)) = (&mut note.icon, &s.file) {
                    *p = self.thumb(file);
                }
                note.by = self.emblem(s.logo.as_ref());
                note
            }),
            shelf: shelf.then(|| ShelfFace {
                panes: self.panes(),
                files: self
                    .shelf
                    .in_sight()
                    .iter()
                    .map(|p| File { name: shelf::name(p), picture: self.thumb(p) })
                    .collect(),
                count: self.shelf.len(),
                dropping: self.dropping,
            }),
            clock: clock.then(|| ClockFace {
                typed: self.typing.as_ref().map(|t| t.text.face()),
                wrong: self.typing.as_ref().is_some_and(|t| t.wrong),
                presets: set.timers.iter().copied().take(PRESETS).collect(),
                back: !self.timers.is_empty(),
            }),
            controls: controls.then(|| Controls {
                microphone: self.sound.as_ref().and_then(Sound::microphone_muted).map(|muted| {
                    (muted, self.privacy.live().microphone.as_ref().map(|u| u.name.clone()))
                }),
                awake: self.awake,
                outputs: self.output_faces(),
                apps: (0..self.signals().apps).filter_map(|i| self.face(i)).collect(),
                batteries: self.gadgets.iter().map(|g| (g.name.clone(), g.percent)).collect(),
            }),
            now: (idle && self.ticks() || nothing || home).then(now::now),
            ticks: self.ticks(),
            ring: self.ring(),
            tour: self.tour_face(),
            guide: guide.then(|| Guide {
                step: self.guide_step,
                dot: self.glides.step.now(),
                look: set.look,
                colours: self.glides.colours.now(),
                levels: [set.strength, (set.speed / FASTEST).min(1.0), set.waves],
                switches: self.glides.switches.map(|g| g.now()),
                links: self.link_faces(),
                drift: if self.guide_step == Step::Apps { self.drift } else { 0.0 },
            }),
            tab: self.glides.tab.now(),
            strip: self.glides.strip.now(),
            big: self.glides.big.now(),
            bigs: self.brain.big,
            dots: self.fades.dots.map(|f| f.now()),
            hover,
            pressed: self.held.is_some(),
        }
    }

    /// Which of the guide's apps are connected.
    fn links_on(&self) -> [bool; LINKS] {
        let s = &self.settings;
        let [claude, codex, _] = self.links.map(|l| l == Link::On && s.commands);
        [claude, codex, s.apps.who == Who::All, s.commands]
    }

    fn link_faces(&self) -> [LinkFace; LINKS] {
        let on = self.links_on();
        let agent = |i: usize| match self.links[i] {
            Link::Missing => "Not on this PC",
            Link::Broken => "Can’t read its settings",
            _ if !on[i] => "Shows whose turn it is",
            _ if i == 1 => "Now allow it with /hooks",
            _ => "Asks and tells you here",
        };
        let browsers = if on[2] { "Their songs show up" } else { "Their songs stay out" };
        let terminal = if on[3] { "Try: island run npm test" } else { "Can’t show anything" };
        let names = ["Claude Code", "Codex", "Browsers", "Terminal"];
        let abouts = [agent(0), agent(1), browsers, terminal];
        std::array::from_fn(|i| LinkFace {
            name: names[i],
            about: abouts[i],
            on: self.glides.links[i].now(),
            can: self.links[..2].get(i).is_none_or(|l| !matches!(l, Link::Missing | Link::Broken)),
        })
    }

    /// Remembers what's in the middle and beside it, for when that goes.
    fn see_beside(&mut self) {
        for (i, new) in self.next_to_it().into_iter().enumerate() {
            if new.is_some() || !self.body.sides()[i].out() {
                self.beside[i] = new;
            }
        }
        if let Some(Going::Task(id)) = self.main()
            && !self.see_call_face(&id)
            && let Some(t) = self.tasks.get(&id)
        {
            self.task = Some(t.face(self.now()));
        }
        let most = self.all().len().saturating_sub(GOING);
        self.going_from = self.going_from.min(most);
    }

    fn paint(&mut self) -> Result<()> {
        let scene = self.scene();
        if self.drawn.as_ref() != Some(&scene) {
            self.canvas.paint(&scene, &self.windows)?;
            self.drawn = Some(scene);
        }
        Ok(())
    }

    /// The middle of the first island along its edge, once nothing moves.
    fn middle(&self) -> f32 {
        self.screen.middle() + self.body.shift_target(self.screen.edge) * self.glides.centred.to()
    }

    fn follow_pointer(&mut self) {
        if self.away {
            return;
        }
        // there's no pointer to find on the lock screen
        let Some((px, py)) = screens::pointer() else { return };
        let (edge, scale) = (self.screen.edge, self.screen.scale);
        let units = |v: i32| v as f32 / scale;
        let (along, deep) = self.screen.hung(px, py);
        let along = along - self.middle();
        // measured to where the shape is going, so its own movement can't confuse it
        let target = self.body.target();
        let mut d = distance(edge.hung(target), 0.0, 0.0, along, deep);
        for (side, sign) in self.body.sides_target().into_iter().zip([1.0, -1.0]) {
            if side.out() {
                let p = edge.hung(side.pose(target));
                d = d.min(distance(p, sign * side.x, 0.0, along, deep));
            }
        }
        // the handle hangs below it, and leads nowhere else
        self.at_edge = (d <= 0.0 && near_handle(edge.hung(target), deep))
            .then(|| self.at_edge.unwrap_or_else(Instant::now));
        self.handle = self.reaches(along, deep);
        let (x, y) = edge.turn(target, (along, deep));
        if self.handle == Reach::On {
            d = 0.0;
        }
        super::draw::window::pulls(self.handle == Reach::On, edge.sideways());
        // neither a drag nor typing closes anything, nor does its own menu
        let holds = self.held.is_some() || self.pull.is_some() || self.hand.is_some();
        let busy = holds || self.typing.is_some() || self.menu.is_some() || self.keys.is_some();
        let busy = busy || self.tour_holds();
        // what's big stays for as long as someone likes, if they opened it
        let (big, off) = (self.closes(), d > 0.0);
        let busy = match big {
            None | Some((Closes::Pointer, _)) => {
                self.big_since = None;
                busy
            }
            Some((Closes::Never, _)) => true,
            Some((Closes::Click, _)) => {
                // one that began before doesn't count, nor does one on the island
                let presses = presses();
                let was = self.big_since.replace((0.0, presses)).is_none_or(|b| b.1);
                if presses && !was && off && !holds && self.menu.is_none() {
                    self.brain.close();
                }
                true
            }
            Some((Closes::Timer, long)) => {
                let now = self.now();
                let uses = !off || holds || self.typing.is_some() || self.menu.is_some();
                let since = self.big_since.filter(|_| !uses).map_or(now, |b| b.0);
                self.big_since = Some((since, false));
                let stays = uses || now - since < long as f64;
                if !stays {
                    // a pointer that lies still doesn't leave, but the time is up
                    self.brain.close();
                }
                stays
            }
        };
        let click = matches!(big, Some((Closes::Click, _)));
        let shows = self.brain.shows_until().is_some_and(|t| self.now() >= t);
        self.pointer_close = d < REACH * 2.0 || self.brain.waiting() || holds || shows || click;
        self.pointer_close |= self.tours();
        self.point_at_tour(x, y);
        self.over = d <= 0.0;
        self.near = d <= NEAR;
        // what's below can still be used, so it gets out of the way
        if self.brain.shows_until().is_none() || self.settings_window.is_none() {
            self.lies_over = false;
        } else if self.lies_over && d <= NEAR {
            self.brain.close();
        }
        super::draw::window::lets_through(self.lies_over);
        if !self.lies_over {
            self.brain.pointer(d, busy, edge.steady((along, deep)), self.now());
        } else if self.brain.shows_until().is_some_and(|t| self.now() >= t) {
            self.brain.close();
        }
        let (x, y) = (x + target.width / 2.0, y - target.gap);
        if self.held.is_none() && self.hand.is_none() {
            let page = match self.view() {
                View::Open(_) if self.brain.big != Big::No => large::HIGH,
                View::Open(page) => page.height(),
                _ => 0.0,
            };
            self.brain.reach_for_tabs(y, page);
        }
        self.spot = (x, y);
        self.hover = self.find(x, y);
        if let Some(k) = &mut self.keys {
            // the arrows had it until the pointer moves
            if k.pointer != (px, py) {
                (k.pointer, k.at) = ((px, py), None);
            }
            self.hover = k.at.or(self.hover);
        }
        let (at, top) = self.hung_at((px, py));
        self.follow_pull(at, top);
        if self.follow_hand(at, top) {
            return;
        }
        match self.held {
            Some(Hit::Bar(slider, _)) => {
                if let Some(track) = places::track(self.view(), slider) {
                    let x = self.fit(self.view()).map_or(x, |f| f.back(x, y).0);
                    let part = track.along(x);
                    self.held = Some(Hit::Bar(slider, part));
                    self.slide(slider, part);
                }
            }
            Some(Hit::Button(b @ (Button::Tile(_) | Button::All | Button::Row(_)))) => {
                let far = units(px - self.held_at.0).hypot(units(py - self.held_at.1));
                if far > DRAG {
                    self.drag(b);
                }
            }
            Some(Hit::Button(Button::Card(i))) => {
                let far = units(px - self.held_at.0).hypot(units(py - self.held_at.1));
                self.carry_tile(i, far > DRAG);
            }
            _ => {}
        }
    }

    /// How many pixels along the edge a point is, and how far below it.
    fn hung_at(&self, (x, y): (i32, i32)) -> (i32, f32) {
        let (along, deep) = self.screen.hung(x, y);
        ((along * self.screen.scale).round() as i32, deep)
    }

    /// The content comes along, until it's far enough for the next one.
    fn follow_pull(&mut self, x: i32, top: f32) {
        let scale = self.screen.scale;
        let down = |p: &Pull| pulled_down((x - p.from) as f32 / scale, top - p.top);
        if self.settings.hides && self.pull.as_ref().is_some_and(down) {
            (self.pull, self.hand) = (None, None);
            self.glides.pulled.aim(0.0);
            self.slime.let_go();
            self.tuck_in(false);
        }
        let Some(p) = &mut self.pull else { return };
        let units = |by: i32| by as f32 / self.screen.scale;
        p.far |= units(x - p.from).abs() > DRAG;
        let gone = units(x - p.start);
        if !p.far || !self.settings.swipe {
            return;
        }
        if gone.abs() > PULL {
            p.start = x;
            // pulled to the left, the next one comes from the right
            self.turn(if gone < 0.0 { 1 } else { -1 });
        } else if self.acts().len() > 1 && !self.glides.turn.moving() {
            self.glides.pulled.aim(stage::follows(gone));
            self.glides.pulled.jump();
        }
    }

    /// Whether it can be taken hold of here and thrown away, and what isn't in the
    /// way of that.
    fn can_throw(&self, hit: Option<Hit>) -> bool {
        // by its lower edge, or where there's nothing else
        let free = matches!(hit, None | Some(Hit::Button(Button::Tab(_))));
        let view = match self.view() {
            View::Open(_) => free,
            View::Song
            | View::Timer
            | View::Task(_)
            | View::Call(..)
            | View::Rest
            | View::Idle(_) => true,
            _ => false,
        };
        view && self.settings.throws && !self.slime.is_off()
    }

    /// `x` counts from its middle, and `y` from the edge.
    fn reaches(&self, x: f32, y: f32) -> Reach {
        let p = self.screen.edge.hung(self.body.target());
        let rests = |t: Instant| t.elapsed().as_secs_f64() >= slime::RESTS;
        if self.hand.is_some() {
            Reach::On
        } else if !self.can_throw(None) || self.held.is_some() || self.dropping {
            Reach::Far
        } else if self.handle != Reach::Far && on_handle(p, x, y) {
            Reach::On
        } else if self.at_edge.is_some_and(|t| self.handle != Reach::Far || rests(t)) {
            Reach::Near
        } else {
            Reach::Far
        }
    }

    /// It gives way to the hand that holds it. True once it was thrown.
    fn follow_hand(&mut self, x: i32, top: f32) -> bool {
        let Some((mut hand, at)) = self.hand else { return false };
        let now = Instant::now();
        let high = self.high();
        hand.follow(top, (now - at).as_secs_f32());
        self.hand = Some((hand, now));
        let up = hand.up();
        // a tab that's dragged isn't clicked
        if up.abs() > DRAG {
            self.held = None;
        }
        let aside = self.pull.as_ref().map_or(0, |p| x - p.from) as f32 / self.screen.scale;
        if up.abs() < 2.0 * aside.abs() {
            self.slime.hold(0.0);
            return false;
        }
        if hand.tips(high) {
            self.throw(hand.force());
            return true;
        }
        self.slime.hold(hand.pushes(high));
        false
    }

    /// How far down it reaches.
    fn high(&self) -> f32 {
        let p = self.screen.edge.hung(self.body.target());
        (p.gap + p.height).max(1.0)
    }

    /// Against the edge with it, where it stays until the pointer rests there.
    fn throw(&mut self, force: f32) {
        (self.pull, self.hand, self.held, self.hover) = (None, None, None, None);
        self.glides.pulled.aim(0.0);
        // whatever it had to say was seen
        (self.hint_until, self.calls_until, self.peeks_until) = (None, 0.0, 0.0);
        (self.notice, self.cut_off) = (None, None);
        self.stop_typing();
        self.let_keys_go();
        self.tuck.put_away();
        (self.thrown, self.handle) = (true, Reach::Far);
        super::draw::window::pulls(false, false);
        if self.motion {
            self.slime.splat((self.now() * 7.3 % std::f64::consts::TAU) as f32, force);
        } else {
            self.slime.jump();
        }
        self.brain.forget();
    }

    /// While the bar is dragged.
    fn slide(&mut self, slider: Slider, part: f32) {
        match slider {
            Slider::Progress | Slider::Voice(_) => {} // once it's let go
            Slider::Volume if self.own_here() => self.set_voice(self.own, Loud::To(part)),
            Slider::Volume => self.set_volume(part),
            Slider::Own => {
                self.set_voice(self.own, Loud::To(part));
                self.show_level(Slider::Own);
            }
            Slider::App(i) => self.set_voice(Some(i), Loud::To(part)),
            Slider::Light => {
                self.light.set((part * 100.0).round() as u8);
                self.show_level(Slider::Light);
            }
            Slider::Strength => self.settings.strength = part,
            Slider::Speed => self.settings.speed = part * FASTEST,
            Slider::Waves => self.settings.waves = part,
        }
    }

    /// Takes files off the shelf and to wherever they're dropped.
    fn drag(&mut self, what: Button) {
        if let Button::Row(i) = what {
            // these stay in their folder, so it's always a copy or a link
            if let Some(file) = self.file_in(i) {
                self.held = None;
                carry::give(self.windows.island, &[file]);
            }
            return;
        }
        self.held = None;
        let files = match what {
            Button::Tile(i) => self.shelf.get(i).cloned().into_iter().collect(),
            _ => self.shelf.all().to_vec(),
        };
        if !files.is_empty() && carry::give(self.windows.island, &files) {
            files.iter().for_each(|f| self.shelf.remove(f));
            self.store.write_shelf(&self.shelf);
        }
    }

    /// What's at a point and can be clicked, measured from the island's top
    /// left corner.
    fn find(&self, x: f32, y: f32) -> Option<Hit> {
        let view = self.view();
        let on = |b: Button, a: places::Area| a.holds(x, y, 0.0).then_some(Hit::Button(b));
        let hit = if self.brain.big == Big::No {
            None
        } else if let View::Open(places::Page::Large(_)) = view {
            self.find_tab(on)
        } else {
            on(Button::Smaller, places::SMALLER).or_else(|| self.find_tab(on))
        };
        if hit.is_some() {
            return hit;
        }
        let ((x, y), fits) = match self.fit(view) {
            Some(f) => (f.back(x, y), true),
            None => ((x, y), false),
        };
        let hit = places::hit(view, x, y).or_else(|| self.find_words_at(view, x, y));
        let hit = hit.or_else(|| self.find_block(view, x, y));
        // they are elsewhere there
        let hit = hit.filter(|h| !(fits && matches!(h, Hit::Button(Button::Tab(_)))));
        hit.filter(|h| self.can(*h))
    }

    /// One of the tabs below the big island.
    fn find_tab(&self, on: impl Fn(Button, places::Area) -> Option<Hit>) -> Option<Hit> {
        let open = self.view().tab().filter(|_| self.brain.big == Big::Island)?;
        Tab::all().find_map(|t| on(Button::Tab(t), places::big_tab(t, open)?))
    }

    /// Whether the player lets that be used.
    fn can(&self, hit: Hit) -> bool {
        let View::Open(places::Page::Player(_) | places::Page::Large(_)) = self.view() else {
            return true;
        };
        let Some(song) = self.listening.last() else { return false };
        match hit {
            Hit::Button(Button::Previous) => song.previous,
            Hit::Button(Button::Toggle) => song.toggle,
            Hit::Button(Button::Next | Button::Then) => song.next,
            Hit::Button(Button::Line(_)) => song.timeline.is_some_and(|t| t.seekable),
            Hit::Button(Button::Shuffle) => song.shuffle.is_some(),
            Hit::Button(Button::Repeat) => song.repeat.is_some(),
            Hit::Button(Button::Like) => self.heart() != Heart::Asks,
            Hit::Button(Button::Cover) => !song.app.is_empty(),
            Hit::Bar(Slider::Progress, _) => song.timeline.is_some_and(|t| t.seekable),
            _ => true,
        }
    }

    /// The same for a point in the window, in pixels.
    fn find_pixel(&self, x: i32, y: i32) -> Option<Hit> {
        let target = self.body.target();
        let (x, y) = self.screen.edge.turn(target, self.canvas.hung(x, y));
        self.find(x + target.width / 2.0, y - target.gap)
    }

    fn press(&mut self, x: i32, y: i32) {
        let view = self.view();
        let hit = self.find_pixel(x, y).filter(|_| self.handle != Reach::On);
        let (target, edge) = (self.body.target(), self.screen.edge);
        let (past, deep) = self.canvas.hung(x, y);
        let (x, y) = edge.turn(target, (past, deep));
        if self.press_tour(x, y) {
            return;
        }
        let mut sides = self.body.sides_target().into_iter().zip([1.0, -1.0]);
        let beside = sides.position(|(s, sign)| {
            let half = edge.hung(s.pose(target)).width / 2.0;
            s.out() && (past - sign * s.x).abs() <= half
        });
        self.held_at = screens::pointer().unwrap_or_default();
        self.hand = None;
        if self.can_throw(hit) {
            let (_, top) = self.hung_at(self.held_at);
            self.hand = Some((Hand::new(top), Instant::now()));
        }
        match view {
            View::Open(_)
                if matches!(hit, Some(Hit::Button(Button::Reply(_))))
                    && self.asked_at.elapsed() < TOO_SOON => {}
            // a click that just misses a button shouldn't close anything
            View::Open(_) | View::Rang | View::Guide(_) | View::Quick(_) => self.held = hit,
            View::Level(_) | View::Call(..) if hit.is_some() => self.held = hit,
            View::Asks(_) | View::Note(_) if self.asked_at.elapsed() < TOO_SOON => {}
            View::Asks(_) => self.held = hit,
            View::Note(_) => {
                self.notice = None;
                match self.saying.as_ref().map(|s| s.tap.clone()) {
                    Some(Tap::Open(Tab::Shelf)) => self.open_pane(places::Pane::Files),
                    Some(Tap::Open(tab)) => self.open(tab),
                    Some(Tap::Notes) => self.open_pane(places::Pane::Notes),
                    Some(Tap::Missed) => {
                        self.chat = None;
                        self.open(Tab::Going);
                        self.more.told_by.looks = true;
                    }
                    Some(Tap::Copied) => self.open_pane(places::Pane::Copied),
                    Some(Tap::Wrap(span)) => self.open_wrap(Some(span)),
                    Some(Tap::Loads) => self.open_pane(places::Pane::Loads),
                    Some(Tap::Behind(part)) => self.hide_browser(&part),
                    Some(Tap::Link(link)) => others::open(&link),
                    Some(Tap::App(app)) => others::open_app(&app),
                    Some(Tap::Folder(file)) if file.exists() => others::show_in_folder(&file),
                    Some(Tap::Folder(_)) => {}
                    Some(Tap::Update) => self.get_update(),
                    Some(Tap::Mend(who, again)) => {
                        if let Err(e) = self.mend(who, again) {
                            super::tell(&format!("Couldn’t open the settings.\n\n{e}"));
                        }
                    }
                    Some(Tap::Task(id)) => self.go_to(Going::Task(id)),
                    Some(Tap::Nothing) | None => {}
                }
            }
            _ => {
                let (from, top) = self.hung_at(self.held_at);
                // the microphone of a call is a button of its own
                let lip = self.body.sides_target()[0];
                let talks = beside == Some(0)
                    && matches!(self.beside[0], Some(Second::Call(_)))
                    && (TALKS.0..TALKS.1).contains(&(x - edge.beside(target, lip, 1.0).left));
                self.pull = Some(Pull { from, start: from, top, far: false, beside, talks });
            }
        }
        // a quick click is over before the next look at the pointer
        if let Some(Hit::Bar(slider, part)) = self.held {
            self.slide(slider, part);
        }
        self.windows.show(); // back above anything that got on top
    }

    fn open(&mut self, tab: Tab) {
        crash::detail(|| format!("opens {tab:?}"));
        if tab == Tab::Shelf {
            self.tidy();
        }
        match tab {
            Tab::Controls if self.settings.mixer => self.hear_apps(true),
            Tab::Music if self.settings.own_volume => self.hear_apps(false),
            _ => {}
        }
        if !self.brain.is_open() {
            self.widen(self.settings.big);
            // the one that was on the small island
            if tab == Tab::Clock
                && let Some(Going::Timer(id)) = self.main()
                && !self.timers.has_pick()
            {
                self.timers.pick(Some(id));
            }
        }
        self.brain.open(tab);
        self.line_up();
    }

    /// Looks up how loud each app is.
    fn hear_apps(&mut self, fresh: bool) {
        if let Some(s) = &mut self.sound {
            s.find_voices(fresh);
        }
        self.voices_at = Some(Instant::now());
        self.see_voices();
        let shown = self.voices.iter().take(APPS).map(|v| v.path.clone());
        let own = self.own.and_then(|i| self.voices.get(i)).map(|v| v.path.clone());
        for path in shown.chain(own).collect::<Vec<_>>() {
            self.find_icon(path);
        }
    }

    fn see_voices(&mut self) {
        let list = self.sound.iter().flat_map(|s| &s.voices);
        if self.settings.slider && list.clone().any(|v| spotify::is_spotify(&v.path)) {
            self.spotify.look();
        }
        let level = |v: &sound::Voice| {
            let volume = v.volume().unwrap_or_default();
            let percent = self.slider(v).map(|l| (l * 100.0).round() as u8);
            Volume { percent: percent.unwrap_or(volume.percent), ..volume }
        };
        self.voices = list
            .map(|v| Voice { path: v.path.clone(), name: v.name.clone(), volume: level(v) })
            .collect();
        let app = self.listening.last().filter(|_| self.settings.own_volume).map(|s| &s.app);
        self.own = app.and_then(|app| self.voices.iter().position(|v| apps::plays(app, &v.path)));
    }

    /// Where the slider in its own window is, if that's the one to move.
    fn slider(&self, v: &sound::Voice) -> Option<f32> {
        let is = self.settings.slider && spotify::is_spotify(&v.path);
        self.spotify.level().filter(|_| is)
    }

    /// Changes the volume of one app.
    fn set_voice(&mut self, i: Option<usize>, how: Loud) {
        let Some(v) = i.and_then(|i| self.sound.as_ref()?.voices.get(i)) else { return };
        let own = self.slider(v).is_some();
        match how {
            Loud::Mute => v.mute(!v.volume().is_some_and(|v| v.muted)),
            _ if own => v.mute(false),
            Loud::To(part) => v.set(part),
            Loud::By(notches) => v.change(notches * NOTCH),
        }
        match how {
            Loud::To(part) if own => self.spotify.set(part),
            Loud::By(notches) if own => self.spotify.change(notches),
            _ => {}
        }
        self.see_voices();
    }

    fn face(&self, i: usize) -> Option<AppFace> {
        let v = self.voices.get(i)?;
        Some(AppFace { name: v.name.clone(), picture: self.icon(&v.path), volume: v.volume })
    }

    /// The volume next to the song is that of the app that plays.
    fn own_here(&self) -> bool {
        self.own.is_some() && is_player(self.view())
    }

    /// Forgets files that were moved or deleted since.
    fn tidy(&mut self) {
        // asking another computer can take forever, so its files get to stay
        let there = |p: &Path| p.to_string_lossy().starts_with(r"\\") || p.exists();
        if self.shelf.tidy(there) {
            self.store.write_shelf(&self.shelf);
        }
    }

    fn release(&mut self, x: i32, y: i32) {
        let over = self.find_pixel(x, y);
        // the last look at the pointer can be a while ago
        let at = screens::pointer().unwrap_or(self.held_at);
        let (along, top) = self.hung_at(at);
        if self.hand.is_some() && self.follow_hand(along, top) {
            return;
        }
        let mut shoved = false;
        if let Some((hand, _)) = self.hand.take() {
            let aside = self.pull.as_ref().map_or(0, |p| along - p.from) as f32;
            let aside = aside.abs() / self.screen.scale;
            if hand.throws(self.high()) && hand.up() >= 2.0 * aside {
                self.throw(hand.force());
                return;
            }
            shoved = hand.up().abs() > DRAG && hand.up().abs() > aside;
            self.slime.let_go();
        }
        if let Some(p) = self.pull.take() {
            // the last look at the pointer can be a while ago
            let moved = screens::pointer().map_or(0, |at| self.hung_at(at).0 - p.from) as f32;
            let far = p.far || moved.abs() / self.screen.scale > DRAG;
            self.glides.pulled.aim(0.0);
            let beside = p.beside.and_then(|i| self.beside[i].clone());
            let going = p.beside == Some(0) && self.named.0.is_none();
            match self.second().filter(|_| going) {
                _ if shoved || far && self.settings.swipe => {}
                _ if p.talks => self.click(Button::Microphone),
                _ if matches!(beside, Some(Second::Call(_))) => self.go_to_call(),
                _ if beside == Some(Second::Restart) => self.get_update(),
                _ if matches!(beside, Some(Second::Next(..))) => self.click(Button::Next),
                _ if let Some(Second::Always(what)) = beside => {
                    let tab = match what {
                        Pinned::Time(_) | Pinned::Day(_) => Tab::Clock,
                        Pinned::Weather(_) => Tab::Weather,
                        Pinned::Battery(..) => Tab::Controls,
                        Pinned::Processor(..) | Pinned::Memory(_) | Pinned::Network(_) => Tab::Busy,
                    };
                    if tab == Tab::Weather {
                        self.place = 0; // the one it shows
                    }
                    self.open(tab);
                }
                Some(second) => self.unfold(second),
                None => match self.main() {
                    Some(main) => self.unfold(main),
                    None => self.open(self.signals().first()),
                },
            }
        }
        if self.put_tile_down() {
            self.held = None;
            return;
        }
        match self.held.take() {
            Some(Hit::Button(b)) if over == Some(Hit::Button(b)) => self.click(b),
            Some(Hit::Bar(Slider::Progress, part)) => {
                if let Some(to) = self.listening.seek(part, self.now()) {
                    self.media.ask(Ask::Seek(to));
                }
            }
            Some(Hit::Bar(Slider::Voice(i), part)) => {
                if let Some(v) = self.voice_in(i) {
                    self.play_from(v, part);
                }
            }
            Some(Hit::Bar(Slider::Strength | Slider::Speed | Slider::Waves, _)) => self.save(),
            _ => {}
        }
    }

    fn click(&mut self, b: Button) {
        crash::detail(|| format!("clicked {b:?}"));
        if self.click_slip(b)
            || self.click_peek(b)
            || self.click_agenda(b)
            || self.click_more(b)
            || self.click_hub(b)
        {
            return;
        }
        let now = self.now();
        match b {
            Button::Previous => self.media.ask(Ask::Previous),
            Button::Toggle => self.toggle(),
            Button::Times => {
                self.settings.times = self.settings.times.next();
                self.save();
            }
            Button::Next => self.media.ask(Ask::Next),
            Button::Shuffle => {
                if let Some(on) = self.listening.shuffle(now) {
                    self.media.ask(Ask::Shuffle(on));
                }
            }
            Button::Repeat => {
                if let Some(how) = self.listening.repeat(now) {
                    self.media.ask(Ask::Repeat(how));
                }
            }
            Button::Like => self.like(),
            Button::Playlists => _ = self.ask_playlist(),
            Button::Genius => {
                if let Some(s) = self.listening.last() {
                    others::show_on_genius(&s.title, &s.artist);
                }
            }
            Button::Stats => {
                if let Some(s) = self.listening.last() {
                    let length = s.timeline.map_or(0.0, |t| t.length as f64);
                    let (title, artist) = (s.title.clone(), s.artist.clone());
                    self.look_up(Goal::Playing { title, artist, length });
                }
            }
            Button::Larger => self.widen(true),
            Button::Smaller => self.shrink(),
            Button::Then => self.media.ask(Ask::Next),
            Button::Line(i) => {
                let at = self.heard().and_then(|h| h.large.words.lines.get(i)).map(|l| l.at);
                let length = self.listening.last().and_then(|s| s.timeline).map(|t| t.length);
                if let (Some(at), Some(length)) = (at, length.filter(|l| *l > 0.0)) {
                    let to = (at as f32 - self.early()).clamp(0.0, length);
                    if let Some(to) = self.listening.seek(to / length, now) {
                        self.media.ask(Ask::Seek(to));
                    }
                    self.stop_browsing();
                }
            }
            Button::Before | Button::Tab(Tab::Clock) if self.adds => self.stop_adding(),
            Button::Before => self.look_back(),
            Button::Leave => {
                self.looked.clear();
                self.turn_page();
            }
            Button::Turn(next) => self.go_place(next),
            Button::Forecasts => others::open(SITE),
            Button::Allow => others::open(LOCATION),
            Button::Town => {
                if let Err(e) = self.show_settings(Section::Weather) {
                    super::tell(&format!("Couldn’t open the settings.\n\n{e}"));
                }
            }
            Button::By | Button::Entry(_) | Button::Source(_) => {
                let Some(sheet) = self.looked.last().and_then(|l| l.sheet.clone().flatten()) else {
                    return;
                };
                let entry = match b {
                    Button::By => sheet.by.as_ref(),
                    Button::Entry(i) => sheet.entries().nth(i),
                    _ => None,
                };
                if let Some(e) = entry {
                    self.look_up(e.to.clone());
                } else if let Button::Source(i) = b
                    && let Some((s, at)) = sheet.sources.get(i)
                    && s.owns(at)
                {
                    others::open(at);
                }
            }
            Button::Cover => {
                if let Some(s) = self.listening.last() {
                    others::show_player(&s.app);
                }
            }
            Button::Mute if self.own_here() => {
                self.set_voice(self.own, Loud::Mute);
            }
            Button::App(i) => {
                self.set_voice(Some(i), Loud::Mute);
            }
            Button::Output(i) => {
                let id = self.outputs().get(i).filter(|o| !o.now).map(|o| o.id.clone());
                if let Some(id) = id {
                    self.play_on(&id);
                }
            }
            Button::Mute => {
                if let (Some(s), Some(v)) = (&self.sound, self.volume) {
                    s.mute(!v.muted);
                    self.volume = s.volume();
                }
            }
            Button::AddMinute => {
                let id = self.timer_id();
                if let Some(t) = id.and_then(|id| self.timers.get_mut(id)) {
                    let rang = t.rang();
                    t.add_minute(now);
                    if rang {
                        self.hush();
                    }
                    self.keep_timers();
                }
            }
            Button::Hold => {
                if let Some(t) = self.timers.stopwatch().and_then(|id| self.timers.get_mut(id)) {
                    t.hold(now);
                    self.keep_timers();
                }
            }
            Button::StopTimer => self.stop_timer(),
            Button::Another => self.adds = true,
            Button::Other(i) => {
                if let Some(id) = self.timers.others().get(i) {
                    self.timers.pick(Some(*id));
                }
            }
            Button::EndOther(i) => {
                if let Some(id) = self.timers.others().get(i) {
                    self.end_timer(*id);
                }
            }
            Button::Preset(i) => {
                if let Some(minutes) = self.settings.timers.get(i) {
                    self.start_timer(Timer::minutes(*minutes, now));
                }
            }
            Button::Focus => {
                let [work, rest] = self.settings.focus;
                self.start_timer(Timer::focus(work, rest, now));
            }
            Button::Stopwatch => _ = self.start_timer(Timer::stopwatch(now)),
            Button::Field => self.start_typing(),
            Button::Tile(i) => {
                if let Some(p) = self.shelf.get(i) {
                    others::open(&p.to_string_lossy());
                }
            }
            Button::Remove(i) => {
                if let Some(p) = self.shelf.get(i).cloned() {
                    self.shelf.remove(&p);
                    self.store.write_shelf(&self.shelf);
                }
            }
            // these are only there together with what knows them
            Button::All
            | Button::Pane(_)
            | Button::Span(_)
            | Button::Row(_)
            | Button::RowEnd(_)
            | Button::Pin(_)
            | Button::Write
            | Button::Folder
            | Button::Repo(_)
            | Button::Site
            | Button::Version
            | Button::Branch(_)
            | Button::Repos
            | Button::Actions
            | Button::Person
            | Button::Face(_)
            | Button::Checks
            | Button::Fold
            | Button::Sight(_)
            | Button::Today
            | Button::Day(_)
            | Button::Event(_)
            | Button::Calendar(_)
            | Button::Place
            | Button::Chart
            | Button::Delete
            | Button::Peeked
            | Button::Record
            | Button::Faster
            | Button::Act(_)
            | Button::Join => {}
            Button::Clear => {
                self.shelf.clear();
                self.store.write_shelf(&self.shelf);
            }
            // the one of the call, unless it's the page with those for the whole PC
            Button::Microphone if self.view().tab() != Some(Tab::Controls) => self.mute_call(),
            Button::Microphone => self.mute_everywhere(),
            Button::Awake => self.stay_awake(!self.awake),
            Button::Colour => self.pick_colour(),
            Button::Tasks => {
                self.brain.close();
                others::open("taskmgr.exe");
            }
            Button::Found(i) => self.take_found(i),
            // its page is one of the player's
            Button::Tab(Tab::Music) if self.looked.last().is_some() => {
                self.looked.clear();
                self.turn_page();
                self.open(Tab::Music);
            }
            Button::Tab(tab) => {
                self.leave_inside();
                self.look_at(None);
                self.open(tab);
            }
            Button::Back => match self.guide.and_then(Step::back) {
                Some(step) => self.guide = Some(step),
                None => self.end_guide(),
            },
            Button::Go => match self.guide.and_then(Step::next) {
                Some(step) => {
                    // it may have been installed since
                    self.see_agents();
                    self.guide = Some(step);
                }
                None => {
                    self.end_guide();
                    self.start_tour();
                }
            },
            Button::Card(i) => {
                let tab = match self.cards().get(i) {
                    Some(Card::Song) => Tab::Music,
                    Some(Card::Weather) => Tab::Weather,
                    Some(Card::Going) => Tab::Going,
                    Some(Card::Shelf) => return self.open_pane(places::Pane::Files),
                    Some(Card::Notes) => return self.open_pane(places::Pane::Notes),
                    Some(Card::Week) => return self.open_week(),
                    Some(Card::Meeting) => Tab::Calendar,
                    Some(Card::Batteries) => Tab::Controls,
                    Some(Card::Busy) => Tab::Busy,
                    Some(Card::Yours) => Tab::Yours,
                    Some(Card::Clocks) if self.settings.clocks.is_empty() => {
                        if let Err(e) = self.show_settings(Section::Overview) {
                            super::tell(&format!("Couldn’t open the settings.\n\n{e}"));
                        }
                        return;
                    }
                    Some(Card::Time | Card::Timer | Card::Clocks) => Tab::Clock,
                    Some(Card::Nothing) | None => return,
                };
                if tab == Tab::Weather {
                    self.place = 0;
                }
                self.open(tab);
            }
            Button::Answer(i) => self.answer(Reply::Answer(i)),
            Button::Going(i) => {
                if let Some(a) = self.all().get(self.going_from + i).cloned() {
                    self.go_to(a);
                }
            }
            Button::Reply(i) => self.reply(i),
            Button::Request => {
                let pull = self.chat_face.as_ref().and_then(|c| c.known.pull.as_ref());
                if let Some(p) = pull {
                    others::open(&p.url);
                }
            }
            Button::List => self.look_at(None),
            Button::Window => {
                if let Some(id) = self.chat.clone() {
                    self.bring_window(&id);
                }
            }
            Button::Forget => {
                if let Some(id) = self.chat.take() {
                    self.tasks.close(&id, now);
                    self.see_tasks();
                }
                if self.all().is_empty() {
                    self.brain.close();
                }
            }
            Button::End(i) => match self.all().get(self.going_from + i).cloned() {
                Some(Going::Song) => self.toggle(),
                Some(Going::Timer(id)) => self.end_timer(id),
                Some(Going::Task(id)) => {
                    self.take_off(&id);
                    self.tasks.close(&id, now);
                    self.see_tasks();
                }
                None => {}
            },
            Button::Reopen => {
                self.tasks.reopen(now);
                self.see_tasks();
            }
            // the guide only has room for the first two
            Button::Link(i) => match Agent::ALL[..2].get(i) {
                Some(agent) => self.connect(*agent, !self.links_on()[i]),
                None if i == 2 => {
                    let known = self.apps.clone();
                    let all = self.settings.apps.who == Who::All;
                    let who = if all { Who::NoBrowsers } else { Who::All };
                    self.change(|s| s.apps.choose(who, &known));
                }
                None => self.change(|s| s.commands = !s.commands),
            },
            Button::Pick(i) => {
                if self.guide == Some(Step::Look) {
                    self.settings.look = [Look::Edge, Look::Floating][i];
                } else {
                    self.settings.colours = [Colours::Flow, Colours::Still, Colours::Off][i];
                }
                self.save();
            }
            Button::Switch(i) => match i {
                0 => self.change(|s| s.show_song = !s.show_song),
                1 => self.change(|s| s.screenshots = !s.screenshots),
                2 => self.change(|s| s.copied = !s.copied),
                _ => self.start_with_windows(!self.starts),
            },
        }
    }

    fn change(&mut self, how: impl FnOnce(&mut Settings)) {
        how(&mut self.settings);
        self.save();
        self.follow_settings();
    }

    /// Passes on what others have to know about the settings.
    fn follow_settings(&mut self) {
        self.listen();
        self.see_motion();
        self.watch_screenshots();
        self.listening.lingers = self.settings.paused.for_long();
        self.tasks.stays = self.settings.stays as f64 * 60.0;
        if !self.settings.chats {
            let all = self.tasks.all().iter().filter(|t| t.chat).chain(self.tasks.closed());
            let chats: Vec<_> = all.map(|t| t.id.clone()).collect();
            chats.iter().for_each(|id| _ = self.tasks.end(id));
        }
        self.follow_more();
        self.see_tasks();
        if self.counted != self.settings.apps {
            self.counted = self.settings.apps.clone();
            self.media.ask(Ask::Apps(self.counted.clone()));
        }
        // whose volume it is may have changed
        self.see_voices();
        self.measure_names();
        self.find_words();
        if !self.settings.throws && !self.slime.is_off() {
            self.hand = None;
            self.slime.let_go();
        }
    }

    fn see_motion(&mut self) {
        self.motion = wants_motion(&self.settings);
        self.canvas.in_software(self.settings.performance);
        if let Some(s) = &mut self.settings_window {
            s.moves(self.motion);
        }
    }

    /// Uses these settings from now on, which come without any profile.
    fn put(&mut self, base: Settings) -> Result<()> {
        self.base = base;
        let wanted = self.wants_profile().unwrap_or(self.profile);
        self.use_profile(wanted)?;
        if let Err(e) = self.store.write(&self.base) {
            super::tell(&format!("Couldn't save the settings.\n\n{e}"));
        }
        Ok(())
    }

    fn use_profile(&mut self, profile: Option<usize>) -> Result<()> {
        let before = self.profile;
        self.profile = profile.filter(|i| *i < self.base.profiles.len());
        if self.profile != before {
            crash::detail(|| match self.profile {
                Some(i) => format!("profile {} is on", i + 1),
                None => "no profile is on".into(),
            });
        }
        self.wanted = (self.profile, 0);
        self.settings = self.base.with(self.profile);
        self.follow_settings();
        self.find_screen()
    }

    /// The profile it should be, or nothing if it's still open, as with the
    /// island's own windows in front.
    fn wants_profile(&self) -> Option<Option<usize>> {
        match self.base.uses {
            Uses::None => Some(None),
            Uses::One(i) => Some(Some(i)),
            Uses::ByApp => {
                let app = over::program_of(unsafe { GetForegroundWindow() })?;
                let own = std::env::current_exe().ok()?;
                let is_own = same_app(&app, &own.to_string_lossy());
                (!is_own).then(|| self.base.profile_for(&app))
            }
        }
    }

    /// Someone may have gone to another app. Going through a few of them changes
    /// nothing.
    fn see_profile(&mut self) -> Result<()> {
        const LOOKS: u8 = 3;
        let Some(wanted) = self.wants_profile() else { return Ok(()) };
        self.wanted =
            if self.wanted.0 == wanted { (wanted, self.wanted.1 + 1) } else { (wanted, 1) };
        if wanted == self.profile {
            self.wanted.1 = 0;
        } else if self.wanted.1 >= LOOKS && self.held.is_none() {
            self.use_profile(wanted)?;
        }
        Ok(())
    }

    /// One change back, or that once more.
    fn step_back(&mut self, again: bool) -> Result<()> {
        let to = if again { self.undo.redo(&self.base) } else { self.undo.undo(&self.base) };
        let Some(to) = to else {
            let words =
                if again { "There’s nothing to redo" } else { "There’s nothing to undo" };
            self.tell_of_change(words.into(), None);
            return Ok(());
        };
        // these are no change of their own
        let own = (self.base.sidebar, self.base.guided);
        self.put(Settings { sidebar: own.0, guided: own.1, ..to })?;
        let words = if again { "Changed again" } else { "Taken back" };
        self.tell_of_change(words.into(), Some(!again));
        Ok(())
    }

    /// At the lower edge of the settings window.
    fn tell_of_change(&mut self, words: String, back: Option<bool>) {
        self.changed = Some((words, back, Instant::now() + UNDOES));
    }

    /// The look out of a code, or word that it isn't one. True if it was one.
    fn use_look(&mut self, code: &str) -> bool {
        let new = decode(code, &self.settings);
        let well = new.is_some();
        match new {
            Some(new) => {
                self.named_change = Some("The look is another one now".into());
                self.change(|s| *s = new);
                let _ = self.find_screen();
            }
            None => self.tell_of_change("That isn’t a whole look".into(), None),
        }
        well
    }

    fn watch_screenshots(&mut self) {
        if self.settings.screenshots != self.screenshots.is_some() {
            self.screenshots = self.settings.screenshots.then(Screenshots::new).flatten();
        }
    }

    fn end_guide(&mut self) {
        self.guide = None;
        self.change(|s| s.guided = true);
    }

    fn start_with_windows(&mut self, on: bool) {
        if let Err(e) = store::start_with_windows(on) {
            super::tell(&format!("Couldn't change that.\n\n{e}"));
        }
        self.starts = store::starts_with_windows();
        if on && !self.starts && self.updater.able == Able::Store {
            // it was switched off there, and only there it can be switched on again
            others::open("ms-settings:startupapps");
        }
    }

    /// A film or a game has the screen. The picture someone picks a colour from
    /// doesn't count.
    fn is_taken(&self) -> bool {
        !self.pipette.open && screens::taken(&self.screen, &self.windows, &self.settings.over)
    }

    fn pick_colour(&mut self) {
        self.stop_typing();
        self.brain.close();
        self.pipette.open(Wants::Colour(self.settings.code));
    }

    fn read_screen(&mut self) {
        self.stop_typing();
        self.brain.close();
        self.pipette.open(Wants::Words);
    }

    fn stay_awake(&mut self, on: bool) {
        self.awake = on;
        let what = if on { ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED } else { Default::default() };
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | what) };
    }

    /// The click on the field allows the island to take the keyboard.
    fn start_typing(&mut self) {
        if self.typing.is_none() {
            let before = unsafe { GetForegroundWindow() };
            let _ = unsafe { SetForegroundWindow(self.windows.island) };
            self.typing = Some(Typing { text: Typed::default(), wrong: false, before });
        }
    }

    fn stop_typing(&mut self) {
        if self.bar.is_some() {
            // it still shows while it goes
            self.old_bar = self.quick_face();
            self.bar = None;
        }
        if let Some(t) = self.typing.take()
            && self.windows.owns(unsafe { GetForegroundWindow() })
        {
            let _ = unsafe { SetForegroundWindow(t.before) };
        }
    }

    /// Types something that was copied, as one line.
    fn paste(&mut self) {
        let longest = self.longest();
        let Some(words) = others::held(self.windows.island, 2100) else { return };
        let Some(t) = &mut self.typing else { return };
        let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
        t.text.insert(&words, longest);
        t.wrong = false;
    }

    /// What's left to do after a key in a text box.
    fn after_key(&mut self, did: Did) {
        match did {
            Did::Nothing | Did::Moved => return,
            Did::Changed | Did::Copied(_, true) => {
                if let Some(t) = &mut self.typing {
                    t.wrong = false;
                }
            }
            Did::Pastes => self.paste(),
            Did::Copied(..) => {}
        }
        if let Did::Copied(words, cut) = did
            && !self.copy(&words)
            && cut
            && let Some(t) = &mut self.typing
        {
            // Ctrl and Z, so nothing is lost
            t.text.write('\u{1a}', 0);
        }
    }

    fn key(&mut self, key: char) {
        match key {
            '\r' if self.bar.is_some() => return self.pick_found(),
            // with Ctrl
            '\n' if self.bar.is_some() => return self.keep_typed(),
            _ => {}
        }
        self.type_key(key);
        self.see_typed();
    }

    fn see_typed(&mut self) {
        if self.is_searching() {
            self.more.first_note();
        }
        self.see_bar();
    }

    fn type_key(&mut self, key: char) {
        let notes = self.is_writing();
        let runs = matches!(self.view(), View::Open(places::Page::Running { .. }));
        let clock = runs || notes || matches!(self.view(), View::Open(places::Page::Clock(..)));
        let days = self.is_on_agenda();
        let seeks = self.is_searching();
        let longest = self.longest();
        let starts = key.is_alphanumeric() || key == '\u{16}';
        if self.keys.is_some() && self.typing.is_none() && starts {
            if clock || seeks {
                // to type another one
                self.adds |= runs && !self.timers.is_full();
                if !runs || self.adds {
                    self.start_typing();
                }
            } else if days {
                self.write_day();
            }
        }
        // `call Sam at 6` is no timer of six minutes
        if key == '\r' && !notes && !days && !seeks && self.reminds() {
            return;
        }
        let Some(t) = &mut self.typing else { return };
        match key {
            '\u{1b}' => self.stop_typing(),
            // the key that brought it here
            '\r' | ' ' if t.text.is_empty() => {}
            '\r' if notes => self.write_note(),
            '\r' if seeks => self.copy_again(0),
            '\r' if days => self.write_event(),
            '\r' => match Timer::read(
                &t.text,
                self.settings.focus,
                self.started.elapsed().as_secs_f64(),
            ) {
                Some(timer) => {
                    self.stop_typing();
                    self.start_timer(timer);
                }
                None => t.wrong = true,
            },
            c => {
                let did = t.text.write(c, longest);
                self.after_key(did);
            }
        }
    }

    fn chooses_keys(&self) -> bool {
        self.settings_window.as_ref().is_some_and(SettingsWindow::chooses_keys)
    }

    /// Has Windows listen for all keys that do something, or for none while others
    /// are chosen.
    fn listen(&mut self) {
        let window = Some(self.windows.island);
        let on = !self.chooses_keys();
        self.hears_keys = on;
        let wants = |d: &Deed| self.settings.keys.of(*d).filter(|_| on);
        // all that change go first, as one may want what another had
        for (i, d) in Deed::ALL.iter().enumerate() {
            if self.listens[i].is_some() && self.listens[i] != wants(d) {
                let _ = unsafe { UnregisterHotKey(window, i as i32 + 1) };
                self.listens[i] = None;
            }
        }
        let taken = self.keys_taken;
        for (i, d) in Deed::ALL.iter().enumerate() {
            let keys = wants(d);
            // whoever has them may have gone since
            self.keys_taken[i] = false;
            let Some(k) = keys.filter(|_| self.listens[i].is_none()) else { continue };
            let once = if d.goes_on() { HOT_KEY_MODIFIERS(0) } else { MOD_NOREPEAT };
            let held =
                [(k.win, MOD_WIN), (k.ctrl, MOD_CONTROL), (k.alt, MOD_ALT), (k.shift, MOD_SHIFT)];
            let held = held
                .iter()
                .filter(|(on, _)| *on)
                .fold(once, |all, (_, m)| HOT_KEY_MODIFIERS(all.0 | m.0));
            match unsafe { RegisterHotKey(window, i as i32 + 1, held, k.key as u32) } {
                Ok(()) => self.listens[i] = Some(k),
                Err(e) => {
                    self.keys_taken[i] = true;
                    if !taken[i] {
                        crash::detail(|| format!("Windows won't listen for {d:?}: {}", e.code()));
                    }
                }
            }
        }
    }

    /// Does what some keys are for, wherever they were pressed.
    fn deed(&mut self, d: Deed) -> Result<()> {
        crash::detail(|| format!("shortcut {d:?}"));
        let page = match d {
            Deed::Open => return self.call_up(None),
            Deed::Home => Some(Tab::Home),
            Deed::Music => Some(Tab::Music),
            Deed::Going => Some(Tab::Going),
            Deed::Shelf => Some(Tab::Shelf),
            Deed::Clock => Some(Tab::Clock),
            Deed::Controls => Some(Tab::Controls),
            Deed::Busy => Some(Tab::Busy),
            Deed::Weather if self.settings.weather => Some(Tab::Weather),
            // that's where to turn it on
            Deed::Weather => return self.show_settings(Section::Weather),
            Deed::Calendar | Deed::Join if !self.has_calendars() => {
                return self.show_settings(Section::Calendar);
            }
            Deed::Calendar => Some(Tab::Calendar),
            Deed::Hub if !self.has_hub() => return self.show_settings(Section::GitHub),
            Deed::Hub => Some(Tab::Hub),
            Deed::Yours => Some(Tab::Yours),
            Deed::Notes => return self.call_pane(places::Pane::Notes),
            Deed::Copied => return self.call_pane(places::Pane::Copied),
            Deed::Loads => return self.call_pane(places::Pane::Loads),
            Deed::Wrap if !self.settings.wraps => return self.show_settings(Section::Wraps),
            Deed::Week if !self.settings.listening => return self.show_settings(Section::Wraps),
            _ => None,
        };
        if page.is_some() {
            return self.call_up(page);
        }
        let note = |s: &mut Self, words: &str, icon| s.say(words.into(), icon, Tap::Nothing, None);
        match d {
            Deed::Hide if self.is_gone() => self.come_back(),
            Deed::Hide if self.can_throw(None) => self.throw(HALF),
            Deed::Hide => {}
            Deed::Rest if self.paused_until.is_some() => self.come_back(),
            Deed::Rest => self.paused_until = Some(Instant::now() + PAUSE),
            Deed::Turn => _ = self.turn(1),
            Deed::Chat => {
                // one that waits goes before one that's only busy
                let chats = self.tasks.all().iter().filter(|t| t.chat);
                let rank = |t: &&tasks::Task| (t.state == State::Waiting) as u8;
                if let Some(id) = chats.max_by_key(rank).map(|t| t.id.clone())
                    && !self.bring_window(&id)
                {
                    self.look_at(Some(id));
                    return self.call_up(Some(Tab::Going));
                }
            }
            Deed::Settings => self.open_settings()?,
            Deed::Toggle => self.toggle(),
            Deed::Next => self.click(Button::Next),
            Deed::Previous => self.click(Button::Previous),
            Deed::Louder | Deed::Quieter => {
                self.louder(if d == Deed::Louder { 1.0 } else { -1.0 });
            }
            Deed::Mute => {
                self.click(Button::Mute);
                self.show_level(Slider::Volume);
            }
            Deed::Shuffle => {
                self.click(Button::Shuffle);
                if let Some(on) = self.listening.last().and_then(|s| s.shuffle) {
                    let words = if on { "Shuffle is on" } else { "Shuffle is off" };
                    note(self, words, Icon::Words);
                }
            }
            Deed::Repeat => {
                self.click(Button::Repeat);
                if let Some(how) = self.listening.last().and_then(|s| s.repeat) {
                    let words = match how {
                        Repeat::Off => "Repeat is off",
                        Repeat::One => "This song again and again",
                        Repeat::All => "All of them again and again",
                    };
                    note(self, words, Icon::Words);
                }
            }
            Deed::Player => self.click(Button::Cover),
            Deed::Genius => self.click(Button::Genius),
            Deed::Like => self.like(),
            Deed::Playlist => self.ask_playlist()?,
            Deed::Enlarge => {
                let view = self.view();
                if self.wide || matches!(view, View::Open(places::Page::Large(_))) {
                    self.brain.close();
                    self.let_keys_go();
                } else {
                    if !matches!(view, View::Open(_)) {
                        // whatever is on the small island, even if it usually opens
                        // with the overview
                        let first = Signals { home: false, ..self.signals() }.first();
                        self.call_up(Some(first))?;
                    }
                    self.wide = true;
                    self.see_chat();
                }
            }
            Deed::Large
                if self.wide && !matches!(self.view(), View::Open(places::Page::Large(_))) =>
            {
                // the island stays as large as it is
                if self.listening.song(self.now()).is_some() {
                    self.looked.clear();
                    self.turn_page();
                    while self.leave_week() {}
                    self.look_at(None);
                    self.open(Tab::Music);
                }
            }
            Deed::Large => {
                if matches!(self.view(), View::Open(places::Page::Large(_))) {
                    self.brain.close();
                    self.let_keys_go();
                } else if self.listening.song(self.now()).is_some() {
                    if !matches!(self.view(), View::Open(places::Page::Player(_))) {
                        self.call_up(Some(Tab::Music))?;
                    }
                    self.widen(true);
                }
            }
            Deed::Lyrics | Deed::LyricsSmall | Deed::LyricsOpen | Deed::LyricsBig => {
                let place = match d {
                    Deed::LyricsSmall => Some(Toggle::Along),
                    Deed::LyricsOpen => Some(Toggle::Within),
                    Deed::LyricsBig => Some(Toggle::Reads),
                    _ => None,
                };
                let (mut sings, mut on) = (std::mem::take(&mut self.sings), false);
                self.change(|s| on = sings.flip(s, place));
                self.sings = sings;
                note(self, if on { "Lyrics are on" } else { "Lyrics are off" }, Icon::Words);
            }
            Deed::Stats => {
                let player = matches!(
                    self.view(),
                    View::Open(places::Page::Player(_) | places::Page::Large(_))
                );
                // with the keyboard on it already, this would close it
                if self.keys.is_none() || !player {
                    self.call_up(Some(Tab::Music))?;
                }
                if self.brain.is_open() {
                    self.click(Button::Stats);
                }
            }
            Deed::Focus => self.click(Button::Focus),
            Deed::Stopwatch => self.click(Button::Stopwatch),
            Deed::Hold => self.click(Button::Hold),
            Deed::AddMinute => self.click(Button::AddMinute),
            Deed::StopTimer => self.click(Button::StopTimer),
            Deed::Microphone => {
                self.mute_everywhere();
                if let Some(muted) = self.sound.as_ref().and_then(|s| s.microphone_muted()) {
                    let (words, face) =
                        if muted { ("Microphone off", ":x") } else { ("Microphone on", ":)") };
                    let words = self.smile(words, face);
                    note(self, &words, Icon::Microphone);
                }
            }
            Deed::Output => self.next_output(),
            Deed::Awake => {
                self.click(Button::Awake);
                let (words, face) =
                    if self.awake { ("Stays awake", "o_o") } else { ("May sleep again", "zZz") };
                let words = self.smile(words, face);
                note(self, &words, Icon::Words);
            }
            Deed::Quick => self.ask_quickly()?,
            Deed::Colour => self.pick_colour(),
            Deed::Text => self.read_screen(),
            Deed::Voice if !self.settings.notebook => self.show_settings(Section::Shelf)?,
            Deed::Voice => self.record(),
            Deed::Brighter | Deed::Darker => {
                self.brighter(if d == Deed::Brighter { 1.0 } else { -1.0 });
            }
            Deed::Open | Deed::Home | Deed::Music | Deed::Going | Deed::Shelf | Deed::Clock => {}
            Deed::Week => {
                self.call_up(Some(Tab::Music))?;
                self.open_week();
            }
            Deed::Wrap => {
                self.call_up(Some(Tab::Music))?;
                self.open_wrap(None);
            }
            Deed::Join => _ = self.click_more(Button::Join),
            Deed::Controls | Deed::Weather | Deed::Calendar | Deed::Hub | Deed::Notes => {}
            Deed::Copied | Deed::Loads | Deed::Busy | Deed::Yours => {}
        }
        Ok(())
    }

    /// Out of sight until someone wants it.
    fn is_gone(&self) -> bool {
        self.thrown || self.paused_until.is_some() || self.settings.hides && !self.shown
    }

    /// Back for good, or for a moment if it only shows on hover.
    fn come_back(&mut self) {
        (self.thrown, self.paused_until) = (false, None);
        if self.settings.hides {
            self.hint_until = Some(self.now() + self.settings.notes as f64);
        }
    }

    /// The shortcut: opens it with the keyboard on it, or closes it. It can go to
    /// a page right away.
    fn call_up(&mut self, page: Option<Tab>) -> Result<()> {
        if self.keys.is_some() {
            match page.filter(|p| self.view().tab() != Some(*p)) {
                Some(tab) if matches!(self.view(), View::Open(_)) => {
                    self.look_at(None);
                    self.open(tab);
                }
                _ => {
                    self.brain.close();
                    self.let_keys_go();
                }
            }
            return Ok(());
        }
        self.take_keys()?;
        self.tour_did(island::setup::tour::Did::Called);
        let busy = matches!(self.view(), View::Asks(_) | View::Rang | View::Guide(_));
        if !busy && (page.is_some() || !matches!(self.view(), View::Open(_))) {
            self.open(page.unwrap_or_else(|| self.signals().first()));
        }
        Ok(())
    }

    /// Someone wants to see it, so nothing keeps it hidden any more.
    fn wake(&mut self) {
        (self.paused_until, self.taken, self.thrown) = (None, false, false);
        self.roam.stay();
    }

    /// Comes out if it's hidden, with the page that was opened from the settings. The
    /// pointer is still there, so it stays until it came over.
    fn wait_for_pointer(&mut self) -> Result<()> {
        self.wake();
        self.brain.stay();
        self.see_shown()
    }

    /// Comes out if it's hidden, and asks Windows for the keyboard.
    fn take_keys(&mut self) -> Result<()> {
        self.wake();
        let before = unsafe { GetForegroundWindow() };
        let pointer = screens::pointer().unwrap_or_default();
        self.keys = Some(Keys { before, at: None, pointer });
        // it can't have the keyboard before it's there
        self.see_shown()?;
        let _ = unsafe { SetForegroundWindow(self.windows.island) };
        if !self.windows.owns(unsafe { GetForegroundWindow() }) {
            // it opens for the pointer at least
            self.keys = None;
        }
        Ok(())
    }

    /// Gives the keyboard back.
    fn let_keys_go(&mut self) {
        if let Some(k) = self.keys.take()
            && self.windows.owns(unsafe { GetForegroundWindow() })
        {
            let _ = unsafe { SetForegroundWindow(k.before) };
        }
    }

    /// Lets go of the keyboard once there's nothing left to do with it, and of
    /// what the arrows were at once that's gone.
    fn see_keys(&mut self) {
        let Some(at) = self.keys.as_ref().map(|k| k.at) else { return };
        let view = self.view();
        let stays = matches!(view, View::Asks(_) | View::Rang | View::Guide(_) | View::Quick(_));
        if !stays && !matches!(view, View::Open(_)) {
            self.let_keys_go();
        } else if at.is_some_and(|at| !self.stops().iter().any(|(h, _)| *h == at))
            && let Some(k) = &mut self.keys
        {
            k.at = None;
        }
    }

    /// What the arrows can go to right now.
    fn stops(&self) -> Vec<(Hit, places::Area)> {
        let all = places::stops(self.view()).into_iter();
        all.filter(|(h, _)| self.can(*h)).collect()
    }

    /// Where that is, from the left end of the widest page.
    fn ring(&self) -> Option<places::Area> {
        let at = self.keys.as_ref()?.at?;
        let (_, a) = self.stops().into_iter().find(|(h, _)| *h == at)?;
        if let Some(f) = self.fit(self.view()) {
            return Some(f.place(a));
        }
        let wide = if let View::Open(page) = self.view() { page.width() } else { places::WIDTH };
        let aside = (wide - self.body.target().width) / 2.0;
        Some(places::Area { left: a.left + aside, right: a.right + aside, ..a })
    }

    fn press_key(&mut self, key: VIRTUAL_KEY, ctrl: bool, shift: bool) {
        // while someone types, letters come on their own
        if let Some(t) = &mut self.typing {
            return match t.text.press(key.0, ctrl, shift) {
                Did::Nothing => self.press_bar(key),
                Did::Moved => {}
                did => {
                    self.after_key(did);
                    self.see_typed();
                }
            };
        }
        let Some(at) = self.keys.as_ref().map(|k| k.at) else { return };
        // whoever types isn't gone
        self.big_since = self.big_since.map(|(_, down)| (self.now(), down));
        let view = self.view();
        let peeks = matches!(view, View::Open(places::Page::Peek(_)));
        let to = match key {
            VK_ESCAPE if self.chat.is_some() && view.tab() == Some(Tab::Going) => {
                return self.look_at(None);
            }
            VK_ESCAPE if view.tab() == Some(Tab::Music) && self.leave_week() => return,
            VK_ESCAPE if matches!(view, View::Open(places::Page::Stats(_))) => {
                return self.look_back();
            }
            VK_ESCAPE if view.tab() == Some(Tab::Hub) && self.step_out() => return,
            VK_ESCAPE if view.tab() == Some(Tab::Calendar) && self.leave_event() => return,
            VK_ESCAPE | VK_SPACE if peeks => return self.leave_peek(),
            VK_RETURN if peeks && at.is_none() => return self.click(Button::Peeked),
            VK_LEFT | VK_RIGHT if peeks && !matches!(at, Some(Hit::Button(Button::Tab(_)))) => {
                return self.turn_peek(key == VK_RIGHT);
            }
            VK_SPACE
                if let Some(Hit::Button(Button::Tile(i))) = at.or(self.hover)
                    && let Some(file) = self.shelf.get(i).cloned() =>
            {
                return self.peek_at(file);
            }
            VK_ESCAPE if self.wide || self.large && is_player(view) && !self.settings.big => {
                return self.shrink();
            }
            VK_ESCAPE => {
                self.brain.close();
                return self.let_keys_go();
            }
            VK_TAB => {
                if let Some(tab) = view.tab() {
                    let count = Tab::count();
                    let by = if shift { count - 1 } else { 1 };
                    self.look_at(None);
                    if let Some(next) = Tab::all().nth((tab.at() + by) % count) {
                        self.open(next);
                    }
                    None
                } else {
                    let all = self.stops();
                    let i = all.iter().position(|(h, _)| Some(*h) == at);
                    let by = if shift { all.len().saturating_sub(1) } else { 1 };
                    let i = i.map_or(0, |i| (i + by) % all.len());
                    all.get(i).map(|(h, _)| *h)
                }
            }
            VK_RETURN | VK_SPACE => {
                match at {
                    Some(Hit::Button(Button::Answer(_) | Button::Reply(_)))
                        if self.asked_at.elapsed() < TOO_SOON => {}
                    Some(Hit::Button(b)) => self.click(b),
                    _ if key == VK_SPACE => self.toggle(),
                    _ => {}
                }
                return;
            }
            VK_DELETE => {
                if let Some(Hit::Button(Button::Tile(i))) = at {
                    self.click(Button::Remove(i));
                } else if let (
                    Some(Hit::Button(Button::Row(i))),
                    View::Open(places::Page::Board(b)),
                ) = (at, view)
                    && matches!(b.pane, places::Pane::Copied | places::Pane::Missed)
                {
                    self.click(Button::RowEnd(i));
                }
                return;
            }
            VK_PRIOR | VK_NEXT if self.leaf_through(key == VK_NEXT, true, at) => return,
            VK_UP | VK_DOWN if self.leaf_through(key == VK_DOWN, false, at) => return,
            VK_PRIOR => return self.wheel(120),
            VK_NEXT => return self.wheel(-120),
            VK_LEFT | VK_RIGHT if matches!(at, Some(Hit::Bar(..))) => {
                let Some(Hit::Bar(slider, _)) = at else { return };
                return self.nudge(slider, if key == VK_LEFT { -1.0 } else { 1.0 });
            }
            VK_LEFT | VK_RIGHT if matches!(view, View::Open(places::Page::Wrap(_))) => {
                _ = self.turn_wrap(key == VK_RIGHT);
                return;
            }
            VK_LEFT | VK_UP | VK_RIGHT | VK_DOWN => {
                let all = self.stops();
                let way = match key {
                    VK_LEFT => Way::Left,
                    VK_UP => Way::Up,
                    VK_RIGHT => Way::Right,
                    _ => Way::Down,
                };
                match all.iter().find(|(h, _)| Some(*h) == at) {
                    Some((h, a)) => {
                        let next = towards(&all, *a, way);
                        // there may be more of the page
                        if let (View::Open(places::Page::Stats(s)), Way::Up | Way::Down) =
                            (view, way)
                        {
                            let y = next.and_then(|n| all.iter().find(|(h, _)| *h == n));
                            let y = y.map(|(_, a)| a.middle().1);
                            let low = way == Way::Down
                                && y.is_none_or(|y| y > places::PAGE - 40.0)
                                && s.from < s.most();
                            let high = way == Way::Up
                                && y.is_none_or(|y| y < places::STRIP + 20.0)
                                && s.from > 0.0;
                            if low || high {
                                self.wheel(if low { -120 } else { 120 });
                            }
                        }
                        Some(next.unwrap_or(*h))
                    }
                    // the button most people want first
                    None => {
                        let play = Hit::Button(Button::Toggle);
                        let there = all.iter().any(|(h, _)| *h == play);
                        if there { Some(play) } else { all.first().map(|(h, _)| *h) }
                    }
                }
            }
            _ => return,
        };
        if let Some(k) = &mut self.keys {
            k.at = to;
            k.pointer = screens::pointer().unwrap_or(k.pointer);
        }
    }

    /// A bit along a bar.
    fn nudge(&mut self, slider: Slider, by: f32) {
        let now = self.now();
        let set = &self.settings;
        let part = match slider {
            Slider::Progress => {
                let Some(song) = self.listening.last() else { return };
                let long = song.timeline.map_or(0.0, |t| t.length);
                if long <= 0.0 {
                    return;
                }
                let at = song.position(now);
                let to = ((at + 5.0 * by) / long).clamp(0.0, 1.0);
                if let Some(to) = self.listening.seek(to, now) {
                    self.media.ask(Ask::Seek(to));
                }
                return;
            }
            Slider::Voice(i) => {
                if let Some(v) = self.voice_in(i) {
                    self.nudge_voice(v, 5.0 * by);
                }
                return;
            }
            Slider::App(i) => self.voices.get(i).map(|v| v.volume.percent as f32 / 100.0),
            Slider::Own => {
                self.own.and_then(|i| self.voices.get(i)).map(|v| v.volume.percent as f32 / 100.0)
            }
            Slider::Volume if self.own_here() => {
                self.own.and_then(|i| self.voices.get(i)).map(|v| v.volume.percent as f32 / 100.0)
            }
            Slider::Volume => self.volume.map(|v| v.percent as f32 / 100.0),
            Slider::Light => self.light.percent().map(|p| p as f32 / 100.0),
            Slider::Strength => Some(set.strength),
            Slider::Speed => Some(set.speed / FASTEST),
            Slider::Waves => Some(set.waves),
        };
        if let Some(part) = part {
            self.slide(slider, (part + 0.05 * by).clamp(0.0, 1.0));
            if matches!(slider, Slider::Strength | Slider::Speed | Slider::Waves) {
                self.save();
            }
        }
    }

    /// Goes along to the screen the pointer is on, once nobody needs it here.
    fn follow_screen(&mut self) -> Result<()> {
        let there = screens::pointer().and_then(|(x, y)| screens::at(x, y));
        let there = there.filter(|s| self.settings.follows && s.name != self.screen.name);
        let busy = self.held.is_some()
            || self.pull.is_some()
            || self.hand.is_some()
            || self.dropping
            || self.keys.is_some()
            || self.typing.is_some()
            || self.menu.is_some()
            || self.shows_around()
            || !self.questions.is_empty()
            || self.brain.page_open().is_some();
        if self.roam.look(there.is_some(), busy, self.shown)
            && let Some(there) = there
        {
            let to = Screen {
                scale: there.scale
                    * self.settings.size
                    * if self.settings.texts { screens::text_scale() } else { 1.0 },
                place: self.settings.place,
                edge: self.settings.edge,
                ..there
            };
            self.go_to_screen(to)?;
            // there may be a film on that one
            self.taken = self.is_taken();
        }
        Ok(())
    }

    /// Plays for a moment what a timer sounds like, unless one does so already.
    fn hear_ring(&mut self) {
        if self.timers.rang().is_none() {
            sound::ring(self.settings.rings, self.settings.loud);
            self.quiet_at = Some(self.now() + HEARS);
        }
    }

    /// Something small went by itself: a round of focus, or a reminder.
    fn chime(&self) {
        if self.settings.chimes {
            sound::chime(self.settings.loud);
        }
    }

    /// The one on show, which is also what the shortcuts are about.
    fn timer_id(&self) -> Option<u32> {
        match self.main() {
            Some(Going::Timer(id))
                if self.brain.page_open() != Some(Tab::Clock) && self.timers.rang().is_none() =>
            {
                Some(id)
            }
            _ => self.timers.current(),
        }
    }

    fn timer(&self) -> Option<&Timer> {
        self.timers.get(self.timer_id()?)
    }

    fn show_timer(&mut self, id: u32) {
        self.timers.pick(Some(id));
        self.adds = false;
        self.open(Tab::Clock);
    }

    fn stop_adding(&mut self) {
        self.stop_typing();
        self.adds = false;
    }

    fn keep_timers(&self) {
        self.store.keep(TIMERS, &self.timers.write(ahead(self.now())));
    }

    /// Silence, unless another one still rings.
    fn hush(&mut self) {
        if self.timers.rang().is_none() {
            self.quiet_at = None;
            sound::quiet();
        }
    }

    /// False if there are too many.
    fn start_timer(&mut self, timer: Timer) -> bool {
        let rang = self.timers.rang().is_some();
        let id = self.timers.add(timer);
        if rang {
            self.hush();
        }
        if self.adds {
            self.stop_adding();
        }
        match id {
            Some(id) if self.brain.page_open() == Some(Tab::Clock) => self.timers.pick(Some(id)),
            Some(_) => {}
            None => {
                let words = format!("{} timers is the most", timers::MOST);
                self.say(words, Icon::Clock, Tap::Open(Tab::Clock), None);
            }
        }
        self.keep_timers();
        id.is_some()
    }

    fn stop_timer(&mut self) {
        if let Some(id) = self.timer_id() {
            self.end_timer(id);
            if self.timers.is_empty() {
                self.brain.close();
            }
        }
    }

    fn stop_timers(&mut self) {
        for id in self.timers.order() {
            self.end_timer(id);
        }
        self.brain.close();
    }

    fn end_timer(&mut self, id: u32) {
        if let Some(t) = self.timers.end(id) {
            if t.rang() {
                self.hush();
            }
            self.old_timer = Some(t);
            self.keep_timers();
        }
    }

    fn check_timer(&mut self) {
        let now = self.now();
        let rang = self.timers.ring(now);
        for id in &rang {
            let Some(t) = self.timers.get_mut(*id) else { continue };
            if t.sleeps() {
                self.go_to_sleep(*id);
            } else if let Some((next, words)) = t.follows(now) {
                *t = next;
                self.chime();
                self.calls_until = now + self.settings.notes as f64;
                self.say(words, Icon::Clock, Tap::Open(Tab::Clock), None);
            } else {
                sound::ring(self.settings.rings, self.settings.loud);
                self.quiet_at = Some(now + RINGS);
            }
        }
        if !rang.is_empty() {
            self.keep_timers();
        }
        if !self.late.is_empty()
            && self.is_seen()
            && self.notice.is_none_or(|(_, until)| now >= until)
        {
            let words = match std::mem::take(&mut self.late).as_slice() {
                [one] => format!("{one} ended while the island was closed"),
                all => format!("{} timers ended while the island was closed", all.len()),
            };
            self.say(words, Icon::Clock, Tap::Nothing, None);
            self.keep_timers();
        }
        if self.quiet_at.is_some_and(|t| now >= t) {
            self.quiet_at = None;
            sound::quiet();
        }
    }

    /// Pauses the music at the end of a `sleep` timer.
    fn go_to_sleep(&mut self, id: u32) {
        self.old_timer = self.timers.end(id);
        if self.listening.song(self.now()).is_some_and(|s| s.playing) {
            self.toggle();
            let words = self.smile("Paused, sleep well", "zZz");
            self.say(words, Icon::Ended(true), Tap::Nothing, None);
        }
    }

    /// What the `island` command has to say.
    fn hear_commands(&mut self) -> Result<()> {
        for news in self.commands.try_iter().collect::<Vec<_>>() {
            match news {
                News::Gone(who) => {
                    let first = self.questions.front().is_some_and(|q| q.from == who);
                    let (gone, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.questions)
                        .into_iter()
                        .partition(|q| q.from == who);
                    self.questions = rest.into();
                    let now = self.now();
                    for q in gone {
                        self.ended(q.entry, history::NO_ANSWER);
                        // whoever it was got their answer elsewhere
                        self.tasks.turn(&q.chat, State::Busy, now);
                    }
                    self.see_questions(first);
                    for (_, id) in self.held_tasks.extract_if(.., |(from, _)| *from == who) {
                        self.tasks.end(&id);
                    }
                    self.see_tasks();
                }
                News::Said(said, _, _, reply) if *said == Said::Quit => {
                    let _ = reply.send(Reply::Ok);
                    self.leaving = true;
                    self.look_around()?;
                }
                News::Said(said, _, _, reply) if matches!(*said, Said::Settings { .. }) => {
                    let again = *said == Said::Settings { again: true };
                    let _ = reply.send(Reply::Ok);
                    // two that start with Windows aren't someone looking for it
                    if !again || self.now() > SETTLES {
                        self.paused_until = None;
                        self.open_settings()?;
                    }
                }
                News::Said(said, _, _, reply) if matches!(*said, Said::Connect(_)) => {
                    let _ = reply.send(Reply::Ok);
                    crash::detail(|| format!("heard {}", log::said(&said)));
                    if let Said::Connect(ally) = *said {
                        self.paused_until = None;
                        self.more.links.wanted = Some((ally, Instant::now()));
                        self.ask_to_connect()?;
                    }
                }
                News::Said(said, from, whence, reply) => {
                    let (chat, home) = (whence.origin.chat.clone(), whence.caller.window);
                    let by = whence.caller.by.as_ref().map(|p| p.to_string_lossy().into_owned());
                    let folder = whence.origin.folder.clone();
                    let said = *said;
                    crash::detail(|| {
                        let of =
                            if chat.is_empty() { String::new() } else { log::chat(&chat) + ": " };
                        let whose = matches!(said, Said::Ask(_) | Said::Left(_)).then_some(of);
                        format!("heard {}{}", whose.unwrap_or_default(), log::said(&said))
                    });
                    let mut entry = self.describe(&said, *whence);
                    let quiet = |q: &String| q.eq_ignore_ascii_case(&entry.who);
                    if !self.settings.commands || self.settings.quiet.iter().any(quiet) {
                        crash::detail(|| "turned that away, as the settings want".into());
                        entry.end = history::TURNED_AWAY.into();
                        self.note_down(entry);
                        let _ = reply.send(Reply::No);
                        continue;
                    }
                    if let Said::Task(n) = &said
                        && n.chat
                        && (!n.known || n.state != State::Busy || !self.tasks.has(&n.id))
                    {
                        self.know(&n.id, Some(folder));
                    }
                    if let Said::Task(n) = &said
                        && home != 0
                    {
                        let known = self.homes.get(&n.id).is_some_and(|h| h.window == home);
                        if !known {
                            let name = by.map_or(String::new(), |p| others::name_of(&p));
                            self.homes.insert(n.id.clone(), Home { window: home, name });
                        }
                    }
                    match said {
                        Said::Ask(q) => self.hear_question(q, from, entry, reply, chat),
                        Said::Left(_) => {
                            self.tasks.turn(&chat, State::Waiting, self.now());
                            self.see_tasks();
                            entry.end = history::IN_TERMINAL.into();
                            self.note_down(entry);
                            let _ = reply.send(Reply::Ok);
                        }
                        said => {
                            let done = self.hear_news(said, from, entry);
                            let _ = reply.send(if done { Reply::Ok } else { Reply::No });
                        }
                    }
                }
            }
        }
        Ok(())
    }

    fn hear_question(
        &mut self,
        q: Question,
        from: u64,
        mut entry: Entry,
        reply: Sender<Reply>,
        chat: String,
    ) {
        // on the island or in the terminal, it's up to you now
        self.tasks.turn(&chat, State::Waiting, self.now());
        self.see_tasks();
        let lines = self.canvas.measure_lines(&q.detail);
        let fits = lines <= places::LINES || !q.whole;
        let sees = self.can_call();
        if !fits || !sees || self.questions.len() >= QUESTIONS {
            crash::detail(|| {
                let why = match (fits, sees) {
                    (false, _) => format!("its {lines} lines don't fit"),
                    (_, false) => self.why_hidden().into(),
                    _ => "too many wait already".into(),
                };
                format!("can't ask that here: {why}")
            });
            entry.end = unasked(&q).into();
            self.note_down(entry);
            let _ = reply.send(Reply::No);
            return;
        }
        crash::detail(|| format!("asks that, {} wait before it", self.questions.len()));
        let entry = self.note_down(entry);
        let lines = lines.min(places::LINES);
        self.questions.push_back(Waiting { question: q, lines, from, reply, entry, chat });
        self.see_questions(self.questions.len() == 1);
    }

    /// Whether that worked.
    fn hear_news(&mut self, said: Said, from: u64, mut entry: Entry) -> bool {
        // a card may change every minute, so only a new one has a line
        if matches!(&said, Said::Show(s) if self.slips.has(&s.id)) || matches!(said, Said::Hide(_))
        {
            return self.obey(said, from);
        }
        // a task has one line, however often it's spoken of
        let task = match &said {
            Said::Task(n) => Some(n.id.clone()),
            Said::End { id, .. } | Said::Drop(id) => Some(id.clone()),
            _ => None,
        };
        let line = task.as_ref().and_then(|t| self.task_lines.iter().position(|(id, _)| id == t));
        if let Said::Task(n) = &said
            && n.known
        {
            // a turn has one line, whatever happens in it
            let (over, words) = (n.state.is_over(), n.words.clone());
            let end = if n.state == State::Failed { history::FAILED } else { history::DONE };
            let done = self.obey(said, from);
            match line {
                Some(i) if over => {
                    let (_, id) = self.task_lines.remove(i);
                    self.ended(Some(id), end);
                }
                None if over => {
                    self.note_down(Entry { what: words, end: end.into(), ..entry });
                }
                _ => {}
            }
            return done;
        }
        let (starts, drops) = (matches!(said, Said::Task(_)), matches!(said, Said::Drop(_)));
        let done = self.obey(said, from);
        match (line, task) {
            (Some(_), _) if starts => {}
            (Some(i), _) => {
                let (_, id) = self.task_lines.remove(i);
                self.ended(Some(id), &entry.end);
            }
            _ if drops => {}
            (None, task) => {
                if !done {
                    entry.end = history::FAILED.into();
                }
                let id = self.note_down(entry);
                if let (Some(task), Some(id), true) = (task, id, starts) {
                    self.task_lines.push((task, id));
                }
            }
        }
        done
    }

    /// The line in the history for something that was said.
    fn describe(&self, said: &Said, whence: Whence) -> Entry {
        let Whence { origin, caller } = whence;
        let (kind, what, detail, end) = match said {
            Said::Ask(q) | Said::Left(q) => (Kind::Asked, q.title.clone(), q.detail.clone(), ""),
            Said::Note { words, .. } => (Kind::Told, words.clone(), String::new(), history::SHOWN),
            Said::Task(n) if n.chat => (Kind::Told, "Worked for you".into(), n.about.clone(), ""),
            Said::Task(n) => (Kind::Told, n.title.clone(), String::new(), ""),
            Said::End { words, well, .. } => {
                let end = if *well { history::DONE } else { history::FAILED };
                (Kind::Told, words.clone(), String::new(), end)
            }
            Said::Shelf(files) => {
                let names: Vec<_> = files.iter().map(|f| shelf::name(f)).collect();
                let s = if files.len() == 1 { "" } else { "s" };
                let what = format!("Put {} file{s} on the shelf", files.len());
                (Kind::Did, what, clean(&names.join(", "), 300), history::DONE)
            }
            Said::Timer(text) => (Kind::Did, "Started a timer".into(), text.clone(), history::DONE),
            Said::Show(s) => (Kind::Told, s.title.clone(), String::new(), history::SHOWN),
            Said::Drop(_)
            | Said::Hide(_)
            | Said::Settings { .. }
            | Said::Connect(_)
            | Said::Quit => (Kind::Told, String::new(), String::new(), history::OVER),
        };
        let by = caller.by.map(|f| Logo::App(f.to_string_lossy().into_owned()));
        let logo = said.logo().cloned().or(by);
        let who = logo.as_ref().map_or_else(|| "Terminal".into(), apps::speaker);
        let right = match said {
            _ if !origin.right.is_empty() => &origin.right,
            Said::Shelf(_) => "Add to the shelf",
            Said::Timer(_) => "Start timers",
            _ => kind.right(),
        };
        Entry {
            logo: logo.map(|l| l.write().to_string()).unwrap_or_default(),
            detail,
            right: right.into(),
            folder: origin.folder,
            mode: origin.mode,
            through: caller.through,
            end: end.into(),
            ..Entry::new(unix(), kind, &who, &what)
        }
    }

    /// Puts something in the history, if there is one.
    fn note_down(&mut self, entry: Entry) -> Option<Id> {
        if !self.settings.history {
            return None;
        }
        let id = self.history.add(entry);
        self.see_history();
        Some(id)
    }

    /// Says in the history what came of something.
    fn ended(&mut self, id: Option<Id>, how: &str) {
        if let Some(id) = id {
            self.history.end(id, how);
            self.see_history();
        }
    }

    fn see_history(&mut self) {
        self.past = Rc::new(self.history.listed());
        self.store.write_history(&self.history);
    }

    /// Keeps track of who uses the microphone and the camera, and for how long.
    fn note_listeners(&mut self) {
        let live = self.privacy.live();
        let now = [
            (Kind::Listened, live.microphone.clone(), "Used the microphone"),
            (Kind::Watched, live.camera.clone(), "Used the camera"),
        ];
        for (slot, (kind, user, what)) in now.into_iter().enumerate() {
            if self.listeners[slot].as_ref().map(|(u, ..)| u) == user.as_ref() {
                continue;
            }
            if let Some((_, id, since)) = self.listeners[slot].take() {
                self.ended(id, &history::lasted(unix().saturating_sub(since)));
            }
            if let Some(user) = user {
                let entry =
                    Entry { logo: user.app.clone(), ..Entry::new(unix(), kind, &user.name, what) };
                let id = self.note_down(entry);
                self.listeners[slot] = Some((user, id, unix()));
            }
        }
    }

    fn note_player(&mut self) {
        let Some(s) = self.listening.last().filter(|s| s.playing && !s.app.is_empty()) else {
            return;
        };
        let (who, now) = (apps::name(&s.app), unix());
        if self.history.plays(&who, now) {
            return;
        }
        let between = if s.artist.is_empty() { "" } else { ", " };
        let entry = Entry {
            logo: s.app.clone(),
            detail: clean(&format!("{}{between}{}", s.title, s.artist), 200),
            end: history::SHOWN.into(),
            ..Entry::new(now, Kind::Played, &who, "Showed its songs")
        };
        self.note_down(entry);
    }

    /// Whether that worked.
    fn obey(&mut self, said: Said, from: u64) -> bool {
        let now = self.now();
        match said {
            Said::Note { words, logo } => {
                self.say_for(logo, words, Icon::Words, Tap::Nothing);
            }
            Said::Task(news) => {
                let id = &news.id;
                if news.chat && !self.settings.chats {
                    if !news.words.is_empty() {
                        self.announce(&news);
                    }
                    return true;
                }
                if news.held && !self.held_tasks.iter().any(|(_, have)| have == id) {
                    self.held_tasks.push((from, id.clone()));
                }
                self.tasks.hear((*news).clone(), now);
                self.see_tasks();
                if news.chat && news.state == State::Done && self.wants_offers() {
                    let home = self.homes.get(&news.id).map_or(0, |h| h.window);
                    self.offers.ask(offers::Want::Soon(news.id.clone(), home));
                }
                if !news.words.is_empty() {
                    self.announce(&news);
                }
            }
            Said::End { id, words, well, logo } => {
                let logo = logo.or(self.tasks.end(&id));
                self.see_tasks();
                self.calls_until = now + self.settings.notes as f64;
                let words = self.smiling(words, if well { ":)" } else { ":(" });
                self.say_for(logo, words, Icon::Ended(well), Tap::Nothing);
            }
            Said::Drop(id) => {
                self.tasks.dismiss(&id);
                self.see_tasks();
            }
            Said::Shelf(files) => {
                let files: Vec<_> = files.into_iter().filter(|f| f.exists()).collect();
                let Some(first) = files.first().cloned() else { return false };
                let words = match files.len() {
                    1 => format!("{} is on the shelf", shelf::name(&first)),
                    n => format!("{n} files are on the shelf"),
                };
                self.put_on_shelf(files);
                self.say(words, Icon::Photo(None), Tap::Open(Tab::Shelf), Some(first));
            }
            Said::Timer(text) => match Timer::read(&text, self.settings.focus, now) {
                Some(timer) => return self.start_timer(timer),
                None => return false,
            },
            Said::Show(slip) => {
                let room = self.slips.hear(*slip, unix() as i64);
                self.line_up();
                return room;
            }
            Said::Hide(id) => {
                let there = self.slips.has(&id);
                self.slips.drop(&id);
                self.line_up();
                return there;
            }
            Said::Ask(_)
            | Said::Left(_)
            | Said::Settings { .. }
            | Said::Connect(_)
            | Said::Quit => return false,
        }
        true
    }

    /// Tasks nobody speaks of any more are over in the history as well.
    fn forget_lines(&mut self) {
        let tasks = &self.tasks;
        let over: Vec<_> = self.task_lines.extract_if(.., |(t, _)| !tasks.has(t)).collect();
        over.into_iter().for_each(|(_, id)| self.ended(Some(id), history::OVER));
    }

    fn see_tasks(&mut self) {
        let now = self.now();
        self.tasks.forget(now);
        let wide = |t: &island::program::tasks::Task| {
            (t.id.clone(), self.canvas.measure_task(&t.face(now)))
        };
        self.widths = self.tasks.all().iter().map(wide).collect();
        let closed = |id: &str| self.tasks.closed().iter().any(|t| t.id == id);
        self.homes.retain(|id, _| self.tasks.has(id) || closed(id));
        self.see_chat();
    }

    fn answer(&mut self, reply: Reply) {
        crash::detail(|| format!("a question was answered with {reply:?}"));
        if self.questions.front().is_some_and(|q| q.from == ITSELF) {
            self.questions.pop_front();
            self.fell = None;
            match reply {
                Reply::Answer(1) => others::open(&crash::log().to_string_lossy()),
                Reply::Answer(2) => others::report(),
                _ => {}
            }
        } else if self.questions.front().is_some_and(|q| q.from == LINKED) {
            self.questions.pop_front();
            self.answer_link(reply);
        } else if let Some(q) = self.questions.pop_front() {
            let answer = match reply {
                Reply::Answer(i) => q.question.answers.get(i).map(String::as_str),
                _ => None,
            };
            self.ended(q.entry, answer.map_or(history::NO_ANSWER, history::answered));
            let goes_on = answer.is_some_and(|a| a != history::IN_TERMINAL);
            if goes_on {
                self.tasks.turn(&q.chat, State::Busy, self.now());
                self.see_tasks();
            }
            let _ = q.reply.send(reply);
        }
        self.see_questions(true);
    }

    /// Says why the last one had to stop, once someone can see it.
    fn tell_why(&mut self) {
        let asks = self.questions.iter().any(|q| q.from == ITSELF);
        let Some(left) = self.fell.as_ref().filter(|_| self.is_seen() && !asks) else { return };
        let question = Question {
            title: self.smile("The island had to start again", ":("),
            detail: island::program::fell::why(left).to_owned(),
            answers: FELL.map(Into::into).into(),
            ..Question::default()
        };
        let lines = self.canvas.measure_lines(&question.detail).min(places::LINES);
        let (reply, _) = std::sync::mpsc::channel();
        let (entry, chat) = (None, String::new());
        self.questions.push_back(Waiting { question, lines, from: ITSELF, reply, entry, chat });
        self.see_questions(self.questions.len() == 1);
    }

    /// `new` when it's another one that's on show now.
    fn see_questions(&mut self, new: bool) {
        let waiting = self.questions.len().saturating_sub(1);
        if let Some(q) = self.questions.front() {
            let (question, lines) = (q.question.clone(), q.lines);
            self.asked = Some(Asked { question, lines, waiting });
        }
        if new {
            self.asked_at = Instant::now();
            // a click on the one before isn't for this one
            self.held = None;
        }
    }

    /// Looks for a new version, or gets the one that was found.
    fn get_update(&mut self) {
        let page = match (self.updater.able, self.updater.status) {
            (Able::Source, _) => format!("{}/latest", island::program::update::RELEASES),
            (Able::Store, _) => package::page(),
            (Able::Loose, Status::Found(v)) => Newest::page(v),
            (Able::Installed, Status::Found(v)) => {
                self.say(format!("Getting Island {v}"), Icon::Update, Tap::Nothing, None);
                return self.updater.load();
            }
            (_, Status::Ready(_)) => return self.restart(),
            (_, Status::Looking | Status::Loading(..)) => return,
            _ => return self.updater.look(),
        };
        others::open(&page);
    }

    /// Makes way for the version that's here, which starts by itself.
    fn restart(&mut self) {
        if let Err(e) = self.updater.install() {
            super::tell(&format!("Couldn't start the installer.\n\n{e}"));
        }
    }

    /// A new version was looked for, or came here. Whoever waits for that wants to know.
    fn see_update_end(&mut self, was: Status) {
        let now = self.updater.status;
        if was.work() == Work::Rests || now.work() != Work::Rests {
            return;
        }
        let well = now != Status::Failed;
        self.went(Part::Check, well);
        let loads = matches!(was, Status::Loading(..));
        if loads && !well && self.settings.links && self.settings.updates != Updates::Alone {
            let words = "The update didn’t work, click to try again".into();
            self.say(words, Icon::Update, Tap::Update, None);
        }
    }

    /// Nobody would miss it for a moment.
    fn is_idle(&self) -> bool {
        self.view() == View::Rest
            && !self.pointer_close
            && self.timers.is_empty()
            && self.menu.is_none()
            && self.settings_window.is_none()
            && !self.awake
            && !self.tours()
    }

    fn see_update(&mut self) {
        if self.settings.updates != Updates::Off && self.updater.is_due() {
            self.updater.look();
        }
        self.tell_why();
        self.tell_of_backup();
        self.save_daily();
        let seen = self.is_seen();
        if self.updated && seen {
            self.updated = false;
            let v = Version::this();
            let tap = Tap::Link(Newest::page(v));
            let words = self.smile(&format!("Updated to {v}, click for what’s new"), ":)");
            self.say(words, Icon::New, tap, None);
        }
        if let Status::Ready(_) = self.updater.status
            && self.settings.updates == Updates::Alone
            && (seen || self.settings.hides && !self.shown)
            && self.is_idle()
        {
            return self.restart();
        }
        let Status::Found(v) = self.updater.status else { return };
        if self.updater.told == Some(v) {
            return;
        }
        let alone = self.settings.updates == Updates::Alone;
        if alone && self.updater.able == Able::Installed {
            let hides = self.settings.hides && !self.shown;
            if (seen || hides) && self.is_idle() {
                self.updater.told = Some(v);
                self.updater.load();
            }
        } else if self.settings.updates != Updates::Off && seen && self.notice.is_none() {
            self.updater.told = Some(v);
            let words = if self.updater.able == Able::Installed {
                format!("Island {v} is ready, click to install it")
            } else {
                format!("Island {v} is ready, click to get it")
            };
            self.say(words, Icon::Update, Tap::Update, None);
        }
    }

    /// Says so when Caps Lock was switched.
    fn see_caps(&mut self) {
        let on = caps_lock();
        if std::mem::replace(&mut self.caps, on) != on
            && self.settings.caps
            && self.shown
            && !self.away
            && !self.is_needed()
        {
            let words = if on { "Caps Lock is on" } else { "Caps Lock is off" };
            self.say(words.into(), Icon::Caps(on), Tap::Nothing, None);
            // it takes no longer to read
            let until = self.now() + LEVEL_SHOWS;
            self.notice = self.notice.map(|(n, _)| (n, until));
        }
    }

    /// Shows a bar for a moment.
    fn show_level(&mut self, slider: Slider) {
        if self.is_needed() {
            self.cut_off = self.saying.clone();
        }
        self.level = slider;
        self.notice = Some((Notice::Level(slider), self.now() + LEVEL_SHOWS));
    }

    /// Says something for a moment.
    fn say(&mut self, words: String, icon: Icon, tap: Tap, file: Option<PathBuf>) {
        let note = Note { words, icon, by: None, from: None };
        self.say_note(Saying { note, tap, file, logo: None, needed: false });
    }

    /// With the icon of whoever it's about, if there is one.
    fn say_for(&mut self, logo: Option<Logo>, words: String, icon: Icon, tap: Tap) {
        let note = Note { words, icon, by: None, from: None };
        self.say_note(Saying { note, tap, file: None, logo, needed: false });
    }

    /// The same for something that someone has to see.
    fn say_needed(&mut self, logo: Option<Logo>, words: String, icon: Icon, tap: Tap) {
        let note = Note { words, icon, by: None, from: None };
        self.say_note(Saying { note, tap, file: None, logo, needed: true });
    }

    fn say_note(&mut self, s: Saying) {
        if self.is_needed() && !s.needed {
            self.said_next = Some(s);
            return;
        }
        let width = self.canvas.measure_note(&s.note);
        // whoever just moved a bar is busy, but this is short
        self.notice = Some((Notice::Note(width), self.now() + self.settings.notes as f64));
        self.saying = Some(s);
        if matches!(self.view(), View::Note(_)) {
            self.asked_at = Instant::now();
        }
    }

    /// The note on show is one that someone has to see, or it comes back after the bar.
    fn is_needed(&self) -> bool {
        let note = |(n, until)| matches!(n, Notice::Note(_)) && self.now() < until;
        self.cut_off.is_some()
            || self.notice.is_some_and(note) && self.saying.as_ref().is_some_and(|s| s.needed)
    }

    /// The icons of those who are on show.
    fn find_logos(&mut self) {
        let note = self.saying.as_ref().and_then(|s| s.logo.as_ref());
        let tasks = self.tasks.all().iter().filter_map(|t| t.logo.as_ref());
        let asked = self.asked.as_ref().and_then(|a| a.question.logo.as_ref());
        let slips = self.slips.all().filter_map(|s| s.logo.as_ref());
        let mut all: Vec<_> = tasks.chain(note).chain(asked).chain(slips).cloned().collect();
        if self.more.told_by.looks {
            all.extend(self.missed().map(|m| Logo::App(m.toast.app.clone())));
        }
        for logo in all {
            if let Logo::App(app) = logo {
                self.find_icon(app);
            }
        }
    }

    fn emblem(&self, logo: Option<&Logo>) -> Option<Emblem> {
        match logo? {
            Logo::Mark(m) => Some(Emblem::Mark(*m)),
            Logo::App(app) => self.icon(app).map(Emblem::Picture),
        }
    }

    fn set_volume(&mut self, level: f32) {
        if let Some(s) = &self.sound {
            s.set(level);
            self.volume = s.volume();
            self.show_level(Slider::Volume);
        }
    }

    /// Someone changed the volume: the wheel, a key or another program.
    fn hear_volume(&mut self) {
        let volume = self.sound.as_ref().and_then(Sound::volume);
        if volume.is_some() && volume != self.volume {
            self.show_level(Slider::Volume);
        }
        self.volume = volume;
        // Spotify's own may be the one
        self.see_voices();
    }

    fn toggle(&mut self) {
        let now = self.now();
        if self.listening.song(now).is_some_and(|s| s.toggle) {
            self.listening.toggle(now);
            self.media.ask(Ask::Toggle);
        }
    }

    fn wheel(&mut self, by: i32) {
        let notches = by as f32 / 120.0;
        let view = self.view();
        if let Some(Hit::Bar(Slider::App(i), _) | Hit::Button(Button::App(i))) = self.hover {
            self.set_voice(Some(i), Loud::By(notches));
        } else if matches!(view, View::Open(places::Page::Wrap(_))) {
            // one page for each turn of the wheel
            if self.skipped.is_none_or(|t| t.elapsed() > SKIPS) {
                self.skipped = Some(Instant::now());
                self.turn_wrap(by < 0);
            }
        } else if matches!(view, View::Open(places::Page::Board(_))) {
            self.scroll_board(-by.signum() as isize);
        } else if view.tab() == Some(Tab::Hub) {
            self.scroll_hub(-by.signum() as isize);
        } else if view.tab() == Some(Tab::Calendar) {
            self.scroll_agenda(-by.signum() as isize);
        } else if matches!(view, View::Open(places::Page::Peek(_))) {
            // one file for each turn of the wheel
            if self.skipped.is_none_or(|t| t.elapsed() > SKIPS) {
                self.skipped = Some(Instant::now());
                self.turn_peek(by < 0);
            }
        } else if view.tab() == Some(Tab::Shelf) {
            self.shelf.scroll(-by.signum() as isize);
        } else if let (View::Open(places::Page::Chat(_)), Some(c)) = (view, &self.chat_face) {
            let most = c.lines[1] - c.size.answer;
            let to = self.chat_from.saturating_add_signed(-by.signum() as isize);
            self.chat_from = to.min(most);
        } else if let View::Open(places::Page::Stats(s)) = view {
            // from where it's going, so quick turns add up
            let to = self.glides.page.to() - notches * SCROLLS;
            self.glides.page.aim(to.clamp(0.0, s.most()));
        } else if self.verses.is_some()
            && matches!(view, View::Open(places::Page::Large(_)))
            && self.spot.0 > large::WORDS.left - 12.0
            && self.spot.1 < large::WORDS.bottom + 8.0
        {
            self.browse(-notches * SCROLLS);
        } else if view.tab() == Some(Tab::Yours) {
            if self.skipped.is_none_or(|t| t.elapsed() > SKIPS) {
                self.skipped = Some(Instant::now());
                self.slips.turn(by < 0);
            }
        } else if view.tab() == Some(Tab::Weather) {
            // one place for each turn of the wheel
            if self.skipped.is_none_or(|t| t.elapsed() > SKIPS) {
                self.skipped = Some(Instant::now());
                self.go_place(by < 0);
            }
        } else if view.tab() == Some(Tab::Going) {
            let most = self.all().len().saturating_sub(GOING);
            self.going_from =
                self.going_from.saturating_add_signed(-by.signum() as isize).min(most);
        } else if view == View::Level(Slider::Light)
            || matches!(self.hover, Some(Hit::Bar(Slider::Light, _)))
        {
            self.brighter(notches);
        } else if self.settings.wheel != Wheel::Volume
            && (view == View::Song || is_player(view))
            && !matches!(self.hover, Some(Hit::Bar(Slider::Volume, _) | Hit::Button(Button::Mute)))
        {
            // one song for each turn of the wheel, however many notches that has
            let again = self.skipped.is_none_or(|t| t.elapsed() > SKIPS);
            if self.settings.wheel == Wheel::Songs && again {
                self.skipped = Some(Instant::now());
                self.media.ask(if by > 0 { Ask::Previous } else { Ask::Next });
            }
        } else {
            self.louder(notches);
        }
    }

    fn mute_everywhere(&mut self) {
        if let Some(s) = &mut self.sound
            && let Some(muted) = s.microphone_muted()
        {
            s.mute_microphone(!muted);
        }
    }

    /// Of the app that plays, or of the whole PC.
    fn louder(&mut self, notches: f32) {
        self.tour_did(island::setup::tour::Did::Scrolled);
        if self.finds_own(self.view()) {
            self.set_voice(self.own, Loud::By(notches));
            self.show_level(Slider::Own);
        } else if let Some(s) = &self.sound {
            s.change(notches * NOTCH);
            // also says so when it can't go any further
            self.volume = s.volume();
            self.show_level(Slider::Volume);
        }
    }

    fn brighter(&mut self, notches: f32) {
        if let Some(p) = self.light.percent() {
            let to = p as f32 + notches * NOTCH * 100.0;
            self.light.set(to.clamp(0.0, 100.0).round() as u8);
            self.show_level(Slider::Light);
        }
    }

    /// Whether scrolling is for the app that plays, and it can be heard.
    fn finds_own(&mut self, view: View) -> bool {
        if !self.settings.own_volume
            || view.tab() == Some(Tab::Controls)
            || self.listening.song(self.now()).is_none()
        {
            return false;
        }
        if self.voices_at.is_none_or(|t| t.elapsed() > VOICES) {
            self.hear_apps(false);
        }
        self.own.is_some()
    }

    fn put_on_shelf(&mut self, files: Vec<PathBuf>) {
        self.shelf.add(files);
        self.store.write_shelf(&self.shelf);
    }

    /// Things worth checking now and then rather than every frame.
    fn look_around(&mut self) -> Result<()> {
        if self.paused_until.is_some_and(|t| Instant::now() >= t) {
            self.paused_until = None;
        }
        rounds::does("looks around: settings");
        if let Some(s) = self.store.read_if_changed() {
            tell_changes("the settings file has", &self.base, &s);
            self.base = s;
            // what came before isn't what someone wrote into the file
            self.undo.clear();
            let wanted = self.wants_profile().unwrap_or(self.profile);
            self.use_profile(wanted)?;
        }
        self.see_profile()?;
        if self.changed.as_ref().is_some_and(|(_, _, until)| Instant::now() >= *until) {
            self.changed = None;
        }
        rounds::does("looks around: screens and sound");
        if self.settings_window.is_some() {
            self.screens = screens::all();
        }
        match self.view() {
            View::Open(places::Page::Controls { .. }) if self.settings.mixer => {
                self.hear_apps(false);
            }
            View::Open(places::Page::Player(_) | places::Page::Large(_))
                if self.settings.own_volume =>
            {
                self.hear_apps(false);
            }
            _ => {}
        }
        rounds::does("looks around: battery");
        let power = screens::power();
        if let (Some(new), Some(old)) = (power, self.power)
            && new.is_news(&old)
        {
            let face = match (new.plugged, new.low()) {
                (true, _) => ":)",
                (_, true) => ":(",
                _ => "",
            };
            let words = self.smile(&new.words(), face);
            self.say(words, Icon::Battery(new), Tap::Open(Tab::Controls), None);
        }
        self.power = power;
        rounds::does("looks around: microphone and camera");
        if let Some(before) = self.privacy.look() {
            let news = self.privacy.live().news(&before);
            // a call has its own place
            let calls = self.settings.in_call && self.privacy.live().call != before.call;
            if let Some(new) = news.filter(|n| n.camera || !calls) {
                let icon = if new.camera { Icon::Camera } else { Icon::Microphone };
                self.say_for(Some(Logo::App(new.app)), new.words, icon, Tap::Open(Tab::Controls));
            }
            self.note_listeners();
        }
        rounds::does("looks around: calls, notes and downloads");
        self.look_at_more();
        self.see_load();
        rounds::does("looks around: screenshots");
        self.watch_screenshots();
        let shots = self.screenshots.as_mut().map(Screenshots::look).unwrap_or_default();
        if let Some(newest) = shots.first().cloned() {
            self.put_on_shelf(shots);
            let words = "Screenshot on the shelf".into();
            self.say(words, Icon::Photo(None), Tap::Open(Tab::Shelf), Some(newest));
        }
        if self.notice.is_some_and(|(_, until)| self.now() >= until) {
            self.notice = None;
        }
        if self.notice.is_none()
            && let Some(s) = self.said_next.take()
        {
            self.say_note(s);
        }
        rounds::does("looks around: chats and updates");
        // a terminal that was closed doesn't say goodbye
        let gone = |h: &Home| !others::is_open(HWND(h.window as *mut _));
        let gone: Vec<_> =
            self.homes.iter().filter(|(_, h)| gone(h)).map(|(id, _)| id.clone()).collect();
        let now = self.now();
        gone.iter().for_each(|id| self.tasks.lose(id, now));
        // another chat may have been opened there
        let (at, waits) = self.offers_at;
        if at.elapsed() > if waits { OFFER_LOST } else { OFFER_LOOKS }
            && let Some(id) = self.chat.clone()
            && self.chat_face.as_ref().is_some_and(|c| c.turn.offer.is_some())
        {
            self.look_for_buttons(&id);
        }
        if self.known_at.elapsed() > KNOWS
            && self.brain.page_open() == Some(Tab::Going)
            && let Some(id) = self.chat.clone()
        {
            self.know(&id, None);
        }
        self.tell_of_links();
        self.ask_to_connect()?;
        self.see_tasks();
        self.forget_lines();
        self.see_next();
        self.see_update();
        rounds::does("looks around: windows in full screen");
        let taken = self.is_taken();
        if taken != self.taken {
            crash::detail(|| {
                format!(
                    "something fills the screen: {}",
                    if taken { "yes" } else { "not any more" }
                )
            });
        }
        self.taken = taken;
        self.follow_screen()?;
        Ok(())
    }

    /// Whether it hides because the pointer isn't there.
    fn is_tucked(&mut self) -> bool {
        let now = self.now();
        if self.hint_until.is_some_and(|t| now >= t) {
            self.hint_until = None;
            self.tuck.put_away();
        }
        if !self.settings.hides && !self.thrown {
            return false;
        }
        let middle = self.middle();
        // without one, as on the lock screen, it's nowhere near
        let at = screens::pointer().map_or((f32::MAX, f32::MAX), |(x, y)| {
            let (along, deep) = self.screen.hung(x, y);
            (along - middle, deep)
        });
        let uses = self.held.is_some()
            || self.pull.is_some()
            || self.hand.is_some()
            || self.typing.is_some()
            || self.menu.is_some()
            || self.dropping
            || self.brain.page_open().is_some();
        let rang = self.timers.rang().is_some();
        let calls = !self.questions.is_empty() || rang || now < self.calls_until;
        let needed = self.shows_around()
            || self.keys.is_some()
            || self.hint_until.is_some()
            || self.brain.stays()
            || self.shown && uses
            || self.settings.comes && (calls || self.brain.shows_until().is_some());
        let near = self.shown && self.near;
        let n = tuck::Now { at, soft: self.screen.goes_on(), pressed: presses(), near, needed };
        let out = self.tuck.look(n, self.settings.after as f64, now);
        if self.tuck.was_called() {
            self.thrown = false;
        }
        !out
    }

    /// Why nobody sees it, for the log.
    fn why_hidden(&self) -> &'static str {
        match () {
            _ if self.leaving => "it quits",
            _ if self.paused_until.is_some() => "someone hid it for a while",
            _ if self.taken => "something fills the screen",
            _ if self.thrown => "it was thrown away",
            _ if self.settings.hides => "it hides until the pointer is at the edge",
            _ => "it's on its way to another screen",
        }
    }

    /// Whether someone could read a note now.
    fn is_seen(&self) -> bool {
        self.shown && !self.away && !self.shows_around()
    }

    /// Whether it could show something that matters, even if it hides now.
    fn can_call(&self) -> bool {
        let comes = (self.settings.hides || self.thrown) && self.settings.comes;
        let free = !self.leaving && self.paused_until.is_none() && !self.taken;
        self.shown && !self.away || comes && free
    }

    /// Only show it when the pointer rests at the edge, or always.
    fn tuck_in(&mut self, hides: bool) {
        if hides == self.settings.hides {
            return;
        }
        self.change(|s| s.hides = hides);
        let words = if hides { "Rest at the edge to see it" } else { "It stays here now" };
        self.say(words.into(), Icon::Look, Tap::Nothing, None);
        self.hint_until = hides.then(|| self.now() + self.settings.notes as f64);
    }

    /// Hides the island, or brings it back.
    fn see_shown(&mut self) -> Result<()> {
        let free =
            !self.leaving && self.paused_until.is_none() && !self.taken && !self.roam.leaves();
        let show = !self.is_tucked() && free;
        if show && self.slime.is_off() {
            // it pulls itself together, maybe before all of it was gone
            self.slime.back();
            self.away = false;
            self.aim(self.view(), false);
            self.body.jump();
        }
        if show && !self.shown {
            crash::detail(|| "comes out".into());
            self.shown = true;
            self.paint()?;
            self.windows.show();
        } else if !show && self.shown && !self.away {
            crash::detail(|| format!("hides: {}", self.why_hidden()));
            // comes back closed and still
            self.stop_typing();
            self.let_keys_go();
            self.brain.forget();
            (self.held, self.hover, self.pointer_close) = (None, None, false);
            (self.pull, self.hand, self.over) = (None, None, false);
            self.slime.quiet();
            // nobody can see them any more, so they're asked elsewhere
            for q in std::mem::take(&mut self.questions) {
                crash::detail(|| "a question goes back unanswered".into());
                self.ended(q.entry, unasked(&q.question));
                let _ = q.reply.send(Reply::No);
            }
        }
        // it can change its mind halfway
        self.away = !show && self.shown;
        Ok(())
    }

    fn find_screen(&mut self) -> Result<()> {
        // for a moment while screens are being changed there can be none
        if let Some(s) = find_screen(&self.settings, Some(&self.screen))
            && s != self.screen
        {
            self.go_to_screen(s)?;
        }
        Ok(())
    }

    fn go_to_screen(&mut self, s: Screen) -> Result<()> {
        crash::detail(|| {
            let [left, top, right, bottom] = s.area;
            let (wide, high) = (right - left, bottom - top);
            format!("goes to a screen of {wide} x {high} at {left}, {top}, scale {:.2}", s.scale)
        });
        self.canvas.move_to(s.clone())?;
        self.light.move_to(&s);
        if s.scale != self.screen.scale {
            self.thumbs.clear();
            self.icons.clear();
        }
        if s.edge != self.screen.edge {
            // the one at the old edge is gone, so it comes out of the new one
            self.body = in_edge(&self.settings, &self.brain);
        }
        self.screen = s;
        self.drawn = None;
        Ok(())
    }

    /// False when it's time to quit.
    fn handle(&mut self, event: Event) -> Result<bool> {
        let touch = matches!(
            event,
            Event::Down(..)
                | Event::Up(..)
                | Event::MiddleClick
                | Event::RightClick(..)
                | Event::Wheel(_)
                | Event::Swipe(_)
                | Event::DragOver(true)
        );
        if touch && self.away {
            return Ok(true);
        }
        match event {
            Event::Down(x, y) => self.press(x, y),
            Event::Up(x, y) => self.release(x, y),
            Event::Lost => {
                (self.held, self.hand) = (None, None);
                self.slime.let_go();
                if self.pull.take().is_some() {
                    self.glides.pulled.aim(0.0);
                }
            }
            Event::MiddleClick => match self.settings.middle {
                Middle::Toggle => self.toggle(),
                Middle::Next => self.media.ask(Ask::Next),
                Middle::Mute => self.click(Button::Mute),
                Middle::Nothing => {}
            },
            Event::RightClick(x, y) => {
                let file = match self.find_pixel(x, y) {
                    Some(Hit::Button(Button::Tile(i) | Button::Remove(i))) => {
                        self.shelf.get(i).cloned()
                    }
                    Some(Hit::Button(Button::Peeked)) => self.peeked(),
                    _ => None,
                };
                match file {
                    Some(f) => {
                        let mut becomes = shelf::becomes(&f);
                        becomes.retain(|_| self.bmux.is_there());
                        let (press, others) = (shelf::is_for_press(&f), self.shelf.len() > 1);
                        self.show_menu(Menu::file(&becomes, press, others), Some(f))?;
                    }
                    None => self.main_menu()?,
                }
            }
            Event::Key(c) => self.key(c),
            Event::Press(key, ctrl, shift) => self.press_key(VIRTUAL_KEY(key), ctrl, shift),
            Event::Shortcut(d) => self.deed(d)?,
            Event::KeysLost => {
                self.stop_typing();
                let stays = self.closes().is_some_and(|(how, _)| how != Closes::Pointer);
                if self.keys.take().is_some() && !self.over && !stays {
                    self.brain.close();
                }
            }
            Event::Wheel(by) => self.wheel(by),
            Event::Swipe(by) => self.swiped(by),
            Event::DragOver(over) => self.dropping = over,
            Event::Dropped(files) => {
                self.leave_peek();
                self.put_on_shelf(files);
                self.more.pane = places::Pane::Files;
                self.brain.open(Tab::Shelf);
            }
            Event::Copied => {
                if self.remember_copied() && self.settings.copied {
                    self.see_copied();
                }
            }
            Event::Picture => {
                self.hear_shots();
                self.hear_peek();
                for p in self.pictures.ready() {
                    let app = p.path.to_string_lossy().into_owned();
                    if let Some(icon) = self.icons.get_mut(&app) {
                        *icon = Some(p);
                        if self.listening.last().is_some_and(|s| s.app == app) {
                            self.fades.badge.again();
                        }
                        continue;
                    }
                    if let Some(place) = self.thumbs.get_mut(&p.path) {
                        *place = Some(p);
                    }
                }
            }
            Event::Light(by_someone) => {
                if by_someone {
                    self.show_level(Slider::Light);
                }
            }
            Event::Gadgets => self.see_gadgets(),
            Event::Converted => {
                for files in self.bmux.done.try_iter().collect::<Vec<_>>() {
                    let Some(first) = files.first().cloned() else {
                        let (icon, tap) = (Icon::Shelf, Tap::Open(Tab::Shelf));
                        let words = self.smile("bmux couldn’t convert that", ":(");
                        self.say(words, icon, tap, None);
                        continue;
                    };
                    self.put_on_shelf(files);
                    let words = format!("{} is ready", shelf::name(&first));
                    let words = self.smiling(words, ":)");
                    self.say(words, Icon::Photo(None), Tap::Open(Tab::Shelf), Some(first));
                }
                self.hear_zips();
            }
            Event::Command => self.hear_commands()?,
            Event::Update => {
                let was = self.updater.status;
                let ready = self.updater.hear();
                self.see_update_end(was);
                if ready && let Status::Ready(v) = self.updater.status {
                    // whoever wants them installed gets that as soon as they're idle
                    if self.settings.updates != Updates::Alone {
                        let words =
                            self.smile(&format!("Island {v} is here, click to restart"), ":)");
                        self.say(words, Icon::Restart, Tap::Update, None);
                    }
                    self.see_update();
                }
            }
            Event::Words => {
                for (song, words) in self.lookup.found.try_iter().collect::<Vec<_>>() {
                    if self.words.as_ref().is_some_and(|(w, _)| *w == song) {
                        (self.words, self.heard) = (Some((song, words)), None);
                        self.asks_words = false;
                    }
                }
            }
            Event::Stats => {
                self.hear_stats();
                self.hear_faces();
            }
            Event::Next => self.hear_next(),
            Event::Loads => self.hear_loads(),
            Event::Calendar => self.hear_calendars(),
            Event::Map => self.hear_maps(),
            Event::Hub => self.hear_hub(),
            Event::Offer => self.hear_offers(),
            Event::Feed => self.hear_feeds(),
            Event::Colour => self.hear_picked(),
            Event::Weather => self.hear_weather(),
            Event::Picked => {
                for (what, file) in self.picker.picked.try_iter().collect::<Vec<_>>() {
                    match what {
                        For::Backup | For::Restore => self.picked_backup(what, file),
                        For::Over => self.stay_over(file, true),
                        For::Profile(i) => {
                            let mut base = self.base.clone();
                            if let Some(p) = base.profiles.get_mut(i)
                                && p.apps.len() < profiles::APPS
                                && !p.apps.iter().any(|a| same_app(a, &file))
                            {
                                p.apps.push(file);
                                self.put(base)?;
                            }
                        }
                        For::Look => {
                            let code = std::fs::read(&file).unwrap_or_default();
                            let well = self.use_look(&String::from_utf8_lossy(&code));
                            self.went(Part::OpenLook, well);
                        }
                        For::Save(code) => {
                            let done = std::fs::write(&file, code).is_ok();
                            self.went(Part::SaveLook, done);
                            let words =
                                if done { "Your look is saved" } else { "That didn’t work" };
                            self.tell_of_change(words.into(), None);
                        }
                    }
                }
                self.hear_backups()?;
            }
            Event::Volume => self.hear_volume(),
            Event::Speaker => {
                crash::detail(|| "the sound moved to another device".into());
                self.hearing.device_changed();
                if let Some(s) = &mut self.sound {
                    s.find_devices();
                    // another device at another volume is not a change
                    self.volume = s.volume();
                }
                self.voices_at = None;
            }
            Event::Song => {
                for app in self.media.apps().unwrap_or_default() {
                    if !self.apps.contains(&app) {
                        self.apps.push(app);
                    }
                }
                if let Some(song) = self.media.news() {
                    let now = self.now();
                    if self.listening.update(song, now) {
                        crash::detail(|| {
                            let s = self.listening.last();
                            let has = |on, words| if on { words } else { "" };
                            let plays = s.is_some_and(|s| s.playing);
                            format!(
                                "another song: {}{}{}",
                                if plays { "plays" } else { "paused" },
                                has(s.is_some_and(|s| s.timeline.is_none()), ", no times"),
                                has(s.is_some_and(|s| s.artist.is_empty()), ", no artist")
                            )
                        });
                        self.fades.fresh.again();
                        self.song_since = now;
                        self.starts_song();
                        self.named = (None, false);
                        self.sought.0 = 0;
                        if let Some(s) = self.listening.last() {
                            self.order.hear(&s.spot);
                        }
                        self.measure_names();
                        let plays = self.listening.last().is_some_and(|s| s.playing);
                        if plays && self.settings.peek && !self.settings.show_song {
                            self.peeks_until = now + PEEK;
                        }
                        self.voices_at = None;
                        self.see_voices();
                        self.note_player();
                    }
                    self.find_words();
                }
            }
            Event::TrayLost => self.tray.add(),
            Event::ScreensChanged => {
                crash::detail(|| "the screens changed".into());
                self.find_screen()?;
            }
            Event::SettingsChanged => {
                self.see_motion();
                self.windows_accent = store::accent().map_or(PEACH, lifted);
                self.find_screen()?;
            }
            Event::Menu => self.main_menu()?,
        }
        Ok(true)
    }

    fn see_copied(&mut self) {
        match others::copied(self.windows.island) {
            Some(Clip::Colour(c)) => {
                let words = format!("#{:02X}{:02X}{:02X}", c[0], c[1], c[2]);
                self.say(words, Icon::Swatch(c), Tap::Open(Tab::Shelf), None);
            }
            Some(Clip::Link(site, all)) => {
                let logo = Mark::site(&site).map(Logo::Mark);
                self.say_for(logo, format!("Open {site}"), Icon::Link, Tap::Link(all));
            }
            None => {}
        }
    }

    fn see_gadgets(&mut self) {
        let Some(now) = self.gadget_news.try_iter().last() else { return };
        if self.knows_gadgets
            && let Some(g) = gadget::news(&self.gadgets, &now)
        {
            let words = format!("{}, {}%", g.name, g.percent);
            self.say(words, Icon::Headphones(g.percent), Tap::Open(Tab::Controls), None);
        }
        self.knows_gadgets = true;
        self.gadgets = now;
    }

    fn show_menu(&mut self, menu: Menu, file: Option<PathBuf>) -> Result<()> {
        if let Some((mut old, _)) = self.menu.take() {
            old.close(true);
        }
        self.menu = Some((MenuWindow::open(menu, self.accent(), self.motion)?, file));
        Ok(())
    }

    fn main_menu(&mut self) -> Result<()> {
        let hidden = self.paused_until.is_some();
        let s = &self.settings;
        // only for those who use them
        let name = |(i, p): (usize, &Profile)| (Uses::One(i), p.name.clone());
        let mut profiles = Vec::new();
        if s.uses != Uses::None {
            profiles = vec![(Uses::None, "None".into()), (Uses::ByApp, "By app".into())];
            profiles.extend(s.profiles.iter().enumerate().map(name));
        }
        let menu = Menu::main(&s.timers, self.timers.len(), self.awake, hidden, s.hides, &profiles);
        self.show_menu(menu, None)
    }

    /// False when it's time to quit.
    fn panel_events(&mut self) -> Result<bool> {
        for (window, event) in panel::take_events() {
            if let Some((menu, file)) = self.menu.as_mut().filter(|(m, _)| m.window == window) {
                let file = file.clone();
                if let Some(act) = menu.handle(event)
                    && !self.act(act, file)?
                {
                    return Ok(false);
                }
            } else if let Some(s) = self.settings_window.as_mut().filter(|s| s.window == window)
                && let Some(wish) = s.handle(event)?
            {
                self.grant(wish)?;
            }
        }
        // they'd do something instead of being chosen
        if self.chooses_keys() == self.hears_keys {
            self.listen();
        }
        Ok(true)
    }

    /// Moves the menu and the settings window along.
    fn panels(&mut self) -> Result<Next> {
        let mut next = Next::Whenever;
        if let Some((menu, _)) = &mut self.menu {
            next = match menu.frame()? {
                Some(true) => Next::Refresh,
                Some(false) => Next::In(POINTER_CLOSE),
                None => {
                    self.menu = None;
                    Next::Whenever
                }
            };
        }
        if self.settings_window.is_some() {
            let facts = self.facts();
            if let Some(s) = &mut self.settings_window {
                next = match (s.frame(&facts)?, next) {
                    ((true, _), _) | (_, Next::Refresh) => Next::Refresh,
                    ((_, true), Next::Whenever) => Next::In(DANCE),
                    (_, next) => next,
                };
            }
        }
        Ok(next)
    }

    /// Says what a button does while the pointer rests on it.
    fn say_tip(&mut self) -> Result<Next> {
        let over = if self.settings.tips { self.over_sign() } else { None };
        let held = self.settings_window.as_ref().is_some_and(|s| s.over().1);
        let left = self.tips.follow(over.map(|o| o.0), held || self.held.is_some(), self.now());
        let words = over.map(|o| o.1).filter(|_| left == Some(0.0));
        if self.tip.is_none() && words.is_some() {
            self.tip = Some(TipWindow::new()?);
        }
        let comes = match &mut self.tip {
            Some(tip) => tip.say(words, self.motion)?,
            None => false,
        };
        Ok(match left {
            _ if comes => Next::Refresh,
            Some(left) if words.is_none() => Next::In(Duration::from_secs_f64(left)),
            _ => Next::Whenever,
        })
    }

    /// The button the pointer is on, if that has no words.
    fn over_sign(&self) -> Option<(Over, &'static str)> {
        if self.menu.is_some() {
            return None;
        }
        if let Some(p) = self.settings_window.as_ref().and_then(|s| s.over().0) {
            return Some((Over::Settings(p), tips::part(p)?));
        }
        let arrows = self.keys.as_ref().is_some_and(|k| k.at.is_some());
        let there = self.shown && !self.away && self.over && !self.lies_over;
        let Some(Hit::Button(mut b)) = self.hover.filter(|_| there && !arrows) else {
            return None;
        };
        if self.shows_around() {
            return None;
        }
        let going = |i| self.all().get(self.going_from + i).cloned();
        let voice = |i: Option<usize>| i.and_then(|i| self.voices.get(i)).map(|v| v.volume);
        if let Button::End(i) = b
            && going(i) == Some(Going::Song)
        {
            b = Button::Toggle;
        }
        if let Button::End(i) = b
            && matches!(going(i), Some(Going::Task(id)) if id == voice::VOICE)
        {
            b = Button::Record;
        }
        let on = match b {
            Button::Toggle => self.listening.last().is_some_and(|s| s.playing),
            Button::Mute if self.own_here() => voice(self.own).is_some_and(|v| v.muted),
            Button::Mute => self.volume.is_some_and(|v| v.muted),
            Button::App(i) => voice(Some(i)).is_some_and(|v| v.muted),
            Button::Microphone => self.call_muted(),
            Button::Like => self.heart() == Heart::On,
            Button::Record => self.records(),
            Button::End(i) => matches!(going(i), Some(Going::Timer(_))),
            Button::Pin(i) | Button::RowEnd(i) => self.row_is_on(i),
            _ => false,
        };
        Some((Over::Island(b), tips::button(self.view(), b, on)?))
    }

    /// Whether the island stays over this program when that fills the screen.
    fn stay_over(&mut self, file: String, on: bool) {
        self.change(|s| {
            s.over.retain(|o| !same_app(o, &file));
            if on && s.over.len() < OVER {
                s.over.push(file);
            }
        });
        self.taken = self.is_taken();
    }

    /// The programs the island stays over and a few others that run, with names.
    fn programs(&mut self) -> [Vec<(String, String)>; 2] {
        const RUNNING: usize = 6;
        const FRESH: Duration = Duration::from_secs(2);
        let window = self.settings_window.as_ref();
        let own = match window.map(SettingsWindow::section) {
            Some(Section::Hiding) => Some(self.settings.over.clone()),
            Some(Section::Profiles) => {
                let open = window.and_then(SettingsWindow::profile);
                open.and_then(|i| self.settings.profiles.get(i)).map(|p| p.apps.clone())
            }
            _ => None,
        };
        let Some(own) = own else {
            self.running = (Vec::new(), None);
            return Default::default();
        };
        if self.running.1.is_none_or(|t| t.elapsed() > FRESH) {
            self.running = (over::running(), Some(Instant::now()));
        }
        let mut others = self.running.0.clone();
        others.retain(|f| !own.iter().any(|o| same_app(o, f)));
        others.truncate(RUNNING);
        [own, others].map(|files| {
            let name = |file: String| {
                let name = self.called.entry(file.clone());
                let name = name.or_insert_with(|| others::name_of(&file)).clone();
                (file, name)
            };
            files.into_iter().map(name).collect()
        })
    }

    fn facts(&mut self) -> Facts {
        let [over, running] = self.programs();
        let senders = self.senders();
        let spoke = self.history.speakers();
        let joined = |a: &Ally| match *a {
            Ally::Agent(a) => matches!(self.links[a as usize], Link::On | Link::Old),
            a => self.is_linked(a),
        };
        let joined: Vec<_> = Ally::ALL.into_iter().filter(joined).collect();
        let (chosen, quiet) = (&self.settings.apps, &self.settings.quiet);
        let cards = apps::directory(chosen, &self.apps, &spoke, quiet, &joined);
        let mut logos: Vec<_> = cards.iter().filter(|c| c.seen).map(|c| &c.logo).collect();
        logos.extend(self.past.iter().map(|(_, e)| &e.logo));
        logos.extend(senders.iter().map(|(_, app, _)| app));
        let mut logos: Vec<_> = logos.into_iter().filter(|l| !l.is_empty()).cloned().collect();
        logos.extend(over.iter().chain(&running).map(|(file, _)| file.clone()));
        logos.sort();
        logos.dedup();
        logos.retain(|l| Mark::named(l).is_none());
        // the newest ones matter most, but nobody has that many
        logos.truncate(100);
        logos.iter().for_each(|l| self.find_icon(l.clone()));
        let picture = |l: String| self.icon(&l).map(|p| (l, Emblem::Picture(p)));
        let pictures = logos.into_iter().filter_map(picture).collect();
        let playing = self.previews().then(|| self.playing(true, true)).flatten();
        Facts {
            cards,
            pictures,
            history: self.past.clone(),
            minute: unix() / 60,
            links: self.links,
            tells: self.settings.tells,
            settings: {
                let mut set = self.settings.clone();
                set.song_early = self.song_early();
                // the choices are about the one that's folded out
                let open = self.settings_window.as_ref().and_then(SettingsWindow::watch);
                if let Some(w) = open.and_then(|i| set.watches.get(i)) {
                    set.tells = w.tells;
                }
                set
            },
            starts: self.starts,
            keys_taken: self.keys_taken,
            screen: match self.screens.iter().position(|s| s.name == self.screen.name) {
                _ if self.settings.follows => 0,
                at => at.map_or(1, |i| i + 1),
            },
            screens: self.screens.clone(),
            palette: self.palettes[1],
            accent: self.accent(),
            accents: [
                self.windows_accent,
                self.listening.last().map_or(PEACH, |s| lifted(s.accent)),
            ],
            // names stand still there
            playing: playing.map(|p| Playing { slides: [None; 3], ..p }),
            voices: self.previews().then(|| self.voices(true)).flatten(),
            volume: self.volume,
            update: self.updater.status.words(self.updater.able),
            updating: self.updater.status.work(),
            updates: self.updater.able != Able::Store,
            dev: island::program::update::DEV,
            over,
            running,
            bar: self.changed.as_ref().map(|(words, back, _)| (words.clone(), *back)),
            profile: self.profile,
            calendars: self.calendar_facts(),
            snippets: self.snippet_facts(),
            outputs: self.output_facts(),
            senders,
            refused: self.more.told_by.refused,
            hub: self.hub_facts(),
            spotify: self.scout.link,
            google: self.more.google.link,
            only_main: self.more.google.listed.only_main,
            backup: self.backup_facts(),
            feeds: self.more.feeds.facts(),
            likes: self.scout.likes,
            here: self.airs.iter().find(|a| a.place == Place::Here).and_then(|a| match &a.told {
                Some(Told::Weather(_, name)) => Some(name.clone()),
                Some(Told::Nowhere) => Some(String::new()),
                _ => None,
            }),
        }
    }

    /// On this page.
    fn show_settings(&mut self, page: Section) -> Result<()> {
        self.brain.close();
        self.open_settings()?;
        if let Some(s) = &mut self.settings_window {
            s.go_to(page);
        }
        Ok(())
    }

    /// On the page of this app.
    fn show_app(&mut self, name: &str) -> Result<()> {
        self.show_settings(Section::Apps)?;
        if let Some(s) = &mut self.settings_window {
            s.show_app(name);
        }
        Ok(())
    }

    fn open_settings(&mut self) -> Result<()> {
        if let Some(s) = &self.settings_window {
            s.to_front();
            return Ok(());
        }
        self.starts = store::starts_with_windows();
        self.see_agents();
        self.screens = screens::all();
        // those with a word in the settings come first from now on, but no card
        // moves while it's clicked
        self.apps = self.settings.apps.known(&self.apps);
        let facts = self.facts();
        let icon = self.tray.large;
        // where you just were
        let screen = screens::pointer().and_then(|(x, y)| screens::at(x, y));
        let screen = screen.unwrap_or_else(|| self.screen.clone());
        self.settings_window = Some(SettingsWindow::open(&screen, icon, &facts, self.motion)?);
        Ok(())
    }

    /// Does what was picked in the menu. False when it's time to quit.
    fn act(&mut self, act: Act, file: Option<PathBuf>) -> Result<bool> {
        match act {
            Act::Timer(minutes) => {
                let now = self.now();
                self.start_timer(Timer::minutes(minutes, now));
            }
            Act::StopTimer => self.stop_timers(),
            Act::Awake(on) => self.stay_awake(on),
            Act::Colour => self.pick_colour(),
            Act::Text => self.read_screen(),
            Act::Tuck(hides) => self.tuck_in(hides),
            Act::Profile(uses) => {
                let words = match uses {
                    Uses::None => "No profile any more".to_owned(),
                    Uses::ByApp => "The profile goes by the app".to_owned(),
                    Uses::One(i) => {
                        let name = self.base.profiles.get(i).map_or("", |p| &p.name);
                        format!("{name} is on")
                    }
                };
                self.put(Settings { uses, ..self.base.clone() })?;
                self.say(words, Icon::Look, Tap::Nothing, None);
            }
            Act::Hide => {
                self.paused_until = Some(Instant::now() + PAUSE);
                self.look_around()?;
            }
            Act::ShowAgain => {
                self.paused_until = None;
                self.look_around()?;
            }
            Act::Settings => self.open_settings()?,
            Act::Quit => {
                crash::detail(|| "asked to quit in the menu".into());
                self.leaving = true;
                self.look_around()?;
            }
            Act::Open
            | Act::Peek
            | Act::ShowInFolder
            | Act::Copy
            | Act::Convert(_)
            | Act::Press
            | Act::Zip
            | Act::ZipAll
            | Act::Remove => {
                let Some(file) = file else { return Ok(true) };
                match act {
                    Act::Peek => {
                        // the pointer is still on the menu, and Space closes it again
                        if self.keys.is_none() {
                            self.take_keys()?;
                        }
                        self.peek_at(file);
                        self.brain.stay();
                    }
                    Act::Zip => self.zip(vec![file]),
                    Act::ZipAll => {
                        self.tidy();
                        self.zip(self.shelf.all().to_vec());
                    }
                    Act::ShowInFolder => others::show_in_folder(&file),
                    Act::Copy => carry::copy(&[file]),
                    Act::Convert(to) => self.bmux.convert(file, to, self.windows.island),
                    Act::Press => {
                        // a web page can't be handed a file, but it takes one that's pasted
                        carry::copy(&[file]);
                        others::open(others::PRESS);
                        let words = "Copied, now paste it there with Ctrl + V".into();
                        self.say(words, Icon::Words, Tap::Nothing, None);
                    }
                    Act::Remove => {
                        self.shelf.remove(&file);
                        self.store.write_shelf(&self.shelf);
                    }
                    _ => others::open(&file.to_string_lossy()),
                }
            }
        }
        Ok(true)
    }

    /// Does what someone chose in the settings, and shows what became of it.
    fn grant(&mut self, wish: Wish) -> Result<()> {
        let (dial, part) = match &wish {
            Wish::Dial(d, _) | Wish::Step(d, _) | Wish::Set(d) => (Some(*d), None),
            Wish::Click(
                p @ (Part::Look(_)
                | Part::Pick(..)
                | Part::Toggle(_)
                | Part::Less(_)
                | Part::More(_)
                | Part::UsualTimes(_)),
            ) => (None, Some(*p)),
            Wish::Places(_) | Wish::Tiles(_) | Wish::Clocks(_) | Wish::Watches(_) => (None, None),
            Wish::Click(p @ (Part::UsualPick(_) | Part::UsualSmall | Part::NoKeys(_))) => {
                self.named_change = name_of(None, Some(*p)).map(|n| self.names_change(n));
                return self.fulfil(wish);
            }
            _ => return self.fulfil(wish),
        };
        // a bar that's dragged is saved once it's let go
        self.named_change = name_of(dial, part).map(|n| self.names_change(n));
        let section = self.settings_window.as_ref().map(|s| s.page_of(dial, part));
        self.fulfil(wish)?;
        self.more.pane = match part {
            Some(Part::Toggle(Toggle::Notebook)) => places::Pane::Notes,
            Some(Part::Toggle(Toggle::Clipboard)) => places::Pane::Copied,
            Some(Part::Toggle(Toggle::Loads)) => places::Pane::Loads,
            Some(Part::Toggle(Toggle::Screenshots | Toggle::KeepsLoads)) => places::Pane::Files,
            _ => self.more.pane,
        };
        if let Some(sample) = section.and_then(|s| Sample::of(s, dial, part)) {
            self.sample(sample);
        }
        if part == Some(Part::Toggle(Toggle::Missed)) && self.misses() {
            self.more.told_by.looks = true;
        }
        if part == Some(Part::Toggle(Toggle::Tips)) {
            self.tips.again();
        }
        if part == Some(Part::Toggle(Toggle::Smileys)) {
            let words = if self.settings.smileys { "Smileys are on" } else { "Smileys are off" };
            self.say(self.smile(words, ":)"), Icon::Look, Tap::Nothing, None);
        }
        if part == Some(Part::Toggle(Toggle::Performance)) {
            let on = self.settings.performance;
            let words = if on { "Performance mode is on" } else { "Performance mode is off" };
            self.say(words.into(), Icon::Look, Tap::Nothing, None);
        }
        let toasts = matches!(part, Some(Part::Toggle(Toggle::Toasts | Toggle::ToastWords)));
        if toasts && self.settings.toasts {
            self.show_sample_toast();
        }
        Ok(())
    }

    /// What it says about a change, and where that went.
    fn names_change(&self, name: &str) -> String {
        match self.profile.and_then(|i| self.base.profiles.get(i)) {
            Some(p) => format!("{name}, changed in {}", p.name),
            None => format!("{name}, changed"),
        }
    }

    /// Opens what was just changed, for a while.
    fn sample(&mut self, sample: Sample) {
        let now = self.now();
        let busy = self.shows_around() || !self.questions.is_empty() || self.keys.is_some();
        if busy || self.typing.is_some() || !self.can_call() {
            return;
        }
        let tab = match sample {
            Sample::Page(tab) => tab,
            Sample::Large => Tab::Music,
            Sample::Change => Tab::Hub,
            Sample::Days(_) => Tab::Calendar,
            Sample::Small => {
                self.brain.close();
                self.calls_until = now + PREVIEW;
                return;
            }
        };
        let there = match tab {
            Tab::Music => self.listening.song(now).is_some(),
            Tab::Going => !self.all().is_empty() || self.misses(),
            Tab::Weather => self.settings.weather,
            Tab::Calendar => self.has_calendars(),
            Tab::Hub => self.has_hub(),
            _ => true,
        };
        if !there {
            return;
        }
        // someone opened it already
        let open = self.brain.page_open();
        if open == Some(tab) && self.brain.shows_until().is_none() {
            return;
        }
        // as much room as the largest of them needs
        let (half, high) = match sample {
            Sample::Large | Sample::Days(_) => (large::WIDE / 2.0 + 20.0, large::HIGH + 20.0),
            Sample::Change => (places::WIDTH / 2.0 + 40.0, 330.0),
            _ => (places::WIDTH / 2.0 + 40.0, 250.0),
        };
        let sideways = self.screen.edge.sideways();
        let (half, high) = if sideways { (high / 2.0, half * 2.0) } else { (half, high) };
        let (screen, middle) = (self.screen.clone(), self.middle());
        let over = |x: i32, y: i32| {
            let (along, deep) = screen.hung(x, y);
            (along - middle).abs() < half && (0.0..high).contains(&deep)
        };
        // it mustn't come up right where someone is working
        if screens::pointer().is_some_and(|(x, y)| over(x, y)) {
            return;
        }
        if open != Some(tab) {
            self.open(tab);
        }
        if matches!(sample, Sample::Large | Sample::Days(_)) {
            self.widen(true);
        }
        if let Sample::Days(map) = sample {
            self.show_days(map);
        }
        if sample == Sample::Change {
            self.show_example();
        }
        self.brain.show(tab, now + PREVIEW);
        let window = self.settings_window.as_ref().and_then(|s| screens::area_of(s.window));
        self.lies_over = window.is_some_and(|[left, top, right, bottom]| {
            let (x, y) = screen.on_edge(middle);
            over(x.clamp(left, right.max(left)), y.clamp(top, bottom.max(top)))
        });
    }

    fn fulfil(&mut self, wish: Wish) -> Result<()> {
        let part = match wish {
            Wish::Close => {
                self.settings_window = None;
                return Ok(());
            }
            Wish::Step(Dial::SongEarly, part) => {
                let mut set = Settings::default();
                Dial::SongEarly.set(&mut set, part);
                self.time_song(set.song_early.unwrap_or_default());
                // it's no setting that could be taken back
                self.named_change = None;
                return Ok(());
            }
            Wish::Dial(d, part) => {
                d.set(&mut self.settings, part);
                if matches!(d, Dial::Size | Dial::Place) {
                    self.find_screen()?;
                }
                return Ok(());
            }
            Wish::Step(d, part) => {
                d.set(&mut self.settings, part);
                self.save();
                self.follow_settings();
                self.find_screen()?;
                return Ok(());
            }
            Wish::Keys(d, keys) => {
                if self.settings.keys.of(d) != keys {
                    self.change(|s| s.keys.set(d, keys));
                }
                return Ok(());
            }
            Wish::Set(d) => {
                self.save();
                self.follow_settings();
                if d == Dial::Loud {
                    self.hear_ring();
                }
                if matches!(d, Dial::Bounce | Dial::Pace) {
                    // so there's something to see
                    let (icon, tap) = (Icon::Look, Tap::Open(Tab::Music));
                    self.say("It moves like this now".into(), icon, tap, None);
                }
                return Ok(());
            }
            Wish::Flip(id, apps::Kind::Tool) => {
                self.change(|s| {
                    let before = s.quiet.len();
                    s.quiet.retain(|q| !q.eq_ignore_ascii_case(&id));
                    if s.quiet.len() == before {
                        s.quiet.push(id);
                    }
                });
                return Ok(());
            }
            Wish::Flip(id, _) => {
                self.change(|s| {
                    // what it says may have been off as well
                    let (before, name) = (s.quiet.len(), apps::name(&id));
                    if Ally::ALL.iter().any(|a| a.app() == name) {
                        s.quiet.retain(|q| !q.eq_ignore_ascii_case(&name));
                    }
                    if s.quiet.len() == before || !s.apps.count(&id) {
                        s.apps.flip(&id);
                    }
                });
                return Ok(());
            }
            Wish::Connect(agent) => {
                self.connect(agent, self.links[agent as usize] != Link::On);
                return Ok(());
            }
            Wish::Over(file, on) => {
                self.stay_over(file, on);
                return Ok(());
            }
            Wish::Profiles(profiles, uses) => {
                let before = self.base.clone();
                self.put(Settings { profiles, uses, ..before.clone() })?;
                self.undo.note(before);
                self.tell_of_change("Your profiles are changed".into(), Some(false));
                return Ok(());
            }
            Wish::BrowseFor(i) => {
                if let Some(s) = &self.settings_window {
                    self.picker.ask(For::Profile(i), s.window);
                }
                return Ok(());
            }
            Wish::Places(all) => {
                self.change(|s| s.places = all);
                return Ok(());
            }
            Wish::Tiles(all) => {
                self.change(|s| s.cards = all);
                self.sample(Sample::Page(Tab::Home));
                return Ok(());
            }
            Wish::Watches(all) => {
                self.change(|s| s.watches = all);
                return Ok(());
            }
            Wish::Clocks(all) => {
                self.change(|s| {
                    // a town without a card would be for nothing
                    if !all.is_empty() {
                        settings::add_card(&mut s.cards, Card::Clocks);
                    }
                    s.clocks = all;
                });
                return Ok(());
            }
            Wish::Click(part) => part,
        };
        match part {
            Part::Look(look) => self.change(|s| s.look = look),
            Part::Pick(Pick::Screen, 0) => self.change(|s| (s.screen, s.follows) = (None, true)),
            Part::Pick(Pick::Screen, i) => {
                if let Some(name) = self.screens.get(i - 1).map(|s| s.name.clone()) {
                    self.change(|s| (s.screen, s.follows) = (Some(name), false));
                    self.find_screen()?;
                }
            }
            Part::Pick(p @ Pick::Edge, i) => {
                self.change(|s| p.set(s, i));
                self.find_screen()?;
            }
            Part::Pick(p @ Pick::Profile, i) => {
                let before = self.base.clone();
                let mut base = before.clone();
                p.set(&mut base, i);
                self.put(base)?;
                self.undo.note(before);
            }
            Part::UsualPick(Pick::Deal) => self.change(|s| s.cards = settings::CARDS.to_vec()),
            Part::UsualSmall => self.change(|s| s.small = settings::SMALL),
            Part::UsualPick(p @ Pick::Profile) => {
                self.fulfil(Wish::Click(Part::Pick(p, 0)))?;
            }
            Part::Undo => self.step_back(false)?,
            Part::Redo => self.step_back(true)?,
            Part::CopyLook => {
                let done = others::copy_words(self.windows.island, &code(&self.settings));
                self.went(part, done);
                let words = match done {
                    true => "Copied. Paste it wherever you like",
                    false => "That couldn’t be copied",
                };
                self.tell_of_change(words.into(), None);
            }
            Part::PasteLook => {
                let code = others::pasted(self.windows.island).unwrap_or_default();
                let well = self.use_look(&code);
                self.went(part, well);
            }
            Part::SaveLook | Part::OpenLook => {
                let what = match part {
                    Part::SaveLook => For::Save(code(&self.settings)),
                    _ => For::Look,
                };
                if let Some(s) = &self.settings_window {
                    self.picker.ask(what, s.window);
                }
            }
            Part::Pick(Pick::Kept, i) => {
                self.change(|s| Pick::Kept.set(s, i));
                self.keep_history();
            }
            Part::Pick(Pick::Hides, i) => self.tuck_in(i == 1),
            Part::Pick(Pick::Titles, i) => {
                self.change(|s| Pick::Titles.set(s, i));
                self.song_since = self.now();
            }
            // so they reach the window
            Part::NoKeys(d) => self.change(|s| s.keys.set(d, None)),
            Part::Backup
            | Part::RecoveryKey
            | Part::Passkey
            | Part::Restore
            | Part::Cloud
            | Part::Fetch
            | Part::Wipe => {
                self.click_backup(part);
            }
            Part::Reset => {
                // profiles go as well, and with them whichever was in use
                self.named_change = Some("Everything is as it came".into());
                self.profile = None;
                self.change(|s| *s = Settings { guided: true, ..Settings::default() });
                self.find_screen()?;
            }
            Part::Report => others::report(),
            Part::Written => {
                if !crash::log().exists() {
                    crash::note("nothing went wrong so far");
                }
                others::open(&crash::log().to_string_lossy());
            }
            Part::Check => self.get_update(),
            // a dev build has no page
            Part::News if island::program::update::DEV || self.updater.able == Able::Source => {
                others::open(&format!("{}/latest", island::program::update::RELEASES));
            }
            Part::News => others::open(&Newest::page(Version::this())),
            Part::Pick(Pick::Who, i) => {
                let known = self.apps.clone();
                self.change(|s| s.apps.choose(Who::ALL[i], &known));
            }
            Part::Fold => self.change(|s| s.sidebar = !s.sidebar),
            Part::Site(i) => others::open([LRCLIB, LASTWAVE][i]),
            Part::Origin(s) => others::open(s.home()),
            Part::Browse => {
                if let Some(s) = &self.settings_window {
                    self.picker.ask(For::Over, s.window);
                }
            }
            Part::Calendar => self.add_calendar(),
            Part::Uncalendar(i) => self.remove_calendar(i),
            Part::Unsnip(i) => self.remove_snippet(i),
            Part::Shade(i) => self.shade_calendar(i),
            Part::Output(i) => self.leave_out(i),
            Part::Sender(i) => self.flip_sender(i),
            Part::Banners => {
                let refused = self.more.told_by.refused;
                others::open(if refused { MAY_READ } else { BANNERS });
            }
            Part::Colour => self.pick_colour(),
            Part::Text => self.read_screen(),
            Part::Week => {
                self.open_week();
                self.wait_for_pointer()?;
            }
            Part::Wrap => {
                self.open_wrap(None);
                self.wait_for_pointer()?;
            }
            Part::Unweek => {
                self.forget_week();
                self.went(part, true);
                self.tell_of_change("What was counted is gone".into(), None);
            }
            Part::Location => others::open(LOCATION),
            Part::Spotify => self.link_spotify(),
            Part::Google => self.link_google(),
            Part::Feed(feed) => self.link_feed(feed),
            Part::Steps(feed) => others::open(&feed.guide()),
            Part::Dashboard => others::open(island::music::next::DASHBOARD),
            Part::Address => {
                let done = others::copy_words(self.windows.island, island::music::next::BACK);
                self.went(part, done);
            }
            Part::Forecasts => others::open(SITE),
            Part::Towns => others::open(island::day::weather::LIST),
            Part::Files => {
                if !self.store.path.exists() {
                    self.save();
                }
                others::show_in_folder(&self.store.path);
            }
            Part::Clear => {
                self.history.clear();
                self.see_history();
            }
            // the window sees to those itself
            Part::Keys(_)
            | Part::Open(_)
            | Part::Step(..)
            | Part::Back
            | Part::Connect
            | Part::Log
            | Part::Search
            | Part::Kind(_)
            | Part::Card(_)
            | Part::App(_)
            | Part::Add(_)
            | Part::Flip
            | Part::Which(_)
            | Part::Entry(_)
            | Part::Place(_)
            | Part::Grip(_)
            | Part::Unplace(_)
            | Part::Wide(_)
            | Part::Untile(_)
            | Part::Unclock(_)
            | Part::Find
            | Part::Found(_)
            | Part::Here
            | Part::Usual(_)
            | Part::Leaves(_)
            | Part::Stays(_)
            | Part::Profile(_)
            | Part::Rename
            | Part::Unprofile
            | Part::Without(_)
            | Part::With(_)
            | Part::BrowseFor
            | Part::Watch(_)
            | Part::Unwatch
            | Part::Branch(_)
            | Part::NewProfile => {}
            Part::GitHub => self.link_hub(),
            Part::Again => self.link_hub_again(),
            Part::Gh => self.borrow_hub(),
            Part::Repos => others::open(super::connect::github::CHOOSE),
            Part::Toggle(Toggle::Start) => self.start_with_windows(!self.starts),
            Part::Toggle(t) => self.change(|s| t.flip(s)),
            Part::Less(i) | Part::More(i) => self.change(|s| {
                if let Some(m) = minutes(s, i) {
                    let up = matches!(part, Part::More(_));
                    *m = if i >= ROUNDS { stepped_round(*m, up) } else { stepped(*m, up) };
                }
            }),
            Part::UsualTimes(rounds) => self.change(|s| {
                let usual = Settings::default();
                if rounds { s.focus = usual.focus } else { s.timers = usual.timers }
            }),
            Part::Delete => {
                self.history.clear();
                self.shelf.clear();
                self.stop_timers();
                self.timings = Timings::default();
                self.forget_more();
                self.forget_hub();
                self.base = Settings { guided: true, ..Settings::default() };
                self.undo.clear();
                self.changed = None;
                self.use_profile(None)?;
                self.find_screen()?;
                self.see_history();
                self.links = Agent::ALL.map(store::let_go);
                self.scout.unlink();
                self.store.forget();
                zips::forget();
            }
            Part::Hear => self.hear_ring(),
            Part::Guide => {
                self.settings_window = None;
                self.brain.close();
                (self.guide, self.touring) = (Some(Step::Welcome), None);
                self.paused_until = None;
                self.look_around()?;
            }
            Part::Licences => {
                // it has them along, as the program alone comes without any files
                let path = self.store.path.with_file_name("licences.txt");
                let all = [include_str!("../../LICENSE"), include_str!("../../THIRD-PARTY.txt")];
                if std::fs::write(&path, all.join("\n\n")).is_ok() {
                    others::open(&path.to_string_lossy());
                }
            }
            Part::File => {
                if !self.store.path.exists() {
                    self.save();
                }
                others::open(&self.store.path.to_string_lossy());
            }
            Part::Pick(p, i) => {
                self.change(|s| p.choose(s, i));
                if p == Pick::Rings {
                    self.hear_ring();
                }
            }
            Part::UsualPick(p) => self.change(|s| p.set(s, p.of(&Settings::default()))),
            Part::Section(_) | Part::Go(_) => {}
        }
        Ok(())
    }

    /// Whatever's too old for the history goes.
    fn keep_history(&mut self) {
        if let Ok(days) = self.settings.kept.word().parse()
            && self.history.keep(days, unix())
        {
            self.see_history();
        }
    }

    fn save(&mut self) {
        let base = self.settings.without(&self.base, self.profile);
        tell_changes("changed", &self.base, &base);
        self.settings.profiles = base.profiles.clone();
        let words = self.named_change.take();
        if Steps::is_one(&self.base, &base) {
            self.undo.note(std::mem::replace(&mut self.base, base));
            if self.settings_window.is_some() {
                let words = words.unwrap_or_else(|| "Changed".into());
                self.tell_of_change(words, Some(false));
            }
        } else {
            self.base = base;
        }
        if let Err(e) = self.store.write(&self.base) {
            super::tell(&format!("Couldn't save the settings.\n\n{e}"));
        }
    }
}
