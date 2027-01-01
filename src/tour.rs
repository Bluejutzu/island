//! The tour after the introduction: a blue cursor shows what's where on the real
//! island, and goes on once that was tried.

use crate::brain::View;
use crate::motion::Pose;
use crate::places::{Area, Button, Tab, WIDTH, buttons};
use crate::settings::Edge;

/// How large what it says is, and how far down that may reach.
pub const WIDE: f32 = 290.0;
pub const HIGH: f32 = 116.0;
const LOWEST: f32 = 440.0;
/// The buttons on it, from its top left corner.
pub const SKIP: Area = Area::new(8.0, HIGH - 38.0, 160.0, HIGH - 8.0);
pub const NEXT: Area = Area::new(WIDE - 96.0, HIGH - 38.0, WIDE - 10.0, HIGH - 8.0);
/// Seconds to see what came of it before it goes on.
const STAYS: f64 = 1.5;

/// One thing to try.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Open,
    Tabs,
    Shelf,
    Volume,
    Keys,
    Quick,
    Menu,
    Done,
}

/// What someone just did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Did {
    Opened,
    Turned,
    Scrolled,
    Called,
    Asked,
    Menu,
}

/// What a click on it is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Skip,
    Next,
    Nothing,
}

impl Stop {
    pub const ALL: [Self; 8] = [
        Self::Open,
        Self::Tabs,
        Self::Shelf,
        Self::Volume,
        Self::Keys,
        Self::Quick,
        Self::Menu,
        Self::Done,
    ];

    /// `{}` is for the keys.
    pub fn words(self) -> [&'static str; 2] {
        match self {
            Self::Open => ["This is your island", "Click it, and it opens."],
            Self::Tabs => {
                ["Its pages are down here", "Click one, or hold Shift and turn the wheel."]
            }
            Self::Shelf => [
                "This is the shelf",
                "Files wait here until you drag them out again. New screenshots can come here too.",
            ],
            Self::Volume => {
                ["Turn the wheel on it", "That’s the volume, whatever you’re in the middle of."]
            }
            Self::Keys => ["Open it from anywhere", "Press {}. Once more closes it."],
            Self::Quick => {
                ["Ask it something", "Press {} and type 12*8, tea 5 min or the name of an app."]
            }
            Self::Menu => ["Right-click it", "Timers, hiding and all of the settings are there."],
            Self::Done => {
                ["That was the tour", "You can start it again from the settings, any time."]
            }
        }
    }

    /// What finishes it, besides the button.
    fn wants(self) -> Option<Did> {
        Some(match self {
            Self::Open => Did::Opened,
            Self::Tabs => Did::Turned,
            Self::Volume => Did::Scrolled,
            Self::Keys => Did::Called,
            Self::Quick => Did::Asked,
            Self::Menu => Did::Menu,
            Self::Shelf | Self::Done => return None,
        })
    }

    /// It's about something on a page, which stays open for it.
    pub fn on_page(self) -> bool {
        matches!(self, Self::Tabs | Self::Shelf)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tour {
    stops: Vec<Stop>,
    at: usize,
    /// When it was tried.
    tried: Option<f64>,
    page: Option<Tab>,
}

impl Tour {
    /// Without what wouldn't work, such as keys nobody chose.
    pub fn new(without: &[Stop]) -> Self {
        let stops = Stop::ALL.into_iter().filter(|s| !without.contains(s)).collect();
        Self { stops, at: 0, tried: None, page: None }
    }

    pub fn stop(&self) -> Stop {
        self.stops[self.at]
    }

    /// The how manieth it is, and of how many.
    pub fn count(&self) -> (usize, usize) {
        (self.at + 1, self.stops.len())
    }

    pub fn is_last(&self) -> bool {
        self.at + 1 == self.stops.len()
    }

    pub fn tried(&self) -> bool {
        self.tried.is_some()
    }

    pub fn did(&mut self, what: Did, now: f64) {
        if self.stop().wants() == Some(what) && self.tried.is_none() {
            self.tried = Some(now);
        }
    }

    /// Looks at what's open. Returns whether it's time to go on, which waits for the
    /// quick bar or a menu to close.
    pub fn look(&mut self, page: Option<Tab>, asks: bool, menu: bool, now: f64) -> bool {
        match (std::mem::replace(&mut self.page, page), page) {
            (None, Some(_)) => self.did(Did::Opened, now),
            (Some(a), Some(b)) if a != b => self.did(Did::Turned, now),
            _ => {}
        }
        if asks {
            self.did(Did::Asked, now);
        }
        if menu {
            self.did(Did::Menu, now);
        }
        !asks && !menu && self.tried.is_some_and(|t| now - t >= STAYS)
    }

    /// Seconds until it goes on by itself.
    pub fn goes_in(&self, now: f64) -> Option<f64> {
        self.tried.map(|t| (STAYS - (now - t)).max(0.05))
    }

    /// The next one, or `false` at the end.
    pub fn go_on(&mut self) -> bool {
        self.tried = None;
        self.at = (self.at + 1).min(self.stops.len());
        if self.at == self.stops.len() {
            self.at -= 1;
            return false;
        }
        true
    }
}

/// Where everything is, measured from the middle of the island, and from `gap` above it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spots {
    /// The tip of the cursor.
    pub tip: (f32, f32),
    /// The top left corner of what it says.
    pub says: (f32, f32),
    /// What it's about.
    pub ring: Area,
}

pub fn spots(stop: Stop, view: View, pose: Pose, edge: Edge) -> Spots {
    let half = pose.width / 2.0;
    let all = Area::new(-half, pose.gap, half, pose.gap + pose.height);
    // the big island has them elsewhere
    let tabs = buttons(view).into_iter().filter(|_| pose.width == WIDTH);
    let tabs = tabs.filter(|(b, _)| matches!(b, Button::Tab(_))).map(|(_, a)| a);
    let tabs = tabs.reduce(|a, b| {
        let (left, right) = (a.left.min(b.left), a.right.max(b.right));
        Area::new(left, a.top.min(b.top), right, a.bottom.max(b.bottom))
    });
    let tabs = tabs
        .filter(|_| stop == Stop::Tabs)
        .map(|a| Area::new(a.left - half, a.top + pose.gap, a.right - half, a.bottom + pose.gap));
    let ring = tabs.unwrap_or(all);
    let tip = (
        ring.left + (ring.right - ring.left) * 0.68,
        ring.top + (ring.bottom - ring.top) * if tabs.is_some() { 0.7 } else { 0.56 },
    );
    let says = match edge {
        Edge::Top => (tip.0 + 12.0, (all.bottom.max(tip.1 + 18.0) + 14.0).min(LOWEST - HIGH)),
        Edge::Bottom => {
            let lowest = 2.0 * pose.gap + pose.height;
            (tip.0 + 12.0, (all.top - 14.0 - HIGH).max(lowest - LOWEST))
        }
        Edge::Left => (all.right.max(tip.0 + 18.0) + 14.0, tip.1 + 12.0),
        Edge::Right => (all.left - 14.0 - WIDE, tip.1 + 12.0),
    };
    Spots { tip, says, ring }
}

/// What's at a point, for what it says at `says`.
pub fn hit(says: (f32, f32), x: f32, y: f32) -> Option<Press> {
    let (x, y) = (x - says.0, y - says.1);
    if !Area::new(0.0, 0.0, WIDE, HIGH).holds(x, y, 0.0) {
        return None;
    }
    Some(match () {
        _ if NEXT.holds(x, y, 4.0) => Press::Next,
        _ if SKIP.holds(x, y, 0.0) => Press::Skip,
        _ => Press::Nothing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brain::Brain;
    use crate::places::{Page, Panes};
    use crate::settings::Look;

    #[test]
    fn it_goes_on_once_it_was_tried() {
        let mut t = Tour::new(&[]);
        assert!(!t.look(None, false, false, 0.0) && t.stop() == Stop::Open);
        // something else doesn't count
        t.did(Did::Scrolled, 1.0);
        assert!(!t.tried());
        assert!(!t.look(Some(Tab::Music), false, false, 2.0) && t.tried());
        assert!(!t.look(Some(Tab::Music), false, false, 3.0));
        assert!(t.look(Some(Tab::Music), false, false, 3.6) && t.go_on());
        // the page that's open is no other one
        assert!(!t.look(Some(Tab::Music), false, false, 9.0) && !t.tried());
        t.look(Some(Tab::Clock), false, false, 10.0);
        assert!(t.tried() && t.goes_in(10.5).unwrap() < 1.01);
    }

    #[test]
    fn it_waits_for_the_quick_bar_and_leaves_out_what_has_no_keys() {
        let mut t = Tour::new(&[Stop::Open, Stop::Tabs, Stop::Shelf, Stop::Volume, Stop::Keys]);
        assert_eq!((t.stop(), t.count()), (Stop::Quick, (1, 3)));
        assert!(!t.look(None, true, false, 0.0) && !t.look(None, true, false, 20.0));
        assert!(t.look(None, false, false, 21.0) && t.go_on());
        assert!(!t.look(None, false, true, 22.0) && t.look(None, false, false, 24.0));
        assert!(t.go_on() && t.is_last() && !t.go_on());
        assert_eq!(t.stop(), Stop::Done);
    }

    #[test]
    fn everything_has_a_place() {
        let brain = Brain::default();
        for look in [Look::Edge, Look::Floating] {
            let shelf = View::Open(Page::Shelf(0, Panes::default()));
            for (stop, view) in Stop::ALL.map(|s| (s, if s.on_page() { shelf } else { View::Rest }))
            {
                let pose = brain.pose(look, view);
                let s = spots(stop, view, pose, Edge::Top);
                assert!(s.ring.holds(s.tip.0, s.tip.1, 0.0), "{stop:?} {s:?}");
                assert!(s.says.1 + HIGH <= LOWEST && s.says.0 + WIDE < 600.0, "{stop:?} {s:?}");
                assert!(s.says.1 > pose.gap + pose.height, "{stop:?} hides what it's about");
                assert_eq!(s.ring.right - s.ring.left < pose.width, stop == Stop::Tabs);
                let next = (s.says.0 + WIDE - 40.0, s.says.1 + HIGH - 20.0);
                assert_eq!(hit(s.says, next.0, next.1), Some(Press::Next));
                assert_eq!(hit(s.says, s.tip.0, s.tip.1), None);
                for edge in [Edge::Bottom, Edge::Left, Edge::Right] {
                    let pose = edge.rests(view, pose);
                    let (x, y) = spots(stop, view, pose, edge).says;
                    let (half, top) = (pose.width / 2.0, pose.gap);
                    let off = x >= half || x + WIDE <= -half || y + HIGH <= top;
                    assert!(off, "{stop:?} hides it at the {edge:?}");
                }
            }
        }
    }
}
