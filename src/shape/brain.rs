//! Decides which pose the island wants, from where the pointer is and what was
//! clicked. Time is passed in as seconds, so tests don't have to wait.

use crate::setup::settings::{Edge, Look, Pair, Tabs, Thing};
use crate::shape::large;
use crate::shape::motion::{Art, Pose, Side};
use crate::shape::places::{
    self, Agenda, BARE, Back, Board, Cards, Chat, Event, HINT, Hub, Inside, Layout, Monitor, Page,
    Panes, Quick, Slider, Slip, Small, Stats, Step, TABS, Tab, WIDTH, Weather,
};

/// The pointer starts to matter this close.
pub const REACH: f32 = 140.0;
/// How wide the island is for the time.
pub const IDLE: f32 = 142.0;
/// How wide the second island is, unless there's a name on it.
pub const SIDE: f32 = 96.0;
/// The weather alone, and what it adds beside the time.
pub const SKY: f32 = 92.0;
pub const MORE: f32 = 62.0;
/// How high a small island beside the bare lip is, and how wide one with a sign.
pub const LIP: f32 = 34.0;
pub const SIGN: f32 = 46.0;
/// The same for a timer.
pub const TIMER: f32 = 124.0;
/// A slip off the open island gets this long to come back...
const STRAY: f64 = 0.42;
/// ...and this long when it's clearly heading somewhere else.
const GONE: f64 = 0.22;
const FAR: f32 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    /// The thin lip.
    Rest,
    /// The time or the weather instead of the lip, this wide.
    Idle(f32),
    /// Cover, title and dancing bars.
    Song,
    Timer,
    /// The volume or the brightness, for a moment.
    Level(Slider),
    /// A few words, for a moment, this wide.
    Note(f32),
    /// The time is up.
    Rang,
    /// What another program is busy with, this wide.
    Task(f32),
    /// A call, this wide, with a button for the microphone, or to join one.
    Call(f32, bool),
    /// It asks something.
    Asks(Asking),
    /// Something to type into, wherever someone is.
    Quick(Quick),
    Open(Page),
    /// The first run.
    Guide(Step),
}

impl View {
    pub const COUNT: usize = 33;

    /// Each kind of view has a number, whatever is in it.
    pub fn slot(self) -> usize {
        match self {
            Self::Rest => 0,
            Self::Song => 1,
            Self::Timer => 2,
            Self::Level(_) => 3,
            Self::Note(_) => 4,
            Self::Rang => 5,
            Self::Open(Page::Player(_)) => 6,
            Self::Open(Page::Nothing) => 7,
            Self::Open(Page::Shelf(..)) => 8,
            Self::Open(Page::Running { .. }) => 9,
            Self::Open(Page::Clock(..)) => 10,
            Self::Open(Page::Controls { .. }) => 11,
            Self::Open(Page::Going(..)) => 12,
            Self::Guide(_) => 13,
            Self::Task(_) => 14,
            Self::Asks(_) => 15,
            Self::Open(Page::Chat(_)) => 16,
            Self::Idle(_) => 17,
            Self::Open(Page::Stats(_)) => 18,
            Self::Open(Page::Weather(_)) => 19,
            Self::Open(Page::Home(_)) => 20,
            Self::Open(Page::Large(_)) => 21,
            Self::Open(Page::Board(_)) => 22,
            Self::Open(Page::Wrap(_)) => 25,
            Self::Open(Page::Hub(_)) => 26,
            Self::Open(Page::Inside(_)) => 27,
            Self::Open(Page::Agenda(_)) => 28,
            Self::Open(Page::Event(_)) => 29,
            Self::Open(Page::Busy(_)) => 30,
            Self::Open(Page::Peek(_)) => 31,
            Self::Open(Page::Slip(_)) => 32,
            Self::Call(..) => 23,
            Self::Quick(_) => 24,
        }
    }

    pub fn tab(self) -> Option<Tab> {
        if let Self::Open(page) = self { Some(page.tab()) } else { None }
    }
}

/// The size of a question: how many lines its details take, and how many
/// answers there are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asking {
    /// The answers are below each other, as they're too long to be side by side.
    pub below: bool,
    pub lines: usize,
    pub answers: usize,
}

/// Something that shows for a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Notice {
    Level(Slider),
    /// As wide as its words need.
    Note(f32),
}

/// How large an open page is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Big {
    /// As large as it has to be.
    #[default]
    No,
    /// Opened from the big player, whose shape it takes over.
    Player,
    /// The whole island is, whatever page is open.
    Island,
}

/// What's in the middle while the island is closed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Main {
    Song,
    Timer,
    /// What another program is busy with, this wide.
    Task(f32),
    /// The same for a call, or one that can be joined.
    Call(f32, bool),
}

/// Everything that wants a place on the island.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Signals {
    /// There is a song to control.
    pub player: Option<Layout>,
    /// On its page, someone wants the big one.
    pub large: bool,
    pub main: Option<Main>,
    /// How many of the things going on are in sight on their page.
    pub going: usize,
    /// A chat that was closed can be brought back.
    pub closed: bool,
    /// Someone missed something, and the list with that if they look at it.
    pub misses: bool,
    pub missed: Option<Board>,
    /// One of them is looked at more closely.
    pub chat: Option<Chat>,
    /// Someone looks at what's known about a song.
    pub stats: Option<Stats>,
    /// There's a timer, and whether it's a stopwatch.
    pub timer: Option<bool>,
    /// How many others there are, and whether someone is about to add one.
    pub timers: usize,
    pub adds: bool,
    /// The timer is ringing.
    pub rang: bool,
    pub notice: Option<Notice>,
    pub guide: Option<Step>,
    pub asks: Option<Asking>,
    pub quick: Option<Quick>,
    /// Files in sight on the shelf.
    pub shelf: usize,
    /// The list that's on that page instead of files, and what else there is.
    pub board: Option<Board>,
    pub panes: Panes,
    /// A file is looked at more closely, and whether there are others.
    pub peek: Option<bool>,
    /// What was listened to, instead of the player.
    pub week: Option<Board>,
    pub wrap: Option<Back>,
    pub agenda: Agenda,
    pub monitor: Monitor,
    /// Something in the calendar is looked at more closely.
    pub event: Option<Event>,
    /// Something is being dragged onto the island.
    pub dropping: bool,
    /// Timers to choose from.
    pub presets: usize,
    pub light: bool,
    pub volume: bool,
    /// To play sound on, if there's a choice.
    pub outputs: usize,
    /// With a volume of their own.
    pub apps: usize,
    pub microphone: bool,
    pub gadgets: bool,
    /// The time or the weather shows while nothing else does, this wide.
    pub idle: Option<f32>,
    pub weather: Weather,
    pub hub: Hub,
    /// Something on it is looked at more closely.
    pub inside: Option<Inside>,
    /// The overview, and whether it's what opens whatever is going on.
    pub cards: Cards,
    /// The card of a script.
    pub slip: Slip,
    pub home: bool,
}

impl Signals {
    fn page(self, tab: Tab) -> Page {
        match tab {
            Tab::Music if let Some(s) = self.stats => Page::Stats(s),
            Tab::Music if let Some(b) = self.wrap => Page::Wrap(b),
            Tab::Music if let Some(b) = self.week => Page::Board(b),
            Tab::Music if self.large => self.player.map_or(Page::Nothing, Page::Large),
            Tab::Music => self.player.map_or(Page::Nothing, Page::Player),
            Tab::Home => Page::Home(self.cards),
            Tab::Going if let Some(c) = self.chat => Page::Chat(c),
            Tab::Going if let Some(b) = self.missed => Page::Board(b),
            Tab::Going => Page::Going(self.going, self.closed, self.misses),
            Tab::Shelf if let Some(others) = self.peek => Page::Peek(others),
            Tab::Shelf if let Some(b) = self.board => Page::Board(b),
            Tab::Shelf => Page::Shelf(self.shelf, self.panes),
            Tab::Calendar => self.event.map_or(Page::Agenda(self.agenda), Page::Event),
            Tab::Clock => match self.timer {
                Some(stopwatch) if !self.adds => Page::Running { stopwatch, others: self.timers },
                timer => Page::Clock(self.presets, timer.is_some()),
            },
            Tab::Busy => Page::Busy(self.monitor),
            Tab::Weather => Page::Weather(self.weather),
            Tab::Hub => self.inside.map_or(Page::Hub(self.hub), Page::Inside),
            Tab::Yours => Page::Slip(self.slip),
            Tab::Controls => Page::Controls {
                volume: self.volume,
                light: self.light,
                outputs: self.outputs,
                apps: self.apps,
                microphone: self.microphone,
                gadgets: self.gadgets,
            },
        }
    }

    /// The page to open with, when nothing asks for another.
    pub fn first(self) -> Tab {
        if self.home {
            Tab::Home
        } else if let Some(main) = self.main {
            match main {
                Main::Song => Tab::Music,
                Main::Timer => Tab::Clock,
                Main::Task(_) | Main::Call(..) => Tab::Going,
            }
        } else if self.player.is_some() {
            Tab::Music
        } else if self.timer.is_some() {
            Tab::Clock
        } else if self.shelf > 0 {
            Tab::Shelf
        } else {
            Tab::Home
        }
    }
}

#[derive(Debug, Default)]
pub struct Brain {
    /// What's on the small island with a song.
    pub small: Small,
    /// What there is of the tabs while nobody needs them.
    pub hint: Tabs,
    /// How large the open page is.
    pub big: Big,
    open: Option<Tab>,
    near: f32,
    over: bool,
    /// Something keeps it open, but the pointer is elsewhere.
    kept: bool,
    far: bool,
    left_at: Option<f64>,
    /// Where the pointer was the last time.
    at: (f32, f32),
    /// How far off the pointer is since the shape shrank away from below it.
    shrank: Option<f32>,
    /// The tabs are out.
    tabs: bool,
    /// Where the pointer was when it picked a tab.
    picked: Option<(f32, f32)>,
    /// It opened by itself, and closes then unless the pointer comes.
    until: Option<f64>,
    /// It was asked for elsewhere, and stays until the pointer was there.
    stays: bool,
}

impl Brain {
    /// Closed, and as if the pointer had never been there.
    pub fn forget(&mut self) {
        *self = Self { small: self.small, hint: self.hint, ..Self::default() };
    }

    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// `distance` from the pointer at `at` to the shape, 0 when on it. `at` is measured from
    /// the middle of the top. `keeps` is
    /// whether something else holds it open, such as the keyboard.
    pub fn pointer(&mut self, distance: f32, keeps: bool, at: (f32, f32), now: f64) {
        self.kept = keeps && distance > 0.0;
        let distance = if keeps { 0.0 } else { distance };
        // Another page can be shorter. That isn't leaving, until the pointer goes
        // further away by itself.
        let moved = (at.0 - self.at.0).hypot(at.1 - self.at.1);
        self.at = at;
        // nor is it on the way from one tab to the next
        let picks = self.picked.is_some_and(|p| at.1 < p.1 + 24.0 && at.0.abs() < WIDTH / 2.0);
        let jumped = distance > moved + 1.0 || picks && distance > 0.0;
        if self.over && self.open.is_some() && self.shrank.is_none() && jumped {
            self.shrank = Some(distance);
        }
        let near = |was: &f32| distance > 0.0 && distance < was + 12.0;
        self.shrank = self.shrank.filter(near).map(|was| was.min(distance));
        let distance = if self.shrank.is_some() { 0.0 } else { distance };
        // in steps, so a pointer that barely moves doesn't cause a redraw
        self.near = ((1.0 - distance / REACH).max(0.0) * 20.0).round() / 20.0;
        self.over = distance <= 0.0;
        self.far = distance > FAR;
        if self.over || self.open.is_none() {
            self.left_at = None;
        } else if self.left_at.is_none() {
            self.left_at = Some(now);
        }
        if self.over {
            (self.until, self.stays) = (None, false);
        }
        if self.stays {
            self.left_at = None;
        }
        match self.until {
            Some(until) if now >= until => self.close(),
            Some(_) => self.left_at = None,
            None => {}
        }
        if let Some(left) = self.left_at
            && now - left >= if self.far { GONE } else { STRAY }
        {
            self.close();
        }
    }

    /// The tabs come out when the pointer gets to the bottom of the page, and go
    /// back in when it returns to what's on it. `y` is measured from the top of
    /// the island, `height` is the page's.
    pub fn reach_for_tabs(&mut self, y: f32, height: f32) {
        // a little later on the way out than in, so it can't flicker
        let from = height - if self.tabs { 14.0 } else { 8.0 };
        // a taller page takes them away from the pointer, which may want another. Only going
        // up to what's on the page is a sign that it doesn't.
        self.picked = self.picked.filter(|p| self.at.1 > p.1 - 24.0);
        let there = self.picked.is_some() || y > from && (self.tabs || self.over) && !self.kept;
        self.tabs = self.open.is_some() && (self.hint == Tabs::Always || there);
    }

    /// The page that's open, whatever else shows over it.
    pub fn page_open(&self) -> Option<Tab> {
        self.open
    }

    pub fn tabs(&self) -> bool {
        self.tabs
    }

    /// While the island is open and the pointer is off it, closing is on a clock.
    pub fn waiting(&self) -> bool {
        self.left_at.is_some()
    }

    pub fn open(&mut self, tab: Tab) {
        self.picked = self.tabs.then_some(self.at);
        self.open = Some(tab);
        self.left_at = None;
        (self.until, self.stays) = (None, false);
    }

    /// Opens by itself, for a while.
    pub fn show(&mut self, tab: Tab, until: f64) {
        self.open(tab);
        self.until = Some(until);
    }

    /// Someone opened it from elsewhere, so the pointer has yet to come.
    pub fn stay(&mut self) {
        self.stays = self.open.is_some();
    }

    pub fn stays(&self) -> bool {
        self.stays
    }

    /// When it closes, if it opened by itself and nobody came.
    pub fn shows_until(&self) -> Option<f64> {
        self.until
    }

    pub fn close(&mut self) {
        self.open = None;
        self.left_at = None;
        self.shrank = None;
        (self.until, self.stays) = (None, false);
        self.tabs = false;
        self.picked = None;
    }

    /// The one that matters most right now.
    pub fn view(&self, s: Signals) -> View {
        if s.dropping {
            return View::Open(Page::Shelf(s.shelf, s.panes));
        }
        // whoever types gets to finish that
        if let Some(q) = s.quick {
            return View::Quick(q);
        }
        if s.rang {
            return View::Rang;
        }
        if let Some(step) = s.guide {
            return View::Guide(step);
        }
        if let Some(asking) = s.asks {
            return View::Asks(asking);
        }
        if let Some(tab) = self.open {
            return View::Open(s.page(tab));
        }
        match s.notice {
            Some(Notice::Level(slider)) => View::Level(slider),
            Some(Notice::Note(width)) => View::Note(width),
            None => match s.main {
                Some(Main::Song) => View::Song,
                Some(Main::Timer) => View::Timer,
                Some(Main::Task(width)) => View::Task(width),
                Some(Main::Call(width, joins)) => View::Call(width, joins),
                None if let Some(wide) = s.idle => View::Idle(wide),
                None => View::Rest,
            },
        }
    }

    pub fn pose(&self, look: Look, view: View) -> Pose {
        let on = if self.over { 1.0 } else { 0.0 };
        let (width, height, radius, shoulder) = match view {
            View::Rest => (
                104.0 + 30.0 * self.near + 10.0 * on,
                12.0 + 8.0 * self.near + 4.0 * on,
                7.0 + 4.0 * self.near + 2.0 * on,
                5.0 + 3.0 * self.near,
            ),
            View::Idle(wide) => (wide + 10.0 * on, 34.0, 16.0, 12.0),
            // these only get wider, so what's on them can stay where it is
            View::Song => (self.small.wide + 10.0 * on, 40.0, 18.0, 14.0),
            View::Timer => (TIMER + 10.0 * on, 40.0, 18.0, 14.0),
            View::Level(_) => (304.0, 46.0, 22.0, 18.0),
            View::Note(width) | View::Task(width) | View::Call(width, _) => {
                (width + 10.0 * on, 40.0, 18.0, 14.0)
            }
            View::Asks(asking) => (places::WIDTH, places::asks_height(asking), 34.0, 22.0),
            View::Quick(q) => (places::WIDTH, q.height(), 28.0, 22.0),
            View::Rang => (350.0, 92.0, 34.0, 22.0),
            View::Open(page) => {
                let strip = match self.hint {
                    _ if self.tabs => TABS,
                    Tabs::Hidden => BARE,
                    _ => HINT,
                };
                match self.big {
                    Big::Island => (large::WIDE, large::HIGH + strip, 40.0, 24.0),
                    Big::Player => (large::WIDE, large::HIGH, 40.0, 24.0),
                    Big::No if matches!(page, Page::Large(_)) => {
                        (large::WIDE, large::HIGH, 40.0, 24.0)
                    }
                    Big::No => (page.width(), page.height() + strip, 36.0, 22.0),
                }
            }
            View::Guide(step) => (places::WIDTH, step.height(), 36.0, 22.0),
        };
        match look {
            Look::Edge => Pose { width, height, radius, shoulder, gap: 0.0 },
            Look::Floating => {
                let radius = (radius + 2.0).min(height / 2.0);
                Pose { width, height, radius, shoulder: -radius, gap: 10.0 }
            }
        }
    }
}

/// Where the island goes when it makes room for a film: up into the edge, until
/// nothing is left of it.
pub fn away(look: Look, from: Pose) -> Pose {
    let shoulder = if look == Look::Edge { 0.0 } else { -0.01 };
    Pose { width: from.width * 0.55, height: 0.0, radius: 0.0, shoulder, gap: 0.0 }
}

/// It also fades over its last bit of height, so nothing pops.
pub fn solid(pose: Pose) -> f32 {
    (pose.height / 10.0).clamp(0.0, 1.0)
}

/// Whatever else is going on splits off from what's in the middle.
/// The second one gets this `wide`. One that `stays` does so next to a few words
/// or the volume as well.
pub fn side(
    main: Pose,
    view: View,
    second: Option<(Pair, f32)>,
    small: Small,
    stays: bool,
    edge: Edge,
) -> Side {
    // without the pointer, which shouldn't push it away
    let middle = match view {
        View::Song => small.wide,
        View::Timer => TIMER,
        View::Task(width) | View::Call(width, _) => width,
        View::Idle(wide) => wide,
        // the lip gets wider when the pointer is near
        View::Rest if main.height > 0.0 => 134.0,
        View::Level(_) if stays => 304.0,
        View::Note(wide) if stays => wide,
        _ => 0.0,
    };
    let Some((pair, width)) = second.filter(|_| middle > 0.0) else {
        let height = main.height * 0.8;
        return Side { x: 0.0, width: (main.width * 0.7).min(96.0), height };
    };
    // the lip alone is too low for anything to be on it
    let height = if view == View::Rest { LIP } else { main.height.min(40.0) };
    // the shoulders of the two meet at the edge of the screen
    let apart = match pair {
        Pair::Joined if view != View::Rest => 13.0,
        _ if main.shoulder < 0.0 => 12.0,
        _ => 26.0,
    };
    // on the left and right they stand above each other
    let (middle, own) = match view {
        _ if !edge.sideways() => (middle, width),
        View::Rest => (134.0, height),
        _ => (main.height, height),
    };
    Side { x: middle / 2.0 + apart + own / 2.0, width, height }
}

/// The cover travels between its small and its large place.
pub fn art(view: View, pose: Pose, small: Small) -> Art {
    match view {
        View::Open(Page::Large(_)) => {
            let c = large::COVER;
            Art { x: c.left, y: c.top, side: c.right - c.left }
        }
        View::Open(Page::Player(l)) => Art { x: l.cover(), y: 20.0, side: 72.0 },
        View::Song => {
            let off = (pose.width - small.wide) / 2.0;
            match small.of(Thing::Cover) {
                Some((x, _)) => Art { x: x + off, y: 6.0, side: 28.0 },
                // it shrinks to nothing where the title starts
                None => Art { x: small.title().map_or(22.0, |t| t.0) + off, y: 20.0, side: 0.0 },
            }
        }
        _ => Art { x: 8.0, y: (pose.height - 28.0) / 2.0, side: 28.0 },
    }
}

/// How far a point is from a pose hanging at `center`, `top`. The strip above a
/// floating island counts as part of it, so throwing the pointer at the top of
/// the screen always lands.
pub fn distance(p: Pose, center: f32, top: f32, x: f32, y: f32) -> f32 {
    let dx = ((x - center).abs() - p.width / 2.0).max(0.0);
    let dy = (y - top - p.gap - p.height).max(top - y).max(0.0);
    dx.hypot(dy)
}

/// Left, top, right, bottom.
pub type Area = [i32; 4];

/// Whether a window in front fills the screen, as a game or a film does. A
/// maximised window can cover the whole screen too when the taskbar hides
/// itself, but it still has its title bar. The desktop always fills the screen.
pub fn is_full_screen(window: Area, screen: Area, maximised_with_title: bool, class: &str) -> bool {
    let shell = ["Progman", "WorkerW", "XamlExplorerHostIslandWindow", "#32769"];
    let covers = window[0] <= screen[0]
        && window[1] <= screen[1]
        && window[2] >= screen[2]
        && window[3] >= screen[3];
    covers && !maximised_with_title && !shell.contains(&class)
}

/// Whether a window hides most of a screen, and with it whatever is behind.
pub fn covers_most(window: Area, screen: Area) -> bool {
    let size = |a: Area| (a[2] - a[0]).max(0) as i64 * (a[3] - a[1]).max(0) as i64;
    let both = [
        window[0].max(screen[0]),
        window[1].max(screen[1]),
        window[2].min(screen[2]),
        window[3].min(screen[3]),
    ];
    size(both) * 2 > size(screen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_a_game_from_a_big_window() {
        let screen = [1920, 0, 3840, 1080];
        assert!(is_full_screen(screen, screen, false, "UnityWndClass"));
        assert!(!is_full_screen([1912, -8, 3848, 1088], screen, true, "Chrome_WidgetWin_1"));
        assert!(!is_full_screen([1920, 0, 3840, 1040], screen, false, "Notepad"));
        assert!(!is_full_screen([0, 0, 1920, 1080], screen, false, "UnityWndClass"));
        assert!(!is_full_screen(screen, screen, false, "Progman"));
        assert!(!is_full_screen(screen, screen, false, "#32769"));
    }

    #[test]
    fn a_film_goes_on_behind_a_small_window() {
        let screen = [-1920, 0, 0, 1080];
        assert!(covers_most([-1920, 0, 0, 1040], screen) && covers_most(screen, screen));
        assert!(!covers_most([-900, 100, -300, 500], screen));
        // most of it is on the other one, or all of it
        assert!(!covers_most([-400, 0, 1500, 1080], screen));
        assert!(!covers_most([0, 0, 1920, 1080], screen));
        assert!(!covers_most([-3000, -900, -2000, -100], screen));
    }

    #[test]
    fn swells_as_the_pointer_gets_near() {
        let mut b = Brain::default();
        let mut width_at = |d| {
            b.pointer(d, false, (0.0, 0.0), 0.0);
            b.pose(Look::Edge, View::Rest).width
        };
        assert_eq!(width_at(500.0), 104.0);
        assert!(width_at(70.0) > 104.0);
        assert!(width_at(0.0) > width_at(70.0));
    }

    #[test]
    fn nothing_is_left_when_it_goes_away() {
        let small = Small::default();
        for look in [Look::Edge, Look::Floating] {
            let all = [View::Rest, View::Song, View::Open(Page::Nothing)];
            for view in all {
                let from = Brain::default().pose(look, view);
                assert_eq!(solid(from), 1.0, "{view:?}");
                let to = away(look, from);
                assert_eq!((solid(to), to.gap, to.height), (0.0, 0.0, 0.0));
                let (a, b) =
                    (art(view, from, small), [side(from, view, None, small, false, Edge::Top); 2]);
                let mut body = crate::shape::motion::Body::new(from, a, b);
                body.aim(
                    to,
                    art(View::Rest, to, small),
                    [side(to, View::Rest, None, small, false, Edge::Top); 2],
                );
                let (mut before, mut frames) = (from.height, 0);
                while body.moving() {
                    body.step(1.0 / 60.0, Default::default());
                    let now = body.now();
                    // straight up, without coming back down on the way
                    assert!(now.height <= before && now.height > -0.1, "{now:?}");
                    (before, frames) = (now.height, frames + 1);
                }
                assert!((8..60).contains(&frames), "{frames}");
                assert_eq!(solid(body.now()), 0.0);
            }
        }
    }

    #[test]
    fn a_question_comes_before_what_is_open() {
        let mut b = Brain::default();
        b.open(Tab::Music);
        let asking = Asking { lines: 2, answers: 3, below: false };
        let main = Some(Main::Task(180.0));
        let s = Signals { asks: Some(asking), main, ..Default::default() };
        assert_eq!(b.view(s), View::Asks(asking));
        assert_eq!(b.view(Signals { rang: true, ..s }), View::Rang);
        b.close();
        assert_eq!(b.view(Signals { asks: None, ..s }), View::Task(180.0));
    }

    #[test]
    fn hovering_does_not_open_it() {
        let mut b = Brain::default();
        for t in 0..100 {
            b.pointer(0.0, false, (0.0, 0.0), t as f64);
        }
        assert!(!b.is_open());
        b.open(Tab::Music);
        assert!(b.is_open());
    }

    #[test]
    fn hovering_moves_nothing_on_the_pill() {
        let small = Small::default();
        let (mut away, mut on) = (Brain::default(), Brain::default());
        away.pointer(400.0, false, (0.0, 0.0), 0.0);
        on.pointer(0.0, false, (0.0, 0.0), 0.0);
        for look in [Look::Edge, Look::Floating] {
            let [a, b] = [&away, &on].map(|brain| {
                let p = brain.pose(look, View::Song);
                let art = art(View::Song, p, small);
                (
                    p,
                    art.x - p.width / 2.0,
                    art.y,
                    side(p, View::Song, Some((Pair::Apart, SIDE)), small, false, Edge::Top),
                )
            });
            assert!(b.0.width > a.0.width);
            assert_eq!((a.1, a.2, a.3), (b.1, b.2, b.3));
            // and the second island keeps its distance
            assert!(b.3.x - b.3.width / 2.0 - b.0.width / 2.0 >= 6.0);
        }
    }

    #[test]
    fn the_tabs_come_out_at_the_bottom() {
        let mut b = Brain::default();
        let page = Page::Nothing;
        let high = |b: &Brain| b.pose(Look::Edge, View::Open(page)).height - page.height();
        let at = |b: &mut Brain, y: f32, always: bool| {
            b.hint = if always { Tabs::Always } else { Tabs::Dots };
            let below = (y - b.pose(Look::Edge, View::Open(page)).height).max(0.0);
            b.pointer(below, false, (0.0, y), 0.0);
            b.reach_for_tabs(y, page.height());
            b.tabs()
        };
        // not before it's open
        assert!(!at(&mut b, 80.0, false) && !at(&mut b, 80.0, true));
        b.open(Tab::Music);
        assert!(!at(&mut b, 40.0, false));
        assert_eq!(high(&b), HINT);
        // the very last bit of the small strip is enough, but not below it
        assert!(!at(&mut b, page.height() + HINT + 3.0, false));
        assert!(at(&mut b, page.height() + HINT, false));
        assert_eq!(high(&b), TABS);
        assert!(at(&mut b, page.height() + 30.0, false) && at(&mut b, page.height() - 10.0, false));
        assert!(!at(&mut b, page.height() - 20.0, false) && at(&mut b, 5.0, true));
        // picking one leaves them out until the pointer goes somewhere
        assert!(at(&mut b, page.height() + 10.0, false));
        b.open(Tab::Clock);
        b.reach_for_tabs(80.0, 200.0);
        assert!(b.tabs());
        b.pointer(0.0, false, (0.0, 20.0), 0.0);
        b.reach_for_tabs(20.0, 200.0);
        assert!(!b.tabs());
        b.open(Tab::Music);
        b.close();
        assert!(!b.tabs());
    }

    #[test]
    fn the_tabs_can_be_out_of_sight() {
        let mut b = Brain { hint: Tabs::Hidden, ..Brain::default() };
        let page = Page::Nothing;
        let high = |b: &Brain| b.pose(Look::Edge, View::Open(page)).height - page.height();
        b.open(Tab::Music);
        for (y, strip) in [(40.0, BARE), (page.height() + 4.0, TABS), (40.0, BARE)] {
            b.pointer(0.0, false, (0.0, y), 0.0);
            b.reach_for_tabs(y, page.height());
            assert_eq!(high(&b), strip, "{y}");
        }
        b.forget();
        assert_eq!(b.hint, Tabs::Hidden);
    }

    #[test]
    fn opening_it_with_the_keyboard_leaves_the_tabs_in() {
        for hint in [Tabs::Dots, Tabs::Hidden] {
            let mut b = Brain { hint, ..Brain::default() };
            b.open(Tab::Music);
            // the pointer is far below, where someone was working
            b.pointer(500.0, true, (0.0, 700.0), 0.0);
            b.reach_for_tabs(700.0, 200.0);
            assert!(!b.tabs() && b.is_open() && !b.waiting());
            // until it's really there
            b.pointer(0.0, true, (0.0, 205.0), 1.0);
            b.reach_for_tabs(205.0, 200.0);
            assert!(b.tabs());
            b.pointer(300.0, true, (0.0, 500.0), 2.0);
            b.reach_for_tabs(500.0, 200.0);
            assert!(!b.tabs() && b.is_open());
        }
    }

    #[test]
    fn the_tabs_wait_for_whoever_goes_through_them() {
        let mut b = Brain { hint: Tabs::Hidden, ..Brain::default() };
        let at = |b: &mut Brain, x: f32, y: f32, height: f32, now: f64| {
            b.pointer((y - height - TABS).max(0.0), false, (x, y), now);
            b.reach_for_tabs(y, height);
            b.tabs() && b.is_open()
        };
        b.open(Tab::Music);
        assert!(at(&mut b, -100.0, 215.0, 200.0, 0.0));
        // a taller page: the pointer goes sideways, then down to where they are now
        b.open(Tab::Shelf);
        assert!(at(&mut b, -100.0, 215.0, 300.0, 0.1) && at(&mut b, 40.0, 218.0, 300.0, 1.0));
        assert!(at(&mut b, 60.0, 315.0, 300.0, 2.0));
        // a shorter one, while the pointer is already on its way to the next
        b.open(Tab::Clock);
        assert!(at(&mut b, 100.0, 317.0, 150.0, 2.1) && at(&mut b, 140.0, 315.0, 150.0, 5.0));
        // and what's on the page is still reached without them
        assert!(at(&mut b, 140.0, 160.0, 150.0, 5.1));
        assert!(!at(&mut b, 100.0, 60.0, 150.0, 5.2));
    }

    #[test]
    fn a_shorter_page_does_not_close_it() {
        let mut b = Brain::default();
        b.open(Tab::Music);
        b.pointer(0.0, false, (30.0, 199.0), 0.0);
        b.open(Tab::Clock);
        for t in 1..50 {
            b.pointer(57.0, false, (30.0, 199.0), t as f64);
        }
        assert!(b.is_open());
        // on its way back in, and out again for real
        b.pointer(20.0, false, (30.0, 162.0), 50.0);
        b.pointer(0.0, false, (30.0, 100.0), 51.0);
        b.pointer(30.0, false, (30.0, 172.0), 52.0);
        assert!(b.waiting());
        b.pointer(30.0, false, (30.0, 172.0), 53.0);
        assert!(!b.is_open());
        // or straight away from it
        b.open(Tab::Music);
        b.pointer(0.0, false, (30.0, 199.0), 60.0);
        b.pointer(57.0, false, (30.0, 199.0), 61.0);
        b.pointer(90.0, false, (30.0, 232.0), 62.0);
        b.pointer(90.0, false, (30.0, 232.0), 63.0);
        assert!(!b.is_open());
    }

    #[test]
    fn shows_what_there_is_to_show() {
        let mut b = Brain::default();
        let layout = Layout { length: Some(200.0), volume: true, ..Layout::default() };
        let nothing = Signals::default();
        let song = Signals { player: Some(layout), main: Some(Main::Song), ..nothing };
        let timer = Signals { timer: Some(false), main: Some(Main::Timer), ..nothing };
        let both = Signals { timer: Some(false), ..song };
        let hidden = Signals { main: None, ..song };
        let loud = Signals { notice: Some(Notice::Level(Slider::Volume)), ..both };
        assert_eq!(b.view(nothing), View::Rest);
        assert_eq!(b.view(hidden), View::Rest);
        assert_eq!((b.view(song), b.view(both)), (View::Song, View::Song));
        assert_eq!(b.view(timer), View::Timer);
        assert_eq!(b.view(loud), View::Level(Slider::Volume));
        assert_eq!((nothing.first(), song.first()), (Tab::Home, Tab::Music));
        assert_eq!((both.first(), timer.first()), (Tab::Music, Tab::Clock));
        // whatever is in the middle opens, also when something plays
        let task = Signals { main: Some(Main::Task(90.0)), ..both };
        assert_eq!((task.first(), hidden.first()), (Tab::Going, Tab::Music));
        assert_eq!(Signals { shelf: 2, ..nothing }.first(), Tab::Shelf);
        assert_eq!(Signals { home: true, ..task }.first(), Tab::Home);
        b.open(Tab::Music);
        assert_eq!(b.view(nothing), View::Open(Page::Nothing));
        assert_eq!(b.view(loud), View::Open(Page::Player(layout)));
        b.open(Tab::Clock);
        assert_eq!(b.view(both), View::Open(Page::Running { stopwatch: false, others: 0 }));
        let adds = Signals { adds: true, ..both };
        assert_eq!(b.view(adds), View::Open(Page::Clock(0, true)));
        assert_eq!(b.view(song), View::Open(Page::Clock(0, false)));
        // a ringing timer goes before everything but your own hands
        let rang = Signals { rang: true, ..both };
        assert_eq!(b.view(rang), View::Rang);
        assert_eq!(
            b.view(Signals { dropping: true, ..rang }),
            View::Open(Page::Shelf(0, Panes::default()))
        );
    }

    #[test]
    fn every_view_has_its_own_number() {
        let l = Layout::default();
        let (volume, light, microphone, gadgets) = (true, true, true, true);
        let controls = Page::Controls { volume, light, outputs: 2, apps: 2, microphone, gadgets };
        let pages = [
            Page::Player(l),
            Page::Nothing,
            Page::Shelf(1, Panes::default()),
            Page::Running { stopwatch: true, others: 1 },
            Page::Clock(4, false),
            controls,
            Page::Going(2, true, false),
        ];
        let mut all =
            vec![View::Rest, View::Song, View::Timer, View::Level(Slider::Light), View::Note(200.)];
        all.push(View::Rang);
        all.extend(pages.map(View::Open));
        all.push(View::Guide(Step::Welcome));
        all.extend([View::Task(200.0), View::Asks(Asking::default())]);
        all.push(View::Open(Page::Chat(Chat::default())));
        all.push(View::Idle(IDLE));
        all.push(View::Open(Page::Stats(Stats::default())));
        all.push(View::Open(Page::Weather(Weather::default())));
        all.push(View::Open(Page::Home(Cards::default())));
        all.push(View::Open(Page::Large(l)));
        all.push(View::Open(Page::Board(Board::default())));
        all.push(View::Call(170.0, true));
        all.push(View::Quick(Quick::default()));
        all.push(View::Open(Page::Wrap(Back::default())));
        all.push(View::Open(Page::Hub(Hub::default())));
        all.push(View::Open(Page::Inside(Inside::default())));
        all.push(View::Open(Page::Agenda(Agenda::default())));
        all.push(View::Open(Page::Event(Event::default())));
        all.push(View::Open(Page::Busy(Monitor::default())));
        all.push(View::Open(Page::Peek(true)));
        all.push(View::Open(Page::Slip(Slip::default())));
        assert_eq!(all.len(), View::COUNT);
        assert!(all.iter().enumerate().all(|(i, v)| v.slot() == i));
    }

    #[test]
    fn the_second_island_stays_clear_of_the_first() {
        let b = Brain::default();
        let views = [View::Song, View::Timer, View::Task(200.0)];
        for (look, view) in [Look::Edge, Look::Floating].map(|l| views.map(|v| (l, v))).concat() {
            let main = b.pose(look, view);
            let small = Small::default();
            let s = side(main, view, Some((Pair::Apart, SIDE)), small, false, Edge::Top);
            let p = s.pose(main);
            let gap = s.x - (p.width + main.width) / 2.0;
            assert!((8.0..=30.0).contains(&gap), "{gap}");
            let page = View::Open(Page::Nothing);
            assert!(!side(main, View::Song, None, small, false, Edge::Top).out());
            assert!(!side(main, page, Some((Pair::Apart, SIDE)), small, false, Edge::Top).out());
            // beside the bare lip there's still room for something to read
            let lip = b.pose(look, View::Rest);
            let s = side(lip, View::Rest, Some((Pair::Joined, SIGN)), small, false, Edge::Top);
            assert!(s.out() && s.height == LIP && s.x - SIGN / 2.0 > lip.width / 2.0 + 20.0);
            // and it goes with the island
            assert!(
                !side(
                    away(look, lip),
                    View::Rest,
                    Some((Pair::Apart, SIGN)),
                    small,
                    false,
                    Edge::Top
                )
                .out()
            );
            // hidden, it's smaller than what hides it
            let hidden = side(main, View::Song, None, small, false, Edge::Top);
            assert!(hidden.width < main.width && hidden.height < main.height);
        }
    }

    #[test]
    fn a_slip_is_forgiven_but_leaving_is_not() {
        let mut b = Brain::default();
        b.open(Tab::Music);
        b.pointer(0.0, false, (0.0, 0.0), 0.0);
        b.pointer(20.0, false, (0.0, 20.0), 1.0);
        b.pointer(20.0, false, (0.0, 20.0), 1.3);
        assert!(b.is_open() && b.waiting());
        b.pointer(0.0, false, (0.0, 0.0), 1.35);
        assert!(!b.waiting());
        b.pointer(20.0, false, (0.0, 20.0), 2.0);
        b.pointer(20.0, false, (0.0, 20.0), 2.5);
        assert!(!b.is_open());
    }

    #[test]
    fn what_opens_by_itself_closes_by_itself() {
        let mut b = Brain::default();
        b.show(Tab::Going, 6.0);
        for t in [0.0, 3.0, 5.9] {
            b.pointer(400.0, false, (0.0, 0.0), t);
            assert!(b.is_open());
        }
        b.pointer(400.0, false, (0.0, 0.0), 6.0);
        assert!(!b.is_open());
        // unless someone comes to look
        b.show(Tab::Going, 16.0);
        b.pointer(0.0, false, (0.0, 0.0), 12.0);
        b.pointer(0.0, false, (0.0, 0.0), 30.0);
        assert!(b.is_open() && b.shows_until().is_none());
        b.pointer(400.0, false, (0.0, 400.0), 31.0);
        b.pointer(400.0, false, (0.0, 400.0), 31.3);
        assert!(!b.is_open());
    }

    #[test]
    fn what_was_asked_for_elsewhere_waits_for_the_pointer() {
        let mut b = Brain::default();
        b.open(Tab::Music);
        b.stay();
        for t in 0..600 {
            b.pointer(700.0, false, (300.0, 700.0), t as f64);
            assert!(b.is_open() && b.stays() && !b.waiting());
        }
        // on the way there it doesn't close either
        b.pointer(60.0, false, (0.0, 260.0), 600.0);
        b.pointer(60.0, false, (0.0, 260.0), 605.0);
        assert!(b.is_open());
        // once it was there, leaving is leaving
        b.pointer(0.0, false, (0.0, 100.0), 606.0);
        assert!(!b.stays());
        b.pointer(400.0, false, (0.0, 600.0), 607.0);
        b.pointer(400.0, false, (0.0, 600.0), 607.3);
        assert!(!b.is_open());
        // and the next one that's opened there doesn't wait
        b.open(Tab::Music);
        b.stay();
        b.close();
        b.open(Tab::Clock);
        assert!(!b.stays());
    }

    #[test]
    fn closes_sooner_when_far_away() {
        let mut b = Brain::default();
        b.open(Tab::Music);
        b.pointer(400.0, false, (0.0, 0.0), 0.0);
        b.pointer(400.0, false, (0.0, 0.0), 0.25);
        assert!(!b.is_open());
    }

    #[test]
    fn distance_reaches_the_very_top() {
        let p = Pose { width: 100.0, height: 20.0, radius: 5.0, shoulder: -5.0, gap: 10.0 };
        assert_eq!(distance(p, 500.0, 0.0, 500.0, 0.0), 0.0);
        assert_eq!(distance(p, 500.0, 0.0, 500.0, 30.0), 0.0);
        assert_eq!(distance(p, 500.0, 0.0, 560.0, 5.0), 10.0);
        assert_eq!(distance(p, 500.0, 0.0, 500.0, 50.0), 20.0);
        // a monitor above this one
        assert_eq!(distance(p, 500.0, 0.0, 500.0, -40.0), 40.0);
    }
}
