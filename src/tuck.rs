//! Hidden until the pointer rests at the top edge, for whoever has tabs or
//! menus where the island is.

/// Seconds the pointer has to rest there, at least and at most.
pub const AFTER: (f32, f32) = (0.2, 2.0);

/// How far from the middle that works, and how close to the edge.
const WIDE: f32 = 110.0;
const EDGE: f32 = 3.0;
/// Resting is moving no further than this. On the way to a tab it's more.
const STILL: f32 = 10.0;
/// Seconds until it hides once the pointer has left.
const LEAVES: f64 = 0.6;

/// What's going on right now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Now {
    /// The pointer, from the middle of the top edge.
    pub at: (f32, f32),
    /// A mouse button is down.
    pub pressed: bool,
    /// The pointer is on the island or almost.
    pub near: bool,
    /// It's in use, or has something to say.
    pub needed: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tuck {
    out: bool,
    /// Since when the pointer rests, and where.
    rests: Option<(f64, (f32, f32))>,
    /// Not until the pointer was somewhere else.
    spoilt: bool,
    left: Option<f64>,
}

impl Tuck {
    /// Whether the island shows. `after` is how long the pointer has to rest.
    pub fn look(&mut self, n: Now, after: f64, now: f64) -> bool {
        let there = n.at.0.abs() <= WIDE && (0.0..EDGE).contains(&n.at.1);
        if self.out {
            // where it was called from can be beside a small one
            if n.near || n.needed || there {
                self.left = None;
            } else if now - *self.left.get_or_insert(now) >= LEAVES {
                *self = Self::default();
            }
        } else if n.needed {
            *self = Self { out: true, ..Self::default() };
        } else if !there {
            (self.rests, self.spoilt) = (None, false);
        } else if n.pressed || self.spoilt {
            // that was for what's below, like a tab
            (self.rests, self.spoilt) = (None, true);
        } else {
            let still = |p: &(f32, f32)| (p.0 - n.at.0).hypot(p.1 - n.at.1) <= STILL;
            match self.rests.filter(|(_, p)| still(p)) {
                Some((since, _)) if now - since >= after => {
                    *self = Self { out: true, ..Self::default() };
                }
                Some(_) => {}
                None => self.rests = Some((now, n.at)),
            }
        }
        self.out
    }

    /// Hides it now, even with the pointer on it.
    pub fn put_away(&mut self) {
        *self = Self { spoilt: true, ..Self::default() };
    }

    /// The pointer rests at the edge, so it's worth a closer look.
    pub fn is_close(&self) -> bool {
        self.rests.is_some() || self.left.is_some()
    }
}

/// Where the pill was dragged to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pushed {
    /// Into the edge.
    Up,
    Down,
}

/// `from` is where the drag began, `to` where it is now, both from the top edge.
pub fn pushed(from: (f32, f32), to: (f32, f32)) -> Option<Pushed> {
    let (x, y) = ((to.0 - from.0).abs(), to.1 - from.1);
    if y.abs() < 2.0 * x {
        return None;
    }
    match y {
        // there's hardly any room above it, so the edge itself is what counts
        y if y <= -9.0 && to.1 <= EDGE => Some(Pushed::Up),
        y if y >= 26.0 => Some(Pushed::Down),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: f32, y: f32) -> Now {
        Now { at: (x, y), ..Now::default() }
    }

    #[test]
    fn comes_out_when_the_pointer_rests_at_the_edge() {
        let mut t = Tuck::default();
        assert!(!t.look(at(20.0, 0.0), 0.8, 0.0));
        assert!(!t.look(at(24.0, 1.0), 0.8, 0.7) && t.is_close());
        assert!(t.look(at(24.0, 1.0), 0.8, 0.8));
        // stays while someone is there, even beside it, and a moment longer
        assert!(t.look(at(105.0, 0.0), 0.8, 1.0) && t.look(at(105.0, 0.0), 0.8, 4.0));
        let near = Now { near: true, ..at(24.0, 20.0) };
        assert!(t.look(near, 0.8, 5.0));
        assert!(t.look(at(24.0, 300.0), 0.8, 6.0) && t.look(at(24.0, 300.0), 0.8, 6.5));
        assert!(!t.look(at(24.0, 300.0), 0.8, 6.7));
    }

    #[test]
    fn whoever_only_passes_by_does_not_wake_it() {
        let mut t = Tuck::default();
        // along the edge
        for i in 0..20 {
            assert!(!t.look(at(-100.0 + 10.5 * i as f32, 0.0), 0.8, 0.3 * i as f64));
        }
        // below it, or beside it
        for p in [at(0.0, 12.0), at(200.0, 0.0), at(0.0, -4.0)] {
            assert!(!t.look(p, 0.8, 10.0) && !t.look(p, 0.8, 20.0));
        }
    }

    #[test]
    fn a_click_on_a_tab_does_not_wake_it() {
        let mut t = Tuck::default();
        t.look(at(0.0, 0.0), 0.8, 0.0);
        assert!(!t.look(Now { pressed: true, ..at(0.0, 0.0) }, 0.8, 0.5));
        assert!(!t.look(at(0.0, 0.0), 0.8, 1.0) && !t.look(at(0.0, 0.0), 0.8, 9.0));
        // but the next time does
        t.look(at(0.0, 50.0), 0.8, 10.0);
        t.look(at(0.0, 0.0), 0.8, 11.0);
        assert!(t.look(at(0.0, 0.0), 0.8, 12.0));
    }

    #[test]
    fn it_goes_when_told_and_comes_when_needed() {
        let mut t = Tuck::default();
        let needed = Now { needed: true, ..at(0.0, 500.0) };
        assert!(t.look(needed, 0.8, 0.0) && t.look(needed, 0.8, 60.0));
        t.look(at(0.0, 500.0), 0.8, 61.0);
        assert!(!t.look(at(0.0, 500.0), 0.8, 62.0));
        t.look(needed, 0.8, 63.0);
        t.put_away();
        // the pointer is still at the edge from pushing it
        assert!(!t.look(at(0.0, 0.0), 0.8, 64.0) && !t.look(at(0.0, 0.0), 0.8, 70.0));
    }

    #[test]
    fn a_push_is_not_a_swipe_or_a_click() {
        assert_eq!(pushed((0.0, 20.0), (2.0, 1.0)), Some(Pushed::Up));
        assert_eq!(pushed((0.0, 20.0), (4.0, 48.0)), Some(Pushed::Down));
        for (from, to) in [
            ((0., 20.), (30., 1.)),
            ((0., 20.), (0., 10.)),
            ((0., 5.), (0., 0.)),
            ((0., 20.), (0., 30.)),
        ] {
            assert_eq!(pushed(from, to), None, "{from:?} to {to:?}");
        }
    }
}
