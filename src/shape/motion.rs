//! Springs. A new target keeps the speed the shape already had, so interrupting
//! a movement halfway never jerks.

use std::f32::consts::TAU;

use crate::setup::settings::Edge;
use crate::shape::ease::{ACCEL, DECEL, ease};

/// Steps are this short whatever the frame rate, so 60 Hz and 240 Hz feel alike.
const STEP: f32 = 1.0 / 480.0;
/// A frame that took longer than this (sleep, a busy PC) counts as this long.
const LONGEST_FRAME: f32 = 0.05;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spring {
    pub at: f32,
    pub speed: f32,
    pub to: f32,
}

impl Spring {
    pub fn resting(at: f32) -> Self {
        Self { at, speed: 0.0, to: at }
    }

    pub fn moving(&self) -> bool {
        self.at != self.to || self.speed != 0.0
    }

    /// `bounce` 0 never overshoots, `length` is the natural period in seconds.
    pub fn step(&mut self, dt: f32, bounce: f32, length: f32) {
        let omega = TAU / length;
        let damping = 2.0 * (1.0 - bounce) * omega;
        let mut left = dt;
        while left > 0.0 {
            let h = left.min(STEP);
            self.speed += (omega * omega * (self.to - self.at) - damping * self.speed) * h;
            self.at += self.speed * h;
            left -= h;
        }
        if (self.to - self.at).abs() < 0.05 && self.speed.abs() < 0.5 {
            *self = Self::resting(self.to);
        }
    }
}

/// How the island feels. The defaults are the ones from the prototype.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Feel {
    pub bounce: f32,
    pub length: f32,
}

impl Default for Feel {
    fn default() -> Self {
        Self { bounce: 0.30, length: 0.42 }
    }
}

/// Where the shape should end up, in units of 1/96 inch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub width: f32,
    pub height: f32,
    /// Bottom corners.
    pub radius: f32,
    /// Top corners: above 0 they curve outward into the screen edge, below 0
    /// they are ordinary round corners.
    pub shoulder: f32,
    /// Gap to the edge of the screen.
    pub gap: f32,
}

/// Where the cover sits, measured from the top left corner of the shape.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Art {
    pub x: f32,
    pub y: f32,
    pub side: f32,
}

/// A smaller island that splits off to the right or left of the first.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    /// How far the middle of this one is from that of the first, on its side.
    /// While that's 0 it hides behind the first.
    pub x: f32,
    pub width: f32,
    pub height: f32,
}

impl Side {
    /// How much of what's on it can be read, as it gets clear of `main`.
    pub fn clear(&self, main: Pose, edge: Edge) -> f32 {
        let (main, own) = (edge.hung(main).width, edge.hung(self.pose(main)).width);
        ((self.x - main / 2.0) / (own * 0.5)).clamp(0.0, 1.0)
    }

    pub fn out(self) -> bool {
        self.x > 1.0
    }

    /// Its shape once it's joined to `main`, with the same corners.
    pub fn joined(self, main: Pose) -> Pose {
        let p = self.pose(main);
        Pose { radius: main.radius.min(p.height * 0.5), ..p }
    }

    /// Its shape, hanging the same way as `main` does.
    pub fn pose(self, main: Pose) -> Pose {
        let Self { width, height, .. } = self;
        let radius = (height * 0.45).min(20.0);
        let shoulder = if main.shoulder < 0.0 { -radius } else { (height * 0.35).min(14.0) };
        Pose { width, height, radius, shoulder, gap: main.gap }
    }
}

#[derive(Clone, Debug)]
pub struct Body {
    springs: [Spring; 14],
    growing: bool,
}

impl Body {
    pub fn new(p: Pose, a: Art, b: [Side; 2]) -> Self {
        Self { springs: Self::list(p, a, b).map(Spring::resting), growing: false }
    }

    fn list(p: Pose, a: Art, b: [Side; 2]) -> [f32; 14] {
        let [r, l] = b;
        let (r, l) = ([r.x, r.width, r.height], [l.x, l.width, l.height]);
        let main = [p.width, p.height, p.radius, p.shoulder, p.gap, a.x, a.y, a.side];
        let mut all = [0.0; 14];
        all.iter_mut().zip(main.into_iter().chain(r).chain(l)).for_each(|(to, v)| *to = v);
        all
    }

    pub fn target(&self) -> Pose {
        Self::pose(self.springs.map(|s| s.to))
    }

    pub fn now(&self) -> Pose {
        Self::pose(self.springs.map(|s| s.at))
    }

    pub fn art(&self) -> Art {
        let v = self.springs.map(|s| s.at);
        Art { x: v[5], y: v[6], side: v[7] }
    }

    /// The one on the right, then the one on the left.
    pub fn sides(&self) -> [Side; 2] {
        Self::both(self.springs.map(|s| s.at))
    }

    pub fn sides_target(&self) -> [Side; 2] {
        Self::both(self.springs.map(|s| s.to))
    }

    fn both(v: [f32; 14]) -> [Side; 2] {
        [8, 11].map(|i| Side { x: v[i], width: v[i + 1], height: v[i + 2] })
    }

    fn pose(v: [f32; 14]) -> Pose {
        Pose { width: v[0], height: v[1], radius: v[2], shoulder: v[3], gap: v[4] }
    }

    /// How far to move everything, so that the middle of all islands together is
    /// where that of the first one was.
    pub fn shift(&self, edge: Edge) -> f32 {
        centred(self.now(), self.sides(), edge)
    }

    pub fn shift_target(&self, edge: Edge) -> f32 {
        centred(self.target(), self.sides_target(), edge)
    }

    pub fn aim(&mut self, p: Pose, a: Art, b: [Side; 2]) {
        let was = self.target();
        if p != was {
            self.growing = p.width * p.height >= was.width * was.height;
        }
        for (s, to) in self.springs.iter_mut().zip(Self::list(p, a, b)) {
            s.to = to;
        }
    }

    /// Go straight to the target, for people who have animations turned off.
    pub fn jump(&mut self) {
        for s in &mut self.springs {
            *s = Spring::resting(s.to);
        }
    }

    pub fn moving(&self) -> bool {
        self.springs.iter().any(Spring::moving)
    }

    pub fn step(&mut self, dt: f32, feel: Feel) {
        // opening is a little springy, closing is quick and plain
        let (bounce, length) =
            if self.growing { (feel.bounce, feel.length) } else { (0.0, feel.length * 0.7) };
        let dt = dt.clamp(0.0, LONGEST_FRAME);
        for (i, s) in self.springs.iter_mut().enumerate() {
            // the height leads the width slightly
            s.step(dt, bounce, if i == 1 { length * 0.92 } else { length });
        }
    }
}

fn centred(main: Pose, sides: [Side; 2], edge: Edge) -> f32 {
    let long = |p| edge.hung(p).width / 2.0;
    let [right, left] = sides.map(|s| (s.x + long(s.pose(main))).max(long(main)));
    (left - right) / 2.0
}

/// Content that arrives softly just after the shape starts to grow, and gets out
/// of the way quickly.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fade {
    shown: bool,
    from: f32,
    time: f32,
}

impl Fade {
    const WAIT: f32 = 0.06;
    const IN: f32 = 0.5;
    const OUT: f32 = 0.18;

    pub fn show(&mut self, shown: bool) {
        if shown != self.shown {
            *self = Self { shown, from: self.now(), time: 0.0 };
        }
    }

    /// Starts over from nothing, for new content in the same place.
    pub fn again(&mut self) {
        (self.from, self.time) = (0.0, 0.0);
    }

    pub fn jump(&mut self) {
        self.time = 1.0;
    }

    pub fn step(&mut self, dt: f32) {
        self.time = (self.time + dt.clamp(0.0, LONGEST_FRAME)).min(1.0);
    }

    pub fn moving(&self) -> bool {
        self.now() != if self.shown { 1.0 } else { 0.0 }
    }

    /// From 0, gone, to 1, all there.
    pub fn now(&self) -> f32 {
        if self.shown {
            let part = ease(DECEL, (self.time - Self::WAIT) / Self::IN);
            self.from + (1.0 - self.from) * part
        } else {
            self.from * (1.0 - ease(ACCEL, self.time / Self::OUT))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: Pose = Pose { width: 104.0, height: 12.0, radius: 7.0, shoulder: 5.0, gap: 0.0 };
    const BIG: Pose = Pose { width: 360.0, height: 120.0, radius: 34.0, shoulder: 22.0, gap: 0.0 };
    const ART: Art = Art { x: 8.0, y: 6.0, side: 28.0 };
    const IN: [Side; 2] = [Side { x: 0.0, width: 60.0, height: 10.0 }; 2];

    /// Runs until still; returns the lowest and highest width and the seconds taken.
    fn run(body: &mut Body, hz: f32) -> (f32, f32, f32) {
        let (mut low, mut high, mut t) = (f32::MAX, f32::MIN, 0.0);
        while body.moving() {
            body.step(1.0 / hz, Feel::default());
            low = low.min(body.now().width);
            high = high.max(body.now().width);
            t += 1.0 / hz;
            assert!(t < 5.0, "never settled");
        }
        (low, high, t)
    }

    #[test]
    fn opening_overshoots_a_little() {
        let mut b = Body::new(SMALL, ART, IN);
        b.aim(BIG, ART, IN);
        let (_, high, t) = run(&mut b, 60.0);
        let over = (high - BIG.width) / (BIG.width - SMALL.width);
        assert!((0.03..0.06).contains(&over), "overshoot {over}");
        assert!(t < 1.2, "took {t}");
        assert_eq!(b.now(), BIG);
    }

    #[test]
    fn closing_never_goes_past() {
        let mut b = Body::new(BIG, ART, IN);
        b.aim(SMALL, ART, IN);
        let (low, _, _) = run(&mut b, 60.0);
        assert!(low >= SMALL.width - 0.1, "went to {low}");
    }

    #[test]
    fn all_of_them_can_share_a_middle() {
        let beside = Side { x: 100.0, width: 60.0, height: 10.0 };
        // from 52 on the left to 130 on the right
        let b = Body::new(SMALL, ART, [beside, IN[1]]);
        assert_eq!((b.shift(Edge::Top), b.shift_target(Edge::Top)), (-39.0, -39.0));
        assert_eq!(Body::new(SMALL, ART, [IN[0], beside]).shift(Edge::Top), 39.0);
        assert_eq!(Body::new(SMALL, ART, [beside, beside]).shift(Edge::Top), 0.0);
        assert_eq!(Body::new(BIG, ART, IN).shift(Edge::Top), 0.0);
    }

    #[test]
    fn feels_the_same_at_any_refresh_rate() {
        let width_after = |hz: f32| {
            let mut b = Body::new(SMALL, ART, IN);
            b.aim(BIG, ART, IN);
            for _ in 0..(hz * 0.1) as i32 {
                b.step(1.0 / hz, Feel::default());
            }
            b.now().width
        };
        for hz in [120.0, 240.0] {
            assert!((width_after(60.0) - width_after(hz)).abs() < 1.0, "{hz} Hz differs");
        }
    }

    #[test]
    fn interrupting_keeps_the_speed() {
        let mut b = Body::new(SMALL, ART, IN);
        b.aim(BIG, ART, IN);
        for _ in 0..5 {
            b.step(1.0 / 60.0, Feel::default());
        }
        let before = b.springs[0];
        b.aim(SMALL, ART, IN);
        assert_eq!((b.springs[0].at, b.springs[0].speed), (before.at, before.speed));
        assert!(before.speed > 0.0);
    }

    #[test]
    fn survives_a_long_pause() {
        let mut b = Body::new(SMALL, ART, IN);
        b.aim(BIG, ART, IN);
        b.step(3600.0, Feel::default());
        assert!(b.now().width < BIG.width * 1.2);
        run(&mut b, 60.0);
    }

    #[test]
    fn fades_never_jump() {
        let mut f = Fade::default();
        f.show(true);
        f.step(0.05);
        assert_eq!(f.now(), 0.0);
        f.step(0.03);
        let halfway = f.now();
        assert!((0.1..0.9).contains(&halfway), "{halfway}");
        f.show(false);
        assert_eq!(f.now(), halfway);
        f.step(0.05);
        f.step(0.05);
        let lower = f.now();
        f.show(true);
        assert!(lower > 0.0 && f.now() == lower && f.moving());
        for _ in 0..12 {
            f.step(0.05);
        }
        assert!(f.now() == 1.0 && !f.moving());
        f.again();
        assert!(f.now() == 0.0 && f.moving());
        f.jump();
        assert!(!f.moving());
    }
}
