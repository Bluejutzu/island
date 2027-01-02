//! Which edge of the screen the island hangs from. Its shape is always worked out as if that
//! were the top one, and turned here. What's on it stays upright.

use crate::setup::settings::{Edge, Look};
use crate::shape::brain::{View, away};
use crate::shape::motion::{Pose, Side};
use crate::shape::places::{Area, WIDTH};

impl Edge {
    pub fn sideways(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }

    /// The shape as it hangs: on the left and right its width is how far it reaches into
    /// the screen. The other way round it's the same.
    pub fn hung(self, p: Pose) -> Pose {
        if self.sideways() { Pose { width: p.height, height: p.width, ..p } } else { p }
    }

    /// From a point as it hangs, along the edge from the middle of a shape and away from that
    /// edge, to one on what's on it: from its middle, and from `gap` above it.
    pub fn turn(self, p: Pose, (along, deep): (f32, f32)) -> (f32, f32) {
        let (out, middle) = (deep - p.gap - p.width / 2.0, along + p.gap + p.height / 2.0);
        match self {
            Self::Top => (along, deep),
            Self::Bottom => (along, 2.0 * p.gap + p.height - deep),
            Self::Left => (out, middle),
            Self::Right => (-out, middle),
        }
    }

    /// The way back.
    pub fn back(self, p: Pose, (x, y): (f32, f32)) -> (f32, f32) {
        let (out, along) = (p.gap + p.width / 2.0, y - p.gap - p.height / 2.0);
        match self {
            Self::Top => (x, y),
            Self::Bottom => (x, 2.0 * p.gap + p.height - y),
            Self::Left => (along, x + out),
            Self::Right => (along, out - x),
        }
    }

    pub fn turn_area(self, p: Pose, a: Area) -> Area {
        both(self.turn(p, (a.left, a.top)), self.turn(p, (a.right, a.bottom)))
    }

    pub fn back_area(self, p: Pose, a: Area) -> Area {
        both(self.back(p, (a.left, a.top)), self.back(p, (a.right, a.bottom)))
    }

    /// A point that stays the same while the shape changes, from left to right and from top to
    /// bottom.
    pub fn steady(self, (along, deep): (f32, f32)) -> (f32, f32) {
        match self {
            Self::Top => (along, deep),
            Self::Bottom => (along, -deep),
            Self::Left => (deep - WIDTH / 2.0, along),
            Self::Right => (WIDTH / 2.0 - deep, along),
        }
    }

    /// Where a smaller island is: 1 to the right or below, and -1 on the other side.
    pub fn beside(self, main: Pose, side: Side, sign: f32) -> Area {
        let (p, x) = (self.hung(side.pose(main)), sign * side.x);
        let half = p.width / 2.0;
        self.turn_area(main, Area::new(x - half, p.gap, x + half, p.gap + p.height))
    }

    /// The lip lies along the edge.
    pub fn rests(self, view: View, p: Pose) -> Pose {
        if view == View::Rest { self.hung(p) } else { p }
    }

    pub fn away(self, look: Look, from: Pose) -> Pose {
        self.hung(away(look, self.hung(from)))
    }
}

fn both(a: (f32, f32), b: (f32, f32)) -> Area {
    Area::new(a.0.min(b.0), a.1.min(b.1), a.0.max(b.0), a.1.max(b.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::setup::settings::Pair;
    use crate::shape::brain::{Brain, side};
    use crate::shape::places::Small;

    const P: Pose = Pose { width: 300.0, height: 40.0, radius: 18.0, shoulder: 12.0, gap: 8.0 };

    #[test]
    fn there_and_back() {
        for &e in Edge::ALL {
            for at in [(0.0, 0.0), (17.0, 31.0), (-90.0, 4.0)] {
                assert_eq!(e.back(P, e.turn(P, at)), at, "{e:?}");
            }
            assert_eq!(e.hung(e.hung(P)), P);
        }
    }

    #[test]
    fn it_fills_the_same_place_everywhere() {
        let all = Area::new(-150.0, 8.0, 150.0, 48.0);
        for &e in Edge::ALL {
            let h = e.hung(P);
            let a = Area::new(-h.width / 2.0, h.gap, h.width / 2.0, h.gap + h.height);
            assert_eq!(e.turn_area(P, a), all, "{e:?}");
            assert_eq!(e.back_area(P, all), a, "{e:?}");
        }
        // the edge of the screen is on that side of it
        let edge = [0, 1, 2, 3].map(|i| Edge::ALL[i].turn(P, (0.0, 0.0)));
        assert_eq!(edge, [(0.0, 0.0), (0.0, 56.0), (-158.0, 28.0), (158.0, 28.0)]);
    }

    #[test]
    fn others_stand_next_to_it_along_the_edge() {
        let (brain, small) = (Brain::default(), Small::default());
        for (e, view) in Edge::ALL.iter().flat_map(|&e| [(e, View::Song), (e, View::Rest)]) {
            let main = e.rests(view, brain.pose(Look::Edge, view));
            let s = side(main, view, Some((Pair::Apart, 70.0)), small, false, e);
            let a = e.beside(main, s, 1.0);
            let all = Area::new(-main.width / 2.0, 0.0, main.width / 2.0, main.height);
            if e.sideways() {
                assert!(a.top > all.bottom + 10.0 && a.top < all.bottom + 50.0, "{e:?} {a:?}");
                let flush = if e == Edge::Left { a.left == all.left } else { a.right == all.right };
                assert!(flush, "{e:?} {a:?} {all:?}");
            } else {
                assert!(a.left > all.right + 10.0, "{e:?} {a:?}");
                let flush = if e == Edge::Top { a.top == 0.0 } else { a.bottom == all.bottom };
                assert!(flush, "{e:?} {a:?} {all:?}");
            }
        }
    }

    #[test]
    fn it_goes_into_its_own_edge() {
        for &e in Edge::ALL {
            assert_eq!(e.hung(e.away(Look::Edge, P)).height, 0.0, "{e:?}");
        }
    }
}
