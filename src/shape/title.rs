//! Names too long for their place glide by: they rest, run through once with a
//! second copy coming in behind the first, and rest again.

/// Between the end of a name and its next start, in units.
pub const GAP: f32 = 40.0;
/// How long the start stays readable, in seconds.
pub const REST: f64 = 2.4;
/// Seconds to get going, and to stop again.
const RAMP: f64 = 0.8;

/// When long names glide.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum When {
    Never,
    /// Once for each song.
    #[default]
    Once,
    /// Again and again, with a rest in between.
    Every,
}

impl When {
    pub const ALL: &[Self] = &[Self::Never, Self::Once, Self::Every];
    pub const NAMES: &[&str] = &["End in dots", "Glide by once", "Glide again and again"];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Titles {
    pub when: When,
    /// Seconds between two rounds.
    pub every: f32,
    /// Units in a second.
    pub pace: f32,
}

impl Default for Titles {
    fn default() -> Self {
        Self { when: When::default(), every: 30.0, pace: 14.0 }
    }
}

impl Titles {
    /// Seconds of rest after each round, if there's another.
    pub fn again(self) -> Option<f64> {
        (self.when == When::Every).then_some(self.every as f64)
    }
}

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

/// How one name glides.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ride {
    pub wide: f32,
    /// Units in a second.
    pub pace: f32,
    /// Seconds before the first round, and between two of them.
    pub first: f64,
    pub again: Option<f64>,
}

impl Ride {
    /// Where it is `time` seconds after it came up, and in how many seconds it
    /// moves again. When the music stopped at `quiet`, the round it was on is the
    /// last one, so nothing keeps moving next to a paused song.
    pub fn at(self, time: f64, quiet: Option<f64>) -> (Slide, Option<f64>) {
        let Self { wide, first, again, .. } = self;
        let pace = self.pace.max(1.0) as f64;
        let round = (wide + GAP) as f64;
        let takes = round / pace + RAMP;
        let still = Slide { wide, gone: 0.0 };
        let time = time - first;
        if time <= 0.0 {
            return (still, Some(-time));
        }
        let cycle = takes + again.unwrap_or(f64::INFINITY);
        let of = |t: f64| (t.max(0.0) / cycle).floor();
        if quiet.is_some_and(|q| of(time) > of(q - first)) {
            return (still, None);
        }
        let along = time - of(time) * if again.is_some() { cycle } else { 0.0 };
        let left = takes - along;
        if left <= 0.0 {
            return (still, again.map(|_| cycle - along));
        }
        let gone = if along < RAMP {
            pace * along * along / (2.0 * RAMP)
        } else if left < RAMP {
            round - pace * left * left / (2.0 * RAMP)
        } else {
            pace * (along - RAMP / 2.0)
        };
        (Slide { wide, gone: gone as f32 }, Some(0.0))
    }
}

/// Seconds it takes to read a name that fits, and to see both ends of one that doesn't.
pub const READ: f64 = 3.2;
const END: f64 = 1.1;
/// Units in a second, for whoever has only one chance to read it.
const BRISK: f64 = 42.0;

/// How far a name that has only this much `room` has gone when it's shown once,
/// from its start to its end. `None` when it has been read.
pub fn once(wide: f32, room: f32, time: f64) -> Option<f32> {
    let more = (wide - room).max(0.0) as f64;
    let takes = more / BRISK + if more > 0.0 { RAMP } else { 0.0 };
    if time >= (takes + 2.0 * END).max(READ) {
        return None;
    }
    // slow at both ends
    let part = ((time - END) / takes.max(0.01)).clamp(0.0, 1.0);
    Some((more * part * part * (3.0 - 2.0 * part)) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RIDE: Ride = Ride { wide: 300.0, pace: 14.0, first: REST, again: Some(30.0) };
    const STILL: Slide = Slide { wide: 300.0, gone: 0.0 };

    #[test]
    fn rests_then_runs_through_without_a_jump() {
        assert_eq!(RIDE.at(1.0, None), (STILL, Some(REST - 1.0)));
        let (round, step) = (RIDE.wide + GAP, 0.01);
        let mut before = 0.0;
        for i in 1..12_000 {
            let (s, next) = RIDE.at(i as f64 * step, None);
            assert!((0.0..=round).contains(&s.gone) && next.is_some());
            // the end of one round looks just like the start of the next
            let moved = (s.gone - before).rem_euclid(round);
            assert!(moved < 0.15 || round - moved < 0.01, "{i}: {before} {}", s.gone);
            before = s.gone;
        }
    }

    #[test]
    fn a_name_is_shown_once_from_start_to_end() {
        // one that fits stays where it is
        assert_eq!((once(80.0, 100.0, 0.0), once(80.0, 100.0, 3.0)), (Some(0.0), Some(0.0)));
        assert_eq!(once(80.0, 100.0, READ), None);
        let gone: Vec<f32> = (0..).map_while(|i| once(400.0, 180.0, i as f64 / 20.0)).collect();
        assert_eq!((gone[0], gone[gone.len() - 1]), (0.0, 220.0));
        assert!(gone.is_sorted() && (7.0..10.0).contains(&(gone.len() as f32 / 20.0)));
    }

    #[test]
    fn it_waits_between_rounds_or_stops() {
        let takes = (300.0 + 40.0) / 14.0 + RAMP;
        let after = REST + takes + 10.0;
        let (s, next) = RIDE.at(after, None);
        assert!(s == STILL && (next.unwrap() - 20.0).abs() < 1e-6, "{next:?}");
        assert!(RIDE.at(after + 25.0, None).0.gone > 0.0);
        let once = Ride { again: None, ..RIDE };
        assert!(once.at(10.0, None).0.gone > 0.0);
        for t in [after, after + 25.0, 1e6] {
            assert_eq!(once.at(t, None), (STILL, None));
        }
    }

    #[test]
    fn a_pause_lets_it_finish() {
        assert!(RIDE.at(6.0, Some(5.0)).0.gone > 0.0);
        assert_eq!(RIDE.at(70.0, Some(5.0)), (STILL, None));
        // one that was paused before you looked still shows its end once
        assert!(RIDE.at(6.0, Some(-100.0)).0.gone > 0.0);
    }

    #[test]
    fn only_what_leaves_fades() {
        let s = |gone| Slide { wide: 300.0, gone }.leaving();
        assert_eq!((s(0.0), s(170.0), s(340.0)), (0.0, 1.0, 0.0));
    }
}
