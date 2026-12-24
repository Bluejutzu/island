//! The sounds the island makes. They're worked out here, note by note, so there
//! are no recordings to ship.

use std::f32::consts::{PI, TAU};

/// What a sound is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    /// Something is done, and it's your turn.
    Turn,
    /// Someone asks or wants to be allowed something.
    Asks,
    Failed,
    /// Anything that's just good to know.
    Note,
    Timer,
    /// Something you did yourself: open it, swipe, copy.
    Touch,
}

impl Cue {
    pub const ALL: [Self; 6] =
        [Self::Turn, Self::Asks, Self::Failed, Self::Note, Self::Timer, Self::Touch];

    pub fn word(self) -> &'static str {
        match self {
            Self::Turn => "turn",
            Self::Asks => "asks",
            Self::Failed => "failed",
            Self::Note => "note",
            Self::Timer => "timer",
            Self::Touch => "touch",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Turn => "Your turn, or done",
            Self::Asks => "Asks or needs you",
            Self::Failed => "Went wrong",
            Self::Note => "Good to know",
            Self::Timer => "Timer",
            Self::Touch => "Opening and swiping",
        }
    }

    /// Whether it may cut off the end of another.
    pub fn beats(self, other: Self) -> bool {
        let rank = |c| match c {
            Self::Touch => 0,
            Self::Note => 1,
            Self::Turn | Self::Failed => 2,
            Self::Asks => 3,
            Self::Timer => 4,
        };
        rank(self) > rank(other)
    }

    /// Its notes: how high in Hz, when in seconds, how loud, and from which side.
    fn notes(self) -> &'static [(f32, f32, f32, f32)] {
        // all from one scale, so whichever two come together, they go together
        const E4: f32 = 329.63;
        const F4: f32 = 369.99;
        const A4: f32 = 440.0;
        const B4: f32 = 493.88;
        const D5: f32 = 587.33;
        const E5: f32 = 659.26;
        const F5: f32 = 739.99;
        match self {
            // The first one is always the quietest, so none of them startles. Each
            // rings into the next, and together they're a simple chord.
            Self::Turn => &[(A4, 0.0, 0.35, -0.2), (D5, 0.05, 0.55, 0.0), (F5, 0.1, 0.75, 0.2)],
            // like a voice that asks: down a little, and a leap up
            Self::Asks => &[(D5, 0.0, 0.4, -0.2), (B4, 0.07, 0.5, 0.0), (E5, 0.15, 0.8, 0.2)],
            // down, but not far
            Self::Failed => &[(B4, 0.0, 0.45, 0.2), (F4, 0.08, 0.8, -0.2)],
            Self::Note => &[(A4, 0.0, 0.3, -0.1), (D5, 0.045, 0.7, 0.1)],
            Self::Timer => &[
                (D5, 0.0, 0.35, -0.2),
                (F5, 0.08, 0.7, 0.2),
                (D5, 0.26, 0.4, -0.2),
                (F5, 0.34, 0.75, 0.2),
            ],
            Self::Touch => &[(E4, 0.0, 0.7, 0.0)],
        }
    }

    /// Beside the others.
    fn loud(self) -> f32 {
        match self {
            Self::Turn | Self::Asks => 1.0,
            Self::Failed => 0.9,
            Self::Note => 0.8,
            Self::Timer => 1.2,
            Self::Touch => 0.35,
        }
    }
}

/// What they're played on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    /// Felt on wood.
    #[default]
    Soft,
    Glass,
    Air,
}

impl Tone {
    pub const ALL: [Self; 3] = [Self::Soft, Self::Glass, Self::Air];

    pub fn word(self) -> &'static str {
        match self {
            Self::Soft => "soft",
            Self::Glass => "glass",
            Self::Air => "air",
        }
    }

    fn voice(self) -> Voice {
        match self {
            Self::Soft => Voice {
                parts: &[(1.0, 1.0, 0.07), (2.0, 0.08, 0.035)],
                attack: 0.032,
                room: 0.12,
                bright: 1800.0,
            },
            Self::Glass => Voice {
                parts: &[(1.0, 1.0, 0.065), (2.0, 0.12, 0.05), (3.0, 0.035, 0.035)],
                attack: 0.024,
                room: 0.15,
                bright: 3000.0,
            },
            Self::Air => Voice {
                parts: &[(0.5, 0.14, 0.06), (1.0, 1.0, 0.055), (2.0, 0.08, 0.04)],
                attack: 0.05,
                room: 0.18,
                bright: 1500.0,
            },
        }
    }
}

struct Voice {
    /// How high above the note, how loud, and in how many seconds it's down to a
    /// third.
    parts: &'static [(f32, f32, f32)],
    /// Seconds until it's all there. Anything under a fiftieth sounds like a tick.
    attack: f32,
    room: f32,
    /// What's above, in Hz, gets softer.
    bright: f32,
}

/// All of it is played this much lower than written, a fourth.
const LOWER: f32 = 0.75;

pub const RATE: u32 = 44_100;
/// How long the last note has to fade away, in seconds.
const TAIL: f32 = 0.28;
/// And how long a timer waits before it rings again.
const PAUSE: f32 = 1.4;
/// The end fades out for this long, so it never stops with a click.
const FADE: f32 = 0.12;

/// Both sides of it, one after the other.
pub fn play(cue: Cue, tone: Tone) -> Vec<[f32; 2]> {
    let rate = RATE as f32;
    let voice = tone.voice();
    let notes = cue.notes();
    let last = notes.iter().fold(0.0, |l: f32, n| l.max(n.1));
    let mut out = vec![[0.0; 2]; ((last + TAIL) * rate) as usize];
    for (high, at, loud, side) in notes {
        let high = high * LOWER;
        let from = (at * rate) as usize;
        // the lower ones need more to be heard as well
        let loud = loud * (440.0 / high).powf(0.35);
        for (above, part, down) in voice.parts {
            for ear in 0..2 {
                let lean = if ear == 0 { 1.0 - side } else { 1.0 + side };
                // hardly out of tune between the ears, which makes it wide and warm
                let off = if ear == 0 { 0.9992 } else { 1.0008 };
                let step = (TAU * high * above * off / rate).sin_cos();
                let fall = (-1.0 / (down * rate)).exp();
                let (mut s, mut c, mut now) = (0.0, 1.0, loud * part * lean.min(1.0));
                // the very first one takes a little longer still
                let slow = if *at == 0.0 { 1.4 } else { 1.0 };
                let rise = voice.attack * slow * rate;
                for (i, f) in out[from..].iter_mut().enumerate() {
                    if now < 1e-5 {
                        break;
                    }
                    let i = i as f32;
                    let up = if i < rise { 0.5 - 0.5 * (PI * i / rise).cos() } else { 1.0 };
                    f[ear] += s * now * up;
                    (s, c) = (s * step.1 + c * step.0, c * step.1 - s * step.0);
                    // it only fades once it's there
                    if i >= rise {
                        now *= fall;
                    }
                }
            }
        }
    }
    echo(&mut out, voice.room);
    // twice, so little is left of what's far above
    soften(&mut out, voice.bright);
    soften(&mut out, voice.bright);
    let fade = (FADE * rate) as usize;
    let from = out.len() - fade;
    for (i, f) in out[from..].iter_mut().enumerate() {
        let left = 0.5 + 0.5 * (PI * (i + 1) as f32 / fade as f32).cos();
        *f = f.map(|v| v * left);
    }
    level(&mut out, LOUD * cue.loud());
    if cue == Cue::Timer {
        out.resize(out.len() + (PAUSE * rate) as usize, [0.0; 2]);
    }
    out
}

/// A small, dark room.
fn echo(out: &mut [[f32; 2]], room: f32) {
    let first: [[usize; 4]; 2] = [[1557, 1617, 1491, 1422], [1580, 1640, 1514, 1445]];
    for (ear, long) in first.into_iter().enumerate() {
        let mut combs = long.map(|n| (vec![0.0f32; n], 0usize, 0.0f32));
        let mut alls = [556usize, 441].map(|n| (vec![0.0f32; n + ear * 23], 0usize));
        for f in out.iter_mut() {
            let dry = f[ear];
            let mut wet = 0.0;
            for (line, at, dark) in &mut combs {
                let old = line[*at];
                // every round is a little darker
                *dark = old * 0.55 + *dark * 0.45;
                line[*at] = dry + *dark * 0.45;
                *at = (*at + 1) % line.len();
                wet += old * 0.25;
            }
            for (line, at) in &mut alls {
                let old = line[*at];
                line[*at] = wet + old * 0.5;
                wet = old - wet * 0.5;
                *at = (*at + 1) % line.len();
            }
            f[ear] = dry * (1.0 - room) + wet * room;
        }
    }
}

fn soften(out: &mut [[f32; 2]], bright: f32) {
    let part = 1.0 - (-TAU * bright / RATE as f32).exp();
    let mut was = [0.0; 2];
    for f in out {
        for (v, was) in f.iter_mut().zip(&mut was) {
            *was += part * (*v - *was);
            *v = *was;
        }
    }
}

/// How loud the loudest moment of it is with the volume all the way up.
const LOUD: f32 = 0.17;
/// Nothing goes above this.
const PEAK: f32 = 0.7;

/// Makes them equally loud, whatever they're played on.
fn level(out: &mut [[f32; 2]], to: f32) {
    let peak = out.iter().flatten().fold(0.0, |m: f32, v| m.max(v.abs()));
    let times = to / loudest(out).max(1e-6);
    let times = times.min(PEAK / peak.max(1e-6));
    out.iter_mut().flatten().for_each(|v| *v *= times);
}

/// The loudest twentieth of a second.
fn loudest(out: &[[f32; 2]]) -> f32 {
    let power = |part: &[[f32; 2]]| {
        part.iter().flatten().map(|v| v * v).sum::<f32>() / (2 * part.len()) as f32
    };
    out.chunks(RATE as usize / 20).map(power).fold(0.0, f32::max).sqrt()
}

/// As a file Windows can play. `volume` goes from 0 to 1.
pub fn wav(sound: &[[f32; 2]], volume: f32) -> Vec<u8> {
    let size = (sound.len() * 4) as u32;
    let mut file = Vec::with_capacity(44 + size as usize);
    file.extend(b"RIFF");
    file.extend((36 + size).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    for n in [1u16, 2] {
        file.extend(n.to_le_bytes());
    }
    for n in [RATE, RATE * 4] {
        file.extend(n.to_le_bytes());
    }
    for n in [4u16, 16] {
        file.extend(n.to_le_bytes());
    }
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    // the lower half of the bar should be of use too
    let times = volume.clamp(0.0, 1.0).powf(1.5) * i16::MAX as f32;
    for v in sound.iter().flatten() {
        file.extend(((v * times).round() as i16).to_le_bytes());
    }
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> impl Iterator<Item = (Cue, Tone, Vec<[f32; 2]>)> {
        Cue::ALL.into_iter().flat_map(|c| Tone::ALL.map(|t| (c, t, play(c, t))))
    }

    #[test]
    fn they_begin_and_end_without_a_click() {
        for (c, t, s) in all() {
            for f in [s[0], s[1], s[s.len() - 1]] {
                assert!(f.iter().all(|v| v.abs() < 0.002), "{c:?} on {t:?}: {f:?}");
            }
            // and nothing jumps in between
            let jump = s.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max);
            let peak = s.iter().map(|f| f[0].abs()).fold(0.0, f32::max);
            assert!(jump < 0.2 * peak, "{c:?} on {t:?} jumps by {jump} of {peak}");
        }
    }

    #[test]
    fn they_swell_in() {
        let top = |s: &[[f32; 2]]| s.iter().flatten().fold(0.0, |m: f32, v| m.max(v.abs()));
        let ms = |n: usize| RATE as usize * n / 1000;
        for (c, t, s) in all() {
            // the first note by itself
            let first = top(&s[..ms(60)]);
            let (soon, later) = (top(&s[..ms(5)]) / first, top(&s[..ms(12)]) / first);
            assert!(soon < 0.12 && later < 0.6, "{c:?} on {t:?}: {soon}, then {later}");
        }
    }

    #[test]
    fn they_never_start_at_their_loudest() {
        let top = |s: &[[f32; 2]]| s.iter().flatten().fold(0.0, |m: f32, v| m.max(v.abs()));
        for (c, t, s) in all().filter(|(c, ..)| *c != Cue::Touch) {
            let part = top(&s[..RATE as usize / 25]) / top(&s);
            assert!(part < 0.75, "{c:?} on {t:?}: {part} in the first 40 ms");
        }
    }

    #[test]
    fn they_are_over_in_no_time() {
        for (c, t, s) in all().filter(|(c, ..)| *c != Cue::Timer) {
            assert!(s.len() < RATE as usize * 48 / 100, "{c:?} on {t:?} takes {}", s.len());
            // most of it well before that
            let power = |s: &[[f32; 2]]| s.iter().flatten().map(|v| v * v).sum::<f32>();
            let soon = power(&s[..s.len().min(RATE as usize * 35 / 100)]) / power(&s);
            assert!(soon > 0.95, "{c:?} on {t:?}: {soon} in the first 0.35 s");
        }
    }

    #[test]
    fn they_are_as_loud_as_each_other() {
        for (c, t, s) in all() {
            let (loud, want) = (loudest(&s), LOUD * c.loud());
            assert!((loud / want - 1.0).abs() < 0.02, "{c:?} on {t:?}: {loud}, not {want}");
            let peak = s.iter().flatten().fold(0.0, |m: f32, v| m.max(v.abs()));
            assert!(peak <= PEAK + 1e-3 && peak.is_finite(), "{c:?} on {t:?}: {peak}");
        }
    }

    #[test]
    fn nothing_in_them_is_sharp() {
        // how fast it swings on the whole: a sharp sound has most of it up high
        for (c, t, s) in all() {
            let power = |f: &dyn Fn(usize) -> f32| (1..s.len()).map(f).map(|v| v * v).sum::<f32>();
            let (swing, whole) = (power(&|i| s[i][0] - s[i - 1][0]), power(&|i| s[i][0]));
            let middle = (swing / whole).sqrt() * RATE as f32 / TAU;
            assert!((150.0..800.0).contains(&middle), "{c:?} on {t:?}: {middle} Hz");
        }
    }

    #[test]
    fn it_is_a_file() {
        let s = play(Cue::Note, Tone::Soft);
        let file = wav(&s, 1.0);
        assert_eq!(file.len(), 44 + s.len() * 4);
        assert_eq!(
            (&file[..4], &file[8..16], &file[36..40]),
            (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..])
        );
        assert!(wav(&s, 0.0)[44..].iter().all(|b| *b == 0));
        let peak = |v| {
            let all = wav(&s, v);
            all[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs()).max()
        };
        assert!(peak(0.3) < peak(0.6) && peak(0.6) < peak(1.0));
    }

    #[test]
    fn what_matters_more_comes_first() {
        assert!(Cue::Asks.beats(Cue::Turn) && Cue::Turn.beats(Cue::Note));
        assert!(!Cue::Note.beats(Cue::Note) && Cue::ALL.iter().all(|c| !c.beats(Cue::Timer)));
    }
}
