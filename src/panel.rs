//! The island's own menu, and what its settings window holds: where everything
//! sits and what a click lands on, in units from the top left corner.

use crate::apps::Who;
use crate::places::{Area, Track};
use crate::settings::{Amount, Colours, EVERY, Extra, Look, PACE, Paused, Settings};
use crate::title::When;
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

    pub fn main(timers: &[u32], timer: bool, awake: bool, hidden: bool) -> Self {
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

pub const WIDE: f32 = 640.0;
pub const HIGH: f32 = 460.0;
/// Where the pages start, next to their names.
pub const LEFT: f32 = 192.0;
pub const RIGHT: f32 = WIDE - 28.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Look,
    Songs,
    Titles,
    Colours,
    Bars,
    Player,
    Apps,
    Shelf,
    General,
    Updates,
}

impl Section {
    pub const ALL: [Self; 10] = [
        Self::Look,
        Self::Songs,
        Self::Titles,
        Self::Colours,
        Self::Bars,
        Self::Player,
        Self::Apps,
        Self::Shelf,
        Self::General,
        Self::Updates,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Look => "Look",
            Self::Songs => "Songs",
            Self::Titles => "Long titles",
            Self::Colours => "Colours",
            Self::Bars => "Bars",
            Self::Player => "Player",
            Self::Apps => "Apps",
            Self::Shelf => "Shelf and timers",
            Self::General => "General",
            Self::Updates => "Updates",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toggle {
    Song,
    Screenshots,
    Copied,
    Start,
    Tabs,
    Peek,
    /// The `island` command may show and ask things.
    Commands,
    Caps,
    Mixer,
    Extra(Extra),
}

impl Toggle {
    const EXTRAS: usize = 9;
    pub const COUNT: usize = Self::EXTRAS + Extra::ALL.len();

    /// Whether it's on, except for `Start`, which only Windows knows.
    pub fn of(self, s: &Settings) -> bool {
        match self {
            Self::Song => s.show_song,
            Self::Screenshots => s.screenshots,
            Self::Copied => s.copied,
            Self::Start => false,
            Self::Tabs => s.tabs,
            Self::Peek => s.peek,
            Self::Commands => s.commands,
            Self::Caps => s.caps,
            Self::Mixer => s.mixer,
            Self::Extra(e) => s.extras.has(e),
        }
    }

    pub fn flip(self, s: &mut Settings) {
        let on = match self {
            Self::Song => &mut s.show_song,
            Self::Screenshots => &mut s.screenshots,
            Self::Copied => &mut s.copied,
            Self::Start => return,
            Self::Tabs => &mut s.tabs,
            Self::Peek => &mut s.peek,
            Self::Commands => &mut s.commands,
            Self::Caps => &mut s.caps,
            Self::Mixer => &mut s.mixer,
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
            Self::Tabs,
            Self::Peek,
            Self::Commands,
            Self::Caps,
            Self::Mixer,
        ];
        rest.into_iter().chain(Extra::ALL.map(Self::Extra))
    }

    pub fn slot(self) -> usize {
        match self {
            Self::Song => 0,
            Self::Screenshots => 1,
            Self::Copied => 2,
            Self::Start => 3,
            Self::Tabs => 4,
            Self::Peek => 5,
            Self::Commands => 6,
            Self::Caps => 7,
            Self::Mixer => 8,
            Self::Extra(e) => Self::EXTRAS + e as usize,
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
    Look(Look),
    Screen(usize),
    Colours(Colours),
    Paused(Paused),
    /// When long titles glide by.
    Titles(When),
    /// Whether scrolling is for the volume of the app that plays.
    Own(bool),
    Amount(Amount),
    /// Whether the bars rise from the bottom.
    Below(bool),
    Who(Who),
    /// One of the apps on the list.
    App(usize),
    Toggle(Toggle),
    Less(usize),
    More(usize),
    /// Shows the introduction once more.
    Guide,
    File,
    Updates(Updates),
    /// Looks for a new version, or installs the one that was found.
    Check,
    /// Shows what's new in this version.
    News,
}

/// The most apps on the list of those that count.
pub const LISTED: usize = 10;

/// How many there are of what the pages list.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Counts {
    pub screens: usize,
    pub timers: usize,
    pub apps: usize,
}

pub fn parts(section: Section, n: Counts) -> Vec<(Part, Area)> {
    let Counts { screens, timers, apps } = n;
    let area = |left, top, right, bottom| Area { left, top, right, bottom };
    let mut list: Vec<_> = Section::ALL
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            let top = 60.0 + 36.0 * i as f32;
            (Part::Section(s), area(14.0, top, 168.0, top + 33.0))
        })
        .collect();
    // next to each other on one line
    let cells = |n: usize, top: f32, high: f32, gap: f32, left: f32| {
        let wide = (RIGHT - left - gap * (n as f32 - 1.0)) / n as f32;
        (0..n).map(move |i| {
            let x = left + (wide + gap) * i as f32;
            area(x, top, x + wide, top + high)
        })
    };
    let row = |top: f32| area(LEFT, top, RIGHT, top + 46.0);
    // a button at the right end of one
    let go = |top: f32| area(RIGHT - 92.0, top, RIGHT - 10.0, top + 32.0);
    // two next to each other, line by line
    let half = |i: usize, top: f32| {
        let (left, top) = (LEFT + 214.0 * (i % 2) as f32, top + 48.0 * (i / 2) as f32);
        area(left, top, left + 206.0, top + 40.0)
    };
    match section {
        Section::Look => {
            let looks = [Look::Edge, Look::Floating].map(Part::Look);
            list.extend(looks.into_iter().zip(cells(2, 66.0, 104.0, 12.0, LEFT)));
            list.push((Part::Toggle(Toggle::Tabs), row(264.0)));
            if screens > 1 {
                let cells = cells(screens.min(4), 326.0, 36.0, 0.0, LEFT + 100.0);
                list.extend((0..).map(Part::Screen).zip(cells));
            }
        }
        Section::Songs => {
            for (i, t) in [Toggle::Song, Toggle::Peek].into_iter().enumerate() {
                list.push((Part::Toggle(t), row(66.0 + 54.0 * i as f32)));
            }
            let all = [Paused::Leaves, Paused::Lingers, Paused::Stays].map(Part::Paused);
            list.extend(all.into_iter().zip(cells(3, 218.0, 36.0, 0.0, LEFT)));
            let all = [false, true].map(Part::Own);
            list.extend(all.into_iter().zip(cells(2, 306.0, 36.0, 0.0, LEFT)));
        }
        Section::Titles => {
            let all = [When::Never, When::Once, When::Every].map(Part::Titles);
            list.extend(all.into_iter().zip(cells(3, 190.0, 36.0, 0.0, LEFT)));
        }
        Section::Colours => {
            let all = [Colours::Flow, Colours::Still, Colours::Off].map(Part::Colours);
            list.extend(all.into_iter().zip(cells(3, 190.0, 36.0, 0.0, LEFT)));
        }
        Section::Bars => {
            let all = [Amount::Few, Amount::Normal, Amount::Many].map(Part::Amount);
            list.extend(all.into_iter().zip(cells(3, 190.0, 36.0, 0.0, LEFT)));
            let all = [false, true].map(Part::Below);
            list.extend(all.into_iter().zip(cells(2, 240.0, 36.0, 0.0, LEFT)));
        }
        Section::Player => {
            let all = Extra::ALL.map(|e| Part::Toggle(Toggle::Extra(e)));
            list.extend(all.into_iter().enumerate().map(|(i, p)| (p, half(i, 232.0))));
        }
        Section::Apps => {
            let all = [Who::All, Who::NoBrowsers, Who::Picked].map(Part::Who);
            list.extend(all.into_iter().zip(cells(3, 66.0, 36.0, 0.0, LEFT)));
            list.extend((0..apps.min(LISTED)).map(|i| (Part::App(i), half(i, 140.0))));
        }
        Section::Shelf => {
            list.push((Part::Toggle(Toggle::Screenshots), row(66.0)));
            list.push((Part::Toggle(Toggle::Copied), row(120.0)));
            for (i, a) in cells(timers.clamp(1, 5), 222.0, 88.0, 10.0, LEFT).enumerate() {
                if i < timers {
                    let (middle, top) = ((a.left + a.right) / 2.0, a.bottom - 36.0);
                    list.push((Part::Less(i), area(middle - 31.0, top, middle - 3.0, top + 28.0)));
                    list.push((Part::More(i), area(middle + 3.0, top, middle + 31.0, top + 28.0)));
                }
            }
        }
        Section::General => {
            let all = [Toggle::Start, Toggle::Caps, Toggle::Mixer, Toggle::Commands];
            for (i, t) in all.into_iter().enumerate() {
                list.push((Part::Toggle(t), row(66.0 + 54.0 * i as f32)));
            }
            list.push((Part::Guide, go(289.0)));
            list.push((Part::File, go(343.0)));
        }
        Section::Updates => {
            list.push((Part::Check, go(73.0)));
            list.push((Part::News, go(127.0)));
            let all = [Updates::Alone, Updates::Tell, Updates::Off].map(Part::Updates);
            list.extend(all.into_iter().zip(cells(3, 226.0, 36.0, 0.0, LEFT)));
        }
    }
    list
}

pub fn dials(section: Section) -> Vec<(Dial, Track)> {
    let at = |top: f32, all: &[Dial]| {
        let track =
            |i: usize| Track { left: LEFT + 104.0, right: RIGHT - 8.0, y: top + 32.0 * i as f32 };
        all.iter().enumerate().map(|(i, d)| (*d, track(i))).collect()
    };
    match section {
        Section::Look => at(208.0, &[Dial::Bounce, Dial::Pace]),
        Section::Colours => at(256.0, &[Dial::Strength, Dial::Speed, Dial::Waves]),
        Section::Bars => at(306.0, &[Dial::Lively]),
        Section::Titles => at(256.0, &[Dial::Glide, Dial::Every]),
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
    if let Some((d, t)) = dials(section).into_iter().find(|(_, t)| on(t)) {
        return Some(Touch::Dial(d, t.along(x)));
    }
    let list = parts(section, n);
    list.into_iter().find(|(_, a)| a.holds(x, y, 0.0)).map(|(p, _)| Touch::Part(p))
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
            list.push(Menu::main(&[1, 5, 10, 25, 1440, 7], on, on, on));
            list.push(Menu::main(&[], on, !on, on));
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
            for (screens, timers, apps) in [(1, 0, 0), (2, 4, 3), (4, 5, 10), (9, 12, 40)] {
                let n = Counts { screens, timers, apps };
                let list = parts(section, n);
                for (p, a) in &list {
                    assert!(a.left >= 0. && a.right <= WIDE && a.bottom <= HIGH - 40.0, "{p:?}");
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
                for (d, t) in dials(section) {
                    let hit = touch(section, n, (t.left + t.right) / 2.0, t.y);
                    assert_eq!(hit, Some(Touch::Dial(d, 0.5)));
                    assert!(list.iter().all(|(_, a)| !a.holds(t.left + 9.0, t.y, 12.0)), "{d:?}");
                }
            }
        }
    }

    #[test]
    fn dials_come_back_the_same() {
        let mut s = Settings::default();
        let all = [Dial::Bounce, Dial::Pace, Dial::Strength, Dial::Speed, Dial::Waves];
        for d in all.into_iter().chain([Dial::Lively, Dial::Every, Dial::Glide]) {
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
