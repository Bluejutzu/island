//! The song's colours, flowing slowly behind it. Worked out at a small size and
//! stretched, which also keeps it soft. At the top it fades into the island's
//! black along a line that moves like water.

use crate::song::Colour;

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
    /// How high the waves at the top are, from 0 to 1.
    pub waves: f32,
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
        let colours = self.colours.map(|c| {
            let c = vivid(c);
            let by = self.strength * (BRIGHT / given(c).max(0.001)).min(1.0).powf(1.0 / 2.4);
            c.map(|v| v * by)
        });
        // each colour drifts around a place of its own, never quite repeating
        let spots: [(f32, f32); 4] = std::array::from_fn(|i| {
            let (i, home) = (i as f32, [(0.1, 0.8), (0.42, 0.45), (0.7, 0.9), (0.95, 0.4)][i]);
            let x = home.0 + 0.2 * (t * (0.23 + 0.05 * i) + 1.9 * i).sin();
            let y = home.1 + 0.3 * (t * (0.31 - 0.04 * i) + 2.6 * i).cos();
            (x, y)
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
                let (mut sum, mut weight) = ([0.0f32; 3], 0.0f32);
                for (c, (sx, sy)) in colours.iter().zip(spots) {
                    let far = (u - sx).powi(2) * 16.0 + (v - sy).powi(2) * 3.0;
                    let w = (-far).exp() + 1e-4;
                    weight += w;
                    for (s, v) in sum.iter_mut().zip(c) {
                        *s += v * w;
                    }
                }
                let seen = seen * smooth(edge - 0.2, edge + 0.4, v);
                let c: Colour =
                    std::array::from_fn(|i| BLACK[i] + (sum[i] / weight - BLACK[i]) * seen);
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
        Flow { colours, time, strength: 1.0, waves: 1.0 }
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
    fn no_strength_is_just_black_below() {
        let f = Flow { strength: 0.0, ..flow(LOUD, 4.0) };
        assert!(f.pixels(270.0, 40.0, 1.0).iter().all(|p| p[..3].iter().all(|v| *v <= 11)));
    }
}
