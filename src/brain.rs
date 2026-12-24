//! Decides which pose the island wants, from where the pointer is and what was
//! clicked. Time is passed in as seconds, so tests don't have to wait.

use crate::motion::{Art, Pose};
use crate::player::{self, Layout};
use crate::settings::Look;

/// The pointer starts to matter this close.
pub const REACH: f32 = 140.0;
/// A slip off the open island gets this long to come back...
const STRAY: f64 = 0.42;
/// ...and this long when it's clearly heading somewhere else.
const GONE: f64 = 0.22;
const FAR: f32 = 120.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum View {
    /// The thin lip.
    Rest,
    /// Cover, title and dancing bars, with the timer next to them if one runs.
    Song {
        timer: bool,
    },
    Player(Layout),
    /// Opened while there's nothing to show.
    Nothing,
    Timer,
    TimerOpen,
    Volume,
    Power,
}

impl View {
    pub const COUNT: usize = 8;

    /// Each kind of view has a number, whatever is in it.
    pub fn slot(self) -> usize {
        match self {
            Self::Rest => 0,
            Self::Song { .. } => 1,
            Self::Player(_) => 2,
            Self::Nothing => 3,
            Self::Timer => 4,
            Self::TimerOpen => 5,
            Self::Volume => 6,
            Self::Power => 7,
        }
    }
}

/// Something that shows for a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Notice {
    Volume,
    Power,
}

/// Everything that wants a place on the island.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Signals {
    /// There is a song to control.
    pub player: Option<Layout>,
    /// The song should be seen without opening the island.
    pub show_song: bool,
    pub timer: bool,
    /// The timer is ringing.
    pub rang: bool,
    pub notice: Option<Notice>,
}

#[derive(Debug, Default)]
pub struct Brain {
    open: bool,
    /// Opened to see the timer rather than the player.
    timer: bool,
    near: f32,
    over: bool,
    far: bool,
    left_at: Option<f64>,
}

impl Brain {
    pub fn is_open(&self) -> bool {
        self.open
    }

    /// `distance` from the pointer to the shape, 0 when on it.
    pub fn pointer(&mut self, distance: f32, now: f64) {
        // in steps, so a pointer that barely moves doesn't cause a redraw
        self.near = ((1.0 - distance / REACH).max(0.0) * 20.0).round() / 20.0;
        self.over = distance <= 0.0;
        self.far = distance > FAR;
        if self.over || !self.open {
            self.left_at = None;
        } else if self.left_at.is_none() {
            self.left_at = Some(now);
        }
        if let Some(left) = self.left_at
            && now - left >= if self.far { GONE } else { STRAY }
        {
            self.close();
        }
    }

    /// While the island is open and the pointer is off it, closing is on a clock.
    pub fn waiting(&self) -> bool {
        self.left_at.is_some()
    }

    pub fn click(&mut self) {
        self.open = !self.open;
        self.timer = false;
        self.left_at = None;
    }

    pub fn open_timer(&mut self) {
        (self.open, self.timer) = (true, true);
        self.left_at = None;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.left_at = None;
    }

    /// The one that matters most right now.
    pub fn view(&self, s: Signals) -> View {
        if s.rang {
            return View::TimerOpen;
        }
        if self.open {
            return match s.player {
                _ if s.timer && self.timer => View::TimerOpen,
                Some(layout) => View::Player(layout),
                None if s.timer => View::TimerOpen,
                None => View::Nothing,
            };
        }
        match s.notice {
            Some(Notice::Volume) => View::Volume,
            Some(Notice::Power) => View::Power,
            None if s.show_song && s.player.is_some() => View::Song { timer: s.timer },
            None if s.timer => View::Timer,
            None => View::Rest,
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
            View::Song { timer } => {
                let width = if timer { 352.0 } else { 270.0 };
                (width + 12.0 * on, 40.0 + 4.0 * on, 18.0 + 2.0 * on, 14.0)
            }
            View::Timer => (124.0 + 12.0 * on, 40.0 + 4.0 * on, 18.0 + 2.0 * on, 14.0),
            View::TimerOpen => (350.0, 92.0, 34.0, 22.0),
            View::Volume => (304.0, 46.0, 22.0, 18.0),
            View::Power => (222.0, 40.0, 18.0, 14.0),
            View::Player(layout) => (player::WIDTH, layout.height(), 36.0, 22.0),
            View::Nothing => (270.0, 76.0, 30.0, 18.0),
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

/// The cover travels between its small and its large place.
pub fn art(view: View, pose: Pose) -> Art {
    match view {
        View::Player(_) => Art { x: 20.0, y: 20.0, side: 72.0 },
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
    fn swells_as_the_pointer_gets_near() {
        let mut b = Brain::default();
        let mut width_at = |d| {
            b.pointer(d, 0.0);
            b.pose(Look::Edge, View::Rest).width
        };
        assert_eq!(width_at(500.0), 104.0);
        assert!(width_at(70.0) > 104.0);
        assert!(width_at(0.0) > width_at(70.0));
    }

    #[test]
    fn hovering_does_not_open_it() {
        let mut b = Brain::default();
        for t in 0..100 {
            b.pointer(0.0, t as f64);
        }
        assert!(!b.is_open());
        b.click();
        assert!(b.is_open());
    }

    #[test]
    fn shows_what_there_is_to_show() {
        let mut b = Brain::default();
        let layout = Layout { length: Some(200.0) };
        let nothing = Signals::default();
        let song = Signals { player: Some(layout), show_song: true, ..nothing };
        let timer = Signals { timer: true, ..nothing };
        let both = Signals { timer: true, ..song };
        assert_eq!(b.view(nothing), View::Rest);
        assert_eq!(b.view(Signals { show_song: false, ..song }), View::Rest);
        assert_eq!(b.view(song), View::Song { timer: false });
        assert_eq!(b.view(both), View::Song { timer: true });
        assert_eq!(b.view(timer), View::Timer);
        assert_eq!(b.view(Signals { notice: Some(Notice::Volume), ..both }), View::Volume);
        b.click();
        assert_eq!(b.view(nothing), View::Nothing);
        assert_eq!(b.view(Signals { notice: Some(Notice::Volume), ..both }), View::Player(layout));
        assert_eq!(b.view(timer), View::TimerOpen);
        b.click();
        b.open_timer();
        assert_eq!(b.view(both), View::TimerOpen);
        assert_eq!(b.view(song), View::Player(layout));
        // a ringing timer goes before everything
        assert_eq!(b.view(Signals { rang: true, ..both }), View::TimerOpen);
    }

    #[test]
    fn a_slip_is_forgiven_but_leaving_is_not() {
        let mut b = Brain::default();
        b.click();
        b.pointer(0.0, 0.0);
        b.pointer(20.0, 1.0);
        b.pointer(20.0, 1.3);
        assert!(b.is_open() && b.waiting());
        b.pointer(0.0, 1.35);
        assert!(!b.waiting());
        b.pointer(20.0, 2.0);
        b.pointer(20.0, 2.5);
        assert!(!b.is_open());
    }

    #[test]
    fn closes_sooner_when_far_away() {
        let mut b = Brain::default();
        b.click();
        b.pointer(400.0, 0.0);
        b.pointer(400.0, 0.25);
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
