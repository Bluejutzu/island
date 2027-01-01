//! What the buttons without words do, and when it says so: once the pointer rests on
//! one for a moment.

use crate::brain::View;
use crate::panel::{Part, Toggle};
use crate::places::{Button, End, Page, Pane, Panel, Tab};

/// Seconds the pointer has to rest there.
const RESTS: f64 = 0.6;
/// Right after another one it's quicker, for so long.
const QUICK: f64 = 0.1;
const AFTER: f64 = 0.5;

/// What the pointer is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Over {
    Island(Button),
    Settings(Part),
}

#[derive(Debug, Default)]
pub struct Tips {
    over: Option<Over>,
    since: f64,
    /// It was clicked, so whoever that was knows what it does.
    clicked: bool,
    /// When the last one was there.
    last: Option<f64>,
}

impl Tips {
    /// Seconds until it says what that does, and none when it does now.
    pub fn follow(&mut self, over: Option<Over>, pressed: bool, now: f64) -> Option<f64> {
        if over != self.over {
            (self.over, self.since, self.clicked) = (over, now, false);
        }
        self.clicked |= pressed;
        if over.is_none() || self.clicked {
            return None;
        }
        let quick = self.last.is_some_and(|l| self.since - l < AFTER);
        let left = self.since + if quick { QUICK } else { RESTS } - now;
        if left <= 0.0 {
            self.last = Some(now);
        }
        Some(left.max(0.0))
    }

    /// Says it once more, although that was clicked.
    pub fn again(&mut self) {
        self.over = None;
    }
}

fn page(t: Tab) -> &'static str {
    match t {
        Tab::Home => "Overview",
        Tab::Music => "Music",
        Tab::Going => "What’s going on",
        Tab::Shelf => "Shelf",
        Tab::Clock => "Timers",
        Tab::Controls => "Controls",
        Tab::Busy => "Your PC",
        Tab::Weather => "Weather",
        Tab::Calendar => "Calendar",
        Tab::Hub => "GitHub",
        Tab::Yours => "From your scripts",
    }
}

/// What a button on the island does, unless it says so itself. `on` is whether it
/// plays, records, is muted, liked, kept or on the shelf already, or a timer.
pub fn button(view: View, b: Button, on: bool) -> Option<&'static str> {
    let open = if let View::Open(p) = view { Some(p) } else { None };
    let either = |yes, no| if on { yes } else { no };
    Some(match b {
        Button::Tab(t) => page(t),
        Button::Previous => "Previous song",
        Button::Toggle => either("Pause", "Play the song"),
        Button::Next => "Next song",
        Button::Then => "Play it now",
        Button::Shuffle => "Shuffle",
        Button::Repeat => "Repeat",
        Button::Like => either("Take the like back", "Like this song"),
        Button::Playlists => "Add to a playlist",
        Button::Genius => "Open on Genius",
        Button::Stats => "About this song",
        Button::Cover => "Go to the app that plays",
        Button::Times => "Show another time",
        Button::Larger => "Bigger player",
        Button::Smaller => "Make it small again",
        Button::Mute | Button::App(_) => either("Unmute", "Mute"),
        Button::Record => either("Stop the recording", "Record a voice note"),
        Button::Faster => "How fast it’s played",
        Button::Microphone if matches!(view, View::Call(..)) => {
            either("Unmute the microphone", "Mute the microphone")
        }
        Button::Before | Button::List => "Back",
        Button::Leave => "Close",
        Button::Colour => "Pick a colour from the screen",
        Button::All => "Drag this to take all files",
        Button::Remove(_) => "Take it off the shelf",
        Button::Window => "Go to its window",
        Button::Forget => "Take it off the list",
        Button::End(_) => either("Stop the timer", "Take it off the list"),
        Button::Pin(_) if matches!(open, Some(Page::Board(b)) if b.pane == Pane::Missed) => {
            "Remind me in an hour"
        }
        Button::Pin(_) => either("Don’t keep it for good", "Keep it for good"),
        Button::RowEnd(i) => match open? {
            Page::Board(b) => match (b.pane, b.ends.get(i)?) {
                (Pane::Notes, End::Sign) => "Copy",
                (Pane::Loads, End::Sign) => either("It’s on the shelf", "Put it on the shelf"),
                (Pane::Missed, _) => "Take it off the list",
                (_, End::Two) => "Forget it",
                (_, End::Voice | End::Plays) => either("Pause", "Play"),
                _ => return None,
            },
            Page::Agenda(a) if a.large => "Join the meeting",
            _ => return None,
        },
        Button::Turn(next) => match (open?, next) {
            (Page::Weather(_), false) => "Previous place",
            (Page::Weather(_), true) => "Next place",
            (Page::Slip(_), false) => "Previous card",
            (Page::Slip(_), true) => "Next card",
            (Page::Peek(_), false) => "Previous file",
            (Page::Peek(_), true) => "Next file",
            (Page::Wrap(_), false) => "Previous page",
            (Page::Wrap(_), true) => "Next page",
            (_, false) => "Earlier",
            (_, true) => "Later",
        },
        Button::Write if matches!(open?, Page::Agenda(_)) => "Add an event",
        Button::Delete => "Delete",
        Button::Site if matches!(open?, Page::Hub(_) | Page::Inside(_) | Page::Slip(_)) => {
            "Open in the browser"
        }
        Button::Write if matches!(open?, Page::Event(e) if e.here) => "Change it",
        Button::Write if matches!(open?, Page::Event(_)) => "Change it in the browser",
        Button::Chart => "Open in the browser",
        Button::Actions if matches!(open?, Page::Hub(h) if !h.large) => "Actions",
        Button::Person | Button::Face(_) => "Who made it",
        Button::Fold => match open? {
            Page::Inside(i) if i.panel == Panel::Folded => "Show the description",
            _ => "Hide the description",
        },
        // these have words, or are what they open
        Button::Microphone
        | Button::Write
        | Button::Site
        | Button::Actions
        | Button::By
        | Button::Entry(_)
        | Button::Source(_)
        | Button::Line(_)
        | Button::AddMinute
        | Button::Hold
        | Button::StopTimer
        | Button::Preset(_)
        | Button::Field
        | Button::Stopwatch
        | Button::Focus
        | Button::Tile(_)
        | Button::Clear
        | Button::Awake
        | Button::Tasks
        | Button::Found(_)
        | Button::Output(_)
        | Button::Card(_)
        | Button::Back
        | Button::Go
        | Button::Pick(_)
        | Button::Switch(_)
        | Button::Answer(_)
        | Button::Reply(_)
        | Button::Request
        | Button::Pane(_)
        | Button::Row(_)
        | Button::Folder
        | Button::Join
        | Button::Act(_)
        | Button::Going(_)
        | Button::Reopen
        | Button::Link(_)
        | Button::Forecasts
        | Button::Allow
        | Button::Town
        | Button::Span(_)
        | Button::Repo(_)
        | Button::Version
        | Button::Branch(_)
        | Button::Repos
        | Button::Checks
        | Button::Sight(_)
        | Button::Today
        | Button::Day(_)
        | Button::Event(_)
        | Button::Calendar(_)
        | Button::Peeked
        | Button::Place => return None,
    })
}

/// The same in the settings.
pub fn part(p: Part) -> Option<&'static str> {
    Some(match p {
        Part::Fold => "Show or hide the names",
        Part::Back => "Back",
        Part::Usual(_) | Part::UsualPick(_) | Part::UsualTimes(_) | Part::UsualSmall => {
            "Back to how it came"
        }
        Part::NoKeys(_) => "Remove these keys",
        Part::Grip(_) => "Drag it to another line",
        Part::Shade(_) => "Another colour",
        Part::Unplace(_)
        | Part::Untile(_)
        | Part::Uncalendar(_)
        | Part::Unclock(_)
        | Part::Leaves(_)
        | Part::Without(_) => "Remove",
        Part::Unsnip(_) => "Delete",
        Part::Wide(_) => "As wide as one or as two",
        // so there's one to see right where it's switched on
        Part::Toggle(Toggle::Tips) => "This is what it looks like",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places::{Agenda, Board, Hub, Inside};

    const PLAY: Option<Over> = Some(Over::Island(Button::Toggle));
    const NEXT: Option<Over> = Some(Over::Island(Button::Next));

    /// Seconds until it says something, in tenths.
    fn left(t: &mut Tips, over: Option<Over>, pressed: bool, now: f64) -> Option<i32> {
        t.follow(over, pressed, now).map(|left| (left * 10.0).round() as i32)
    }

    #[test]
    fn waits_until_the_pointer_rests() {
        let mut t = Tips::default();
        assert_eq!(left(&mut t, None, false, 0.0), None);
        assert_eq!(left(&mut t, PLAY, false, 1.0), Some(6));
        assert_eq!(left(&mut t, PLAY, false, 1.4), Some(2));
        assert_eq!(left(&mut t, PLAY, false, 1.7), Some(0));
        // the one beside it comes sooner, but not much later
        assert_eq!(left(&mut t, NEXT, false, 1.8), Some(1));
        assert_eq!(left(&mut t, NEXT, false, 2.0), Some(0));
        assert_eq!(left(&mut t, None, false, 2.1), None);
        assert_eq!(left(&mut t, PLAY, false, 4.0), Some(6));
    }

    #[test]
    fn a_click_is_enough() {
        let mut t = Tips::default();
        assert_eq!(left(&mut t, PLAY, false, 1.0), Some(6));
        assert_eq!(left(&mut t, PLAY, true, 1.2), None);
        assert_eq!(left(&mut t, PLAY, false, 9.0), None);
        // until the pointer was elsewhere, or it's asked for
        assert_eq!(left(&mut t, None, false, 10.0), None);
        assert_eq!(left(&mut t, PLAY, false, 11.0), Some(6));
        assert_eq!(left(&mut t, PLAY, true, 11.1), None);
        t.again();
        assert_eq!(left(&mut t, PLAY, false, 12.0), Some(6));
    }

    #[test]
    fn says_what_it_does_there() {
        let at = |p, b| button(View::Open(p), b, false);
        let agenda = Page::Agenda(Agenda::default());
        assert_eq!(at(agenda, Button::Write), Some("Add an event"));
        assert_eq!(at(agenda, Button::Turn(true)), Some("Later"));
        assert_eq!(at(agenda, Button::Site), None);
        let notes = Board { pane: Pane::Notes, rows: 1, ..Board::default() };
        let with = |end| Page::Board(Board { ends: [end; 5], ..notes });
        assert_eq!(at(with(End::Sign), Button::RowEnd(0)), Some("Copy"));
        assert_eq!(at(with(End::Word), Button::RowEnd(0)), None);
        assert_eq!(at(with(End::Sign), Button::Write), None);
        assert_eq!(at(Page::Nothing, Button::Toggle), Some("Play the song"));
        assert_eq!(button(View::Open(Page::Nothing), Button::Toggle, true), Some("Pause"));
        assert_eq!(button(View::Call(200.0, false), Button::Mute, true), Some("Unmute"));
    }

    /// All of it is there in other languages as well.
    #[test]
    fn speaks_every_language() {
        let folded = Inside { panel: Panel::Folded, large: true, ..Inside::default() };
        let boards = [Pane::Notes, Pane::Copied, Pane::Loads, Pane::Missed].map(|pane| {
            let end = match pane {
                Pane::Copied | Pane::Missed => End::Two,
                Pane::Notes => End::Voice,
                _ => End::Sign,
            };
            Page::Board(Board { pane, rows: 1, ends: [end; 5], ..Board::default() })
        });
        let mut views = vec![
            View::Call(200.0, false),
            View::Open(Page::Agenda(Agenda { large: true, ..Agenda::default() })),
            View::Open(Page::Weather(Default::default())),
            View::Open(Page::Wrap(Default::default())),
            View::Open(Page::Peek(true)),
            View::Open(Page::Slip(Default::default())),
            View::Open(Page::Hub(Hub::default())),
            View::Open(Page::Inside(folded)),
            View::Open(Page::Inside(Inside { panel: Panel::Open, ..folded })),
        ];
        views.extend(boards.map(View::Open));
        let mut buttons = vec![
            Button::Previous,
            Button::Toggle,
            Button::Next,
            Button::Then,
            Button::Shuffle,
            Button::Repeat,
            Button::Like,
            Button::Playlists,
            Button::Genius,
            Button::Stats,
            Button::Cover,
            Button::Times,
            Button::Larger,
            Button::Smaller,
            Button::Mute,
            Button::Microphone,
            Button::Record,
            Button::Faster,
            Button::Before,
            Button::Leave,
            Button::Colour,
            Button::All,
            Button::Remove(0),
            Button::Window,
            Button::Forget,
            Button::End(0),
            Button::Pin(0),
            Button::RowEnd(0),
            Button::Turn(false),
            Button::Turn(true),
            Button::Write,
            Button::Delete,
            Button::Site,
            Button::Person,
            Button::Fold,
        ];
        buttons.extend(Tab::ALL.map(Button::Tab));
        let mut all: Vec<_> = views
            .iter()
            .flat_map(|v| buttons.iter().flat_map(|b| [true, false].map(|on| button(*v, *b, on))))
            .flatten()
            .collect();
        let parts = [
            Part::Fold,
            Part::Back,
            Part::UsualTimes(false),
            Part::NoKeys(crate::keys::Deed::Open),
            Part::Grip(0),
            Part::Shade(0),
            Part::Unclock(0),
            Part::Unsnip(0),
            Part::Wide(0),
            Part::Toggle(Toggle::Tips),
        ];
        all.extend(parts.into_iter().filter_map(part));
        // these are the same everywhere
        all.retain(|w| !["GitHub", "Actions"].contains(w));
        let german: Vec<_> = include_str!("lang/de.txt").lines().step_by(3).collect();
        for words in all {
            assert!(german.contains(&words), "{words}");
        }
    }
}
