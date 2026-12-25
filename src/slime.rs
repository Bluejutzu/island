//! Thrown at the top of the screen, the island splats against it like slime,
//! spreads along the edge and soaks away. Called back, it pulls itself together.

use crate::motion::{Pose, Spring};

/// The edge counts as hit this close to it.
const EDGE: f32 = 3.0;
/// Units a second that count as a throw, and how far it has to go at least.
const FAST: f32 = 450.0;
const LEAST: f32 = 9.0;
/// Seconds it takes to soak away, and to seep back in.
const SOAKS: f32 = 0.46;
const SEEPS: f32 = 0.34;
/// How flat it gets, how wide, and how much further it creeps at the very edge.
const FLAT: f32 = 0.8;
const WIDE: f32 = 2.1;
const FOOT: f32 = 0.3;

/// Whoever holds the island by its lower edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hand {
    /// Below the top edge: where it took hold, and where it is.
    from: f32,
    at: f32,
    speed: f32,
}

impl Hand {
    pub fn new(at: f32) -> Self {
        Self { from: at, at, speed: 0.0 }
    }

    pub fn follow(&mut self, at: f32, dt: f32) {
        if dt > 0.0 {
            // the last few hundredths of a second count
            let part = 1.0 - (-dt / 0.03).exp();
            self.speed += ((at - self.at) / dt - self.speed) * part;
        }
        self.at = at;
    }

    /// How far up it went.
    pub fn up(&self) -> f32 {
        self.from - self.at
    }

    /// There's nowhere further to go.
    pub fn hits(&self) -> bool {
        self.up() >= LEAST && self.at <= EDGE
    }

    /// Whether letting go now is a throw, for an island this high.
    pub fn throws(&self, high: f32) -> bool {
        self.hits() || self.up() >= LEAST && (self.speed <= -FAST || self.up() >= high * 0.5)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Way {
    #[default]
    Whole,
    Held,
    /// Off along the edge, or gone already.
    Off,
    Back,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slime {
    way: Way,
    /// In hundredths. Below 0 it's stretched.
    flat: Spring,
    /// How much of it soaked away, from 0 to 1.
    gone: f32,
    seed: f32,
}

impl Slime {
    /// Someone holds it and went up that far, as a part of its height.
    pub fn hold(&mut self, up: f32) {
        self.way = Way::Held;
        self.gone = 0.0;
        self.flat.to = if up >= 0.0 {
            (up / FLAT).min(0.95) * 100.0
        } else {
            // it gives way less and less
            -18.0 * (1.0 - (up * 1.2).exp())
        };
    }

    pub fn let_go(&mut self) {
        if self.way == Way::Held {
            self.way = Way::Whole;
            self.flat.to = 0.0;
        }
    }

    /// The island hides by itself, and that has a way of its own.
    pub fn quiet(&mut self) {
        if self.way == Way::Held {
            *self = Self::default();
        }
    }

    /// Against the edge. No two look the same with different seeds.
    pub fn splat(&mut self, seed: f32) {
        (self.way, self.seed) = (Way::Off, seed);
        self.flat.to = 100.0;
    }

    /// Pulls itself together, wherever it is.
    pub fn back(&mut self) {
        self.way = Way::Back;
    }

    /// On its way off, or gone.
    pub fn is_off(&self) -> bool {
        self.way == Way::Off
    }

    pub fn moving(&self) -> bool {
        match self.way {
            Way::Off => self.gone < 1.0,
            Way::Back => true,
            Way::Whole | Way::Held => self.flat.moving(),
        }
    }

    pub fn step(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.05);
        match self.way {
            Way::Whole => self.flat.step(dt, 0.55, 0.36),
            Way::Held => self.flat.step(dt, 0.0, 0.09),
            Way::Off => {
                self.flat.step(dt, 0.0, 0.2);
                // it has to stick before it can soak away
                if self.flat.at > 80.0 {
                    self.gone = (self.gone + dt / SOAKS).min(1.0);
                }
            }
            Way::Back => {
                self.gone = (self.gone - dt / SEEPS).max(0.0);
                if self.gone < 0.45 {
                    self.flat.to = 0.0;
                    self.flat.step(dt, 0.42, 0.44);
                    if self.gone == 0.0 && !self.flat.moving() {
                        self.way = Way::Whole;
                    }
                }
            }
        }
    }

    /// For people who have animations turned off.
    pub fn jump(&mut self) {
        match self.way {
            Way::Off => self.gone = 1.0,
            Way::Held | Way::Whole | Way::Back => *self = Self::default(),
        }
    }

    /// What it does to a shape, or `None` while that's nothing.
    pub fn splash(&self, p: Pose, room: f32) -> Option<Splash> {
        let flat = self.flat.at / 100.0;
        if flat == 0.0 && self.gone == 0.0 {
            return None;
        }
        let half = p.width / 2.0 + p.shoulder.max(0.0);
        // as wide as there's room for
        let wide = (room / (half * (1.0 + FOOT) * 1.1)).clamp(1.0, WIDE);
        let (gone, seed) = (self.gone, self.seed);
        Some(Splash { flat, gone, seed, half, wide, high: p.gap + p.height, gap: p.gap })
    }
}

/// Where each point of a shape goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splash {
    flat: f32,
    gone: f32,
    seed: f32,
    half: f32,
    wide: f32,
    high: f32,
    gap: f32,
}

impl Splash {
    /// How much wider and lower it is as a whole, for what's written on it.
    pub fn size(&self) -> (f32, f32) {
        let f = self.flat;
        let wide = if f < 0.0 { 1.0 + 0.5 * f } else { 1.0 + (self.wide - 1.0) * f };
        // slime that's thinner is wider
        (wide * (1.0 + 0.1 * self.gone), (1.0 - FLAT * f).max(0.12))
    }

    /// What's written on it can't be read for long.
    pub fn seen(&self) -> f32 {
        let part = ((self.flat - 0.25) / 0.45).clamp(0.0, 1.0);
        if self.gone > 0.0 { 0.0 } else { 1.0 - part }
    }

    /// How far up it moves before it touches the edge.
    pub fn rise(&self) -> f32 {
        self.gap * (self.flat * 5.0).clamp(0.0, 1.0)
    }

    /// `x` counts from the middle, `y` from the edge of the screen.
    pub fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let f = self.flat.clamp(0.0, 1.0);
        let (wide, low) = self.size();
        let y = (y - self.rise()).max(0.0);
        // it creeps along the edge ahead of the rest
        let up = 1.0 - (y / self.high).clamp(0.0, 1.0);
        let out = x * wide * (1.0 + FOOT * f * up.powi(3));
        let side = (x / self.half).clamp(-1.5, 1.5);
        let wave = |by: f32, from: f32| (out / by + self.seed * from).sin();
        let lumps = 0.6 * wave(43.0, 1.0) + 0.4 * wave(24.0, 2.3);
        let dome = 1.0 - f * 0.5 * side * side;
        let high = y * low * dome.max(0.0) * (1.0 + 0.4 * f * lumps);
        // drops hang on a little longer, the sides go first
        let drop = ((wave(35.0, 1.7) + 1.0) / 2.0).powi(3);
        let gone = (self.gone * (1.0 + 0.4 * side * side)).min(1.0);
        (out, high * (1.0 - gone.powf(1.1 + 1.9 * drop)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PILL: Pose = Pose { width: 270.0, height: 40.0, radius: 20.0, shoulder: 14.0, gap: 0.0 };
    const FLOATS: Pose = Pose { shoulder: -20.0, gap: 8.0, ..PILL };
    const PLAYER: Pose =
        Pose { width: 440.0, height: 200.0, radius: 34.0, shoulder: 22.0, gap: 0.0 };

    fn run(s: &mut Slime, mut see: impl FnMut(&Slime)) -> f32 {
        let mut t = 0.0;
        while s.moving() {
            s.step(1.0 / 120.0);
            see(s);
            t += 1.0 / 120.0;
            assert!(t < 3.0, "never settled");
        }
        t
    }

    #[test]
    fn a_throw_is_fast_far_or_hits_the_edge() {
        let hand = |to: f32, over: f32| {
            let mut h = Hand::new(190.0);
            for i in 1..=10 {
                h.follow(190.0 + (to - 190.0) * i as f32 / 10.0, over / 10.0);
            }
            h
        };
        assert!(hand(150.0, 0.05).throws(200.0));
        assert!(!hand(150.0, 1.0).throws(200.0) && hand(80.0, 1.0).throws(200.0));
        // a slip isn't one, and neither is down
        assert!(!hand(184.0, 0.005).throws(200.0) && !hand(260.0, 0.05).throws(200.0));
        let mut on_the_pill = Hand::new(20.0);
        on_the_pill.follow(1.0, 0.5);
        assert!(on_the_pill.hits() && on_the_pill.throws(40.0));
    }

    #[test]
    fn it_spreads_and_leaves_nothing() {
        for p in [PILL, FLOATS, PLAYER] {
            let mut s = Slime::default();
            assert_eq!(s.splash(p, 490.0), None);
            s.splat(1.3);
            let (mut widest, mut low) = (0.0_f32, p.gap + p.height);
            let t = run(&mut s, |s| {
                let w = s.splash(p, 490.0).unwrap();
                widest = widest.max(w.at(w.half, 0.0).0);
                let y = w.at(0.0, p.gap + p.height).1;
                assert!(y >= 0.0 && y <= low + p.height * 0.1, "{y} after {low}");
                low = low.min(y);
            });
            assert!((0.4..0.9).contains(&t), "{t}");
            assert!(widest > p.width / 2.0 * 1.6 && widest <= 491.0, "{widest}");
            let w = s.splash(p, 490.0).unwrap();
            assert!(s.is_off() && (-20..=20).all(|x| w.at(x as f32 * 10.0, 200.0).1 == 0.0));
        }
    }

    #[test]
    fn it_pulls_itself_together_with_a_wobble() {
        let mut s = Slime::default();
        s.splat(0.7);
        run(&mut s, |_| {});
        s.back();
        assert!(!s.is_off() && s.moving());
        let mut tallest = 0.0_f32;
        let t = run(&mut s, |s| {
            let high = s.splash(PILL, 490.0).map_or(40.0, |w| w.at(0.0, 40.0).1);
            tallest = tallest.max(high);
        });
        assert!((0.5..1.4).contains(&t), "{t}");
        assert!((41.0..52.0).contains(&tallest), "{tallest}");
        assert_eq!(s.splash(PILL, 490.0), None);
    }

    #[test]
    fn it_follows_the_hand_and_springs_back() {
        let mut s = Slime::default();
        s.hold(0.3);
        run(&mut s, |_| {});
        let w = s.splash(PLAYER, 490.0).unwrap();
        // its lower edge stays under the pointer
        assert!((w.size().1 * 200.0 - 140.0).abs() < 1.0, "{:?}", w.size());
        s.hold(-0.5);
        run(&mut s, |_| {});
        assert!(s.splash(PLAYER, 490.0).unwrap().size().1 > 1.0);
        s.let_go();
        run(&mut s, |_| {});
        assert_eq!(s.splash(PLAYER, 490.0), None);
    }
}
