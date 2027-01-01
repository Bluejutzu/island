//! How a voice note looks as a row of bars, and how it's played faster without the voice
//! getting higher.

/// How many bars a whole voice note is.
pub const BARS: usize = 48;
/// So many bars come up in a second while it's recorded.
pub const EACH_SECOND: usize = 10;
/// How much faster it can be played, one after the other.
pub const SPEEDS: [(f32, &str); 3] = [(1.0, "1×"), (1.5, "1.5×"), (2.0, "2×")];

/// Each of its bars, from 0 to 100.
pub type Wave = [u8; BARS];

/// How loud this is to the ear, from 0 to 1. A quiet room is 0.
pub fn level(sound: &[i16]) -> f32 {
    if sound.is_empty() {
        return 0.0;
    }
    let sum: f64 = sound.iter().map(|s| (*s as f64).powi(2)).sum();
    let loud = (sum / sound.len() as f64).sqrt() / i16::MAX as f64;
    ((20.0 * loud.max(1e-6).log10() + 50.0) / 36.0).clamp(0.0, 1.0) as f32
}

/// The loudest bar fills its place, however far away the microphone was.
pub fn wave(sound: &[i16]) -> Wave {
    let at = |i: usize| i * sound.len() / BARS;
    let all: [f32; BARS] = std::array::from_fn(|i| level(&sound[at(i)..at(i + 1)]));
    let most = all.iter().copied().fold(0.0, f32::max);
    all.map(|l| if most > 0.0 { (l / most * 100.0).round() as u8 } else { 0 })
}

/// What two pieces share, where one goes over into the next, and how far to look for the
/// place where they fit best.
const HALF: usize = 240;
const REACH: usize = 160;

/// The same in less time, and no higher: pieces of it, put closer together.
pub fn faster(sound: &[i16], by: f32) -> Vec<i16> {
    if by <= 1.0 || sound.len() < 4 * HALF {
        return sound.to_vec();
    }
    let piece = 2 * HALF;
    let at = |i: usize| sound.get(i).map_or(0.0, |s| *s as f32);
    // only every fourth of them, which is plenty to compare
    let fits = |from: usize, goes_on: usize| {
        let (mut same, mut size) = (0.0, 1.0);
        for i in (0..HALF).step_by(4) {
            same += at(from + i) * at(goes_on + i);
            size += at(from + i) * at(from + i);
        }
        same / size.sqrt()
    };
    let many = ((sound.len() - piece) as f32 / (HALF as f32 * by)) as usize + 1;
    let mut out = vec![0.0; HALF * (many + 1)];
    let mut last = None;
    for k in 0..many {
        let about = (k as f32 * HALF as f32 * by) as usize;
        let from = match last {
            None => about,
            Some(last) => {
                let places = (about.saturating_sub(REACH)..=about + REACH).step_by(4);
                let fits = places.map(|p| (p, fits(p, last + HALF)));
                fits.max_by(|a, b| a.1.total_cmp(&b.1)).map_or(about, |(p, _)| p)
            }
        };
        last = Some(from);
        for i in 0..piece {
            // the first one starts right away, as nothing comes before it
            let up = if k == 0 && i < HALF {
                1.0
            } else {
                let along = (i as f32 + 0.5) / piece as f32;
                (std::f32::consts::PI * along).sin().powi(2)
            };
            out[k * HALF + i] += at(from + i) * up;
        }
    }
    out.into_iter().map(|s| s.clamp(i16::MIN as f32, i16::MAX as f32) as i16).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hum(long: usize, pitch: f32, high: f32) -> Vec<i16> {
        let turn = std::f32::consts::TAU * pitch / 16_000.0;
        (0..long).map(|i| ((i as f32 * turn).sin() * high) as i16).collect()
    }

    /// How often it goes up through the middle.
    fn waves(sound: &[i16]) -> usize {
        sound.windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count()
    }

    #[test]
    fn a_quiet_room_is_flat() {
        assert_eq!((level(&[]), level(&[0; 100]), level(&[3, -3])), (0.0, 0.0, 0.0));
        let [soft, loud] = [600.0, 9000.0].map(|high| level(&hum(1600, 200.0, high)));
        assert!(soft > 0.1 && soft < loud && loud < 1.0, "{soft} {loud}");
        assert_eq!(level(&[i16::MIN; 50]), 1.0);
    }

    #[test]
    fn bars_show_when_someone_spoke() {
        let mut all = vec![0; 16_000];
        all.extend(hum(16_000, 180.0, 4000.0));
        let w = wave(&all);
        assert!(w[..BARS / 2].iter().all(|b| *b == 0));
        assert!(w[BARS / 2..].iter().all(|b| *b > 95), "{w:?}");
        assert_eq!((wave(&[]), wave(&[0; 9000]), wave(&[5; 7])[0]), ([0; BARS], [0; BARS], 0));
    }

    #[test]
    fn faster_is_shorter_but_no_higher() {
        let all = hum(32_000, 200.0, 8000.0);
        for (by, _) in SPEEDS {
            let out = faster(&all, by);
            let long = all.len() as f32 / by;
            assert!((out.len() as f32 - long).abs() < 800.0, "{by}: {}", out.len());
            let pitch = waves(&out) as f32 / (out.len() as f32 / 16_000.0);
            assert!((pitch - 200.0).abs() < 6.0, "{by}: {pitch}");
            let loud = level(&out[1000..out.len() - 1000]);
            assert!((loud - level(&all)).abs() < 0.05, "{by}: {loud}");
        }
        assert_eq!(faster(&[1, 2, 3], 2.0), [1, 2, 3]);
        assert!(faster(&[], 2.0).is_empty());
    }
}
