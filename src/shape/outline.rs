//! The outline, as lines and quarter circles. One path covers both looks: grown
//! out of the screen edge, and floating below it.

use std::f32::consts::PI;

use crate::shape::motion::Pose;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    Line {
        x: f32,
        y: f32,
    },
    /// A quarter circle ending at `x`, `y`.
    Arc {
        x: f32,
        y: f32,
        radius: f32,
        clockwise: bool,
    },
}

/// How far along its tangents a curve must reach to look like a quarter circle.
const ROUND: f32 = 0.552_284_8;

impl Segment {
    pub fn end(self) -> (f32, f32) {
        match self {
            Self::Line { x, y } | Self::Arc { x, y, .. } => (x, y),
        }
    }

    /// The two control points that turn an arc starting at `from` into a curve.
    pub fn controls(self, from: (f32, f32)) -> [(f32, f32); 2] {
        let (x, y) = self.end();
        let Self::Arc { clockwise, .. } = self else { return [from, (x, y)] };
        let (dx, dy) = (x - from.0, y - from.1);
        // a quarter circle leaves either sideways or up and down
        let sideways = (dx * dy > 0.0) == clockwise;
        if sideways {
            [(from.0 + dx * ROUND, from.1), (x, y - dy * ROUND)]
        } else {
            [(from.0, from.1 + dy * ROUND), (x - dx * ROUND, y)]
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub start: (f32, f32),
    pub segments: [Segment; 8],
}

/// `center` is the middle of the shape, `top` the screen edge it hangs from.
pub fn outline(p: Pose, center: f32, top: f32) -> Outline {
    use Segment::{Arc, Line};
    let (w, h) = (p.width.max(4.0), p.height.max(2.0));
    let (left, right) = (center - w / 2.0, center + w / 2.0);
    let (top, bottom) = (top + p.gap, top + p.gap + h);
    let mut r = p.radius.clamp(0.0, (w / 2.0).min(h));
    if p.shoulder >= 0.0 {
        let s = p.shoulder.min(h - r);
        let arc = |x, y, radius, clockwise| Arc { x, y, radius, clockwise };
        Outline {
            start: (left - s, top),
            segments: [
                arc(left, top + s, s, true),
                Line { x: left, y: bottom - r },
                arc(left + r, bottom, r, false),
                Line { x: right - r, y: bottom },
                arc(right, bottom - r, r, false),
                Line { x: right, y: top + s },
                arc(right + s, top, s, true),
                Line { x: left - s, y: top },
            ],
        }
    } else {
        let s = (-p.shoulder).min(w / 2.0).min(h / 2.0);
        r = r.min(h - s);
        let arc = |x, y, radius| Arc { x, y, radius, clockwise: false };
        Outline {
            start: (left + s, top),
            segments: [
                arc(left, top + s, s),
                Line { x: left, y: bottom - r },
                arc(left + r, bottom, r),
                Line { x: right - r, y: bottom },
                arc(right, bottom - r, r),
                Line { x: right, y: top + s },
                arc(right - s, top, s),
                Line { x: left + s, y: top },
            ],
        }
    }
}

/// Close enough together that nobody sees the corners between them.
const POINTS: f32 = 3.0;

impl Outline {
    /// The same as many points, for shapes that get bent.
    pub fn points(&self) -> Vec<(f32, f32)> {
        let (mut all, mut at) = (vec![self.start], self.start);
        for s in self.segments {
            let (end, [a, b]) = (s.end(), s.controls(at));
            let far = (end.0 - at.0).hypot(end.1 - at.1) * 1.2;
            let count = ((far / POINTS).ceil() as usize).clamp(1, 400);
            for i in 1..=count {
                let t = i as f32 / count as f32;
                let u = 1.0 - t;
                let mix = |p: f32, a: f32, b: f32, q: f32| {
                    u * u * u * p + 3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t * q
                };
                all.push(match s {
                    Segment::Line { .. } => (at.0 + (end.0 - at.0) * t, at.1 + (end.1 - at.1) * t),
                    Segment::Arc { .. } => (mix(at.0, a.0, b.0, end.0), mix(at.1, a.1, b.1, end.1)),
                });
            }
            at = end;
        }
        all
    }
}

/// The same shape `by` larger all round and `drop` lower, for its shadow. At the
/// screen edge it stays attached, so no light shows above it.
pub fn grown(p: Pose, by: f32, drop: f32) -> Pose {
    let (width, radius) = (p.width + 2.0 * by, p.radius + by);
    if p.shoulder >= 0.0 {
        let shoulder = (p.shoulder - by).max(0.0);
        Pose { width, height: p.height + by + drop, radius, shoulder, gap: p.gap }
    } else {
        let (height, gap) = (p.height + 2.0 * by, p.gap + drop - by);
        Pose { width, height, radius, shoulder: p.shoulder - by, gap }
    }
}

/// A corner of one of two shapes: the middle of its circle, and how large that is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Corner {
    x: f32,
    y: f32,
    radius: f32,
}

/// Where a round curve goes from one shape to another: it touches both, so there
/// is no edge where they meet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bow {
    pub from: (f32, f32),
    pub to: (f32, f32),
    pub radius: f32,
}

/// What joins the second island to the first, as if both were one drop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Neck {
    pub below: Bow,
    /// For those that float. Others hang from the edge, up there it's straight.
    pub above: Option<Bow>,
    pub top: f32,
}

/// Straight lines instead of a curve, too short to see.
const BENDS: usize = 20;

impl Bow {
    /// `up` for the one below, whose dent goes up.
    fn points(&self, up: bool) -> Vec<(f32, f32)> {
        let (dx, dy) = (self.to.0 - self.from.0, self.to.1 - self.from.1);
        let far = dx.hypot(dy).max(0.01);
        let off = (self.radius * self.radius - far * far / 4.0).max(0.0).sqrt();
        let off = if up { off } else { -off };
        let x = (self.from.0 + self.to.0) / 2.0 - dy / far * off;
        let y = (self.from.1 + self.to.1) / 2.0 + dx / far * off;
        let angle = |p: (f32, f32)| (p.1 - y).atan2(p.0 - x);
        let (a, b) = (angle(self.from), angle(self.to));
        let turn = (b - a + PI).rem_euclid(2.0 * PI) - PI;
        (0..=BENDS)
            .map(|i| {
                let (sin, cos) = (a + turn * i as f32 / BENDS as f32).sin_cos();
                (x + self.radius * cos, y + self.radius * sin)
            })
            .collect()
    }
}

impl Neck {
    pub fn points(&self) -> Vec<(f32, f32)> {
        let mut all = self.below.points(true);
        match self.above {
            Some(a) => all.extend(a.points(false).into_iter().rev()),
            None => all.extend([(self.below.to.0, self.top), (self.below.from.0, self.top)]),
        }
        all
    }
}

/// How deep the dent between them is.
const DENT: f32 = 9.0;

/// `None` while they're so close that nothing has to be filled.
fn bow(a: Corner, b: Corner, by: f32) -> Option<Bow> {
    let apart = (b.x - a.x) / 2.0;
    if apart <= 0.0 {
        return None;
    }
    // as large as it takes for the dent to have this depth
    let r = (a.radius + b.radius) / 2.0;
    let q = (apart * apart - 2.0 * r * DENT + DENT * DENT) / (2.0 * DENT);
    let (to_a, to_b) = (a.radius + q, b.radius + q);
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let far = dx.hypot(dy);
    let along = (to_a * to_a - to_b * to_b + far * far) / (2.0 * far);
    let out = to_a * to_a - along * along;
    let radius = q - by;
    if radius <= 0.5 || out <= 0.0 {
        return None;
    }
    // the middle of the curve is as far from both corners as it takes to touch them
    let out = out.sqrt();
    let (x, y) = (a.x + (dx * along - dy * out) / far, a.y + (dy * along + dx * out) / far);
    let touch = |c: Corner, to: f32| {
        let part = (c.radius + by) / to;
        (c.x + (x - c.x) * part, c.y + (y - c.y) * part)
    };
    Some(Bow { from: touch(a, to_a), to: touch(b, to_b), radius })
}

/// The same where the first one goes much further down, so it touches the side of that
/// one, which is at `a`.
fn bow_at_side(a: f32, b: Corner, by: f32) -> Option<Bow> {
    let apart = b.x - b.radius - a;
    let round = apart * 0.8;
    let radius = round - by;
    if radius <= 0.5 {
        return None;
    }
    let (to_b, across) = (b.radius + round, b.radius + apart - round);
    let (x, y) = (a + round, b.y + (to_b * to_b - across * across).max(0.0).sqrt());
    let part = (b.radius + by) / to_b;
    Some(Bow { from: (a + by, y), to: (b.x + (x - b.x) * part, b.y + (y - b.y) * part), radius })
}

/// How much further down one has to go for that.
const DEEPER: f32 = 24.0;

/// Between two shapes in the order they stand, around `x` and `next`. `by` and
/// `drop` are those of a shadow, or 0.
pub fn neck(p: Pose, x: f32, second: Pose, next: f32, by: f32, drop: f32) -> Option<Neck> {
    let corner = |p: Pose, x: f32| {
        let radius = p.radius.min(p.height).min(p.width / 2.0).max(0.0);
        Corner { x, y: p.gap + p.height - radius + drop, radius }
    };
    let (mut a, mut b) = (corner(p, x), corner(second, next));
    a.x += p.width / 2.0 - a.radius;
    b.x -= second.width / 2.0 - b.radius;
    let low = |c: Corner| c.y + c.radius;
    let below = if low(a) > low(b) + DEEPER {
        bow_at_side(a.x + a.radius, b, by)?
    } else if low(b) > low(a) + DEEPER {
        let back = |(x, y): (f32, f32)| (-x, y);
        let bow = bow_at_side(b.radius - b.x, Corner { x: -a.x, ..a }, by)?;
        Bow { from: back(bow.to), to: back(bow.from), ..bow }
    } else {
        bow(a, b, by)?
    };
    let above = (p.shoulder < 0.0).then(|| {
        // the same upside down
        let middle = |p: Pose| p.gap + p.height / 2.0 + drop;
        let over = |c: Corner, p: Pose| Corner { y: 2.0 * middle(p) - c.y, ..c };
        let flat = |c: Corner| Corner { y: -c.y, ..c };
        let back = |(x, y): (f32, f32)| (x, -y);
        let b = bow(flat(over(a, p)), flat(over(b, second)), by)?;
        Some(Bow { from: back(b.from), to: back(b.to), ..b })
    });
    let top = if by > 0.0 && p.shoulder >= 0.0 { 0.0 } else { p.gap };
    match above {
        Some(None) => None,
        above => Some(Neck { below, above: above.flatten(), top }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(width: f32, height: f32, radius: f32, shoulder: f32) -> Pose {
        Pose { width, height, radius, shoulder, gap: 0.0 }
    }

    /// Every arc must really be a quarter circle: as far across as down, by its radius.
    fn check(p: Pose) {
        let o = outline(p, 200.0, 0.0);
        let mut at = o.start;
        for s in o.segments {
            let (x, y) = match s {
                Segment::Line { x, y } => {
                    assert!((x - at.0).abs() < 0.01 || (y - at.1).abs() < 0.01, "slanted: {p:?}");
                    (x, y)
                }
                Segment::Arc { x, y, radius, .. } => {
                    assert!(radius >= 0.0);
                    assert!(((x - at.0).abs() - radius).abs() < 0.01, "{p:?} {s:?}");
                    assert!(((y - at.1).abs() - radius).abs() < 0.01, "{p:?} {s:?}");
                    (x, y)
                }
            };
            assert!(x.is_finite() && y.is_finite() && y >= -0.01);
            at = (x, y);
        }
        assert!((at.0 - o.start.0).abs() < 0.01 && (at.1 - o.start.1).abs() < 0.01, "not closed");
    }

    /// One that goes much further down has the neck at its side.
    #[test]
    fn a_neck_reaches_a_deeper_one() {
        let (deep, flat) = (pose(40.0, 215.0, 18.0, 12.0), pose(40.0, 75.0, 18.0, 12.0));
        let right = neck(deep, 0.0, flat, 53.0, 0.0, 0.0).unwrap();
        let left = neck(flat, -53.0, deep, 0.0, 0.0, 0.0).unwrap();
        assert!((right.below.from.0 - 20.0).abs() < 0.01 && right.below.from.1 < 90.0);
        // on the corner of the other one
        let far = (right.below.to.0 - 51.0).hypot(right.below.to.1 - 57.0);
        assert!((far - 18.0).abs() < 0.01, "{far}");
        for (a, b) in [(right.below.from, left.below.to), (right.below.to, left.below.from)] {
            assert!((a.0 + b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01, "{a:?} {b:?}");
        }
        let lowest = |n: &Neck| n.points().iter().map(|p| p.1).fold(0.0, f32::max);
        let dent = right.below.points(true).iter().map(|p| p.1).fold(f32::MAX, f32::min);
        assert!(lowest(&right) < 80.0 && (55.0..73.0).contains(&dent), "{dent}");
    }

    #[test]
    fn always_a_clean_closed_shape() {
        for w in [1.0, 20.0, 104.0, 360.0] {
            for h in [1.0, 12.0, 40.0, 120.0] {
                for r in [-3.0, 0.0, 7.0, 34.0, 90.0] {
                    for s in [-60.0, -20.0, -0.5, 0.0, 5.0, 22.0, 60.0] {
                        check(pose(w, h, r, s));
                    }
                }
            }
        }
    }

    #[test]
    fn curves_are_round_and_bend_the_right_way() {
        for shoulder in [20.0, -20.0] {
            let o = outline(pose(200.0, 90.0, 30.0, shoulder), 200.0, 0.0);
            let mut at = o.start;
            for (i, s) in o.segments.into_iter().enumerate() {
                if let Segment::Arc { x, y, radius, .. } = s {
                    let [a, b] = s.controls(at);
                    let mid = |p: f32, a: f32, b: f32, q: f32| (p + 3.0 * a + 3.0 * b + q) / 8.0;
                    let m = (mid(at.0, a.0, b.0, x), mid(at.1, a.1, b.1, y));
                    // shoulders at the edge are hollow: their circle sits outside the shape
                    let hollow = shoulder > 0.0 && (i == 0 || i == 6);
                    let middle = 200.0;
                    let inner_x = if (at.0 - middle).abs() < (x - middle).abs() { at.0 } else { x };
                    let outer_x = if inner_x == x { at.0 } else { x };
                    let cx = if hollow { outer_x } else { inner_x };
                    let cy = match i {
                        0 | 6 => radius,
                        _ => 90.0 - radius,
                    };
                    let d = (m.0 - cx).hypot(m.1 - cy);
                    assert!((d - radius).abs() < 0.02 * radius, "segment {i}: {d} not {radius}");
                }
                at = s.end();
            }
        }
    }

    #[test]
    fn a_neck_touches_both_sides() {
        for shoulder in [14.0, -20.0] {
            let main = Pose { width: 270.0, height: 40.0, radius: 20.0, shoulder, gap: 10.0 };
            let second = Pose { width: 96.0, ..main };
            for apart in [6.0, 12.0, 16.0] {
                let next = 135.0 + apart + 48.0;
                for (by, drop) in [(0.0, 0.0), (6.0, 3.0)] {
                    let Some(n) = neck(main, 0.0, second, next, by, drop) else {
                        assert!(by > 0.0, "{apart}");
                        continue;
                    };
                    let (x, y) = n.below.from;
                    // on the circle of the first one's corner
                    let far = (x - 115.0).hypot(y - 30.0 - drop);
                    assert!((far - 20.0 - by).abs() < 0.01, "{far}");
                    assert!((n.below.from.1 - n.below.to.1).abs() < 0.01);
                    assert!((n.below.to.0 - (135.0 + apart / 2.0) * 2.0 + x).abs() < 0.01);
                    assert_eq!(n.above.is_some(), shoulder < 0.0);
                    // the dent is in the middle, and stays above both corners
                    let list = n.points();
                    assert!(
                        (list[BENDS / 2].0 - 135.0 - apart / 2.0).abs() < 0.01
                            && list[BENDS / 2].1 < y
                    );
                    assert!(list.iter().all(|p| p.0 >= x - 0.01 && p.1 <= y + 0.01));
                    if let Some(a) = n.above {
                        assert!((a.from.1 + y - 60.0 - 2.0 * drop).abs() < 0.01);
                    }
                }
            }
            // on its way out from behind, there's nothing to fill
            assert_eq!(neck(main, 0.0, second, 10.0, 0.0, 0.0), None);
        }
    }

    #[test]
    fn shoulders_reach_past_the_sides_only_at_the_edge() {
        let left = |s| outline(pose(100.0, 40.0, 10.0, s), 200.0, 0.0).start.0;
        assert_eq!(left(12.0), 138.0);
        assert_eq!(left(-12.0), 162.0);
    }
}
