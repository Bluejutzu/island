//! The outline, as lines and quarter circles. One path covers both looks: grown
//! out of the screen edge, and floating below it.

use crate::motion::Pose;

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
    fn shoulders_reach_past_the_sides_only_at_the_edge() {
        let left = |s| outline(pose(100.0, 40.0, 10.0, s), 200.0, 0.0).start.0;
        assert_eq!(left(12.0), 138.0);
        assert_eq!(left(-12.0), 162.0);
    }
}
