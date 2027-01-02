//! Thrown at the top of the screen, the island splats against it like slime,
//! spreads along the edge and soaks away, the faster the harder it was thrown.
//! Called back, it pulls itself together.
//!
//! Pushed slowly it gives way a little and then goes by itself, so it's never
//! left halfway: it's either whole, or on its way.

use crate::shape::motion::{Pose, Spring};

/// The edge counts as hit this close to it.
const EDGE: f32 = 3.0;
/// Units a second that count as a throw, and how far it has to go at least.
const FAST: f32 = 450.0;
const LEAST: f32 = 9.0;
/// Pushed this part of its height it goes by itself, within these limits.
const TIPS: f32 = 0.3;
const TIPPING: (f32, f32) = (14.0, 54.0);
/// How far it gives way until then, in hundredths.
const GIVES: f32 = 17.0;
/// Units a second of a gentle push, and of a throw as hard as they get.
const GENTLE: f32 = 200.0;
const HARD: f32 = 2000.0;
/// Seconds it takes to flatten and to soak away, after either.
const FLATTENS: (f32, f32) = (0.7, 0.13);
const SOAKS: (f32, f32) = (0.75, 0.2);
/// And to seep back in.
const SEEPS: f32 = 0.34;
/// How flat it gets, how wide after either, and how much further it creeps at
/// the very edge.
const FLAT: f32 = 0.8;
const WIDE: (f32, f32) = (1.7, 2.3);
const FOOT: f32 = 0.3;

fn between((gentle, hard): (f32, f32), force: f32) -> f32 {
    gentle + (hard - gentle) * force
}

/// The handle that hangs below the island while the pointer is there: how large
/// it is, how far below, and how close to it still counts.
pub const HANDLE: (f32, f32) = (54.0, 14.0);
pub const BELOW: f32 = 5.0;
const AROUND: f32 = 12.0;
/// Right at the lower edge the handle comes out, after resting there this long.
const CLOSE: f32 = 9.0;
pub const RESTS: f64 = 0.35;

/// Whether a point is on the handle of a pose. `x` counts from the middle, `y`
/// from the edge of the screen.
pub fn on_handle(p: Pose, x: f32, y: f32) -> bool {
    let top = p.gap + p.height;
    x.abs() <= HANDLE.0 / 2.0 + AROUND && (top..=top + BELOW + HANDLE.1 + AROUND / 2.0).contains(&y)
}

/// Whether the pointer on the island is close enough to it to show the handle.
pub fn near_handle(p: Pose, y: f32) -> bool {
    y >= p.gap + p.height - CLOSE
}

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

    /// How far an island this high can be pushed.
    fn tipping(high: f32) -> f32 {
        (high * TIPS).clamp(TIPPING.0, TIPPING.1)
    }

    /// How much of that it was, more than 1 when it goes by itself.
    pub fn pushes(&self, high: f32) -> f32 {
        self.up() / Self::tipping(high)
    }

    /// It was pushed far enough, or against the edge.
    pub fn tips(&self, high: f32) -> bool {
        self.up() >= LEAST && (self.at <= EDGE || self.pushes(high) >= 1.0)
    }

    /// Whether letting go now is a throw, for an island this high.
    pub fn throws(&self, high: f32) -> bool {
        self.tips(high) || self.up() >= LEAST && self.speed <= -FAST
    }

    /// How hard it's thrown, from 0 to 1.
    pub fn force(&self) -> f32 {
        ((-self.speed - GENTLE) / (HARD - GENTLE)).clamp(0.0, 1.0)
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
    /// How hard it was thrown, from 0 to 1.
    force: f32,
}

impl Slime {
    /// Someone holds it, and pushes that much of what it takes. It gives way less
    /// and less.
    pub fn hold(&mut self, push: f32) {
        self.way = Way::Held;
        self.gone = 0.0;
        let gives = 1.0 - (-1.6 * push.abs()).exp();
        self.flat.to = GIVES * gives * if push < 0.0 { -0.8 } else { 1.0 };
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

    /// Against the edge, that hard. No two look the same with different seeds.
    pub fn splat(&mut self, seed: f32, force: f32) {
        (self.way, self.seed, self.force) = (Way::Off, seed, force.clamp(0.0, 1.0));
        self.flat.to = 100.0;
        // it goes on as fast as the hand was
        self.flat.speed = self.flat.speed.max(900.0 * self.force);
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
                self.flat.step(dt, 0.0, between(FLATTENS, self.force));
                if self.flat.at >= 100.0 {
                    self.flat = Spring::resting(100.0);
                }
                // it has to stick before it can soak away
                if self.flat.at > 80.0 {
                    self.gone = (self.gone + dt / between(SOAKS, self.force)).min(1.0);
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
        let wide = (room / (half * (1.0 + FOOT) * 1.1)).clamp(1.0, between(WIDE, self.force));
        let (gone, seed, force) = (self.gone, self.seed, self.force);
        Some(Splash { flat, gone, seed, force, half, wide, high: p.gap + p.height, gap: p.gap })
    }
}

/// Where each point of a shape goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splash {
    flat: f32,
    gone: f32,
    seed: f32,
    force: f32,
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
        let high = y * low * dome.max(0.0) * (1.0 + between((0.2, 0.55), self.force) * f * lumps);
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

    fn hand(from: f32, to: f32, over: f32) -> Hand {
        let mut h = Hand::new(from);
        for i in 1..=10 {
            h.follow(from + (to - from) * i as f32 / 10.0, over / 10.0);
        }
        h
    }

    #[test]
    fn a_throw_is_fast_far_or_hits_the_edge() {
        let hand = |to: f32, over: f32| hand(190.0, to, over);
        // fast, or slowly past the point where it goes by itself
        assert!(hand(170.0, 0.02).throws(200.0) && !hand(170.0, 0.02).tips(200.0));
        assert!(!hand(150.0, 1.0).throws(200.0) && hand(130.0, 1.0).tips(200.0));
        // a slip isn't one, and neither is down
        assert!(!hand(184.0, 0.005).throws(200.0) && !hand(260.0, 0.05).throws(200.0));
        let mut on_the_pill = Hand::new(20.0);
        on_the_pill.follow(10.0, 0.5);
        assert!(!on_the_pill.throws(40.0));
        on_the_pill.follow(1.0, 0.5);
        assert!(on_the_pill.tips(40.0) && on_the_pill.throws(40.0));
    }

    #[test]
    fn the_handle_hangs_below_the_edge() {
        for p in [PILL, FLOATS, PLAYER] {
            let bottom = p.gap + p.height;
            assert!(on_handle(p, 0.0, bottom + BELOW + 7.0) && on_handle(p, 30.0, bottom + 1.0));
            assert!(!on_handle(p, 0.0, bottom - 1.0) && !on_handle(p, 60.0, bottom + 9.0));
            assert!(!on_handle(p, 0.0, bottom + 40.0) && near_handle(p, bottom - 4.0));
        }
        // whoever looks at something doesn't want it
        assert!(!near_handle(PILL, 18.0) && !near_handle(PLAYER, 40.0));
        assert!(!near_handle(PLAYER, PLAYER.gap + PLAYER.height - 14.0));
    }

    #[test]
    fn harder_is_faster_and_wider() {
        let force = |over: f32| hand(190.0, 90.0, over).force();
        assert_eq!((force(2.0), force(0.03)), (0.0, 1.0));
        assert!((0.2..0.8).contains(&force(0.09)), "{}", force(0.09));
        let went = [0.0, 0.5, 1.0].map(|force| {
            let mut s = Slime::default();
            s.splat(1.3, force);
            let mut widest = 0.0_f32;
            let t = run(&mut s, |s| {
                let w = s.splash(PILL, 900.0).unwrap();
                widest = widest.max(w.at(w.half, 0.0).0);
            });
            (t, widest)
        });
        assert!((0.9..1.3).contains(&went[0].0) && (0.2..0.4).contains(&went[2].0), "{went:?}");
        assert!(went.windows(2).all(|w| w[0].0 > 1.2 * w[1].0 && w[0].1 < w[1].1), "{went:?}");
    }

    #[test]
    fn it_spreads_and_leaves_nothing() {
        for (p, force) in [PILL, FLOATS, PLAYER].into_iter().flat_map(|p| [(p, 0.0), (p, 1.0)]) {
            let mut s = Slime::default();
            assert_eq!(s.splash(p, 490.0), None);
            s.splat(1.3, force);
            let (mut widest, mut low) = (0.0_f32, p.gap + p.height);
            run(&mut s, |s| {
                let w = s.splash(p, 490.0).unwrap();
                widest = widest.max(w.at(w.half, 0.0).0);
                let y = w.at(0.0, p.gap + p.height).1;
                assert!(y >= 0.0 && y <= low + p.height * 0.1, "{y} after {low}");
                low = low.min(y);
            });
            assert!(widest > p.width / 2.0 * 1.6 && widest <= 491.0, "{widest}");
            let w = s.splash(p, 490.0).unwrap();
            assert!(s.is_off() && (-20..=20).all(|x| w.at(x as f32 * 10.0, 200.0).1 == 0.0));
        }
    }

    #[test]
    fn it_pulls_itself_together_with_a_wobble() {
        let mut s = Slime::default();
        s.splat(0.7, 0.5);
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

    /// Nobody should be able to leave it halfway between whole and gone.
    #[test]
    fn it_only_gives_way_a_little_and_springs_back() {
        for p in [PILL, PLAYER] {
            let mut s = Slime::default();
            let mut before = p.height;
            for push in [0.3, 0.6, 1.0] {
                s.hold(push);
                run(&mut s, |_| {});
                let w = s.splash(p, 490.0).unwrap();
                let high = w.size().1 * p.height;
                assert!(high < before && high > p.height * 0.85 && w.seen() == 1.0, "{high}");
                before = high;
            }
            s.hold(-3.0);
            run(&mut s, |_| {});
            let high = s.splash(p, 490.0).unwrap().size().1;
            assert!((1.05..1.2).contains(&high), "{high}");
            s.let_go();
            assert!(run(&mut s, |_| {}) < 1.0);
            assert_eq!(s.splash(p, 490.0), None);
        }
    }
}
