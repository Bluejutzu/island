//! The motion bmux and press use: one curve for things that move, one for
//! things that arrive, one for things that leave, and a springy one for icons.

pub type Curve = [f32; 4];

pub const EMPH: Curve = [0.2, 0.0, 0.0, 1.0];
pub const DECEL: Curve = [0.05, 0.7, 0.1, 1.0];
pub const ACCEL: Curve = [0.3, 0.0, 0.8, 0.15];
pub const SPRING: Curve = [0.34, 1.36, 0.5, 1.0];

/// Between one thing arriving and the next, in seconds.
pub const STAGGER: f32 = 0.06;
/// The same for the letters of a heading.
pub const LETTERS: f32 = 0.018;

/// A CSS `cubic-bezier`: how far along at `t`, both from 0 to 1.
pub fn ease([x1, y1, x2, y2]: Curve, t: f32) -> f32 {
    if t <= 0.0 || t >= 1.0 {
        return t.clamp(0.0, 1.0);
    }
    let at = |a: f32, b: f32, s: f32| {
        let u = 1.0 - s;
        3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
    };
    let (mut low, mut high) = (0.0f32, 1.0f32);
    for _ in 0..20 {
        let s = (low + high) / 2.0;
        if at(x1, x2, s) < t { low = s } else { high = s }
    }
    at(y1, y2, (low + high) / 2.0)
}

/// Something that glides from place to place, such as the mark behind the
/// chosen tab.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glide {
    from: f32,
    to: f32,
    time: f32,
}

impl Glide {
    const TAKES: f32 = 0.45;

    pub fn resting(at: f32) -> Self {
        Self { from: at, to: at, time: Self::TAKES }
    }

    /// Where it's going.
    pub fn to(&self) -> f32 {
        self.to
    }

    pub fn aim(&mut self, to: f32) {
        if to != self.to {
            *self = Self { from: self.now(), to, time: 0.0 };
        }
    }

    pub fn jump(&mut self) {
        self.time = Self::TAKES;
    }

    pub fn step(&mut self, dt: f32) {
        self.time = (self.time + dt.clamp(0.0, 0.05)).min(Self::TAKES);
    }

    pub fn moving(&self) -> bool {
        self.time < Self::TAKES && self.from != self.to
    }

    pub fn now(&self) -> f32 {
        self.from + (self.to - self.from) * ease(EMPH, self.time / Self::TAKES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_match_the_browser() {
        // worked out with a CSS bezier library
        for (curve, t, want) in [
            ([0.25, 0.1, 0.25, 1.0], 0.5, 0.8024),
            ([0.42, 0.0, 0.58, 1.0], 0.25, 0.1292),
            ([0.0, 0.0, 1.0, 1.0], 0.3, 0.3),
        ] {
            assert!((ease(curve, t) - want).abs() < 1e-3, "{curve:?} {}", ease(curve, t));
        }
        for c in [EMPH, DECEL, ACCEL, SPRING] {
            assert_eq!((ease(c, 0.0), ease(c, 1.0), ease(c, 7.0)), (0.0, 1.0, 1.0));
        }
        assert!(ease(DECEL, 0.2) > 0.6 && ease(ACCEL, 0.5) < 0.2);
        assert!((1..100).any(|i| ease(SPRING, i as f32 / 100.0) > 1.03));
    }

    #[test]
    fn a_glide_can_change_its_mind() {
        let mut g = Glide::resting(0.0);
        assert!(!g.moving());
        g.aim(10.0);
        (0..4).for_each(|_| g.step(0.03));
        let half = g.now();
        assert!(half > 1.0 && half < 10.0 && g.moving());
        g.aim(0.0);
        assert_eq!(g.now(), half);
        (0..20).for_each(|_| g.step(0.03));
        assert!(!g.moving() && g.now() == 0.0);
    }
}
