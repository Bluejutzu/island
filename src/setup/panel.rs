//! The island's own menu, and what its settings window holds: where everything
//! sits and what a click lands on, in units from the top left corner.

use std::sync::LazyLock;

use crate::connect::feeds::Feed;
use crate::connect::github::{self, Matter, Tell};
use crate::day::calendar::CALENDARS;
use crate::day::maps::Maps;
use crate::day::timers;
use crate::day::weather::{Degrees, Near, PLACES, Place};
use crate::day::zones::CITIES;
use crate::desk::quick::Match;
use crate::music::stats::Source;
use crate::pc::apps::{Kind, Only, Who};
use crate::program::history::Which;
use crate::program::update::Updates;
use crate::setup::keys::Deed;
use crate::setup::profiles::{APPS, PROFILES, Uses};
use crate::setup::settings::{
    AHEAD, Accent, Adlibs, After, BARS, Beside, Black, Card, Censor, Closes, Code, Colours, Drawn,
    Dye, EARLY, EVERY, Edge, Extra, From, Gauges, Hand, Hears, Kept, LETTERS, Lines, Lip, Look,
    Middle, Motion, NOTES, Names, Next, OPEN, OVER, PACE, Paint, Pair, Paused, ROOMY, ROUND, Rings,
    SIZES, SOON, STAYS, Settings, Shape, Spot, Sung, Tabs, Thing, Tile, Times, Turns, WIDE, Wheel,
    add_card, has_room, has_space,
};
use crate::shape::places::{Area, Sight, Small, Tab, Track};
use crate::shape::title::When;
use crate::shape::tuck::AFTER;

/// What the menu does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// Minutes.
    Timer(u32),
    StopTimer,
    Awake(bool),
    /// Picks a colour from the screen, or reads text there.
    Colour,
    Text,
    Hide,
    ShowAgain,
    /// Only show it when the pointer rests at the edge, or always.
    Tuck(bool),
    /// Another profile is in use from now on.
    Profile(Uses),
    Settings,
    Quit,
    Open,
    /// Up close on the shelf.
    Peek,
    ShowInFolder,
    Copy,
    Convert(&'static str),
    /// In the browser, with what bmux can't do.
    Press,
    /// Only this one, or everything on the shelf.
    Zip,
    ZipAll,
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

    /// With how many timers `run`, and `profiles` to switch between, if anyone does that.
    pub fn main(
        timers: &[u32],
        run: usize,
        awake: bool,
        hidden: bool,
        tucks: bool,
        profiles: &[(Uses, String)],
    ) -> Self {
        let item = |a, words| vec![Row::Item(a, words)];
        let chip = |m: &u32| Row::Chip(Act::Timer(*m), m.to_string());
        let chips: Vec<_> = timers.iter().take(5).map(chip).collect();
        let mut rows = Vec::new();
        if !chips.is_empty() && run < timers::MOST {
            let title =
                if run > 0 { "Start another, in minutes" } else { "Start a timer, in minutes" };
            rows.extend([vec![Row::Title(title)], chips]);
        }
        match run {
            0 => {}
            1 => rows.push(item(Act::StopTimer, "Stop the timer")),
            _ => rows.push(item(Act::StopTimer, "Stop all timers")),
        }
        let sleep = if awake { "Let the PC sleep again" } else { "Keep the PC awake" };
        rows.push(item(Act::Awake(!awake), sleep));
        rows.push(item(Act::Colour, "Pick a colour"));
        rows.push(item(Act::Text, "Copy text from the screen"));
        let tuck = if tucks { "Always show it" } else { "Only show it on hover" };
        rows.push(item(Act::Tuck(!tucks), tuck));
        rows.push(if hidden {
            item(Act::ShowAgain, "Show the island again")
        } else {
            item(Act::Hide, "Hide for an hour")
        });
        if !profiles.is_empty() {
            rows.push(vec![Row::Line]);
            rows.push(vec![Row::Title("Profile")]);
            for some in profiles.chunks(3) {
                rows.push(
                    some.iter().map(|(u, n)| Row::Chip(Act::Profile(*u), n.clone())).collect(),
                );
            }
        }
        rows.push(vec![Row::Line]);
        rows.push(item(Act::Settings, "Settings"));
        rows.push(item(Act::Quit, "Quit"));
        Self::stack(rows)
    }

    /// For a file on the shelf, with what bmux can make of it, and whether there are others.
    pub fn file(becomes: &[(&'static str, &'static str)], press: bool, others: bool) -> Self {
        let item = |a, words| vec![Row::Item(a, words)];
        let mut rows = vec![
            item(Act::Open, "Open"),
            item(Act::Peek, "Preview"),
            item(Act::ShowInFolder, "Show in folder"),
            item(Act::Copy, "Copy"),
            vec![Row::Line],
        ];
        if !becomes.is_empty() {
            rows.push(vec![Row::Title("Convert with bmux")]);
            let chip =
                |(to, name): &(&'static str, &str)| Row::Chip(Act::Convert(to), (*name).into());
            rows.push(becomes.iter().map(chip).collect());
        }
        if press {
            rows.push(item(Act::Press, "Convert in Press"));
        }
        rows.push(item(Act::Zip, "Zip"));
        if others {
            rows.push(item(Act::ZipAll, "Zip everything on the shelf"));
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
pub const USUAL: (f32, f32) = (1080.0, 740.0);
pub const LEAST: (f32, f32) = (840.0, 594.0);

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
        50.0 + 160.0 * self.side
    }

    /// From where to where a page goes. Lists take more room than switches,
    /// which nobody finds far away from their words.
    pub fn page(&self, section: Section) -> (f32, f32) {
        let (left, right) = (self.aside() + 34.0, self.wide - 40.0);
        let wide = section.is_list() && section != Section::Keys;
        let most = if wide { 1280.0 } else { 760.0 };
        let spare = (right - left - most).max(0.0) / 2.0;
        (left + spare, right - spare)
    }
}

/// A page of the settings, in the order of the sidebar. They're sorted by where
/// someone would look, not by what the code has to do with each other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    /// Looks through all others.
    Find,
    #[default]
    Look,
    Small,
    /// What's beside the island, and how the two sit together.
    Beside,
    Overview,
    /// Those the island opens, with their buttons at the bottom.
    Pages,
    /// Other looks for some apps, and looks to send to others.
    Profiles,
    Hiding,
    Player,
    /// The big player.
    Large,
    Songs,
    Lyrics,
    Colours,
    Bars,
    /// What you listened to.
    Wraps,
    Spotify,
    Weather,
    Calendar,
    Timers,
    Shelf,
    Loads,
    /// The quick bar, and what's picked up from the screen.
    Tools,
    Apps,
    Chats,
    GitHub,
    /// What's in a commit.
    Changes,
    Notifications,
    History,
    General,
    Sound,
    Keys,
    Mouse,
    Updates,
    /// Who knows the lyrics, the numbers and the weather.
    Sources,
    Privacy,
}

impl Section {
    pub const ALL: [Self; 35] = [
        Self::Find,
        Self::Look,
        Self::Small,
        Self::Beside,
        Self::Overview,
        Self::Pages,
        Self::Profiles,
        Self::Hiding,
        Self::Player,
        Self::Large,
        Self::Songs,
        Self::Lyrics,
        Self::Colours,
        Self::Bars,
        Self::Wraps,
        Self::Spotify,
        Self::Weather,
        Self::Calendar,
        Self::Timers,
        Self::Shelf,
        Self::Loads,
        Self::Tools,
        Self::Apps,
        Self::Chats,
        Self::GitHub,
        Self::Changes,
        Self::Notifications,
        Self::History,
        Self::General,
        Self::Sound,
        Self::Keys,
        Self::Mouse,
        Self::Updates,
        Self::Sources,
        Self::Privacy,
    ];
    /// The headings in the sidebar, each with the first page below it.
    pub const GROUPS: [(&str, Self); 5] = [
        ("Island", Self::Look),
        ("Music", Self::Player),
        ("Day to day", Self::Weather),
        ("Your apps", Self::Apps),
        ("System", Self::General),
    ];

    /// Which heading it's below. The search is above all of them.
    fn group(self) -> Option<usize> {
        Self::GROUPS.iter().rposition(|(_, first)| *first as usize <= self as usize)
    }

    /// Where it starts in the sidebar, as if that wasn't scrolled.
    pub fn top(self) -> f32 {
        match self.group() {
            Some(g) => {
                NAMES + GROUP + (self as usize - 1) as f32 * 33.0 + g as f32 * (GROUP + 10.0)
            }
            None => 58.0,
        }
    }

    /// Something shows what the settings do.
    pub fn has_preview(self) -> bool {
        matches!(
            self,
            Self::Player | Self::Small | Self::Songs | Self::Lyrics | Self::Colours | Self::Bars
        )
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Find => "Find a setting",
            Self::Look => "Look",
            Self::Small => "Small island",
            Self::Beside => "Side islands",
            Self::Overview => "Overview",
            Self::Pages => "Pages",
            Self::Profiles => "Profiles",
            Self::Hiding => "Hiding",
            Self::Player => "Player",
            Self::Large => "Big player",
            Self::Songs => "Songs",
            Self::Lyrics => "Lyrics",
            Self::Colours => "Colours",
            Self::Bars => "Bars",
            Self::Wraps => "Wraps",
            Self::Spotify => "Spotify",
            Self::Weather => "Weather",
            Self::Calendar => "Calendar",
            Self::Timers => "Timers",
            Self::Shelf => "Shelf",
            Self::Loads => "Downloads",
            Self::Tools => "Quick bar and tools",
            Self::Apps => "Apps",
            Self::Chats => "Chats and calls",
            Self::GitHub => "GitHub",
            Self::Changes => "Code changes",

            Self::Notifications => "Notifications",
            Self::History => "History",
            Self::General => "General",
            Self::Sound => "Sound",
            Self::Keys => "Shortcuts",
            Self::Mouse => "Mouse and keyboard",
            Self::Updates => "Updates",
            Self::Sources => "Sources",
            Self::Privacy => "Privacy",
        }
    }

    /// Where it is, from the heading on.
    pub fn path(self) -> String {
        match self.group() {
            Some(g) => format!("{} › {}", Self::GROUPS[g].0, self.name()),
            None => self.name().into(),
        }
    }

    /// What's on it, for someone who looks for something.
    pub fn about(self) -> &'static str {
        match self {
            Self::Find => "",
            Self::Look => "Shape, size, position, accent colour and how it moves",
            Self::Small => "What’s on it while it’s closed, and how wide it is",
            Self::Beside => "A second island, joined or apart, and what’s always beside it",
            Self::Overview => "The cards it opens with, and clocks of other cities",
            Self::Pages => "Which ones it has, and the big island",
            Self::Profiles => "Another look for games, work or music, and sharing yours",
            Self::Hiding => "When it’s out of sight, and what it does in full screen",
            Self::Player => "Its cover and buttons, and where bars and lyrics go",
            Self::Large => "With a large cover and all of the lyrics, and when it closes",
            Self::Songs => "New and paused songs, and long titles",
            Self::Lyrics => "Where they show, how they light up, adlibs and rude words",
            Self::Colours => "The colours of the song behind it",
            Self::Bars => "How the moving bars look, and what they listen to",
            Self::Wraps => "What you listened to, by the week and the month",
            Self::Spotify => "Connecting it, the next song, likes, and its volume",
            Self::Weather => "Your places, rain, and degrees",
            Self::Calendar => "Your days, with maps and a button to join meetings",
            Self::Timers => "Minutes to choose from, and rounds of focus",
            Self::Shelf => "Files, screenshots, quick notes and what you copied",
            Self::Loads => "What your browser downloads, also in the background",
            Self::Tools => "Colours and text from the screen, saved texts and currencies",
            Self::Apps => "Which apps may show something, and connecting them",
            Self::Chats => "Claude Code, Codex, and how long you’re in a call",
            Self::GitHub => "Your repositories: pull requests, checks and pushes, as they happen",
            Self::Changes => "What a commit changed, and how its code looks",
            Self::Notifications => "What your other apps tell you, and the island’s short notes",
            Self::History => "What apps did on the island",
            Self::General => "Start with Windows, and resetting everything",
            Self::Sound => "Volume of your apps, and how the island sounds",
            Self::Keys => "Keys that work everywhere on your PC",
            Self::Mouse => "The wheel, the middle button, and keys once it’s open",
            Self::Updates => "New versions, licences and reporting a problem",
            Self::Sources => "Who the island asks for lyrics, numbers and the weather",
            Self::Privacy => "What’s saved, what goes online, and deleting it all",
        }
    }

    /// Other words someone might look for.
    fn more(self) -> &'static str {
        match self {
            Self::Look => "shape",
            Self::Beside => "two second lip connected merged",
            Self::Hiding => "hide fullscreen",
            Self::Profiles => "share export import code theme preset gaming switch friend",
            Self::Large => "large fullscreen expanded",
            Self::Chats => "ai agents assistant discord teams zoom voice",
            Self::Calendar => {
                "meeting event appointment google outlook ics teams zoom join week month trip"
            }
            Self::Loads => "browser file chrome edge firefox save",
            Self::Timers => "clock pomodoro countdown",
            Self::Tools => "search calculator launcher snippets",
            Self::Apps => "programs block allow browser spotify chatgpt permissions integrations",
            Self::History => "log who accessed permissions",
            Self::GitHub => "git repository repo pull request pr commit branch ci actions merge",
            Self::Changes => "git commits diff pull request files",

            Self::Keys => {
                "hotkeys keybinds keyboard shortcut play pause next mute timer clipboard screenshot"
            }
            Self::Sources => "credits provider website",
            Self::Privacy => "data files delete internet policy https",
            Self::Colours => "colors gradient",
            Self::Wraps => "wrapped recap statistics top songs artists",
            Self::Sound => "audio mixer loud headphones speaker",
            Self::Notifications => "toast banner alert popup message mail windows",
            Self::Shelf => "files clipboard",
            _ => "",
        }
    }

    /// Lists something that opens or has a layout of its own.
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
    /// Keep a list of the apps that used the island.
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
    /// The overview opens, whatever is going on.
    Home,
    /// The words of a song on the small island, and in the player.
    Along,
    Within,
    /// What's called out in a song, in the player.
    Calls,
    /// The bars leave their place to that.
    Gives,
    /// A song that's sung right away has its name beside it.
    Intro,
    /// About the big player.
    Big,
    Chimes,
    Aside,
    /// The weather has a page, is on the small island, and warns of rain.
    Weather,
    Sky,
    Rain,
    /// As large as Windows makes text.
    Texts,
    /// What's on the shelf besides files: notes, and what was copied.
    Notebook,
    Clipboard,
    /// Downloads show, and land on the shelf.
    Loads,
    KeepsLoads,
    InCall,
    /// Count which songs play.
    Listening,
    KeepsWords,
    Wraps,
    Faces,
    KeepsPictures,
    /// A backup in the cloud, once a day.
    Cloud,
    Details,
    Reads,
    Smileys,
    Performance,
    /// What a button without words does, next to it.
    Tips,
    Centred,
    /// About GitHub: what one does there oneself, what bots do, and running checks.
    Doings,
    Bots,
    Runs,
    Slider,
    /// Whether commits open on the island, icons of repositories, and colours in code.
    Inside,
    Badges,
    Syntax,
    /// The calendar shows without a link, where something is, and whether new events go
    /// to Google.
    Agenda,
    Maps,
    Google,
    /// What sound comes out of can be switched.
    Outputs,
    /// What Claude asks below an answer can be answered on the island.
    Replies,
    /// Videos don't count as what someone listened to.
    OnlySongs,
    /// What other apps tell through Windows shows, with what they say.
    Toasts,
    ToastWords,
    /// There's a list of those someone didn't see yet.
    Missed,
    /// The quick bar turns money into other money.
    Rates,
    /// The quick bar looks through the notes, what was copied and the settings.
    Seeks,
    /// Sun, UV and air on the page with the weather.
    Outside,
    /// Buttons to approve, merge and run again on the pages about GitHub.
    Acts,
    /// Say so when something has to be connected again.
    Links,
    Extra(Extra),
    /// It has its place in the row at the bottom of the island.
    Page(Tab),
}

impl Toggle {
    const EXTRAS: usize = 67;
    const PAGES: usize = Self::EXTRAS + Extra::ALL.len();
    pub const COUNT: usize = Self::PAGES + Tab::EXTRA.len();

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
            Self::Links => s.links,
            Self::Google => s.google,
            Self::Mixer => s.mixer,
            Self::History => s.history,
            Self::Chats => s.chats,
            Self::Second => s.second,
            Self::Swipe => s.swipe,
            Self::Said => s.said,
            Self::Comes => s.comes,
            Self::Throws => s.throws,
            Self::Clock => s.clock,
            Self::Home => s.home,
            Self::Along => s.small.contains(&Thing::Words),
            Self::Within => s.corner == Spot::Words || s.foot == Spot::Words,
            Self::Calls => s.calls,
            Self::Gives => s.gives,
            Self::Weather => s.weather,
            Self::Intro => s.intro,
            Self::Big => s.big,
            Self::Chimes => s.chimes,
            Self::Aside => s.aside,
            Self::Sky => s.sky,
            Self::Rain => s.rain,
            Self::Texts => s.texts,
            Self::Notebook => s.notebook,
            Self::Clipboard => s.clipboard,
            Self::Loads => s.loads,
            Self::KeepsLoads => s.keeps_loads,
            Self::InCall => s.in_call,
            Self::Listening => s.listening,
            Self::KeepsWords => s.keeps_words,
            Self::Wraps => s.wraps,
            Self::Faces => s.wrap_pictures,
            Self::KeepsPictures => s.keeps_pictures,
            Self::Cloud => s.cloud,
            Self::Details => s.details,
            Self::Reads => s.reads,
            Self::Smileys => s.smileys,
            Self::Performance => s.performance,
            Self::Tips => s.tips,
            Self::Centred => s.centred,
            Self::Doings => s.doings,
            Self::Bots => s.bots,
            Self::Runs => s.runs,
            Self::Slider => s.slider,
            Self::Inside => s.inside,
            Self::Acts => s.acts,
            Self::Seeks => s.seeks,
            Self::Badges => s.badges,
            Self::Syntax => s.syntax,
            Self::Agenda => s.agenda,
            Self::Maps => s.maps,
            Self::Outputs => s.outputs,
            Self::Replies => s.replies,
            Self::OnlySongs => s.only_songs,
            Self::Toasts => s.toasts,
            Self::ToastWords => s.toast_words,
            Self::Missed => s.missed,
            Self::Rates => s.rates,
            Self::Outside => s.outside,
            Self::Extra(e) => s.extras.has(e),
            Self::Page(t) => !s.left_out.contains(&t),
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
            Self::Links => &mut s.links,
            Self::Google => &mut s.google,
            Self::Mixer => &mut s.mixer,
            Self::History => &mut s.history,
            Self::Chats => &mut s.chats,
            Self::Second => &mut s.second,
            Self::Swipe => &mut s.swipe,
            Self::Calls => &mut s.calls,
            Self::Gives => &mut s.gives,
            Self::Weather => &mut s.weather,
            Self::Intro => &mut s.intro,
            Self::Big => &mut s.big,
            Self::Chimes => &mut s.chimes,
            Self::Aside => &mut s.aside,
            Self::Sky => &mut s.sky,
            Self::Rain => &mut s.rain,
            Self::Texts => &mut s.texts,
            Self::Notebook => &mut s.notebook,
            Self::Clipboard => &mut s.clipboard,
            Self::Loads => &mut s.loads,
            Self::KeepsLoads => &mut s.keeps_loads,
            Self::InCall => &mut s.in_call,
            Self::Listening => &mut s.listening,
            Self::KeepsWords => &mut s.keeps_words,
            Self::Wraps => &mut s.wraps,
            Self::Faces => &mut s.wrap_pictures,
            Self::KeepsPictures => &mut s.keeps_pictures,
            Self::Cloud => &mut s.cloud,
            Self::Details => &mut s.details,
            Self::Reads => &mut s.reads,
            Self::Smileys => &mut s.smileys,
            Self::Performance => &mut s.performance,
            Self::Tips => &mut s.tips,
            Self::Centred => &mut s.centred,
            Self::Doings => &mut s.doings,
            Self::Bots => &mut s.bots,
            Self::Runs => &mut s.runs,
            Self::Slider => &mut s.slider,
            Self::Inside => &mut s.inside,
            Self::Acts => &mut s.acts,
            Self::Seeks => &mut s.seeks,
            Self::Badges => &mut s.badges,
            Self::Syntax => &mut s.syntax,
            Self::Agenda => &mut s.agenda,
            Self::Maps => &mut s.maps,
            Self::Outputs => &mut s.outputs,
            Self::Replies => &mut s.replies,
            Self::OnlySongs => &mut s.only_songs,
            Self::Toasts => &mut s.toasts,
            Self::ToastWords => &mut s.toast_words,
            Self::Missed => &mut s.missed,
            Self::Rates => &mut s.rates,
            Self::Outside => &mut s.outside,
            Self::Said => &mut s.said,
            Self::Comes => &mut s.comes,
            Self::Throws => &mut s.throws,
            Self::Clock => &mut s.clock,
            Self::Home => &mut s.home,
            Self::Along => return along(s),
            Self::Within => return within(s),
            Self::Extra(e) => return s.extras.flip(e),
            Self::Page(t) => {
                match s.left_out.iter().position(|w| *w == t) {
                    Some(i) => _ = s.left_out.remove(i),
                    None => s.left_out.push(t),
                }
                // in the order they have there, as in the file
                return s.left_out.sort_by_key(|t| *t as usize);
            }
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
            Self::Calls,
            Self::Weather,
            Self::Sky,
            Self::Rain,
            Self::Intro,
            Self::Gives,
            Self::Home,
            Self::Big,
            Self::Chimes,
            Self::Aside,
            Self::Texts,
            Self::Notebook,
            Self::Clipboard,
            Self::Loads,
            Self::KeepsLoads,
            Self::InCall,
            Self::Listening,
            Self::KeepsWords,
            Self::Wraps,
            Self::Faces,
            Self::KeepsPictures,
            Self::Details,
            Self::Reads,
            Self::Smileys,
            Self::Centred,
            Self::Doings,
            Self::Bots,
            Self::Runs,
            Self::Slider,
            Self::Inside,
            Self::Badges,
            Self::Syntax,
            Self::Agenda,
            Self::Maps,
            Self::Outputs,
            Self::Replies,
            Self::Tips,
            Self::OnlySongs,
            Self::Toasts,
            Self::ToastWords,
            Self::Missed,
            Self::Rates,
            Self::Outside,
            Self::Acts,
            Self::Seeks,
            Self::Performance,
            Self::Links,
            Self::Google,
            Self::Cloud,
        ];
        rest.into_iter().chain(Extra::ALL.map(Self::Extra)).chain(Tab::EXTRA.map(Self::Page))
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
            Self::Calls => 18,
            Self::Weather => 19,
            Self::Sky => 20,
            Self::Rain => 21,
            Self::Intro => 22,
            Self::Gives => 23,
            Self::Home => 24,
            Self::Big => 25,
            Self::Chimes => 26,
            Self::Aside => 27,
            Self::Texts => 28,
            Self::Notebook => 29,
            Self::Clipboard => 30,
            Self::Loads => 31,
            Self::KeepsLoads => 32,
            Self::InCall => 33,
            Self::Listening => 34,
            Self::KeepsWords => 35,
            Self::Wraps => 36,
            Self::Faces => 37,
            Self::KeepsPictures => 38,
            Self::Details => 39,
            Self::Reads => 40,
            Self::Smileys => 41,
            Self::Centred => 42,
            Self::Doings => 43,
            Self::Bots => 44,
            Self::Runs => 45,
            Self::Slider => 46,
            Self::Inside => 47,
            Self::Badges => 48,
            Self::Syntax => 49,
            Self::Agenda => 50,
            Self::Maps => 51,
            Self::Outputs => 52,
            Self::Replies => 53,
            Self::Tips => 54,
            Self::OnlySongs => 55,
            Self::Toasts => 56,
            Self::ToastWords => 57,
            Self::Missed => 58,
            Self::Rates => 59,
            Self::Outside => 60,
            Self::Acts => 61,
            Self::Seeks => 62,
            Self::Performance => 63,
            Self::Links => 64,
            Self::Google => 65,
            Self::Cloud => 66,
            Self::Extra(e) => Self::EXTRAS + e as usize,
            Self::Page(t) => Self::PAGES + Tab::EXTRA.iter().position(|e| *e == t).unwrap_or(0),
        }
    }
}

/// Lyrics off and on again with a shortcut. What was in their place comes back to
/// where it was, unless someone moved things meanwhile.
#[derive(Debug, Default)]
pub struct Sings {
    /// How things were with them, and how they were left.
    small: Option<[[Thing; 3]; 2]>,
    open: Option<[[Spot; 2]; 2]>,
    /// Where they were when all of them went.
    were: Vec<Toggle>,
}

impl Sings {
    pub const PLACES: [Toggle; 3] = [Toggle::Along, Toggle::Within, Toggle::Reads];

    /// In one of the places, or in all of them. Returns whether they're on now.
    pub fn flip(&mut self, s: &mut Settings, place: Option<Toggle>) -> bool {
        if let Some(t) = place {
            self.one(s, t);
            return t.of(s);
        }
        let on: Vec<_> = Self::PLACES.into_iter().filter(|t| t.of(s)).collect();
        let off = on.is_empty();
        let which = match (off, self.were.is_empty()) {
            (true, true) => Self::PLACES.to_vec(),
            (true, false) => std::mem::take(&mut self.were),
            _ => on.clone(),
        };
        which.iter().for_each(|t| self.one(s, *t));
        self.were = on;
        off
    }

    fn one(&mut self, s: &mut Settings, t: Toggle) {
        let (on, small, wide, open) = (t.of(s), s.small, s.wide, [s.corner, s.foot]);
        t.flip(s);
        match t {
            Toggle::Along if on => self.small = Some([small, s.small]),
            Toggle::Along => {
                if let Some([was, _]) = self.small.take().filter(|[_, left]| *left == small) {
                    (s.small, s.wide) = (was, wide);
                }
            }
            Toggle::Within if on => self.open = Some([open, [s.corner, s.foot]]),
            Toggle::Within => {
                if let Some([was, _]) = self.open.take().filter(|[_, left]| *left == open) {
                    [s.corner, s.foot] = was;
                }
            }
            _ => {}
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

/// And for what's always beside the island.
fn stay(s: &mut Settings, left: bool, l: Lip) {
    let (here, there) =
        if left { (&mut s.left, &mut s.right) } else { (&mut s.right, &mut s.left) };
    if l != Lip::Nothing && *there == l {
        *there = *here;
    }
    *here = l;
}

/// Yes or no, as two things to choose from.
macro_rules! either {
    ($name:ident: $no:literal, $yes:literal) => {
        #[derive(Clone, Copy, PartialEq)]
        struct $name(bool);

        impl $name {
            const ALL: &[Self] = &[Self(false), Self(true)];
            const NAMES: &[&str] = &[$no, $yes];
        }
    };
}

either!(Hides: "Always", "Only on hover");
either!(Own: "The whole PC", "The app that plays");
either!(Below: "From the middle", "From the bottom");

/// The screens follow after this one, as only Windows knows them.
#[derive(Clone, Copy, PartialEq)]
struct Goes;

impl Goes {
    const ALL: &[Self] = &[Self];
    const NAMES: &[&str] = &["Goes with you"];
}

/// The profiles follow after these two.
#[derive(Clone, Copy, PartialEq)]
struct Using;

impl Using {
    const ALL: &[Self] = &[Self];
    const NAMES: &[&str] = &["None", "By the app you’re in"];
}

/// One of a few that fold out, for settings that need no more than that.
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
    Times,
    Sung,
    Lines,
    From,
    /// Where they fade into black.
    Black,
    /// Which one of the screen the island is on.
    Edge,
    Drawn,
    Paint,
    Hears,
    Pair,
    Wheel,
    Middle,
    /// Which screen it's on.
    Screen,
    Colours,
    Paused,
    Turns,
    /// Whether it hides until the pointer rests at the edge.
    Hides,
    /// When long titles glide by.
    Titles,
    /// Whose volume scrolling is for.
    Own,
    /// Where the bars rise from.
    Below,
    Updates,
    /// Which apps may show their songs.
    Who,
    /// What's called out in a song, on the small island.
    Adlibs,
    /// Stars for rude words.
    Censor,
    /// When the song after this one shows.
    Next,
    /// How exactly it's told where the PC is, and in which degrees.
    Near,
    Degrees,
    /// One more card for the overview.
    Deal,
    /// What's always beside the island.
    Left,
    Right,
    /// Which of the profiles is in use.
    Profile,
    Motion,
    Kept,
    /// What a hidden browser does after its download.
    Behind,
    /// How a picked colour is copied.
    Code,
    /// When the big player closes, and any other big page.
    PlayerCloses,
    PageCloses,
    /// What a timer sounds like.
    Rings,
    /// The colours behind a song, an album or an artist.
    Tones,
    /// The colours of changes, and what's beside their lines.
    Dye,
    Beside,
    /// What the calendar starts with, and who opens its places.
    Sight,
    Opens,
    /// The style of the page about the PC.
    Gauges,
    /// What a repository on GitHub tells, in the order of `Matter::ALL`.
    Pulls,
    Reviews,
    Checks,
    Pushes,
    Releases,
    Issues,
    Stars,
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
            Pick::Times => {
                type $kind = Times;
                let $at = $s.times;
                $do
            }
            Pick::Adlibs => {
                type $kind = Adlibs;
                let $at = $s.adlibs;
                $do
            }
            Pick::Censor => {
                type $kind = Censor;
                let $at = $s.censor;
                $do
            }
            Pick::Next => {
                type $kind = Next;
                let $at = $s.next;
                $do
            }
            Pick::Near => {
                type $kind = Near;
                let $at = $s.near;
                $do
            }
            Pick::Degrees => {
                type $kind = Degrees;
                let $at = $s.degrees;
                $do
            }
            Pick::Deal => {
                type $kind = Card;
                let $at = Card::Nothing;
                $do
            }
            Pick::Left => {
                type $kind = Lip;
                let $at = $s.left;
                $do
            }
            Pick::Right => {
                type $kind = Lip;
                let $at = $s.right;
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
            Pick::Edge => {
                type $kind = Edge;
                let $at = $s.edge;
                $do
            }
            Pick::Black => {
                type $kind = Black;
                let $at = $s.black;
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
            Pick::Screen => {
                type $kind = Goes;
                let $at = Goes;
                $do
            }
            Pick::Colours => {
                type $kind = Colours;
                let $at = $s.colours;
                $do
            }
            Pick::PlayerCloses => {
                type $kind = Closes;
                let $at = $s.closes[0];
                $do
            }
            Pick::PageCloses => {
                type $kind = Closes;
                let $at = $s.closes[1];
                $do
            }
            Pick::Rings => {
                type $kind = Rings;
                let $at = $s.rings;
                $do
            }
            Pick::Tones => {
                type $kind = Colours;
                let $at = $s.tones;
                $do
            }
            Pick::Dye => {
                type $kind = Dye;
                let $at = $s.dye;
                $do
            }
            Pick::Beside => {
                type $kind = Beside;
                let $at = $s.beside;
                $do
            }
            Pick::Paused => {
                type $kind = Paused;
                let $at = $s.paused;
                $do
            }
            Pick::Turns => {
                type $kind = Turns;
                let $at = $s.turns;
                $do
            }
            Pick::Hides => {
                type $kind = Hides;
                let $at = Hides($s.hides);
                $do
            }
            Pick::Titles => {
                type $kind = When;
                let $at = $s.titles.when;
                $do
            }
            Pick::Own => {
                type $kind = Own;
                let $at = Own($s.own_volume);
                $do
            }
            Pick::Below => {
                type $kind = Below;
                let $at = Below($s.bars.below);
                $do
            }
            Pick::Updates => {
                type $kind = Updates;
                let $at = $s.updates;
                $do
            }
            Pick::Profile => {
                type $kind = Using;
                let $at = Using;
                $do
            }
            Pick::Motion => {
                type $kind = Motion;
                let $at = $s.motion;
                $do
            }
            Pick::Behind => {
                type $kind = After;
                let $at = $s.behind;
                $do
            }
            Pick::Code => {
                type $kind = Code;
                let $at = $s.code;
                $do
            }
            Pick::Kept => {
                type $kind = Kept;
                let $at = $s.kept;
                $do
            }
            Pick::Who => {
                type $kind = Who;
                let $at = $s.apps.who;
                $do
            }
            Pick::Gauges => {
                type $kind = Gauges;
                let $at = $s.gauges;
                $do
            }
            Pick::Sight => {
                type $kind = Sight;
                let $at = $s.sight;
                $do
            }
            Pick::Opens => {
                type $kind = Maps;
                let $at = $s.opens;
                $do
            }
            Pick::Pulls
            | Pick::Reviews
            | Pick::Checks
            | Pick::Pushes
            | Pick::Releases
            | Pick::Issues
            | Pick::Stars => {
                type $kind = Tell;
                let $at = $s.tells[$pick as usize - Pick::Pulls as usize];
                $do
            }
        }
    };
}

impl Pick {
    pub const ALL: [Self; 61] = [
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
        Self::Times,
        Self::Sung,
        Self::Lines,
        Self::From,
        Self::Black,
        Self::Edge,
        Self::Drawn,
        Self::Paint,
        Self::Pair,
        Self::Wheel,
        Self::Middle,
        Self::Screen,
        Self::Colours,
        Self::Paused,
        Self::Turns,
        Self::Hides,
        Self::Titles,
        Self::Own,
        Self::Below,
        Self::Updates,
        Self::Who,
        Self::Adlibs,
        Self::Censor,
        Self::Next,
        Self::Near,
        Self::Degrees,
        Self::Deal,
        Self::Left,
        Self::Right,
        Self::Profile,
        Self::Motion,
        Self::Kept,
        Self::Behind,
        Self::Code,
        Self::PlayerCloses,
        Self::PageCloses,
        Self::Rings,
        Self::Tones,
        Self::Dye,
        Self::Beside,
        Self::Sight,
        Self::Opens,
        Self::Gauges,
        Self::Pulls,
        Self::Reviews,
        Self::Checks,
        Self::Pushes,
        Self::Releases,
        Self::Issues,
        Self::Stars,
    ];

    /// Which of them is about this, if it's one of those about a repository.
    pub fn tells(self) -> Option<usize> {
        (self as usize).checked_sub(Self::Pulls as usize)
    }

    pub fn names(self) -> &'static [&'static str] {
        let s = Settings::default();
        picked!(self, s, K, _at => K::NAMES)
    }

    /// Which one it is.
    pub fn of(self, s: &Settings) -> usize {
        if self == Self::Profile {
            return match s.uses {
                Uses::None => 0,
                Uses::ByApp => 1,
                Uses::One(i) => i + 2,
            };
        }
        picked!(self, s, K, at => K::ALL.iter().position(|o| *o == at).unwrap_or(0))
    }

    /// Someone wants this one, and what it shows has to be on for that.
    pub fn choose(self, s: &mut Settings, i: usize) {
        match self {
            Self::Deal => match Card::ALL[i] {
                Card::Weather => s.weather = true,
                Card::Notes => s.notebook = true,
                Card::Week => s.listening = true,
                _ => {}
            },
            Self::Left | Self::Right => s.weather |= Lip::ALL[i] == Lip::Weather,
            _ => {}
        }
        self.set(s, i);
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
            Self::Times => s.times = Times::ALL[i],
            Self::Sung => s.sung = Sung::ALL[i],
            Self::Lines => s.lines = Lines::ALL[i],
            Self::From => s.from = From::ALL[i],
            Self::Black => s.black = Black::ALL[i],
            Self::Edge => s.edge = Edge::ALL[i],
            Self::Drawn => s.bars.drawn = Drawn::ALL[i],
            Self::Paint => s.bars.paint = Paint::ALL[i],
            Self::Pair => s.pair = Pair::ALL[i],
            Self::Wheel => s.wheel = Wheel::ALL[i],
            Self::Hears => s.hears = Hears::ALL[i],
            Self::Middle => s.middle = Middle::ALL[i],
            // the island has to go there as well
            Self::Screen => {}
            Self::Who => s.apps.who = Who::ALL[i],
            Self::Adlibs => s.adlibs = Adlibs::ALL[i],
            Self::Censor => s.censor = Censor::ALL[i],
            Self::Next => s.next = Next::ALL[i],
            Self::Near => s.near = Near::ALL[i],
            Self::Deal => _ = add_card(&mut s.cards, Card::ALL[i]),
            Self::Left => stay(s, true, Lip::ALL[i]),
            Self::Right => stay(s, false, Lip::ALL[i]),
            Self::Degrees => s.degrees = Degrees::ALL[i],
            Self::Colours => s.colours = Colours::ALL[i],
            Self::Paused => s.paused = Paused::ALL[i],
            Self::Turns => s.turns = Turns::ALL[i],
            Self::Hides => s.hides = Hides::ALL[i].0,
            Self::Titles => s.titles.when = When::ALL[i],
            Self::Own => s.own_volume = Own::ALL[i].0,
            Self::Below => s.bars.below = Below::ALL[i].0,
            Self::Updates => s.updates = Updates::ALL[i],
            Self::Profile => {
                s.uses = match i {
                    0 => Uses::None,
                    1 => Uses::ByApp,
                    _ => Uses::One(i - 2),
                }
            }
            Self::Motion => s.motion = Motion::ALL[i],
            Self::Kept => s.kept = Kept::ALL[i],
            Self::Behind => s.behind = After::ALL[i],
            Self::Code => s.code = Code::ALL[i],
            Self::PlayerCloses => s.closes[0] = Closes::ALL[i],
            Self::PageCloses => s.closes[1] = Closes::ALL[i],
            Self::Rings => s.rings = Rings::ALL[i],
            Self::Tones => s.tones = Colours::ALL[i],
            Self::Dye => s.dye = Dye::ALL[i],
            Self::Beside => s.beside = Beside::ALL[i],
            Self::Sight => s.sight = Sight::ALL[i],
            Self::Opens => s.opens = Maps::ALL[i],
            Self::Gauges => s.gauges = Gauges::ALL[i],
            Self::Pulls
            | Self::Reviews
            | Self::Checks
            | Self::Pushes
            | Self::Releases
            | Self::Issues
            | Self::Stars => s.tells[self as usize - Self::Pulls as usize] = Tell::ALL[i],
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
    /// The same, only for the song that plays.
    SongEarly,
    /// How many bars there are.
    Bars,
    /// Seconds before the end of a song.
    Soon,
    Letters,
    /// Minutes before a meeting.
    Ahead,
    /// Seconds until the big player closes, and any other big page.
    PlayerFor,
    PageFor,
    /// Of the island's own sounds.
    Loud,
    /// More width while someone sings.
    Roomy,
}

impl Dial {
    pub const ALL: [Self; 24] = [
        Self::Bounce,
        Self::Pace,
        Self::Strength,
        Self::Speed,
        Self::Waves,
        Self::Lively,
        Self::Every,
        Self::Glide,
        Self::Stays,
        Self::After,
        Self::Size,
        Self::Place,
        Self::Notes,
        Self::Wide,
        Self::Early,
        Self::SongEarly,
        Self::Bars,
        Self::Soon,
        Self::Letters,
        Self::Ahead,
        Self::PlayerFor,
        Self::PageFor,
        Self::Loud,
        Self::Roomy,
    ];

    /// How far along its bar it is when nobody touched it.
    pub fn usual(self) -> f32 {
        self.of(&Settings::default())
    }

    /// What it's set to, in words.
    pub fn words(self, s: &Settings) -> String {
        let percent = |part: f32| format!("{:.0}%", part * 100.0);
        match self {
            Self::Stays if s.stays == 0.0 => "Not at all".into(),
            Self::Stays => format!("{:.0} min", s.stays),
            Self::After => format!("{:.1} s", s.after),
            Self::Notes => format!("{:.1} s", s.notes),
            Self::Every => format!("{:.0} s", s.titles.every),
            Self::Soon => format!("{:.0} s", s.soon),
            Self::Letters => format!("{:.0}%", s.letters * 100.0),
            Self::Ahead if s.ahead == 0.0 => "Not at all".into(),
            Self::Ahead => format!("{:.0} min", s.ahead),
            Self::PlayerFor => lasts(s.stays_for[0]),
            Self::PageFor => lasts(s.stays_for[1]),
            Self::Loud if s.loud == 0.0 => "Off".into(),
            Self::Roomy if s.roomy == 0.0 => "None".into(),
            Self::Roomy => format!("+{:.0}", s.roomy),
            Self::Size => percent(s.size),
            Self::Wide => format!("{:.0}", s.wide),
            Self::Bars => s.bars.count.to_string(),
            Self::Early | Self::SongEarly => {
                let own = s.song_early.unwrap_or_default();
                match if self == Self::Early { s.early } else { own } {
                    e if e > 0.0 => format!("{e:.1} s earlier"),
                    e if e < 0.0 => format!("{:.1} s later", -e),
                    _ => "On time".into(),
                }
            }
            Self::Place if s.place == 0.5 => "Middle".into(),
            _ => percent(self.of(s)),
        }
    }

    /// What its two ends mean.
    pub fn ends(self, s: &Settings) -> (&'static str, &'static str) {
        match self {
            Self::Place if s.edge.sideways() => ("Top", "Bottom"),
            Self::Place => ("Left", "Right"),
            Self::Bounce => ("None", "A lot"),
            Self::Strength => ("Faint", "Strong"),
            Self::Waves => ("Straight", "Wavy"),
            Self::Lively => ("Calm", "Wild"),
            Self::Wide => ("Narrow", "Wide"),
            Self::Loud => ("Off", "Loud"),
            Self::Roomy => ("None", "A lot"),
            Self::Size | Self::Letters => ("Small", "Large"),
            _ => ("Slow", "Fast"),
        }
    }

    /// How far along its bar it is after a click on one of its buttons.
    pub fn next(self, s: &Settings, up: bool) -> f32 {
        let step = match self {
            Self::Stays => 1.0 / STAYS,
            Self::After => 0.1 / (AFTER.1 - AFTER.0),
            Self::Notes => 0.5 / (NOTES.1 - NOTES.0),
            Self::Every => 5.0 / (OFTEN.1 - OFTEN.0),
            Self::Early | Self::SongEarly => 0.1 / (2.0 * EARLY),
            Self::Soon => 5.0 / (SOON.1 - SOON.0),
            Self::Letters => 0.05 / (LETTERS.1 - LETTERS.0),
            Self::Ahead => 5.0 / AHEAD,
            // the longer it is, the larger the steps
            Self::PlayerFor | Self::PageFor => {
                let now = s.stays_for[(self == Self::PageFor) as usize];
                let up = up as u8 as f32;
                let step =
                    [5.0, 15.0, 60.0][(now + up > 60.0) as usize + (now + up > 180.0) as usize];
                step / (OPEN.1 - OPEN.0)
            }
            Self::Bars => 1.0 / (BARS.1 - BARS.0) as f32,
            _ => 0.05,
        };
        (self.of(s) + if up { step } else { -step }).clamp(0.0, 1.0)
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
            Self::SongEarly => along(s.song_early.unwrap_or_default(), (-EARLY, EARLY)),
            Self::Soon => along(s.soon, SOON),
            Self::Letters => along(s.letters, LETTERS),
            Self::Ahead => s.ahead / AHEAD,
            Self::PlayerFor => along(s.stays_for[0], OPEN),
            Self::PageFor => along(s.stays_for[1], OPEN),
            Self::Loud => s.loud,
            Self::Roomy => s.roomy / ROOMY,
            Self::Bars => along(s.bars.count as f32, (BARS.0 as f32, BARS.1 as f32)),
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
            Self::SongEarly => {
                s.song_early = Some((along((-EARLY, EARLY)) * 10.0).round() / 10.0);
            }
            Self::Soon => s.soon = along(SOON).round(),
            Self::Letters => s.letters = (along(LETTERS) * 20.0).round() / 20.0,
            Self::Ahead => s.ahead = (part * AHEAD).round(),
            Self::PlayerFor => s.stays_for[0] = along(OPEN).round(),
            Self::PageFor => s.stays_for[1] = along(OPEN).round(),
            Self::Loud => s.loud = (part * 20.0).round() / 20.0,
            Self::Roomy => s.roomy = (part * ROOMY / 10.0).round() * 10.0,
            Self::Bars => s.bars.count = along((BARS.0 as f32, BARS.1 as f32)).round() as u8,
        }
    }
}

/// What the bar for the seconds between two rounds of a title goes to. The file
/// takes longer ones.
const OFTEN: (f32, f32) = (EVERY.0, 120.0);

/// `30 s`, `2 min` or `2 min 15 s`.
fn lasts(seconds: f32) -> String {
    let all = seconds.round() as u32;
    match (all / 60, all % 60) {
        (0, s) => format!("{s} s"),
        (m, 0) => format!("{m} min"),
        (m, s) => format!("{m} min {s} s"),
    }
}

/// How what a button began is going.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Work {
    #[default]
    Rests,
    /// It takes as long as it takes.
    Goes,
    /// So many percent of it are here.
    Gets(u8),
}

/// Something to click in the settings window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Section(Section),
    /// To the page where something is.
    Go(Section),
    Pick(Pick, usize),
    /// Folds out what there is to pick.
    Open(Pick),
    /// One step down or up.
    Step(Dial, bool),
    Look(Look),
    /// Folds the names of the pages in or out.
    Fold,
    /// Back from one app or entry to all of them.
    Back,
    /// The words to look for, which a click removes.
    Search,
    /// Only apps of this kind.
    Kind(Only),
    /// One of the apps on the list, and whether it may be on the island.
    Card(usize),
    Add(usize),
    /// The page of an app, from elsewhere.
    App(Feed),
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
    /// Plays what a timer sounds like.
    Hear,
    /// Shows the introduction once more.
    Guide,
    File,
    /// Everything back to how it came.
    Reset,
    /// One of the programs the island stays over, to be taken off the list, one that
    /// runs and could be on it, and the file of another.
    Leaves(usize),
    Stays(usize),
    Browse,
    /// Deletes everything the island ever saved.
    Delete,
    /// Back to how it came: a number, one of several, and the minutes of a page.
    Usual(Dial),
    UsualPick(Pick),
    /// Those of the timers, or with `true` those of the rounds.
    UsualTimes(bool),
    /// All that's on the small island.
    UsualSmall,
    /// The keys for one thing, and none for it any more.
    Keys(Deed),
    NoKeys(Deed),
    /// Where the words of songs come from.
    Site(usize),
    /// One of those the stats are from.
    Origin(Source),
    /// Tells whoever makes it that something is wrong.
    Report,
    /// Opens the file with what went wrong.
    Written,
    /// Looks for a new version, or installs the one that was found.
    Check,
    /// Shows what's new in this version.
    News,
    /// Opens the licences of the island and of what it uses.
    Licences,
    /// Goes to the history, and shows where all files are.
    Log,
    Files,
    /// One of the places to have the weather of: to name it, to drag it to
    /// another line, and to take it off.
    Place(usize),
    Grip(usize),
    Unplace(usize),
    /// Makes a card of the overview as wide as two or as one, and takes it off.
    Wide(usize),
    Untile(usize),
    /// Towns to look for, one that was found, and wherever the PC is.
    Find,
    Found(usize),
    Here,
    /// Where Windows is told who may know that.
    Location,
    /// Connects Spotify or lets go of it, where it wants to know of the island, and
    /// what to tell it there.
    Spotify,
    Dashboard,
    Address,
    /// Takes back the last change, or that.
    Undo,
    Redo,
    /// One of the profiles: folds out, has another name or goes. Then one of its
    /// apps to take out, one that runs to put in, and the file of another.
    Profile(usize),
    Rename,
    Unprofile,
    Without(usize),
    With(usize),
    BrowseFor,
    NewProfile,
    /// The look as a code or a file, for others or from them.
    CopyLook,
    PasteLook,
    SaveLook,
    OpenLook,
    /// Everything as a file, and what opens that.
    Backup,
    RecoveryKey,
    Passkey,
    Restore,
    /// The same in our cloud.
    Cloud,
    Fetch,
    Wipe,
    /// Adds the calendar whose link was copied, takes one off, and gives it another
    /// colour.
    Calendar,
    Uncalendar(usize),
    /// Connects Google Calendar, or lets go of it.
    Google,
    /// The same for one of these, and how that's done, step by step.
    Feed(Feed),
    Steps(Feed),
    Shade(usize),
    /// Sound may be switched to this one, or not any more.
    Output(usize),
    /// The notifications of this app may show, or not any more.
    Sender(usize),
    /// Where Windows is told whose there are, and who may see them.
    Banners,
    /// Takes the clock of a town off.
    Unclock(usize),
    /// Deletes a saved text.
    Unsnip(usize),
    /// Connects GitHub or lets go of it, and does so once more.
    GitHub,
    Again,
    /// The same with its command line, and which repositories the island may see.
    Gh,
    Repos,
    /// One of the repositories folds out, or goes, and one of its branches counts.
    Watch(usize),
    Unwatch,
    Branch(usize),
    /// Picks a colour from the screen, or reads text there.
    Colour,
    Text,
    /// Shows what was listened to, and forgets that.
    Week,
    Unweek,
    /// The look back.
    Wrap,
    /// Who knows the weather, and where the names of towns are from.
    Forecasts,
    Towns,
}

/// What's open on a page with a list.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Opened {
    /// The list itself.
    #[default]
    List,
    /// An app, whether that's one with hooks or one that tells something by itself,
    /// and how much it did lately.
    Card {
        connects: bool,
        feed: Option<Feed>,
        lately: usize,
    },
    Entry,
}

/// How many there are of what the pages list, and the room for them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    pub screens: usize,
    pub timers: usize,
    /// All apps on the list. Those that are connected come first, and then those
    /// that were there.
    pub cards: usize,
    pub joined: usize,
    pub mine: usize,
    /// Which of them can be connected, a bit for each.
    pub allies: u128,
    /// Lines of the history.
    pub entries: usize,
    pub opened: Opened,
    /// How high the words about privacy are.
    pub words: f32,
    /// What has keys, a bit for each.
    pub keyed: u64,
    /// How far the list was scrolled, and the names in the sidebar.
    pub scroll: f32,
    pub names: f32,
    /// Places to have the weather of, whether one is where the PC is, and what
    /// was found of others.
    pub places: usize,
    /// The cards of the overview.
    pub tiles: usize,
    pub here: bool,
    pub found: usize,
    pub calendars: usize,
    /// Google Calendar is connected.
    pub google: bool,
    /// But with a key that’s only good for the main calendar.
    pub only_main: bool,
    pub outputs: usize,
    pub senders: usize,
    pub snippets: usize,
    /// GitHub is connected, the repositories, which of them is folded out, and the
    /// branches of that one.
    pub linked: bool,
    /// With the island's own app there.
    pub own: bool,
    pub watches: usize,
    pub watch: Option<usize>,
    pub branches: usize,
    /// Towns with a clock on the overview.
    pub clocks: usize,
    /// What isn't as it came: a bit for each number and each pick, and the timers
    /// and rounds.
    pub changed: (u32, u64, [bool; 2]),
    /// Programs the island stays over, and those that could be.
    pub over: usize,
    pub running: usize,
    /// The profiles, which of them is folded out, and the apps of that one.
    pub profiles: usize,
    pub profile: Option<usize>,
    pub with: usize,
    /// The last change can be taken back, or done again.
    pub undo: Option<bool>,
    /// The Microsoft Store sees to the updates.
    pub store: bool,
    /// What was found on all pages.
    pub hits: Hits,
    /// What's folded out.
    pub open: Option<Pick>,
    /// The small island on its page, where what's on it is clicked.
    pub small: Small,
    pub room: Room,
}

/// One line on a page of the settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Line {
    /// What the next ones are about.
    Head(&'static str),
    Toggle(Toggle, &'static str, &'static str),
    Pick(Pick, &'static str, &'static str),
    /// The same with a picture of each, for what's easier to see than to say.
    Show(Pick, &'static str, &'static str),
    /// A bar to drag along.
    Dial(Dial, &'static str, &'static str),
    /// A number with a button on either side.
    Count(Dial, &'static str, &'static str),
    /// Something to do, with a button.
    Do(Part),
    /// Leads to another page.
    Go(Section, &'static str, &'static str),
    /// Leads to the page of an app.
    App(Feed),
    /// Which page the next ones were found on.
    Crumb(Section),
    /// The two shapes of the island.
    Looks,
    Accents,
    Timers,
    Rounds,
    /// Which keys do what while it's open.
    Known,
    Note(&'static str),
    /// A place to have the weather of, where to look for others, and those.
    Place(usize),
    /// A card of the overview.
    Tile(usize),
    /// The page it's on says what for.
    Find(Section),
    /// A program the island stays over, and one that runs.
    Over(usize),
    Runs(usize),
    Found(Section, usize),
    /// A profile, and under the one that's folded out its apps and those that run.
    Profile(usize),
    With(usize),
    RunsFor(usize),
    /// One to have the meetings of.
    Calendar(usize),
    /// Something to play sound on.
    Output(usize),
    /// An app that sent a notification.
    Sender(usize),
    /// A town with a clock.
    City(usize),
    /// A text that's saved for the quick bar.
    Snippet(usize),
    /// A repository, and a branch of the one that's folded out.
    Watch(usize),
    Branch(usize),
}

impl Line {
    fn high(self) -> f32 {
        match self {
            Self::Head(_) | Self::Crumb(_) => 44.0,
            Self::Toggle(..) | Self::Pick(..) | Self::Count(..) | Self::Dial(..) => ROW,
            Self::Do(_) | Self::Go(..) | Self::App(_) | Self::Accents => ROW,
            Self::Show(..) => ROW + 96.0,
            Self::Looks => 110.0,
            Self::Timers | Self::Rounds => 92.0,
            Self::Known => 194.0,
            Self::Note(_) => 24.0,
            Self::Profile(_) | Self::Watch(_) => ROW,
            Self::Tile(_) => 54.0,
            Self::Place(_) | Self::Over(_) | Self::Runs(_) | Self::Calendar(_) => 54.0,
            Self::City(_) | Self::Output(_) | Self::Sender(_) | Self::Snippet(_) => 54.0,
            Self::With(_) | Self::RunsFor(_) | Self::Branch(_) => 48.0,
            Self::Find(_) | Self::Found(..) => 48.0,
        }
    }

    /// It's on a card.
    pub fn boxed(self) -> bool {
        let own = matches!(self, Self::Looks | Self::Timers | Self::Rounds);
        !own && !matches!(self, Self::Head(_) | Self::Crumb(_) | Self::Note(_))
    }

    /// It shares the card of the one above, as it folded out of that.
    fn joins(self, above: Option<(Self, bool)>) -> bool {
        match self {
            Self::With(_) | Self::RunsFor(_) | Self::Branch(_) | Self::Found(..) => true,
            Self::Do(Part::BrowseFor | Part::Rename | Part::Unprofile | Part::Unwatch) => true,
            // these are also there for all repositories
            Self::Pick(p, ..) if p.tells().is_some() => {
                above.is_some_and(|(row, joined)| joined || matches!(row, Self::Watch(_)))
            }
            _ => false,
        }
    }

    /// What it's called and what that means, as far as that's always the same.
    pub fn says(self) -> (&'static str, &'static str) {
        match self {
            Self::Toggle(_, name, about)
            | Self::Pick(_, name, about)
            | Self::Show(_, name, about)
            | Self::Dial(_, name, about)
            | Self::Count(_, name, about)
            | Self::Go(_, name, about) => (name, about),
            Self::Looks => ("Shape", "Grows from the edge, or floats"),
            Self::Accents => ("Accent colour", "Of switches, marks and buttons"),
            Self::Timers => ("Timers", "Minutes to choose from"),
            Self::Rounds => ("Focus", "Minutes of work and of a break"),
            Self::Known => ("Keys once it’s open", ""),
            Self::Do(Part::NewProfile) => ("New profile", "Another look for some apps"),
            Self::Do(Part::CopyLook) => ("Send your look as a code", ""),
            Self::Do(Part::PasteLook) => ("Use a look from a code", ""),
            Self::Do(Part::SaveLook) => ("Save your look as a file", ""),
            Self::Do(Part::OpenLook) => ("Use a look from a file", ""),
            Self::Do(Part::Browse) => ("Stay visible over a full-screen app", ""),
            Self::Do(Part::Spotify) => ("Connect Spotify", "Tells what’s next, and likes songs"),
            Self::Do(Part::Dashboard | Part::Address) => ("Your own Spotify app", ""),
            Self::Do(Part::Origin(_)) => ("Where stats come from", ""),
            Self::Do(Part::Site(_)) => ("Where lyrics come from", ""),
            Self::Do(Part::Location) => ("Location in Windows", ""),
            Self::Do(Part::Banners) => ("Notifications in Windows", ""),
            Self::Do(Part::Forecasts | Part::Towns) => ("Where the weather comes from", ""),
            Self::Do(Part::Calendar) => ("Add a calendar", "Copy its link first"),
            Self::Do(Part::Google) => ("Connect Google Calendar", "See and change your events"),
            Self::Do(Part::GitHub) => ("Connect GitHub", "Your repositories on the island"),
            Self::App(Feed::Obs) => ("OBS", "While you record or stream"),
            Self::App(Feed::Ntfy) => ("ntfy", "Messages from your own scripts"),
            Self::App(Feed::Home) => ("Home Assistant", "What goes on in your smart home"),
            Self::App(Feed::GitLab) => ("GitLab", "Your to-do list there"),
            Self::App(Feed::Microsoft) => {
                ("Outlook and To Do", "Your calendar and tasks at Microsoft")
            }
            Self::App(Feed::Twitch) => ("Twitch", "Who’s live of those you follow"),
            Self::Do(Part::Colour) => ("Pick a colour", "From anywhere on the screen"),
            Self::Do(Part::Text) => {
                ("Copy text from the screen", "Drag a box around it. Windows reads it on your PC")
            }
            Self::Do(Part::Week) => ("Your week", "Songs and artists"),
            Self::Do(Part::Unweek) => ("Delete what was counted", ""),
            Self::Do(Part::Wrap) => ("Your wrap", "Weekly or monthly"),
            Self::Do(Part::Hear) => ("Hear it", "What a timer sounds like"),
            Self::Do(Part::Guide) => ("Show me around", "The introduction"),
            Self::Do(Part::File) => ("Settings file", ""),
            Self::Do(Part::Reset) => ("Reset all settings", ""),
            Self::Do(Part::Backup) => ("Save a backup", "Everything the island knows"),
            Self::Do(Part::RecoveryKey) => ("Recovery key", "Opens your backups"),
            Self::Do(Part::Passkey) => ("Open backups with a passkey", "On your phone"),
            Self::Do(Part::Restore) => ("Restore a backup", ""),
            Self::Do(Part::Cloud) => ("Save to the cloud", "Encrypted, on cloud.islandapp.dev"),
            Self::Do(Part::Fetch) => ("Restore from the cloud", ""),
            Self::Do(Part::Wipe) => ("Delete from the cloud", ""),
            Self::Do(Part::Check) => ("Look for updates", "Version"),
            Self::Do(Part::News) => ("What’s new", ""),
            Self::Do(Part::Licences) => ("Licences", ""),
            Self::Do(Part::Report) => ("Something’s wrong?", "Tell us"),
            Self::Do(Part::Written) => ("Open the log", ""),
            _ => ("", ""),
        }
    }

    /// Other words someone might look for.
    fn more(self) -> &'static str {
        match self {
            Self::Looks => "notch pill floating attached style",
            Self::Accents => "color theme tint",
            Self::Rounds => "pomodoro",
            Self::Known => "keyboard escape tab arrows",
            Self::Show(Pick::Pair, ..) => {
                "joined connected merged together attached apart separate gap lip beside others \
                 second two islands"
            }
            Self::Toggle(Toggle::Second, ..) => "two islands several multiple double beside split",
            Self::Toggle(Toggle::Swipe, ..) => "switch slide touchpad next",
            Self::Toggle(Toggle::Centred, ..) => "center centre middle uneven off side",
            Self::Pick(Pick::Left | Pick::Right, ..) => {
                "side beside lip clock time date day weather battery processor cpu memory ram network \
                 speed task manager"
            }
            Self::Pick(Pick::First | Pick::Middlemost | Pick::Last, ..) => {
                "cover title lyrics bars time order"
            }
            Self::Dial(Dial::Size, ..) => "scale zoom bigger smaller large small",
            Self::Dial(Dial::Place, ..) => "place move left right middle centre center",
            Self::Dial(Dial::Bounce | Dial::Pace, ..) => "animation motion spring slow fast",
            Self::Dial(Dial::Wide, ..) => "wider larger room size",
            Self::Dial(Dial::Letters, ..) => "font text",
            Self::Pick(Pick::Screen, ..) => "monitor display second",
            Self::Pick(Pick::Tabs, ..) => "tabs dots navigation bottom",
            Self::Pick(Pick::Gauges, ..) => {
                "computer cpu ram processor memory disk network task manager btop htop style"
            }
            Self::Toggle(Toggle::Page(Tab::Busy), ..) => {
                "tabs navigation bottom bar remove hide computer cpu ram task manager"
            }
            Self::Toggle(Toggle::Page(_), ..) => "tabs navigation bottom bar remove hide",
            Self::Toggle(Toggle::Clock, ..) => "clock hour",
            Self::Pick(Pick::Hides, ..) => "hide hidden always visible hover auto",
            Self::Count(Dial::After, ..) => "delay hover hide",
            Self::Toggle(Toggle::Comes, ..) => "notification appear hidden",
            Self::Toggle(Toggle::Throws, ..) => "throw swipe drag handle slime",
            Self::Do(Part::Browse) => "fullscreen game video exception exe program",
            Self::Show(Pick::Cover, ..) => "art album picture vinyl round square",
            Self::Pick(Pick::Corner | Pick::Foot, ..) => "place move lyrics bars corner bottom",
            Self::Toggle(Toggle::Extra(Extra::Volume), ..) => "sound loud",
            Self::Toggle(Toggle::Extra(Extra::Bars), ..) => "visualizer visualiser",
            Self::Toggle(Toggle::Extra(Extra::Large) | Toggle::Big, ..) => "focus full expanded",
            Self::Toggle(Toggle::Peek, ..) => "popup notification change",
            Self::Pick(Pick::Titles, ..) => "scroll marquee moving text name",
            Self::Dial(Dial::Glide, ..) => "scroll title text",
            Self::Pick(Pick::Next, ..) | Self::Count(Dial::Soon, ..) => {
                "queue upcoming up next coming"
            }
            Self::Do(Part::Spotify) => "queue login account premium heart playlist",
            Self::Pick(Pick::Sung, ..) => "karaoke word line sync style",
            Self::Pick(Pick::Censor, ..) => "censor explicit swear slurs stars",
            Self::Count(Dial::Early, ..) => "delay offset sync late early bluetooth",
            Self::Count(Dial::SongEarly, ..) => "delay offset sync late early track",
            Self::Pick(Pick::Lines, ..) => "source provider lrclib lastwave",
            Self::Pick(Pick::Colours | Pick::From, ..) => "colors gradient background cover glow",
            Self::Pick(Pick::Edge, ..) => "place move side taskbar top bottom left right dock",
            Self::Pick(Pick::Black, ..) => "gradient direction turn flip black top bottom",
            Self::Show(Pick::Drawn, ..) => "visualizer visualiser dots line look",
            Self::Pick(Pick::Hears, ..) => "discord call listen hear audio sound",
            Self::Toggle(Toggle::Chats, ..) => "claude codex copilot ai agent running",
            Self::Pick(Pick::Turns, ..) => "claude codex notify done finished",
            Self::Toggle(Toggle::Start, ..) => "startup boot autostart sign in login",
            Self::Count(Dial::Notes, ..) => "notification popup duration usb battery",
            Self::Toggle(Toggle::Mixer, ..) => "sound apps mixer",
            Self::Toggle(Toggle::Outputs, ..) => "speakers headphones headset audio device",
            Self::Toggle(Toggle::Toasts, ..) => {
                "toast banner alert popup message mail whatsapp phone windows"
            }
            Self::Toggle(Toggle::ToastWords, ..) => {
                "toast message text content preview private privacy hide sender"
            }
            Self::Toggle(Toggle::Missed, ..) => {
                "inbox unread list toast centre center snooze later"
            }
            Self::Do(Part::Banners) => "toast popup permission allow access focus disturb",
            Self::Toggle(Toggle::Seeks, ..) => "search look launcher spotlight palette clipboard",
            Self::Toggle(Toggle::Rates, ..) => "money exchange rate convert dollar euro calculator",
            Self::Toggle(Toggle::Commands, ..) => "terminal script cli",
            Self::Pick(Pick::Wheel, ..) => "wheel scroll volume mouse",
            Self::Pick(Pick::Own, ..) => "wheel scroll sound mouse",
            Self::Toggle(Toggle::Slider, ..) => "volume loud mixer sound",
            Self::Pick(Pick::Middle, ..) => "mouse wheel button press",
            Self::Do(Part::Reset) => "default restore factory",
            Self::Do(Part::Backup) => "export new pc computer move copy transfer",
            Self::Do(Part::RecoveryKey) => "password code secret encryption",
            Self::Do(Part::Passkey) => "iphone android webauthn fido yubikey security key unlock",
            Self::Do(Part::Restore) => "import new pc computer move transfer load",
            Self::Do(Part::Cloud) => "backup upload online sync",
            Self::Toggle(Toggle::Cloud, ..) => "automatic backup upload online sync daily",
            Self::Do(Part::Fetch) => "backup download online sync new pc computer move",
            Self::Do(Part::Wipe) => "backup remove online",
            Self::Pick(Pick::Updates, ..) => "automatic install upgrade",
            Self::Do(Part::CopyLook | Part::SaveLook) => "share export friend theme copy",
            Self::Do(Part::PasteLook | Part::OpenLook) => "import paste friend theme",
            Self::Do(Part::NewProfile) | Self::Pick(Pick::Profile, ..) => {
                "gaming work game automatic mode preset"
            }
            Self::Pick(Pick::Motion, ..) => "animation reduce accessibility",
            Self::Toggle(Toggle::Texts, ..) => "accessibility font bigger letters zoom",
            Self::Toggle(Toggle::Notebook, ..) => {
                "todo to-do reminder list remember write voice record dictate"
            }
            Self::Toggle(Toggle::Clipboard, ..) => "clipboard history paste copied",
            Self::Toggle(Toggle::Loads | Toggle::KeepsLoads, ..) => "download browser progress",
            Self::Pick(Pick::Code, ..) | Self::Do(Part::Colour) => {
                "color hex rgb hsl eyedropper pipette screen pixel dropper"
            }
            Self::Do(Part::Text) => "ocr read scan recognise recognize extract picture image words",
            Self::Pick(Pick::Behind, ..) => "download browser hidden invisible close",
            Self::Toggle(Toggle::InCall, ..) => {
                "discord teams zoom slack whatsapp call mute microphone voice"
            }
            Self::Pick(Pick::PlayerCloses, ..) | Self::Count(Dial::PlayerFor, ..) => {
                "stay keep open always pinned outside click disappear timer focus"
            }
            Self::Pick(Pick::PageCloses, ..) | Self::Count(Dial::PageFor, ..) => {
                "large bigger stay keep open always pinned outside click disappear timer expanded"
            }
            Self::Dial(Dial::Loud, ..) | Self::Do(Part::Hear) => {
                "sound audio sfx volume loud quiet mute alarm chime"
            }
            Self::Pick(Pick::Rings, ..) => "sound audio sfx alarm ring chime bell mute loud blare",
            Self::Toggle(Toggle::Chimes, ..) => "sound audio sfx notification bell mute",
            Self::Dial(Dial::Roomy, ..) => "wider width larger size lyrics singing",
            Self::Pick(Pick::Tones, ..) => "colors gradient background stats artist dominant",
            Self::Toggle(Toggle::KeepsPictures, ..) => {
                "cache images covers photos offline internet"
            }
            Self::Toggle(Toggle::Details, ..) => "debug logs crash error bug restart why",
            Self::Toggle(Toggle::Performance, ..) => {
                "gpu graphics card resources games lag slow fps power saver battery animation"
            }
            Self::Toggle(Toggle::Smileys, ..) => "emoji emoticons faces happy sad",
            Self::Toggle(Toggle::Tips, ..) => "tooltips hints help labels icons hover meaning",
            Self::Toggle(Toggle::KeepsWords, ..) => "cache offline save words internet",
            Self::Toggle(Toggle::OnlySongs, ..) => "wrapped youtube videos podcasts songs",
            Self::Toggle(Toggle::Faces, ..) => "wrapped covers photos images deezer artists",
            Self::Toggle(Toggle::Wraps, ..) | Self::Do(Part::Wrap) => {
                "wrapped stats statistics review year month week top recap"
            }
            Self::Toggle(Toggle::Listening, ..) | Self::Do(Part::Week | Part::Unweek) => {
                "stats statistics wrapped top songs artists week listening"
            }
            Self::Do(Part::Calendar) => "meeting ics ical google outlook apple events link",
            Self::Do(Part::Google) => "sign in login account gmail events edit sync disconnect",
            Self::Do(Part::GitHub) => "sign in login account authorize token disconnect browser gh",
            Self::App(f) => f.words(),
            Self::Toggle(Toggle::Bots, ..) => "dependabot renovate",
            Self::Toggle(Toggle::Runs, ..) => "ci actions workflow build tests progress",
            Self::Pick(Pick::Dye | Pick::Beside, ..) => {
                "diff colors theme pierre added removed red green color blind gutter"
            }
            Self::Toggle(Toggle::Syntax, ..) => "diff highlighting theme colors",
            Self::Toggle(Toggle::Acts, ..) => "review rerun retry failed checks squash rebase",
            Self::Toggle(Toggle::Inside, ..) => "diff files code open browser tree profile",
            Self::Toggle(Toggle::Badges, ..) => "favicon logo brand avatar picture",
            Self::Pick(p, ..) if p.tells().is_some() => "github repository notification tell",
            Self::Count(Dial::Ahead, ..) => "meeting countdown reminder event calendar",
            Self::Toggle(Toggle::Agenda, ..) => "own events add local offline",
            Self::Toggle(Toggle::Google, ..) => "calendar own create local sync",
            Self::Pick(Pick::Sight, ..) => "day week month map view calendar",
            Self::Toggle(Toggle::Maps, ..) | Self::Pick(Pick::Opens, ..) => {
                "place address trip route google apple bing openstreetmap directions"
            }
            Self::Pick(Pick::Kept, ..) => "delete old days log",
            Self::Do(Part::Report) => "bug feedback issue github help",
            Self::Do(Part::Written) => "debug logs crash error bug file",
            Self::Pick(Pick::Names, ..) => "music track artist text name small",
            Self::Pick(Pick::Deal, ..) => {
                "home widget dashboard tile time weather song timer battery calendar notes week \
                 clocks pc cpu ram start page"
            }
            Self::Toggle(Toggle::Home, ..) => "home first page default dashboard open",
            Self::Pick(Pick::Hand, ..) => "left right artwork album picture position mirror",
            Self::Pick(Pick::Times, ..) => "remaining rest duration total length minus clock end",
            Self::Toggle(Toggle::Extra(Extra::Progress), ..) => {
                "seek timeline position time left bar skip"
            }
            Self::Toggle(Toggle::Extra(Extra::Modes), ..) => "loop random mix order buttons",
            Self::Toggle(Toggle::Extra(Extra::Genius), ..) => "lyrics meaning annotations website",
            Self::Toggle(Toggle::Extra(Extra::Stats), ..) => {
                "statistics plays streams numbers popularity chart kworb"
            }
            Self::Toggle(Toggle::Extra(Extra::Like), ..) => {
                "heart favourite favorite love playlist spotify"
            }
            Self::Toggle(Toggle::Extra(Extra::Icon), ..) => "logo badge spotify source player",
            Self::Do(Part::Origin(_)) => "source provider statistics streams website credits",
            Self::Do(Part::Site(_)) => "source provider website credits",
            Self::Toggle(Toggle::Song, ..) => "music track now playing media hide title",
            Self::Pick(Pick::Paused, ..) => "stop resume hide stay music",
            Self::Count(Dial::Every, ..) => "scroll marquee pause wait repeat title",
            Self::Do(Part::Dashboard | Part::Address) => "developer client id api key account",
            Self::Toggle(Toggle::Along, ..) => "karaoke sing text lines verse",
            Self::Toggle(Toggle::Within, ..) => "karaoke sing text lines verse",
            Self::Toggle(Toggle::Reads, ..) => "karaoke sing text lines verse large fullscreen",
            Self::Toggle(Toggle::Intro, ..) => "song name track start beginning",
            Self::Pick(Pick::Adlibs, ..) | Self::Toggle(Toggle::Calls | Toggle::Aside, ..) => {
                "ad-libs background vocals brackets shouts yeah"
            }
            Self::Toggle(Toggle::Gives, ..) => "ad-libs visualizer room space vocals",
            Self::Dial(Dial::Strength, ..) => "intensity saturation bright vivid opacity glow",
            Self::Dial(Dial::Speed, ..) => "animation motion slow fast flow",
            Self::Dial(Dial::Waves, ..) => "wavy animation bend curve liquid flow",
            Self::Pick(Pick::Paint, ..) => "color visualizer tint white accent cover",
            Self::Count(Dial::Bars, ..) => "visualizer amount count more fewer",
            Self::Pick(Pick::Below, ..) => "visualizer direction up down middle centre center",
            Self::Dial(Dial::Lively, ..) => "visualizer jump sensitivity animation height bounce",
            Self::Toggle(Toggle::Said, ..) => "claude codex prompt question answer message text",
            Self::Toggle(Toggle::Replies, ..) => "claude buttons reply choose question press",
            Self::Count(Dial::Stays, ..) => "claude codex done duration time hide remove minutes",
            Self::Toggle(Toggle::Weather, ..) => "forecast temperature hourly days page",
            Self::Toggle(Toggle::Outside, ..) => "sunrise sunset sun index aqi pollution dust",
            Self::Toggle(Toggle::Sky, ..) => "forecast temperature degrees sun lip idle",
            Self::Toggle(Toggle::Rain, ..) => "umbrella warning notification alert shower",
            Self::Pick(Pick::Degrees, ..) => "celsius fahrenheit temperature unit",
            Self::Pick(Pick::Near, ..) => "privacy gps position accuracy approximate precise",
            Self::Do(Part::Location) => "gps position permission allow privacy",
            Self::Do(Part::Forecasts | Part::Towns) => "source provider website credits forecast",
            Self::Toggle(Toggle::Screenshots, ..) => "capture snip print screen picture image save",
            Self::Toggle(Toggle::Copied, ..) => "clipboard hex url notification paste color",
            Self::Timers => "minutes preset length duration alarm countdown quick",
            Self::Toggle(Toggle::Doings, ..) => "own push commit notification self activity",
            Self::Toggle(Toggle::Caps, ..) => "keyboard key capital letters notification",
            Self::Toggle(Toggle::Links, ..) => "reconnect lost expired failed error sign in login",
            Self::Toggle(Toggle::History, ..) => "log privacy record apps past",
            Self::Do(Part::Guide) => "tutorial help tour welcome onboarding learn",
            Self::Do(Part::File) => "config configuration folder edit backup text",
            Self::Do(Part::Check) => "upgrade version new download latest",
            Self::Do(Part::News) => "changelog release notes changes version",
            Self::Do(Part::Licences) => "license open source credits legal libraries",
            _ => "",
        }
    }
}

/// What most rows take, and what's between two of them.
const ROW: f32 = 66.0;
const GAP: f32 = 6.0;
/// Where the words of a row start, after its icon.
pub const IN: f32 = 58.0;

/// The words in a text, without capitals and accents, as not everyone types those.
/// Pages and rows of the settings with a name that `at` knows, and where in it.
pub fn by_name(at: impl Fn(&str) -> Option<usize>) -> Vec<(usize, Match)> {
    let n = Counts { screens: 2, ..Counts::default() };
    let mut all: Vec<(usize, Match)> = Vec::new();
    for s in Section::ALL.into_iter().filter(|s| *s != Section::Find) {
        let page = s.name();
        all.extend(at(page).map(|i| (i, Match::Setting(s, page))));
        if s == Section::Apps {
            all.extend(Feed::ALL.iter().filter_map(|f| Some((at(f.name())?, Match::App(*f)))));
        }
        for row in rows(s, &n) {
            let name = row.says().0;
            let thing = match row {
                Line::Toggle(t, ..) if t != Toggle::Start => Match::Switch(t, name),
                Line::Toggle(..) | Line::Pick(..) | Line::Show(..) => Match::Setting(s, name),
                Line::Dial(..) | Line::Count(..) => Match::Setting(s, name),
                _ => continue,
            };
            all.extend(at(name).map(|i| (i, thing)));
        }
    }
    all
}

fn split(text: &str) -> Vec<String> {
    let plain = |c| match c {
        'á' | 'à' | 'â' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'î' | 'ï' => 'i',
        'ó' | 'ô' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        c => c,
    };
    let text: String = text.to_lowercase().chars().map(plain).collect();
    let words = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty());
    words.map(Into::into).collect()
}

/// Words that mean about the same, a line for each meaning.
static ALIKE: LazyLock<Vec<Vec<String>>> =
    LazyLock::new(|| include_str!("alike.txt").lines().map(split).collect());

/// The start of a word, unless it's so short that it starts many others.
fn starts(word: &str, with: &str) -> bool {
    word == with || with.chars().count() > 3 && word.starts_with(with)
}

/// Other words for one, also while it's still being typed or with another ending.
fn alike(word: &str) -> Vec<&'static String> {
    let is = |w: &String| starts(w, word) || starts(word, w) && word.len() - w.len() < 4;
    ALIKE.iter().filter(|line| line.iter().any(is)).flatten().collect()
}

/// What's found on all pages at most.
const MOST: usize = 12;

/// The rows on all pages that fit what someone looks for, the best first.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hits {
    asked: bool,
    all: [Option<(Section, Line)>; MOST],
}

impl Hits {
    /// Of those with the most of the words, whatever has them in its name comes
    /// first. So "joined by others" finds "Joined", even if no one says "others".
    pub fn of(words: &str, n: &Counts) -> Self {
        const SMALL: [&str; 17] = [
            "the", "a", "an", "of", "by", "to", "on", "in", "is", "it", "and", "or", "for", "my",
            "with", "how", "i",
        ];
        let mut asks = split(words);
        if asks.is_empty() {
            return Self::default();
        }
        if asks.iter().any(|w| !SMALL.contains(&w.as_str())) {
            asks.retain(|w| !SMALL.contains(&w.as_str()));
        }
        let asks: Vec<_> = asks.into_iter().map(|w| (alike(&w), w)).collect();
        // half a word is enough, and so is "connected" for "connect"
        let has = |text: &[String], ask: &String| {
            let fits = |w: &String| {
                w.starts_with(ask) || w.chars().count() > 3 && ask.starts_with(w.as_str())
            };
            text.iter().any(fits)
        };
        let points = |texts: &[(&str, usize)]| {
            let texts: Vec<_> = texts.iter().map(|(t, p)| (split(t), *p)).collect();
            // another word for it counts half
            let there = |(others, ask): &(Vec<&String>, String)| -> Vec<usize> {
                let much = |(t, p): &(Vec<String>, usize)| match has(t, ask) {
                    true => Some(*p),
                    false => others
                        .iter()
                        .any(|o| t.iter().any(|w| starts(w, o)))
                        .then_some((p / 2).max(1)),
                };
                texts.iter().filter_map(much).collect()
            };
            let found: Vec<_> = asks.iter().filter_map(|a| there(a).into_iter().max()).collect();
            // whatever says it more than once is more about that
            let all = asks.iter().flat_map(there).sum::<usize>();
            (found.len(), found.iter().sum::<usize>(), all)
        };
        let mut all = Vec::new();
        let plain = Counts { screens: n.screens, store: n.store, ..Counts::default() };
        for s in Section::ALL.into_iter().filter(|s| *s != Section::Find) {
            let page = Line::Go(s, s.name(), s.about());
            let path = s.path();
            let texts = [(s.name(), 5), (s.more(), 4), (&path, 2), (s.about(), 1)];
            all.push((points(&texts), s, page));
            let mut head = "";
            // the apps with a page of their own there
            let own = Feed::ALL.into_iter().filter(|_| s == Section::Apps).map(Line::App);
            for row in rows(s, &plain).into_iter().chain(own) {
                match row {
                    Line::Head(words) => head = words,
                    Line::Go(..) => {}
                    Line::App(_) if s != Section::Apps => {}
                    row if row.says().0.is_empty() => {}
                    row => {
                        let (name, about) = row.says();
                        let names = match row {
                            Line::Pick(p, ..) | Line::Show(p, ..) => p.names().join(" "),
                            _ => String::new(),
                        };
                        let texts = [
                            (name, 6),
                            (row.more(), 4),
                            (&names, 3),
                            (head, 2),
                            (&path, 2),
                            (about, 1),
                        ];
                        all.push((points(&texts), s, row));
                    }
                }
            }
        }
        all.sort_by_key(|(points, ..)| std::cmp::Reverse(*points));
        let best = all[0].0;
        all.retain(|((words, points, _), ..)| {
            *words > 0 && *words == best.0 && points * 2 >= best.1
        });
        let mut hits = Self { asked: true, ..Self::default() };
        for (to, (_, s, row)) in hits.all.iter_mut().zip(all) {
            *to = Some((s, row));
        }
        hits
    }

    /// What was found, page by page, or all pages while nobody asked.
    fn rows(&self) -> Vec<Line> {
        if !self.asked {
            let mut list = Vec::new();
            for s in &Section::ALL[1..] {
                let head = Section::GROUPS.iter().find(|(_, first)| first == s);
                list.extend(head.map(|(words, _)| Line::Head(words)));
                list.push(Line::Go(*s, s.name(), s.about()));
            }
            return list;
        }
        let all = || self.all.iter().flatten();
        let is_page = |row: &Line| matches!(row, Line::Go(..));
        let mut list = Vec::new();
        let mut shown = Vec::new();
        for (s, _) in all().filter(|(_, row)| !is_page(row)) {
            if !shown.contains(s) {
                shown.push(*s);
                list.push(Line::Crumb(*s));
                let there = all().filter(|(o, row)| o == s && !is_page(row));
                list.extend(there.map(|(_, row)| *row));
            }
        }
        // a whole page, unless something on it leads there already
        let pages: Vec<_> =
            all().filter(|(s, r)| is_page(r) && !shown.contains(s)).map(|(_, r)| *r).collect();
        if !pages.is_empty() {
            let first = all().next().is_some_and(|(s, r)| is_page(r) && !shown.contains(s));
            let at = if first { 0 } else { list.len() };
            list.splice(at..at, std::iter::once(Line::Head("Pages")).chain(pages));
        }
        if list.is_empty() {
            list.push(Line::Note(
                "Nothing fits that. Try one word, like “size”, “lyrics” or “joined”.",
            ));
        }
        list
    }

    /// The page of something that was found.
    pub fn page_of(&self, dial: Option<Dial>, part: Option<Part>) -> Option<Section> {
        let is = |row: &Line| match (*row, part) {
            (Line::Dial(d, ..) | Line::Count(d, ..), None) => dial == Some(d),
            (Line::Toggle(t, ..), Some(Part::Toggle(o))) => t == o,
            (Line::Pick(p, ..) | Line::Show(p, ..), Some(Part::Pick(o, _))) => p == o,
            (Line::Accents, Some(Part::Pick(o, _))) => o == Pick::Accent,
            (Line::Looks, Some(Part::Look(_))) => true,
            (Line::Timers | Line::Rounds, Some(Part::Less(_) | Part::More(_))) => true,
            (Line::Timers | Line::Rounds, Some(Part::UsualTimes(_))) => true,
            _ => false,
        };
        self.all.iter().flatten().find(|(_, row)| is(row)).map(|(s, _)| *s)
    }
}

/// What a page has from top to bottom. Every name says what it's about without
/// the heading above it, as it can also be found from elsewhere.
pub fn rows(section: Section, n: &Counts) -> Vec<Line> {
    use Line::{App, Count, Do, Go, Head, Note, Show};
    let toggle = Line::Toggle;
    let pick = Line::Pick;
    let dial = Line::Dial;
    match section {
        Section::Find => n.hits.rows(),
        Section::Look => {
            let mut list = vec![
                Line::Looks,
                Head("Size and position"),
                dial(Dial::Size, "Size", "Of the whole island, with everything on it"),
                pick(Pick::Edge, "Edge of the screen", "At the bottom it sits on the taskbar"),
                dial(Dial::Place, "Position", "Along that edge"),
            ];
            if n.screens > 1 {
                list.push(pick(Pick::Screen, "Screen", "The one the island is on"));
            }
            list.extend([
                Head("Colour"),
                Line::Accents,
                Head("Movement"),
                dial(Dial::Bounce, "Bounce", "How much it springs when it changes"),
                dial(Dial::Pace, "Speed of movement", "How fast it opens and closes"),
                pick(Pick::Motion, "Animations", "Without them, everything is just there"),
            ]);
            list
        }
        Section::Small => vec![
            Head("While a song plays"),
            pick(Pick::First, "Left end", "What’s there on the small island"),
            pick(Pick::Middlemost, "Middle", "Lyrics have the most room here"),
            pick(Pick::Last, "Right end", ""),
            pick(Pick::Names, "Song title", "Also in place of lyrics, for songs without them"),
            dial(Dial::Wide, "Width of the small island", "More room for titles and lyrics"),
            Head("While nothing is going on"),
            toggle(Toggle::Clock, "Show the time", "Instead of an empty island"),
            Go(Section::Weather, "Show the weather", "Turn it on under Weather"),
        ],
        Section::Beside => vec![
            Head("When two things happen at once"),
            toggle(
                Toggle::Second,
                "Show a second island",
                "Such as a timer beside the song, or whoever needs you",
            ),
            Show(
                Pick::Pair,
                "How the two sit together",
                "Also for the next song, and what always stays there",
            ),
            toggle(
                Toggle::Centred,
                "Keep all of them centred",
                "Otherwise the first stays in the middle, with the others beside it",
            ),
            toggle(
                Toggle::Swipe,
                "Swipe to switch between things",
                "Drag it, two fingers on a touchpad, or Shift and the wheel",
            ),
            Head("Always beside the island"),
            pick(Pick::Left, "On the left side", "Stays there on a small island of its own"),
            pick(Pick::Right, "On the right side", "Makes room when a second thing happens"),
            Go(
                Section::Spotify,
                "The next song",
                "When it shows, here and in the big player, is under Spotify",
            ),
        ],
        Section::Overview => {
            let mut list = vec![Head("Cards on the overview")];
            list.extend((0..n.tiles).map(Line::Tile));
            list.push(pick(
                Pick::Deal,
                "Add a card",
                "Drag them to where you like, also on the island",
            ));
            list.extend([
                Head("When you open the island"),
                toggle(
                    Toggle::Home,
                    "Always start with the overview",
                    "Otherwise only while nothing is going on",
                ),
                Head("World clocks, on a card"),
            ]);
            list.extend((0..n.clocks).map(Line::City));
            if n.clocks < CITIES {
                list.push(Line::Find(section));
                list.extend((0..n.found).map(|i| Line::Found(section, i)));
            }
            list
        }
        Section::Pages => {
            let page = |t, name, about| toggle(Toggle::Page(t), name, about);
            vec![
                Head("Pages at the bottom"),
                pick(Pick::Tabs, "Page buttons", "Before you move the pointer down to them"),
                page(Tab::Music, "Page for music", "Without it, a shortcut still opens it"),
                page(Tab::Going, "Page for what’s going on", ""),
                page(Tab::Shelf, "Page for the shelf", ""),
                page(Tab::Clock, "Page for timers", ""),
                page(Tab::Controls, "Page for the controls", ""),
                page(Tab::Busy, "Page for the PC", "Processor, memory, network and busy apps"),
                pick(Pick::Gauges, "Style of the PC page", "The big island shows more of it"),
                Head("Big island, for any page"),
                Go(
                    Section::Keys,
                    "Its shortcut",
                    "Opens the island large, or enlarges what’s open",
                ),
                pick(
                    Pick::PageCloses,
                    "The big island closes",
                    "Escape and its shortcut always work",
                ),
                Count(Dial::PageFor, "The big island stays for", "After the pointer left it"),
            ]
        }
        Section::Profiles => {
            let mut list = vec![
                pick(
                    Pick::Profile,
                    "Profile in use",
                    "What you change about look and hiding is kept in it",
                ),
                Head("Your profiles"),
            ];
            for i in 0..n.profiles {
                list.push(Line::Profile(i));
                if n.profile == Some(i) {
                    list.extend((0..n.with).map(Line::With));
                    if n.with < APPS {
                        list.extend((0..n.running).map(Line::RunsFor));
                        list.push(Do(Part::BrowseFor));
                    }
                    list.extend([Do(Part::Rename), Do(Part::Unprofile)]);
                }
            }
            if n.profiles < PROFILES {
                list.push(Do(Part::NewProfile));
            }
            list.extend([
                Head("Share how it looks"),
                Do(Part::CopyLook),
                Do(Part::PasteLook),
                Do(Part::SaveLook),
                Do(Part::OpenLook),
                Note("It’s only about the look. Nothing about you, your apps or places is in it."),
            ]);
            list
        }
        Section::Hiding => {
            let mut list = vec![
                Head("When you see it"),
                pick(Pick::Hides, "Show the island", "On hover means resting at its edge"),
                Count(
                    Dial::After,
                    "Time until it comes out",
                    "How long the pointer rests at the edge",
                ),
                toggle(
                    Toggle::Comes,
                    "Come out when something needs you",
                    "A question, your turn, a timer, or something that’s done",
                ),
                toggle(
                    Toggle::Throws,
                    "Push it away to hide it",
                    "Take the handle that comes out of it, and push it into the edge",
                ),
                Head("In full screen it hides, except over these apps"),
            ];
            list.extend((0..n.over).map(Line::Over));
            if n.over < OVER {
                list.push(Do(Part::Browse));
                if n.running > 0 {
                    list.push(Head("Running right now, click one to add it"));
                    list.extend((0..n.running).map(Line::Runs));
                }
            }
            list.extend([
                Head("Good to know"),
                Note("To bring it back, rest the pointer at the edge, where it was."),
                Note("To hide it for an hour, right-click it."),
                Note("To always have it there again, pull it out."),
                Note("Some games take the whole screen for themselves, and cover it anyway."),
            ]);
            list
        }
        Section::Player => {
            let extra = |e: Extra, name, about| toggle(Toggle::Extra(e), name, about);
            vec![
                Head("Cover"),
                Show(Pick::Cover, "Shape of the cover", "A record turns while the song plays"),
                pick(Pick::Hand, "Side of the cover", ""),
                Head("Where bars and lyrics go"),
                pick(Pick::Corner, "Beside the title", "In the upper corner"),
                pick(Pick::Foot, "Below the buttons", "There’s more room for lyrics here"),
                Head("What the player has"),
                extra(Extra::Bars, "Moving bars", "They follow the music"),
                extra(Extra::Volume, "Volume", "Drag it, or click the speaker for silence"),
                extra(Extra::Progress, "Progress", "How far the song is. Click it to go elsewhere"),
                pick(
                    Pick::Times,
                    "Time beside the progress",
                    "A click on it in the player changes it too",
                ),
                extra(Extra::Modes, "Shuffle and repeat", "If the app that plays can do that"),
                extra(Extra::Genius, "Genius button", "Opens the page of the song on Genius"),
                extra(Extra::Stats, "Stats button", "Streams, release, album and artist"),
                extra(Extra::Icon, "App icon", "On the corner of the cover"),
            ]
        }
        Section::Large => vec![
            Head("How it opens and closes"),
            toggle(
                Toggle::Extra(Extra::Large),
                "Button for the big player",
                "It has a large cover, and all of the lyrics",
            ),
            toggle(Toggle::Big, "Always open the big player", "Instead of the usual one"),
            pick(
                Pick::PlayerCloses,
                "The big player closes",
                "Escape and its shortcut always work",
            ),
            Count(Dial::PlayerFor, "The big player stays for", "After the pointer left it"),
            Head("What’s sung"),
            toggle(Toggle::Reads, "Lyrics in the big player", "The bars are there without them"),
            dial(Dial::Letters, "Lyrics size in the big player", ""),
            toggle(
                Toggle::Aside,
                "Adlibs on a line of their own",
                "In the big player, below the line they belong to",
            ),
        ],
        Section::Songs => vec![
            Head("On the small island"),
            toggle(
                Toggle::Song,
                "Show the song while it plays",
                "Without this, only when you open the island",
            ),
            toggle(
                Toggle::Peek,
                "Show each new song for a moment",
                "Cover and title, even if the song is hidden otherwise",
            ),
            pick(Pick::Paused, "When you pause", "What happens to the song on the island"),
            Head("Long titles"),
            pick(Pick::Titles, "Titles that don’t fit", "Gliding by lets you read all of them"),
            dial(Dial::Glide, "Gliding speed", ""),
            Count(Dial::Every, "Time between two rounds", "Before a title glides by again"),
        ],
        Section::Spotify => vec![
            Head("Connect Spotify for the next song, likes and playlists"),
            Do(Part::Spotify),
            Do(Part::Dashboard),
            Do(Part::Address),
            Note(
                "Without that, the next song is only there while you play an album in order, thanks to Deezer.",
            ),
            Head("Next song"),
            pick(
                Pick::Next,
                "Show the next song",
                "Beside the island and in the big player. Click it to go there",
            ),
            Count(Dial::Soon, "How early it shows", "Before the end of the song that plays"),
            Head("In the player"),
            toggle(
                Toggle::Extra(Extra::Like),
                "Like button",
                "For songs from Spotify, once it’s connected",
            ),
            Head("Volume"),
            toggle(
                Toggle::Slider,
                "Move Spotify’s own slider",
                "In steps of 10, as in Spotify. Otherwise it’s the volume Windows has for it",
            ),
        ],
        Section::Wraps => vec![
            Head("What you listen to"),
            toggle(
                Toggle::Listening,
                "Count your songs",
                "For a list of the week. It never leaves this PC",
            ),
            Do(Part::Week),
            toggle(
                Toggle::Wraps,
                "Weekly and monthly wraps",
                "Remembers every play for 100 days, with album, colour and skips. Only on this PC",
            ),
            toggle(
                Toggle::Faces,
                "Pictures in your wraps",
                "When you open one, your top songs and artists are looked up at Deezer",
            ),
            toggle(
                Toggle::OnlySongs,
                "Only count music",
                "Videos in a browser count once it’s clear that they’re songs",
            ),
            Do(Part::Wrap),
            Do(Part::Unweek),
        ],
        Section::Lyrics => vec![
            Head("Where you see them"),
            toggle(Toggle::Along, "Lyrics on the small island", "Where the title is otherwise"),
            toggle(Toggle::Within, "Lyrics in the open player", "Below its buttons"),
            Go(Section::Large, "In the big player", "Also how large they are there"),
            dial(
                Dial::Roomy,
                "Extra width for lyrics",
                "The small island grows only while someone sings",
            ),
            Head("How they look"),
            pick(
                Pick::Sung,
                "Lyrics light up",
                "Line by line, if a song has no time for each word",
            ),
            pick(Pick::Censor, "Stars for rude words", ""),
            toggle(
                Toggle::Intro,
                "Show the title beside them first",
                "If a song is sung before you can read its name",
            ),
            Head("Adlibs, such as (yeah)"),
            pick(
                Pick::Adlibs,
                "Adlibs on the small island",
                "By the bars they’re there before they’re sung",
            ),
            toggle(
                Toggle::Gives,
                "Hide the bars in songs with adlibs",
                "The lyrics have the room until something is called out",
            ),
            toggle(Toggle::Calls, "Adlibs in the open player", "In their line, in brackets"),
            Head("Timing"),
            Count(
                Dial::Early,
                "Timing of all lyrics",
                "If they never fit the sound, as with some headphones",
            ),
            Count(
                Dial::SongEarly,
                "Timing for this song",
                "On top of that, and it’s remembered for each song",
            ),
        ],
        Section::Sources => vec![
            Head("Where lyrics come from"),
            pick(Pick::Lines, "Look for lyrics at", "Only while they’re on the island"),
            toggle(
                Toggle::KeepsWords,
                "Keep lyrics for 30 days",
                "A song you play again needs no internet for them",
            ),
            Do(Part::Site(0)),
            Do(Part::Site(1)),
            Head("Where stats come from"),
            Do(Part::Origin(Source::Kworb)),
            Do(Part::Origin(Source::Deezer)),
            Do(Part::Origin(Source::Wikipedia)),
            Head("Where the weather comes from"),
            Do(Part::Forecasts),
            Do(Part::Towns),
        ],
        Section::Colours => vec![
            Head("Colours behind the song"),
            pick(Pick::Colours, "Background", "Off is plain black"),
            pick(Pick::From, "Colours taken from", ""),
            pick(Pick::Black, "Black part", "Where the colours fade into black"),
            Head("Strength and movement"),
            dial(Dial::Strength, "Strength of the colours", ""),
            dial(Dial::Speed, "Speed of the colours", ""),
            dial(Dial::Waves, "Waves in the colours", "How much they bend"),
            Head("Pages of songs, albums and artists"),
            pick(Pick::Tones, "Their background", "In the colours of their picture"),
        ],
        Section::Bars => vec![
            Head("How they look"),
            Show(Pick::Drawn, "Style of the bars", ""),
            pick(Pick::Paint, "Colour of the bars", ""),
            Count(Dial::Bars, "Number of bars", "On the small island. The player has more"),
            pick(Pick::Below, "Bars grow", ""),
            Head("How they follow the music"),
            dial(Dial::Lively, "Movement of the bars", "How much they jump"),
            pick(Pick::Hears, "Bars listen to", "Only the player leaves out calls and games"),
        ],
        Section::Chats => vec![
            Head("Coding agents"),
            toggle(Toggle::Chats, "Show your chats", "Which ones work, and whose turn it is"),
            toggle(
                Toggle::Said,
                "Show what you ask and what they answer",
                "On the page of a chat. It’s never saved",
            ),
            toggle(
                Toggle::Replies,
                "Answer Claude’s app from the island",
                "Shows the buttons below its last answer, and presses the one you choose there",
            ),
            pick(Pick::Turns, "When it’s your turn", "What the island does"),
            Count(Dial::Stays, "Keep finished chats for", "Then they leave the island"),
            Head("Calls"),
            toggle(
                Toggle::InCall,
                "Show calls",
                "How long you’re in one, and a button for your microphone",
            ),
            Note("In Discord, Teams, Zoom, your browser or any other app that calls."),
            Head("More about chats"),
            Go(Section::Apps, "Connect Claude Code, Codex or Copilot", "Under Apps, once for each"),
            Go(Section::Beside, "A chat beside the song", "Under Side islands, with a second one"),
        ],
        Section::Shelf => vec![
            Head("What’s on the shelf"),
            toggle(
                Toggle::Screenshots,
                "Keep new screenshots on the shelf",
                "They stay in their folder as well",
            ),
            toggle(
                Toggle::Notebook,
                "Quick notes",
                "Type a line, and it stays until you tick it off",
            ),
            toggle(
                Toggle::Clipboard,
                "Keep what you copied",
                "The last 50, also pictures, until the island quits. Passwords from managers are skipped",
            ),
            Head("When you copy something"),
            toggle(
                Toggle::Copied,
                "Show copied colours and links",
                "Click a link’s note to open it",
            ),
            Head("Everything else you keep"),
            Go(Section::Loads, "Finished downloads", "Put them with your files, under Downloads"),
            Go(Section::Tools, "Snippets and colours", "Under Quick bar and tools"),
        ],
        Section::Tools => {
            let mut list = vec![
                Head("Colours from the screen"),
                Do(Part::Colour),
                pick(Pick::Code, "Copied as", "The last ones stay under Copied on the shelf"),
                Head("Text from the screen"),
                Do(Part::Text),
                Head("Quick bar"),
                toggle(
                    Toggle::Rates,
                    "Currencies in the quick bar",
                    "Type 20 usd in eur. The rates of the day come from the internet",
                ),
                toggle(
                    Toggle::Seeks,
                    "Find your things too",
                    "Settings, snippets, notes and copied text, as you type a word of them",
                ),
                Head("Snippets"),
            ];
            list.extend((0..n.snippets).map(Line::Snippet));
            list.extend([
                Note("Type ;mail = and your address in the quick bar to save it, and ;mail to copy it."),
                Note("With only ;mail, it saves what you copied last, if there’s no snippet yet."),
            ]);
            list
        }
        Section::Loads => vec![
            Head("While your browser downloads something"),
            toggle(
                Toggle::Loads,
                "Show downloads",
                "How much is there and how fast, and the last ones on the shelf",
            ),
            toggle(
                Toggle::KeepsLoads,
                "Put finished downloads with your files",
                "They stay in their folder as well",
            ),
            Head("Downloads in the background"),
            pick(
                Pick::Behind,
                "A hidden browser, when it’s done",
                "Click the note of a download to hide its browser",
            ),
            Note("A browser that’s closed stops downloading. This one is only out of sight."),
            Note("It comes back if a download stops, and when the island quits."),
        ],
        Section::Timers => vec![
            Head("Timers to choose from"),
            Line::Timers,
            Head("A round of focus"),
            Line::Rounds,
            Head("When the time is up"),
            pick(Pick::Rings, "When a timer ends", "The island shows it either way"),
            Do(Part::Hear),
            Go(Section::Sound, "Island volume", "How loud that is, under Sound"),
        ],
        Section::Calendar => {
            let mut list = vec![Head("Your calendars")];
            list.extend((0..n.calendars).map(Line::Calendar));
            if n.calendars < CALENDARS {
                list.push(Do(Part::Calendar));
            }
            if n.calendars > 0 {
                list.push(Note("Click the dot of a calendar to give it another colour."));
            } else if !n.google {
                list.push(toggle(
                    Toggle::Agenda,
                    "Use it without a link",
                    "For what you add yourself, which stays on this PC",
                ));
            }
            list.extend([Head("Google Calendar"), Do(Part::Google)]);
            if n.google {
                list.push(toggle(
                    Toggle::Google,
                    "Add new events to Google",
                    "Otherwise they stay on this PC",
                ));
            }
            list.push(Note(match n.only_main {
                true => "Only your main calendar. Disconnect and connect again to see the others.",
                false => "You see the calendars that are ticked at Google.",
            }));
            list.extend([Head("Outlook"), App(Feed::Microsoft)]);
            list.extend([
                Head("Days and places"),
                pick(
                    Pick::Sight,
                    "The big island starts with",
                    "Its other views are one click away",
                ),
                toggle(
                    Toggle::Maps,
                    "Show places on a map",
                    "OpenStreetMap learns which part of the world you look at",
                ),
                pick(Pick::Opens, "Open places in", "In your browser, with a click"),
                Head("Before a meeting"),
                Count(
                    Dial::Ahead,
                    "Count down to it for",
                    "Then there’s a button to join, for Teams, Zoom, Meet and others",
                ),
                Head("Where to find the link"),
                Note("Google: Settings, your calendar, then its secret address in iCal format."),
                Note("Outlook: Settings, Shared calendars, publish one, and copy its ICS link."),
                Note("Apple: share a calendar publicly, and copy that link."),
                Note("Whoever has such a link sees your calendar. It’s kept locked on this PC."),
            ]);
            list
        }
        Section::GitHub => {
            let mut list = vec![Do(Part::GitHub)];
            if n.linked {
                list.push(Do(Part::Again));
                list.extend(n.own.then_some(Do(Part::Repos)));
            } else {
                list.push(Do(Part::Gh));
            }
            list.push(Head("Your repositories"));
            let tells = |list: &mut Vec<Line>, branches: usize| {
                for m in Matter::ALL {
                    let p = Pick::ALL.into_iter().find(|p| p.tells() == Some(m as usize));
                    list.extend(p.map(|p| pick(p, m.name(), m.about())));
                    if m == Matter::Pushes {
                        list.extend((0..branches).map(Line::Branch));
                    }
                }
            };
            for i in 0..n.watches {
                list.push(Line::Watch(i));
                if n.watch == Some(i) {
                    tells(&mut list, n.branches);
                    list.push(Do(Part::Unwatch));
                }
            }
            if n.watches < github::MOST {
                list.push(Line::Find(section));
                list.extend((0..n.found).map(|i| Line::Found(section, i)));
            }
            if n.watch.is_none_or(|i| i >= n.watches) {
                list.push(Head("What a new one tells you"));
                tells(&mut list, 0);
            }
            list.extend([
                Head("On the island"),
                toggle(
                    Toggle::Runs,
                    "Show checks while they run",
                    "Those of your pull requests, beside whatever else is going on",
                ),
                toggle(
                    Toggle::Doings,
                    "Also tell me what I did",
                    "Such as your own pushes, from this PC or another",
                ),
                toggle(
                    Toggle::Bots,
                    "Also tell me what bots do",
                    "Such as new versions of libraries",
                ),
                toggle(
                    Toggle::Badges,
                    "Icons from the repositories",
                    "Their favicon or logo if there’s one, instead of GitHub’s picture",
                ),
                Go(
                    Section::Changes,
                    "Commits and changes",
                    "Whether they open here, and their colours",
                ),
            ]);
            list.push(Head("Pull requests and runs"));
            list.push(if n.own {
                Note("To approve, merge and run again from here, connect with gh instead.")
            } else {
                toggle(
                    Toggle::Acts,
                    "Approve, merge and run again",
                    "Where you may. It asks once more before anyone else sees it",
                )
            });
            list
        }
        Section::Changes => vec![
            Head("Commits and changes"),
            toggle(
                Toggle::Inside,
                "Open them on the island",
                "With their files and who they’re from, instead of in your browser",
            ),
            pick(Pick::Dye, "Colours of changes", "For what’s new, what’s gone and the code"),
            pick(Pick::Beside, "Beside lines that changed", "To find them without colours, too"),
            toggle(
                Toggle::Syntax,
                "Colours in code",
                "So names, numbers and texts are easy to tell apart",
            ),
        ],

        Section::Weather => {
            let mut list = vec![
                Head("Weather"),
                toggle(Toggle::Weather, "Show the weather", "On a page of its own, by the hour"),
                Head("Places, in your order"),
            ];
            list.extend((0..n.places).map(Line::Place));
            if n.places < PLACES {
                list.push(Line::Find(section));
                list.extend((0..n.found).map(|i| Line::Found(section, i)));
                if !n.here && n.found == 0 {
                    list.push(Do(Part::Here));
                }
            }
            list.extend([
                Head("How it shows"),
                toggle(
                    Toggle::Sky,
                    "Weather on the small island",
                    "While nothing else is going on, beside the time",
                ),
                toggle(Toggle::Rain, "Tell me before it rains", "At the first place, once"),
                toggle(
                    Toggle::Outside,
                    "Daylight, UV and air quality",
                    "Below the days, on the page with the weather",
                ),
                pick(Pick::Degrees, "Degrees", ""),
                Head("Where you are"),
                pick(
                    Pick::Near,
                    "Location sent for the forecast",
                    "Approximate is your town, precise is to a kilometre",
                ),
                Do(Part::Location),
            ]);
            list
        }
        Section::Sound => {
            let mut list = vec![
                Head("Sound of your PC"),
                toggle(Toggle::Mixer, "A volume for each app", "On the page with the controls"),
                toggle(
                    Toggle::Outputs,
                    "Choose where sound plays",
                    "There as well, if there’s more than one",
                ),
            ];
            list.extend((0..n.outputs).map(Line::Output));
            list.extend([
                Head("Sounds of the island"),
                dial(Dial::Loud, "Island volume", "Only of the island’s own sounds"),
                toggle(Toggle::Chimes, "Chime for reminders", "And between work and break"),
                Go(Section::Timers, "When a timer ends", "Its sound is under Timers"),
            ]);
            list
        }
        Section::Notifications => {
            let mut list = vec![
                Head("Notifications from Windows"),
                toggle(
                    Toggle::Toasts,
                    "Show notifications",
                    "What your apps send is here for a moment. A click opens the app",
                ),
                toggle(
                    Toggle::ToastWords,
                    "Show what they say",
                    "Without it you only see which app it’s from",
                ),
                toggle(
                    Toggle::Missed,
                    "List what you missed",
                    "All that Windows still has, next to what’s going on. Gone here is gone there",
                ),
                Do(Part::Banners),
                Head("Which apps may"),
            ];
            list.extend((0..n.senders).map(Line::Sender));
            list.extend([
                Note("An app is on this list once it has sent you something."),
                Note("Nothing they say is saved, and none of it pops up in Do Not Disturb."),
                Head("Short notes"),
                toggle(
                    Toggle::Links,
                    "Show when something needs connecting",
                    "Spotify, GitHub, Claude Code and others, if they let go or it didn’t work",
                ),
                toggle(Toggle::Caps, "Show Caps Lock", "When it goes on or off"),
                Count(
                    Dial::Notes,
                    "How long notes stay",
                    "For what you plug in, copy, or get done",
                ),
                toggle(
                    Toggle::Smileys,
                    "Smileys in short notes",
                    "A :) when something worked, and a :( when it didn’t",
                ),
            ]);
            list
        }
        Section::General => vec![
            Head("Windows"),
            toggle(Toggle::Start, "Start with Windows", "So it’s there right after you sign in"),
            Head("Easier to see"),
            toggle(
                Toggle::Texts,
                "As large as text in Windows",
                "If you made that larger under Accessibility",
            ),
            toggle(
                Toggle::Tips,
                "Say what buttons do",
                "Once the pointer rests on one that has no words",
            ),
            Head("Easier on your PC"),
            toggle(
                Toggle::Performance,
                "Performance mode",
                "Nothing moves by itself, and the graphics card has less to do",
            ),
            Head("What it keeps"),
            toggle(
                Toggle::KeepsPictures,
                "Keep pictures for a day",
                "Covers and artists from the internet, so they’re there right away the next time",
            ),
            Head("Island itself"),
            toggle(
                Toggle::Commands,
                "Listen to the island command",
                "It can show how far things are, and ask you something",
            ),
            Do(Part::Guide),
            Do(Part::File),
            Do(Part::Reset),
            Head("Backup"),
            Do(Part::Backup),
            Do(Part::RecoveryKey),
            Do(Part::Passkey),
            Do(Part::Restore),
            Head("In the cloud"),
            Do(Part::Cloud),
            toggle(
                Toggle::Cloud,
                "Save to the cloud every day",
                "The newest one takes the place of the one before",
            ),
            Do(Part::Fetch),
            Do(Part::Wipe),
            Note(
                "Only your key or passkey opens it. Files on the shelf and connected apps aren’t in it.",
            ),
        ],
        Section::Mouse => vec![
            Head("Mouse, on a song"),
            pick(Pick::Wheel, "Scrolling changes", ""),
            pick(Pick::Own, "Scrolling changes the volume of", ""),
            pick(Pick::Middle, "A click with the wheel", ""),
            Head("Keyboard, once it’s open"),
            Line::Known,
            Note(
                "On the page with the clock, just type a timer. These windows know the same keys.",
            ),
        ],
        Section::Updates => {
            let mut list = vec![Do(Part::Check), Do(Part::News)];
            if !n.store {
                list.push(pick(
                    Pick::Updates,
                    "New versions",
                    "Installing waits until nothing is going on",
                ));
            }
            list.extend([
                Do(Part::Licences),
                Head("If something goes wrong"),
                toggle(
                    Toggle::Details,
                    "Detailed log",
                    "Writes down what the island does, to find out what goes wrong. Never what you wrote or heard",
                ),
                Do(Part::Written),
                Do(Part::Report),
            ]);
            list
        }
        // they stay above the list
        Section::History if n.opened == Opened::List => vec![
            toggle(
                Toggle::History,
                "Keep a history",
                "Which apps used the island, and what for. It stays on this PC",
            ),
            pick(Pick::Kept, "How long it goes back", "Older entries of the history are deleted"),
        ],
        Section::Apps => match n.opened {
            Opened::Card { feed: Some(feed), .. } => connection(feed),
            _ => Vec::new(),
        },
        Section::History | Section::Keys | Section::Privacy => Vec::new(),
    }
}

/// How to connect an app that tells something by itself, and what comes of it.
fn connection(feed: Feed) -> Vec<Line> {
    use Line::{Do, Head, Note};
    let to = [Head("Connection"), Do(Part::Feed(feed))];
    let mut list = Vec::new();
    match feed {
        Feed::Microsoft => {
            list.extend(to);
            list.extend([
                Note(
                    "Outlook’s events are in your calendar, and tasks from To Do with your notes.",
                ),
                Note("For personal accounts. Those from work or school can’t be connected."),
            ]);
        }
        Feed::Obs => {
            list.extend(to);
            list.push(Note("Switch on the WebSocket server in OBS first. It’s under Tools."));
        }
        Feed::Twitch => {
            list.extend(to);
            list.extend([
                Note("You get a note when someone goes live, and a card with who’s on."),
                Note("It looks every two minutes."),
            ]);
        }
        Feed::Ntfy => {
            list.push(Note(
                "A free service that sends messages from your scripts to your devices.",
            ));
            list.extend(to);
            list.extend([
                Do(Part::Steps(feed)),
                Note("A topic has an address, such as ntfy.sh/my-topic. Copy it, then connect."),
                Note("Whoever knows the name of a public topic can read it, so pick an odd one."),
            ]);
        }
        Feed::Home => {
            list.extend([
                Note("A free program that runs a smart home. You need to have it running already."),
                Note("You get its notifications and a card with up to eight things, but can’t switch them."),
            ]);
            list.extend(to);
            list.extend([
                Do(Part::Steps(feed)),
                Note("If it isn’t at homeassistant.local, copy its address first."),
                Head("What’s on the card"),
                Note("Such as “Living room 21.5 °C”. Each needs the label “Island” in Home Assistant."),
                Note("Go to Settings › Devices & services › Entities, click it, then Settings at the top."),
                Note("The label has to be on the thing itself, not on its device or area."),
            ]);
        }
        Feed::GitLab => {
            list.extend(to);
            list.extend([
                Note("Reviews, mentions and failed checks. It looks every two minutes."),
                Note("For a GitLab of your own, copy its address, a space and the token."),
            ]);
        }
    }
    list
}

/// Where the rows of a page start. What's above them stays in its place.
pub fn upper(section: Section) -> f32 {
    match section {
        Section::Apps => CARDS,
        Section::Keys => KEYS,
        Section::Find => 116.0,
        Section::Player => 260.0,
        Section::Small => 280.0,
        // whether it may be there comes first
        Section::GitHub | Section::Spotify => 134.0,
        _ if section.has_preview() => 210.0,
        _ => 72.0,
    }
}

/// The same with what's open there.
pub fn first_row(section: Section, n: &Counts) -> f32 {
    match n.opened {
        Opened::Card { .. } if section == Section::Apps => 196.0,
        _ => upper(section),
    }
}

/// All rows with their places, also those that are out of sight.
pub fn laid(section: Section, n: &Counts) -> Vec<(Line, Area)> {
    let (left, right) = n.room.page(section);
    let scroll = if section == Section::History { 0.0 } else { n.scroll };
    let mut top = first_row(section, n) - scroll;
    let mut above = None;
    let place = |row: Line| {
        let joins = row.joins(above);
        if let Some((last, _)) = above
            && last.boxed()
            && !joins
        {
            // words below a card keep away from it
            top += if matches!(row, Line::Note(_)) { 2.0 * GAP } else { GAP };
        }
        above = Some((row, joins));
        let bottom = top + row.high();
        let a = Area { left, top, right, bottom };
        top = bottom;
        (row, a)
    };
    // these are picked on the island above the rows
    let above = |row: &Line| {
        section == Section::Small
            && matches!(row, Line::Pick(Pick::First | Pick::Middlemost | Pick::Last, ..))
    };
    rows(section, n).into_iter().filter(|row| !above(row)).map(place).collect()
}

/// The small island on its page: where its middle is, and how much larger it is there.
pub fn island(n: &Counts) -> ((f32, f32), f32) {
    let (left, right) = n.room.page(Section::Small);
    (((left + right) / 2.0, 166.0), ((right - left - 40.0) / n.small.wide).min(2.0))
}

/// The three places on it, to click what should be there.
pub fn spots(n: &Counts) -> [(Pick, Area); 3] {
    let ((x, y), by) = island(n);
    let (left, spans) = (x - n.small.wide / 2.0 * by, n.small.spans());
    std::array::from_fn(|i| {
        let (from, to) = spans[i];
        let area = Area {
            left: left + (from - 4.0) * by,
            top: y - 16.0 * by,
            right: left + (to + 4.0) * by,
            bottom: y + 16.0 * by,
        };
        ([Pick::First, Pick::Middlemost, Pick::Last][i], area)
    })
}

/// At the right end of a row: what's picked, with the arrow that folds it out.
pub fn value(row: Area) -> Area {
    let left = (row.right - 252.0).max((row.left + row.right) / 2.0);
    let y = row.middle().1;
    Area { left, top: y - 20.0, right: row.right - 14.0, bottom: y + 20.0 }
}

/// What has to be on show to see a change to the settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sample {
    Page(Tab),
    /// The small island.
    Small,
    /// The big player.
    Large,
    /// A commit, with its code.
    Change,
    /// The big calendar, or a map in it.
    Days(bool),
}

impl Sample {
    /// For what was changed on a page: a number, or something else on it.
    pub fn of(section: Section, dial: Option<Dial>, part: Option<Part>) -> Option<Self> {
        use Sample::{Page, Small};
        Some(match (section, dial, part) {
            // a note shows how it moves, and another screen is a sample itself
            (_, Some(Dial::Bounce | Dial::Pace), _) => return None,
            (_, _, Some(Part::Pick(Pick::Screen | Pick::Edge, _))) => return None,
            (_, _, Some(Part::Pick(Pick::Hides | Pick::Motion, _))) => return None,
            (Section::Beside, ..) => Small,
            (_, Some(Dial::Letters), _) => Self::Large,
            (_, _, Some(Part::Toggle(Toggle::Big | Toggle::Aside | Toggle::Reads))) => Self::Large,
            (_, Some(Dial::Bars | Dial::Roomy), _) | (Section::Small, ..) => Small,
            // these are easier to try than to show
            (_, _, Some(Part::Toggle(Toggle::Rates | Toggle::Seeks))) => return None,
            (_, _, Some(Part::Toggle(Toggle::Missed))) => Page(Tab::Going),
            (_, Some(Dial::PlayerFor | Dial::PageFor), _) => return None,
            (_, _, Some(Part::Pick(Pick::PlayerCloses | Pick::PageCloses | Pick::Tones, _))) => {
                return None;
            }
            (_, _, Some(Part::Pick(Pick::Rings, _) | Part::UsualPick(Pick::Rings))) => return None,
            (_, _, Some(Part::Toggle(Toggle::Along | Toggle::Intro | Toggle::Gives))) => Small,
            (_, _, Some(Part::Pick(Pick::Adlibs, _))) => Small,
            (_, _, Some(Part::Pick(Pick::Left | Pick::Right | Pick::Next, _))) => Small,
            (_, _, Some(Part::UsualPick(Pick::Left | Pick::Right))) => Small,
            (Section::Profiles, ..) => return None,
            (_, _, Some(Part::Pick(Pick::Gauges, _) | Part::UsualPick(Pick::Gauges))) => {
                Page(Tab::Busy)
            }
            (Section::Overview | Section::Pages, ..) => Page(Tab::Home),
            (Section::Look, ..)
            | (Section::Player, ..)
            | (Section::Songs, ..)
            | (Section::Lyrics, ..)
            | (Section::Colours, ..)
            | (Section::Bars, ..)
            | (Section::Wraps, ..)
            | (Section::Large, ..)
            | (Section::Spotify, ..) => Page(Tab::Music),
            (Section::Chats, ..) => Page(Tab::Going),
            (Section::Shelf | Section::Loads | Section::Tools, ..) => Page(Tab::Shelf),
            (Section::Timers, ..) => Page(Tab::Clock),
            (_, _, Some(Part::Pick(Pick::Sight, _) | Part::UsualPick(Pick::Sight))) => {
                Self::Days(false)
            }
            (_, _, Some(Part::Toggle(Toggle::Maps))) => Self::Days(true),
            (Section::Calendar, ..) => Page(Tab::Calendar),
            (_, _, Some(Part::Pick(Pick::Dye | Pick::Beside, _)))
            | (_, _, Some(Part::Toggle(Toggle::Syntax))) => Self::Change,
            (Section::GitHub | Section::Changes, ..) => Page(Tab::Hub),
            (Section::Weather, ..) => Page(Tab::Weather),
            (Section::Sound, _, Some(Part::Toggle(Toggle::Mixer | Toggle::Outputs))) => {
                Page(Tab::Controls)
            }
            _ => return None,
        })
    }
}

/// What isn't as it came.
pub fn changed(s: &Settings) -> (u32, u64, [bool; 2]) {
    let usual = Settings::default();
    let dials = Dial::ALL.iter().filter(|d| (d.of(s) - d.usual()).abs() > 1e-3);
    // whatever is first there isn't better than others
    let picks = Pick::ALL.iter().filter(|p| match p {
        Pick::Screen => false,
        Pick::Deal => s.cards != usual.cards,
        _ => p.of(s) != p.of(&usual),
    });
    (
        dials.fold(0, |all, d| all | 1 << *d as u32),
        picks.fold(0, |all, p| all | 1 << *p as u32),
        [s.timers != usual.timers, s.focus != usual.focus],
    )
}

/// The button that takes a row back to how it came, if it isn't.
pub fn usual(row: Line, a: Area, n: &Counts) -> Option<(Part, Area)> {
    let y = a.middle().1;
    let left_of = |x: f32| Area { left: x - 38.0, top: y - 16.0, right: x - 6.0, bottom: y + 16.0 };
    let (dials, picks, times) = n.changed;
    // at the end of the heading above
    let above =
        Area { left: a.right - 32.0, top: a.top - 34.0, right: a.right, bottom: a.top - 2.0 };
    match row {
        Line::Dial(d, ..) if dials & 1 << d as u32 != 0 => {
            Some((Part::Usual(d), left_of(value(a).left - 76.0)))
        }
        Line::Count(d, ..) if dials & 1 << d as u32 != 0 => {
            Some((Part::Usual(d), left_of(steps(a)[0].left)))
        }
        Line::Tile(0) if picks & 1 << Pick::Deal as u32 != 0 => {
            Some((Part::UsualPick(Pick::Deal), above))
        }
        Line::Pick(p, ..) if p != Pick::Deal && picks & 1 << p as u32 != 0 => {
            Some((Part::UsualPick(p), left_of(value(a).left)))
        }
        Line::Show(p, ..) if picks & 1 << p as u32 != 0 => {
            let (right, y) = (a.right - 12.0, a.top + ROW / 2.0);
            let area = Area { left: right - 32.0, top: y - 16.0, right, bottom: y + 16.0 };
            Some((Part::UsualPick(p), area))
        }
        Line::Timers if times[0] => Some((Part::UsualTimes(false), above)),
        Line::Rounds if times[1] => Some((Part::UsualTimes(true), above)),
        _ => None,
    }
}

/// What the setting is called that was just changed.
pub fn name_of(dial: Option<Dial>, part: Option<Part>) -> Option<&'static str> {
    if matches!(part, Some(Part::Pick(Pick::Deal, _) | Part::UsualPick(Pick::Deal))) {
        return Some("Cards on the overview");
    }
    if part == Some(Part::UsualSmall) {
        return Some(Section::Small.name());
    }
    let is = |row: &Line| match (*row, part) {
        (Line::Dial(d, ..) | Line::Count(d, ..), None) => dial == Some(d),
        (Line::Toggle(t, ..), Some(Part::Toggle(o))) => t == o,
        (Line::Pick(p, ..) | Line::Show(p, ..), Some(Part::Pick(o, _) | Part::UsualPick(o))) => {
            p == o
        }
        (Line::Accents, Some(Part::Pick(o, _) | Part::UsualPick(o))) => o == Pick::Accent,
        (Line::Looks, Some(Part::Look(_))) => true,
        (Line::Timers, Some(Part::Less(i) | Part::More(i))) => i < ROUNDS,
        (Line::Rounds, Some(Part::Less(i) | Part::More(i))) => i >= ROUNDS,
        (Line::Timers, Some(Part::UsualTimes(rounds))) => !rounds,
        (Line::Rounds, Some(Part::UsualTimes(rounds))) => rounds,
        _ => false,
    };
    let n = Counts { screens: 2, ..Counts::default() };
    let all = Section::ALL.into_iter().filter(|s| *s != Section::Find);
    all.flat_map(|s| rows(s, &n)).find(is).map(|row| row.says().0)
}

/// Which line a place gets that's dragged to this height.
pub fn dropped(section: Section, n: &Counts, y: f32) -> usize {
    let is = |row: &Line| matches!(row, Line::Place(_) | Line::Tile(_));
    let rows: Vec<_> = laid(section, n).into_iter().filter(|(row, _)| is(row)).collect();
    rows.iter().filter(|(_, a)| a.bottom < y).count().min(rows.len().saturating_sub(1))
}

/// The button for how wide a card is.
pub fn width(row: Area) -> Area {
    let (right, y) = (row.right - 50.0, row.middle().1);
    Area { left: right - 104.0, top: y - 15.0, right, bottom: y + 15.0 }
}

/// A narrow card can only get wide if there's room for that.
pub fn may_turn(all: &[Tile], i: usize) -> bool {
    let mut all = all.to_vec();
    let Some(t) = all.get_mut(i) else { return false };
    t.wide = !t.wide;
    has_room(&all)
}

/// The buttons beside a number.
pub fn steps(row: Area) -> [Area; 2] {
    let (right, y) = (value(row).right, row.middle().1);
    [176.0, 32.0].map(|from| {
        let left = right - from;
        Area { left, top: y - 16.0, right: left + 32.0, bottom: y + 16.0 }
    })
}

/// What was just changed, at the lower edge, and its button.
pub fn bar(room: Room) -> [Area; 2] {
    let middle = (room.aside() + room.wide) / 2.0;
    let bottom = room.high - 18.0;
    let all = Area { left: middle - 190.0, top: bottom - 46.0, right: middle + 190.0, bottom };
    let (top, bottom) = (all.top + 7.0, all.bottom - 7.0);
    [all, Area { left: all.right - 89.0, right: all.right - 7.0, top, bottom }]
}

/// At the end of a row with something to do.
pub fn button(row: Area) -> Area {
    let y = row.middle().1;
    let (left, right) = (row.right - 114.0, row.right - 12.0);
    Area { left, top: y - 17.0, right, bottom: y + 17.0 }
}

/// One of the colours for switches and marks.
pub fn dot(row: Area, i: usize) -> Area {
    let left = row.right - 12.0 - 34.0 * (Accent::ALL.len() - i) as f32;
    let y = row.middle().1;
    Area { left, top: y - 17.0, right: left + 34.0, bottom: y + 17.0 }
}

/// What a row waits for if it does nothing right now, with everything else as it
/// is. It says so instead of only looking pale.
pub fn lacks(row: Line, s: &Settings) -> Option<&'static str> {
    let words = Sings::PLACES.iter().any(|t| t.of(s));
    let sides = s.second || s.next != Next::Never || [s.left, s.right] != [Lip::Nothing; 2];
    let (does, why) = match row {
        Line::Pick(Pick::Motion, ..)
        | Line::Dial(Dial::Bounce | Dial::Pace | Dial::Speed | Dial::Lively | Dial::Glide, ..)
        | Line::Count(Dial::Every, ..)
            if s.performance =>
        {
            (false, "Nothing moves in performance mode")
        }
        Line::Pick(Pick::From | Pick::Black, ..) | Line::Dial(Dial::Strength | Dial::Waves, ..) => {
            (s.colours != Colours::Off, "Needs a background that isn’t off")
        }
        Line::Dial(Dial::Speed, ..) => {
            (s.colours == Colours::Flow, "Needs a background that flows")
        }
        Line::Count(Dial::After, ..) => (s.hides, "Only if you show it on hover"),
        Line::Dial(Dial::Glide, ..) => {
            (s.titles.when != When::Never, "Only for titles that glide by")
        }
        Line::Count(Dial::Every, ..) => {
            (s.titles.when == When::Every, "Only for titles that glide by again and again")
        }
        Line::Count(Dial::Soon, ..) => {
            (s.next == Next::End, "Only if the next song shows near the end")
        }
        Line::Do(Part::Spotify | Part::Dashboard | Part::Address) => {
            let does = s.next != Next::Never || s.extras.has(Extra::Like);
            (does, "Only if the next song or the like button shows")
        }
        Line::Do(Part::Google) => {
            (crate::connect::google::SECRET.is_some(), "Only in versions from the website")
        }
        Line::Pick(Pick::Dye | Pick::Beside, ..)
        | Line::Toggle(Toggle::Syntax | Toggle::Acts, ..) => {
            (s.inside, "Only if changes open on the island")
        }
        Line::Toggle(Toggle::KeepsLoads, ..) | Line::Pick(Pick::Behind, ..) => {
            (s.loads, "Needs downloads to show")
        }
        Line::Count(Dial::PlayerFor, ..) => {
            (s.closes[0] == Closes::Timer, "Only if it closes after a while")
        }
        Line::Count(Dial::PageFor, ..) => {
            (s.closes[1] == Closes::Timer, "Only if it closes after a while")
        }
        Line::Dial(Dial::Roomy, ..) => (Toggle::Along.of(s), "Needs lyrics on the small island"),
        Line::Do(Part::Hear) => {
            (s.loud > 0.0 && s.rings != Rings::Silent, "Timers are silent right now")
        }
        Line::Do(Part::Week) => (s.listening, "Needs your songs to be counted"),
        Line::Toggle(Toggle::ToastWords | Toggle::Missed, ..) | Line::Sender(_) => {
            (s.toasts, "Needs notifications to show")
        }
        Line::Toggle(Toggle::OnlySongs, ..) => {
            (s.listening || s.wraps, "Needs your songs to be counted")
        }
        Line::Do(Part::Wrap) | Line::Toggle(Toggle::Faces, ..) => {
            (s.wraps, "Needs weekly and monthly wraps")
        }
        Line::Pick(Pick::Kept, ..) => (s.history, "Needs the history to be on"),
        Line::Show(Pick::Pair, ..) | Line::Toggle(Toggle::Centred, ..) => {
            (sides, "Needs something beside the island")
        }
        Line::Pick(Pick::Own, ..) => {
            (s.wheel == Wheel::Volume, "Only if scrolling changes the volume")
        }
        Line::Toggle(Toggle::Slider, ..) => {
            (s.own_volume || s.mixer, "Only if the island changes the volume of apps")
        }
        Line::Toggle(Toggle::Replies, ..) if s.chats => (s.said, "Only if what they answer shows"),
        Line::Toggle(Toggle::Said | Toggle::Replies, ..)
        | Line::Pick(Pick::Turns, ..)
        | Line::Count(Dial::Stays, ..) => (s.chats, "Needs your chats to show"),
        Line::Pick(Pick::Deal, ..) => {
            (has_space(&s.cards), "No room for another, so remove one first")
        }
        Line::Pick(Pick::Near, ..) | Line::Do(Part::Location) => (
            s.weather && s.places.contains(&Place::Here),
            "Only if “Where you are” is one of your places",
        ),
        Line::Pick(Pick::Degrees, ..)
        | Line::Toggle(Toggle::Sky | Toggle::Rain | Toggle::Outside, ..)
        | Line::Place(_)
        | Line::Find(Section::Weather)
        | Line::Found(Section::Weather, _)
        | Line::Do(Part::Here) => (s.weather, "Needs the weather to show"),
        Line::Toggle(Toggle::Gives, ..) => (
            Toggle::Along.of(s) && s.adlibs == Adlibs::Apart,
            "Needs adlibs where the bars are, on the small island",
        ),
        Line::Pick(Pick::Adlibs, ..) | Line::Toggle(Toggle::Intro, ..) => {
            (Toggle::Along.of(s), "Needs lyrics on the small island")
        }
        Line::Toggle(Toggle::Aside, ..) | Line::Dial(Dial::Letters, ..) => {
            (s.reads, "Needs lyrics in the big player")
        }
        Line::Toggle(Toggle::Calls, ..) => {
            (Toggle::Within.of(s), "Needs lyrics in the open player")
        }
        Line::Pick(Pick::Sung | Pick::Lines | Pick::Censor, ..) | Line::Count(Dial::Early, ..) => {
            (words, "Needs lyrics to show somewhere")
        }
        Line::Count(Dial::SongEarly, ..) => {
            (s.song_early.is_some(), "Only while a song with lyrics plays")
        }
        _ => return None,
    };
    (!does).then_some(why)
}

/// How many there are to pick from.
pub fn many(p: Pick, n: &Counts) -> usize {
    let more = match p {
        Pick::Screen => n.screens,
        Pick::Profile => n.profiles,
        _ => 0,
    };
    p.names().len() + more
}

/// Beside the search on the page with the apps.
pub fn who(room: Room) -> Area {
    let (_, right) = room.page(Section::Apps);
    Area { left: right - 190.0, top: 66.0, right, bottom: 102.0 }
}

/// What's folded out, over everything else. It goes up if there's no room below,
/// and as far down as it can if there's none above either.
pub fn folded(section: Section, n: &Counts) -> Option<(Pick, Area)> {
    let open = n.open?;
    let is = |row: &Line| matches!(row, Line::Pick(p, ..) if *p == open);
    let v = match open {
        Pick::Who => who(n.room),
        Pick::First | Pick::Middlemost | Pick::Last if section == Section::Small => {
            // below the place it's for, and as wide as any other list
            let (_, a) = spots(n).into_iter().find(|(p, _)| *p == open)?;
            let (start, end) = n.room.page(section);
            let left = (a.middle().0 - 119.0).clamp(start, end - 238.0);
            Area { left, right: left + 238.0, ..a }
        }
        _ => value(laid(section, n).into_iter().find(|(row, _)| is(row))?.1),
    };
    let high = many(open, n) as f32 * CHOICE + 12.0;
    let below = v.bottom + 6.0;
    let (above, last) = (v.top - 6.0 - high, n.room.high - 8.0 - high);
    let top = if below <= last || above < 8.0 { below.min(last).max(8.0) } else { above.min(last) };
    Some((open, Area { top, bottom: top + high, ..v }))
}

/// One of them.
const CHOICE: f32 = 34.0;

/// Where the minutes of work and of a break come after those of the timers.
pub const ROUNDS: usize = 100;

/// What to look for on the page with the apps.
pub const KINDS: [Only; 6] = [
    Only::All,
    Only::Allies,
    Only::Kind(Kind::Music),
    Only::Kind(Kind::Video),
    Only::Kind(Kind::Browser),
    Only::Kind(Kind::Tool),
];

/// Where the lists start.
pub const CARDS: f32 = 158.0;
pub const ENTRIES: f32 = 316.0;
pub const WORDS: f32 = 230.0;
pub const KEYS: f32 = 76.0;
/// The same in the sidebar, and what a heading takes there.
pub const NAMES: f32 = 100.0;
pub const GROUP: f32 = 28.0;
const CARD: (f32, f32) = (300.0, 76.0);
const BETWEEN: f32 = 12.0;
/// The words above some cards, and one line of the history with what's between.
const HEADING: f32 = 34.0;
const ENTRY: f32 = 58.0;
/// Something keys can do.
const LINE: f32 = 52.0;
/// Below the last one.
const END: f32 = 24.0;

/// What the cards are sorted into: connected, there already, and all others.
pub const GROUPS: [&str; 3] = ["Connected", "On your PC", "Works with the island"];

fn groups(n: &Counts) -> [usize; 3] {
    [n.joined, n.mine, n.cards.saturating_sub(n.joined + n.mine)]
}

/// Where the words above a group are, if anyone is in it.
pub fn heading(n: &Counts, group: usize) -> Option<f32> {
    (groups(n)[group] > 0).then(|| CARDS - n.scroll + above(n, group))
}

/// What the groups before it take, with the words above them.
fn above(n: &Counts, group: usize) -> f32 {
    let lines = |count: usize| count.div_ceil(columns(n)) as f32 * (CARD.1 + BETWEEN);
    groups(n)[..group].iter().filter(|c| **c > 0).map(|c| HEADING + lines(*c) + 6.0).sum()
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
    let (mut i, mut group) = (i, 0);
    while group < 2 && i >= groups(n)[group] {
        i -= groups(n)[group];
        group += 1;
    }
    let left = left + wide * (i % columns) as f32;
    let top = CARDS - n.scroll + above(n, group) + HEADING;
    let top = top + (CARD.1 + BETWEEN) * (i / columns) as f32;
    Area { left, top, right: left + wide - BETWEEN, bottom: top + CARD.1 }
}

/// The button at its right end.
pub fn add(card: Area) -> Area {
    let y = card.middle().1;
    let right = card.right - 14.0;
    Area { left: right - 32.0, top: y - 16.0, right, bottom: y + 16.0 }
}

/// Whether it can be connected. Those have a word for that in their corner.
pub fn is_ally(n: &Counts, i: usize) -> bool {
    n.allies.checked_shr(i as u32).is_some_and(|a| a & 1 == 1)
}

/// Where the lines of the history start, all of them or only an app's.
pub fn first_entry(n: &Counts) -> f32 {
    match n.opened {
        Opened::Card { feed: Some(_), .. } => {
            laid(Section::Apps, n).last().map_or(0.0, |(_, a)| a.bottom) + 44.0
        }
        Opened::Card { connects: true, .. } => 284.0,
        Opened::Card { .. } => 230.0,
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
pub fn lately(connects: bool, feed: Option<Feed>, room: Room) -> usize {
    let opened = Opened::Card { connects, feed, lately: 0 };
    let n = Counts { opened, room, ..Counts::default() };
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
        _ => laid(section, &n).last().map_or(0.0, |(_, a)| a.bottom),
    };
    if n.opened == Opened::List { (end + END - n.room.high).max(0.0) } else { 0.0 }
}

/// What can be seen of something on a list that starts at `top`.
fn in_sight(a: Area, top: f32, n: &Counts) -> Option<Area> {
    let a = Area { top: a.top.max(top), bottom: a.bottom.min(n.room.high), ..a };
    (a.bottom - a.top > 6.0).then_some(a)
}

/// How far the sidebar can be scrolled.
pub fn longest_names(room: Room) -> f32 {
    (Section::Privacy.top() + 32.0 + 14.0 - room.high).max(0.0)
}

/// The name of a page in the sidebar, also when it's out of sight.
pub fn named(s: Section, n: &Counts) -> Area {
    let scroll = if s == Section::Find { 0.0 } else { n.names };
    let top = s.top() - scroll;
    Area { left: 14.0, top, right: n.room.aside(), bottom: top + 32.0 }
}

pub fn parts(section: Section, n: Counts) -> Vec<(Part, Area)> {
    let room = n.room;
    let (start, end) = room.page(section);
    let area = |left, top, right, bottom| Area { left, top, right, bottom };
    let name = |s: Section| {
        let top = if s == Section::Find { 0.0 } else { NAMES };
        Some((Part::Section(s), in_sight(named(s, &n), top, &n)?))
    };
    let mut list: Vec<_> = Section::ALL.into_iter().filter_map(name).collect();
    list.push((Part::Fold, area(14.0, 16.0, 50.0, 48.0)));
    let row = |top: f32| area(start, top, end, top + 46.0);
    // a button at the right end of one
    let go = |top: f32| area(end - 112.0, top, end - 10.0, top + 32.0);
    // it lies over all others, and a click next to it folds it in again
    if let Some((p, a)) = folded(section, &n) {
        let line = |i: usize| a.top + 6.0 + CHOICE * i as f32;
        let one = |i: usize| area(a.left + 6.0, line(i), a.right - 6.0, line(i + 1));
        return (0..many(p, &n)).map(|i| (Part::Pick(p, i), one(i))).collect();
    }
    if n.opened != Opened::Entry {
        let top = first_row(section, &n);
        for (row, a) in laid(section, &n) {
            let mut put = |p: Part, a: Area| {
                list.extend(in_sight(a, top, &n).map(|a| (p, a)));
            };
            let usual = usual(row, a, &n);
            if let Some((p, a)) = usual {
                put(p, a);
            }
            match row {
                Line::Toggle(t, ..) => put(Part::Toggle(t), a),
                Line::Pick(p, ..) => {
                    // all of it, or what's left of it
                    let left = usual.map_or(a.left, |(_, a)| a.right);
                    put(Part::Open(p), Area { left, ..a });
                }
                Line::Count(d, ..) => {
                    let [less, more] = steps(a);
                    put(Part::Step(d, false), less);
                    put(Part::Step(d, true), more);
                }
                Line::Do(p) => put(p, button(a)),
                Line::Show(p, ..) => {
                    for (i, a) in pictures(a, p.names().len()).into_iter().enumerate() {
                        put(Part::Pick(p, i), a);
                    }
                }
                Line::Go(s, ..) => put(Part::Go(s), a),
                Line::App(f) => put(Part::App(f), a),
                Line::Crumb(s) => put(Part::Go(s), Area { top: a.top + 12.0, ..a }),
                Line::Looks => {
                    let half = (a.right - a.left - 12.0) / 2.0;
                    put(Part::Look(Look::Edge), Area { right: a.left + half, ..a });
                    put(Part::Look(Look::Floating), Area { left: a.right - half, ..a });
                }
                Line::Accents => {
                    for i in 0..Accent::ALL.len() {
                        put(Part::Pick(Pick::Accent, i), dot(a, i));
                    }
                }
                Line::Timers | Line::Rounds => {
                    for (i, a) in tiles(row, &n, a) {
                        let ((x, _), top) = (a.middle(), a.bottom - 40.0);
                        put(Part::Less(i), area(x - 35.0, top, x - 3.0, top + 32.0));
                        put(Part::More(i), area(x + 3.0, top, x + 35.0, top + 32.0));
                    }
                }
                Line::Place(i) => {
                    let (left, right) = (a.left + 50.0, a.right - 44.0);
                    if n.places > 1 {
                        put(Part::Grip(i), Area { right: left, ..a });
                    }
                    put(Part::Place(i), Area { left, right, ..a });
                    put(Part::Unplace(i), Area { left: right, ..a });
                }
                Line::Tile(i) => {
                    if n.tiles > 1 {
                        put(Part::Grip(i), Area { right: a.left + 44.0, ..a });
                        put(Part::Untile(i), Area { left: a.right - 44.0, ..a });
                    }
                    put(Part::Wide(i), width(a));
                }
                Line::Find(_) => put(Part::Find, a),
                Line::Found(_, i) => put(Part::Found(i), a),
                Line::Profile(i) => put(Part::Profile(i), a),
                Line::Watch(i) => put(Part::Watch(i), a),
                Line::Branch(i) => put(Part::Branch(i), a),
                Line::RunsFor(i) => put(Part::With(i), a),
                Line::With(i) => put(Part::Without(i), Area { left: a.right - 44.0, ..a }),
                Line::Runs(i) => put(Part::Stays(i), a),
                Line::City(i) => put(Part::Unclock(i), Area { left: a.right - 44.0, ..a }),
                Line::Snippet(i) => put(Part::Unsnip(i), Area { left: a.right - 44.0, ..a }),
                Line::Calendar(i) => {
                    put(Part::Uncalendar(i), Area { left: a.right - 44.0, ..a });
                    put(Part::Shade(i), Area { right: a.left + 50.0, ..a });
                }
                Line::Output(i) => put(Part::Output(i), a),
                Line::Sender(i) => put(Part::Sender(i), a),
                Line::Over(i) => put(Part::Leaves(i), Area { left: a.right - 44.0, ..a }),
                Line::Dial(..) | Line::Head(_) | Line::Known | Line::Note(_) => {}
            }
        }
    }
    match section {
        Section::Find => list.push((Part::Search, area(start, 62.0, end, 102.0))),
        Section::Privacy => {
            list.push((Part::Log, go(73.0)));
            list.push((Part::Files, go(127.0)));
            list.push((Part::Delete, go(181.0)));
        }
        Section::GitHub | Section::Spotify => list.push((Part::Flip, row(72.0))),
        Section::Small => {
            list.extend(spots(&n).map(|(p, a)| (Part::Open(p), a)));
            if spots(&n).iter().any(|(p, _)| n.changed.1 >> *p as u32 & 1 == 1) {
                list.push((Part::UsualSmall, area(end - 42.0, 80.0, end - 10.0, 112.0)));
            }
        }
        Section::Apps | Section::History if n.opened != Opened::List => {
            list.push((Part::Back, area(start, 18.0, start + 34.0, 50.0)));
            if let Opened::Card { connects, lately, .. } = n.opened {
                list.push((Part::Flip, row(142.0)));
                if connects {
                    list.push((Part::Connect, go(203.0)));
                }
                list.extend((0..lately).map(|i| (Part::Entry(i), entry(&n, i))));
            }
        }
        Section::Apps => {
            let who = who(room);
            list.push((Part::Search, area(start, 66.0, who.left - 12.0, 102.0)));
            list.push((Part::Open(Pick::Who), who));
            for (i, kind) in KINDS.into_iter().enumerate() {
                let left = start + 88.0 * i as f32;
                list.push((Part::Kind(kind), area(left, 112.0, left + 88.0, 144.0)));
            }
            for i in 0..n.cards {
                let a = card(&n, i);
                let seen = |p, a| in_sight(a, CARDS, &n).map(|a| (p, a));
                // what there is to do with those is on their pages
                if is_ally(&n, i) {
                    list.extend(seen(Part::Card(i), a));
                    continue;
                }
                let b = add(a);
                let a = Area { right: b.left - 6.0, ..a };
                list.extend(seen(Part::Card(i), a));
                list.extend(seen(Part::Add(i), b));
            }
        }
        Section::History => {
            list.push((Part::Search, area(start, 222.0, end - 94.0, 258.0)));
            for (i, w) in Which::ALL.into_iter().enumerate() {
                let left = start + 108.0 * i as f32;
                list.push((Part::Which(w), area(left, 268.0, left + 108.0, 300.0)));
            }
            list.push((Part::Clear, area(end - 82.0, 224.0, end, 256.0)));
            for i in 0..n.entries {
                list.extend(in_sight(entry(&n, i), ENTRIES, &n).map(|a| (Part::Entry(i), a)));
            }
        }
        Section::Keys => {
            for d in Deed::ALL {
                let a = deed(&n, *d);
                let cell = |left: f32, right: f32| {
                    let a = area(end - left, a.top + 7.0, end - right, a.bottom - 7.0);
                    in_sight(a, KEYS, &n)
                };
                list.extend(cell(252.0, 48.0).map(|a| (Part::Keys(*d), a)));
                if n.keyed >> *d as u32 & 1 == 1 {
                    list.extend(cell(42.0, 10.0).map(|a| (Part::NoKeys(*d), a)));
                }
            }
        }
        _ => {}
    }
    list
}

/// The timers next to each other, or a round of work and its break.
pub fn tiles(row: Line, n: &Counts, a: Area) -> Vec<(usize, Area)> {
    let (first, count) = match row {
        Line::Rounds => (ROUNDS, 2),
        _ => (0, n.timers.min(5)),
    };
    let wide = (a.right - a.left + 10.0) / count.max(1) as f32;
    let one = |i: usize| {
        let left = a.left + wide * i as f32;
        (first + i, Area { left, right: left + wide - 10.0, ..a })
    };
    (0..count).map(one).collect()
}

/// The pictures of a row, next to each other below its words.
pub fn pictures(a: Area, count: usize) -> Vec<Area> {
    let (left, wide) = (a.left + 14.0, a.right - a.left - 28.0 + 10.0);
    let one = |i: usize| {
        let left = left + wide / count as f32 * i as f32;
        let right = left + wide / count as f32 - 10.0;
        Area { left, right, top: a.top + ROW, bottom: a.bottom - 14.0 }
    };
    (0..count).map(one).collect()
}

/// The bars to drag that are in sight.
pub fn dials(section: Section, n: &Counts) -> Vec<(Dial, Track)> {
    if n.open.is_some() {
        return Vec::new();
    }
    let track = |(row, a): (Line, Area)| {
        let Line::Dial(d, ..) = row else { return None };
        let v = value(a);
        // what its ends mean is below
        let y = a.middle().1 - 7.0;
        let seen = y - 14.0 >= upper(section) && y + 14.0 <= n.room.high;
        // the words at its end
        let track = Track { left: v.left - 70.0, right: v.right - 74.0, y };
        seen.then_some((d, track))
    };
    laid(section, n).into_iter().filter_map(track).collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Touch {
    Part(Part),
    Dial(Dial, f32),
}

fn back_part(n: &Counts) -> Part {
    if n.undo == Some(true) { Part::Redo } else { Part::Undo }
}

pub fn touch(section: Section, n: Counts, x: f32, y: f32) -> Option<Touch> {
    let on = |t: &Track| (t.left - 8.0..=t.right + 8.0).contains(&x) && (y - t.y).abs() <= 13.0;
    // what lies over everything takes the click
    if n.undo.is_some() && n.open.is_none() && bar(n.room)[0].holds(x, y, 0.0) {
        let on = bar(n.room)[1].holds(x, y, 0.0);
        return on.then(|| Touch::Part(back_part(&n)));
    }
    if let Some((d, t)) = dials(section, &n).into_iter().find(|(_, t)| on(t)) {
        return Some(Touch::Dial(d, t.along(x)));
    }
    let list = parts(section, n);
    list.into_iter().find(|(_, a)| a.holds(x, y, 0.0)).map(|(p, _)| Touch::Part(p))
}

/// Everything the Tab key goes to, first what's on the page and then its name.
/// Lists are there from end to end, as if nothing was scrolled.
pub fn stops(section: Section, n: Counts) -> Vec<(Touch, Area)> {
    let room = n.room;
    let mut n = Counts { scroll: 0.0, names: 0.0, ..n };
    if n.opened == Opened::List && n.open.is_none() {
        n.room.high = 1e6;
    }
    let around = |t: Track| Area {
        left: t.left - 7.0,
        top: t.y - 11.0,
        right: t.right + 7.0,
        bottom: t.y + 11.0,
    };
    let dials = dials(section, &n).into_iter().map(|(d, t)| (Touch::Dial(d, 0.0), around(t)));
    let mut list: Vec<_> = parts(section, n)
        .into_iter()
        .filter(|(p, _)| !matches!(p, Part::Section(_)))
        .map(|(p, a)| (Touch::Part(p), a))
        .chain(dials)
        .collect();
    let aside = |t: &Touch| *t == Touch::Part(Part::Fold);
    list.sort_by_key(|(t, a)| (aside(t), (a.middle().1 / 12.0) as i32, a.left as i32));
    if n.open.is_none() {
        list.extend(Section::ALL.map(|s| (Touch::Part(Part::Section(s)), named(s, &n))));
    }
    if n.undo.is_some() && n.open.is_none() {
        list.push((Touch::Part(back_part(&n)), bar(room)[1]));
    }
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
    use crate::setup::settings::{CARDS, TILES};

    fn menus() -> Vec<Menu> {
        let becomes = crate::desk::shelf::becomes(std::path::Path::new("a.png"));
        let mut list = vec![
            Menu::file(&[], false, false),
            Menu::file(&[], true, true),
            Menu::file(&becomes, false, true),
            Menu::file(&becomes, true, false),
        ];
        let some = ["None", "Gaming", "Work", "Music"].map(|n| (Uses::ByApp, n.to_string()));
        for on in [false, true] {
            list.push(Menu::main(&[1, 5, 10, 25, 1440, 7], on as usize, on, on, on, &some));
            list.push(Menu::main(&[], 2 * on as usize, !on, on, !on, &[]));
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
    fn places_can_be_dragged_to_any_line() {
        let n = Counts { places: 3, room: Room::default(), ..Counts::default() };
        let rows = laid(Section::Weather, &n);
        let at = |i| rows.iter().find(|(r, _)| *r == Line::Place(i)).unwrap().1.middle().1;
        assert_eq!([0, 1, 2].map(|i| dropped(Section::Weather, &n, at(i))), [0, 1, 2]);
        assert_eq!([-50.0, 9e3].map(|y| dropped(Section::Weather, &n, y)), [0, 2]);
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
                    Opened::Card { connects: true, feed: None, lately: 0 },
                    Opened::Card { connects: false, feed: Some(Feed::Home), lately: 0 },
                ] {
                    for (wide, high, side) in [
                        (960., 640., 1.),
                        (LEAST.0, LEAST.1, 1.),
                        (2000., 900., 0.3),
                        (760., 640., 0.),
                    ] {
                        let room = Room { wide, high, side };
                        let opened = if let Opened::Card { connects, feed, .. } = opened {
                            Opened::Card { connects, feed, lately: lately(connects, feed, room) }
                        } else {
                            opened
                        };
                        let n = Counts {
                            screens,
                            over: timers.min(OVER),
                            running: timers.min(6),
                            changed: if screens % 4 > 1 {
                                (!0, !0, [true; 2])
                            } else {
                                (0, 0, [false; 2])
                            },
                            timers,
                            mine: mine - mine / 2,
                            joined: mine / 2,
                            allies: 0b1011,
                            cards,
                            entries: cards,
                            opened,
                            words: 900.0,
                            places: timers.min(PLACES),
                            tiles: timers.min(TILES),
                            here: timers > 4,
                            found: screens % 4,
                            calendars: timers.min(CALENDARS),
                            google: mine > 0,
                            only_main: mine > 1,
                            outputs: timers.min(crate::music::outputs::MOST),
                            senders: timers.min(crate::pc::toasts::MOST),
                            snippets: timers.min(crate::desk::snippets::MOST),
                            linked: timers > 0,
                            own: mine > 0,
                            watches: timers.min(github::MOST),
                            watch: (timers > 4).then_some(1),
                            branches: screens,
                            clocks: timers.min(CITIES),
                            store: screens == 1,
                            keyed: if screens < 4 { u64::MAX } else { 0 },
                            hits: Hits::of(
                                ["", "e", "lyrics", "spotify"][timers % 4],
                                &Counts::default(),
                            ),
                            open: None,
                            small: Small::default(),
                            scroll: 0.0,
                            names: longest_names(room) * (1.0 - side),
                            room,
                            profiles: timers.min(PROFILES),
                            profile: (timers > 4).then_some(1),
                            with: screens,
                            undo: None,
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
                        for (d, t) in dials(section, &n) {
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
    fn every_setting_has_other_words() {
        let n = Counts { screens: 2, linked: true, own: true, google: true, ..Counts::default() };
        let mut without = Vec::new();
        for s in Section::ALL {
            for row in rows(s, &n) {
                let named = !matches!(row, Line::Head(_) | Line::Go(..) | Line::Crumb(_));
                if named && !row.says().0.is_empty() && row.more().is_empty() {
                    without.push((s, row));
                }
            }
        }
        assert!(without.is_empty(), "{without:#?}");
    }

    /// All there is to say about an app fits below it, also in the smallest window.
    #[test]
    fn every_connection_fits() {
        let room = Room { wide: LEAST.0, high: LEAST.1, side: 1.0 };
        for feed in Feed::ALL {
            let opened = Opened::Card { connects: false, feed: Some(feed), lately: 0 };
            let n = Counts { opened, room, ..Counts::default() };
            let (_, last) = laid(Section::Apps, &n).pop().unwrap();
            assert!(last.bottom < room.high - 8.0, "{feed:?}: {last:?}");
            let all = parts(Section::Apps, n);
            for p in [Part::Back, Part::Flip, Part::Feed(feed)] {
                assert_eq!(all.iter().filter(|(o, _)| *o == p).count(), 1, "{feed:?}: {p:?}");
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
        // those that are connected are above all others
        let some = Counts { joined: 2, ..n };
        assert!(card(&some, 2).top > heading(&some, 1).unwrap());
        assert!(heading(&some, 1).unwrap() > card(&some, 1).bottom);
        assert_eq!((heading(&n, 0), card(&some, 0)), (None, card(&n, 0)));
        // more room, more next to each other
        let broad = Counts { room: Room { wide: 1400.0, ..Room::default() }, ..n };
        assert!(card(&n, 1).top == card(&n, 0).top && card(&n, 2).top > card(&n, 0).top);
        assert!(
            card(&broad, 2).top == card(&broad, 0).top && card(&broad, 3).top > card(&broad, 0).top
        );
        assert_eq!(longest(Section::Apps, &Counts { cards: 2, mine: 2, ..n }), 0.0);
        // and so does the sidebar
        let end = Counts { names: longest_names(n.room), ..n };
        assert!(named(Section::Privacy, &n).top > n.room.high);
        let a = named(Section::Privacy, &end);
        assert!(a.bottom < n.room.high && a.bottom > n.room.high - 20.0);
        assert_eq!(named(Section::Find, &n), named(Section::Find, &end));
    }

    #[test]
    fn the_tab_key_gets_everywhere() {
        for section in Section::ALL {
            let n = Counts {
                screens: 2,
                timers: 4,
                mine: 3,
                cards: 48,
                allies: 0b110,
                entries: 9,
                ..Counts::default()
            };
            let all = stops(section, n);
            for (p, _) in parts(section, n) {
                assert_eq!(all.iter().filter(|(t, _)| *t == Touch::Part(p)).count(), 1, "{p:?}");
            }
            assert!(!matches!(all[0].0, Touch::Part(Part::Section(_))), "{section:?}");
            assert!(all.iter().any(|(t, _)| *t == Touch::Part(Part::Section(Section::Find))));
            for i in 1..n.cards * (section == Section::Apps) as usize {
                let at = |p| all.iter().position(|(t, _)| *t == Touch::Part(p)).unwrap();
                assert!(at(Part::Card(i)) > at(Part::Card(i - 1)));
                if !is_ally(&n, i) {
                    assert_eq!(at(Part::Add(i)), at(Part::Card(i)) + 1);
                }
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
            let is = |row: &Line| matches!(row, Line::Toggle(o, ..) if *o == t);
            let linked = Counts { google: true, ..Counts::default() };
            let on = |p| [&Counts::default(), &linked].iter().any(|n| rows(p, n).iter().any(is));
            assert_eq!(Section::ALL.into_iter().filter(|p| on(*p)).count(), 1, "{t:?}");
        }
    }

    #[test]
    fn what_folds_out_fits_and_covers_the_rest() {
        for (high, at) in [(LEAST.1, 0.0), (LEAST.1, 1.0), (USUAL.1, 0.0), (1400.0, 0.0)] {
            let room = Room { high, wide: LEAST.0, side: 1.0 };
            for section in Section::ALL {
                let n = Counts { screens: 4, timers: 4, room, ..Counts::default() };
                let n = Counts { scroll: longest(section, &n) * at, ..n };
                for (p, row) in parts(section, n) {
                    let Part::Open(p) = p else { continue };
                    let n = Counts { open: Some(p), ..n };
                    let (_, a) = folded(section, &n).unwrap();
                    let fits = a.top >= 8.0 && a.bottom <= high - 8.0 && a.right <= room.wide;
                    assert!(fits, "{p:?}: {a:?} of {high}");
                    let all = parts(section, n);
                    assert_eq!(all.len(), many(p, &n), "{p:?}");
                    assert!(all.iter().all(|(o, _)| matches!(o, Part::Pick(q, _) if *q == p)));
                    assert!(dials(section, &n).is_empty() && row.right <= room.wide);
                }
            }
        }
    }

    #[test]
    fn whats_on_the_small_island_is_clicked_there() {
        use Thing::{Bars, Cover, Nothing, Time, Title, Words};
        for things in
            [[Cover, Title, Bars], [Nothing; 3], [Nothing, Words, Title], [Time, Nothing, Cover]]
        {
            for (wide, at) in [(270.0, LEAST), (600.0, LEAST), (270.0, USUAL), (600.0, USUAL)] {
                let small = Small { things, wide, holes: true, ..Small::default() };
                let room = Room { wide: at.0, high: at.1, side: 1.0 };
                let n = Counts { small, room, ..Counts::default() };
                let (start, end) = room.page(Section::Small);
                let all = spots(&n);
                assert!(all.windows(2).all(|w| w[0].1.right < w[1].1.left), "{all:?}");
                for (p, a) in all {
                    assert!(a.left >= start && a.right <= end && a.right - a.left > 20.0);
                    let (x, y) = a.middle();
                    let hit = touch(Section::Small, n, x, y);
                    assert_eq!(hit, Some(Touch::Part(Part::Open(p))));
                    // the list comes out right below it
                    let (_, list) = folded(Section::Small, &Counts { open: Some(p), ..n }).unwrap();
                    assert!(list.left <= x && list.right >= x && list.top > a.bottom);
                }
            }
        }
        // one arrow for all three, once one of them is something else
        let usual = |s: &Settings| {
            let n = Counts { changed: changed(s), ..Counts::default() };
            parts(Section::Small, n).iter().filter(|(p, _)| *p == Part::UsualSmall).count()
        };
        let mut s = Settings::default();
        assert_eq!(usual(&s), 0);
        Pick::First.set(&mut s, Bars as usize);
        assert_eq!(usual(&s), 1);
    }

    #[test]
    fn everything_finds_its_way_back() {
        let usual = Settings::default();
        assert_eq!(changed(&usual), (0, 0, [false; 2]));
        for d in Dial::ALL {
            let mut s = Settings::default();
            d.set(&mut s, if d.usual() > 0.5 { 0.0 } else { 1.0 });
            assert_eq!(changed(&s).0, 1 << d as u32, "{d:?}");
            d.set(&mut s, d.usual());
            assert_eq!((changed(&s), s.write()), ((0, 0, [false; 2]), usual.write()), "{d:?}");
        }
        for p in Pick::ALL {
            // who's connected and which screens there are belongs to the PC
            if matches!(p, Pick::Screen | Pick::Who | Pick::Profile | Pick::Deal) {
                continue;
            }
            let mut s = Settings::default();
            let at = p.of(&usual);
            p.set(&mut s, if at == 0 { 1 } else { 0 });
            assert!(changed(&s).1 >> p as u32 & 1 == 1, "{p:?}");
            p.set(&mut s, at);
            assert_eq!(p.of(&s), at, "{p:?}");
        }
    }

    #[test]
    fn a_change_has_a_name() {
        for d in Dial::ALL {
            assert!(name_of(Some(d), None).is_some(), "{d:?}");
        }
        for p in Pick::ALL.into_iter().filter(|p| *p != Pick::Who) {
            assert!(name_of(None, Some(Part::Pick(p, 0))).is_some(), "{p:?}");
        }
        assert_eq!(name_of(None, Some(Part::More(ROUNDS))), Some("Focus"));
        assert_eq!(name_of(None, Some(Part::File)), None);
    }

    /// What lies over the page takes the click, and nothing below it does.
    #[test]
    fn a_change_can_be_taken_back() {
        let n = Counts { undo: Some(false), ..Counts::default() };
        let [all, button] = bar(n.room);
        let at = |n, a: Area| touch(Section::Player, n, a.middle().0, a.middle().1);
        assert_eq!(at(n, button), Some(Touch::Part(Part::Undo)));
        assert_eq!(touch(Section::Player, n, all.left + 5.0, all.middle().1), None);
        let again = Counts { undo: Some(true), ..n };
        assert_eq!(at(again, button), Some(Touch::Part(Part::Redo)));
        assert!(stops(Section::Player, n).iter().any(|(t, _)| *t == Touch::Part(Part::Undo)));
        assert_ne!(at(Counts { undo: None, ..n }, button), Some(Touch::Part(Part::Undo)));
    }

    #[test]
    fn a_change_shows_what_it_changed() {
        let of = |s, d, p| Sample::of(s, d, p);
        let music = Some(Sample::Page(Tab::Music));
        assert_eq!(of(Section::Colours, Some(Dial::Waves), None), music);
        assert_eq!(of(Section::Look, None, Some(Part::Look(Look::Edge))), music);
        assert_eq!(of(Section::Look, Some(Dial::Bounce), None), None);
        assert_eq!(of(Section::Bars, Some(Dial::Bars), None), Some(Sample::Small));
        assert_eq!(of(Section::Lyrics, None, Some(Part::Pick(Pick::Sung, 1))), music);
        let along = Some(Part::Toggle(Toggle::Along));
        assert_eq!(of(Section::Lyrics, None, along), Some(Sample::Small));
        let clock = Some(Sample::Page(Tab::Clock));
        assert_eq!(of(Section::Timers, None, Some(Part::More(0))), clock);
        assert_eq!(of(Section::Timers, None, Some(Part::Pick(Pick::Rings, 1))), None);
        assert_eq!(of(Section::Spotify, None, Some(Part::Toggle(Toggle::Slider))), music);
        assert_eq!(of(Section::Weather, None, None), Some(Sample::Page(Tab::Weather)));
        assert_eq!(
            of(Section::Overview, None, Some(Part::Pick(Pick::Deal, 1))),
            Some(Sample::Page(Tab::Home))
        );
        assert_eq!(of(Section::Beside, None, Some(Part::Pick(Pick::Pair, 1))), Some(Sample::Small));
        assert_eq!(of(Section::Privacy, None, None), None);
    }

    /// What someone would type to get there, in their own words.
    #[test]
    fn settings_are_found_by_what_people_call_them() {
        let n = Counts { screens: 2, ..Counts::default() };
        let first = |words: &str| {
            let n = Counts { hits: Hits::of(words, &n), ..n };
            rows(Section::Find, &n)
        };
        let pair = |row: &Line| matches!(row, Line::Show(Pick::Pair, ..));
        for words in ["joined", "Joined by others", "connected islands", "merge islands", "apart"] {
            let list = first(words);
            assert_eq!(list[0], Line::Crumb(Section::Beside), "{words}: {list:?}");
            assert!(list[1..].iter().take(3).any(pair), "{words}: {list:?}");
        }
        // pull requests are merged as well
        let both = first("merge");
        assert!(both[0] == Line::Crumb(Section::GitHub) && both.iter().take(4).any(pair));
        assert_eq!(first("lyrics")[0], Line::Crumb(Section::Lyrics));
        for (words, page) in [
            ("size", Section::Look),
            ("color of switches", Section::Look),
            ("width", Section::Small),
            ("second island", Section::Beside),
            ("next song", Section::Spotify),
            ("like button", Section::Spotify),
            ("spotify volume", Section::Spotify),
            ("animations", Section::Look),
            ("caps lock", Section::Notifications),
            ("reconnect", Section::Notifications),
            ("alarm", Section::Timers),
            ("keep a history", Section::History),
            ("log", Section::History),
            ("swear words", Section::Lyrics),
            ("discord", Section::Bars),
            ("fullscreen", Section::Hiding),
            ("autostart", Section::General),
            ("reset", Section::General),
            ("monitor", Section::Look),
            ("visualizer", Section::Bars),
            ("fahrenheit", Section::Weather),
            ("pull requests", Section::GitHub),
            ("dependabot", Section::GitHub),
            ("mixer", Section::Sound),
            ("toast", Section::Notifications),
            ("exchange", Section::Tools),
            ("ocr", Section::Tools),
            ("big player", Section::Large),
            ("diff", Section::Changes),
            ("lrclib", Section::Sources),
            ("wrapped", Section::Wraps),
            ("debug", Section::Updates),
            // and what's like it
            ("celsius", Section::Weather),
            ("changelog", Section::Updates),
            ("cpu", Section::Pages),
            ("tutorial", Section::General),
            ("karaoke", Section::Lyrics),
        ] {
            let list = first(words);
            let on = |row: &Line| matches!(row, Line::Crumb(s) | Line::Go(s, ..) if *s == page);
            assert!(list.iter().take(5).any(on), "{words}: {list:?}");
        }
        // pages with a layout of their own come up as a whole
        for (words, page) in [
            ("hotkeys", Section::Keys),
            ("delete data", Section::Privacy),
            ("chatgpt", Section::Apps),
        ] {
            let list = first(words);
            let on = |row: &Line| matches!(row, Line::Go(s, ..) if *s == page);
            assert!(list.iter().any(on), "{words}: {list:?}");
        }
        // an app is found itself, and nowhere else
        for (words, feed) in [
            ("obs", Feed::Obs),
            ("recording", Feed::Obs),
            ("ntfy", Feed::Ntfy),
            ("push notifications", Feed::Ntfy),
            ("home assistant", Feed::Home),
            ("smart home", Feed::Home),
            ("gitlab", Feed::GitLab),
            ("merge requests", Feed::GitLab),
            ("outlook", Feed::Microsoft),
            ("connect microsoft", Feed::Microsoft),
            ("todo", Feed::Microsoft),
            ("twitch", Feed::Twitch),
            ("streamers", Feed::Twitch),
        ] {
            let list = first(words);
            let at = list.iter().position(|r| *r == Line::App(feed));
            assert!(at.is_some_and(|i| i < 6), "{words}: {list:?}");
            assert_eq!(list.iter().filter(|r| **r == Line::App(feed)).count(), 1, "{words}");
        }
        assert_eq!(first("twitch")[..2], [Line::Crumb(Section::Apps), Line::App(Feed::Twitch)]);
        assert!(matches!(first("xyzzy")[..], [Line::Note(_)]));
        // what's called that comes before what's only like it
        assert!(first("volume").iter().all(|r| r.says().0 != "Song title"));
        for words in ["volume", "size", "number of bars"] {
            let name = split(first(words)[1].says().0);
            assert!(split(words).iter().all(|w| name.contains(w)), "{words}: {name:?}");
        }
        // without any words, all pages are there
        let all = first(" ");
        let on = |s: &Section| all.iter().any(|r| matches!(r, Line::Go(o, ..) if o == s));
        assert!(Section::ALL[1..].iter().all(on));
        // and what's changed there shows the same as on its own page
        let hits = Hits::of("joined", &n);
        assert_eq!(hits.page_of(None, Some(Part::Pick(Pick::Pair, 1))), Some(Section::Beside));
        assert_eq!(hits.page_of(Some(Dial::Size), None), None);
    }

    /// Whoever finds a setting has to understand it without what's around it.
    #[test]
    fn no_two_settings_have_the_same_name() {
        let n = Counts { screens: 2, ..Counts::default() };
        let mut names = Vec::new();
        for s in Section::ALL.into_iter().filter(|s| *s != Section::Find) {
            for row in rows(s, &n) {
                let own = matches!(
                    row,
                    Line::Toggle(..)
                        | Line::Pick(..)
                        | Line::Show(..)
                        | Line::Dial(..)
                        | Line::Count(..)
                );
                if own {
                    assert!(!names.contains(&row.says().0), "{row:?}");
                    names.push(row.says().0);
                }
            }
        }
    }

    #[test]
    fn buttons_go_in_steps_from_end_to_end() {
        let all = [Dial::After, Dial::Notes, Dial::Early, Dial::SongEarly, Dial::Bars];
        for d in all {
            let mut s = Settings::default();
            d.set(&mut s, 0.0);
            let mut words = vec![d.words(&s)];
            while d.of(&s) < 0.999 {
                let to = d.next(&s, true);
                d.set(&mut s, to);
                assert!(words.last() != Some(&d.words(&s)), "{d:?} stops at {words:?}");
                words.push(d.words(&s));
            }
            // and the same way back
            while let Some(word) = words.pop() {
                assert_eq!(word, d.words(&s), "{d:?}");
                let to = d.next(&s, false);
                d.set(&mut s, to);
            }
        }
    }

    #[test]
    fn everything_to_pick_is_on_a_page_and_kept() {
        for p in Pick::ALL {
            let n = Counts { screens: 2, ..Counts::default() };
            let is = |row: &Line| match row {
                Line::Pick(q, ..) | Line::Show(q, ..) => *q == p,
                Line::Accents => p == Pick::Accent,
                _ => false,
            };
            let own = |s: &Section| (p == Pick::Who && *s == Section::Apps) as usize;
            let on = |s: &Section| rows(*s, &n).iter().filter(|r| is(r)).count() + own(s);
            assert_eq!(Section::ALL.iter().map(on).sum::<usize>(), 1, "{p:?}");
            // that one adds to a list
            for i in (0..p.names().len()).filter(|_| p != Pick::Deal) {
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
        // Ctrl and Tab goes through them one by one
        for (i, s) in Section::ALL.into_iter().enumerate() {
            assert_eq!(s as usize, i);
        }
        let tops = Section::ALL.map(|s| s.top());
        assert!(tops.windows(2).all(|w| w[1] - w[0] >= 33.0));
        // with room for a heading above the first of each group
        for (words, first) in Section::GROUPS {
            assert!(first.top() - tops[first as usize - 1] >= 32.0 + GROUP, "{words}");
            assert_eq!(first.path(), format!("{words} › {}", first.name()));
        }
        // nobody has to guess which of two it is
        let mut names = Section::ALL.map(|s| s.name()).to_vec();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), Section::ALL.len());
    }

    /// What folds out of a row is on its card, and everything else on one of its own.
    #[test]
    fn rows_keep_apart_unless_they_belong_together() {
        let n = Counts { watches: 2, watch: Some(0), branches: 2, ..Counts::default() };
        let gaps: Vec<_> = laid(Section::GitHub, &n)
            .windows(2)
            .filter(|w| w[0].0.boxed() && w[1].0.boxed())
            .map(|w| (w[1].0, w[1].1.top - w[0].1.bottom))
            .collect();
        for (row, gap) in gaps {
            let own = matches!(row, Line::Pick(p, ..) if p.tells().is_some())
                || matches!(row, Line::Branch(_) | Line::Do(Part::Unwatch));
            assert_eq!(gap, if own { 0.0 } else { GAP }, "{row:?}");
        }
        let tells = |n: &Counts| {
            let all = laid(Section::GitHub, n);
            let on = |r: &Line| matches!(r, Line::Pick(..));
            let all: Vec<_> = all.into_iter().filter(|(r, _)| on(r)).map(|(_, a)| a).collect();
            all[1].top - all[0].bottom
        };
        assert_eq!((tells(&n), tells(&Counts::default())), (0.0, GAP));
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

    #[test]
    fn who_adds_the_weather_gets_it() {
        let sky = Card::ALL.iter().position(|c| *c == Card::Weather).unwrap();
        let mut s =
            Settings { weather: false, cards: vec![Tile::of(Card::Time)], ..Settings::default() };
        Pick::Deal.choose(&mut s, 0);
        assert!(!s.weather && s.cards.len() == 1);
        Pick::Deal.choose(&mut s, sky);
        assert!(s.weather && s.cards == CARDS);
    }

    #[test]
    fn lyrics_anywhere_are_enough_to_change_them() {
        let row = Line::Pick(Pick::Sung, "", "");
        let mut s = Settings { reads: false, ..Settings::default() };
        s.small = [Thing::Cover, Thing::Title, Thing::Bars];
        [s.corner, s.foot] = [Spot::Bars, Spot::Nothing];
        assert!(lacks(row, &s).is_some());
        s.reads = true;
        assert_eq!(lacks(row, &s), None);
    }

    #[test]
    fn lyrics_come_back_to_where_they_were() {
        let mut sings = Sings::default();
        let mut s = Settings {
            small: [Thing::Title, Thing::Words, Thing::Bars],
            corner: Spot::Words,
            foot: Spot::Bars,
            reads: false,
            ..Settings::default()
        };
        let before = s.clone();
        // only those that were on come back
        assert!(!sings.flip(&mut s, None));
        assert!(!Sings::PLACES.iter().any(|t| t.of(&s)));
        assert!(sings.flip(&mut s, None) && s == before);
        // one at a time
        assert!(!sings.flip(&mut s, Some(Toggle::Along)) && Toggle::Within.of(&s));
        assert!(sings.flip(&mut s, Some(Toggle::Along)) && s == before);
        assert!(sings.flip(&mut s, Some(Toggle::Reads)) && s.reads);
        // someone chose something else meanwhile, and that stays
        sings.flip(&mut s, Some(Toggle::Along));
        s.small = [Thing::Cover, Thing::Title, Thing::Time];
        assert!(sings.flip(&mut s, Some(Toggle::Along)));
        assert_eq!(s.small, [Thing::Cover, Thing::Words, Thing::Time]);
        // none were on to begin with
        let mut none = Settings { reads: false, ..Settings::default() };
        for t in [Toggle::Along, Toggle::Within] {
            if t.of(&none) {
                t.flip(&mut none);
            }
        }
        assert!(
            Sings::default().flip(&mut none, None) && Sings::PLACES.iter().all(|t| t.of(&none))
        );
    }
}
