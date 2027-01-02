//! Turns the sound that's playing into bars: the bass moves the left ones, the
//! highest notes the right ones.

use std::f32::consts::PI;

use crate::music::song::{WAVE, wave};

/// Samples looked at at once: long enough to tell bass notes apart, short enough
/// to still be on the beat.
const SIZE: usize = 2048;
/// From the deepest bass to where music has little left, in Hertz.
const LOW: f32 = 45.0;
const HIGH: f32 = 13_000.0;
/// This much quieter than the loudest lately, in decibels, and a bar lies flat:
/// for calm bars, and what's added for the liveliest.
const RANGE: (f32, f32) = (16.0, 20.0);
/// Quieter than this is silence.
const SILENCE: f32 = -75.0;

/// How strong each bar's pitches are, in decibels.
pub type Pitches = [f32; WAVE];

pub const QUIET: Pitches = [-120.0; WAVE];

/// Collects sound and splits it into pitches.
pub struct Splitter {
    rate: f32,
    recent: Vec<f32>,
    next: usize,
    window: Vec<f32>,
}

impl Splitter {
    pub fn new(rate: u32) -> Self {
        let bell = |i: usize| 0.5 - 0.5 * (2.0 * PI * i as f32 / SIZE as f32).cos();
        Self {
            rate: rate as f32,
            recent: vec![0.0; SIZE],
            next: 0,
            window: (0..SIZE).map(bell).collect(),
        }
    }

    /// One sample, from -1 to 1.
    pub fn push(&mut self, sample: f32) {
        self.recent[self.next] = if sample.is_finite() { sample } else { 0.0 };
        self.next = (self.next + 1) % SIZE;
    }

    pub fn pitches(&self) -> Pitches {
        let mut re: Vec<f32> =
            (0..SIZE).map(|i| self.recent[(self.next + i) % SIZE] * self.window[i]).collect();
        let mut im = vec![0.0; SIZE];
        transform(&mut re, &mut im);
        let power = |i: usize| (re[i] * re[i] + im[i] * im[i]) * (4.0 / SIZE as f32).powi(2);
        let place = |i: usize| {
            let hertz = LOW * (HIGH / LOW).powf(i as f32 / WAVE as f32);
            hertz / self.rate * SIZE as f32
        };
        std::array::from_fn(|i| {
            let (from, to) = (place(i), place(i + 1));
            let first = (from.round() as usize).clamp(1, SIZE / 2 - 1);
            let last = (to.round() as usize).clamp(first + 1, SIZE / 2);
            let most = (first..last).map(power).fold(0.0, f32::max);
            // music gets weaker the higher it goes, which the ear makes up for
            let lift = 3.0 * ((from + to) / 2.0 / place(0)).log2();
            10.0 * most.max(1e-12).log10() + lift
        })
    }
}

/// The fast Fourier transform, in place. The length has to be a power of two.
fn transform(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let bits = n.trailing_zeros();
    for i in 0..n {
        let j = i.reverse_bits() >> (usize::BITS - bits);
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut half = 1;
    while half < n {
        for k in 0..half {
            let (sin, cos) = (-PI * k as f32 / half as f32).sin_cos();
            for a in (k..n).step_by(half * 2) {
                let b = a + half;
                let (x, y) = (re[b] * cos - im[b] * sin, re[b] * sin + im[b] * cos);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                re[a] += x;
                im[a] += y;
            }
        }
        half *= 2;
    }
}

/// Makes the bars jump with the music and fall back softly, however loud it is.
pub struct Dance {
    heights: [f32; WAVE],
    /// The strongest lately: of each bar, and of all of them.
    tops: Pitches,
    top: f32,
    silent: f32,
    /// How much of it is made up, because there's nothing to hear.
    guess: f32,
}

impl Default for Dance {
    fn default() -> Self {
        Self { heights: [0.0; WAVE], tops: QUIET, top: SILENCE, silent: 0.0, guess: 0.0 }
    }
}

impl Dance {
    /// `dt` is the time since the last one, in seconds. `lively` is how easily they
    /// jump, from 0 to 1.
    pub fn hear(&mut self, now: &Pitches, dt: f32, lively: f32) {
        let range = RANGE.0 + RANGE.1 * lively;
        let dt = dt.clamp(0.0, 0.2);
        let loudest = now.iter().copied().fold(-120.0, f32::max);
        self.silent = if loudest > SILENCE { 0.0 } else { self.silent + dt };
        // the song may well come out of another device
        let made_up = if self.silent > 1.5 { 1.0 } else { 0.0 };
        self.guess += (made_up - self.guess) * (1.0 - (-dt / 0.3).exp());
        self.top = (self.top - 2.0 * dt).max(loudest).max(SILENCE);
        for ((height, top), db) in self.heights.iter_mut().zip(&mut self.tops).zip(now) {
            *top = (*top - 2.0 * dt).max(*db).max(self.top - 30.0);
            // half against its own best, so every bar gets to move
            let full = (*top + self.top) / 2.0;
            let to = if *db <= SILENCE {
                0.0
            } else {
                (1.0 + (db - full) / range).clamp(0.0, 1.0).powf(1.3)
            };
            let quick = if to > *height { 0.018 } else { 0.13 };
            *height += (to - *height) * (1.0 - (-dt / quick).exp());
        }
    }

    /// Bars that stand still, for whoever turned animations off.
    pub fn still() -> Self {
        Self { guess: 1.0, ..Self::default() }
    }

    /// The row in the open player, `count` of them.
    pub fn row(&self, time: f64, level: f32, count: usize) -> Vec<f32> {
        spread(&self.wide(time, level), count)
    }

    /// The wide row, from 0 to 1. `level` 0 lays it flat.
    fn wide(&self, time: f64, level: f32) -> [f32; WAVE] {
        let made_up = if self.guess > 0.01 { wave(time, 0.8) } else { [0.0; WAVE] };
        std::array::from_fn(|i| {
            let heard = self.heights[i];
            0.12 + 0.88 * (heard + (made_up[i] - heard) * self.guess).clamp(0.0, 1.0) * level
        })
    }

    /// The few on the small island, each for some of the others.
    pub fn small(&self, time: f64, level: f32, count: usize) -> Vec<f32> {
        let wide = self.wide(time, 1.0).map(|v| (v - 0.12) / 0.88);
        spread(&wide, count).into_iter().map(|v| 0.2 + 0.8 * v * level).collect()
    }
}

/// The same row with another number of bars.
pub fn spread(bars: &[f32], count: usize) -> Vec<f32> {
    let n = bars.len();
    let fewer = |i: usize| {
        let part = &bars[i * n / count..(i + 1) * n / count];
        let most = part.iter().copied().fold(0.0, f32::max);
        let usual = part.iter().sum::<f32>() / part.len() as f32;
        0.6 * most + 0.4 * usual
    };
    let more = |i: usize| {
        let at = ((i as f32 + 0.5) * n as f32 / count as f32 - 0.5).clamp(0.0, n as f32 - 1.0);
        let (low, part) = (at as usize, at.fract());
        bars[low] + (bars[(low + 1).min(n - 1)] - bars[low]) * part
    };
    (0..count).map(|i| if count < n { fewer(i) } else { more(i) }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(rate: u32, parts: &[(f32, f32)]) -> Pitches {
        let mut s = Splitter::new(rate);
        for i in 0..SIZE * 2 {
            let t = i as f32 / rate as f32;
            s.push(parts.iter().map(|(hertz, loud)| loud * (2.0 * PI * hertz * t).sin()).sum());
        }
        s.pitches()
    }

    fn strongest(p: &Pitches) -> usize {
        (0..WAVE).max_by(|a, b| p[*a].total_cmp(&p[*b])).unwrap()
    }

    fn settled(d: &mut Dance, p: &Pitches, steps: usize) -> [f32; WAVE] {
        (0..steps).for_each(|_| d.hear(p, 0.033, 0.5));
        d.wide(0.0, 1.0)
    }

    #[test]
    fn each_pitch_has_its_bar() {
        for rate in [44_100, 48_000, 96_000] {
            let at = [60.0, 200.0, 1000.0, 4000.0, 11_000.0]
                .map(|h| strongest(&tone(rate, &[(h, 0.3)])));
            assert!(at.is_sorted_by(|a, b| a < b), "{at:?}");
            assert!(at[0] <= 1 && at[4] >= WAVE - 2, "{at:?}");
        }
    }

    #[test]
    fn loudness_is_measured_right() {
        let db = tone(48_000, &[(1000.0, 1.0)]);
        let lift = 3.0 * (1000.0f32 / LOW).log2();
        assert!((db[strongest(&db)] - lift).abs() < 3.0, "{db:?}");
        assert!(tone(48_000, &[]).iter().all(|v| *v < SILENCE));
    }

    #[test]
    fn a_bass_drum_moves_only_the_left() {
        let (drum, all) =
            (tone(48_000, &[(60.0, 0.5)]), [(60.0, 0.5), (900.0, 0.1), (6000.0, 0.04)]);
        let mut d = Dance::default();
        settled(&mut d, &tone(48_000, &all), 30);
        let bars = settled(&mut d, &drum, 12);
        assert!(bars[0].max(bars[1]) > 0.8, "{bars:?}");
        assert!(bars[8..].iter().all(|b| *b < 0.25), "{bars:?}");
    }

    #[test]
    fn it_is_on_the_beat() {
        let loud = tone(48_000, &[(60.0, 0.5)]);
        let mut d = Dance::default();
        settled(&mut d, &loud, 10);
        settled(&mut d, &QUIET, 20);
        // up within two pictures, down again within half a second
        assert!(settled(&mut d, &loud, 2)[..2].iter().any(|b| *b > 0.8));
        assert!(settled(&mut d, &QUIET, 15).iter().all(|b| *b < 0.2));
    }

    #[test]
    fn quiet_music_dances_as_much() {
        let of = |loud: f32| {
            let song =
                tone(48_000, &[(60.0, 0.5 * loud), (900.0, 0.1 * loud), (6000.0, 0.04 * loud)]);
            settled(&mut Dance::default(), &song, 30)
        };
        for (a, b) in of(1.0).iter().zip(of(0.05)) {
            assert!((a - b).abs() < 0.05, "{a} {b}");
        }
    }

    #[test]
    fn without_a_sound_it_guesses() {
        let mut d = Dance::default();
        assert!(settled(&mut d, &QUIET, 20).iter().all(|b| *b < 0.13));
        settled(&mut d, &QUIET, 100);
        assert_ne!(d.wide(1.0, 1.0), d.wide(2.0, 1.0));
        assert!(d.wide(1.0, 1.0).iter().any(|b| *b > 0.4));
        assert!(Dance::still().wide(0.4, 1.0).iter().any(|b| *b > 0.4));
        // and stays within its bounds, flat when paused
        for t in 0..300 {
            assert!(d.wide(t as f64 * 0.1, 1.0).iter().all(|b| (0.12..=1.0).contains(b)));
            for n in [3, 5, 7, 9, 16, 26] {
                let (small, row) = (d.small(t as f64 * 0.1, 1.0, n), d.row(t as f64, 1.0, n));
                assert!(small.len() == n && small.iter().all(|b| (0.2..=1.0).contains(b)));
                assert!(row.len() == n && row.iter().all(|b| (0.119..=1.0).contains(b)));
            }
        }
        assert_eq!((d.wide(1.0, 0.0), d.small(1.0, 0.0, 5)), ([0.12; WAVE], vec![0.2; 5]));
    }

    #[test]
    fn another_number_keeps_the_shape() {
        let hill: Vec<f32> = (0..WAVE).map(|i| i as f32 / 15.0).collect();
        assert_eq!(spread(&hill, WAVE), hill);
        for n in [3, 9, 26] {
            let s = spread(&hill, n);
            assert!(s.is_sorted() && s[0] < 0.3 && s[n - 1] > 0.8, "{s:?}");
        }
    }

    #[test]
    fn lively_bars_jump_higher() {
        // a loud bit, and then a softer one
        let song = |by: f32| tone(48_000, &[60.0, 900.0, 6000.0].map(|h| (h, 0.3 * by)));
        let (loud, soft) = (song(1.0), song(0.25));
        let of = |lively: f32| {
            let mut d = Dance::default();
            (0..30).for_each(|_| d.hear(&loud, 0.033, lively));
            (0..20).for_each(|_| d.hear(&soft, 0.033, lively));
            d.wide(0.0, 1.0).iter().copied().fold(0.0, f32::max)
        };
        let (calm, usual, wild) = (of(0.0), of(0.5), of(1.0));
        assert!(calm + 0.08 < usual && usual + 0.08 < wild, "{calm} {usual} {wild}");
    }
}
