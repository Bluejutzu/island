//! Where everything that can be clicked sits, and what a click lands on.
//! Measured from the top left corner of the island. Drawing uses the same list,
//! so what you see is what you hit.

use std::cell::Cell;

use crate::chats::offer::Offer;
use crate::chats::turn::TurnFace;
use crate::day::timers;
use crate::music::stats::Kind;
use crate::setup::settings::{
    self, Card, Extra, Extras, Gauges, Hand, Settings, Spot, TILES, Thing, Tile, Times, WIDE,
};
use crate::shape::brain::{Asking, View};
use crate::shape::large;

/// Every open page is this wide, so the tabs stay where they are.
pub const WIDTH: f32 = 440.0;
/// The strip with the tabs below each page.
pub const TABS: f32 = 38.0;
/// The same strip while nobody needs it, with only a dot for each.
pub const HINT: f32 = 16.0;
/// And with nothing at all, just enough to get to with the pointer.
pub const BARE: f32 = 8.0;
/// What the row with the progress bar takes up, when there is one.
const ROW: f32 = 34.0;
/// What's below the player's buttons, and how far apart the lines of a song are.
const WORDS: f32 = 50.0;
pub const VERSE: f32 = 21.0;
/// Files next to each other on the shelf.
pub const SHOWN: usize = 5;
/// The most timers to choose from that fit in a row.
pub const PRESETS: usize = 5;
/// The most apps with a volume of their own on the controls page, and how high
/// each of them is.
pub const APPS: usize = 4;
const APP: f32 = 30.0;
/// What there is to play sound on, below the volume.
const OUTPUTS: f32 = 40.0;
/// The most things going on in sight, and how high each of them is.
pub const GOING: usize = 4;
pub const ROW_HIGH: f32 = 48.0;
/// How high the line of another timer is.
pub const OTHER: f32 = 36.0;
/// The line below them that brings back a chat.
const CLOSED: f32 = 36.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    /// A bit of everything.
    Home,
    #[default]
    Music,
    /// Everything that's going on.
    Going,
    Shelf,
    Clock,
    Controls,
    /// How busy the PC is.
    Busy,
    /// Only for those who want them.
    Weather,
    Calendar,
    /// GitHub.
    Hub,
    /// What scripts show, while they do.
    Yours,
}

/// So many of them are in sight at once.
const SIGHT: usize = 7;

thread_local! {
    /// A bit for each that's in the row at the bottom.
    static THERE: Cell<u16> = const { Cell::new(0b111_1111) };
}

impl Tab {
    pub const ALL: [Self; 11] = [
        Self::Home,
        Self::Music,
        Self::Going,
        Self::Shelf,
        Self::Clock,
        Self::Controls,
        Self::Busy,
        Self::Weather,
        Self::Calendar,
        Self::Hub,
        Self::Yours,
    ];
    /// Those that can be left out of the row. The last ones go with what they're about.
    pub const EXTRA: [Self; 6] =
        [Self::Music, Self::Going, Self::Shelf, Self::Clock, Self::Controls, Self::Busy];

    /// Everyone has it to begin with.
    pub fn is_usual(self) -> bool {
        !matches!(self, Self::Weather | Self::Calendar | Self::Hub | Self::Yours)
    }

    /// What it's called in the settings file.
    pub fn word(self) -> &'static str {
        match self {
            Self::Home => "overview",
            Self::Music => "music",
            Self::Going => "going",
            Self::Shelf => "shelf",
            Self::Clock => "clock",
            Self::Controls => "controls",
            Self::Busy => "pc",
            Self::Weather => "weather",
            Self::Calendar => "calendar",
            Self::Hub => "github",
            Self::Yours => "yours",
        }
    }

    /// Which are in the row, in everything this thread lays out.
    pub fn with(there: impl Fn(Self) -> bool) {
        let some = Self::ALL.into_iter().filter(|t| there(*t));
        THERE.set(some.fold(0, |all, t| all | 1 << t as u16));
    }

    /// Those there are, from left to right.
    pub fn all() -> impl Iterator<Item = Self> {
        let row = THERE.get();
        Self::ALL.into_iter().filter(move |t| row & 1 << *t as u16 != 0)
    }

    pub fn count() -> usize {
        THERE.get().count_ones() as usize
    }

    /// Which of them it is.
    pub fn at(self) -> usize {
        Self::all().position(|t| t == self).unwrap_or(0)
    }

    /// How far apart they are. With more than fit, there's an arrow at each end.
    pub fn apart() -> f32 {
        if Self::count() > SIGHT { 50.0 } else { 56.0 }
    }

    /// Which is the first in sight while this one is open, or in between as it glides.
    pub fn first(open: f32) -> f32 {
        let hidden = Self::count().saturating_sub(SIGHT) as f32;
        (open - (SIGHT / 2) as f32).clamp(0.0, hidden)
    }

    /// How many are too far along to be in sight.
    pub fn after(open: f32) -> f32 {
        Self::count().saturating_sub(SIGHT) as f32 - Self::first(open)
    }

    /// How far its middle is from that of all in sight, when they're `apart`.
    pub fn along(i: f32, apart: f32, open: f32) -> f32 {
        let sight = Self::count().min(SIGHT) as f32;
        (i - Self::first(open) - (sight - 1.0) / 2.0) * apart
    }

    /// How much of it is in sight.
    pub fn seen(i: f32, open: f32) -> f32 {
        let at = i - Self::first(open);
        (1.0 + at.min(SIGHT as f32 - 1.0 - at)).clamp(0.0, 1.0)
    }

    /// The one next to it, if there is one.
    pub fn beside(self, by: isize) -> Option<Self> {
        Self::all().nth(self.at().checked_add_signed(by)?)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Previous,
    Toggle,
    Next,
    Shuffle,
    Repeat,
    /// The heart, and the playlists the song can go to.
    Like,
    Playlists,
    /// The song's page on Genius.
    Genius,
    /// What's known about the song.
    Stats,
    /// From there back to the page before, or right to the player.
    Before,
    Leave,
    /// Whoever it's by, a line that leads on, and where something is from.
    By,
    Entry(usize),
    Source(usize),
    /// From the player to the big one, and back.
    Larger,
    Smaller,
    /// A line of the lyrics there, which starts the song from it.
    Line(usize),
    /// The song after this one.
    Then,
    /// The cover, which brings up the app that plays.
    Cover,
    /// The speaker.
    Mute,
    /// Something to do with a pull request or a run of Actions.
    Act(usize),
    /// The time at the end of the progress.
    Times,
    AddMinute,
    /// Pauses the stopwatch.
    Hold,
    StopTimer,
    /// Goes to where one can be added.
    Another,
    /// One of the others that run, and what ends it.
    Other(usize),
    EndOther(usize),
    /// One of the timers to choose from.
    Preset(usize),
    /// Where a timer can be typed.
    Field,
    Stopwatch,
    /// Rounds of work and breaks.
    Focus,
    /// A file on the shelf, counted from the first one in sight.
    Tile(usize),
    Remove(usize),
    /// Drags the whole shelf.
    All,
    Clear,
    Microphone,
    Awake,
    /// The Task Manager.
    Tasks,
    /// What came of something typed.
    Found(usize),
    /// Picks a colour from the screen.
    Colour,
    /// Mutes one app.
    App(usize),
    /// Sound comes out of this one from now on.
    Output(usize),
    Tab(Tab),
    /// A card of the overview.
    Card(usize),
    /// The guide's footer: back or skip, and on or done.
    Back,
    Go,
    /// One of the guide's choices next to each other.
    Pick(usize),
    /// One of its switches.
    Switch(usize),
    /// One of the answers to a question.
    Answer(usize),
    /// The heading of another list on the same page, one of its lines, counted from
    /// the first in sight, what that has at its end, and where to write one.
    Pane(Pane),
    Row(usize),
    RowEnd(usize),
    /// Keeps a line for good.
    Pin(usize),
    Write,
    /// Starts a voice note, or ends it.
    Record,
    /// How fast the one that's played goes.
    Faster,
    /// The folder with all downloads.
    Folder,
    /// Goes to the meeting that's about to start, or ends a voice note.
    Join,
    /// One of the things going on, counted from the first in sight, and the
    /// small button at its end.
    Going(usize),
    End(usize),
    /// Brings back the chat that was closed last.
    Reopen,
    /// One of the apps the guide connects.
    Link(usize),
    /// From one chat back to everything going on, to its window, or take it off.
    List,
    Window,
    Forget,
    /// One of the answers to what it asks, or goes there for that.
    Reply(usize),
    /// Its pull request.
    Request,
    /// The weather of the place before or after this one, whoever knows it, and
    /// what to do about not knowing where that is.
    Turn(bool),
    Forecasts,
    Allow,
    Town,
    /// Looks back at the week, or at the month.
    Span(bool),
    /// On the page about GitHub: only one of the repositories, that one there with
    /// its latest version and branches, and where they're chosen.
    Repo(usize),
    Site,
    Version,
    Branch(usize),
    Repos,
    /// Whoever made a commit in a list.
    Face(usize),
    /// What Actions did in there.
    Actions,
    /// Whoever made a change, how it was checked, and the description next to it.
    Person,
    Checks,
    Fold,
    /// In the calendar: how much of it, a day of what's in sight, something on it, and
    /// one of the calendars.
    Sight(Sight),
    Today,
    Day(usize),
    Event(usize),
    Calendar(usize),
    /// Opens where that is somewhere else, as the map does. The other one takes it out.
    Place,
    Chart,
    Delete,
    /// The file on the shelf that's looked at more closely.
    Peeked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slider {
    Progress,
    Volume,
    /// Of the app that plays, and of one on the controls page.
    Own,
    App(usize),
    Light,
    /// Of the song's colours, in the guide.
    Strength,
    Speed,
    Waves,
    /// Of a voice note, by its line.
    Voice(usize),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Button(Button),
    /// How far along a bar, from 0 to 1.
    Bar(Slider, f32),
}

/// The first-run guide, step by step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Welcome,
    Look,
    Colours,
    Shows,
    Apps,
    Done,
}

/// How many apps the guide offers to connect.
pub const LINKS: usize = 4;

impl Step {
    pub const ALL: [Self; 6] =
        [Self::Welcome, Self::Look, Self::Colours, Self::Shows, Self::Apps, Self::Done];

    pub fn next(self) -> Option<Self> {
        Self::ALL.get(self as usize + 1).copied()
    }

    pub fn back(self) -> Option<Self> {
        Self::ALL.get((self as usize).checked_sub(1)?).copied()
    }

    pub fn height(self) -> f32 {
        match self {
            Self::Welcome => 190.0,
            Self::Look => 224.0,
            Self::Colours => 264.0,
            Self::Shows => 230.0,
            Self::Apps => 306.0,
            Self::Done => 232.0,
        }
    }

    fn buttons(self) -> Vec<(Button, Area)> {
        let foot = self.height() - 46.0;
        let mut list = vec![
            (Button::Back, Area::new(16.0, foot, 86.0, foot + 32.0)),
            (Button::Go, Area::new(324.0, foot, 424.0, foot + 32.0)),
        ];
        let half = |i: usize| if i.is_multiple_of(2) { (20.0, 215.0) } else { (225.0, 420.0) };
        match self {
            Self::Look => list.extend((0..2).map(|i| {
                let (left, right) = half(i);
                (Button::Pick(i), Area::new(left, 78.0, right, 164.0))
            })),
            Self::Colours => list.extend((0..3).map(|i| {
                let left = 20.0 + 400.0 / 3.0 * i as f32;
                (Button::Pick(i), Area::new(left, 78.0, left + 400.0 / 3.0, 112.0))
            })),
            Self::Shows => list.extend((0..4).map(|i| {
                let ((left, right), top) = (half(i), 78.0 + 48.0 * (i / 2) as f32);
                (Button::Switch(i), Area::new(left, top, right, top + 40.0))
            })),
            Self::Apps => list.extend((0..LINKS).map(|i| {
                let ((left, right), top) = (half(i), 120.0 + 66.0 * (i / 2) as f32);
                (Button::Link(i), Area::new(left, top, right, top + 58.0))
            })),
            Self::Welcome | Self::Done => {}
        }
        list
    }
}

/// A place for a button.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Area {
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self { left, top, right, bottom }
    }

    fn around(x: f32, y: f32, r: f32) -> Self {
        Self::new(x - r, y - r, x + r, y + r)
    }

    pub fn middle(self) -> (f32, f32) {
        ((self.left + self.right) / 2.0, (self.top + self.bottom) / 2.0)
    }

    pub fn holds(self, x: f32, y: f32, spare: f32) -> bool {
        (self.left - spare..=self.right + spare).contains(&x)
            && (self.top - spare..=self.bottom + spare).contains(&y)
    }
}

/// A line to drag along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    pub left: f32,
    pub right: f32,
    pub y: f32,
}

impl Track {
    /// Where along it a point is, also when it's past either end.
    pub fn along(self, x: f32) -> f32 {
        ((x - self.left) / (self.right - self.left)).clamp(0.0, 1.0)
    }
}

/// Of the bars on the small island.
pub const BARS_WIDE: f32 = 27.0;

/// What's on the small island from left to right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Small {
    pub things: [Thing; 3],
    pub wide: f32,
    /// How far the place for what's called out in the song is open, where the
    /// bars are.
    pub calls: f32,
    /// How wide that is then.
    pub room: f32,
    /// The bars are there while it's closed.
    pub bars: bool,
    /// Where there's nothing keeps some room too, to be clicked in the settings.
    pub holes: bool,
}

impl Default for Small {
    fn default() -> Self {
        Self {
            things: settings::SMALL,
            wide: WIDE.0,
            calls: 0.0,
            room: 80.0,
            bars: true,
            holes: false,
        }
    }
}

impl Small {
    /// `words` when those of the song are known, `calls` when some of them have
    /// a place of their own: how far that's open, and for how many letters.
    pub fn new(s: &Settings, words: bool, calls: Option<(f32, usize)>) -> Self {
        Self::wider(s, words, calls, 0.0)
    }

    /// The same with more room for words, if they have a place on it.
    pub fn wider(s: &Settings, words: bool, calls: Option<(f32, usize)>, by: f32) -> Self {
        let titled = s.small.contains(&Thing::Title);
        let things = s.small.map(|t| match t {
            Thing::Bars if !s.extras.has(Extra::Bars) => Thing::Nothing,
            // not every song has them, and an empty island says nothing
            Thing::Words if !words && titled => Thing::Nothing,
            Thing::Words if !words => Thing::Title,
            t => t,
        });
        let wide = if things.contains(&Thing::Words) { s.wide + by } else { s.wide };
        let both = things.contains(&Thing::Words) && things.contains(&Thing::Bars);
        let calls = calls.filter(|_| both);
        let bars = calls.is_none() || !s.gives;
        let (calls, letters) = calls.unwrap_or_default();
        // as much as they need, and the words of the song have the rest
        let room = (14.0 + 7.4 * letters as f32).clamp(52.0, (wide * 0.34).max(80.0));
        Self { things, wide, calls, room, bars, holes: false }
    }

    /// How wide it always is. The others share what's left.
    fn fixed(self, t: Thing) -> Option<f32> {
        match t {
            Thing::Cover => Some(28.0),
            Thing::Bars => {
                let shut = if self.bars { BARS_WIDE } else { 0.0 };
                Some(shut + (self.room - shut) * self.calls)
            }
            Thing::Time => Some(40.0),
            Thing::Left => Some(46.0),
            Thing::Title | Thing::Words => None,
            Thing::Nothing => Some(if self.holes { 28.0 } else { 0.0 }),
        }
    }

    /// Where each of them starts and ends.
    pub fn spans(self) -> [(f32, f32); 3] {
        let gone = |t: Thing| t == Thing::Nothing && !self.holes;
        let edge = |t: Option<&Thing>| match t {
            Some(Thing::Cover | Thing::Nothing) => 8.0,
            _ => 14.0,
        };
        let there: Vec<_> = self.things.iter().filter(|t| !gone(**t)).collect();
        let (left, right) = (edge(there.first().copied()), edge(there.last().copied()));
        let gap = |a: Thing, b: Thing| {
            let covers = a == Thing::Cover || b == Thing::Cover;
            // what isn't there needs none
            let bars = a == Thing::Bars || b == Thing::Bars;
            let part = if bars && !self.bars { self.calls } else { 1.0 };
            part * if covers { 10.0 } else { 12.0 }
        };
        let gaps: f32 = there.windows(2).map(|w| gap(*w[0], *w[1])).sum();
        let taken: f32 = there.iter().filter_map(|t| self.fixed(**t)).sum();
        // a line is longer than a name
        let share = |t: Thing| match t {
            Thing::Title => 1.0,
            Thing::Words => 1.8,
            _ => 0.0,
        };
        let shares: f32 = there.iter().map(|t| share(**t)).sum();
        let rest = self.wide - left - right - gaps - taken;
        let mut x = left;
        let mut last = None;
        let mut spans = [(0.0, 0.0); 3];
        for (i, t) in self.things.into_iter().enumerate() {
            let wide = self.fixed(t).unwrap_or(rest * share(t) / shares);
            if gone(t) {
                spans[i] = (x, x);
                continue;
            }
            x += last.map_or(0.0, |l| gap(l, t));
            if shares == 0.0 {
                // each stays on its own side
                x = [left, (self.wide - wide) / 2.0, self.wide - right - wide][i];
            }
            spans[i] = (x, x + wide);
            x += wide;
            last = Some(t);
        }
        spans
    }

    pub fn of(self, t: Thing) -> Option<(f32, f32)> {
        let i = self.things.iter().position(|o| *o == t)?;
        Some(self.spans()[i])
    }

    /// Where the title goes, also while the words of the song take a break.
    pub fn title(self) -> Option<(f32, f32)> {
        self.of(Thing::Title).or(self.of(Thing::Words))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    /// Of the song in seconds, or `None` when the player doesn't say.
    pub length: Option<f32>,
    /// There is a volume to change.
    pub volume: bool,
    pub extras: Extras,
    /// Its words are known.
    pub words: bool,
    /// It can be liked.
    pub heart: bool,
    /// What should be there, if there is any.
    pub corner: Spot,
    pub foot: Spot,
    pub hand: Hand,
    pub times: Times,
}

impl Default for Layout {
    fn default() -> Self {
        let (corner, foot, hand) = (Spot::Bars, Spot::Nothing, Hand::Left);
        Self {
            length: None,
            volume: false,
            extras: Extras::default(),
            words: false,
            heart: false,
            corner,
            foot,
            hand,
            times: Times::Length,
        }
    }
}

impl Layout {
    /// Without what nobody wants to see.
    pub fn new(length: Option<f32>, volume: bool, extras: Extras) -> Self {
        let length = length.filter(|_| extras.has(Extra::Progress));
        let volume = volume && extras.has(Extra::Volume);
        Self { length, volume, extras, ..Self::default() }
    }

    /// `words` when those of the song are known.
    pub fn of(length: Option<f32>, volume: bool, s: &Settings, words: bool) -> Self {
        let (corner, foot, hand) = (s.corner, s.foot, s.hand);
        Self { words, corner, foot, hand, times: s.times, ..Self::new(length, volume, s.extras) }
    }

    /// How much room there is before and after the progress, for the times.
    fn inset(self) -> (f32, f32) {
        // from an hour on they need more
        let usual = if self.length.is_some_and(|l| l >= 3600.0) { 76.0 } else { 60.0 };
        match self.times {
            Times::Nothing => (24.0, 24.0),
            Times::Until => (usual, 104.0),
            Times::Left => (usual, usual + 4.0),
            Times::Length => (usual, usual),
        }
    }

    fn there(self, s: Spot) -> Spot {
        match s {
            Spot::Bars if !self.extras.has(Extra::Bars) => Spot::Nothing,
            Spot::Words if !self.words => Spot::Nothing,
            s => s,
        }
    }

    /// What's next to the title, above the volume.
    pub fn corner(self) -> Spot {
        self.there(self.corner)
    }

    /// What's below the buttons.
    pub fn foot(self) -> Spot {
        self.there(self.foot)
    }

    /// How far everything next to the cover moves when that is on the right.
    pub fn aside(self) -> f32 {
        if self.hand == Hand::Right { -88.0 } else { 0.0 }
    }

    /// Where the cover starts.
    pub fn cover(self) -> f32 {
        if self.hand == Hand::Right { WIDTH - 92.0 } else { 20.0 }
    }

    /// The middle height of the bars and of the volume, which share the right side.
    pub fn right(self) -> (f32, f32) {
        match (self.corner() != Spot::Nothing, self.volume) {
            (true, true) => (42.0, 79.0),
            _ => (56.0, 56.0),
        }
    }

    /// Where the title and artist start and end.
    pub fn names(self) -> (f32, f32) {
        let right = match self.corner() {
            Spot::Words => 226.0,
            Spot::Bars => 296.0,
            Spot::Nothing if self.volume => 296.0,
            Spot::Nothing => WIDTH - 20.0,
        };
        (108.0 + self.aside(), right + self.aside())
    }

    /// The same for what's in the corner.
    pub fn beside(self) -> (f32, f32) {
        let left = if self.corner() == Spot::Words { 240.0 } else { 310.0 };
        (left + self.aside(), WIDTH - 20.0 + self.aside())
    }
}

/// What there is to show of a chat: how many lines, or steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Chat {
    pub asked: usize,
    pub answer: usize,
    pub steps: usize,
    pub files: bool,
    /// Its window is known.
    pub window: bool,
    /// The lines of what it asks at the end, how many buttons are below that, and how
    /// many of them beside each other.
    pub asks: usize,
    pub replies: usize,
    pub across: usize,
    /// On the big island there's its plan, each file, and the steps next to what was said.
    pub large: bool,
    pub plan: usize,
    pub changes: usize,
    pub beside: usize,
    pub pull: bool,
}

/// The most lines of what was asked and answered.
pub const ASKED: usize = 2;
pub const ANSWERED: usize = 5;
/// The same for the answer if it asks something below.
pub const BRIEF: usize = 3;
pub const ASKS: usize = 2;
/// How high a line of the lists on the big one is, and the words above them.
pub const LISTED: f32 = 20.0;
pub const HEAD: f32 = 23.0;
/// How high a line of the smaller text and a step are.
pub const SMALL: f32 = 16.0;
pub const STEP: f32 = 25.0;
/// The four numbers of a chat.
pub const NUMBERS: (f32, f32) = (62.0, 108.0);

impl Chat {
    /// Where the lists on the big one are.
    pub const LISTS: (f32, f32) = (272.0, 580.0);
    const TOP: f32 = 124.0;
    const END: f32 = 382.0;
    const APART: f32 = 11.0;

    /// What fits of it. `lines` are those of what was asked, of the answer, and of what it
    /// asks below that.
    pub fn of(turn: &TurnFace, lines: [usize; 3], window: bool, large: bool, pull: bool) -> Self {
        let ([asked, answer, asks], steps) = (lines, turn.steps.len());
        let (replies, across) = turn.offer.as_ref().map_or((0, 0), Offer::buttons);
        let c = Self { asked, window, asks, replies, across, large, ..Self::default() };
        if !large {
            let most = if replies > 0 { BRIEF } else { ANSWERED };
            return Self { answer: answer.min(most), steps, files: !turn.files.is_empty(), ..c };
        }
        let room = |line: f32| ((Self::END - c.end() - 7.0) / line).max(0.0) as usize;
        let list = |n: usize| if n > 0 { HEAD + LISTED * n as f32 + Self::APART } else { 0.0 };
        let fits = |used: f32| ((Self::END - Self::TOP - used - HEAD) / LISTED).max(0.0) as usize;
        let changed = turn.changes.len();
        // a few files have their place, however long the plan is
        let plan = turn.plan.len().min(fits(list(changed.min(3))));
        let changes = changed.min(fits(list(plan)));
        let answer = answer.min(room(LINE));
        let (steps, beside) = match answer {
            0 => (steps.min(room(STEP)), 0),
            _ => (0, steps.min(fits(list(plan) + list(changes)))),
        };
        Self { answer, steps, plan, changes, beside, pull, ..c }
    }

    /// Where what was said starts and ends.
    pub fn sides(self) -> (f32, f32) {
        if self.large { (20.0 - Hub::OUT, 250.0) } else { (20.0, WIDTH - 20.0) }
    }

    /// One of its numbers.
    pub fn number(self, i: usize) -> Area {
        let a = number(i);
        if !self.large {
            return a;
        }
        let left = Self::LISTS.0 + 104.5 * i as f32;
        Area { left, right: left + 99.0, ..a }
    }

    /// Where the plan, the files and the steps beside that start.
    pub fn lists(self) -> [f32; 3] {
        let below = |top: f32, n: usize| match n {
            0 => top,
            n => top + HEAD + LISTED * n as f32 + Self::APART,
        };
        let files = below(Self::TOP, self.plan);
        [Self::TOP, files, below(files, self.changes)]
    }

    pub fn asked_at(self) -> f32 {
        if self.large { NUMBERS.0 + 2.0 } else { NUMBERS.1 + 11.0 }
    }

    pub fn answer_at(self) -> f32 {
        let high = SMALL * self.asked as f32;
        self.asked_at() + high + if self.asked > 0 { 7.0 } else { 0.0 }
    }

    pub fn steps_at(self) -> f32 {
        let high = LINE * self.answer as f32;
        self.answer_at() + high + if self.answer > 0 { 7.0 } else { 0.0 }
    }

    pub fn files_at(self) -> f32 {
        self.steps_at() + STEP * self.steps as f32 + if self.steps > 0 { 4.0 } else { 0.0 }
    }

    pub fn asks_at(self) -> f32 {
        self.files_at() + if self.files { 23.0 } else { 0.0 } + 5.0
    }

    /// The last row is as wide as the others, however many are in it.
    fn reply(self, i: usize) -> Area {
        let row = i / self.across.max(1);
        let n = (self.replies - row * self.across).min(self.across).max(1) as f32;
        let (left, right) = self.sides();
        let wide = (right - left - 10.0 * (n - 1.0)) / n;
        let left = left + (wide + 10.0) * (i % self.across.max(1)) as f32;
        let top = self.asks_at() + LINE * self.asks as f32 + 9.0 + BELOW * row as f32;
        Area::new(left, top, left + wide, top + 36.0)
    }

    fn height(self) -> f32 {
        if self.large { large::HIGH } else { self.end() }
    }

    fn end(self) -> f32 {
        match self.replies {
            0 => self.files_at() + if self.files { 23.0 } else { 0.0 },
            n => self.reply(n - 1).bottom + 10.0,
        }
    }
}

/// What there is on the page of a song, an album or an artist, which is longer
/// than the island is high.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stats {
    pub kind: Kind,
    /// Otherwise there are only a few words in the middle.
    pub found: bool,
    pub by: bool,
    pub streams: bool,
    pub facts: usize,
    /// How long each list is.
    pub lists: [usize; 3],
    /// Lines of its description.
    pub words: usize,
    pub sources: usize,
    /// How far down it's scrolled.
    pub from: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Streams,
    Facts,
    List(usize),
    Words,
    Sources,
}

/// How high the page and the strip with the way back are.
pub const PAGE: f32 = 318.0;
pub const STRIP: f32 = 42.0;
/// The picture across the page of an artist, and the head of the others.
pub const BANNER: f32 = 168.0;
const FRONT: f32 = 136.0;
/// Above each list, one of its lines, and one that says where something's from.
pub const ABOVE: f32 = 30.0;
pub const ENTRY: f32 = 32.0;
pub const ORIGIN: f32 = 44.0;

impl Stats {
    fn high(self, p: Part) -> f32 {
        match p {
            Part::Streams => 58.0,
            Part::Facts => 58.0,
            Part::List(i) => ABOVE + ENTRY * self.lists[i] as f32 + 10.0,
            Part::Words => ABOVE + LINE * self.words as f32 + 14.0,
            Part::Sources => ABOVE + ORIGIN * self.sources as f32 + 6.0,
        }
    }

    /// From top to bottom, and where each one starts when nothing is scrolled.
    pub fn parts(self) -> Vec<(Part, f32)> {
        let mut y = if self.kind == Kind::Artist { BANNER } else { FRONT } + 8.0;
        [
            (Part::Streams, self.streams),
            (Part::Facts, self.facts > 0),
            (Part::List(0), self.lists[0] > 0),
            (Part::List(1), self.lists[1] > 0),
            (Part::List(2), self.lists[2] > 0),
            (Part::Words, self.words > 0),
            (Part::Sources, self.sources > 0),
        ]
        .into_iter()
        .filter(|(_, there)| *there && self.found)
        .map(|(p, _)| {
            let top = y;
            y += self.high(p);
            (p, top)
        })
        .collect()
    }

    /// All of it.
    pub fn long(self) -> f32 {
        self.parts().last().map_or(PAGE, |(p, y)| y + self.high(*p)).max(PAGE)
    }

    /// How far down it can be scrolled.
    pub fn most(self) -> f32 {
        self.long() - PAGE
    }

    /// Everything that leads somewhere, and where it is on the island right now.
    pub fn links(self) -> Vec<(Button, Area)> {
        if !self.found {
            return Vec::new();
        }
        let mut list = Vec::new();
        if self.by {
            list.push((Button::By, Area::new(106.0, 87.0, 420.0, 111.0)));
        }
        let mut entry = 0;
        for (p, y) in self.parts() {
            let top = y + ABOVE;
            match p {
                Part::List(i) => {
                    list.extend((0..self.lists[i]).map(|i| {
                        let y = top + ENTRY * i as f32;
                        (Button::Entry(entry + i), Area::new(12.0, y, 424.0, y + ENTRY))
                    }));
                    entry += self.lists[i];
                }
                Part::Sources => list.extend((0..self.sources).map(|i| {
                    let y = top + ORIGIN * i as f32;
                    (Button::Source(i), Area::new(12.0, y, 424.0, y + ORIGIN - 4.0))
                })),
                _ => {}
            }
        }
        for (_, a) in &mut list {
            (a.top, a.bottom) = (a.top - self.from, a.bottom - self.from);
        }
        list
    }
}

/// One of the four numbers.
pub fn number(i: usize) -> Area {
    let left = 16.0 + 103.0 * i as f32;
    Area::new(left, NUMBERS.0, left + 99.0, NUMBERS.1)
}

/// A list that shares its page with others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pane {
    #[default]
    Files,
    Notes,
    Copied,
    Loads,
    /// What was listened to this week.
    Songs,
    Artists,
    /// Goes on to the look back.
    Wrap,
    /// What's going on, and the notifications nobody saw yet.
    Now,
    Missed,
}

impl Pane {
    /// Those on the shelf, from left to right.
    pub const SHELF: [Self; 4] = [Self::Files, Self::Notes, Self::Copied, Self::Loads];
    pub const WEEK: [Self; 3] = [Self::Songs, Self::Artists, Self::Wrap];
    pub const GOING: [Self; 2] = [Self::Now, Self::Missed];

    pub fn tab(self) -> Tab {
        match self {
            Self::Files | Self::Notes | Self::Copied | Self::Loads => Tab::Shelf,
            Self::Songs | Self::Artists | Self::Wrap => Tab::Music,
            Self::Now | Self::Missed => Tab::Going,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Files => "Files",
            Self::Notes => "Notes",
            Self::Copied => "Copied",
            Self::Loads => "Downloads",
            Self::Songs => "Songs",
            Self::Artists => "Artists",
            Self::Wrap => "Wrap",
            Self::Now => "Now",
            Self::Missed => "Missed",
        }
    }

    fn wide(self) -> f32 {
        match self {
            Self::Loads => 98.0,
            Self::Songs => 80.0,
            Self::Missed => 92.0,
            Self::Copied | Self::Artists | Self::Files => 76.0,
            _ => 68.0,
        }
    }

    /// How high one of its lines is, and how many there's room for.
    pub fn row(self) -> (f32, usize) {
        match self {
            Self::Notes => (36.0, 5),
            _ => (46.0, 4),
        }
    }
}

/// Which lists there are on one page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Panes(u16);

impl Panes {
    pub fn with(self, p: Pane, on: bool) -> Self {
        Self(self.0 | (on as u16) << p as u16)
    }

    pub fn has(self, p: Pane) -> bool {
        self.0 >> p as u16 & 1 == 1
    }

    /// Both on the page with what's going on.
    pub fn going() -> Self {
        Pane::GOING.iter().fold(Self::default(), |all, p| all.with(*p, true))
    }

    /// Their headings, unless there's only one.
    pub fn heads(self, tab: Tab) -> Vec<(Pane, Area)> {
        let all: &[Pane] = match tab {
            Tab::Music => &Pane::WEEK,
            Tab::Going => &Pane::GOING,
            _ => &Pane::SHELF,
        };
        if self.0.count_ones() < 2 {
            return Vec::new();
        }
        let mut left = 12.0;
        let one = |p: Pane| {
            let area = Area::new(left, 11.0, left + p.wide(), 35.0);
            left = area.right + 2.0;
            (p, area)
        };
        all.iter().copied().filter(|p| self.has(*p)).map(one).collect()
    }
}

/// What's at the end of a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum End {
    #[default]
    Nothing,
    /// A small sign, or a button with a word on it.
    Sign,
    Word,
    /// A pin and a sign.
    Two,
    /// A voice note, with its bars instead of words. The other one is played right now.
    Voice,
    Plays,
}

impl End {
    fn speaks(self) -> bool {
        matches!(self, Self::Voice | Self::Plays)
    }
}

/// A page that's one list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Board {
    pub pane: Pane,
    pub panes: Panes,
    /// Those in sight, and what's at the end of each.
    pub rows: usize,
    pub ends: [End; 5],
    /// A voice note is being recorded where the next line would be written.
    pub records: bool,
}

/// How much further down everything is below the headings.
pub const HEADS: f32 = 30.0;
/// Where the first line of a list is, and where to write one.
const FIRST: f32 = 41.0;
const WRITE: f32 = 36.0;

impl Board {
    fn first(self) -> f32 {
        FIRST + if matches!(self.pane, Pane::Notes | Pane::Copied) { WRITE + 6.0 } else { 0.0 }
    }

    pub fn height(self) -> f32 {
        let (high, _) = self.pane.row();
        self.first() + if self.rows == 0 { 62.0 } else { high * self.rows as f32 + 4.0 }
    }

    pub fn row(self, i: usize) -> Area {
        let (high, _) = self.pane.row();
        let top = self.first() + high * i as f32;
        let right = match self.ends.get(i) {
            Some(End::Sign) => 384.0,
            Some(End::Word) => 312.0,
            Some(End::Two) => 344.0,
            // only the tick
            Some(End::Voice | End::Plays) => 58.0,
            _ => 424.0,
        };
        Area::new(12.0, top, right, top + high - 2.0)
    }

    fn end(self, i: usize) -> Option<Area> {
        let row = self.row(i);
        let pin = if self.ends.get(i)? == &End::Two { 40.0 } else { 0.0 };
        let ((_, y), left) = (row.middle(), row.right + 4.0 + pin);
        if self.ends[i].speaks() {
            return Some(Area::new(left, y - 15.0, left + 30.0, y + 15.0));
        }
        let half = if self.ends.get(i)? == &End::Word { 15.0 } else { 18.0 };
        let right = if self.ends[i] == End::Word { 420.0 } else { left + 36.0 };
        (self.ends[i] != End::Nothing).then(|| Area::new(left, y - half, right, y + half))
    }

    /// The bars of a voice note, which are also where to go to in it.
    pub fn voice(self, i: usize) -> Option<Track> {
        let speaks = i < self.rows && self.ends.get(i)?.speaks();
        speaks.then(|| Track { left: 104.0, right: 292.0, y: self.row(i).middle().1 })
    }

    /// What's heard right now, while a voice note is recorded.
    pub fn hears() -> Area {
        Area::new(108.0, FIRST + 7.0, 374.0, FIRST + WRITE - 7.0)
    }

    fn buttons(self) -> Vec<(Button, Area)> {
        let heads = self.panes.heads(self.pane.tab()).into_iter();
        let mut list: Vec<_> =
            heads.filter(|(p, _)| *p != self.pane).map(|(p, a)| (Button::Pane(p), a)).collect();
        let corner = Area::new(362.0, 11.0, 424.0, 35.0);
        let write = Area::new(16.0, FIRST, 424.0, FIRST + WRITE);
        match self.pane {
            Pane::Notes => {
                if self.records {
                    list.push((Button::Delete, Area { right: 52.0, ..write }));
                } else {
                    list.push((Button::Write, Area { right: 382.0, ..write }));
                }
                list.push((Button::Record, Area { left: 388.0, ..write }));
            }
            Pane::Copied => {
                list.push((Button::Write, write));
                if self.rows > 0 {
                    list.push((Button::Clear, corner));
                }
            }
            Pane::Loads => list.push((Button::Folder, corner)),
            Pane::Missed if self.rows > 0 => list.push((Button::Clear, corner)),
            Pane::Songs | Pane::Artists => {
                list.push((Button::Leave, Area::new(392.0, 7.0, 424.0, 39.0)));
            }
            _ => {}
        }
        for i in 0..self.rows {
            list.push((Button::Row(i), self.row(i)));
            if let Some(a) = self.end(i) {
                if self.ends[i] == End::Two {
                    let pin = Area { left: a.left - 40.0, right: a.right - 40.0, ..a };
                    list.push((Button::Pin(i), pin));
                }
                list.push((Button::RowEnd(i), a));
                if self.ends[i] == End::Plays {
                    list.push((Button::Faster, Area { left: 370.0, right: 420.0, ..a }));
                }
            }
        }
        list
    }
}

/// How high a page of a look back is.
pub const BACK: f32 = 300.0;

/// A look back: which of its pages this is, and whether it's a month.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Back {
    pub at: usize,
    /// None while there's too little to look back on.
    pub sheets: usize,
    pub month: bool,
}

impl Back {
    /// Where to choose between the two.
    pub fn span(month: bool) -> Area {
        if month { Area::new(86.0, 11.0, 156.0, 35.0) } else { Area::new(12.0, 11.0, 84.0, 35.0) }
    }
}

/// How much wider a small island is for a button to join, or for the microphone.
pub const JOIN: f32 = 84.0;
pub const MUTE: f32 = 32.0;
/// And for what's heard while a voice note is recorded.
pub const SPOKEN: f32 = 36.0;

/// What some keys bring up to type into.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Quick {
    /// How many of them what's typed takes.
    pub lines: usize,
    /// The first thing that came of it is an answer, and gets more room.
    pub large: bool,
    /// How many there are.
    pub items: usize,
}

const ANSWER: f32 = 74.0;
const ITEM: f32 = 38.0;

impl Quick {
    /// Down to where the typed words end.
    pub fn typed(self) -> f32 {
        if self.lines > 1 { 28.0 + LINE * self.lines as f32 } else { 54.0 }
    }

    pub fn height(self) -> f32 {
        let below =
            self.items.checked_sub(1).map_or(24.0, |last| self.item(last).bottom - self.typed());
        self.typed() + below + 12.0
    }

    pub fn item(self, i: usize) -> Area {
        let first = if self.large { ANSWER + 4.0 } else { ITEM };
        let top = self.typed() + if i == 0 { 0.0 } else { first + ITEM * (i - 1) as f32 };
        let high = if i == 0 && self.large { ANSWER } else { ITEM };
        Area::new(12.0, top, WIDTH - 12.0, top + high)
    }
}

/// The page about GitHub.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hub {
    /// Lines in sight, and repositories that can be looked at alone.
    pub rows: usize,
    pub repos: usize,
    /// It's on the big island, with one of the repositories beside the lines, which
    /// has so many branches and maybe a version.
    pub large: bool,
    pub branches: usize,
    pub version: bool,
}

impl Hub {
    /// The most repositories at the top, and branches of the one beside them.
    pub const REPOS: usize = 7;
    pub const BRANCHES: usize = 5;
    const ROW: f32 = 46.0;
    /// The big page is wider than the others to both sides.
    pub const OUT: f32 = (large::WIDE - WIDTH) / 2.0;
    /// The repository beside the lines.
    pub const SIDE: Area =
        Area { left: 286.0, top: 10.0, right: WIDTH + Self::OUT - 12.0, bottom: 380.0 };

    pub fn most(large: bool) -> usize {
        if large { 7 } else { 4 }
    }

    fn height(self) -> f32 {
        if self.large {
            large::HIGH
        } else if self.repos == 0 {
            112.0
        } else if self.rows == 0 {
            100.0
        } else {
            FIRST + Self::ROW * self.rows as f32 + 4.0
        }
    }

    /// Where the words start as long as there's nothing.
    pub fn empty(self) -> f32 {
        if self.large { 130.0 } else { 0.0 }
    }

    /// Where the lines start and end.
    pub fn sides(self) -> (f32, f32) {
        if self.large { (12.0 - Self::OUT, Self::SIDE.left - 12.0) } else { (12.0, 424.0) }
    }

    pub fn row(self, i: usize) -> Area {
        let ((left, right), top) = (self.sides(), FIRST + Self::ROW * i as f32);
        Area::new(left, top, right, top + Self::ROW - 2.0)
    }

    /// Where the way to Actions is.
    pub fn actions(self) -> Area {
        if self.large {
            let end = Self::SIDE.right - 12.0;
            Area::new(end - 96.0, 108.0, end, 134.0)
        } else {
            Area::new(392.0, 7.0, 424.0, 37.0)
        }
    }

    pub fn branch(self, i: usize) -> Area {
        let (s, top) = (Self::SIDE, 138.0 + 38.0 * i as f32);
        Area::new(s.left + 6.0, top, s.right - 6.0, top + 36.0)
    }

    fn buttons(self) -> Vec<(Button, Area)> {
        if self.repos == 0 {
            let (y, half) = (self.empty() + 84.0, 64.0);
            let (left, right) = (WIDTH / 2.0 - half, WIDTH / 2.0 + half);
            return vec![(Button::Repos, Area::new(left, y - 15.0, right, y + 15.0))];
        }
        let left = |i: usize| self.sides().0 + 32.0 * i as f32;
        let one = |i| (Button::Repo(i), Area::new(left(i), 7.0, left(i) + 32.0, 37.0));
        let mut list: Vec<_> = (0..self.repos).map(one).collect();
        list.extend((0..self.rows).map(|i| (Button::Row(i), self.row(i))));
        list.push((Button::Actions, self.actions()));
        if self.large {
            let s = Self::SIDE;
            // the corner is for making it small again
            list.push((Button::Site, Area::new(s.left + 6.0, 16.0, s.right - 40.0, 66.0)));
            if self.version {
                list.push((
                    Button::Version,
                    Area::new(s.left + 130.0, 74.0, s.right - 12.0, 102.0),
                ));
            }
            list.extend((0..self.branches).map(|i| (Button::Branch(i), self.branch(i))));
        }
        list
    }
}

/// How much of the calendar is in sight on the big island.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sight {
    Day,
    #[default]
    Week,
    Month,
    /// Where everything of a day is.
    Map,
}

impl Sight {
    pub const ALL: &[Self] = &[Self::Day, Self::Week, Self::Month, Self::Map];
    pub const NAMES: &[&str] = &["Day", "Week", "Month", "Map"];

    pub fn word(self) -> &'static str {
        ["day", "week", "month", "map"][self as usize]
    }

    pub fn read(word: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|s| s.word() == word)
    }
}

/// Whether there's a map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Chart {
    /// Nobody knows where that is.
    #[default]
    None,
    /// There could be one, once someone wants maps.
    Off,
    Shown,
}

/// The page of the calendar: a day with its week, and on the big island more of it
/// with that day beside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Agenda {
    pub sight: Sight,
    pub large: bool,
    /// What's on that day, as far as it's in sight, with a bit for each that can be joined.
    pub rows: usize,
    pub joins: u16,
    /// Those to show or to hide, and the weeks of the month.
    pub calendars: usize,
    pub weeks: usize,
    /// Someone types something new.
    pub writes: bool,
    /// There's time to start something.
    pub focus: bool,
    /// It isn't today.
    pub away: bool,
    pub chart: Chart,
}

impl Agenda {
    /// Below the names of the days, how high something for whole days is, and how
    /// many of those there's room for.
    pub const HEADS: f32 = 64.0;
    pub const BAR: f32 = 18.0;
    pub const LONG: usize = 3;
    pub const HOUR: f32 = 28.0;
    /// The days of a month, and the map in the same place.
    pub const MONTH: Area = Area { left: 12.0 - Hub::OUT, top: 58.0, right: 340.0, bottom: 380.0 };
    pub const MAP: Area = Area { top: 44.0, ..Self::MONTH };
    /// The day beside all that.
    pub const SIDE: Area = Area { left: 352.0, ..Hub::SIDE };

    /// Where the hours are, below so many lines for whole days.
    pub fn hours(long: usize) -> Area {
        let top = Self::HEADS + Self::BAR * long as f32 + 4.0;
        Area { left: Self::MONTH.left + 36.0, top, ..Self::MONTH }
    }

    /// Where the days of the week are that lead to them.
    pub fn day(self, i: usize) -> Area {
        let (col, row) = ((i % 7) as f32, (i / 7) as f32);
        let m = Self::MONTH;
        let (left, wide, top, high) = match self.sight {
            _ if !self.large => (12.0, 59.0, 42.0, 50.0),
            Sight::Month => {
                let high = (m.bottom - m.top) / self.weeks.max(1) as f32;
                (m.left, (m.right - m.left) / 7.0, m.top + high * row, high)
            }
            _ => {
                let a = Self::hours(0);
                (a.left, (a.right - a.left) / 7.0, 39.0, 25.0)
            }
        };
        let x = left + wide * col;
        Area::new(x, top, x + wide - 2.0, top + high - 2.0)
    }

    /// When there's time, and where to type.
    pub fn caption(self) -> Area {
        if self.large {
            Area::new(368.0, 38.0, 576.0, 60.0)
        } else {
            Area::new(20.0, 95.0, 424.0, 117.0)
        }
    }

    pub fn field(self) -> Area {
        if self.large {
            Area::new(360.0, 66.0, 580.0, 100.0)
        } else {
            Area::new(16.0, 94.0, 424.0, 128.0)
        }
    }

    fn first(self) -> f32 {
        match (self.large, self.writes) {
            (true, false) => 66.0,
            (true, true) => 106.0,
            (false, false) => 120.0,
            (false, true) => 132.0,
        }
    }

    /// Where the calendars start.
    fn foot(self) -> f32 {
        Self::SIDE.bottom - 6.0 - 22.0 * self.calendars.div_ceil(2) as f32
    }

    /// The most lines there's room for.
    pub fn most(self) -> usize {
        if self.large { ((self.foot() - self.first()) / 40.0) as usize } else { 3 }
    }

    pub fn row(self, i: usize) -> Area {
        let joins = self.joins >> i & 1 == 1;
        let (left, right, high) = match (self.large, joins) {
            (true, false) => (358.0, 582.0, 40.0),
            (true, true) => (358.0, 546.0, 40.0),
            (false, false) => (12.0, 424.0, 46.0),
            (false, true) => (12.0, 312.0, 46.0),
        };
        let top = self.first() + high * i as f32;
        Area::new(left, top, right, top + high - 2.0)
    }

    pub fn calendar(self, i: usize) -> Area {
        let (x, y) = (360.0 + 111.0 * (i % 2) as f32, self.foot() + 22.0 * (i / 2) as f32);
        Area::new(x, y, x + 109.0, y + 22.0)
    }

    fn height(self) -> f32 {
        if self.large {
            return large::HIGH;
        }
        self.first() + if self.rows == 0 { 52.0 } else { 46.0 * self.rows as f32 + 4.0 }
    }

    fn buttons(self) -> Vec<(Button, Area)> {
        let mut list = Vec::new();
        // the corner is for making it small again
        let (turn, write) = if self.large { (272.0, 530.0) } else { (324.0, 392.0) };
        list.push((Button::Turn(false), Area::new(turn, 7.0, turn + 32.0, 37.0)));
        list.push((Button::Turn(true), Area::new(turn + 34.0, 7.0, turn + 66.0, 37.0)));
        list.push((Button::Write, Area::new(write, 7.0, write + 32.0, 37.0)));
        if self.away {
            list.push((Button::Today, Area::new(turn - 70.0, 10.0, turn - 4.0, 34.0)));
        }
        if self.focus && !self.writes {
            let a = self.caption();
            list.push((Button::Focus, Area { left: a.right - 86.0, ..a }));
        }
        if self.large {
            list.extend(Sight::ALL.iter().enumerate().map(|(i, s)| {
                let x = Self::MONTH.left + 57.0 * i as f32;
                (Button::Sight(*s), Area::new(x, 11.0, x + 55.0, 35.0))
            }));
            let all = (0..self.calendars).map(|i| (Button::Calendar(i), self.calendar(i)));
            list.extend(all);
        }
        let days = match self.sight {
            Sight::Map if self.large => 0,
            Sight::Month if self.large => 7 * self.weeks,
            _ => 7,
        };
        list.extend((0..days).map(|i| (Button::Day(i), self.day(i))));
        if self.large && self.sight == Sight::Map {
            list.extend(self.chart.buttons(Self::MAP));
            if self.chart == Chart::Shown {
                let a = Self::MAP;
                let y = a.bottom - 8.0;
                list.insert(
                    0,
                    (Button::Place, Area::new(a.left + 8.0, y - 28.0, a.left + 188.0, y)),
                );
            }
        }
        for i in 0..self.rows {
            let a = self.row(i);
            list.push((Button::Row(i), a));
            if self.joins >> i & 1 == 1 {
                let (_, y) = a.middle();
                let end = if self.large { (550.0, 580.0) } else { (316.0, 420.0) };
                list.push((Button::RowEnd(i), Area::new(end.0, y - 15.0, end.1, y + 15.0)));
            }
        }
        list
    }
}

impl Chart {
    /// Whose map it is on top of it, or what brings it there.
    fn buttons(self, a: Area) -> Vec<(Button, Area)> {
        let ((x, y), low) = (a.middle(), a.bottom);
        match self {
            Self::None => Vec::new(),
            Self::Off => vec![(Button::Allow, Area::new(x - 80.0, y + 14.0, x + 80.0, y + 44.0))],
            Self::Shown => vec![
                (Button::Site, Area::new(a.right - 174.0, low - 18.0, a.right - 4.0, low - 2.0)),
                (Button::Chart, a),
            ],
        }
    }
}

/// Everything about something in the calendar.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Event {
    pub large: bool,
    pub joins: bool,
    /// It's someone's own, so it can go.
    pub own: bool,
    /// It can be changed, and that here and not in the browser.
    pub changes: bool,
    pub here: bool,
    pub place: bool,
    pub chart: Chart,
    /// Lines with people, and lines of its notes in sight.
    pub people: usize,
    pub notes: usize,
}

impl Event {
    const TOP: f32 = 54.0;
    pub const PERSON: f32 = 20.0;
    /// The map next to it on the big island.
    pub const MAP: Area = Area { left: 286.0, top: 44.0, ..Hub::SIDE };

    /// The most people and lines of notes.
    pub fn most(large: bool) -> (usize, usize) {
        if large { (6, 16) } else { (1, 5) }
    }

    pub fn sides(self) -> (f32, f32) {
        match (self.large, self.chart) {
            (false, _) => (12.0, 424.0),
            (true, Chart::None) => (12.0 - Hub::OUT, Hub::SIDE.right),
            (true, _) => (12.0 - Hub::OUT, Self::MAP.left - 12.0),
        }
    }

    pub fn map(self) -> Option<Area> {
        match self.chart {
            Chart::None => None,
            _ if self.large => Some(Self::MAP),
            Chart::Off => None,
            Chart::Shown => Some(Area::new(16.0, Self::TOP, 424.0, Self::TOP + 104.0)),
        }
    }

    /// Where it says where that is.
    pub fn place_at(self) -> f32 {
        let map = self.map().filter(|_| !self.large);
        map.map_or(Self::TOP, |a| a.bottom + 6.0)
    }

    pub fn people_at(self) -> f32 {
        self.place_at() + if self.place { 60.0 } else { 0.0 }
    }

    pub fn notes_at(self) -> f32 {
        let more = if self.people > 0 { 6.0 } else { 0.0 };
        self.people_at() + Self::PERSON * self.people as f32 + more
    }

    /// How many lines of notes fit.
    pub fn fits(self) -> usize {
        let (_, most) = Self::most(self.large);
        let room = (large::HIGH - 14.0 - self.notes_at()) / SMALL;
        if self.large { (room as usize).min(most) } else { most }
    }

    /// Where the title and what's beside it end.
    pub fn end(self) -> f32 {
        let end = if self.large { Hub::SIDE.right - 40.0 } else { 424.0 };
        end - (self.own as u8 + self.changes as u8) as f32 * 36.0 - self.joins as u8 as f32 * 90.0
    }

    fn height(self) -> f32 {
        if self.large {
            return large::HIGH;
        }
        (self.notes_at() + SMALL * self.notes as f32 + 8.0).max(74.0)
    }

    fn buttons(self) -> Vec<(Button, Area)> {
        let (left, _) = self.sides();
        let mut list = vec![(Button::Before, Area::new(left, 10.0, left + 32.0, 42.0))];
        let mut end = if self.large { Hub::SIDE.right - 40.0 } else { 424.0 };
        for (b, there) in [(Button::Delete, self.own), (Button::Write, self.changes)] {
            if there {
                list.push((b, Area::new(end - 32.0, 10.0, end, 42.0)));
                end -= 36.0;
            }
        }
        if self.joins {
            list.push((Button::Join, Area::new(end - 84.0, 12.0, end, 40.0)));
        }
        if self.place {
            let y = self.place_at() + 24.0;
            list.push((Button::Place, Area::new(left + 4.0, y, left + 204.0, y + 28.0)));
            if self.chart == Chart::Off && !self.large {
                list.push((Button::Allow, Area::new(left + 212.0, y, 424.0, y + 28.0)));
            }
        }
        if let Some(a) = self.map() {
            list.extend(self.chart.buttons(a));
        }
        list
    }
}

/// What there is to see of something on the page about GitHub.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Inner {
    /// Nothing yet, or GitHub doesn't say.
    #[default]
    Waits,
    /// Commits, those of a pull request, or what Actions did.
    Commits,
    /// Which files changed, and on the big island one of them beside that.
    Files,
    /// The lines of one of them.
    Code,
    /// What was said about a pull request, on the small island.
    Words,
    /// The jobs of Actions with their steps.
    Steps,
    Person,
}

/// The pull request someone is in, on the right of the big island.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Panel {
    #[default]
    None,
    Open,
    /// Only a strip, so there's more room for the code.
    Folded,
}

/// Something on that page looked at more closely.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Inside {
    pub inner: Inner,
    pub large: bool,
    /// Commits or files in sight, or lines of code.
    pub rows: usize,
    /// Which of them are nothing to click on, with a bit for each.
    pub folders: u32,
    /// Which commits have someone to look at, the same way.
    pub faces: u32,
    /// Whoever made it can be looked at, and how it was checked can.
    pub person: bool,
    pub checks: bool,
    /// How many things there are to do with it, below the rows.
    pub acts: usize,
    pub panel: Panel,
}

impl Inside {
    /// Where everything below the heading starts.
    pub const TOP: f32 = 52.0;
    /// How high a file in the list and a line of code are.
    pub const LEAF: f32 = 26.0;
    pub const CODE: f32 = 16.0;
    /// What's above the first line of code and below the last.
    const SPARE: f32 = 7.0;
    /// The name of a file above its code, on the big island.
    pub const NAME: f32 = 30.0;
    /// The pull request on the right, and what's left of it when it's folded. Above
    /// that one is the corner for making the island small again.
    pub const PANEL: Area =
        Area { left: 258.0, top: 10.0, right: WIDTH + Hub::OUT - 12.0, bottom: 380.0 };
    pub const STRIP: Area = Area { left: 556.0, top: Self::TOP, ..Self::PANEL };
    /// Where what was said is on that.
    pub const TALK: Area = Area { left: 274.0, top: 50.0, right: 570.0, bottom: 372.0 };

    /// The most rows there's room for.
    pub fn most(inner: Inner, large: bool) -> usize {
        match (inner, large) {
            (Inner::Commits, true) => 7,
            (Inner::Commits, false) => 4,
            (Inner::Files | Inner::Steps, true) => 12,
            (Inner::Files | Inner::Steps, false) => 8,
            (Inner::Code | Inner::Words, _) => 14,
            _ => 0,
        }
    }

    /// How many fewer fit where there's something to do below them.
    pub fn less(inner: Inner, large: bool) -> usize {
        match inner {
            _ if !large => 0,
            Inner::Commits => 1,
            Inner::Steps => 2,
            _ => 0,
        }
    }

    fn act(self, i: usize) -> Area {
        let (left, right) = self.sides();
        let wide = ((right - left - 8.0) / 2.0).min(202.0);
        let right = right - (wide + 8.0) * (self.acts - 1 - i) as f32;
        let bottom = self.height() - 8.0;
        Area::new(right - wide, bottom - 32.0, right, bottom)
    }

    fn height(self) -> f32 {
        let acts = if self.acts > 0 && !self.large { 42.0 } else { 0.0 };
        acts + self.bare()
    }

    /// Without what's to do with it.
    fn bare(self) -> f32 {
        let rows = self.rows as f32;
        match self.inner {
            // that one is only made larger
            Inner::Person => 176.0,
            _ if self.large => large::HIGH,
            Inner::Waits => 112.0,
            Inner::Commits | Inner::Files | Inner::Steps if self.rows == 0 => 112.0,
            Inner::Commits => Self::TOP + Hub::ROW * rows + 4.0,
            Inner::Files | Inner::Steps => Self::TOP + Self::LEAF * rows + 8.0,
            Inner::Code | Inner::Words => Self::TOP + Self::CODE * rows + 2.0 * Self::SPARE + 8.0,
        }
    }

    pub fn sides(self) -> (f32, f32) {
        let left = 12.0 - Hub::OUT;
        match self.panel {
            _ if !self.large => (12.0, 424.0),
            Panel::None => (left, Self::PANEL.right),
            Panel::Open => (left, Self::PANEL.left - 12.0),
            Panel::Folded => (left, Self::STRIP.left - 8.0),
        }
    }

    /// Where the heading ends.
    fn end(self) -> f32 {
        // the corner is for making it small again
        let corner = if self.large { Self::PANEL.right - 40.0 } else { f32::MAX };
        self.sides().1.min(corner)
    }

    /// There's room for the code next to its files.
    pub fn both(self) -> bool {
        self.large && self.panel != Panel::Open
    }

    /// Where what was said about a pull request is.
    pub fn talk(self) -> Option<Area> {
        match self.inner {
            Inner::Words => {
                Some(Area::new(22.0, Self::TOP + 2.0, WIDTH - 24.0, self.height() - 8.0))
            }
            _ if self.large && self.panel == Panel::Open => Some(Self::TALK),
            _ => None,
        }
    }

    pub fn row(self, i: usize) -> Area {
        let (left, right) = self.sides();
        let high = if self.inner == Inner::Commits { Hub::ROW } else { Self::LEAF };
        let right = if self.both() && self.inner == Inner::Files { 72.0 } else { right };
        let top = Self::TOP + high * i as f32;
        Area::new(left, top, right, top + high - if high == Hub::ROW { 2.0 } else { 0.0 })
    }

    /// What the code is on, with the name of its file.
    pub fn sheet(self) -> Option<Area> {
        let (left, right) = self.sides();
        match self.inner {
            Inner::Code => Some(Area::new(left, Self::TOP, right, self.height() - 8.0)),
            Inner::Files if self.both() => Some(Area::new(84.0, Self::TOP, right, 382.0)),
            _ => None,
        }
    }

    /// Where the lines of code are, and how many of them fit.
    pub fn lines(self) -> Option<(Area, usize)> {
        let a = self.sheet()?;
        let name = if self.large { Self::NAME } else { Self::SPARE };
        let a = Area { top: a.top + name, bottom: a.bottom - Self::SPARE, ..a };
        Some((a, ((a.bottom - a.top) / Self::CODE) as usize))
    }

    fn buttons(self) -> Vec<(Button, Area)> {
        let (left, end) = (self.sides().0, self.end());
        let mut list = vec![
            (Button::Before, Area::new(left, 10.0, left + 32.0, 42.0)),
            (Button::Site, Area::new(end - 32.0, 10.0, end, 42.0)),
        ];
        if self.person {
            list.push((Button::Person, Area::new(left + 36.0, 10.0, left + 68.0, 42.0)));
        }
        if self.checks {
            list.push((Button::Checks, Area::new(end - 126.0, 13.0, end - 38.0, 39.0)));
        }
        list.extend((0..self.acts).map(|i| (Button::Act(i), self.act(i))));
        let p = Self::PANEL;
        match self.panel {
            Panel::Open if self.large => {
                list.push((Button::Fold, Area::new(p.left + 6.0, 15.0, p.left + 36.0, 43.0)));
            }
            Panel::Folded if self.large => list.push((Button::Fold, Self::STRIP)),
            _ => {}
        }
        if matches!(self.inner, Inner::Commits | Inner::Files | Inner::Steps) {
            // on top of their rows
            let faces = (0..self.rows).filter(|i| self.faces >> i & 1 == 1);
            list.extend(faces.map(|i| {
                let a = self.row(i);
                (Button::Face(i), Area::new(a.left + 8.0, a.top + 6.0, a.left + 40.0, a.top + 38.0))
            }));
            let there = (0..self.rows).filter(|i| self.folders >> i & 1 == 0);
            list.extend(there.map(|i| (Button::Row(i), self.row(i))));
        }
        list
    }
}

/// Where a file on the shelf is shown up close.
pub const PEEK: Area = Area::new(16.0, 52.0, 424.0, 306.0);

/// What the open island can show, above its tabs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    /// The overview.
    Home(Cards),
    Player(Layout),
    /// The same with a large cover and all of the words.
    Large(Layout),
    /// The music page while nothing plays.
    Nothing,
    /// What's known about a song, an album or an artist.
    Stats(Stats),
    /// A week or a month to look back on.
    Wrap(Back),
    /// How many of the things going on are in sight, whether a chat that was closed
    /// can be brought back, and whether someone missed something.
    Going(usize, bool, bool),
    /// One of them, if that's a chat.
    Chat(Chat),
    /// How many files are in sight, and what else is on the shelf.
    Shelf(usize, Panes),
    /// One of them up close, and whether there are others to go on to.
    Peek(bool),
    Board(Board),
    /// A timer or stopwatch that runs, and how many others do.
    Running {
        stopwatch: bool,
        others: usize,
    },
    /// The same page to start one, with this many to choose from, and whether some run already.
    Clock(usize, bool),
    Controls {
        volume: bool,
        light: bool,
        /// How many things to play sound on there are to choose from.
        outputs: usize,
        /// How many apps have a volume of their own.
        apps: usize,
        microphone: bool,
        gadgets: bool,
    },
    Busy(Monitor),
    Weather(Weather),
    Hub(Hub),
    Inside(Inside),
    Agenda(Agenda),
    Event(Event),
    Slip(Slip),
}

/// The cards of the overview that have something to show, from the first on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cards {
    list: [Tile; TILES],
    /// There's a song to pause.
    pub plays: bool,
}

/// How high a card is, and how far apart they are.
const CARD: f32 = 84.0;
const BETWEEN: f32 = 8.0;

/// The order that brings a card to where the pointer is, with as little moved as can be.
/// `None` if it's there already, or can't get there.
pub fn carried(
    all: &[Tile],
    card: Card,
    (x, y): (f32, f32),
    shown: impl Fn(&[Tile]) -> Cards,
) -> Option<Vec<Tile>> {
    let from = all.iter().position(|t| t.card == card)?;
    let there = |all: &[Tile]| {
        let c = shown(all);
        c.find(card).is_some_and(|i| c.place(i).holds(x, y, 0.0))
    };
    if there(all) {
        return None;
    }
    let mut ways: Vec<_> = (0..all.len()).collect();
    ways.sort_by_key(|to| to.abs_diff(from));
    ways.into_iter().map(|to| settings::moved(all, from, to)).find(|all| there(all))
}

impl Cards {
    /// `lacks` says which of them have nothing to show for this person at all.
    pub fn new(wanted: &[Tile], lacks: impl Fn(Card) -> bool, plays: bool) -> Self {
        let mut all: Vec<Tile> = wanted.iter().copied().filter(|t| !lacks(t.card)).collect();
        // without the weather, there's room for something else
        if all.len() < wanted.len() && !lacks(Card::Song) {
            settings::add_card(&mut all, Card::Song);
        }
        if all.is_empty() {
            all.push(Tile::of(Card::Time));
        }
        let mut list = [Tile::default(); TILES];
        list.iter_mut().zip(all).for_each(|(to, t)| *to = t);
        Self { list, plays }
    }

    fn tiles(self) -> impl Iterator<Item = Tile> {
        self.list.into_iter().filter(|t| t.card != Card::Nothing)
    }

    pub fn all(self) -> impl Iterator<Item = (usize, Card)> {
        self.tiles().map(|t| t.card).enumerate()
    }

    pub fn get(self, i: usize) -> Option<Card> {
        self.tiles().nth(i).map(|t| t.card)
    }

    /// Two next to each other, and a wide one has the next row that's free. So does the
    /// last one if there's none beside it.
    pub fn place(self, i: usize) -> Area {
        let (mut rows, mut open) = (0, None);
        let (mut row, mut first, mut wide) = (0, true, false);
        for (n, t) in self.tiles().enumerate() {
            let at = match open.take_if(|_| !t.wide) {
                Some(at) => (at, false),
                None => {
                    rows += 1;
                    if !t.wide {
                        open = Some(rows - 1);
                    }
                    (rows - 1, true)
                }
            };
            if n == i {
                ((row, first), wide) = (at, t.wide);
            }
        }
        let alone = wide || first && open == Some(row);
        let left = if first { 14.0 } else { WIDTH / 2.0 + BETWEEN / 2.0 };
        let right = if alone || !first { WIDTH - 14.0 } else { WIDTH / 2.0 - BETWEEN / 2.0 };
        let top = 14.0 + (CARD + BETWEEN) * row as f32;
        Area::new(left, top, right, top + CARD)
    }

    fn height(self) -> f32 {
        self.all().map(|(i, _)| self.place(i).bottom).fold(0.0, f32::max) + 6.0
    }

    /// Where a card is, if it's there.
    pub fn find(self, card: Card) -> Option<usize> {
        self.all().find(|(_, c)| *c == card).map(|(i, _)| i)
    }
}

/// A card that a script fills.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Slip {
    /// None while there's no card.
    pub lines: usize,
    pub others: bool,
    pub link: bool,
}

impl Slip {
    const FIRST: f32 = 58.0;
    const LINE: f32 = 30.0;

    pub fn height(self) -> f32 {
        if self.lines == 0 { 86.0 } else { self.line(self.lines - 1).bottom + 8.0 }
    }

    pub fn line(self, i: usize) -> Area {
        let top = Self::FIRST + Self::LINE * i as f32;
        Area::new(12.0, top, 424.0, top + Self::LINE)
    }

    /// Where the title ends.
    pub fn end(self) -> f32 {
        self.buttons().iter().map(|(_, a)| a.left).fold(WIDTH, f32::min) - 12.0
    }

    fn buttons(self) -> Vec<(Button, Area)> {
        if self.lines == 0 {
            return Vec::new();
        }
        let mut right = 424.0;
        let mut put = |b| {
            let a = Area::new(right - 32.0, 14.0, right, 46.0);
            right -= 34.0;
            (b, a)
        };
        let mut list = vec![put(Button::Forget)];
        if self.link {
            list.push(put(Button::Site));
        }
        if self.others {
            list.extend([put(Button::Turn(true)), put(Button::Turn(false))]);
        }
        list
    }
}

/// What's on the page with the weather.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Weather {
    /// There are other places to go on to.
    pub others: bool,
    /// With the sun and the air below the days.
    pub outside: bool,
    pub knows: Knows,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Knows {
    #[default]
    Looks,
    Weather,
    /// Windows doesn't say where the PC is.
    Nowhere,
    /// There's no internet, or nobody answers.
    Nothing,
}

impl Page {
    pub fn tab(self) -> Tab {
        match self {
            Self::Home(_) => Tab::Home,
            Self::Player(_) | Self::Large(_) | Self::Nothing => Tab::Music,
            Self::Stats(_) | Self::Wrap(_) => Tab::Music,
            Self::Going(..) | Self::Chat(_) => Tab::Going,
            Self::Shelf(..) | Self::Peek(_) => Tab::Shelf,
            Self::Board(b) => b.pane.tab(),
            Self::Running { .. } | Self::Clock(..) => Tab::Clock,
            Self::Controls { .. } => Tab::Controls,
            Self::Busy(_) => Tab::Busy,
            Self::Weather(_) => Tab::Weather,
            Self::Hub(_) | Self::Inside(_) => Tab::Hub,
            Self::Agenda(_) | Self::Event(_) => Tab::Calendar,
            Self::Slip(_) => Tab::Yours,
        }
    }

    pub fn width(self) -> f32 {
        if matches!(self, Self::Large(_)) { large::WIDE } else { WIDTH }
    }

    /// Without the tabs.
    pub fn height(self) -> f32 {
        match self {
            Self::Large(_) => large::HIGH,
            Self::Player(l) => {
                let row = if l.length.is_some() { ROW } else { 0.0 };
                150.0 + row + if l.foot() == Spot::Nothing { 0.0 } else { WORDS }
            }
            Self::Home(c) => c.height(),
            Self::Going(n, closed, true) => Self::Going(n, closed, false).height() + HEADS,
            Self::Nothing | Self::Going(0, false, _) => 78.0,
            Self::Going(n, true, _) => Self::Going(n, false, false).height() + CLOSED,
            Self::Going(n, ..) => 14.0 + ROW_HIGH * n as f32,
            Self::Chat(c) => c.height(),
            Self::Stats(_) | Self::Peek(_) => PAGE,
            Self::Wrap(_) => BACK,
            Self::Shelf(0, p) => 102.0 + if p.heads(Tab::Shelf).is_empty() { 0.0 } else { 26.0 },
            Self::Shelf(..) => 142.0,
            Self::Board(b) => b.height(),
            Self::Running { others: 0, .. } => 88.0,
            Self::Running { others, .. } => 90.0 + OTHER * others as f32,
            Self::Clock(..) => 114.0,
            Self::Weather(Weather { knows: Knows::Nowhere, .. }) => 132.0,
            Self::Weather(w) => 262.0 + if w.outside { 64.0 } else { 0.0 },
            Self::Busy(m) => m.height(),
            Self::Hub(h) => h.height(),
            Self::Inside(i) => i.height(),
            Self::Agenda(a) => a.height(),
            Self::Event(e) => e.height(),
            Self::Slip(s) => s.height(),
            Self::Controls { gadgets, .. } => {
                self.chips() + 44.0 + if gadgets { 36.0 } else { 6.0 }
            }
        }
    }

    /// Where the row of switches on the controls page starts.
    fn chips(self) -> f32 {
        let Self::Controls { apps, .. } = self else { return 0.0 };
        // a little more room below the last app
        self.app(apps) - if apps > 0 { 5.0 } else { 12.0 }
    }

    /// The middle height of one app on the controls page.
    pub fn app(self, i: usize) -> f32 {
        let Self::Controls { volume, light, .. } = self else { return 0.0 };
        let rows = 36.0 * (volume as u8 + light as u8) as f32;
        30.0 + rows + self.outputs() + APP * i as f32
    }

    /// How much room there is for what plays the sound.
    fn outputs(self) -> f32 {
        matches!(self, Self::Controls { outputs: 1.., .. }) as u8 as f32 * OUTPUTS
    }

    /// The middle height of the batteries on the controls page.
    pub fn batteries(self) -> f32 {
        self.chips() + 62.0
    }
}

/// How the page about the PC looks. What's on it has the same places in both sizes of the
/// island, and more of it on the big one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Monitor {
    pub style: Gauges,
    pub large: bool,
}

impl Monitor {
    const LEFT: f32 = 12.0 - Hub::OUT;
    const RIGHT: f32 = WIDTH + Hub::OUT - 12.0;

    fn height(self) -> f32 {
        match (self.large, self.style) {
            (true, _) => large::HIGH,
            (_, Gauges::Windows) => 300.0,
            (_, Gauges::Terminal) => 308.0,
        }
    }

    pub fn processor(self) -> Area {
        match (self.style, self.large) {
            (Gauges::Windows, false) => Area::new(14.0, 12.0, 426.0, 118.0),
            (Gauges::Windows, true) => Area::new(Self::LEFT, 12.0, 286.0, 188.0),
            (Gauges::Terminal, false) => Area::new(18.0, 22.0, 422.0, 112.0),
            (Gauges::Terminal, true) => Area::new(Self::LEFT + 8.0, 46.0, Self::RIGHT - 8.0, 180.0),
        }
    }

    /// The memory, the drive and the network. The first two share one in the terminal.
    pub fn others(self) -> [Area; 3] {
        let side = |left: f32, right: f32, top: f32, bottom: f32| {
            let wide = (right - left - 16.0) / 3.0;
            [0, 1, 2].map(|i| {
                let left = left + (wide + 8.0) * i as f32;
                Area::new(left, top, left + wide, bottom)
            })
        };
        match (self.style, self.large) {
            (Gauges::Windows, false) => side(14.0, 426.0, 126.0, 192.0),
            (Gauges::Windows, true) => side(Self::LEFT, 286.0, 196.0, 380.0),
            (Gauges::Terminal, false) => {
                let a = Area::new(18.0, 126.0, 216.0, 196.0);
                [a, a, Area::new(224.0, 126.0, 422.0, 196.0)]
            }
            (Gauges::Terminal, true) => {
                let a = Area::new(Self::LEFT + 8.0, 196.0, 100.0, 272.0);
                [a, a, Area { top: 288.0, bottom: 376.0, ..a }]
            }
        }
    }

    /// What keeps it busiest.
    pub fn apps(self) -> Area {
        match (self.style, self.large) {
            (Gauges::Windows, false) => Area::new(14.0, 200.0, 426.0, 292.0),
            (Gauges::Windows, true) => Area::new(294.0, 12.0, Self::RIGHT, 380.0),
            (Gauges::Terminal, false) => Area::new(18.0, 210.0, 422.0, 292.0),
            (Gauges::Terminal, true) => Area::new(110.0, 196.0, Self::RIGHT - 8.0, 376.0),
        }
    }

    /// One of them, and how many there are.
    pub fn app(self, i: usize) -> Area {
        let a = self.apps();
        let (first, high) = match (self.style, self.large) {
            (Gauges::Windows, false) => (26.0, 21.0),
            (Gauges::Windows, true) => (50.0, 29.5),
            // the first line there says what's what
            (Gauges::Terminal, _) => (22.0, 14.5),
        };
        let top = a.top + first + high * i as f32;
        Area { top, bottom: top + high, ..a }
    }

    pub fn count(self) -> usize {
        match (self.style, self.large) {
            (Gauges::Windows, false) => 3,
            (Gauges::Windows, true) => 9,
            (Gauges::Terminal, false) => 4,
            (Gauges::Terminal, true) => 10,
        }
    }

    fn tasks(self) -> Area {
        let a = self.apps();
        match (self.style, self.large) {
            (Gauges::Windows, false) => Area::new(a.right - 166.0, 203.0, a.right - 6.0, 225.0),
            (Gauges::Windows, true) => {
                Area::new(a.left + 12.0, 338.0, a.right - 12.0, a.bottom - 12.0)
            }
            // on the line of its box
            (Gauges::Terminal, _) => {
                Area::new(a.right - 176.0, a.top - 10.0, a.right - 12.0, a.top + 10.0)
            }
        }
    }
}

/// Where the details of a question start, and how high each of their lines is.
pub const DETAIL: f32 = 42.0;
pub const LINE: f32 = 19.0;
/// More of them would push the answers off the island.
pub const LINES: usize = 8;

/// From one answer to the next, if they're below each other.
const BELOW: f32 = 42.0;

pub fn asks_height(a: Asking) -> f32 {
    let more = if a.below { BELOW * a.answers.saturating_sub(1) as f32 } else { 0.0 };
    DETAIL + LINE * a.lines as f32 + 62.0 + more - if a.lines == 0 { 6.0 } else { 0.0 }
}

/// How far the arrows beside the tabs are from the edge.
pub const ARROW: f32 = 28.0;

/// Where the tab of a page of this height sits while this one is open. An arrow leads to
/// the next one that's out of sight.
fn tab(t: Tab, open: Tab, height: f32) -> Option<Area> {
    let (i, open) = (t.at(), open.at() as f32);
    let first = Tab::first(open) as usize;
    let (x, half) = if (first..first + SIGHT).contains(&i) {
        let half = Tab::apart().min(48.0) / 2.0;
        (WIDTH / 2.0 + Tab::along(i as f32, Tab::apart(), open), half)
    } else if i + 1 == first {
        (ARROW, 14.0)
    } else if i == first + SIGHT {
        (WIDTH - ARROW, 14.0)
    } else {
        return None;
    };
    Some(Area::new(x - half, height + 1.0, x + half, height + 29.0))
}

/// How a page is made larger to fill the big island, whose middle it stays in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub zoom: f32,
    /// Where its corner ends up.
    pub left: f32,
    pub top: f32,
}

impl Fit {
    /// No text gets larger than that.
    const MOST: f32 = 1.6;

    /// A page this high.
    pub fn of(high: f32) -> Self {
        let zoom = (large::HIGH / high).min(Self::MOST);
        let left = (large::WIDE - WIDTH * zoom) / 2.0;
        Self { zoom, left, top: (large::HIGH - high * zoom) / 2.0 }
    }

    /// From a point on the big island to the same one on the page.
    pub fn back(self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.left) / self.zoom, (y - self.top) / self.zoom)
    }

    /// And something on the page as it is on the big island.
    pub fn place(self, a: Area) -> Area {
        let (x, y) = (|x: f32| x * self.zoom + self.left, |y: f32| y * self.zoom + self.top);
        Area::new(x(a.left), y(a.top), x(a.right), y(a.bottom))
    }
}

/// What makes a page as small as usual again, beside it.
pub const SMALLER: Area = Area::new(724.0, 10.0, 750.0, 36.0);

/// A tab below the big island.
pub fn big_tab(t: Tab, open: Tab) -> Option<Area> {
    let (a, by) = (tab(t, open, large::HIGH)?, (large::WIDE - WIDTH) / 2.0);
    Some(Area { left: a.left + by, right: a.right + by, ..a })
}

pub fn buttons(view: View) -> Vec<(Button, Area)> {
    let page = match view {
        View::Open(page) => page,
        View::Rang => {
            return vec![
                (Button::AddMinute, Area::new(164.0, 24.0, 250.0, 68.0)),
                (Button::StopTimer, Area::new(260.0, 24.0, 330.0, 68.0)),
            ];
        }
        View::Call(wide, true) => {
            return vec![(Button::Join, Area::new(wide - JOIN - 1.0, 7.0, wide - 7.0, 33.0))];
        }
        View::Call(wide, false) => {
            return vec![(Button::Microphone, Area::new(wide - 37.0, 5.0, wide - 7.0, 35.0))];
        }
        View::Guide(step) => return step.buttons(),
        View::Quick(q) => return (0..q.items).map(|i| (Button::Found(i), q.item(i))).collect(),
        View::Asks(a) if a.below => {
            let foot = |i: usize| asks_height(a) - 14.0 - BELOW * (a.answers - 1 - i) as f32;
            let area = |i| Area::new(20.0, foot(i) - 36.0, WIDTH - 20.0, foot(i));
            return (0..a.answers).map(|i| (Button::Answer(i), area(i))).collect();
        }
        View::Asks(a) => {
            let (n, foot) = (a.answers.max(1) as f32, asks_height(a) - 14.0);
            let wide = (WIDTH - 40.0 - 10.0 * (n - 1.0)) / n;
            let at = |i: usize| 20.0 + (wide + 10.0) * i as f32;
            let area = |i| Area::new(at(i), foot - 36.0, at(i) + wide, foot);
            return (0..a.answers).map(|i| (Button::Answer(i), area(i))).collect();
        }
        _ => return Vec::new(),
    };
    // nothing but the song there
    let tabs = Tab::all().filter(|_| !matches!(page, Page::Large(_)));
    let place = |t| Some((Button::Tab(t), tab(t, page.tab(), page.height())?));
    let mut list: Vec<_> = tabs.filter_map(place).collect();
    match page {
        Page::Large(l) => {
            let (c, y, foot) = (large::COVER, 356.0, 362.0);
            list.extend([
                (Button::Previous, Area::around(84.0, y, 20.0)),
                (Button::Toggle, Area::around(132.0, y, 23.0)),
                (Button::Next, Area::around(180.0, y, 20.0)),
                (Button::Cover, c),
                (Button::Smaller, Area::around(720.0, foot, 16.0)),
            ]);
            if l.extras.has(Extra::Modes) {
                list.push((Button::Shuffle, Area::around(40.0, y, 17.0)));
                list.push((Button::Repeat, Area::around(224.0, y, 17.0)));
            }
            if l.heart && l.extras.has(Extra::Like) {
                list.push((Button::Like, large::HEART));
                list.push((Button::Playlists, large::LISTS));
            }
            let mut x = 684.0;
            for (extra, button) in [(Extra::Genius, Button::Genius), (Extra::Stats, Button::Stats)]
            {
                if l.extras.has(extra) {
                    list.push((button, Area::around(x, foot, 16.0)));
                    x -= 35.0;
                }
            }
            if l.volume {
                list.push((Button::Mute, Area::new(x - 110.0, foot - 11.0, x - 88.0, foot + 11.0)));
            }
            if l.length.is_some() && l.times != Times::Nothing {
                list.push((Button::Times, Area::new(c.right - 90.0, 317.0, c.right + 4.0, 331.0)));
            }
        }
        Page::Player(l) => {
            let y = Page::Player(Layout { foot: Spot::Nothing, ..l }).height() - 32.0;
            list.extend([
                (Button::Previous, Area::around(160.0, y, 22.0)),
                (Button::Toggle, Area::around(220.0, y, 24.0)),
                (Button::Next, Area::around(280.0, y, 22.0)),
                (Button::Cover, Area::new(l.cover(), 20.0, l.cover() + 72.0, 92.0)),
            ]);
            if l.extras.has(Extra::Modes) {
                list.push((Button::Shuffle, Area::around(104.0, y, 18.0)));
                list.push((Button::Repeat, Area::around(336.0, y, 18.0)));
            }
            if l.extras.has(Extra::Genius) {
                list.push((Button::Genius, Area::around(411.0, y, 18.0)));
            }
            if l.extras.has(Extra::Large) {
                list.push((Button::Larger, Area::around(29.0, y, 18.0)));
            }
            if l.heart && l.extras.has(Extra::Like) {
                list.push((Button::Like, Area::around(66.0, y, 18.0)));
            }
            if l.extras.has(Extra::Stats) {
                // where the other one would be without it
                let x = if l.extras.has(Extra::Genius) { 376.0 } else { 411.0 };
                list.push((Button::Stats, Area::around(x, y, 17.0)));
            }
            if l.length.is_some() && l.times != Times::Nothing {
                let left = WIDTH - l.inset().1 + 8.0;
                list.push((Button::Times, Area::new(left, 101.0, WIDTH - 12.0, 123.0)));
            }
            if l.volume {
                let ((_, y), x) = (l.right(), l.aside());
                list.push((Button::Mute, Area::new(306.0 + x, y - 11.0, 328.0 + x, y + 11.0)));
            }
        }
        Page::Nothing => {}
        Page::Home(c) => {
            for (i, card) in c.all() {
                let a = c.place(i);
                // this one lies on top of its card, so it comes first
                if card == Card::Song && c.plays {
                    list.push((Button::Toggle, Area::around(a.right - 28.0, a.middle().1, 17.0)));
                }
                list.push((Button::Card(i), a));
            }
        }
        Page::Stats(s) => {
            list.push((Button::Before, Area::new(10.0, 6.0, 42.0, 38.0)));
            list.push((Button::Leave, Area::new(394.0, 6.0, 426.0, 38.0)));
            // only what's in sight
            list.extend(s.links().into_iter().filter_map(|(b, a)| {
                let a = Area { top: a.top.max(STRIP), bottom: a.bottom.min(PAGE), ..a };
                (a.bottom - a.top > 8.0).then_some((b, a))
            }));
        }
        Page::Wrap(b) => {
            let span = |month| (Button::Span(month), Back::span(month));
            list.push(span(!b.month));
            list.push((Button::Leave, Area::new(392.0, 7.0, 424.0, 39.0)));
            if b.at > 0 {
                list.push((Button::Turn(false), Area::around(24.0, BACK - 22.0, 16.0)));
            }
            if b.at + 1 < b.sheets {
                list.push((Button::Turn(true), Area::around(416.0, BACK - 22.0, 16.0)));
            }
        }
        Page::Going(n, closed, missed) => {
            if missed {
                let heads = Panes::going().heads(Tab::Going).into_iter();
                list.extend(
                    heads.filter(|(p, _)| *p != Pane::Now).map(|(p, a)| (Button::Pane(p), a)),
                );
            }
            if closed {
                let top = page.height() - CLOSED;
                list.push((Button::Reopen, Area::new(300.0, top, 420.0, top + 28.0)));
            }
            for i in 0..n {
                let top = 10.0 + ROW_HIGH * i as f32 + if missed { HEADS } else { 0.0 };
                list.push((Button::Going(i), Area::new(12.0, top, 380.0, top + 46.0)));
                list.push((Button::End(i), Area::new(384.0, top + 5.0, 420.0, top + 41.0)));
            }
        }
        Page::Chat(c) => {
            // the big one has what makes it smaller in its corner
            let (left, right) = if c.large { (Hub::OUT, Hub::OUT - 24.0) } else { (0.0, 0.0) };
            let at = |a: f32, b: f32| Area::new(a + right, 13.0, b + right, 49.0);
            list.push((Button::List, Area::new(10.0 - left, 13.0, 40.0 - left, 49.0)));
            list.push((Button::Forget, at(388.0, 424.0)));
            if c.window {
                list.push((Button::Window, at(350.0, 386.0)));
            }
            if c.pull {
                list.push((Button::Request, Area::new(256.0, 19.0, 388.0, 43.0)));
            }
            list.extend((0..c.replies).map(|i| (Button::Reply(i), c.reply(i))));
        }
        Page::Board(b) => list.extend(b.buttons()),
        Page::Hub(h) => list.extend(h.buttons()),
        Page::Inside(i) => list.extend(i.buttons()),
        Page::Agenda(a) => list.extend(a.buttons()),
        Page::Event(e) => list.extend(e.buttons()),
        Page::Slip(s) => list.extend(s.buttons()),
        Page::Shelf(count, panes) => {
            let heads = panes.heads(Tab::Shelf);
            let all = heads.first().map_or(Area::new(12.0, 11.0, 200.0, 35.0), |(_, a)| *a);
            let others = heads.into_iter().skip(1);
            list.extend(others.map(|(p, a)| (Button::Pane(p), a)));
            for i in 0..count {
                let left = 20.0 + 81.0 * i as f32;
                // the cross lies on top of its file, so it comes first
                list.push((Button::Remove(i), Area::new(left + 54., 44., left + 74., 64.)));
                list.push((Button::Tile(i), Area::new(left, 42.0, left + 76.0, 136.0)));
            }
            if count > 0 {
                list.push((Button::Clear, Area::new(362.0, 11.0, 424.0, 35.0)));
                list.push((Button::All, all));
            }
        }
        Page::Peek(others) => {
            list.push((Button::Before, Area::new(12.0, 10.0, 44.0, 42.0)));
            if others {
                list.push((Button::Turn(false), Area::new(358.0, 10.0, 390.0, 42.0)));
                list.push((Button::Turn(true), Area::new(392.0, 10.0, 424.0, 42.0)));
            }
            list.push((Button::Peeked, PEEK));
        }
        Page::Running { stopwatch, others } => {
            if others + 1 < timers::MOST {
                list.push((Button::Another, Area::new(190.0, 24.0, 230.0, 66.0)));
            }
            let first = if stopwatch { Button::Hold } else { Button::AddMinute };
            list.push((first, Area::new(240.0, 24.0, 330.0, 66.0)));
            list.push((Button::StopTimer, Area::new(342.0, 24.0, 420.0, 66.0)));
            for i in 0..others {
                let top = 84.0 + OTHER * i as f32;
                list.push((Button::Other(i), Area::new(12.0, top, 384.0, top + OTHER - 2.0)));
                list.push((Button::EndOther(i), Area::new(388.0, top, 424.0, top + OTHER - 2.0)));
            }
        }
        Page::Clock(presets, back) => {
            let left = if back { 48.0 } else { 20.0 };
            if back {
                list.push((Button::Before, Area::new(12.0, 21.0, 44.0, 53.0)));
            }
            list.push((Button::Field, Area::new(left, 18.0, 220.0, 56.0)));
            list.push((Button::Focus, Area::new(230.0, 18.0, 300.0, 56.0)));
            list.push((Button::Stopwatch, Area::new(310.0, 18.0, 420.0, 56.0)));
            let n = presets.clamp(1, PRESETS);
            let wide = (400.0 - 10.0 * (n - 1) as f32) / n as f32;
            for i in 0..presets.min(PRESETS) {
                let left = 20.0 + (wide + 10.0) * i as f32;
                list.push((Button::Preset(i), Area::new(left, 68.0, left + wide, 104.0)));
            }
        }
        Page::Weather(w) => {
            if w.others {
                list.push((Button::Turn(false), Area::new(358.0, 14.0, 390.0, 46.0)));
                list.push((Button::Turn(true), Area::new(392.0, 14.0, 424.0, 46.0)));
            }
            match w.knows {
                Knows::Weather => {
                    let y = page.height();
                    list.push((Button::Forecasts, Area::new(330.0, y - 22.0, 424.0, y - 3.0)));
                }
                Knows::Nowhere => {
                    list.push((Button::Town, Area::new(20.0, 80.0, 215.0, 118.0)));
                    list.push((Button::Allow, Area::new(225.0, 80.0, 420.0, 118.0)));
                }
                Knows::Looks | Knows::Nothing => {}
            }
        }
        Page::Busy(m) => list.push((Button::Tasks, m.tasks())),
        Page::Controls { volume, microphone, outputs, apps, .. } => {
            if volume {
                list.push((Button::Mute, Area::new(14.0, 18.0, 46.0, 46.0)));
            }
            let top = 16.0 + 36.0 * volume as u8 as f32;
            let wide = (400.0 + 8.0) / outputs.max(1) as f32;
            for i in 0..outputs {
                let left = 20.0 + wide * i as f32;
                let a = Area::new(left, top, left + wide - 8.0, top + 32.0);
                list.push((Button::Output(i), a));
            }
            for i in 0..apps {
                let y = page.app(i);
                list.push((Button::App(i), Area::new(14.0, y - 13.0, 140.0, y + 13.0)));
            }
            let (top, bottom) = (page.chips(), page.chips() + 42.0);
            if microphone {
                list.push((Button::Microphone, Area::new(20.0, top, 196.0, bottom)));
            }
            let left = if microphone { 204.0 } else { 20.0 };
            list.push((Button::Awake, Area::new(left, top, 370.0, bottom)));
            list.push((Button::Colour, Area::new(378.0, top, 420.0, bottom)));
        }
    }
    list
}

pub fn tracks(view: View) -> Vec<(Slider, Track)> {
    match view {
        View::Level(slider) => vec![(slider, Track { left: 50.0, right: 246.0, y: 23.0 })],
        View::Open(Page::Large(l)) => {
            let mut list = Vec::new();
            if l.length.is_some() {
                let (left, right) = (large::COVER.left, large::COVER.right);
                list.push((Slider::Progress, Track { left, right, y: 303.0 }));
            }
            if let Some(a) = area(view, Button::Mute) {
                let left = a.right + 4.0;
                list.push((Slider::Volume, Track { left, right: left + 62.0, y: a.middle().1 }));
            }
            list
        }
        View::Open(Page::Player(l)) => {
            let mut list = Vec::new();
            if l.length.is_some() {
                // the rest of its row is for the times
                let (left, right) = l.inset();
                let track = Track { left, right: WIDTH - right, y: 112.0 };
                list.push((Slider::Progress, track));
            }
            if l.volume {
                let (x, y) = (l.aside(), l.right().1);
                list.push((Slider::Volume, Track { left: 332.0 + x, right: 420.0 + x, y }));
            }
            list
        }
        View::Open(page @ Page::Controls { volume, light, apps, .. }) => {
            let track = |row: f32| Track { left: 56.0, right: 376.0, y: 32.0 + 36.0 * row };
            let mut list = Vec::new();
            if volume {
                list.push((Slider::Volume, track(0.0)));
            }
            if light {
                let t = track(volume as u8 as f32);
                list.push((Slider::Light, Track { y: t.y + page.outputs(), ..t }));
            }
            list.extend(
                (0..apps)
                    .map(|i| (Slider::App(i), Track { left: 150.0, right: 376.0, y: page.app(i) })),
            );
            list
        }
        View::Open(Page::Board(b)) => {
            (0..b.rows).filter_map(|i| Some((Slider::Voice(i), b.voice(i)?))).collect()
        }
        View::Guide(Step::Colours) => [Slider::Strength, Slider::Speed, Slider::Waves]
            .into_iter()
            .enumerate()
            .map(|(i, s)| (s, Track { left: 116.0, right: 414.0, y: 136.0 + 26.0 * i as f32 }))
            .collect(),
        _ => Vec::new(),
    }
}

/// What the arrows can go to: every button and bar, except for the tabs, which
/// have a key of their own.
pub fn stops(view: View) -> Vec<(Hit, Area)> {
    let bar = |t: Track| Area::new(t.left - 6.0, t.y - 11.0, t.right + 6.0, t.y + 11.0);
    let buttons = buttons(view).into_iter();
    let buttons = buttons.filter(|(b, _)| !matches!(b, Button::Tab(_) | Button::All));
    let mut list: Vec<_> = buttons.map(|(b, a)| (Hit::Button(b), a)).collect();
    list.extend(tracks(view).into_iter().map(|(s, t)| (Hit::Bar(s, 0.0), bar(t))));
    // as one reads
    list.sort_by_key(|(_, a)| ((a.middle().1 / 14.0) as i32, a.left as i32));
    list
}

pub fn area(view: View, button: Button) -> Option<Area> {
    buttons(view).into_iter().find(|(b, _)| *b == button).map(|(_, a)| a)
}

pub fn track(view: View, slider: Slider) -> Option<Track> {
    tracks(view).into_iter().find(|(s, _)| *s == slider).map(|(_, t)| t)
}

pub fn hit(view: View, x: f32, y: f32) -> Option<Hit> {
    let on = |t: &Track| (t.left - 6.0..=t.right + 6.0).contains(&x) && (y - t.y).abs() <= 12.0;
    if let Some((slider, t)) = tracks(view).into_iter().find(|(_, t)| on(t)) {
        return Some(Hit::Bar(slider, t.along(x)));
    }
    let list = buttons(view);
    // right on it first, then close enough
    [0.0, 4.0]
        .into_iter()
        .find_map(|spare| list.iter().find(|(_, a)| a.holds(x, y, spare)))
        .map(|(b, _)| Hit::Button(*b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_fills_the_big_island() {
        for high in [78.0, 142.0, 262.0, PAGE] {
            let f = Fit::of(high);
            let a = f.place(Area::new(0.0, 0.0, WIDTH, high));
            assert!(a.left >= 27.9 && a.right <= large::WIDE - 27.9 && a.top >= 0.0, "{a:?}");
            assert!((a.middle().0 - large::WIDE / 2.0).abs() < 0.01);
            assert!((a.middle().1 - large::HIGH / 2.0).abs() < 0.01);
            let (x, y) = f.back(a.right, a.bottom);
            assert!((x - WIDTH).abs() < 0.01 && (y - high).abs() < 0.01);
            assert!(f.zoom > 1.2 && SMALLER.left > a.right - 9.0);
        }
    }

    #[test]
    fn what_is_off_leaves_no_trace() {
        let all = Layout::new(Some(200.0), true, Extras::default());
        let none = Layout::new(Some(200.0), true, Extras::NONE);
        assert_eq!((none.length, none.volume), (None, false));
        // nothing to like either
        assert_eq!(area(View::Open(Page::Player(all)), Button::Like), None);
        let (all, none) = (Layout { heart: true, ..all }, Layout { heart: true, ..none });
        let (all, none) = (View::Open(Page::Player(all)), View::Open(Page::Player(none)));
        for b in [Button::Genius, Button::Shuffle, Button::Repeat, Button::Mute, Button::Like] {
            assert!(area(all, b).is_some() && area(none, b).is_none(), "{b:?}");
        }
        assert!(area(none, Button::Toggle).is_some() && tracks(none).is_empty());
    }

    #[test]
    fn everything_on_the_small_island_has_its_place() {
        let small = |things, wide| Small { things, wide, ..Small::default() };
        // what's called out takes room from the line, and nothing else
        let plain = small([Thing::Cover, Thing::Words, Thing::Bars], 340.0);
        let ([cover, words, bars], [_, less, more]) =
            (plain.spans(), Small { calls: 1.0, ..plain }.spans());
        assert_eq!((bars.1, words.0, cover.0), (more.1, less.0, 8.0));
        assert!(more.1 - more.0 > 79.0 && less.1 < more.0 && less.1 - less.0 > 150.0);
        // a wider one gives more to both
        let long = |s: (f32, f32)| s.1 - s.0;
        let called = |wide, letters| {
            let small = [Thing::Cover, Thing::Words, Thing::Bars];
            Small::new(&Settings { small, wide, ..Settings::default() }, true, Some((1.0, letters)))
                .spans()
        };
        let (narrow, wider) = (called(340.0, 40), called(600.0, 40));
        assert!(long(wider[1]) > long(narrow[1]) + 150.0);
        assert!(long(wider[2]) > long(narrow[2]) + 80.0);
        assert_eq!(long(called(600.0, 4)[2]), 52.0);
        // without bars it's all for the words until something is called out
        let none = Small { bars: false, ..plain };
        assert!((none.spans()[1].1 - 326.0).abs() < 0.01);
        let (half, all) = (Small { calls: 0.5, ..none }, Small { calls: 1.0, ..none });
        assert!(half.spans()[1].1 < none.spans()[1].1 && half.spans()[1].1 > less.1);
        assert_eq!(all.spans(), Small { calls: 1.0, ..plain }.spans());
        // as it always was
        assert_eq!(Small::default().spans(), [(8.0, 36.0), (46.0, 217.0), (229.0, 256.0)]);
        let none = [Thing::Cover, Thing::Title, Thing::Nothing];
        assert_eq!(small(none, 270.0).spans()[1], (46.0, 256.0));
        for a in Thing::ALL.iter().copied() {
            for b in Thing::ALL.iter().copied() {
                for c in Thing::ALL.iter().copied() {
                    let s = small([a, b, c], 300.0);
                    let there =
                        s.things.iter().zip(s.spans()).filter(|(t, _)| **t != Thing::Nothing);
                    let there: Vec<_> = there.map(|(_, span)| span).collect();
                    assert!(there.iter().all(|(l, r)| *l >= 8.0 && *r <= 292.01 && r - l > 26.0));
                    assert!(there.windows(2).all(|w| w[1].0 >= w[0].1 + 9.9), "{s:?} {there:?}");
                }
            }
        }
        // with room for what isn't there, each of the three can be clicked
        for (i, all) in (0..343).map(|i| (i, [i / 49, i / 7 % 7, i % 7].map(|t| Thing::ALL[t]))) {
            let spans = Small { holes: true, ..small(all, 270.0) }.spans();
            assert!(spans[0].0 >= 8.0 && spans[2].1 <= 262.01, "{i} {all:?} {spans:?}");
            assert!(spans.iter().all(|s| long(*s) > 26.0), "{all:?} {spans:?}");
            assert!(spans.windows(2).all(|w| w[1].0 >= w[0].1 + 9.9), "{all:?} {spans:?}");
        }
        // a song without words shows what it's called
        let words = |small| Settings { small, ..Settings::default() };
        let s = words([Thing::Cover, Thing::Words, Thing::Bars]);
        assert_eq!(Small::new(&s, true, None).things[1], Thing::Words);
        assert_eq!(Small::new(&s, false, None).things[1], Thing::Title);
        let s = words([Thing::Words, Thing::Cover, Thing::Title]);
        assert_eq!(Small::new(&s, false, None).things[0], Thing::Nothing);
    }

    #[test]
    fn nothing_in_the_player_overlaps() {
        for (corner, hand) in
            [(Spot::Words, Hand::Left), (Spot::Words, Hand::Right), (Spot::Bars, Hand::Right)]
        {
            let l = Layout { words: true, volume: true, corner, hand, ..Layout::default() };
            let ((a, b), (c, d), cover) = (l.names(), l.beside(), l.cover());
            assert!(b - a > 100.0 && c > b && d - c >= 110.0);
            assert!(d <= cover || a >= cover + 72.0 && d <= WIDTH - 20.0);
        }
    }

    fn views() -> Vec<View> {
        let mut list = vec![View::Rang];
        for on in [false, true] {
            for length in [None, Some(200.0), Some(9000.0)] {
                for extras in [Extras::default(), Extras::NONE] {
                    for (corner, foot, hand, times) in [
                        (Spot::Bars, Spot::Words, Hand::Left, Times::Length),
                        (Spot::Words, Spot::Bars, Hand::Right, Times::Until),
                        (Spot::Bars, Spot::Nothing, Hand::Left, Times::Nothing),
                    ] {
                        let volume = on;
                        let (words, heart) = (on, on);
                        let l = Layout {
                            length,
                            volume,
                            extras,
                            words,
                            heart,
                            corner,
                            foot,
                            hand,
                            times,
                        };
                        list.push(View::Open(Page::Player(l)));
                        list.push(View::Open(Page::Large(l)));
                    }
                }
            }
            for (light, gadgets, apps) in [(false, true, 0), (true, false, 1), (true, true, APPS)] {
                for outputs in [0, 2, 3] {
                    let microphone = on;
                    let page =
                        Page::Controls { volume: on, light, outputs, apps, microphone, gadgets };
                    list.push(View::Open(page));
                }
            }
            list.extend(
                (0..timers::MOST).map(|others| View::Open(Page::Running { stopwatch: on, others })),
            );
        }
        list.extend(Step::ALL.map(View::Guide));
        for (lines, answers) in [(0, 1), (1, 2), (3, 3), (LINES, 4), (LINES, 5)] {
            list.extend([false, true].map(|below| View::Asks(Asking { lines, answers, below })));
        }
        for (lines, large, items) in [(0, false, 0), (1, true, 2), (1, false, 4), (12, false, 1)] {
            list.push(View::Quick(Quick { lines, large, items }));
        }
        list.push(View::Open(Page::Nothing));
        for (style, large) in [(0, false), (0, true), (1, false), (1, true)] {
            let style = settings::Gauges::ALL[style];
            list.push(View::Open(Page::Busy(Monitor { style, large })));
        }
        let song = Tile { card: Card::Song, wide: true };
        list.push(View::Open(Page::Home(Cards::new(&[song], |_| false, true))));
        let eight = &Card::ALL[1..=TILES];
        let eight: Vec<_> = eight.iter().copied().map(Tile::of).collect();
        list.push(View::Open(Page::Home(Cards::new(&eight, |_| false, true))));
        let four = [Card::Time, Card::Song, Card::Shelf, Card::Going].map(Tile::of);
        list.push(View::Open(Page::Home(Cards::new(&four, |_| false, true))));
        for missed in [false, true] {
            list.extend((0..=GOING).map(|n| View::Open(Page::Going(n, n % 2 == 0, missed))));
        }
        for (asked, answer, steps) in [(0, 0, 0), (1, 0, 3), (ASKED, ANSWERED, 0)] {
            let (files, window) = (asked > 0, answer == 0);
            let chat = Chat { asked, answer, steps, files, window, ..Chat::default() };
            list.push(View::Open(Page::Chat(chat)));
            for (replies, across) in [(1, 1), (2, 2), (3, 2), (4, 4), (4, 1)] {
                let answer = answer.min(BRIEF);
                let chat = Chat { asks: ASKS, answer, replies, across, ..chat };
                list.push(View::Open(Page::Chat(chat)));
                let chat = Chat { files: false, large: true, pull: true, ..chat };
                list.push(View::Open(Page::Chat(chat)));
            }
        }
        let all = Pane::SHELF.iter().fold(Panes::default(), |all, p| all.with(*p, true));
        for panes in [Panes::default(), all] {
            list.extend((0..=SHOWN).map(|n| View::Open(Page::Shelf(n, panes))));
        }
        list.extend([true, false].map(|others| View::Open(Page::Peek(others))));
        for pane in [Pane::Notes, Pane::Copied, Pane::Loads, Pane::Songs, Pane::Missed] {
            use End::{Nothing, Plays, Sign, Two, Voice, Word};
            let mixed = [Voice, Plays, Voice, Nothing, Voice];
            for ends in [[Nothing; 5], [Sign; 5], [Word; 5], [Two; 5], mixed] {
                let records = ends == mixed;
                let board = |rows| Board { pane, panes: all, rows, ends, records };
                list.extend((0..=pane.row().1).map(|n| View::Open(Page::Board(board(n)))));
            }
        }
        for (at, sheets) in [(0, 0), (0, 10), (4, 10), (9, 10)] {
            list.extend(
                [true, false].map(|month| View::Open(Page::Wrap(Back { at, sheets, month }))),
            );
        }
        for (repos, large) in [(0, false), (1, false), (Hub::REPOS, true)] {
            let most = if repos > 0 { Hub::most(large) } else { 0 };
            let branches = if large { Hub::BRANCHES } else { 0 };
            let hub = |rows| Hub { rows, repos, large, branches, version: large };
            list.extend((0..=most).map(|n| View::Open(Page::Hub(hub(n)))));
        }
        use Inner::{Code, Commits, Files, Person, Steps, Waits, Words};
        for inner in [Waits, Commits, Files, Code, Words, Steps, Person] {
            for (large, panel) in [
                (false, Panel::None),
                (true, Panel::None),
                (true, Panel::Open),
                (true, Panel::Folded),
            ] {
                let is_small = matches!(inner, Words | Person);
                if is_small && large || inner == Code && large && panel != Panel::Open {
                    continue;
                }
                let all = inner != Person;
                let most = Inside::most(inner, large);
                let acts = if matches!(inner, Commits | Steps) { 2 } else { 0 };
                let page = |rows| Inside {
                    inner,
                    large,
                    rows,
                    folders: 5,
                    faces: if inner == Inner::Commits { 7 } else { 0 },
                    person: all,
                    checks: all,
                    acts: 0,
                    panel,
                };
                list.extend((0..=most).map(|n| View::Open(Page::Inside(page(n)))));
                let most = most - Inside::less(inner, large);
                for acts in 1..=acts {
                    let page = |n| View::Open(Page::Inside(Inside { acts, ..page(n) }));
                    list.extend((0..=most).map(page));
                }
            }
        }
        for lines in 0..=crate::program::slips::LINES {
            for (others, link) in [(false, false), (true, false), (true, true)] {
                list.push(View::Open(Page::Slip(Slip { lines, others, link })));
            }
        }
        for chart in [Chart::None, Chart::Off, Chart::Shown] {
            for (large, on) in [(false, false), (false, true), (true, false), (true, true)] {
                for sight in Sight::ALL.iter().copied() {
                    let calendars = if on { crate::day::calendar::CALENDARS + 1 } else { 0 };
                    let page = Agenda {
                        sight,
                        large,
                        joins: if on { 0b101 } else { 0 },
                        calendars: if large { calendars } else { 0 },
                        weeks: if on { 6 } else { 4 },
                        writes: on,
                        focus: !on,
                        away: on,
                        chart,
                        ..Agenda::default()
                    };
                    let rows = [0, 1, page.most()];
                    list.extend(rows.map(|rows| View::Open(Page::Agenda(Agenda { rows, ..page }))));
                }
                let (people, _) = Event::most(large);
                for place in [false, true] {
                    let people = if on { people } else { 0 };
                    let chart = if place { chart } else { Chart::None };
                    let page = Event {
                        large,
                        joins: on,
                        own: on,
                        changes: on || place,
                        here: on,
                        place,
                        chart,
                        people,
                        notes: 0,
                    };
                    let rows = [0, page.fits()];
                    list.extend(rows.map(|notes| View::Open(Page::Event(Event { notes, ..page }))));
                }
            }
        }
        list.extend([true, false].map(|joins| View::Call(210.0, joins)));
        list.extend((0..=PRESETS).map(|n| View::Open(Page::Clock(n, n % 2 == 0))));
        for knows in [Knows::Looks, Knows::Weather, Knows::Nowhere, Knows::Nothing] {
            for (others, outside) in [(false, false), (false, true), (true, false), (true, true)] {
                list.push(View::Open(Page::Weather(Weather { others, outside, knows })));
            }
        }
        list
    }

    #[test]
    fn a_click_in_the_middle_lands_on_it() {
        for view in views() {
            for (b, a) in buttons(view) {
                let (x, y) = a.middle();
                assert_eq!(hit(view, x, y), Some(Hit::Button(b)), "{view:?}");
            }
        }
    }

    #[test]
    fn the_overview_only_has_cards_with_something_on_them() {
        use Card::{Batteries, Going, Shelf, Song, Time, Weather};
        let list = |wanted: &[Card], weather: bool| {
            let wanted: Vec<_> = wanted.iter().copied().map(Tile::of).collect();
            Cards::new(&wanted, |c| c == Card::Weather && !weather, false)
                .all()
                .map(|(_, c)| c)
                .collect::<Vec<_>>()
        };
        let usual = settings::CARDS.map(|t| t.card);
        assert_eq!(list(&usual, true), [Time, Weather]);
        assert_eq!(list(&usual, false), [Time, Song]);
        assert_eq!(list(&[Weather, Song], false), [Song]);
        assert_eq!(list(&[], true), [Time]);
        // a wide one doesn't tear apart those around it
        let tile = |card| Tile { card, wide: card == Shelf };
        let all = [Time, Shelf, Song, Going, Batteries].map(tile);
        let all = Cards::new(&all, |_| false, false);
        let [a, wide, b, c, d] = [0, 1, 2, 3, 4].map(|i| all.place(i));
        assert!(a.top == b.top && a.right < b.left && wide.top > a.bottom);
        assert!(
            c.top == d.top && c.top > wide.bottom && (wide.left, wide.right) == (a.left, b.right)
        );
        // the odd one out has a line for itself
        let three = Cards::new(&[Time, Song, Going].map(Tile::of), |_| false, true);
        let [a, b, c] = [0, 1, 2].map(|i| three.place(i));
        assert!(a.right < b.left && a.top == b.top && c.top > a.bottom);
        assert_eq!((c.left, c.right), (a.left, b.right));
        assert_eq!(three.get(3), None);
        // the song can be paused from there
        let view = View::Open(Page::Home(three));
        assert_eq!(hit(view, b.right - 28.0, b.middle().1), Some(Hit::Button(Button::Toggle)));
        assert_eq!(hit(view, b.left + 30.0, b.middle().1), Some(Hit::Button(Button::Card(1))));
    }

    #[test]
    fn a_card_goes_where_it_is_carried() {
        use Card::{Going, Shelf, Song, Time};
        let all = [Time, Song, Going, Shelf].map(|card| Tile { card, wide: card == Going });
        let shown = |all: &[Tile]| Cards::new(all, |_| false, false);
        let to = |card, at| {
            let all = carried(&all, card, at, shown)?;
            Some(all.iter().map(|t| t.card).collect::<Vec<_>>())
        };
        let rows = [0, 2, 3].map(|i| shown(&all).place(i).middle().1);
        assert_eq!(to(Time, (60.0, rows[0])), None);
        assert_eq!(to(Time, (WIDTH - 60.0, rows[0])), Some(vec![Song, Time, Going, Shelf]));
        assert_eq!(to(Going, (60.0, rows[0])), Some(vec![Going, Time, Song, Shelf]));
        // between two cards, or below all of them, nothing moves
        assert_eq!(to(Time, (WIDTH / 2.0, rows[0])), None);
        assert_eq!(to(Time, (60.0, 900.0)), None);
        // and it stays where it got to
        for card in [Time, Song, Going, Shelf] {
            for (x, y) in rows.iter().flat_map(|y| [(60.0, *y), (WIDTH - 60.0, *y)]) {
                let Some(new) = carried(&all, card, (x, y), shown) else { continue };
                assert_eq!(carried(&new, card, (x, y), shown), None);
            }
        }
    }

    #[test]
    fn the_weather_has_a_tab_for_those_who_want_it() {
        let view = View::Open(Page::Nothing);
        let x = |t| area(view, Button::Tab(t)).map(|a| a.middle().0);
        let also = |more: &[Tab]| Tab::with(|t| t.is_usual() || more.contains(&t));
        assert_eq!((x(Tab::Shelf), x(Tab::Weather)), (Some(WIDTH / 2.0), None));
        assert_eq!(Tab::Busy.beside(1), None);
        also(&[Tab::Calendar]);
        assert_eq!((Tab::Calendar.at(), x(Tab::Weather)), (7, None));
        assert_eq!(Tab::Busy.beside(1), Some(Tab::Calendar));
        everything_fits_on_its_page();
        // one that isn't used leaves its place
        Tab::with(|t| t.is_usual() && t != Tab::Clock || t == Tab::Weather);
        assert_eq!((Tab::Shelf.beside(1), x(Tab::Clock)), (Some(Tab::Controls), None));
        assert_eq!((Tab::count(), Tab::first(6.0)), (7, 0.0));
        everything_fits_on_its_page();
        Tab::with(Tab::is_usual);
    }

    #[test]
    fn everything_about_the_pc_has_its_place() {
        for (style, large) in [(0, false), (0, true), (1, false), (1, true)] {
            let m = Monitor { style: settings::Gauges::ALL[style], large };
            let [memory, disk, net] = m.others();
            let mut all = vec![m.processor(), memory, net, m.apps()];
            all.extend((memory != disk).then_some(disk));
            for (i, a) in all.iter().enumerate() {
                assert!(a.top >= 8.0 && a.bottom <= m.height() - 8.0, "{m:?} {a:?}");
                let apart = |b: &Area| {
                    a.right <= b.left || b.right <= a.left || a.bottom <= b.top || b.bottom <= a.top
                };
                assert!(all[i + 1..].iter().all(apart), "{m:?} {a:?}");
            }
            assert!(m.count() <= crate::pc::load::APPS);
            assert!(m.app(m.count() - 1).bottom <= m.apps().bottom, "{m:?}");
        }
    }

    #[test]
    fn a_long_chat_fits_on_the_big_island() {
        let offer = |n: usize| Offer {
            answers: vec!["Yes, and then push all of it".into(); n],
            there: true,
            ..Offer::default()
        };
        for (plan, changes, steps) in [(0, 0, 0), (3, 1, 2), (24, 24, 24), (0, 9, 24), (24, 0, 0)] {
            for (answer, answers) in [(0, 0), (0, 4), (40, 0), (40, 1), (40, 4)] {
                let turn = TurnFace {
                    plan: vec![Default::default(); plan],
                    changes: vec![Default::default(); changes],
                    steps: vec![Default::default(); steps],
                    offer: (answers > 0).then(|| offer(answers)),
                    ..TurnFace::default()
                };
                let asks = if answers > 0 { ASKS } else { 0 };
                let c = Chat::of(&turn, [3, answer, asks], true, true, true);
                assert!(c.end() <= Chat::END, "{c:?}");
                let last = c.lists()[2] + if c.beside > 0 { HEAD } else { -Chat::APART };
                assert!(last + LISTED * c.beside as f32 <= Chat::END, "{c:?}");
                assert!(c.changes >= changes.min(3) && c.plan >= plan.min(6), "{c:?}");
                assert_eq!((c.answer > 0, c.steps > 0), (answer > 0, answer == 0 && steps > 0));
                assert_eq!(c.height(), large::HIGH);
            }
        }
    }

    #[test]
    fn more_tabs_than_fit_move_along() {
        Tab::with(|_| true);
        let list = |open| {
            let some = Tab::all().filter_map(|t| Some((t, tab(t, open, 100.0)?)));
            some.collect::<Vec<_>>()
        };
        for open in Tab::ALL {
            let all = list(open);
            assert!(all.iter().any(|(t, a)| *t == open && a.right - a.left > 40.0));
            assert!(all.iter().all(|(_, a)| a.left >= 14.0 && a.right <= WIDTH - 14.0));
            assert!(all.windows(2).all(|w| w[0].1.right <= w[1].1.left));
        }
        // an arrow only where there's more
        let ends = |open| (list(open)[0].0, list(open).last().unwrap().0, list(open).len());
        assert_eq!(ends(Tab::Home), (Tab::Home, Tab::Weather, SIGHT + 1));
        assert_eq!(ends(Tab::Clock), (Tab::Home, Tab::Calendar, SIGHT + 2));
        assert_eq!(ends(Tab::Yours), (Tab::Shelf, Tab::Yours, SIGHT + 1));
        assert_eq!(
            (Tab::seen(7.0, 0.0), Tab::seen(6.0, 0.0), Tab::seen(0.0, 3.5)),
            (0.0, 1.0, 0.5)
        );
        everything_fits_on_its_page();
        a_click_in_the_middle_lands_on_it();
        Tab::with(Tab::is_usual);
    }

    #[test]
    fn everything_fits_on_its_page() {
        for view in views() {
            let (width, height) = match view {
                View::Open(page @ Page::Large(_)) => (page.width(), page.height()),
                View::Open(page) => (WIDTH, page.height() + TABS),
                View::Guide(step) => (WIDTH, step.height()),
                View::Asks(asking) => (WIDTH, asks_height(asking)),
                View::Quick(q) => (WIDTH, q.height()),
                _ => (350.0, 92.0),
            };
            let list = buttons(view);
            let big = matches!(
                view,
                View::Open(
                    Page::Hub(Hub { large: true, .. })
                        | Page::Inside(Inside { large: true, .. })
                        | Page::Agenda(Agenda { large: true, .. })
                        | Page::Event(Event { large: true, .. })
                        | Page::Busy(Monitor { large: true, .. })
                        | Page::Chat(Chat { large: true, .. })
                )
            );
            let out = if big { Hub::OUT } else { 0.0 };
            for (b, a) in &list {
                let inside =
                    a.left >= -out && a.right <= width + out && a.top >= 0.0 && a.bottom <= height;
                assert!(inside && a.left < a.right && a.top < a.bottom, "{b:?} {view:?}");
                for (other, o) in &list {
                    let cross = matches!((b, other), (Button::Remove(i), Button::Tile(j)) if i == j)
                        || matches!((other, b), (Button::Remove(i), Button::Tile(j)) if i == j)
                        || matches!((b, other), (Button::Face(i), Button::Row(j)) if i == j)
                        || matches!((other, b), (Button::Face(i), Button::Row(j)) if i == j)
                        || matches!((b, other), (Button::Site | Button::Place, Button::Chart))
                        || matches!((other, b), (Button::Site | Button::Place, Button::Chart))
                        || matches!((b, other), (Button::Toggle, Button::Card(_)))
                        || matches!((other, b), (Button::Toggle, Button::Card(_)));
                    let apart = a.right <= o.left
                        || o.right <= a.left
                        || a.bottom <= o.top
                        || o.bottom <= a.top;
                    assert!(b == other || cross || apart, "{b:?} on {other:?} in {view:?}");
                }
            }
        }
    }

    #[test]
    fn a_day_has_room_next_to_the_calendars() {
        let page = Agenda { large: true, calendars: 9, writes: true, ..Agenda::default() };
        assert!(page.most() >= 3);
        assert!(page.row(page.most() - 1).bottom <= page.calendar(0).top);
        assert!(Agenda { calendars: 0, writes: false, ..page }.most() >= 7);
        let event = Event { large: true, place: true, people: 6, ..Event::default() };
        assert!(event.fits() >= 6 && Event { people: 0, ..event }.fits() >= 14);
        for s in Sight::ALL {
            assert_eq!(Sight::read(s.word()), Some(*s));
        }
    }

    #[test]
    fn code_has_room() {
        let page = |inner, large, rows| Inside { inner, large, rows, ..Inside::default() };
        for rows in 1..=Inside::most(Inner::Code, false) {
            let (a, fits) = page(Inner::Code, false, rows).lines().unwrap();
            assert!(
                fits == rows && a.bottom < Page::Inside(page(Inner::Code, false, rows)).height()
            );
        }
        let big = page(Inner::Files, true, 12);
        let (code, fits) = big.lines().unwrap();
        assert!(fits >= 16 && big.row(0).right < code.left && code.bottom < large::HIGH);
        assert_eq!(page(Inner::Files, false, 4).lines(), None);
        // next to the pull request the code is where its files were, until that's folded
        let open = Inside { panel: Panel::Open, ..big };
        assert_eq!(open.lines(), None);
        let (code, _) = Inside { inner: Inner::Code, ..open }.lines().unwrap();
        assert!(code.right < Inside::PANEL.left && open.talk().unwrap().left > code.right);
        let folded = Inside { panel: Panel::Folded, ..big };
        assert!(folded.lines().unwrap().0.right < Inside::STRIP.left && folded.talk().is_none());
        // a folder is nothing to click on
        let view = View::Open(Page::Inside(Inside { folders: 1, ..big }));
        assert!(area(view, Button::Row(0)).is_none() && area(view, Button::Row(1)).is_some());
    }

    #[test]
    fn a_picture_of_someone_is_apart_from_their_commit() {
        let page = Inside { inner: Inner::Commits, rows: 2, faces: 0b01, ..Inside::default() };
        let view = View::Open(Page::Inside(page));
        let at = |i, x| hit(view, page.row(i).left + x, page.row(i).middle().1);
        assert_eq!(at(0, 24.0), Some(Hit::Button(Button::Face(0))));
        assert_eq!(at(0, 60.0), Some(Hit::Button(Button::Row(0))));
        // nobody to look at
        assert_eq!(at(1, 24.0), Some(Hit::Button(Button::Row(1))));
    }

    #[test]
    fn each_app_has_a_bar_and_a_button() {
        let (volume, light, microphone, gadgets) = (true, true, true, true);
        let page = Page::Controls { volume, light, outputs: 2, apps: 3, microphone, gadgets };
        let v = View::Open(page);
        assert_eq!(hit(v, 300.0, 68.0), Some(Hit::Button(Button::Output(1))));
        for i in 0..3 {
            let t = track(v, Slider::App(i)).unwrap();
            assert_eq!(hit(v, 263.0, t.y), Some(Hit::Bar(Slider::App(i), 0.5)));
            assert_eq!(hit(v, 30.0, t.y), Some(Hit::Button(Button::App(i))));
        }
        assert_eq!(track(v, Slider::App(3)), None);
    }

    #[test]
    fn a_bar_runs_from_end_to_end() {
        let v = View::Open(Page::Player(Layout::new(Some(200.0), true, Extras::default())));
        assert_eq!(hit(v, 60.0, 112.0), Some(Hit::Bar(Slider::Progress, 0.0)));
        assert_eq!(hit(v, 220.0, 105.0), Some(Hit::Bar(Slider::Progress, 0.5)));
        assert_eq!(hit(v, 384.0, 112.0), Some(Hit::Bar(Slider::Progress, 1.0)));
        assert_eq!(hit(v, 376.0, 79.0), Some(Hit::Bar(Slider::Volume, 0.5)));
        assert_eq!(track(v, Slider::Progress).unwrap().along(-500.0), 0.0);
        assert_eq!(track(v, Slider::Light), None);
        let level = View::Level(Slider::Light);
        assert_eq!(hit(level, 148.0, 23.0), Some(Hit::Bar(Slider::Light, 0.5)));
        assert_eq!(hit(level, 20.0, 23.0), None);
        assert_eq!(hit(View::Rest, 50.0, 6.0), None);
    }
}
