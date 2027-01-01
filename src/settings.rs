//! Settings, kept as `name = value` lines so they're easy to edit by hand.
//! Anything missing or unreadable falls back to its default.

use crate::apps::{Apps, Who};
use crate::clip::{hex, hsl_code};
use crate::github::{Tell, Watch};
use crate::keys::{Deed, Shortcut, Shortcuts};
use crate::lang::Speech;
use crate::maps::Maps;
use crate::motion::Feel;
use crate::next::is_client;
use crate::places::{Sight, Tab};
use crate::profiles::{PROFILES, Profile, Uses};
use crate::song::{Colour, PEACH};
use crate::title::{Titles, When};
use crate::tuck::AFTER;
use crate::update::Updates;
use crate::weather::{Degrees, Near, Place};
use crate::zones::City;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Edge,
    Floating,
}

/// What the song's colours do behind it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Colours {
    #[default]
    Flow,
    Still,
    Off,
}

impl Colours {
    pub const ALL: &[Self] = &[Self::Flow, Self::Still, Self::Off];
    pub const NAMES: &[&str] = &["Flowing", "Still", "Off"];
}

/// The fewest and most bars next to a song on the small island.
pub const BARS: (u8, u8) = (3, 8);

/// A few to choose from, each with its word in the file and its name in the
/// settings. The first is how it comes.
macro_rules! choice {
    ($(#[$about:meta])* $name:ident { $($(#[$note:meta])* $one:ident = $word:literal, $words:literal;)+ }) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum $name {
            #[default]
            $($(#[$note])* $one,)+
        }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$one),+];
            pub const NAMES: &[&str] = &[$($words),+];

            pub fn word(self) -> &'static str {
                match self { $(Self::$one => $word),+ }
            }

            fn read(word: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|o| o.word() == word)
            }
        }
    };
}

choice! {
    /// What makes the big player go away, or a big page.
    Closes {
        Pointer = "pointer", "When the pointer leaves";
        Click = "click", "When you click elsewhere";
        Timer = "timer", "After a while";
        Never = "never", "Only when you close it";
    }
}
choice! {
    /// The colours of what's new and gone in a change.
    Dye {
        /// Those of Pierre, whose way to show changes this follows.
        Pierre = "pierre", "Pierre";
        Island = "island", "Like the island";
        /// Easier to tell apart for some.
        Blue = "blue", "Blue and orange";
        Quiet = "quiet", "Quiet";
    }
}
choice! {
    /// What's beside the lines that changed.
    Beside {
        Bars = "bars", "Bars";
        Signs = "signs", "Plus and minus";
        Nothing = "nothing", "Nothing";
    }
}
choice! {
    /// What one hears when a timer ends.
    Rings {
        Alarm = "alarm", "Windows’ alarm";
        Chimes = "chimes", "A chime now and then";
        Chime = "chime", "One chime";
        Silent = "silent", "Nothing";
    }
}
choice! {
    /// What there is of the tabs until the pointer is at the bottom edge.
    Tabs {
        /// One for each.
        Dots = "hover", "Dots";
        Hidden = "hidden", "Hidden";
        /// They're out all the time.
        Always = "always", "Always there";
    }
}
choice! {
    /// How the page about the PC looks.
    Gauges {
        Windows = "windows", "Windows";
        Terminal = "terminal", "Terminal";
    }
}
choice! {
    /// What there is a card for on the overview.
    Card {
        Nothing = "nothing", "Choose one";
        Time = "time", "Time";
        Weather = "weather", "Weather";
        Song = "song", "Song";
        Timer = "timer", "Timer";
        Going = "going", "Going on";
        Shelf = "shelf", "Shelf";
        Batteries = "batteries", "Batteries";
        Meeting = "calendar", "Next meeting";
        Notes = "notes", "Notes";
        Week = "week", "Your listening";
        Clocks = "clocks", "World clocks";
        Busy = "pc", "How busy the PC is";
        Yours = "yours", "From your scripts";
    }
}
choice! {
    /// How a colour is written that was picked from the screen.
    Code {
        Hex = "hex", "#FF8A65";
        Rgb = "rgb", "rgb(255, 138, 101)";
        Hsl = "hsl", "hsl(14, 100%, 70%)";
    }
}

impl Code {
    pub fn write(self, c: [u8; 3]) -> String {
        match self {
            Self::Hex => hex(c),
            Self::Rgb => format!("rgb({}, {}, {})", c[0], c[1], c[2]),
            Self::Hsl => hsl_code(c),
        }
    }
}

choice! {
    /// What happens to a hidden browser once its download is there.
    After {
        Close = "close", "Close it";
        Show = "show", "Bring it back";
    }
}
choice! {
    /// Whether things glide, or are simply there.
    Motion {
        Windows = "windows", "Like Windows";
        Full = "full", "Always";
        Less = "less", "Never";
    }
}
choice! {
    /// What the island speaks.
    Tongue {
        Windows = "windows", "As in Windows";
        English = "english", "English";
        German = "deutsch", "Deutsch";
        Spanish = "español", "Español";
        French = "français", "Français";
    }
}
impl Tongue {
    /// `windows` is what's spoken there.
    pub fn speech(self, windows: Speech) -> Speech {
        match self {
            Self::Windows => windows,
            Self::English => Speech::English,
            Self::German => Speech::German,
            Self::Spanish => Speech::Spanish,
            Self::French => Speech::French,
        }
    }
}
choice! {
    /// How long the history goes back.
    Kept {
        All = "all", "Until you clear it";
        Quarter = "90", "Three months";
        Month = "30", "A month";
        Week = "7", "A week";
    }
}
choice! {
    /// What a small island of its own always shows.
    Lip {
        Nothing = "nothing", "Nothing";
        Time = "time", "Time";
        Day = "day", "Day";
        Weather = "weather", "Weather";
        Battery = "battery", "Battery";
        Processor = "processor", "Processor";
        Memory = "memory", "Memory";
        Network = "network", "Network";
    }
}
choice! {
    /// Which one of the screen it hangs from.
    Edge {
        Top = "top", "Top";
        Bottom = "bottom", "Bottom";
        Left = "left", "Left";
        Right = "right", "Right";
    }
}
choice! {
    /// Where the song's colours fade into black.
    Black {
        Top = "top", "At the top";
        Bottom = "bottom", "At the bottom";
    }
}
choice! {
    /// How the bars are drawn.
    Drawn {
        Bars = "bars", "Bars";
        Dots = "dots", "Dots";
        Line = "line", "A line";
    }
}
choice! {
    /// Whose colour they have.
    Paint {
        Song = "song", "Like the song";
        White = "white", "White";
        Accent = "accent", "Your accent";
    }
}
choice! {
    /// What's next to the cover on the small island.
    Names {
        Title = "title", "Title only";
        Both = "both", "Title and artist";
    }
}
choice! {
    /// How the words of a song light up.
    Sung {
        Word = "word", "Word by word";
        Line = "line", "Line by line";
        /// Only that word shows.
        One = "one", "One at a time";
    }
}
choice! {
    /// Where the small island has what's called out in between, such as (yeah).
    Adlibs {
        Within = "line", "In their line";
        Apart = "bars", "Where the bars are";
        Hidden = "hide", "Not at all";
    }
}
choice! {
    /// What's left of a word that not everyone wants to see.
    Censor {
        Off = "off", "Off";
        Full = "full", "The whole word";
        Partial = "partial", "All but its first letter";
        Lean = "lean", "Only its middle";
    }
}
choice! {
    /// Whom the island asks for them.
    Lines {
        Both = "both", "Whoever has them";
        Lrclib = "lrclib", "lrclib.net";
        Lastwave = "lastwave", "Lastwave";
    }
}
choice! {
    /// What can be on the small island.
    Thing {
        Cover = "cover", "Cover";
        Title = "title", "Title";
        Words = "lyrics", "Lyrics";
        Bars = "bars", "Bars";
        Time = "time", "Time";
        Left = "left", "Time left";
        Nothing = "nothing", "Nothing";
    }
}
choice! {
    /// What can be in the player's upper corner, and below its buttons.
    Spot {
        Bars = "bars", "Bars";
        Words = "lyrics", "Lyrics";
        Nothing = "nothing", "Nothing";
    }
}
choice! {
    /// On which side of the player the cover is.
    Hand {
        Left = "left", "On the left";
        Right = "right", "On the right";
    }
}
choice! {
    /// What's at the end of the player's progress.
    Times {
        Length = "length", "How long the song is";
        Left = "left", "How much is left";
        Until = "until", "When it ends";
        Nothing = "nothing", "No times";
    }
}

impl Times {
    /// After a click on it.
    pub fn next(self) -> Self {
        match self {
            Self::Length => Self::Left,
            Self::Left => Self::Until,
            Self::Until | Self::Nothing => Self::Length,
        }
    }
}

choice! {
    Shape {
        Rounded = "rounded", "Rounded";
        Round = "round", "Round";
        /// Turns while it plays.
        Record = "record", "A record";
    }
}
choice! {
    /// Where the colours behind a song come from.
    From {
        Cover = "cover", "The cover";
        Accent = "accent", "Your accent";
    }
}
choice! {
    /// How the second island sits next to the first.
    Pair {
        Apart = "apart", "Apart";
        Joined = "joined", "Joined";
    }
}
choice! {
    /// When the song that comes next shows beside the island.
    Next {
        Never = "hide", "Never";
        End = "end", "Near the end";
        Always = "always", "All the time";
    }
}
choice! {
    /// What the bars listen to.
    Hears {
        Player = "player", "Only the player";
        Everything = "everything", "The whole PC";
    }
}
choice! {
    /// What the wheel does on the small island and in the player.
    Wheel {
        Volume = "volume", "The volume";
        Songs = "songs", "Other songs";
        Nothing = "nothing", "Nothing";
    }
}
choice! {
    /// What a click with the middle button does.
    Middle {
        Toggle = "pause", "Play, pause";
        Next = "next", "Next song";
        Mute = "mute", "Mute";
        Nothing = "nothing", "Nothing";
    }
}
choice! {
    /// The colour of switches, marks and buttons.
    Accent {
        Peach = "peach", "Peach";
        Rose = "rose", "Rose";
        Lilac = "lilac", "Lilac";
        Sky = "sky", "Sky";
        Mint = "mint", "Mint";
        Lemon = "lemon", "Lemon";
        Windows = "windows", "Like Windows";
        Song = "song", "Like the song";
    }
}

impl Accent {
    /// The ones that don't depend on anything.
    pub fn own(self) -> Option<Colour> {
        Some(match self {
            Self::Peach => PEACH,
            Self::Rose => [1.0, 0.62, 0.72],
            Self::Lilac => [0.78, 0.70, 1.0],
            Self::Sky => [0.56, 0.80, 1.0],
            Self::Mint => [0.56, 0.90, 0.72],
            Self::Lemon => [1.0, 0.87, 0.47],
            Self::Windows | Self::Song => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bars {
    /// How many there are on the small island. The player has more room.
    pub count: u8,
    /// They rise from the bottom instead of growing both ways.
    pub below: bool,
    /// How easily they jump, from 0 to 1.
    pub lively: f32,
    pub drawn: Drawn,
    pub paint: Paint,
}

impl Default for Bars {
    fn default() -> Self {
        Self {
            count: 5,
            below: false,
            lively: 0.5,
            drawn: Drawn::default(),
            paint: Paint::default(),
        }
    }
}

impl Bars {
    /// On the small island, and in the open player.
    pub fn counts(self) -> (usize, usize) {
        let few = self.count.clamp(BARS.0, BARS.1);
        (few as usize, [9, 13, 16, 21, 26, 30][(few - BARS.0) as usize])
    }
}

/// What happens when a chat is done or needs you.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Turns {
    /// Its page opens for a while.
    #[default]
    Open,
    /// A few words.
    Note,
    Quiet,
}

impl Turns {
    pub const ALL: &[Self] = &[Self::Open, Self::Note, Self::Quiet];
    pub const NAMES: &[&str] = &["Opens the chat", "Shows a short note", "Nothing"];
}

/// How long a paused song stays on the island.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Paused {
    Leaves,
    #[default]
    Lingers,
    Stays,
}

impl Paused {
    pub const ALL: &[Self] = &[Self::Leaves, Self::Lingers, Self::Stays];
    pub const NAMES: &[&str] = &["Goes right away", "Stays 8 seconds", "Stays"];

    /// In seconds.
    pub fn for_long(self) -> f64 {
        match self {
            // a moment, or it would flicker when it's only skipped
            Self::Leaves => 0.8,
            Self::Lingers => 8.0,
            Self::Stays => f64::INFINITY,
        }
    }
}

/// Seconds before the end of a song, at least and at most.
pub const SOON: (f32, f32) = (5.0, 60.0);
pub const LETTERS: (f32, f32) = (0.7, 1.4);

/// Seconds between two rounds of a title, and units in a second, at least and
/// at most.
pub const EVERY: (f32, f32) = (5.0, 300.0);
pub const PACE: (f32, f32) = (4.0, 60.0);

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// What the player shows besides the song.
    pub extras: Extras,
    pub look: Look,
    pub feel: Feel,
    /// Show the song without having to open the island.
    pub show_song: bool,
    /// A new song shows for a moment even without that.
    pub peek: bool,
    /// Long names glide by.
    pub titles: Titles,
    pub paused: Paused,
    /// Whose songs show.
    pub apps: Apps,
    pub bars: Bars,
    /// Scrolling and the player's bar change the volume of the app that plays,
    /// not of the whole PC.
    pub own_volume: bool,
    /// For Spotify, that's the slider in its own window.
    pub slider: bool,
    /// The volume of each app is on the page with the controls.
    pub mixer: bool,
    /// What sound comes out of can be switched there, except to these.
    pub outputs: bool,
    pub silent: Vec<String>,
    /// What other apps tell through Windows shows, with what they say, except of these.
    pub toasts: bool,
    pub toast_words: bool,
    /// Those Windows still has are a list next to what's going on.
    pub missed: bool,
    pub toasts_without: Vec<String>,
    /// Say so when something has to be connected again, or couldn't be.
    pub links: bool,
    /// Say so when Caps Lock goes on or off.
    pub caps: bool,
    /// Short notes and the like end with one, such as :) or :(.
    pub smileys: bool,
    /// Say what a button without words does once the pointer rests on it.
    pub tips: bool,
    /// Minutes to choose from in the menu.
    pub timers: Vec<u32>,
    pub colours: Colours,
    /// How strong those colours are, how fast they flow and how high their
    /// waves are.
    pub strength: f32,
    pub speed: f32,
    pub waves: f32,
    pub black: Black,
    /// New screenshots land on the shelf.
    pub screenshots: bool,
    /// The tabs of the open island.
    pub tabs: Tabs,
    /// Those someone doesn't need.
    pub left_out: Vec<Tab>,
    pub gauges: Gauges,
    /// Say so when a colour or link is copied.
    pub copied: bool,
    /// A page to write lines down on.
    pub notebook: bool,
    /// Rates for money typed in the quick bar come from the internet.
    pub rates: bool,
    /// It finds notes, copied text, snippets and settings.
    pub seeks: bool,
    /// The last few things that were copied are on the shelf.
    pub clipboard: bool,
    /// What browsers download shows, lands on the shelf, and what happens to one
    /// that was hidden for it.
    pub loads: bool,
    pub keeps_loads: bool,
    /// The words of songs stay on this PC for a while.
    pub keeps_words: bool,
    /// The same for pictures from the internet, for a day.
    pub keeps_pictures: bool,
    /// What the island does is in its log as well.
    pub details: bool,
    /// Every song that plays is written down, for a look back at the week and the month.
    pub wraps: bool,
    /// Videos that aren't surely songs don't count, in both.
    pub only_songs: bool,
    /// Whether those have pictures, which come from Deezer.
    pub wrap_pictures: bool,
    pub behind: After,
    pub code: Code,
    /// How long a call takes, with a button for the microphone.
    pub in_call: bool,
    /// Which songs play is counted for a list of the week.
    pub listening: bool,
    /// Minutes before a meeting the island counts down to it, or 0.
    pub ahead: f32,
    /// The calendar has its page without a link, for what someone types into it.
    pub agenda: bool,
    /// What someone types into it goes to Google, once that's connected.
    pub google: bool,
    /// What it starts with on the big island.
    pub sight: Sight,
    /// Maps of where something is, which come from OpenStreetMap, and who opens a place.
    pub maps: bool,
    pub opens: Maps,
    pub updates: Updates,
    /// The `island` command may show and ask things.
    pub commands: bool,
    /// Whose turn it is in the chats of Claude Code and Codex.
    pub chats: bool,
    pub turns: Turns,
    /// What you and they wrote may show on their page.
    pub said: bool,
    /// What Claude's app asks below an answer can be answered on that page.
    pub replies: bool,
    /// Minutes a chat stays when it's done.
    pub stays: f32,
    /// A second thing going on gets an island of its own beside the first.
    pub second: bool,
    /// Swiping goes on to the next one.
    pub swipe: bool,
    /// It only shows once the pointer rests at the edge, for this many seconds.
    pub hides: bool,
    pub after: f32,
    /// And when it has something to say.
    pub comes: bool,
    /// Held by its lower edge, it can be thrown away.
    pub throws: bool,
    /// Those of them that may not.
    pub quiet: Vec<String>,
    /// The files of programs it stays over when they fill the screen.
    pub over: Vec<String>,
    /// The name of a song gets a place of its own when it's sung right away.
    pub intro: bool,
    /// The player opens as the big one, which has what's called out on lines of
    /// their own.
    pub big: bool,
    pub aside: bool,
    /// It has the lyrics.
    pub reads: bool,
    /// When that one closes, and after how many seconds if it's by itself. The same
    /// for any other page that's big.
    pub closes: [Closes; 2],
    pub stays_for: [f32; 2],
    /// How loud the island's own sounds are, up to 1, what a timer sounds like, and
    /// whether there's a chime for reminders and rounds of focus.
    pub loud: f32,
    pub rings: Rings,
    pub chimes: bool,
    /// How much wider the small island is while someone sings.
    pub roomy: f32,
    /// What the colours of songs, albums and artists do behind their pages.
    pub tones: Colours,
    /// How large the words are there.
    pub letters: f32,
    /// Keep a list of the apps that used the island, and what for.
    pub history: bool,
    /// The names of the pages show in the settings, not only their icons.
    pub sidebar: bool,
    /// The introduction was shown.
    pub guided: bool,
    /// Windows' name for the screen to use, or `None` for the main one.
    pub screen: Option<String>,
    /// It goes along to the screen the pointer is on.
    pub follows: bool,
    /// How large it is, and where along the edge, from 0 to 1.
    pub size: f32,
    pub place: f32,
    pub edge: Edge,
    /// The time shows while nothing else does.
    pub clock: bool,
    /// The cards of the overview, and whether it opens even with something going on.
    pub cards: Vec<Tile>,
    pub home: bool,
    /// Whose time a card shows.
    pub clocks: Vec<City>,
    /// What's always to the left and right of the island.
    pub left: Lip,
    pub right: Lip,
    /// The weather has a page, for these places in this order.
    pub weather: bool,
    pub places: Vec<Place>,
    pub near: Near,
    pub degrees: Degrees,
    /// It's on the small island while nothing else is.
    pub sky: bool,
    /// Say so before it rains.
    pub rain: bool,
    /// Sun, UV and air are on the page as well.
    pub outside: bool,
    /// The keys that open it, and those that do other things.
    pub keys: Shortcuts,
    pub accent: Accent,
    pub from: From,
    pub names: Names,
    pub sung: Sung,
    pub adlibs: Adlibs,
    /// Whether the open player has them, in their line.
    pub calls: bool,
    /// A song with them has no bars, and its words have the room.
    pub gives: bool,
    pub censor: Censor,
    pub lines: Lines,
    /// Seconds they come earlier than the player says, or later below 0.
    pub early: f32,
    /// The same on top of that for the song that plays, if it's sung. Only the settings
    /// window needs it here, as it's kept with the song.
    pub song_early: Option<f32>,
    /// The song after this one, how many seconds before the end, and the number of
    /// someone's own app at Spotify, which knows it.
    pub next: Next,
    pub soon: f32,
    pub client: String,
    /// The small island from left to right, and how wide it is at least.
    pub small: [Thing; 3],
    pub wide: f32,
    pub corner: Spot,
    pub foot: Spot,
    pub hand: Hand,
    pub times: Times,
    pub cover: Shape,
    pub pair: Pair,
    /// The middle is that of all islands together, not of the first.
    pub centred: bool,
    /// Repositories on GitHub, and what a new one tells at first.
    pub watches: Vec<Watch>,
    pub tells: [Tell; 7],
    /// Also what you do there yourself, what bots do, and checks while they run.
    pub doings: bool,
    pub bots: bool,
    pub runs: bool,
    /// A click there shows what changed on the island, and repositories have an icon
    /// of their own.
    pub inside: bool,
    /// Pull requests can be approved and merged there, and runs started again.
    pub acts: bool,
    pub badges: bool,
    /// How changes look: their colours, what's beside the lines, and whether code has
    /// colours of its own.
    pub dye: Dye,
    pub beside: Beside,
    pub syntax: bool,
    pub wheel: Wheel,
    pub hears: Hears,
    pub middle: Middle,
    /// Seconds a few words show.
    pub notes: f32,
    /// Minutes of work and of a break.
    pub focus: [u32; 2],
    /// Other looks and rules for some apps, and which one is in use.
    pub profiles: Vec<Profile>,
    pub uses: Uses,
    pub motion: Motion,
    /// Nothing moves, and the graphics card has less to do.
    pub performance: bool,
    pub tongue: Tongue,
    /// As large as Windows makes text.
    pub texts: bool,
    pub kept: Kept,
}

/// The most seconds lyrics can come earlier or later.
pub const EARLY: f32 = 2.0;
/// How the small island came, and how narrow and how wide it can be.
pub const SMALL: [Thing; 3] = [Thing::Cover, Thing::Title, Thing::Bars];
/// More of that while someone sings, at most.
pub const ROOMY: f32 = 200.0;
/// Seconds that something big stays open, at least and at most.
pub const OPEN: (f32, f32) = (5.0, 600.0);
pub const WIDE: (f32, f32) = (270.0, 600.0);
/// Seconds a few words can show, and minutes a round of work or a break takes.
pub const NOTES: (f32, f32) = (1.5, 10.0);
pub const ROUND: (u32, u32) = (1, 180);

/// How much smaller or larger it can be.
pub const SIZES: (f32, f32) = (0.8, 1.5);

/// One of the cards on the overview, and whether it's as wide as two.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tile {
    pub card: Card,
    pub wide: bool,
}

impl Tile {
    pub const fn of(card: Card) -> Self {
        Self { card, wide: false }
    }

    fn read(text: &str) -> Option<Self> {
        let text = text.trim();
        let (name, wide) = text.strip_suffix(" wide").map_or((text, false), |t| (t, true));
        Some(Self { card: Card::read(name.trim_end())?, wide })
    }

    fn write(self) -> String {
        format!("{}{}", self.card.word(), if self.wide { " wide" } else { "" })
    }
}

/// The most cards, and the most rows of them.
pub const TILES: usize = 8;
pub const TILE_ROWS: usize = 4;

/// Whether they all have room, which doesn't depend on their order.
pub fn has_room(all: &[Tile]) -> bool {
    let wide = all.iter().filter(|t| t.wide).count();
    wide + (all.len() - wide).div_ceil(2) <= TILE_ROWS
}

/// Whether there's room for another one that isn't wide.
pub fn has_space(all: &[Tile]) -> bool {
    has_room(&[all, &[Tile::default()]].concat())
}

/// The same cards, with one of them at another place.
pub fn moved(all: &[Tile], from: usize, to: usize) -> Vec<Tile> {
    let mut all = all.to_vec();
    if from < all.len() && to < all.len() {
        let t = all.remove(from);
        all.insert(to, t);
    }
    all
}

/// Puts a card below the others. False if it's there already, or there's no room.
pub fn add_card(all: &mut Vec<Tile>, card: Card) -> bool {
    let new = card != Card::Nothing && all.iter().all(|t| t.card != card) && has_space(all);
    if new {
        all.push(Tile::of(card));
    }
    new
}

/// What the overview came with.
pub const CARDS: [Tile; 2] = [Tile::of(Card::Time), Tile::of(Card::Weather)];

/// The longest a chat can stay, in minutes.
pub const STAYS: f32 = 30.0;

impl Default for Settings {
    fn default() -> Self {
        Self {
            extras: Extras::default(),
            look: Look::Edge,
            feel: Feel::default(),
            show_song: true,
            peek: true,
            titles: Titles::default(),
            paused: Paused::default(),
            apps: Apps::default(),
            bars: Bars::default(),
            own_volume: false,
            slider: true,
            mixer: true,
            outputs: true,
            silent: Vec::new(),
            toasts: false,
            toast_words: true,
            missed: true,
            toasts_without: Vec::new(),
            links: true,
            caps: true,
            smileys: true,
            tips: true,
            timers: vec![1, 5, 10, 25],
            colours: Colours::Flow,
            strength: 0.85,
            speed: 1.0,
            waves: 0.6,
            black: Black::Top,
            screenshots: true,
            copied: true,
            notebook: true,
            rates: true,
            seeks: true,
            clipboard: false,
            loads: true,
            keeps_loads: false,
            keeps_words: true,
            keeps_pictures: true,
            details: false,
            wraps: false,
            only_songs: true,
            wrap_pictures: true,
            behind: After::default(),
            code: Code::default(),
            in_call: true,
            listening: false,
            ahead: 10.0,
            agenda: false,
            google: true,
            sight: Sight::default(),
            maps: false,
            opens: Maps::default(),
            tabs: Tabs::default(),
            left_out: Vec::new(),
            gauges: Gauges::default(),
            updates: Updates::default(),
            commands: true,
            chats: true,
            turns: Turns::Open,
            said: true,
            replies: true,
            stays: 5.0,
            second: true,
            swipe: true,
            hides: false,
            after: 0.7,
            comes: true,
            throws: true,
            quiet: Vec::new(),
            over: Vec::new(),
            history: true,
            sidebar: true,
            guided: false,
            screen: None,
            follows: false,
            size: 1.0,
            place: 0.5,
            edge: Edge::Top,
            clock: false,
            cards: CARDS.to_vec(),
            home: false,
            left: Lip::Nothing,
            right: Lip::Nothing,
            weather: false,
            intro: true,
            big: false,
            aside: true,
            reads: true,
            closes: [Closes::Never, Closes::Click],
            stays_for: [30.0; 2],
            loud: 0.4,
            rings: Rings::Chimes,
            chimes: true,
            roomy: 0.0,
            tones: Colours::Flow,
            letters: 1.0,
            clocks: Vec::new(),
            places: vec![Place::Here],
            near: Near::default(),
            degrees: Degrees::default(),
            sky: false,
            rain: true,
            outside: true,
            keys: Shortcuts::default(),
            accent: Accent::default(),
            from: From::default(),
            names: Names::default(),
            sung: Sung::default(),
            adlibs: Adlibs::default(),
            calls: true,
            gives: true,
            censor: Censor::default(),
            lines: Lines::default(),
            early: 0.0,
            song_early: None,
            next: Next::default(),
            soon: 20.0,
            client: String::new(),
            small: SMALL,
            wide: WIDE.0,
            corner: Spot::Bars,
            foot: Spot::Nothing,
            hand: Hand::default(),
            times: Times::default(),
            cover: Shape::default(),
            pair: Pair::default(),
            centred: false,
            watches: Vec::new(),
            tells: Tell::USUAL,
            doings: false,
            bots: false,
            runs: true,
            inside: true,
            acts: true,
            badges: true,
            dye: Dye::default(),
            beside: Beside::default(),
            syntax: true,
            wheel: Wheel::default(),
            hears: Hears::default(),
            middle: Middle::default(),
            notes: 3.5,
            focus: [25, 5],
            profiles: Profile::usual(),
            uses: Uses::default(),
            motion: Motion::default(),
            performance: false,
            tongue: Tongue::default(),
            texts: true,
            kept: Kept::default(),
        }
    }
}

/// Two of them with a comma in between. Either stays as it is if it can't be read.
fn both<T>(value: &str, to: &mut [T; 2], read: impl Fn(&str) -> Option<T>) {
    for (to, word) in to.iter_mut().zip(value.split(',')) {
        if let Some(v) = read(word.trim()) {
            *to = v;
        }
    }
}

/// What's about someone: where they are, what they work on and which programs they have.
/// So are the profiles, each on a line of its own.
const PERSONAL: [&str; 10] = [
    "places",
    "clocks",
    "watches",
    "quiet",
    "over",
    "with",
    "without",
    "spotify",
    "no sound on",
    "no notifications from",
];

/// What a line is about, if that's personal.
fn personal(line: &str) -> Option<&str> {
    let name = line.trim_start_matches('\u{feff}').split_once('=')?.0.trim();
    (PERSONAL.contains(&name) || name.starts_with("profile ")).then_some(name)
}

/// The lines of the settings that aren't the same any more. Of what's personal it's only
/// what they're about.
pub fn changes(old: &Settings, new: &Settings) -> Vec<String> {
    let (old, new) = (old.write(), new.write());
    let before: Vec<_> = old.lines().collect();
    let other = new.lines().filter(|l| !l.starts_with('#') && !before.contains(l));
    let said = |l: &str| match personal(l) {
        Some(name) if name.starts_with("profile ") => "a profile".into(),
        None if l.starts_with("profile =") => "the profile in use".into(),
        Some(name) => name.into(),
        None => l.trim().into(),
    };
    other.filter(|l| l.contains('=')).map(said).collect()
}

/// Parts the lines of the settings into those for the file, and the personal ones.
pub fn part(text: &str) -> (String, String) {
    let (own, rest): (Vec<_>, Vec<_>) =
        text.split_inclusive('\n').partition(|l| personal(l).is_some());
    let own = own.iter().map(|l| format!("{}\n", l.trim_end())).collect();
    (rest.concat(), own)
}

/// Puts them together again. What someone wrote into the file counts.
pub fn join(text: &str, own: &str) -> String {
    let typed: Vec<_> = text.lines().filter_map(personal).collect();
    let own = own.lines().filter(|l| personal(l).is_some_and(|n| !typed.contains(&n)));
    own.fold(format!("{}\n", text.trim_end()), |all, l| all + l + "\n")
}

/// What's written while nobody knows the profiles. The one in use stays as it was before,
/// as it only looks like there's none.
pub fn with_profile(text: &str, before: &str) -> String {
    let mut lines = before.lines().filter_map(|l| l.split_once('='));
    let name = lines.rfind(|(n, _)| n.trim() == "profile").map_or("", |(_, v)| v.trim());
    if ["", "none", "by app"].contains(&name) {
        return text.into();
    }
    text.replacen("\nprofile = none\n", &format!("\nprofile = {name}\n"), 1)
}

impl Settings {
    pub fn has_card(&self, card: Card) -> bool {
        self.cards.iter().any(|t| t.card == card)
    }

    pub fn parse(text: &str) -> Self {
        let mut s = Self::default();
        s.take(text);
        s
    }

    /// Changes whatever these lines are about.
    pub fn take(&mut self, text: &str) {
        let s = self;
        let (mut keyed, mut uses) = (Vec::new(), None);
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((name, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            let number = |low: f32, high: f32| {
                value.parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(low, high))
            };
            match name.trim() {
                "look" if value == "floating" => s.look = Look::Floating,
                "look" if value == "edge" => s.look = Look::Edge,
                "bounce" => s.feel.bounce = number(0.0, 0.6).unwrap_or(s.feel.bounce),
                "length" => s.feel.length = number(0.1, 3.0).unwrap_or(s.feel.length),
                "song" if value == "show" => s.show_song = true,
                "song" if value == "hide" => s.show_song = false,
                "peek" if value == "show" => s.peek = true,
                "peek" if value == "hide" => s.peek = false,
                "titles" if value == "cut" => s.titles.when = When::Never,
                "titles" if value == "once" => s.titles.when = When::Once,
                "titles" if value == "repeat" => s.titles.when = When::Every,
                "every" => s.titles.every = number(EVERY.0, EVERY.1).unwrap_or(s.titles.every),
                "pace" => s.titles.pace = number(PACE.0, PACE.1).unwrap_or(s.titles.pace),
                "updates" if value == "auto" => s.updates = Updates::Alone,
                "updates" if value == "tell" => s.updates = Updates::Tell,
                "updates" if value == "off" => s.updates = Updates::Off,
                "commands" if value == "on" => s.commands = true,
                "commands" if value == "off" => s.commands = false,
                "chats" if value == "show" => s.chats = true,
                "chats" if value == "hide" => s.chats = false,
                "turns" if value == "open" => s.turns = Turns::Open,
                "turns" if value == "note" => s.turns = Turns::Note,
                "turns" if value == "quiet" => s.turns = Turns::Quiet,
                "said" if value == "show" => s.said = true,
                "said" if value == "hide" => s.said = false,
                "replies" if value == "show" => s.replies = true,
                "replies" if value == "hide" => s.replies = false,
                "stays" => s.stays = number(0.0, STAYS).unwrap_or(s.stays),
                "second" if value == "show" => s.second = true,
                "second" if value == "hide" => s.second = false,
                "swipe" if value == "on" => s.swipe = true,
                "swipe" if value == "off" => s.swipe = false,
                "shows" if value == "always" => s.hides = false,
                "shows" if value == "hover" => s.hides = true,
                "after" => s.after = number(AFTER.0, AFTER.1).unwrap_or(s.after),
                "throws" if value == "on" => s.throws = true,
                "throws" if value == "off" => s.throws = false,
                "hears" => s.hears = Hears::read(value).unwrap_or(s.hears),
                "comes" if value == "on" => s.comes = true,
                "comes" if value == "off" => s.comes = false,
                "quiet" => s.quiet = words(value),
                "over" => {
                    let files = value.split(';').map(str::trim).filter(|f| !f.is_empty());
                    s.over = files.take(OVER).map(String::from).collect();
                }
                "history" if value == "keep" => s.history = true,
                "history" if value == "off" => s.history = false,
                "sidebar" if value == "names" => s.sidebar = true,
                "sidebar" if value == "icons" => s.sidebar = false,
                "paused" if value == "leave" => s.paused = Paused::Leaves,
                "paused" if value == "linger" => s.paused = Paused::Lingers,
                "paused" if value == "stay" => s.paused = Paused::Stays,
                "apps" if value == "all" => s.apps.who = Who::All,
                "apps" if value == "no browsers" => s.apps.who = Who::NoBrowsers,
                "apps" if value == "picked" => s.apps.who = Who::Picked,
                "with" => s.apps.with = words(value),
                "without" => s.apps.without = words(value),
                // older ones only had a word for it
                "bars" if value == "few" => s.bars.count = 3,
                "bars" if value == "normal" => s.bars.count = 5,
                "bars" if value == "many" => s.bars.count = 7,
                "bars" => {
                    let count = number(BARS.0 as f32, BARS.1 as f32);
                    s.bars.count = count.map_or(s.bars.count, |n| n.round() as u8);
                }
                "rise" if value == "middle" => s.bars.below = false,
                "rise" if value == "bottom" => s.bars.below = true,
                "lively" => s.bars.lively = number(0.0, 1.0).unwrap_or(s.bars.lively),
                "volume" if value == "pc" => s.own_volume = false,
                "volume" if value == "player" => s.own_volume = true,
                "mixer" if value == "show" => s.mixer = true,
                "mixer" if value == "hide" => s.mixer = false,
                "outputs" => s.outputs = value != "hide",
                "no sound on" => {
                    let names = value.split(';').map(str::trim).filter(|n| !n.is_empty());
                    s.silent = names.map(String::from).collect();
                }
                "notifications" => s.toasts = value == "show",
                "notification words" => s.toast_words = value != "hide",
                "missed" => s.missed = value != "hide",
                "no notifications from" => {
                    let names = value.split(';').map(str::trim).filter(|n| !n.is_empty());
                    s.toasts_without = names.map(String::from).collect();
                }
                "connections" if value == "show" => s.links = true,
                "connections" if value == "hide" => s.links = false,
                "caps" if value == "show" => s.caps = true,
                "caps" if value == "hide" => s.caps = false,
                "colours" if value == "flow" => s.colours = Colours::Flow,
                "colours" if value == "still" => s.colours = Colours::Still,
                "colours" if value == "off" => s.colours = Colours::Off,
                "strength" => s.strength = number(0.0, 1.0).unwrap_or(s.strength),
                "speed" => s.speed = number(0.0, 5.0).unwrap_or(s.speed),
                "waves" => s.waves = number(0.0, 1.0).unwrap_or(s.waves),
                "black" => s.black = Black::read(value).unwrap_or(s.black),
                "screenshots" if value == "keep" => s.screenshots = true,
                "screenshots" if value == "ignore" => s.screenshots = false,
                "tabs" => s.tabs = Tabs::read(value).unwrap_or(s.tabs),
                "left out" => {
                    let list = words(value);
                    let gone = |t: &Tab| list.iter().any(|w| w == t.word());
                    s.left_out = Tab::EXTRA.into_iter().filter(gone).collect();
                }
                "pc" => s.gauges = Gauges::read(value).unwrap_or(s.gauges),
                "copied" if value == "show" => s.copied = true,
                "copied" if value == "hide" => s.copied = false,
                "notebook" => s.notebook = value != "hide",
                "currencies" => s.rates = value != "hide",
                "finds" => s.seeks = value != "actions",
                "clipboard" => s.clipboard = value == "keep",
                "downloads" => s.loads = value != "hide",
                "downloaded" => s.keeps_loads = value == "shelf",
                "browser" => s.behind = After::read(value).unwrap_or(s.behind),
                "picked" => s.code = Code::read(value).unwrap_or(s.code),
                "in call" => s.in_call = value != "hide",
                "listening" => s.listening = value == "count",
                "lyrics kept" => s.keeps_words = value != "off",
                "pictures kept" => s.keeps_pictures = value != "off",
                "log" => s.details = value == "detailed",
                "wraps" => s.wraps = value == "on",
                "only music" => s.only_songs = value != "off",
                "wrap pictures" => s.wrap_pictures = value != "off",
                "ahead" => s.ahead = number(0.0, AHEAD).unwrap_or(s.ahead).round(),
                "calendar" => s.agenda = value == "show",
                "new events" => s.google = value != "here",
                "calendar view" => s.sight = Sight::read(value).unwrap_or(s.sight),
                "maps" => s.maps = value == "on",
                "places in" => s.opens = Maps::read(value).unwrap_or(s.opens),
                "player" => s.extras = Extras::parse(value),
                "guide" => s.guided = value == "seen",
                "timers" => {
                    let minutes = value.split(',').filter_map(|m| m.trim().parse().ok());
                    let some: Vec<u32> =
                        minutes.filter(|m| (1..=1440).contains(m)).take(12).collect();
                    if !some.is_empty() {
                        s.timers = some;
                    }
                }
                "accent" => s.accent = Accent::read(value).unwrap_or(s.accent),
                "from" => s.from = From::read(value).unwrap_or(s.from),
                "names" => s.names = Names::read(value).unwrap_or(s.names),
                "sung" => s.sung = Sung::read(value).unwrap_or(s.sung),
                "adlibs" => s.adlibs = Adlibs::read(value).unwrap_or(s.adlibs),
                "calls" => s.calls = value != "hide",
                "gives" => s.gives = value != "off",
                "censor" => s.censor = Censor::read(value).unwrap_or(s.censor),
                "lyrics" => s.lines = Lines::read(value).unwrap_or(s.lines),
                "next" => s.next = Next::read(value).unwrap_or(s.next),
                "soon" => s.soon = number(SOON.0, SOON.1).unwrap_or(s.soon),
                "spotify" if value.is_empty() || is_client(value) => s.client = value.into(),
                "early" => s.early = number(-EARLY, EARLY).unwrap_or(s.early),
                "small" => {
                    let all: Vec<_> = value.split(',').map(|v| Thing::read(v.trim())).collect();
                    if let [Some(a), Some(b), Some(c)] = all[..] {
                        s.small = [a, b, c];
                    }
                }
                "overview" => {
                    let all: Option<Vec<_>> = value.split(',').map(Tile::read).collect();
                    let mut cards = Vec::new();
                    for t in all.unwrap_or_default() {
                        if add_card(&mut cards, t.card) {
                            cards.last_mut().unwrap().wide = t.wide;
                            if !has_room(&cards) {
                                cards.last_mut().unwrap().wide = false;
                            }
                        }
                    }
                    if !cards.is_empty() {
                        s.cards = cards;
                    }
                }
                "clocks" => s.clocks = City::list(value),
                "opens" => s.home = value == "overview",
                "left" => s.left = Lip::read(value).unwrap_or(s.left),
                "right" => s.right = Lip::read(value).unwrap_or(s.right),
                "wide" => s.wide = number(WIDE.0, WIDE.1).unwrap_or(s.wide),
                "corner" => s.corner = Spot::read(value).unwrap_or(s.corner),
                "foot" => s.foot = Spot::read(value).unwrap_or(s.foot),
                "side" => s.hand = Hand::read(value).unwrap_or(s.hand),
                "times" => s.times = Times::read(value).unwrap_or(s.times),
                "cover" => s.cover = Shape::read(value).unwrap_or(s.cover),
                "pair" => s.pair = Pair::read(value).unwrap_or(s.pair),
                "centred" => s.centred = value == "on",
                "watches" => s.watches = Watch::list(value),
                "tells" => s.tells = Tell::read(value, s.tells),
                "doings" => s.doings = value == "on",
                "bots" => s.bots = value == "on",
                "runs" => s.runs = value != "off",
                "changes" => s.inside = value != "browser",
                "actions" => s.acts = value != "hide",
                "badges" => s.badges = value != "off",
                "diffs" => s.dye = Dye::read(value).unwrap_or(s.dye),
                "beside" => s.beside = Beside::read(value).unwrap_or(s.beside),
                "syntax" => s.syntax = value != "off",
                "slider" => s.slider = value != "windows",
                "wheel" => s.wheel = Wheel::read(value).unwrap_or(s.wheel),
                "middle" => s.middle = Middle::read(value).unwrap_or(s.middle),
                "drawn" => s.bars.drawn = Drawn::read(value).unwrap_or(s.bars.drawn),
                "paint" => s.bars.paint = Paint::read(value).unwrap_or(s.bars.paint),
                "notes" => s.notes = number(NOTES.0, NOTES.1).unwrap_or(s.notes),
                "smileys" => s.smileys = value != "off",
                "tips" => s.tips = value != "off",
                "focus" => {
                    let both = value.split_once(',').and_then(|(work, rest)| {
                        Some([work.trim().parse().ok()?, rest.trim().parse().ok()?])
                    });
                    let both = both.map(|b: [u32; 2]| b.map(|m| m.clamp(ROUND.0, ROUND.1)));
                    s.focus = both.unwrap_or(s.focus);
                }
                "size" => s.size = number(SIZES.0, SIZES.1).unwrap_or(s.size),
                "place" => s.place = number(0.0, 1.0).unwrap_or(s.place),
                "edge" => s.edge = Edge::read(value).unwrap_or(s.edge),
                "big" => s.big = value == "always",
                // what this was before there was more to choose from
                "keeps" if value == "off" => s.closes[0] = Closes::Pointer,
                "big closes" => both(value, &mut s.closes, Closes::read),
                "big stays" => {
                    let read = |w: &str| {
                        Some(w.parse::<f32>().ok()?.clamp(OPEN.0, OPEN.1)).filter(|v| !v.is_nan())
                    };
                    both(value, &mut s.stays_for, read);
                }
                "loud" => s.loud = number(0.0, 1.0).unwrap_or(s.loud),
                "rings" => s.rings = Rings::read(value).unwrap_or(s.rings),
                "chimes" => s.chimes = value != "off",
                "roomy" => s.roomy = number(0.0, ROOMY).unwrap_or(s.roomy),
                "pages" if value == "still" => s.tones = Colours::Still,
                "pages" if value == "off" => s.tones = Colours::Off,
                "aside" => s.aside = value != "off",
                "big lyrics" => s.reads = value != "hide",
                "letters" => s.letters = number(LETTERS.0, LETTERS.1).unwrap_or(s.letters),
                "intro" => s.intro = value != "hide",
                "weather" => s.weather = value == "show",
                "places" => s.places = Place::list(value),
                "near" => s.near = Near::read(value).unwrap_or(s.near),
                "degrees" => s.degrees = Degrees::read(value).unwrap_or(s.degrees),
                "sky" => s.sky = value == "show",
                "rain" => s.rain = value != "hide",
                "sun and air" => s.outside = value != "hide",
                "clock" if value == "show" => s.clock = true,
                "clock" if value == "hide" => s.clock = false,
                "shortcut" => s.keys.read(Deed::Open.word(), value, &mut keyed),
                n if n.starts_with("keys ") => s.keys.read(n[5..].trim(), value, &mut keyed),
                "language" => s.tongue = Tongue::read(value).unwrap_or(s.tongue),
                "motion" => s.motion = Motion::read(value).unwrap_or(s.motion),
                "performance" => s.performance = value == "on",
                "texts" => s.texts = value != "usual",
                "kept" => s.kept = Kept::read(value).unwrap_or(s.kept),
                // the file has all there are, or none any more
                "profile" => {
                    s.profiles.clear();
                    uses = Some(value);
                }
                n if n.starts_with("profile ") => {
                    let new = Profile::read(&n[8..], value);
                    let new = new.filter(|n| s.profiles.iter().all(|p| p.name != n.name));
                    s.profiles.extend(new.filter(|_| s.profiles.len() < PROFILES));
                }
                "screen" if value == "pointer" => s.follows = true,
                "screen" if !value.is_empty() => s.screen = Some(value.to_owned()),
                _ => {}
            }
        }
        if let Some(name) = uses {
            let one = |name| s.profiles.iter().position(|p| p.name == name).map(Uses::One);
            s.uses = match name {
                "none" => Uses::None,
                "by app" => Uses::ByApp,
                name => one(name).unwrap_or_default(),
            };
        }
    }

    pub fn write(&self) -> String {
        let look = match self.look {
            Look::Edge => "edge",
            Look::Floating => "floating",
        };
        let shows = |on: bool| if on { "show" } else { "hide" };
        let song = shows(self.show_song);
        let peek = shows(self.peek);
        let titles = match self.titles.when {
            When::Never => "cut",
            When::Once => "once",
            When::Every => "repeat",
        };
        let updates = match self.updates {
            Updates::Alone => "auto",
            Updates::Tell => "tell",
            Updates::Off => "off",
        };
        let commands = if self.commands { "on" } else { "off" };
        let (chats, second, said) = (shows(self.chats), shows(self.second), shows(self.said));
        let replies = shows(self.replies);
        let turns = match self.turns {
            Turns::Open => "open",
            Turns::Note => "note",
            Turns::Quiet => "quiet",
        };
        let showing = if self.hides { "hover" } else { "always" };
        let after = self.after;
        let calls = if self.calls { "show" } else { "hide" };
        let gives = if self.gives { "on" } else { "off" };
        let comes = if self.comes { "on" } else { "off" };
        let throws = if self.throws { "on" } else { "off" };
        let swipe = if self.swipe { "on" } else { "off" };
        let quiet = self.quiet.join(", ");
        let over = self.over.join("; ");
        let history = if self.history { "keep" } else { "off" };
        let sidebar = if self.sidebar { "names" } else { "icons" };
        let paused = match self.paused {
            Paused::Leaves => "leave",
            Paused::Lingers => "linger",
            Paused::Stays => "stay",
        };
        let apps = match self.apps.who {
            Who::All => "all",
            Who::NoBrowsers => "no browsers",
            Who::Picked => "picked",
        };
        let (with, without) = (self.apps.with.join(", "), self.apps.without.join(", "));
        let bars = self.bars.count;
        let rise = if self.bars.below { "bottom" } else { "middle" };
        let volume = if self.own_volume { "player" } else { "pc" };
        let (mixer, caps, links) = (shows(self.mixer), shows(self.caps), shows(self.links));
        let (outputs, silent) = (shows(self.outputs), self.silent.join("; "));
        let (toasts, toast_words) = (shows(self.toasts), shows(self.toast_words));
        let missed = shows(self.missed);
        let toasts_without = self.toasts_without.join("; ");
        let [colours, tones] = [self.colours, self.tones].map(|c| match c {
            Colours::Flow => "flow",
            Colours::Still => "still",
            Colours::Off => "off",
        });
        let closes = self.closes.map(Closes::word).join(", ");
        let [stays, stay] = self.stays_for;
        let (loud, rings, roomy) = (self.loud, self.rings.word(), self.roomy);
        let screenshots = if self.screenshots { "keep" } else { "ignore" };
        let tabs = self.tabs.word();
        let left_out = self.left_out.iter().map(|t| t.word()).collect::<Vec<_>>().join(", ");
        let gauges = self.gauges.word();
        let copied = shows(self.copied);
        let (notebook, loads) = (shows(self.notebook), shows(self.loads));
        let rates = shows(self.rates);
        let seeks = if self.seeks { "everything" } else { "actions" };
        let clipboard = if self.clipboard { "keep" } else { "off" };
        let on = |b: bool| if b { "on" } else { "off" };
        let (wraps, words) = (on(self.wraps), on(self.keeps_words));
        let only_songs = on(self.only_songs);
        let (agenda, sight) = (if self.agenda { "show" } else { "linked" }, self.sight.word());
        let (maps, whose) = (on(self.maps), self.opens.word());
        let events = if self.google { "google" } else { "here" };
        let (pictures, images) = (on(self.wrap_pictures), on(self.keeps_pictures));
        let log = if self.details { "detailed" } else { "short" };
        let downloaded = if self.keeps_loads { "shelf" } else { "folder" };
        let (behind, in_call) = (self.behind.word(), shows(self.in_call));
        let code = self.code.word();
        let (listening, ahead) = (if self.listening { "count" } else { "off" }, self.ahead);
        let player = self.extras.write();
        let guide = if self.guided { "seen" } else { "new" };
        let timers = self.timers.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
        let screen = if self.follows { "pointer" } else { self.screen.as_deref().unwrap_or("") };
        let (clock, size, place) = (shows(self.clock), self.size, self.place);
        let (weather, sky, rain) = (shows(self.weather), shows(self.sky), shows(self.rain));
        let outside = shows(self.outside);
        let intro = shows(self.intro);
        let big = if self.big { "always" } else { "button" };
        let [aside, chimes] = [self.aside, self.chimes].map(on);
        let (reads, smileys) = (shows(self.reads), on(self.smileys));
        let (centred, tips) = (on(self.centred), on(self.tips));
        let performance = on(self.performance);
        let (watches, tells) = (Watch::write_all(&self.watches), Tell::write(&self.tells));
        let [doings, bots, runs] = [self.doings, self.bots, self.runs].map(on);
        let [badges, syntax] = [self.badges, self.syntax].map(on);
        let changes = if self.inside { "island" } else { "browser" };
        let acts = if self.acts { "show" } else { "hide" };
        let (dye, beside) = (self.dye.word(), self.beside.word());
        let slider = if self.slider { "spotify" } else { "windows" };
        let letters = self.letters;
        let cards = self.cards.iter().map(|t| t.write()).collect::<Vec<_>>().join(", ");
        let clocks = City::write(&self.clocks);
        let opens = if self.home { "overview" } else { "song" };
        let (left, right) = (self.left.word(), self.right.word());
        let (places, near) = (Place::write(&self.places), self.near.word());
        let degrees = self.degrees.word();
        let accents = Accent::ALL.iter().map(|a| a.word()).collect::<Vec<_>>().join(", ");
        let shortcut = self.keys.of(Deed::Open).map_or("off".into(), Shortcut::write);
        let keys = self.keys.write();
        let texts = if self.texts { "windows" } else { "usual" };
        let (motion, kept, edge) = (self.motion.word(), self.kept.word(), self.edge.word());
        let tongue = self.tongue.word();
        let uses = match self.uses {
            Uses::None => "none",
            Uses::ByApp => "by app",
            Uses::One(i) => self.profiles.get(i).map_or("none", |p| &p.name),
        };
        let profiles = self.profiles.iter();
        let profiles: String =
            profiles.map(|p| format!("profile {} = {}\n", p.name, p.write())).collect();
        format!(
            "# What's personal, such as places, repositories, apps and profiles, is encrypted in a file\n\
             # beside this one. Write a line with it in here, and the island moves it there.\n\n\
             # look: edge or floating\nlook = {look}\n\n\
             # size: 1 is the usual one, 0.8 to 1.5\nsize = {size:.2}\n\n\
             # edge: the one of the screen it's on: top, bottom, left or right\nedge = {edge}\n\n\
             # place: along that edge, from 0 at the left or top to 1\nplace = {place:.2}\n\n\
             # clock: show the time while nothing else does, or hide\nclock = {clock}\n\n\
             # overview: its cards, up to eight in four rows, each with wide behind it if it has\n\
             # a row to itself. There are time, weather, song, timer, going, shelf,\n\
             # batteries, calendar, notes, week, clocks, pc, and yours for what your scripts show\noverview = {cards}\n\n\
             # clocks: up to three towns with what Windows calls their time zone, such as\n\
             # Tokyo = Tokyo Standard Time, with ; between them\nclocks = {clocks}\n\n\
             # opens: with the song or what's going on, or always with the overview\nopens = {opens}\n\n\
             # left, right: a small island that's always there: time, day, weather, battery,\n\
             # processor, memory, network or nothing\nleft = {left}\nright = {right}\n\n\
             # intro: show the name of a song on its own when it's sung right away, or hide\nintro = {intro}\n\n\
             # big: the big player opens with its button, or always\nbig = {big}\n\n\
             # big closes: when the big player goes away, and any other page that's big:\n\
             # pointer when that leaves, click elsewhere, timer, or never\nbig closes = {closes}\n\n\
             # big stays: how many seconds for that timer, 5 to 600\nbig stays = {stays:.0}, {stay:.0}\n\n\
             # loud: the island's own sounds, 0 to 1\nloud = {loud:.2}\n\n\
             # rings: when a timer ends: alarm, chimes, one chime, or silent\nrings = {rings}\n\n\
             # chimes: one for reminders and rounds of focus, on or off\nchimes = {chimes}\n\n\
             # roomy: how much wider the small island is while someone sings, 0 to 200\nroomy = {roomy:.0}\n\n\
             # pages: what the colours of a song, album or artist do behind it: flow, still or off\npages = {tones}\n\n\
             # big lyrics: show the lyrics there, or hide\nbig lyrics = {reads}\n\n\
             # aside: adlibs have lines of their own there, on or off\naside = {aside}\n\n\
             # letters: how large its lyrics are, 0.7 to 1.4\nletters = {letters:.2}\n\n\
             # weather: show a page with it, or hide\nweather = {weather}\n\n\
             # places: here, or two numbers and a name, with ; between them\nplaces = {places}\n\n\
             # near: what is told of where you are: only the town, or exact\nnear = {near}\n\n\
             # degrees: windows, celsius or fahrenheit\ndegrees = {degrees}\n\n\
             # sky: show the weather while nothing else does, or hide\nsky = {sky}\n\n\
             # rain: show a note before it starts, or hide\nrain = {rain}\n\n\
             # sun and air: show daylight, UV and air quality with the weather, or hide\nsun and air = {outside}\n\n\
             # shortcut: the keys that open it, such as Ctrl + Alt + F9, or off\nshortcut = {shortcut}\n\n\
             # keys: the same for everything else, each only once\n{keys}\n\
             # bounce: 0 for none, up to 0.6\nbounce = {:.2}\n\n\
             # length: seconds, bigger is slower\nlength = {:.2}\n\n\
             # song: show, or hide to keep the island small while music plays\nsong = {song}\n\n\
             # peek: show a new song for a moment even then, or hide\npeek = {peek}\n\n\
             # titles: what those do that are too long: cut, once for each song, or repeat\ntitles = {titles}\n\n\
             # every: seconds until they repeat, 5 to 300\nevery = {:.0}\n\n\
             # pace: how fast they glide, 4 to 60\npace = {:.1}\n\n\
             # paused: a song you pause can leave, linger for a few seconds, or stay\npaused = {paused}\n\n\
             # apps: whose songs show: all, no browsers, or picked\napps = {apps}\n\n\
             # with, without: apps that always or never count, whatever apps says\n\
             with = {with}\nwithout = {without}\n\n\
             # bars: how many on the small island, 3 to 8\nbars = {bars}\n\n\
             # rise: from the middle or the bottom\nrise = {rise}\n\n\
             # lively: how easily the bars jump, 0 to 1\nlively = {:.2}\n\n\
             # volume: what scrolling changes, pc or player\nvolume = {volume}\n\n\
             # mixer: show the volume of each app with the controls, or hide\nmixer = {mixer}\n\n\
             # outputs: switch what sound comes out of there, or hide\noutputs = {outputs}\n\n\
             # no sound on: outputs to leave out, such as Speakers (USB Audio); LG TV\n\
             no sound on = {silent}\n\n\
             # notifications: show what other apps tell through Windows, or hide\nnotifications = {toasts}\n\n\
             # notification words: show what they say, or hide to only see who it's from\n\
             notification words = {toast_words}\n\n\
             # missed: list those you didn't see yet next to what's going on, or hide\nmissed = {missed}\n\n\
             # no notifications from: apps to leave out, such as Mail; Phone Link\n\
             no notifications from = {toasts_without}\n\n\
             # connections: show when something has to be connected again, or hide\n\
             connections = {links}\n\n\
             # caps: show when Caps Lock goes on or off, or hide\ncaps = {caps}\n\n\
             # smileys: short notes may end with one, on or off\nsmileys = {smileys}\n\n\
             # tips: say what a button does when the pointer rests on it, on or off\ntips = {tips}\n\n\
             # colours: what the song's colours do behind it: flow, still or off\ncolours = {colours}\n\n\
             # strength: of those colours, 0 to 1\nstrength = {:.2}\n\n\
             # speed: 1 is calm, up to 5\nspeed = {:.2}\n\n\
             # waves: how much the edge of the colours moves, 0 to 1\nwaves = {:.2}\n\n\
             # black: where the colours fade into it, top or bottom\nblack = {}\n\n\
             # player: what to show around a song, out of\n\
             # bars, volume, progress, shuffle, genius, icon, stats, big, like\nplayer = {player}\n\n\
             # screenshots: keep new ones on the shelf, or ignore\nscreenshots = {screenshots}\n\n\
             # tabs: hover for dots that turn into them at the bottom edge, hidden for\n\
             # nothing until then, or always\ntabs = {tabs}\n\n\
             # left out: pages that aren't there: music, going, shelf, clock, controls, pc\n\
             left out = {left_out}\n\n\
             # pc: the page about it looks like windows, or like a terminal\npc = {gauges}\n\n\
             # copied: show copied colours and links, or hide\ncopied = {copied}\n\n\
             # notebook: show a page for quick notes on the shelf, or hide\nnotebook = {notebook}\n\n\
             # currencies: show what money typed in the quick bar is in others, or hide\ncurrencies = {rates}\n\n\
             # finds: whether the quick bar finds everything, also notes and copied text, or only\n\
             # actions\nfinds = {seeks}\n\n\
             # clipboard: keep the last few copied things there while it runs, or off\nclipboard = {clipboard}\n\n\
             # downloads: show what browsers download, or hide\ndownloads = {loads}\n\n\
             # downloaded: only in its folder, or on the shelf as well\ndownloaded = {downloaded}\n\n\
             # browser: one that was hidden for a download: close it then, or show it\nbrowser = {behind}\n\n\
             # picked: colours from the screen are copied as hex, rgb or hsl\npicked = {code}\n\n\
             # in call: show how long a call takes, or hide\nin call = {in_call}\n\n\
             # listening: count which songs play, only on this PC, or off\nlistening = {listening}\n\n\
             # wraps: write down every song for a wrap of the week and the month, on or off\nwraps = {wraps}\n\n\
             # only music: videos in a browser only count if they're surely songs, on or off\n\
             only music = {only_songs}\n\n\
             # wrap pictures: covers and artists in it, which come from Deezer, on or off\nwrap pictures = {pictures}\n\n\
             # lyrics kept: keep the lyrics of songs on this PC for 30 days, on or off\nlyrics kept = {words}\n\n\
             # pictures kept: keep covers and artists from the internet for a day, on or off\npictures kept = {images}\n\n\
             # log: short, only when something goes wrong, or detailed to find out why\nlog = {log}\n\n\
             # ahead: minutes before a meeting it counts down, 0 to 30\nahead = {ahead:.0}\n\n\
             # calendar: show its page always, or only once one is linked\ncalendar = {agenda}\n\n\
             # new events: go to google once it's connected, or stay here\nnew events = {events}\n\n\
             # calendar view: what it starts with on the big island: day, week, month or map\n\
             calendar view = {sight}\n\n\
             # maps: of where something in the calendar is, from OpenStreetMap, on or off\nmaps = {maps}\n\n\
             # places in: what opens a place: google, apple, bing or openstreetmap\nplaces in = {whose}\n\n\
             # updates: auto to install them, tell to only say so, or off\nupdates = {updates}\n\n\
             # commands: on lets the island command show and ask things, or off\ncommands = {commands}\n\n\
             # chats: show whose turn it is in Claude Code and Codex, or hide\nchats = {chats}\n\n\
             # turns: when one is done or needs you, open its page for a while, note, or quiet\n\
             turns = {turns}\n\n\
             # said: show what you and they wrote on that page, or hide\nsaid = {said}\n\n\
             # replies: show the buttons of Claude's app below its answer there, or hide\n\
             replies = {replies}\n\n\
             # stays: minutes a chat stays when it's done, 0 to 30\nstays = {:.0}\n\n\
             # second: show a second thing beside the first, or hide\nsecond = {second}\n\n\
             # swipe: on to go to the next one that way, or off\nswipe = {swipe}\n\n\
             # shows: always, or only on hover: rest the pointer at its edge\n\
             shows = {showing}\n\n\
             # after: how many seconds it has to rest there\nafter = {after:.2}\n\n\
             # comes: on to come out by itself when it needs you, or off\ncomes = {comes}\n\n\
             # throws: on to throw it at its edge to get rid of it, or off\nthrows = {throws}\n\n\
             # hears: what the bars listen to, only the player or everything\nhears = {}\n\n\
             # quiet: programs that may not, such as Claude, npm\nquiet = {quiet}\n\n\
             # over: programs it stays over in full screen, such as vlc.exe; chrome.exe\nover = {over}\n\n\
             # history: keep a list of the apps that used the island, or off\nhistory = {history}\n\n\
             # sidebar: names of the pages in the settings, or only icons\nsidebar = {sidebar}\n\n\
             # guide: seen, or new to be shown around once more\nguide = {guide}\n\n\
             # timers: minutes to choose from in the menu\ntimers = {timers}\n\n\
             # screen: empty for the main one, or pointer to go along with that\nscreen = {screen}\n\n\
             # accent: of switches and marks: {accents}\naccent = {}\n\n\
             # from: where the colours behind a song come from: cover or accent\nfrom = {}\n\n\
             # names: on the small island, the title or both, with who sings it\nnames = {}\n\n\
             # small: the small island from left to right: cover, title, lyrics, bars, time, nothing\n\
             small = {}\n\n\
             # wide: how wide that is at least, 270 to 600\nwide = {:.0}\n\n\
             # corner: of the player: bars, lyrics or nothing\ncorner = {}\n\n\
             # foot: the same below its buttons\nfoot = {}\n\n\
             # side: of the player with the cover, left or right\nside = {}\n\n\
             # times: at the end of its progress: the length, what's left, until when, or nothing\n\
             times = {}\n\n\
             # sung: how lyrics light up: word, line, or one word at a time\nsung = {}\n\n\
             # adlibs: such as (yeah), on the small island in their line, instead of the bars, or hide\nadlibs = {}\n\n\
             # calls: the same in the open player, show or hide\ncalls = {calls}\n\n\
             # gives: on for no bars in a song with those, so its lyrics have the room, or off\n\
             gives = {gives}\n\n\
             # censor: stars for rude words in lyrics: off, full, partial or lean\ncensor = {}\n\n\
             # lyrics: ask lrclib, lastwave or both for them\nlyrics = {}\n\n\
             # early: seconds lyrics come earlier, or later below 0\nearly = {:.1}\n\n\
             # next: the song after this one beside the island: hide, at the end, or always\nnext = {}\n\n\
             # soon: how many seconds before the end, 5 to 60\nsoon = {:.0}\n\n\
             # spotify: the Client ID of your own app there, instead of the island's\nspotify = {}\n\n\
             # cover: rounded, round or record\ncover = {}\n\n\
             # drawn: the bars as bars, dots or a line\ndrawn = {}\n\n\
             # paint: the bars like the song, white or accent\npaint = {}\n\n\
             # pair: the second island apart from the first, or joined\npair = {}\n\n\
             # centred: all islands together are in the middle, on or off\ncentred = {centred}\n\n\
             # watches: repositories on GitHub, with ; between them. Each has seven words, note, page\n\
             # or off, for pull requests, reviews, checks, pushes, releases, issues and stars, and then\n\
             # the branches whose pushes count, or none for all of them\nwatches = {watches}\n\n\
             # tells: the seven words a new one starts with\ntells = {tells}\n\n\
             # doings: also what you do on GitHub yourself, on or off\ndoings = {doings}\n\n\
             # bots: also what bots do there, on or off\nbots = {bots}\n\n\
             # runs: checks on GitHub show while they run, on or off\nruns = {runs}\n\n\
             # changes: a click on one there shows it on the island, or in the browser\nchanges = {changes}\n\n\
             # actions: approve, merge and run again from there, show or hide\nactions = {acts}\n\n\
             # badges: repositories have their own icon if there is one, on or off\nbadges = {badges}\n\n\
             # diffs: the colours of changes: pierre, island, blue or quiet\ndiffs = {dye}\n\n\
             # beside: what's next to lines that changed: bars, signs or nothing\nbeside = {beside}\n\n\
             # syntax: colours for the code in there, on or off\nsyntax = {syntax}\n\n\
             # slider: the volume of Spotify is the one in its own window, spotify, or the one\n\
             # Windows has for it, windows\nslider = {slider}\n\n\
             # wheel: changes the volume, goes to other songs, or nothing\nwheel = {}\n\n\
             # middle: a click with that button: pause, next, mute or nothing\nmiddle = {}\n\n\
             # notes: how many seconds a few words show, 1.5 to 10\nnotes = {:.1}\n\n\
             # focus: minutes of work and of a break\nfocus = {}, {}\n\n\
             # language: windows, english, deutsch, español or français\nlanguage = {tongue}\n\n\
             # motion: like windows has it, full or less\nmotion = {motion}\n\n\
             # performance: nothing moves and the graphics card has less to do, on or off\nperformance = {performance}\n\n\
             # texts: as large as windows makes them, or usual\ntexts = {texts}\n\n\
             # kept: days the history goes back, 7, 30 or 90, or all\nkept = {kept}\n\n\
             # profile: none, by app, or the name of one. Each has its apps, then |, and then\n\
             # what's different while it's in use\nprofile = {uses}\n{profiles}",
            self.feel.bounce,
            self.feel.length,
            self.titles.every,
            self.titles.pace,
            self.bars.lively,
            self.strength,
            self.speed,
            self.waves,
            self.black.word(),
            self.stays,
            self.hears.word(),
            self.accent.word(),
            self.from.word(),
            self.names.word(),
            self.small.map(Thing::word).join(", "),
            self.wide,
            self.corner.word(),
            self.foot.word(),
            self.hand.word(),
            self.times.word(),
            self.sung.word(),
            self.adlibs.word(),
            self.censor.word(),
            self.lines.word(),
            self.early,
            self.next.word(),
            self.soon,
            self.client,
            self.cover.word(),
            self.bars.drawn.word(),
            self.bars.paint.word(),
            self.pair.word(),
            self.wheel.word(),
            self.middle.word(),
            self.notes,
            self.focus[0],
            self.focus[1],
        )
    }
}

/// The most minutes before a meeting.
pub const AHEAD: f32 = 30.0;

/// How many programs it can stay over.
pub const OVER: usize = 12;

/// Whether two files are the same program, which moves to another folder with an
/// update now and then.
pub fn same_app(a: &str, b: &str) -> bool {
    let name = |f: &str| f.rsplit(['\\', '/']).next().unwrap_or(f).to_lowercase();
    name(a) == name(b)
}

fn words(text: &str) -> Vec<String> {
    text.split(',').map(str::trim).filter(|w| !w.is_empty()).map(String::from).collect()
}

/// One of the things not everyone wants to see around a song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    Bars,
    Volume,
    Progress,
    /// Shuffle and repeat.
    Modes,
    Genius,
    /// The icon of the app that plays.
    Icon,
    /// What's known about the song.
    Stats,
    /// The way to the big player.
    Large,
    /// The heart, and the way to someone's playlists.
    Like,
}

impl Extra {
    pub const ALL: [Self; 9] = [
        Self::Bars,
        Self::Volume,
        Self::Progress,
        Self::Modes,
        Self::Genius,
        Self::Icon,
        Self::Stats,
        Self::Large,
        Self::Like,
    ];

    fn word(self) -> &'static str {
        match self {
            Self::Bars => "bars",
            Self::Volume => "volume",
            Self::Progress => "progress",
            Self::Modes => "shuffle",
            Self::Genius => "genius",
            Self::Icon => "icon",
            Self::Stats => "stats",
            Self::Large => "big",
            Self::Like => "like",
        }
    }
}

/// Which of them show, by their place in `Extra::ALL`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extras([bool; 9]);

impl Default for Extras {
    fn default() -> Self {
        Self([true; 9])
    }
}

impl Extras {
    /// Those that came later, and the word for being without one.
    const LATER: [(Extra, &str); 3] =
        [(Extra::Stats, "no stats"), (Extra::Large, "no big"), (Extra::Like, "no like")];
    pub const NONE: Self = Self([false; 9]);

    pub fn has(self, e: Extra) -> bool {
        self.0[e as usize]
    }

    pub fn flip(&mut self, e: Extra) {
        self.0[e as usize] ^= true;
    }

    fn parse(text: &str) -> Self {
        let words: Vec<_> = text.split(',').map(str::trim).collect();
        // files from before they were there don't mention them
        let new = |e| {
            let off = Self::LATER.iter().find(|(l, _)| *l == e).map(|(_, off)| *off);
            off.is_some_and(|off| !text.trim().is_empty() && !words.contains(&off))
        };
        Self(Extra::ALL.map(|e| words.contains(&e.word()) || new(e)))
    }

    fn write(self) -> String {
        let shown = Extra::ALL.into_iter().filter(|e| self.has(*e));
        let gone = Self::LATER.iter().filter(|(e, _)| !self.has(*e)).map(|(_, off)| *off);
        shown.map(Extra::word).chain(gone).collect::<Vec<_>>().join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weather::At;

    /// Nobody chose to do without what wasn't there yet.
    #[test]
    fn the_overview_has_four_rows() {
        let read = |text: &str| Settings::parse(&format!("overview = {text}")).cards;
        let words =
            |text: &str| read(text).iter().map(|t| t.write()).collect::<Vec<_>>().join(", ");
        // as it was written before there could be more than four
        assert_eq!(words("song, nothing, time, nothing"), "song, time");
        assert_eq!(words("song wide, time, song, pc"), "song wide, time, pc");
        assert_eq!(
            (words("song, tides"), words("nothing")),
            ("time, weather".into(), "time, weather".into())
        );
        let many = "time, weather, song, timer, going, shelf, batteries, calendar, notes";
        assert_eq!(read(many).len(), TILES);
        let wide = "time wide, weather wide, song wide, timer wide, going";
        assert_eq!(words(wide), "time wide, weather wide, song wide, timer wide");
        let mut all = read("time wide, weather wide, song wide, going");
        assert!(add_card(&mut all, Card::Shelf) && !add_card(&mut all, Card::Notes));
        assert!(!add_card(&mut all, Card::Shelf) && all.len() == 5);
    }

    #[test]
    fn older_files_have_the_stats_button() {
        let has = |text| Extras::parse(text).has(Extra::Stats);
        assert!(has("bars, genius") && has("bars, stats") && !has("bars, no stats"));
        assert_eq!(Extras::parse(&Extras::NONE.write()), Extras::NONE);
        let has = |text| Extras::parse(text).has(Extra::Large);
        assert!(has("bars, no stats") && !has("bars, no big"));
        let has = |text| Extras::parse(text).has(Extra::Like);
        assert!(has("bars, no big") && !has("bars, no like"));
    }

    #[test]
    fn a_profile_nobody_knows_stays_in_use() {
        let of = |uses| Settings { uses, profiles: Vec::new(), ..Settings::default() }.write();
        let (none, by_app) = (of(Uses::None), of(Uses::ByApp));
        let kept = with_profile(&none, "size = 1.00\r\nprofile = Work\r\n");
        assert_eq!(kept, none.replace("\nprofile = none\n", "\nprofile = Work\n"));
        assert!(kept != none && with_profile(&kept, &kept) == kept);
        // whoever chose something else gets that
        assert_eq!(with_profile(&by_app, &kept), by_app);
        for before in [none.as_str(), by_app.as_str(), ""] {
            assert_eq!(with_profile(&none, before), none);
        }
    }

    #[test]
    fn whats_personal_is_apart() {
        let all = Settings {
            places: Place::list("here; 1.50 2.50 Somewhere"),
            over: vec!["mine.exe".into()],
            profiles: vec![Profile::read("Work", "mine.exe | look=floating").unwrap()],
            uses: Uses::One(0),
            ..Settings::default()
        };
        let (text, own) = part(&all.write());
        assert!(!text.contains("Somewhere") && !text.contains("mine.exe"));
        assert!(text.contains("# places:") && text.contains("profile = Work"));
        assert_eq!(own.lines().count(), PERSONAL.len() + 1);
        assert!(Settings::parse(&join(&text, &own)) == all);
        assert!(join(&text, "").trim_end() == text.trim_end());
        let told = changes(&Settings { size: 1.2, ..Settings::default() }, &all).join("\n");
        assert!(told.contains("size = 1.00") && told.contains("\nplaces\n"), "{told}");
        assert!(!["Somewhere", "mine.exe", "Work"].iter().any(|w| told.contains(w)), "{told}");
        assert!(changes(&all, &all).is_empty());
        // whoever writes one of them into the file means it
        let typed = Settings::parse(&join(&format!("{text}over = theirs.exe\n"), &own));
        assert_eq!((typed.over, typed.places), (vec!["theirs.exe".to_string()], all.places));
    }

    #[test]
    fn comes_back_the_same() {
        let s = Settings {
            look: Look::Floating,
            feel: Feel { bounce: 0.45, length: 0.6 },
            show_song: false,
            peek: false,
            titles: Titles { when: When::Every, every: 45.0, pace: 20.0 },
            updates: Updates::Alone,
            commands: false,
            quiet: vec!["Claude".into(), "npm".into()],
            over: vec![r"C:\Program Files\VLC\vlc.exe".into(), "chrome.exe".into()],
            history: false,
            sidebar: false,
            paused: Paused::Stays,
            apps: Apps {
                who: Who::Picked,
                with: vec!["Spotify.exe".into(), "a_b!App".into()],
                without: vec!["Chrome".into()],
            },
            bars: Bars {
                count: 8,
                below: true,
                lively: 0.8,
                drawn: Drawn::Line,
                paint: Paint::White,
            },
            own_volume: true,
            mixer: false,
            outputs: false,
            silent: vec!["Speakers (USB Audio)".into(), "LG TV".into()],
            toasts: true,
            toast_words: false,
            missed: false,
            toasts_without: vec!["Mail".into(), "Phone Link".into()],
            chats: false,
            turns: Turns::Quiet,
            said: false,
            replies: false,
            stays: 12.0,
            second: false,
            swipe: false,
            hides: true,
            after: 1.25,
            comes: false,
            throws: false,
            hears: Hears::Everything,
            links: false,
            caps: false,
            smileys: false,
            tips: false,
            timers: vec![3, 45],
            colours: Colours::Still,
            strength: 0.3,
            speed: 2.5,
            waves: 0.0,
            black: Black::Bottom,
            screenshots: false,
            copied: false,
            notebook: false,
            rates: false,
            seeks: false,
            clipboard: true,
            loads: false,
            keeps_loads: true,
            keeps_words: false,
            keeps_pictures: false,
            details: true,
            wraps: true,
            only_songs: false,
            wrap_pictures: false,
            behind: After::Show,
            code: Code::Hsl,
            in_call: false,
            listening: true,
            ahead: 5.0,
            agenda: true,
            google: false,
            sight: Sight::Month,
            maps: true,
            opens: Maps::Bing,
            tabs: Tabs::Hidden,
            left_out: vec![Tab::Clock, Tab::Busy],
            gauges: Gauges::Terminal,
            guided: true,
            extras: Extras([true, false, true, false, false, true, false, false, true]),
            follows: false,
            size: 1.25,
            place: 0.0,
            edge: Edge::Left,
            clock: true,
            cards: vec![
                Tile { card: Card::Song, wide: true },
                Tile::of(Card::Time),
                Tile::of(Card::Batteries),
                Tile::of(Card::Going),
                Tile::of(Card::Yours),
            ],
            home: true,
            clocks: City::list("Tokyo = Tokyo Standard Time; Porto = GMT Standard Time"),
            left: Lip::Time,
            right: Lip::Battery,
            weather: true,
            intro: false,
            big: true,
            aside: false,
            reads: false,
            closes: [Closes::Timer, Closes::Never],
            stays_for: [45.0, 120.0],
            loud: 0.25,
            rings: Rings::Alarm,
            chimes: false,
            roomy: 80.0,
            tones: Colours::Still,
            letters: 1.3,
            places: vec![
                Place::Set { at: At { lat: 48.14, lon: 11.58 }, name: "At home".into() },
                Place::Here,
            ],
            near: Near::Exact,
            degrees: Degrees::Fahrenheit,
            sky: true,
            rain: false,
            outside: false,
            keys: {
                let mut keys = Shortcuts::default();
                keys.set(Deed::Open, Shortcut::parse("Ctrl + Alt + F9"));
                keys.set(Deed::Clock, Shortcut::parse("Win + Alt + Num 3"));
                keys
            },
            screen: Some(r"\\.\DISPLAY2".into()),
            accent: Accent::Mint,
            from: From::Accent,
            names: Names::Both,
            sung: Sung::One,
            adlibs: Adlibs::Apart,
            calls: false,
            gives: false,
            censor: Censor::Lean,
            lines: Lines::Lastwave,
            early: -0.4,
            song_early: None,
            next: Next::Always,
            soon: 33.0,
            client: "0123456789abcdef0123456789abcdef".into(),
            small: [Thing::Words, Thing::Time, Thing::Nothing],
            wide: 333.0,
            corner: Spot::Words,
            foot: Spot::Bars,
            hand: Hand::Right,
            times: Times::Left,
            cover: Shape::Record,
            pair: Pair::Joined,
            centred: true,
            watches: Watch::list(
                "a/b off note page off note ; c/d note off off off off off off main x/y",
            ),
            tells: [Tell::Off; 7],
            doings: true,
            bots: true,
            runs: false,
            inside: false,
            acts: false,
            badges: false,
            dye: Dye::Blue,
            beside: Beside::Signs,
            syntax: false,
            slider: false,
            wheel: Wheel::Songs,
            middle: Middle::Mute,
            notes: 6.5,
            focus: [50, 10],
            profiles: Profile::usual()[1..].to_vec(),
            uses: Uses::One(1),
            motion: Motion::Less,
            performance: true,
            tongue: Tongue::Spanish,
            texts: false,
            kept: Kept::Month,
        };
        assert_eq!(Settings::parse(&s.write()), s);
        assert_eq!(Settings::parse(&s.write().replace('\n', "\r\n")), s);
    }

    #[test]
    fn nonsense_becomes_defaults() {
        let s = Settings::parse("look = sideways\nbounce = NaN\nlength =\nhello\n= 3\nscreen =");
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn keys_in_the_file_are_checked_as_well() {
        let keys = |t| Shortcut::parse(t);
        let of = |text: &str, d| Settings::parse(text).keys.of(d);
        // the first of two keeps them, but not from how it comes
        let twice = "keys play = Ctrl+Alt+P\nkeys next = ctrl + alt + p";
        assert_eq!(
            (of(twice, Deed::Toggle), of(twice, Deed::Next)),
            (keys("Ctrl + Alt + P"), None)
        );
        let usual = "keys play = Win + Alt + I";
        assert_eq!((of(usual, Deed::Toggle), of(usual, Deed::Open)), (keys("Win + Alt + I"), None));
        // nonsense changes nothing, and off is off
        for text in ["shortcut = banana", "shortcut = Alt + F4", "keys dance = Ctrl + Alt + D"] {
            assert_eq!(Settings::parse(text), Settings::default(), "{text}");
        }
        assert_eq!(of("shortcut = off", Deed::Open), None);
    }

    #[test]
    fn numbers_stay_in_a_sane_range() {
        let s = Settings::parse("bounce = 9\nlength = 0");
        assert_eq!((s.feel.bounce, s.feel.length), (0.6, 0.1));
        assert_eq!(Settings::parse("timers = 0, 4, x, 9999, 7").timers, [4, 7]);
        assert_eq!(Settings::parse("player =").extras, Extras::NONE);
        let some = Settings::parse("player = volume,icon, sparkles").extras;
        assert_eq!(some.write(), "volume, icon, stats, big, like");
        assert_eq!(Settings::parse("timers = none").timers, [1, 5, 10, 25]);
    }
}
