//! The song's colours, flowing slowly behind it. Worked out at a small size and
//! stretched, which also keeps it soft. At the top, or at the bottom, it fades into
//! the island's black along a line that moves like water.

use crate::music::song::Colour;

/// The island's own colour.
pub const BLACK: Colour = [0.04, 0.04, 0.043];
/// The most light the colours give, so white text always reads well on them.
const BRIGHT: f32 = 0.15;
/// One pixel stands for this many units.
const COARSE: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flow {
    pub colours: [Colour; 4],
    /// Seconds. The same moment always looks the same.
    pub time: f32,
    /// From 0, black, to 1.
    pub strength: f32,
    /// How high the waves are where it gets black, from 0 to 1.
    pub waves: f32,
    /// Whether that's at the top, 0, or at the bottom, 1.
    pub turned: f32,
    /// Those of another song on its right, if there is one.
    pub then: Option<Meeting>,
}

/// Where the colours of two songs run into each other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meeting {
    pub colours: [Colour; 4],
    /// How far across that is, from 0 to 1, and how long it takes to each side.
    pub at: f32,
    pub soft: f32,
}

/// 0 below `from`, 1 above `to`, and smooth in between.
fn smooth(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much light a colour really gives, which its numbers don't say directly.
fn given(c: Colour) -> f32 {
    let [r, g, b] = c.map(|v| ((v + 0.055) / 1.055).powf(2.4));
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Colours blend towards grey on their way into each other, so they start out
/// with more of themselves.
fn vivid(c: Colour) -> Colour {
    let grey = (c[0] + c[1] + c[2]) / 3.0;
    c.map(|v| (grey + (v - grey) * 1.5).clamp(0.0, 1.0))
}

impl Flow {
    /// The size of the picture for an island of this size.
    pub fn size(width: f32, height: f32) -> (usize, usize) {
        let part = |v: f32| (v / COARSE).ceil().clamp(4.0, 200.0) as usize;
        (part(width), part(height))
    }

    /// Row by row, each pixel blue, green, red, opacity. `seen` fades them in
    /// from black, from 0 to 1.
    pub fn pixels(&self, width: f32, height: f32, seen: f32) -> Vec<[u8; 4]> {
        let (across, down) = Self::size(width, height);
        let t = self.time;
        let calm = |colours: [Colour; 4]| {
            colours.map(|c| {
                let c = vivid(c);
                let by = self.strength * (BRIGHT / given(c).max(0.001)).min(1.0).powf(1.0 / 2.4);
                c.map(|v| v * by)
            })
        };
        let colours = calm(self.colours);
        let then = self.then.filter(|m| m.at < 1.0).map(|m| (calm(m.colours), m));
        // each colour drifts around a place of its own, never quite repeating
        let spots: [(f32, f32); 4] = std::array::from_fn(|i| {
            let (i, home) = (i as f32, [(0.1, 0.8), (0.42, 0.45), (0.7, 0.9), (0.95, 0.4)][i]);
            let x = home.0 + 0.2 * (t * (0.23 + 0.05 * i) + 1.9 * i).sin();
            let y = home.1 + 0.3 * (t * (0.31 - 0.04 * i) + 2.6 * i).cos();
            // they float where it isn't black
            (x, y + (1.0 - 2.0 * y) * self.turned)
        });
        let mut out = Vec::with_capacity(across * down);
        let edges: Vec<f32> = (0..across)
            .map(|x| {
                let x = (x as f32 + 0.5) * COARSE;
                let wave = (x * 0.021 + t * 0.55).sin() + 0.6 * (x * 0.047 - t * 0.38).sin();
                0.3 + 0.08 * self.waves * wave
            })
            .collect();
        for y in 0..down {
            let v = (y as f32 + 0.5) / down as f32;
            for (x, edge) in edges.iter().enumerate() {
                let u = (x as f32 + 0.5) / across as f32;
                let there = |colours: &[Colour; 4], u: f32| -> Colour {
                    let (mut sum, mut weight) = ([0.0f32; 3], 0.0f32);
                    for (c, (sx, sy)) in colours.iter().zip(spots) {
                        let far = (u - sx).powi(2) * 16.0 + (v - sy).powi(2) * 3.0;
                        let w = (-far).exp() + 1e-4;
                        weight += w;
                        for (s, v) in sum.iter_mut().zip(c) {
                            *s += v * w;
                        }
                    }
                    sum.map(|s| s / weight)
                };
                let mut own = there(&colours, u);
                if let Some((others, m)) = &then {
                    // each spreads over its own side, and they push each other around a bit
                    let at = m.at + 0.35 * m.soft * (v * 4.0 + t * 0.9).sin();
                    let part = smooth(at - m.soft, at + m.soft, u);
                    let mine = there(&colours, (u / m.at.max(0.01)).min(1.0));
                    let theirs = there(others, ((u - m.at) / (1.0 - m.at)).max(0.0));
                    own = mix(mine, theirs, part);
                }
                let from = |far: f32| smooth(edge - 0.2, edge + 0.4, far);
                let seen = seen * (from(v) + (from(1.0 - v) - from(v)) * self.turned);
                let c: Colour = std::array::from_fn(|i| BLACK[i] + (own[i] - BLACK[i]) * seen);
                let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
                out.push([byte(c[2]), byte(c[1]), byte(c[0]), 255]);
            }
        }
        out
    }
}

pub fn mix(from: Colour, to: Colour, part: f32) -> Colour {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * part)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow(colours: [Colour; 4], time: f32) -> Flow {
        Flow { colours, time, strength: 1.0, waves: 1.0, turned: 0.0, then: None }
    }

    const LOUD: [Colour; 4] = [[1.0; 3], [1.0, 1.0, 0.0], [0.0, 1.0, 1.0], [1.0, 0.5, 0.5]];

    #[test]
    fn text_always_reads_well() {
        // white on the brightest it can get: 4.5 to 1 is the usual rule
        for time in 0..200 {
            for p in flow(LOUD, time as f32 * 3.7).pixels(440.0, 222.0, 1.0) {
                let linear = |v: u8| ((v as f32 / 255.0 + 0.055) / 1.055).powf(2.4);
                let back = 0.2126 * linear(p[2]) + 0.7152 * linear(p[1]) + 0.0722 * linear(p[0]);
                assert!(1.05 / (back + 0.05) > 4.5, "{p:?}");
            }
        }
    }

    #[test]
    fn the_top_stays_black() {
        for time in 0..200 {
            let f = flow(LOUD, time as f32 * 1.3);
            for (w, h) in [(440.0, 222.0), (270.0, 40.0)] {
                let (across, _) = Flow::size(w, h);
                let all = f.pixels(w, h, 1.0);
                assert!(all[..across].iter().all(|p| p[..3].iter().all(|v| *v < 60)));
                // and there is something to see further down
                assert!(all[all.len() - across..].iter().any(|p| p[1] > 80));
            }
        }
    }

    #[test]
    fn or_the_bottom_does() {
        for time in 0..200 {
            let f = |turned| Flow { turned, ..flow(LOUD, time as f32 * 1.3) };
            for (w, h) in [(440.0, 222.0), (270.0, 40.0), (760.0, 392.0)] {
                let (across, down) = Flow::size(w, h);
                // it's the same upside down
                let (top, bottom) = (f(0.0).pixels(w, h, 1.0), f(1.0).pixels(w, h, 1.0));
                for y in 0..down {
                    let row =
                        |all: &[[u8; 4]], y: usize| all[across * y..across * (y + 1)].to_vec();
                    let (a, b) = (row(&top, y), row(&bottom, down - 1 - y));
                    assert!(
                        a.iter().flatten().zip(b.iter().flatten()).all(|(a, b)| a.abs_diff(*b) < 2)
                    );
                }
            }
        }
    }

    #[test]
    fn it_flows_without_jumps() {
        for i in 0..300 {
            let at = |t: f32| flow(LOUD, t).pixels(440.0, 222.0, 1.0);
            let (a, b) = (at(i as f32 / 30.0), at((i + 1) as f32 / 30.0));
            let most = a.iter().flatten().zip(b.iter().flatten()).map(|(a, b)| a.abs_diff(*b));
            assert!(most.max().unwrap() <= 6);
        }
        assert_ne!(
            flow(LOUD, 0.0).pixels(90.0, 90.0, 1.0),
            flow(LOUD, 5.0).pixels(90.0, 90.0, 1.0)
        );
    }

    #[test]
    fn two_songs_run_into_each_other() {
        let (red, blue) = ([[1.0, 0.0, 0.0]; 4], [[0.0, 0.0, 1.0]; 4]);
        for time in 0..60 {
            let meets = Meeting { colours: blue, at: 0.6, soft: 0.1 };
            let f = Flow { then: Some(meets), ..flow(red, time as f32) };
            let (across, down) = Flow::size(400.0, 40.0);
            let all = f.pixels(400.0, 40.0, 1.0);
            let last = &all[across * (down - 1)..];
            let is_red = |p: &[u8; 4]| p[2] > p[0];
            assert!(last[..across * 4 / 10].iter().all(is_red));
            assert!(!last[across * 8 / 10..].iter().any(is_red));
            // no hard edge in between
            let jump = last.windows(2).map(|w| w[0][2].abs_diff(w[1][2])).max().unwrap();
            assert!(jump < 60, "{jump}");
            // and nothing's left of the other when it's gone
            let gone = Flow { then: Some(Meeting { at: 1.0, ..meets }), ..f };
            assert_eq!(
                gone.pixels(400.0, 40.0, 1.0),
                flow(red, time as f32).pixels(400.0, 40.0, 1.0)
            );
        }
    }

    #[test]
    fn no_strength_is_just_black_below() {
        let f = Flow { strength: 0.0, ..flow(LOUD, 4.0) };
        assert!(f.pixels(270.0, 40.0, 1.0).iter().all(|p| p[..3].iter().all(|v| *v <= 11)));
    }
}
