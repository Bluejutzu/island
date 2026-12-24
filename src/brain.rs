//! Decides which pose the island wants, from where the pointer is and what was
//! clicked. Time is passed in as seconds, so tests don't have to wait.

use crate::motion::Pose;
use crate::settings::Look;

/// The pointer starts to matter this close.
pub const REACH: f32 = 140.0;
/// A slip off the open island gets this long to come back...
const STRAY: f64 = 0.42;
/// ...and this long when it's clearly heading somewhere else.
const GONE: f64 = 0.22;
const FAR: f32 = 120.0;

#[derive(Debug, Default)]
pub struct Brain {
    open: bool,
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
        self.left_at = None;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.left_at = None;
    }

    pub fn pose(&self, look: Look) -> Pose {
        let (width, height, radius, shoulder) = if self.open {
            (360.0, 120.0, 34.0, 22.0)
        } else {
            let on = if self.over { 1.0 } else { 0.0 };
            (
                104.0 + 30.0 * self.near + 10.0 * on,
                12.0 + 8.0 * self.near + 4.0 * on,
                7.0 + 4.0 * self.near + 2.0 * on,
                5.0 + 3.0 * self.near,
            )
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
    let shell = ["Progman", "WorkerW", "XamlExplorerHostIslandWindow"];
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
    }

    #[test]
    fn swells_as_the_pointer_gets_near() {
        let mut b = Brain::default();
        let mut width_at = |d| {
            b.pointer(d, 0.0);
            b.pose(Look::Edge).width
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
