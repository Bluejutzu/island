//! Tells tools/smoke.ps1 where to click in the settings window, by the name of a `Part`, so
//! a new row there doesn't move anything away from it. It reads the settings from its input:
//! `places 1000 668 658 songs 0 "Pick(Paused, 2)"` says how many notches to scroll down, how
//! far that is then, and one or two points to click. The third number is how far down nothing
//! covers the window, such as the taskbar.

use std::io::Read;

use island::connect::feeds::Feed;
use island::day::weather::Place;
use island::setup::panel::*;
use island::setup::settings::Settings;
use island::shape::places::{Area, Small};

/// What one notch of the wheel scrolls.
const NOTCH: f32 = 110.0;

type Point = (f32, f32);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut text = String::new();
    let _ = std::io::stdin().read_to_string(&mut text);
    match answer(&args, &Settings::parse(&text)) {
        Ok(words) => println!("{words}"),
        Err(why) => {
            println!("{why}");
            std::process::exit(1);
        }
    }
}

fn answer(args: &[String], s: &Settings) -> Result<String, String> {
    let [wide, high, until, page, scroll, what, words @ ..] = args else {
        return Err("places <wide> <high> <until> <page> <scroll> <part> [words]".into());
    };
    let number = |text: &String| text.parse::<f32>().map_err(|_| format!("{text} is no number"));
    let (until, scroll) = (number(until)?, number(scroll)?);
    let named = |s: &Section| format!("{s:?}").eq_ignore_ascii_case(page);
    let section = Section::ALL.into_iter().find(named).ok_or(format!("no page {page}"))?;
    let room = Room { wide: number(wide)?, high: number(high)?, side: 1.0 };
    let n = counts(s, room, words.first().map_or("", |w| w));
    // or an app is open there
    let open = |feed: Option<Feed>| {
        let opened = Opened::Card { connects: feed.is_none(), feed, lately: 0 };
        find(section, Counts { opened, ..n }, until, scroll, what)
    };
    let (down, to, points) = find(section, n, until, scroll, what)
        .or_else(|| open(None))
        .or_else(|| Feed::ALL.into_iter().find_map(|f| open(Some(f))))
        .ok_or(format!("no {what} on the page {page}"))?;
    let points: Vec<_> = points.iter().map(|(x, y)| format!("{x:.0} {y:.0}")).collect();
    Ok(format!("{down} {to:.0} {}", points.join(" ")))
}

/// What's known from the settings. Of the rest there are some, as only what comes after
/// them would be elsewhere.
fn counts(s: &Settings, room: Room, words: &str) -> Counts {
    let n = Counts {
        screens: 1,
        timers: s.timers.len(),
        cards: 8,
        mine: 8,
        entries: 8,
        running: 1,
        places: s.places.len(),
        here: s.places.contains(&Place::Here),
        tiles: s.cards.len(),
        clocks: s.clocks.len(),
        watches: s.watches.len(),
        profiles: s.profiles.len(),
        over: s.over.len(),
        changed: changed(s),
        small: Small { holes: true, ..Small::new(s, true, None) },
        room,
        ..Counts::default()
    };
    Counts { hits: Hits::of(words, &n), ..n }
}

/// The closest place to scroll to where all of it can be clicked.
fn find(
    section: Section,
    n: Counts,
    until: f32,
    scroll: f32,
    what: &str,
) -> Option<(i32, f32, Vec<Point>)> {
    // these are in the sidebar, which scrolls by itself
    let aside = what.starts_with("Section(");
    let most = if aside { longest_names(n.room) } else { longest(section, &n) };
    (0..100).flat_map(|i| [i, -i]).find_map(|down| {
        let to = (scroll + NOTCH * down as f32).clamp(0.0, most);
        let n = if aside { Counts { names: to, ..n } } else { Counts { scroll: to, ..n } };
        Some((down, to, points(section, n, until, what)?))
    })
}

fn points(section: Section, n: Counts, until: f32, what: &str) -> Option<Vec<Point>> {
    if what == "Undo" {
        return Some(vec![bar(n.room)[1].middle()]);
    }
    if let Some(a) = part(section, n, until, what) {
        return Some(vec![a]);
    }
    // it has to fold out first
    let name = what.strip_prefix("Pick(")?.split(',').next()?;
    let pick = Pick::ALL.into_iter().find(|p| format!("{p:?}") == name)?;
    let open = part(section, n, until, &format!("{:?}", Part::Open(pick)))?;
    let one = part(section, Counts { open: Some(pick), ..n }, until, what)?;
    Some(vec![open, one])
}

/// Where to click it, if all of it is in sight.
fn part(section: Section, n: Counts, until: f32, what: &str) -> Option<Point> {
    if let Some((_, t)) =
        dials(section, &n).into_iter().find(|(d, _)| format!("Dial({d:?})") == what)
    {
        return (t.y + 14.0 <= until).then_some(((t.left + t.right) / 2.0, t.y));
    }
    let all = |n| parts(section, n).into_iter().find(|(p, _)| format!("{p:?}") == what);
    let (p, a) = all(n)?;
    let high = |a: Area| a.bottom - a.top;
    if n.open.is_none() {
        let room = Room { high: 1e6, ..n.room };
        let (_, whole) = all(Counts { scroll: 0.0, names: 0.0, room, ..n })?;
        if high(a) < high(whole) - 0.5 {
            return None;
        }
    }
    let (x, y) = a.middle();
    // those on the small island have no arrow at their end
    let spot = |p: Pick| spots(&n).iter().any(|(o, _)| *o == p);
    let x = match p {
        Part::Open(pick) if pick != Pick::Who && !spot(pick) => value(a).middle().0,
        // what was just changed lies over the middle of the lowest rows
        _ if a.right - a.left > 400.0 => a.left + 56.0,
        _ => x,
    };
    (a.top >= 0.0 && a.bottom <= until).then_some((x, y))
}
