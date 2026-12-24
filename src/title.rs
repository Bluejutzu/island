//! Names too long for their place glide by: they rest, run through once and
//! start over, with a second copy coming in behind the first.

/// Between the end of a name and its next start, in units.
pub const GAP: f32 = 40.0;
/// How long the start stays readable, in seconds.
const REST: f64 = 2.4;
/// Units in a second.
const SPEED: f64 = 34.0;
/// Seconds to get going, and to stop again.
const RAMP: f64 = 0.5;

/// A name on its way: how wide it is, and how far it has gone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slide {
    pub wide: f32,
    pub gone: f32,
}

impl Slide {
    /// How much of the left edge should fade: only while something is leaving.
    pub fn leaving(self) -> f32 {
        let round = self.wide + GAP;
        (self.gone.min(round - self.gone) / 12.0).clamp(0.0, 1.0)
    }
}

/// Where a name this wide is `time` seconds after it came up, and in how many
/// seconds it moves again. When the music stopped at `quiet`, the round it was on
/// is the last one, so nothing keeps moving next to a paused song.
pub fn glide(wide: f32, time: f64, quiet: Option<f64>) -> (Slide, Option<f64>) {
    let round = (wide + GAP) as f64;
    let takes = round / SPEED + RAMP;
    let cycle = REST + takes;
    let of = |t: f64| (t.max(0.0) / cycle).floor();
    let still = Slide { wide, gone: 0.0 };
    if quiet.is_some_and(|q| of(time) > of(q)) {
        return (still, None);
    }
    let along = time.max(0.0) % cycle - REST;
    if along <= 0.0 {
        return (still, Some(-along));
    }
    let left = takes - along;
    let gone = if along < RAMP {
        SPEED * along * along / (2.0 * RAMP)
    } else if left < RAMP {
        round - SPEED * left * left / (2.0 * RAMP)
    } else {
        SPEED * (along - RAMP / 2.0)
    };
    (Slide { wide, gone: gone as f32 }, Some(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rests_then_runs_through_without_a_jump() {
        let (wide, step) = (300.0, 0.01);
        assert_eq!(glide(wide, 1.0, None), (Slide { wide, gone: 0.0 }, Some(REST - 1.0)));
        let round = wide + GAP;
        let mut before = 0.0;
        for i in 1..6000 {
            let (s, next) = glide(wide, i as f64 * step, None);
            assert!((0.0..=round).contains(&s.gone) && next.is_some());
            // the end of one round looks just like the start of the next
            let moved = (s.gone - before).rem_euclid(round);
            assert!(moved < 0.36 || round - moved < 0.01, "{i}: {before} {}", s.gone);
            before = s.gone;
        }
    }

    #[test]
    fn a_pause_lets_it_finish() {
        let at = |t, quiet| glide(300.0, t, quiet);
        assert!(at(6.0, Some(5.0)).0.gone > 0.0);
        assert_eq!(at(20.0, Some(5.0)), (Slide { wide: 300.0, gone: 0.0 }, None));
        // one that was paused before you looked still shows its end once
        assert!(at(6.0, Some(-100.0)).0.gone > 0.0);
    }

    #[test]
    fn only_what_leaves_fades() {
        let s = |gone| Slide { wide: 300.0, gone }.leaving();
        assert_eq!((s(0.0), s(170.0), s(340.0)), (0.0, 1.0, 0.0));
    }
}
