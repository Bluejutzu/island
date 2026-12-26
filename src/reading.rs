//! Gets a piece of the screen ready to be read, and tidies up what was read.

/// Letters on a screen are small for whoever reads them, so they're made larger.
const TIMES: usize = 3;
/// Room around them, as those right at the edge are missed.
const EDGE: usize = 24;

/// How many times larger a piece can be, with at most `most` pixels on each side.
pub fn times(wide: usize, high: usize, most: usize) -> usize {
    let room = most.saturating_sub(2 * EDGE);
    (1..=TIMES).rev().find(|t| wide.max(high) * t <= room).unwrap_or(0)
}

/// The same picture so many times larger, with smooth edges and room around it.
pub fn larger(from: &[u32], wide: usize, times: usize) -> (Vec<u32>, usize, usize) {
    let high = from.len() / wide.max(1);
    let (w, h) = (wide * times + 2 * EDGE, high * times + 2 * EDGE);
    // where a pixel is in the small one, between which two, and how far along
    let place = |i: usize, size: usize| {
        let at = (i as f32 - EDGE as f32 + 0.5) / times as f32 - 0.5;
        let at = at.clamp(0.0, size as f32 - 1.0);
        (at as usize, (at as usize + 1).min(size - 1), at.fract())
    };
    let columns: Vec<_> = (0..w).map(|x| place(x, wide)).collect();
    let mut out = Vec::with_capacity(w * h);
    for (top, bottom, down) in (0..h).map(|y| place(y, high)) {
        for &(left, right, along) in &columns {
            let part = |shift: u32| {
                let of = |x: usize, y: usize| (from[y * wide + x] >> shift & 0xFF) as f32;
                let row = |y| of(left, y) + (of(right, y) - of(left, y)) * along;
                ((row(top) + (row(bottom) - row(top)) * down).round() as u32) << shift
            };
            out.push(0xFF00_0000 | part(16) | part(8) | part(0));
        }
    }
    (out, w, h)
}

/// Written without spaces between words, as Chinese and Japanese are.
fn close(c: char) -> bool {
    matches!(c, '\u{2E80}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF00}'..='\u{FFEF}')
}

/// Puts the lines together, without those that are empty and the spaces Windows adds
/// between signs that have none.
pub fn tidy(lines: &[String]) -> String {
    let line = |l: &String| {
        let all: Vec<char> = l.trim().chars().collect();
        let stays = |(i, c): &(usize, &char)| {
            let beside =
                |at: Option<usize>| at.and_then(|at| all.get(at)).is_some_and(|c| close(*c));
            **c != ' ' || !(beside(i.checked_sub(1)) && beside(Some(i + 1)))
        };
        all.iter().enumerate().filter(stays).map(|(_, c)| *c).collect::<String>()
    };
    lines.iter().map(line).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_pieces_get_larger() {
        assert_eq!(times(300, 40, 10_000), 3);
        assert_eq!(times(1920, 1080, 4000), 2);
        assert_eq!(times(3840, 2160, 4000), 1);
        assert_eq!(times(7680, 2160, 4000), 0);
        let (out, w, h) = larger(&[0, 0x00FF_FFFF, 0, 0x00FF_FFFF], 2, 3);
        assert_eq!((w, h, out.len()), (54, 54, 54 * 54));
        // the edge goes on in the room around it, and it's grey in between
        assert_eq!((out[0], out[53]), (0xFF00_0000, 0xFFFF_FFFF));
        let middle = out[27 * 54 + 26] & 0xFF;
        assert!((1..255).contains(&middle), "{middle}");
        assert_eq!(larger(&[7], 1, 1).0[0], 0xFF00_0007);
    }

    #[test]
    fn what_was_read_is_tidied() {
        let tidied =
            |lines: &[&str]| tidy(&lines.iter().map(|l| l.to_string()).collect::<Vec<_>>());
        assert_eq!(tidied(&[" Harbour Hotel ", "", "Quay 1"]), "Harbour Hotel\nQuay 1");
        assert_eq!(tidied(&["東 京 タ ワ ー is tall"]), "東京タワー is tall");
        assert_eq!(tidied(&[]), "");
    }
}
