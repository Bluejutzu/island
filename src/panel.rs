//! The island's own menu, and what its settings window holds: where everything
//! sits and what a click lands on, in units from the top left corner.

use crate::apps::{Kind, Who};
use crate::history::Which;
use crate::keys::Deed;
use crate::places::{Area, Track};
use crate::settings::{
    Accent, Amount, Colours, Drawn, EARLY, EVERY, Extra, From, Hand, Hears, Lines, Look, Middle,
    NOTES, Names, PACE, Paint, Pair, Paused, ROUND, SIZES, STAYS, Settings, Shape, Spot, Sung,
    Tabs, Thing, Turns, WIDE, Wheel,
};
use crate::title::When;
use crate::tuck::AFTER;
use crate::update::Updates;

/// What the menu does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// Minutes.
    Timer(u32),
    StopTimer,
    Awake(bool),
    Hide,
    ShowAgain,
    /// Only show it when the pointer rests at the edge, or always.
    Tuck(bool),
    Settings,
    Quit,
    Open,
    ShowInFolder,
    Copy,
    Convert(&'static str),
    Remove,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Title(&'static str),
    /// A small button next to others.
    Chip(Act, String),
    Item(Act, &'static str),
    Line,
}

pub const MENU: f32 = 248.0;
const EDGE: f32 = 7.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Menu {
    pub rows: Vec<(Row, Area)>,
    pub height: f32,
}

impl Menu {
    fn stack(rows: Vec<Vec<Row>>) -> Self {
        let mut y = EDGE;
        let mut list = Vec::new();
        for line in rows {
            let high = match line[0] {
                Row::Title(_) => 28.0,
                Row::Chip(..) => 40.0,
                Row::Item(..) => 36.0,
                Row::Line => 11.0,
            };
            let (gap, n) = (6.0, line.len() as f32);
            let chips = matches!(line[0], Row::Chip(..));
            // chips stand a little further in than what's highlighted as a whole
            let (left, inner) = if chips { (EDGE + 5.0, high - 6.0) } else { (EDGE, high) };
            let wide = (MENU - 2.0 * left - gap * (n - 1.0)) / n;
            for (i, row) in line.into_iter().enumerate() {
                let x = left + (wide + gap) * i as f32;
                list.push((row, Area { left: x, top: y, right: x + wide, bottom: y + inner }));
            }
            y += high;
        }
        Self { rows: list, height: y + EDGE }
    }

    pub fn main(timers: &[u32], timer: bool, awake: bool, hidden: bool, tucks: bool) -> Self {
        let item = |a, words| vec![Row::Item(a, words)];
        let mut rows = if timer {
            vec![item(Act::StopTimer, "Stop the timer")]
        } else {
            let chip = |m: &u32| Row::Chip(Act::Timer(*m), m.to_string());
            let chips: Vec<_> = timers.iter().take(5).map(chip).collect();
            if chips.is_empty() {
                Vec::new()
            } else {
                vec![vec![Row::Title("Start a timer, in minutes")], chips]
            }
        };
        let sleep = if awake { "Let the PC sleep again" } else { "Keep the PC awake" };
        rows.push(item(Act::Awake(!awake), sleep));
        let tuck = if tucks { "Always show it" } else { "Only show it on hover" };
        rows.push(item(Act::Tuck(!tucks), tuck));
        rows.push(if hidden {
            item(Act::ShowAgain, "Show the island again")
        } else {
            item(Act::Hide, "Hide for an hour")
        });
        rows.push(vec![Row::Line]);
        rows.push(item(Act::Settings, "Settings"));
        rows.push(item(Act::Quit, "Quit"));
        Self::stack(rows)
    }

    /// For a file on the shelf.
    pub fn file(convert: bool) -> Self {
        let item = |a, words| vec![Row::Item(a, words)];
        let mut rows = vec![
            item(Act::Open, "Open"),
            item(Act::ShowInFolder, "Show in folder"),
            item(Act::Copy, "Copy"),
        ];
        if convert {
            rows.push(vec![Row::Line]);
            rows.push(vec![Row::Title("Convert with bmux")]);
            rows.push(vec![
                Row::Chip(Act::Convert("webp"), "WebP".into()),
                Row::Chip(Act::Convert("avif"), "AVIF".into()),
            ]);
        }
        rows.push(vec![Row::Line]);
        rows.push(item(Act::Remove, "Take off the shelf"));
        Self::stack(rows)
    }

    pub fn act(&self, i: usize) -> Option<Act> {
        match self.rows.get(i)?.0 {
            Row::Chip(a, _) | Row::Item(a, _) => Some(a),
            Row::Title(_) | Row::Line => None,
        }
    }

    pub fn hit(&self, x: f32, y: f32) -> Option<usize> {
        let at = self.rows.iter().position(|(_, a)| a.holds(x, y, 0.0))?;
        self.act(at).map(|_| at)
    }

    /// The next one for the arrow keys, round and round.
    pub fn after(&self, from: Option<usize>, back: bool) -> Option<usize> {
        let n = self.rows.len();
        let start = from.unwrap_or(if back { 0 } else { n.checked_sub(1)? });
        let step = |i: usize| if back { (start + n - i) % n } else { (start + i) % n };
        (1..=n).map(step).find(|i| self.act(*i).is_some())
    }
}

/// How large the settings window is at first, and at least.
pub const USUAL: (f32, f32) = (960.0, 640.0);
pub const LEAST: (f32, f32) = (760.0, 588.0);

/// The inside of the settings window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub wide: f32,
    pub high: f32,
    /// How far the names of the pages are folded out, from 0 to 1.
    pub side: f32,
}

impl Default for Room {
    fn default() -> Self {
        Self { wide: USUAL.0, high: USUAL.1, side: 1.0 }
    }
}

impl Room {
    /// Where the names of the pages end.
    pub fn aside(&self) -> f32 {
        50.0 + 132.0 * self.side
    }

    /// From where to where a page goes. Lists take more room than switches,
    /// which nobody finds far away from their words.
    pub fn page(&self, section: Section) -> (f32, f32) {
        let (left, right) = (self.aside() + 26.0, self.wide - 32.0);
        let wide = section.is_list() && section != Section::Keys;
        let most = if wide { 1280.0 } else { 720.0 };
        let spare = (right - left - most).max(0.0) / 2.0;
        (left + spare, right - spare)
    }
}

/// A page of the settings, in the order of the sidebar. Some share a name there,
/// and have tabs next to each other instead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Look,
    Hiding,
    Player,
    Small,
    Songs,
    Lyrics,
    Titles,
    Colours,
    Bars,
    Activity,
    Shelf,
    Apps,
    History,
    General,
    Keys,
    Mouse,
    Updates,
    Privacy,
}

impl Section {
    pub const ALL: [Self; 18] = [
        Self::Look,
        Self::Hiding,
        Self::Player,
        Self::Small,
        Self::Songs,
        Self::Lyrics,
        Self::Titles,
        Self::Colours,
        Self::Bars,
        Self::Activity,
        Self::Shelf,
        Self::Apps,
        Self::History,
        Self::General,
        Self::Keys,
        Self::Mouse,
        Self::Updates,
        Self::Privacy,
    ];
    /// Those with a name of their own in the sidebar, a little apart by what
    /// they're for.
    pub const SIDE: [&[Self]; 3] = [
        &[Self::Look, Self::Player, Self::Activity, Self::Shelf],
        &[Self::Apps, Self::History],
        &[Self::General, Self::Keys, Self::Updates, Self::Privacy],
    ];

    /// Whose name it's under.
    pub fn home(self) -> Self {
        match self {
            Self::Hiding => Self::Look,
            Self::Small | Self::Songs | Self::Lyrics => Self::Player,
            Self::Titles | Self::Colours | Self::Bars => Self::Player,
            Self::Mouse => Self::Keys,
            other => other,
        }
    }

    /// All pages under the same name, if there's more than this one.
    pub fn tabs(self) -> &'static [Self] {
        match self.home() {
            Self::Look => &[Self::Look, Self::Hiding],
            Self::Player => &[
                Self::Player,
                Self::Small,
                Self::Songs,
                Self::Lyrics,
                Self::Titles,
                Self::Colours,
                Self::Bars,
            ],
            Self::Keys => &[Self::Keys, Self::Mouse],
            _ => &[],
        }
    }

    /// How far down the sidebar its name starts.
    pub fn top(self) -> f32 {
        let mut top = 58.0;
        for group in Self::SIDE {
            for s in group {
                if *s == self.home() {
                    return top;
                }
                top += 34.0;
            }
            top += 14.0;
        }
        top
    }

    /// In the sidebar, or on its tab.
    pub fn name(self) -> &'static str {
        match self {
            Self::Look => "Look",
            Self::Small => "Small island",
            Self::Songs => "Songs",
            Self::Lyrics => "Lyrics",
            Self::Titles => "Long titles",
            Self::Colours => "Colours",
            Self::Bars => "Bars",
            Self::Player => "Player",
            Self::Activity => "Going on",
            Self::Apps => "Apps",
            Self::History => "History",
            Self::Shelf => "Shelf and timers",
            Self::General => "General",
            Self::Keys => "Shortcuts",
            Self::Mouse => "Keys and mouse",
            Self::Hiding => "Hiding",
            Self::Updates => "Updates",
            Self::Privacy => "Privacy",
        }
    }

    pub fn tab(self) -> &'static str {
        match self {
            Self::Look => "Shape",
            Self::Player => "Open",
            Self::Small => "Small",
            Self::Titles => "Titles",
            Self::Keys => "Anywhere",
            Self::Mouse => "On it",
            other => other.name(),
        }
    }

    /// Goes on below the window's edge.
    pub fn is_list(self) -> bool {
        matches!(self, Self::Apps | Self::History | Self::Privacy | Self::Keys)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    Song,
    Screenshots,
    Copied,
    Start,
    Peek,
    /// The `island` command may show and ask things.
    Commands,
    Caps,
    Mixer,
    /// Keep a list of who was on the island.
    History,
    /// Whose turn it is in a chat.
    Chats,
    /// An island beside the first.
    Second,
    Swipe,
    /// What was written in a chat.
    Said,
    /// It comes out by itself when it needs you.
    Comes,
    /// Held by its lower edge, it can be thrown away.
    Throws,
    /// The time shows while nothing else does.
    Clock,
    /// The words of a song on the small island, and in the player.
    Along,
    Within,
    Extra(Extra),
}

impl Toggle {
    const EXTRAS: usize = 18;
    pub const COUNT: usize = Self::EXTRAS + Extra::ALL.len();

    /// Whether it's on, except for `Start`, which only Windows knows.
    pub fn of(self, s: &Settings) -> bool {
        match self {
            Self::Song => s.show_song,
            Self::Screenshots => s.screenshots,
            Self::Copied => s.copied,
            Self::Start => false,
            Self::Peek => s.peek,
            Self::Commands => s.commands,
            Self::Caps => s.caps,
            Self::Mixer => s.mixer,
            Self::History => s.history,
            Self::Chats => s.chats,
            Self::Second => s.second,
            Self::Swipe => s.swipe,
            Self::Said => s.said,
            Self::Comes => s.comes,
            Self::Throws => s.throws,
            Self::Clock => s.clock,
            Self::Along => s.small.contains(&Thing::Words),
            Self::Within => s.corner == Spot::Words || s.foot == Spot::Words,
            Self::Extra(e) => s.extras.has(e),
        }
    }

    pub fn flip(self, s: &mut Settings) {
        let on = match self {
            Self::Song => &mut s.show_song,
            Self::Screenshots => &mut s.screenshots,
            Self::Copied => &mut s.copied,
            Self::Start => return,
            Self::Peek => &mut s.peek,
            Self::Commands => &mut s.commands,
            Self::Caps => &mut s.caps,
            Self::Mixer => &mut s.mixer,
            Self::History => &mut s.history,
            Self::Chats => &mut s.chats,
            Self::Second => &mut s.second,
            Self::Swipe => &mut s.swipe,
            Self::Said => &mut s.said,
            Self::Comes => &mut s.comes,
            Self::Throws => &mut s.throws,
            Self::Clock => &mut s.clock,
            Self::Along => return along(s),
            Self::Within => return within(s),
            Self::Extra(e) => return s.extras.flip(e),
        };
        *on = !*on;
    }

    pub fn all() -> impl Iterator<Item = Self> {
        let rest = [
            Self::Song,
            Self::Screenshots,
            Self::Copied,
            Self::Start,
            Self::Peek,
            Self::Commands,
            Self::Caps,
            Self::Mixer,
            Self::History,
            Self::Chats,
            Self::Second,
            Self::Swipe,
            Self::Said,
            Self::Comes,
            Self::Throws,
            Self::Clock,
            Self::Along,
            Self::Within,
        ];
        rest.into_iter().chain(Extra::ALL.map(Self::Extra))
    }

    pub fn slot(self) -> usize {
        match self {
            Self::Song => 0,
            Self::Screenshots => 1,
            Self::Copied => 2,
            Self::Start => 3,
            Self::Peek => 4,
            Self::Commands => 5,
            Self::Caps => 6,
            Self::Mixer => 7,
            Self::History => 8,
            Self::Chats => 9,
            Self::Second => 10,
            Self::Swipe => 11,
            Self::Said => 12,
            Self::Comes => 13,
            Self::Clock => 15,
            Self::Throws => 14,
            Self::Along => 16,
            Self::Within => 17,
            Self::Extra(e) => Self::EXTRAS + e as usize,
        }
    }
}

/// Puts the words of a song on the small island where the title was, or that
/// back.
fn along(s: &mut Settings) {
    let at = |s: &Settings, t| s.small.iter().position(|o| *o == t);
    if let Some(i) = at(s, Thing::Words) {
        let titled = at(s, Thing::Title).is_some();
        s.small[i] = if titled { Thing::Nothing } else { Thing::Title };
    } else {
        put(s, at(s, Thing::Title).unwrap_or(1), Thing::Words);
    }
}

/// The same in the player, below its buttons.
fn within(s: &mut Settings) {
    if s.foot == Spot::Words {
        s.foot = Spot::Nothing;
    } else if s.corner == Spot::Words {
        s.corner = if s.foot == Spot::Bars { Spot::Nothing } else { Spot::Bars };
    } else {
        // the bars move up if they were there
        spot(s, true, Spot::Words);
    }
}

/// What was there goes to where the other one comes from.
fn put(s: &mut Settings, i: usize, t: Thing) {
    if t != Thing::Nothing
        && let Some(from) = s.small.iter().position(|o| *o == t)
    {
        s.small[from] = s.small[i];
    }
    s.small[i] = t;
    if t == Thing::Bars && !s.extras.has(Extra::Bars) {
        s.extras.flip(Extra::Bars);
    }
    // a line needs more room than a name
    if t == Thing::Words {
        let both = s.small.contains(&Thing::Title);
        s.wide = s.wide.max(if both { 420.0 } else { 340.0 });
    }
}

fn spot(s: &mut Settings, foot: bool, to: Spot) {
    let (here, there) =
        if foot { (&mut s.foot, &mut s.corner) } else { (&mut s.corner, &mut s.foot) };
    if to != Spot::Nothing && *there == to {
        *there = *here;
    }
    *here = to;
    if to == Spot::Bars && !s.extras.has(Extra::Bars) {
        s.extras.flip(Extra::Bars);
    }
}

/// One of a few next to each other, for settings that need no more than that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Accent,
    Tabs,
    Cover,
    Names,
    /// The small island from left to right.
    First,
    Middlemost,
    Last,
    Corner,
    Foot,
    Hand,
    Sung,
    Lines,
    From,
    Drawn,
    Paint,
    Hears,
    Pair,
    Wheel,
    Middle,
}

/// Passes `$do` the setting a pick is about.
macro_rules! picked {
    ($pick:expr, $s:expr, $kind:ident, $at:ident => $do:expr) => {
        match $pick {
            Pick::Accent => {
                type $kind = Accent;
                let $at = $s.accent;
                $do
            }
            Pick::Tabs => {
                type $kind = Tabs;
                let $at = $s.tabs;
                $do
            }
            Pick::Cover => {
                type $kind = Shape;
                let $at = $s.cover;
                $do
            }
            Pick::Names => {
                type $kind = Names;
                let $at = $s.names;
                $do
            }
            Pick::First => {
                type $kind = Thing;
                let $at = $s.small[0];
                $do
            }
            Pick::Middlemost => {
                type $kind = Thing;
                let $at = $s.small[1];
                $do
            }
            Pick::Last => {
                type $kind = Thing;
                let $at = $s.small[2];
                $do
            }
            Pick::Corner => {
                type $kind = Spot;
                let $at = $s.corner;
                $do
            }
            Pick::Foot => {
                type $kind = Spot;
                let $at = $s.foot;
                $do
            }
            Pick::Hand => {
                type $kind = Hand;
                let $at = $s.hand;
                $do
            }
            Pick::Sung => {
                type $kind = Sung;
                let $at = $s.sung;
                $do
            }
            Pick::Lines => {
                type $kind = Lines;
                let $at = $s.lines;
                $do
            }
            Pick::From => {
                type $kind = From;
                let $at = $s.from;
                $do
            }
            Pick::Drawn => {
                type $kind = Drawn;
                let $at = $s.bars.drawn;
                $do
            }
            Pick::Paint => {
                type $kind = Paint;
                let $at = $s.bars.paint;
                $do
            }
            Pick::Pair => {
                type $kind = Pair;
                let $at = $s.pair;
                $do
            }
            Pick::Hears => {
                type $kind = Hears;
                let $at = $s.hears;
                $do
            }
            Pick::Wheel => {
                type $kind = Wheel;
                let $at = $s.wheel;
                $do
            }
            Pick::Middle => {
                type $kind = Middle;
                let $at = $s.middle;
                $do
            }
        }
    };
}

impl Pick {
    pub const ALL: [Self; 19] = [
        Self::Accent,
        Self::Tabs,
        Self::Hears,
        Self::Cover,
        Self::Names,
        Self::First,
        Self::Middlemost,
        Self::Last,
        Self::Corner,
        Self::Foot,
        Self::Hand,
        Self::Sung,
        Self::Lines,
        Self::From,
        Self::Drawn,
        Self::Paint,
        Self::Pair,
        Self::Wheel,
        Self::Middle,
    ];

    pub fn names(self) -> &'static [&'static str] {
        let s = Settings::default();
        picked!(self, s, K, _at => K::NAMES)
    }

    /// Which one it is.
    pub fn of(self, s: &Settings) -> usize {
        picked!(self, s, K, at => K::ALL.iter().position(|o| *o == at).unwrap_or(0))
    }

    pub fn set(self, s: &mut Settings, i: usize) {
        match self {
            Self::Accent => s.accent = Accent::ALL[i],
            Self::Tabs => s.tabs = Tabs::ALL[i],
            Self::Cover => s.cover = Shape::ALL[i],
            Self::Names => s.names = Names::ALL[i],
            Self::First => put(s, 0, Thing::ALL[i]),
            Self::Middlemost => put(s, 1, Thing::ALL[i]),
            Self::Last => put(s, 2, Thing::ALL[i]),
            Self::Corner => spot(s, false, Spot::ALL[i]),
            Self::Foot => spot(s, true, Spot::ALL[i]),
            Self::Hand => s.hand = Hand::ALL[i],
            Self::Sung => s.sung = Sung::ALL[i],
            Self::Lines => s.lines = Lines::ALL[i],
            Self::From => s.from = From::ALL[i],
            Self::Drawn => s.bars.drawn = Drawn::ALL[i],
            Self::Paint => s.bars.paint = Paint::ALL[i],
            Self::Pair => s.pair = Pair::ALL[i],
            Self::Wheel => s.wheel = Wheel::ALL[i],
            Self::Hears => s.hears = Hears::ALL[i],
            Self::Middle => s.middle = Middle::ALL[i],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dial {
    Bounce,
    Pace,
    Strength,
    Speed,
    Waves,
    /// Of the bars.
    Lively,
    /// Seconds until a title glides by again, and how fast it does.
    Every,
    Glide,
    /// Minutes a chat stays when it's done.
    Stays,
    /// Seconds the pointer rests at the edge until it shows.
    After,
    /// How large the island is, and where along the edge.
    Size,
    Place,
    /// Seconds a few words show.
    Notes,
    /// Of the small island.
    Wide,
    /// Seconds the words of a song come earlier or later.
    Early,
}

impl Dial {
    pub fn name(self) -> &'static str {
        match self {
            Self::Bounce => "Bounce",
            Self::Pace => "Pace",
            Self::Strength => "Strength",
            Self::Speed => "Speed",
            Self::Waves => "Waves",
            Self::Lively => "Liveliness",
            Self::Every => "Every",
            Self::Glide => "Speed",
            Self::Stays => "Stays",
            Self::After => "After",
            Self::Size => "Size",
            Self::Place => "Place",
            Self::Notes => "Notes",
            Self::Wide => "Width",
            Self::Early => "Timing",
        }
    }

    /// How far along its bar it is, from 0 to 1.
    pub fn of(self, s: &Settings) -> f32 {
        let along = |v: f32, (from, to): (f32, f32)| (v - from) / (to - from);
        let part = match self {
            Self::Bounce => s.feel.bounce / 0.6,
            // further right is faster
            Self::Pace => 1.0 - (s.feel.length - 0.2) / 0.8,
            Self::Strength => s.strength,
            Self::Speed => s.speed / 3.0,
            Self::Waves => s.waves,
            Self::Lively => s.bars.lively,
            Self::Every => along(s.titles.every, OFTEN),
            Self::Glide => along(s.titles.pace, PACE),
            Self::Stays => s.stays / STAYS,
            Self::After => along(s.after, AFTER),
            Self::Size => along(s.size, SIZES),
            Self::Place => s.place,
            Self::Notes => along(s.notes, NOTES),
            Self::Wide => along(s.wide, WIDE),
            Self::Early => along(s.early, (-EARLY, EARLY)),
        };
        part.clamp(0.0, 1.0)
    }

    pub fn set(self, s: &mut Settings, part: f32) {
        let along = |(from, to): (f32, f32)| from + part * (to - from);
        match self {
            Self::Bounce => s.feel.bounce = part * 0.6,
            Self::Pace => s.feel.length = 0.2 + (1.0 - part) * 0.8,
            Self::Strength => s.strength = part,
            Self::Speed => s.speed = part * 3.0,
            Self::Waves => s.waves = part,
            Self::Lively => s.bars.lively = part,
            Self::Every => s.titles.every = along(OFTEN),
            Self::Glide => s.titles.pace = along(PACE),
            Self::Stays => s.stays = (part * STAYS).round(),
            // in tenths
            Self::After => s.after = (along(AFTER) * 10.0).round() / 10.0,
            // in steps of 5%, so each is a size of its own
            Self::Size => s.size = (along(SIZES) * 20.0).round() / 20.0,
            // the middle is easy to find again
            Self::Place if (part - 0.5).abs() < 0.03 => s.place = 0.5,
            Self::Place => s.place = part,
            // in halves
            Self::Notes => s.notes = (along(NOTES) * 2.0).round() / 2.0,
            Self::Wide => s.wide = along(WIDE).round(),
            // in tenths, so 0 is easy to find again
            Self::Early => s.early = (along((-EARLY, EARLY)) * 10.0).round() / 10.0,
        }
    }
}

/// What the bar for the seconds between two rounds of a title goes to. The file
/// takes longer ones.
const OFTEN: (f32, f32) = (EVERY.0, 120.0);

/// Something to click in the settings window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Section(Section),
    /// Another page under the same name.
    Tab(Section),
    Pick(Pick, usize),
    Look(Look),
    Screen(usize),
    /// Whichever the pointer is on.
    Follow,
    Colours(Colours),
    Paused(Paused),
    Turns(Turns),
    /// Whether it hides until the pointer rests at the edge.
    Hides(bool),
    /// When long titles glide by.
    Titles(When),
    /// Whether scrolling is for the volume of the app that plays.
    Own(bool),
    Amount(Amount),
    /// Whether the bars rise from the bottom.
    Below(bool),
    Who(Who),
    /// Folds the names of the pages in or out.
    Fold,
    /// Back from one app or entry to all of them.
    Back,
    /// The words to look for, which a click removes.
    Search,
    /// Only apps of this kind.
    Kind(Option<Kind>),
    /// One of the apps on the list, and whether it may be on the island.
    Card(usize),
    Add(usize),
    /// The same for the one that's open.
    Flip,
    /// Lets Claude Code or Codex ask on the island, or not any more.
    Connect,
    Which(Which),
    /// One line of the history.
    Entry(usize),
    /// Forgets all of it.
    Clear,
    Toggle(Toggle),
    /// One of the timers, or a round of work and a break from `ROUNDS` on.
    Less(usize),
    More(usize),
    /// Shows the introduction once more.
    Guide,
    File,
    /// Everything back to how it came.
    Reset,
    /// The keys for one thing, and none for it any more.
    Keys(Deed),
    NoKeys(Deed),
    /// Where the words of songs come from.
    Site(usize),
    /// Tells whoever makes it that something is wrong.
    Report,
    Updates(Updates),
    /// Looks for a new version, or installs the one that was found.
    Check,
    /// Shows what's new in this version.
    News,
    /// Opens the licences of the island and of what it uses.
    Licences,
    /// Goes to the history, and shows where all files are.
    Log,
    Files,
}

/// What's open on a page with a list.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Opened {
    /// The list itself.
    #[default]
    List,
    /// An app, whether that's one to connect, and how much it did lately.
    Card {
        connects: bool,
        lately: usize,
    },
    Entry,
}

/// How many there are of what the pages list, and the room for them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    pub screens: usize,
    pub timers: usize,
    /// All apps on the list, and those that come first because they were there.
    pub cards: usize,
    pub mine: usize,
    /// Lines of the history.
    pub entries: usize,
    pub opened: Opened,
    /// How high the words about privacy are.
    pub words: f32,
    /// What has keys.
    pub keyed: [bool; Deed::COUNT],
    /// How far the list was scrolled.
    pub scroll: f32,
    /// The Microsoft Store sees to the updates.
    pub store: bool,
    pub room: Room,
}

/// Where the minutes of work and of a break come after those of the timers.
pub const ROUNDS: usize = 100;

/// What to look for on the page with the apps.
pub const KINDS: [Option<Kind>; 5] =
    [None, Some(Kind::Music), Some(Kind::Video), Some(Kind::Browser), Some(Kind::Tool)];

/// Where the lists start.
pub const CARDS: f32 = 158.0;
pub const ENTRIES: f32 = 114.0;
pub const WORDS: f32 = 176.0;
pub const KEYS: f32 = 104.0;
const CARD: (f32, f32) = (300.0, 76.0);
const BETWEEN: f32 = 12.0;
/// The words above some cards, and one line of the history with what's between.
const HEADING: f32 = 34.0;
const ENTRY: f32 = 58.0;
/// Something keys can do.
const LINE: f32 = 52.0;
/// Below the last one.
const END: f32 = 24.0;

/// Where the words above the first cards are, or above all others.
pub fn heading(n: &Counts, others: bool) -> Option<f32> {
    let top = CARDS - n.scroll;
    match others {
        false => (n.mine > 0).then_some(top),
        true if n.cards == n.mine => None,
        true => Some(top + above(n)),
    }
}

/// What the first cards take, with the words above them.
fn above(n: &Counts) -> f32 {
    let lines = n.mine.div_ceil(columns(n)) as f32;
    if n.mine == 0 { 0.0 } else { HEADING + lines * (CARD.1 + BETWEEN) + 6.0 }
}

fn columns(n: &Counts) -> usize {
    let (left, right) = n.room.page(Section::Apps);
    (((right - left + BETWEEN) / (CARD.0 + BETWEEN)) as usize).max(1)
}

/// One of the apps, also when it's out of sight.
pub fn card(n: &Counts, i: usize) -> Area {
    let (left, right) = n.room.page(Section::Apps);
    let columns = columns(n);
    let wide = (right - left + BETWEEN) / columns as f32;
    let (i, top) = if i < n.mine { (i, 0.0) } else { (i - n.mine, above(n)) };
    let left = left + wide * (i % columns) as f32;
    let top = CARDS - n.scroll + top + HEADING + (CARD.1 + BETWEEN) * (i / columns) as f32;
    Area { left, top, right: left + wide - BETWEEN, bottom: top + CARD.1 }
}

/// The button at its right end.
pub fn add(card: Area) -> Area {
    let y = card.middle().1;
    let right = card.right - 14.0;
    Area { left: right - 32.0, top: y - 16.0, right, bottom: y + 16.0 }
}

/// Where the lines of the history start, all of them or only an app's.
pub fn first_entry(n: &Counts) -> f32 {
    match n.opened {
        Opened::Card { connects, .. } => {
            if connects {
                284.0
            } else {
                230.0
            }
        }
        _ => ENTRIES - n.scroll,
    }
}

pub fn entry(n: &Counts, i: usize) -> Area {
    let (left, right) = n.room.page(Section::History);
    let top = first_entry(n) + ENTRY * i as f32;
    Area { left, top, right, bottom: top + ENTRY - 6.0 }
}

/// The words above what keys can do, group by group.
pub fn deeds(n: &Counts, group: usize) -> f32 {
    let before = &Deed::GROUPS[..group];
    let lines: usize = before.iter().map(|(_, all)| all.len()).sum();
    KEYS - n.scroll + group as f32 * (HEADING + 8.0) + lines as f32 * LINE
}

/// One of them, also when it's out of sight.
pub fn deed(n: &Counts, d: Deed) -> Area {
    let (left, right) = n.room.page(Section::Keys);
    let find = |all: &[Deed]| all.iter().position(|o| *o == d);
    let mut all = Deed::GROUPS.iter().enumerate();
    let (group, i) = all.find_map(|(g, (_, all))| Some((g, find(all)?))).unwrap_or_default();
    let top = deeds(n, group) + HEADING + LINE * i as f32;
    Area { left, top, right, bottom: top + LINE - 6.0 }
}

/// How many of an app's fit below it.
pub fn lately(connects: bool, room: Room) -> usize {
    let n = Counts { opened: Opened::Card { connects, lately: 0 }, room, ..Counts::default() };
    ((room.high - first_entry(&n) - 10.0) / ENTRY).max(0.0) as usize
}

/// How far a list can be scrolled.
pub fn longest(section: Section, n: &Counts) -> f32 {
    let n = Counts { scroll: 0.0, ..*n };
    let end = match section {
        Section::Apps if n.cards > 0 => card(&n, n.cards - 1).bottom,
        Section::History if n.entries > 0 => entry(&n, n.entries - 1).bottom,
        Section::Privacy => WORDS + n.words,
        Section::Keys => deed(&n, Deed::ALL[Deed::COUNT - 1]).bottom,
        _ => 0.0,
    };
    if n.opened == Opened::List { (end + END - n.room.high).max(0.0) } else { 0.0 }
}

/// What can be seen of something on a list that starts at `top`.
fn in_sight(a: Area, top: f32, n: &Counts) -> Option<Area> {
    let a = Area { top: a.top.max(top), bottom: a.bottom.min(n.room.high), ..a };
    (a.bottom - a.top > 6.0).then_some(a)
}

pub fn parts(section: Section, n: Counts) -> Vec<(Part, Area)> {
    let Counts { screens, timers, room, .. } = n;
    let (start, end) = room.page(section);
    let area = |left, top, right, bottom| Area { left, top, right, bottom };
    let mut list: Vec<_> = Section::SIDE
        .concat()
        .into_iter()
        .map(|s| (Part::Section(s), area(14.0, s.top(), room.aside(), s.top() + 32.0)))
        .collect();
    list.push((Part::Fold, area(14.0, 16.0, 50.0, 48.0)));
    // next to each other on one line
    let cells = |n: usize, top: f32, high: f32, gap: f32, left: f32| {
        let wide = (end - left - gap * (n as f32 - 1.0)) / n as f32;
        (0..n).map(move |i| {
            let x = left + (wide + gap) * i as f32;
            // counted the same way as the next one's left, so they never overlap
            let next = left + (wide + gap) * (i + 1) as f32;
            area(x, top, next - gap, top + high)
        })
    };
    let pick = |p: Pick, top: f32, left: f32| {
        let n = p.names().len();
        (0..n).map(move |i| Part::Pick(p, i)).zip(cells(n, top, 36.0, 0.0, left))
    };
    // next to the heading
    let tabs = section.tabs();
    let wide = ((end - start - 110.0) / tabs.len().max(1) as f32).min(96.0);
    list.extend(tabs.iter().enumerate().map(|(i, s)| {
        let x = |i: usize| end - wide * (tabs.len() - i) as f32;
        (Part::Tab(*s), area(x(i), 18.0, x(i + 1), 50.0))
    }));
    let row = |top: f32| area(start, top, end, top + 46.0);
    // a button at the right end of one
    let go = |top: f32| area(end - 112.0, top, end - 10.0, top + 32.0);
    // two next to each other, line by line
    let half = |i: usize, top: f32| {
        let wide = (end - start + 8.0) / 2.0;
        let (left, top) = (start + wide * (i % 2) as f32, top + 48.0 * (i / 2) as f32);
        area(left, top, left + wide - 8.0, top + 40.0)
    };
    match section {
        Section::Look => {
            let looks = [Look::Edge, Look::Floating].map(Part::Look);
            list.extend(looks.into_iter().zip(cells(2, 66.0, 104.0, 12.0, start)));
            list.extend(pick(Pick::Tabs, 326.0, start + 104.0));
            list.push((Part::Toggle(Toggle::Clock), row(382.0)));
            for i in 0..Pick::Accent.names().len() {
                let left = start + 96.0 + 34.0 * i as f32;
                list.push((Part::Pick(Pick::Accent, i), area(left, 446.0, left + 34.0, 480.0)));
            }
            if screens > 1 {
                let count = screens.min(4);
                let cells = cells(count + 1, 494.0, 36.0, 0.0, start + 100.0);
                let all = (0..count).map(Part::Screen).chain([Part::Follow]);
                list.extend(all.zip(cells));
            }
        }
        Section::Songs => {
            for (i, t) in [Toggle::Song, Toggle::Peek].into_iter().enumerate() {
                list.push((Part::Toggle(t), row(66.0 + 54.0 * i as f32)));
            }
            let all = [Paused::Leaves, Paused::Lingers, Paused::Stays].map(Part::Paused);
            list.extend(all.into_iter().zip(cells(3, 218.0, 36.0, 0.0, start)));
            let all = [false, true].map(Part::Own);
            list.extend(all.into_iter().zip(cells(2, 306.0, 36.0, 0.0, start)));
        }
        Section::Small => {
            let all = [Pick::First, Pick::Middlemost, Pick::Last, Pick::Names];
            for (i, p) in all.into_iter().enumerate() {
                let top = 190.0 + 46.0 * i as f32 + if p == Pick::Names { 14.0 } else { 0.0 };
                list.extend(pick(p, top, start + 104.0));
            }
        }
        Section::Lyrics => {
            list.extend(pick(Pick::Sung, 190.0, start));
            list.push((Part::Toggle(Toggle::Along), half(0, 240.0)));
            list.push((Part::Toggle(Toggle::Within), half(1, 240.0)));
            list.extend(pick(Pick::Lines, 326.0, start));
            list.push((Part::Site(0), go(393.0)));
            list.push((Part::Site(1), go(447.0)));
        }
        Section::Titles => {
            let all = [When::Never, When::Once, When::Every].map(Part::Titles);
            list.extend(all.into_iter().zip(cells(3, 190.0, 36.0, 0.0, start)));
        }
        Section::Colours => {
            let all = [Colours::Flow, Colours::Still, Colours::Off].map(Part::Colours);
            list.extend(all.into_iter().zip(cells(3, 190.0, 36.0, 0.0, start)));
            list.extend(pick(Pick::From, 378.0, start));
        }
        Section::Bars => {
            let all = [Amount::Few, Amount::Normal, Amount::Many].map(Part::Amount);
            list.extend(all.into_iter().zip(cells(3, 190.0, 36.0, 0.0, start)));
            let all = [false, true].map(Part::Below);
            list.extend(all.into_iter().zip(cells(2, 236.0, 36.0, 0.0, start)));
            for (i, p) in [Pick::Drawn, Pick::Paint, Pick::Hears].into_iter().enumerate() {
                list.extend(pick(p, 326.0 + 46.0 * i as f32, start + 104.0));
            }
        }
        Section::Player => {
            let all = Extra::ALL.map(|e| Part::Toggle(Toggle::Extra(e)));
            list.extend(all.into_iter().enumerate().map(|(i, p)| (p, half(i, 232.0))));
            let all = [Pick::Corner, Pick::Foot, Pick::Cover, Pick::Hand];
            for (i, p) in all.into_iter().enumerate() {
                list.extend(pick(p, 384.0 + 42.0 * i as f32, start + 104.0));
            }
        }
        Section::Activity => {
            for (i, t) in
                [Toggle::Chats, Toggle::Said, Toggle::Second, Toggle::Swipe].into_iter().enumerate()
            {
                list.push((Part::Toggle(t), row(66.0 + 54.0 * i as f32)));
            }
            let all = [Turns::Open, Turns::Note, Turns::Quiet].map(Part::Turns);
            list.extend(all.into_iter().zip(cells(3, 314.0, 36.0, 0.0, start)));
            list.extend(pick(Pick::Pair, 460.0, start));
        }
        Section::Privacy => {
            list.push((Part::Log, go(73.0)));
            list.push((Part::Files, go(127.0)));
        }
        Section::Apps | Section::History if n.opened != Opened::List => {
            list.push((Part::Back, area(start, 18.0, start + 34.0, 50.0)));
            if let Opened::Card { connects, lately } = n.opened {
                list.push((Part::Flip, row(142.0)));
                if connects {
                    list.push((Part::Connect, go(203.0)));
                }
                list.extend((0..lately).map(|i| (Part::Entry(i), entry(&n, i))));
            }
        }
        Section::Apps => {
            let who = [Who::All, Who::NoBrowsers, Who::Picked].map(Part::Who);
            let middle = (end - 360.0).max(start + 190.0);
            list.push((Part::Search, area(start, 66.0, middle - 12.0, 102.0)));
            list.extend(who.into_iter().zip(cells(3, 66.0, 36.0, 0.0, middle)));
            for (i, kind) in KINDS.into_iter().enumerate() {
                let left = start + 88.0 * i as f32;
                list.push((Part::Kind(kind), area(left, 112.0, left + 88.0, 144.0)));
            }
            for i in 0..n.cards {
                let a = card(&n, i);
                let b = add(a);
                let a = Area { right: b.left - 6.0, ..a };
                let seen = |p, a| in_sight(a, CARDS, &n).map(|a| (p, a));
                list.extend(seen(Part::Card(i), a));
                list.extend(seen(Part::Add(i), b));
            }
        }
        Section::History => {
            for (i, w) in Which::ALL.into_iter().enumerate() {
                let left = start + 108.0 * i as f32;
                list.push((Part::Which(w), area(left, 66.0, left + 108.0, 102.0)));
            }
            list.push((Part::Clear, area(end - 82.0, 68.0, end, 100.0)));
            for i in 0..n.entries {
                list.extend(in_sight(entry(&n, i), ENTRIES, &n).map(|a| (Part::Entry(i), a)));
            }
        }
        Section::Shelf => {
            list.push((Part::Toggle(Toggle::Screenshots), row(66.0)));
            list.push((Part::Toggle(Toggle::Copied), row(120.0)));
            let rounds = cells(2, 366.0, 88.0, 10.0, start).enumerate();
            let rounds = rounds.map(|(i, a)| (ROUNDS + i, a));
            for (i, a) in
                cells(timers.clamp(1, 5), 222.0, 88.0, 10.0, start).enumerate().chain(rounds)
            {
                if i < timers || i >= ROUNDS {
                    let (middle, top) = ((a.left + a.right) / 2.0, a.bottom - 36.0);
                    list.push((Part::Less(i), area(middle - 31.0, top, middle - 3.0, top + 28.0)));
                    list.push((Part::More(i), area(middle + 3.0, top, middle + 31.0, top + 28.0)));
                }
            }
        }
        Section::General => {
            let all =
                [Toggle::Start, Toggle::Caps, Toggle::Mixer, Toggle::Commands, Toggle::History];
            for (i, t) in all.into_iter().enumerate() {
                list.push((Part::Toggle(t), row(66.0 + 54.0 * i as f32)));
            }
            list.push((Part::Guide, go(343.0)));
            list.push((Part::File, go(397.0)));
            list.push((Part::Reset, go(451.0)));
        }
        Section::Keys => {
            for d in Deed::ALL {
                let a = deed(&n, *d);
                let cell = |left: f32, right: f32| {
                    let a = area(end - left, a.top + 7.0, end - right, a.bottom - 7.0);
                    in_sight(a, KEYS, &n)
                };
                list.extend(cell(252.0, 48.0).map(|a| (Part::Keys(*d), a)));
                if n.keyed[*d as usize] {
                    list.extend(cell(42.0, 10.0).map(|a| (Part::NoKeys(*d), a)));
                }
            }
        }
        Section::Mouse => {
            list.extend(pick(Pick::Wheel, 340.0, start));
            list.extend(pick(Pick::Middle, 420.0, start));
        }
        Section::Hiding => {
            let all = [false, true].map(Part::Hides);
            list.extend(all.into_iter().zip(cells(2, 66.0, 36.0, 0.0, start)));
            list.push((Part::Toggle(Toggle::Comes), row(160.0)));
            list.push((Part::Toggle(Toggle::Throws), row(214.0)));
        }
        Section::Updates => {
            list.push((Part::Check, go(73.0)));
            list.push((Part::News, go(127.0)));
            if n.store {
                list.push((Part::Licences, go(181.0)));
                list.push((Part::Report, go(235.0)));
            } else {
                let all = [Updates::Alone, Updates::Tell, Updates::Off].map(Part::Updates);
                list.extend(all.into_iter().zip(cells(3, 226.0, 36.0, 0.0, start)));
                list.push((Part::Licences, go(317.0)));
                list.push((Part::Report, go(371.0)));
            }
        }
    }
    list
}

pub fn dials(section: Section, room: Room) -> Vec<(Dial, Track)> {
    let (start, end) = room.page(section);
    let at = |top: f32, all: &[Dial]| {
        let track =
            |i: usize| Track { left: start + 104.0, right: end - 8.0, y: top + 32.0 * i as f32 };
        all.iter().enumerate().map(|(i, d)| (*d, track(i))).collect()
    };
    match section {
        Section::Look => at(208.0, &[Dial::Bounce, Dial::Pace, Dial::Size, Dial::Place]),
        Section::Colours => at(256.0, &[Dial::Strength, Dial::Speed, Dial::Waves]),
        Section::Small => at(406.0, &[Dial::Wide]),
        Section::Lyrics => at(510.0, &[Dial::Early]),
        Section::Bars => at(298.0, &[Dial::Lively]),
        Section::Titles => at(256.0, &[Dial::Glide, Dial::Every]),
        Section::Hiding => at(132.0, &[Dial::After]),
        Section::Activity => at(404.0, &[Dial::Stays]),
        Section::General => at(520.0, &[Dial::Notes]),
        _ => Vec::new(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Part(Part),
    Dial(Dial, f32),
}

pub fn touch(section: Section, n: Counts, x: f32, y: f32) -> Option<Touch> {
    let on = |t: &Track| (t.left - 8.0..=t.right + 8.0).contains(&x) && (y - t.y).abs() <= 13.0;
    if let Some((d, t)) = dials(section, n.room).into_iter().find(|(_, t)| on(t)) {
        return Some(Touch::Dial(d, t.along(x)));
    }
    let list = parts(section, n);
    list.into_iter().find(|(_, a)| a.holds(x, y, 0.0)).map(|(p, _)| Touch::Part(p))
}

/// Everything the Tab key goes to, first what's on the page and then its name.
/// Lists are there from end to end, as if nothing was scrolled.
pub fn stops(section: Section, n: Counts) -> Vec<(Touch, Area)> {
    let mut n = Counts { scroll: 0.0, ..n };
    if section.is_list() && n.opened == Opened::List {
        n.room.high = 1e6;
    }
    let bar = |t: Track| Area {
        left: t.left - 7.0,
        top: t.y - 11.0,
        right: t.right + 7.0,
        bottom: t.y + 11.0,
    };
    let dials = dials(section, n.room).into_iter().map(|(d, t)| (Touch::Dial(d, 0.0), bar(t)));
    let (mut names, mut list): (Vec<_>, Vec<_>) = parts(section, n)
        .into_iter()
        .map(|(p, a)| (Touch::Part(p), a))
        .chain(dials)
        .partition(|(t, _)| matches!(t, Touch::Part(Part::Section(_) | Part::Fold)));
    list.sort_by_key(|(_, a)| ((a.middle().1 / 12.0) as i32, a.left as i32));
    names.sort_by_key(|(_, a)| a.top as i32);
    list.extend(names);
    list
}

/// The minutes that part counts.
pub fn minutes(s: &mut Settings, i: usize) -> Option<&mut u32> {
    match i.checked_sub(ROUNDS) {
        Some(i) => s.focus.get_mut(i),
        None => s.timers.get_mut(i),
    }
}

/// The same for a round of work or a break, which don't take all day.
pub fn stepped_round(minutes: u32, up: bool) -> u32 {
    stepped(minutes, up).clamp(ROUND.0, ROUND.1)
}

/// One step up or down for a timer, in steps that fit its size.
pub fn stepped(minutes: u32, up: bool) -> u32 {
    let by = |m: u32| match m {
        0..5 => 1,
        5..30 => 5,
        30..120 => 15,
        _ => 60,
    };
    if up {
        ((minutes / by(minutes) + 1) * by(minutes)).min(1440)
    } else {
        // the step below counts on the way down
        let by = by(minutes.saturating_sub(1));
        (minutes.saturating_sub(1) / by * by).max(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn menus() -> Vec<Menu> {
        let mut list = vec![Menu::file(false), Menu::file(true)];
        for on in [false, true] {
            list.push(Menu::main(&[1, 5, 10, 25, 1440, 7], on, on, on, on));
            list.push(Menu::main(&[], on, !on, on, !on));
        }
        list
    }

    #[test]
    fn everything_in_a_menu_can_be_hit() {
        for m in menus() {
            for (i, (row, a)) in m.rows.iter().enumerate() {
                assert!(a.left >= 0.0 && a.right <= MENU && a.bottom <= m.height, "{row:?}");
                let (x, y) = a.middle();
                assert_eq!(m.hit(x, y), m.act(i).map(|_| i), "{row:?}");
            }
            assert_eq!((m.hit(-3.0, 20.0), m.hit(50.0, m.height + 1.0)), (None, None));
        }
    }

    #[test]
    fn the_arrow_keys_go_round() {
        for m in menus() {
            let count = (0..m.rows.len()).filter(|i| m.act(*i).is_some()).count();
            let first = m.after(None, false);
            let (mut down, mut up) = (first, first);
            for _ in 0..count {
                (down, up) = (m.after(down, false), m.after(up, true));
                assert!(m.act(down.unwrap()).is_some() && m.act(up.unwrap()).is_some());
            }
            assert_eq!((down, up), (first, first));
            assert_eq!(m.act(m.after(first, true).unwrap()), m.act(m.after(None, true).unwrap()));
        }
        assert_eq!(Menu::default().after(None, false), None);
    }

    #[test]
    fn the_settings_fit_and_can_be_hit() {
        for section in Section::ALL {
            for (screens, timers, mine, cards) in
                [(1, 0, 0, 0), (2, 4, 3, 3), (4, 5, 5, 48), (9, 12, 0, 40)]
            {
                for opened in [
                    Opened::List,
                    Opened::Entry,
                    Opened::Card { connects: true, lately: lately(true, Room::default()) },
                ] {
                    for (wide, high, side) in [
                        (960., 640., 1.),
                        (LEAST.0, LEAST.1, 1.),
                        (2000., 900., 0.3),
                        (760., 640., 0.),
                    ] {
                        let room = Room { wide, high, side };
                        let lately = lately(true, room);
                        let opened = if let Opened::Card { connects, .. } = opened {
                            Opened::Card { connects, lately }
                        } else {
                            opened
                        };
                        let n = Counts {
                            screens,
                            timers,
                            mine,
                            cards,
                            entries: cards,
                            opened,
                            words: 900.0,
                            store: screens == 1,
                            keyed: [screens < 4; Deed::COUNT],
                            scroll: 0.0,
                            room,
                        };
                        let n = Counts { scroll: longest(section, &n) * side, ..n };
                        let list = parts(section, n);
                        for (p, a) in &list {
                            assert!(
                                a.left >= 0. && a.right <= wide && a.bottom <= high,
                                "{p:?} {n:?}"
                            );
                            let (x, y) = a.middle();
                            assert_eq!(touch(section, n, x, y), Some(Touch::Part(*p)));
                            for (q, b) in &list {
                                let apart = a.right <= b.left
                                    || b.right <= a.left
                                    || a.bottom <= b.top
                                    || b.bottom <= a.top;
                                assert!(p == q || apart, "{p:?} on {q:?}");
                            }
                        }
                        for (d, t) in dials(section, room) {
                            let hit = touch(section, n, (t.left + t.right) / 2.0, t.y);
                            assert_eq!(hit, Some(Touch::Dial(d, 0.5)));
                            assert!(
                                list.iter().all(|(_, a)| !a.holds(t.left + 9.0, t.y, 12.0)),
                                "{d:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_list_scrolls_to_its_end() {
        let n = Counts { mine: 3, cards: 48, entries: 100, ..Counts::default() };
        for (section, last) in [
            (Section::Apps, Part::Card(47)),
            (Section::History, Part::Entry(99)),
            (Section::Keys, Part::Keys(Deed::Darker)),
        ] {
            let shows = |scroll| {
                parts(section, Counts { scroll, ..n }).into_iter().find(|(p, _)| *p == last)
            };
            assert_eq!(shows(0.0), None);
            let (_, a) = shows(longest(section, &n)).unwrap();
            assert!(a.bottom < n.room.high && a.bottom > n.room.high - 40.0);
        }
        // more room, more next to each other
        let broad = Counts { room: Room { wide: 1400.0, ..Room::default() }, ..n };
        assert!(card(&n, 1).top == card(&n, 0).top && card(&n, 2).top > card(&n, 0).top);
        assert!(
            card(&broad, 2).top == card(&broad, 0).top && card(&broad, 3).top > card(&broad, 0).top
        );
        assert_eq!(longest(Section::Look, &n), 0.0);
        assert_eq!(longest(Section::Apps, &Counts { cards: 2, mine: 2, ..n }), 0.0);
    }

    #[test]
    fn the_tab_key_gets_everywhere() {
        for section in Section::ALL {
            let n = Counts {
                screens: 2,
                timers: 4,
                mine: 3,
                cards: 48,
                entries: 9,
                ..Counts::default()
            };
            let all = stops(section, n);
            for (p, _) in parts(section, n) {
                assert_eq!(all.iter().filter(|(t, _)| *t == Touch::Part(p)).count(), 1, "{p:?}");
            }
            assert!(!matches!(all[0].0, Touch::Part(Part::Section(_))), "{section:?}");
            for i in 1..n.cards * (section == Section::Apps) as usize {
                let at = |p| all.iter().position(|(t, _)| *t == Touch::Part(p)).unwrap();
                assert!(at(Part::Card(i)) > at(Part::Card(i - 1)));
                assert_eq!(at(Part::Add(i)), at(Part::Card(i)) + 1);
            }
        }
    }

    #[test]
    fn dials_come_back_the_same() {
        let mut s = Settings::default();
        let all = [Dial::Bounce, Dial::Pace, Dial::Strength, Dial::Speed, Dial::Waves];
        for d in all.into_iter().chain([
            Dial::Lively,
            Dial::Every,
            Dial::Glide,
            Dial::Stays,
            Dial::Place,
            Dial::Wide,
        ]) {
            for part in [0.0, 0.3, 1.0] {
                d.set(&mut s, part);
                assert!((d.of(&s) - part).abs() < 1e-4, "{d:?}");
                // what's written can be read back
                assert!((d.of(&Settings::parse(&s.write())) - part).abs() < 0.02, "{d:?}");
            }
        }
    }

    #[test]
    fn every_switch_flips_and_is_kept() {
        assert_eq!(Toggle::all().count(), Toggle::COUNT);
        for (i, t) in Toggle::all().enumerate() {
            assert_eq!(t.slot(), i);
            let mut s = Settings::default();
            let before = t.of(&s);
            t.flip(&mut s);
            assert!(t == Toggle::Start || t.of(&s) != before, "{t:?}");
            assert_eq!(Settings::parse(&s.write()), s);
            // and it's on a page
            let on = |p| parts(p, Counts::default()).iter().any(|(p, _)| *p == Part::Toggle(t));
            assert_eq!(Section::ALL.into_iter().filter(|p| on(*p)).count(), 1, "{t:?}");
        }
    }

    #[test]
    fn everything_to_pick_is_on_a_page_and_kept() {
        for p in Pick::ALL {
            let on = |s| {
                let list = parts(s, Counts::default());
                list.iter().filter(|(o, _)| matches!(o, Part::Pick(q, _) if *q == p)).count()
            };
            let all: Vec<_> = Section::ALL.map(on).into_iter().filter(|n| *n > 0).collect();
            assert_eq!(all, [p.names().len()], "{p:?}");
            for i in 0..p.names().len() {
                let mut s = Settings::default();
                p.set(&mut s, i);
                assert_eq!((p.of(&s), p.of(&Settings::parse(&s.write()))), (i, i), "{p:?}");
            }
        }
    }

    #[test]
    fn nothing_is_in_two_places() {
        let mut s = Settings::default();
        Pick::First.set(&mut s, Thing::Bars as usize);
        assert_eq!(s.small, [Thing::Bars, Thing::Title, Thing::Cover]);
        Toggle::Along.flip(&mut s);
        assert_eq!((s.small[1], s.wide), (Thing::Words, 340.0));
        Pick::Last.set(&mut s, Thing::Title as usize);
        Toggle::Along.flip(&mut s);
        assert_eq!(s.small, [Thing::Bars, Thing::Nothing, Thing::Title]);
        // the bars and the words trade places
        Pick::Corner.set(&mut s, Spot::Words as usize);
        assert_eq!((s.corner, s.foot), (Spot::Words, Spot::Nothing));
        Pick::Foot.set(&mut s, Spot::Bars as usize);
        Pick::Foot.set(&mut s, Spot::Words as usize);
        assert_eq!((s.corner, s.foot), (Spot::Bars, Spot::Words));
        // whoever puts them somewhere wants to see them
        s.extras.flip(Extra::Bars);
        Pick::Foot.set(&mut s, Spot::Bars as usize);
        assert!(s.extras.has(Extra::Bars) && s.corner == Spot::Words);
    }

    #[test]
    fn every_page_has_a_place_in_the_sidebar() {
        let side = Section::SIDE.concat();
        for s in Section::ALL {
            assert!(side.contains(&s.home()));
            assert!(s.tabs().is_empty() || s.tabs().contains(&s) && s.tabs()[0] == s.home());
        }
        let tops: Vec<_> = side.iter().map(|s| s.top()).collect();
        assert!(tops.windows(2).all(|w| w[1] - w[0] >= 34.0));
    }

    #[test]
    fn timers_step_sensibly() {
        for (from, up, down) in [
            (1, 2, 1),
            (4, 5, 3),
            (5, 10, 4),
            (7, 10, 5),
            (25, 30, 20),
            (30, 45, 25),
            (120, 180, 105),
            (1440, 1440, 1380),
        ] {
            assert_eq!((stepped(from, true), stepped(from, false)), (up, down), "{from}");
        }
    }
}
