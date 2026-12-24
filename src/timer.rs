//! A countdown.

use crate::song::clock;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timer {
    ends: f64,
    total: f64,
    rang: bool,
}

impl Timer {
    pub fn start(minutes: u32, now: f64) -> Self {
        let total = minutes as f64 * 60.0;
        Self { ends: now + total, total, rang: false }
    }

    /// Seconds to go.
    pub fn left(&self, now: f64) -> f64 {
        (self.ends - now).clamp(0.0, self.total)
    }

    pub fn rang(&self) -> bool {
        self.rang
    }

    /// True once, when the time is up.
    pub fn ring(&mut self, now: f64) -> bool {
        let first = !self.rang && now >= self.ends;
        self.rang |= first;
        first
    }

    /// Also works after it rang, for one more minute.
    pub fn add_minute(&mut self, now: f64) {
        if self.rang {
            *self = Self::start(1, now);
        } else {
            self.ends += 60.0;
            self.total += 60.0;
        }
    }

    pub fn face(&self, now: f64) -> Face {
        let left = self.left(now).ceil();
        Face {
            text: clock(left as f32),
            part: (left / self.total) as f32,
            minutes: (self.total / 60.0) as u32,
            rang: self.rang,
        }
    }

    /// Seconds until the face changes.
    pub fn changes_in(&self, now: f64) -> f64 {
        let left = self.left(now);
        left - (left.ceil() - 1.0).max(0.0)
    }
}

/// What a timer looks like at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub text: String,
    /// Of the ring, from 1 down to 0.
    pub part: f32,
    pub minutes: u32,
    pub rang: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_down_and_rings_once() {
        let mut t = Timer::start(5, 100.0);
        assert_eq!(t.face(100.0).text, "5:00");
        assert_eq!(t.face(100.4).text, "5:00");
        assert_eq!(t.face(160.0).text, "4:00");
        assert!((t.changes_in(100.4) - 0.6).abs() < 1e-6);
        assert!((t.changes_in(100.0) - 1.0).abs() < 1e-6);
        assert!(!t.ring(399.9));
        assert!(t.ring(400.0) && !t.ring(401.0) && t.rang());
        assert_eq!((t.face(450.0).text.as_str(), t.face(450.0).part), ("0:00", 0.0));
    }

    #[test]
    fn a_minute_more() {
        let mut t = Timer::start(1, 0.0);
        t.add_minute(30.0);
        assert_eq!((t.left(30.0), t.face(30.0).part), (90.0, 0.75));
        assert!(t.ring(120.0));
        t.add_minute(130.0);
        assert!(!t.rang() && t.left(130.0) == 60.0);
    }
}
