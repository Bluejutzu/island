//! The magnifier beside the pointer while someone picks a colour: what's around it,
//! with the pixel in the middle marked, and room for its code below.

pub type Rgb = [u8; 3];

pub const WIDE: f32 = 168.0;
pub const HIGH: f32 = 200.0;
const EDGE: f32 = 8.0;
const VIEW: f32 = WIDE - 2.0 * EDGE;
/// How far it is from the pointer.
const GAP: f32 = 20.0;
/// The colour itself, beside its code.
const SWATCH: (f32, f32, f32) = (24.0, 180.0, 8.5);
/// Left, top, right and bottom of the code.
pub const WORDS: [f32; 4] = [40.0, 166.0, WIDE - 8.0, 194.0];

/// How many pixels fit into it from side to side. There's always one in the middle.
pub const CELLS: [i32; 4] = [9, 13, 19, 27];

pub fn size(scale: f32) -> (i32, i32) {
    ((WIDE * scale).round() as i32, (HIGH * scale).round() as i32)
}

/// Where its corner goes: to the lower right of the pointer, unless the screen ends
/// there.
pub fn place((x, y): (i32, i32), [left, top, right, bottom]: [i32; 4], scale: f32) -> (i32, i32) {
    let ((wide, high), gap) = (size(scale), (GAP * scale) as i32);
    let beside = |at: i32, size: i32, from: i32, to: i32| {
        let after = at + gap;
        let at = if after + size > to { at - gap - size } else { after };
        at.max(from)
    };
    (beside(x, wide, left, right), beside(y, high, top, bottom))
}

/// How much of a pixel is inside of a shape whose edge is that far away.
fn inside(far: f32) -> f32 {
    (0.5 - far).clamp(0.0, 1.0)
}

/// How far it is to the edge of a box with round corners. Less than 0 is within.
fn rounded(x: f32, y: f32, [l, t, r, b]: [f32; 4], round: f32) -> f32 {
    let dx = (x - (l + r) / 2.0).abs() - (r - l) / 2.0 + round;
    let dy = (y - (t + b) / 2.0).abs() - (b - t) / 2.0 + round;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - round
}

fn mix(a: Rgb, b: Rgb, part: f32) -> Rgb {
    [0, 1, 2].map(|i| (a[i] as f32 + (b[i] as f32 - a[i] as f32) * part).round() as u8)
}

/// Draws it over what's in `out`, row by row. `see` tells the colour of a pixel so far
/// from the pointer, if the screen goes on there.
pub fn draw(out: &mut [Rgb], scale: f32, cells: i32, see: impl Fn(i32, i32) -> Option<Rgb>) {
    const CARD: Rgb = [16, 16, 18];
    const WHITE: Rgb = [255; 3];
    let (wide, _) = size(scale);
    let s = |v: f32| v * scale;
    let all = [0.0, 0.0, s(WIDE), s(HIGH)];
    let view = [s(EDGE), s(EDGE), s(EDGE + VIEW), s(EDGE + VIEW)];
    let cell = s(VIEW) / cells as f32;
    let half = cells / 2;
    let own = see(0, 0).unwrap_or_default();
    let middle = [0, 1].map(|i| s(EDGE) + cell * (half + i) as f32);
    for (i, pixel) in out.iter_mut().enumerate() {
        let (x, y) = ((i as i32 % wide) as f32 + 0.5, (i as i32 / wide) as f32 + 0.5);
        let edge = rounded(x, y, all, s(20.0));
        if edge > 0.5 {
            continue;
        }
        let mut c = CARD;
        let far = rounded(x, y, view, s(13.0));
        if far < 0.5 {
            let (across, down) = ((x - view[0]) / cell, (y - view[1]) / cell);
            let seen = see(across.floor() as i32 - half, down.floor() as i32 - half);
            let mut v = seen.unwrap_or([40, 40, 44]);
            // thin lines between them, once they're large enough
            if cell > 9.0 && (across.fract() * cell < 1.0 || down.fract() * cell < 1.0) {
                v = mix(v, if bright(v) { [0; 3] } else { WHITE }, 0.12);
            }
            c = mix(c, v, inside(far));
        }
        // the one in the middle, with a line that shows on anything
        let mark = [middle[0], middle[0], middle[1], middle[1]];
        let far = rounded(x, y, mark, s(2.0));
        let line = |from: f32, wide: f32| inside((far - from - wide / 2.0).abs() - wide / 2.0);
        c = mix(c, [0; 3], line(s(1.6), s(1.4)) * 0.75);
        c = mix(c, WHITE, line(0.0, s(1.8)));
        let far = (x - s(SWATCH.0)).hypot(y - s(SWATCH.1)) - s(SWATCH.2);
        c = mix(c, mix(own, WHITE, 0.35), inside(far));
        c = mix(c, own, inside(far + s(1.2)));
        // it has to end somewhere on black as well
        c = mix(c, WHITE, inside(-edge - s(1.2)) * 0.2);
        *pixel = mix(*pixel, c, inside(edge));
    }
}

pub fn bright([r, g, b]: Rgb) -> bool {
    r as u32 * 3 + g as u32 * 6 + b as u32 > 1300
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stays_on_the_screen() {
        let screen = [0, 0, 1920, 1080];
        for scale in [1.0, 1.5, 2.0] {
            let (wide, high) = size(scale);
            for at in [(0, 0), (1919, 0), (0, 1079), (1919, 1079), (960, 540)] {
                let (x, y) = place(at, screen, scale);
                assert!(x >= 0 && y >= 0 && x + wide <= 1920 && y + high <= 1080, "{at:?}");
                // and never over the pixel it's about
                let over = (x..x + wide).contains(&at.0) && (y..y + high).contains(&at.1);
                assert!(!over, "{at:?}");
            }
        }
        // one to the left of the main one
        assert_eq!(place((-1900, 5), [-1920, 0, 0, 1080], 1.0), (-1880, 25));
    }

    #[test]
    fn shows_the_pixel_in_the_middle() {
        let red = [200, 30, 30];
        let see = |x: i32, y: i32| (x < 5).then_some(if (x, y) == (0, 0) { red } else { [9; 3] });
        for (scale, cells) in [(1.0, 9), (1.5, 27), (2.0, 13)] {
            let (wide, high) = size(scale);
            let mut out = vec![[1, 2, 3]; (wide * high) as usize];
            draw(&mut out, scale, cells, see);
            let at =
                |x: f32, y: f32| out[(y * scale) as usize * wide as usize + (x * scale) as usize];
            assert_eq!(at(WIDE / 2.0, EDGE + VIEW / 2.0), red);
            assert_eq!(at(SWATCH.0, SWATCH.1), red);
            // nothing of it in the corner
            assert_eq!(out[0], [1, 2, 3]);
        }
    }
}
