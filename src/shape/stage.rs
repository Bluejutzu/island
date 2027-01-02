//! What's in the middle of the island when there's more than one thing going on,
//! and what a swipe changes about that.

/// Something that's going on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Song,
    /// By its number.
    Timer(u32),
    /// By its id.
    Task(String),
}

/// All of them are in a circle, and this one was picked.
#[derive(Debug, Default)]
pub struct Stage {
    picked: Option<Act>,
}

impl Stage {
    /// The one in the middle. A pick counts again when it comes back.
    pub fn main(&self, acts: &[Act]) -> Option<usize> {
        let picked = self.picked.as_ref().and_then(|p| acts.iter().position(|a| a == p));
        picked.or((!acts.is_empty()).then_some(0))
    }

    /// The one next to it: the first that needs you, or the one a swipe brings.
    pub fn second(&self, acts: &[Act], needs: impl Fn(&Act) -> bool) -> Option<usize> {
        let main = self.main(acts)?;
        let mut rest = (1..acts.len()).map(|i| (main + i) % acts.len());
        rest.clone().find(|i| needs(&acts[*i])).or(rest.next())
    }

    pub fn pick(&mut self, act: Act) {
        self.picked = Some(act);
    }

    /// On to the next one, or back. False when there's no other.
    pub fn turn(&mut self, acts: &[Act], by: isize) -> bool {
        let Some(main) = self.main(acts).filter(|_| acts.len() > 1) else { return false };
        let to = (main as isize + by).rem_euclid(acts.len() as isize);
        self.picked = Some(acts[to as usize].clone());
        true
    }
}

/// Two fingers on a touchpad go on for a while after they lift, which still is
/// the same swipe.
#[derive(Debug, Default)]
pub struct Swipe {
    gone: f32,
    last: Option<f64>,
    done: bool,
}

/// As much as a third of a notch of a wheel.
const ENOUGH: f32 = 40.0;
/// With a rest this long in between, it's another one.
const REST: f64 = 0.2;

impl Swipe {
    /// Hears how far the fingers went, right is more than 0, and says when that
    /// makes a swipe.
    pub fn push(&mut self, by: f32, now: f64) -> Option<isize> {
        if self.last.is_none_or(|t| now - t > REST) {
            *self = Self::default();
        }
        self.last = Some(now);
        if self.done {
            return None;
        }
        self.gone += by;
        self.done = self.gone.abs() >= ENOUGH;
        self.done.then_some(self.gone.signum() as isize)
    }
}

/// How far, in units, something has to be dragged sideways to turn.
pub const PULL: f32 = 34.0;

/// How far the content follows a finger: less and less.
pub fn follows(dragged: f32) -> f32 {
    let far = dragged.abs();
    dragged.signum() * PULL * far / (far + PULL)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acts() -> Vec<Act> {
        vec![Act::Song, Act::Timer(1), Act::Task("a".into())]
    }

    #[test]
    fn goes_round_both_ways() {
        let (mut s, all) = (Stage::default(), acts());
        let mut seen = Vec::new();
        for by in [1, 1, 1, -1] {
            assert!(s.turn(&all, by));
            seen.push(s.main(&all).unwrap());
        }
        assert_eq!(seen, [1, 2, 0, 2]);
        assert!(!s.turn(&all[..1], 1) && !s.turn(&[], 1));
        assert_eq!((s.main(&[]), s.second(&all[..1], |_| true)), (None, None));
    }

    #[test]
    fn a_pick_stays_as_long_as_it_lasts() {
        let (mut s, all) = (Stage::default(), acts());
        assert_eq!(s.main(&all), Some(0));
        s.pick(Act::Task("a".into()));
        assert_eq!(s.main(&all), Some(2));
        // another one comes, this one goes and is back
        let more = [&[Act::Song, Act::Task("b".into())], &all[2..]].concat();
        assert_eq!(s.main(&more), Some(2));
        assert_eq!(s.main(&all[..2]), Some(0));
        assert_eq!(s.main(&all), Some(2));
    }

    #[test]
    fn who_needs_you_comes_next() {
        let (mut s, all) = (Stage::default(), acts());
        assert_eq!(s.second(&all, |_| false), Some(1));
        assert_eq!(s.second(&all, |a| matches!(a, Act::Task(_))), Some(2));
        s.turn(&all, -1);
        // it's in the middle already
        assert_eq!(s.second(&all, |a| matches!(a, Act::Task(_))), Some(0));
    }

    #[test]
    fn one_swipe_turns_once() {
        let mut s = Swipe::default();
        let mut turns = |list: &[(f32, f64)]| -> Vec<isize> {
            list.iter().filter_map(|(by, at)| s.push(*by, *at)).collect()
        };
        let long: Vec<_> = (0..60).map(|i| (12.0, i as f64 * 0.01)).collect();
        assert_eq!(turns(&long), [1]);
        // too little, and then the other way
        assert!(turns(&[(20.0, 2.0), (-20.0, 2.1)]).is_empty());
        assert_eq!(turns(&[(-120.0, 3.0), (-120.0, 3.1), (-120.0, 4.0)]), [-1, -1]);
    }

    #[test]
    fn the_content_holds_back() {
        assert_eq!((follows(0.0), follows(PULL)), (0.0, PULL / 2.0));
        assert!(follows(-900.0) > -PULL && follows(-10.0) < 0.0);
    }
}
