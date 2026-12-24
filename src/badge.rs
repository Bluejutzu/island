//! The icon of the app that plays, small in the corner of the cover.

/// Cuts the empty border off an icon and makes it `side` pixels square, so apps
/// that leave a lot of room around theirs look as large as the others. Each
/// pixel is blue, green, red, opacity, with the colours already multiplied.
pub fn trimmed(width: usize, height: usize, pixels: &[[u8; 4]], side: usize) -> Vec<[u8; 4]> {
    let seen = |x: usize, y: usize| pixels[y * width + x][3] > 24;
    let across = |x: &usize| (0..height).any(|y| seen(*x, y));
    let down = |y: &usize| (0..width).any(|x| seen(x, *y));
    let (Some(left), Some(right)) = ((0..width).find(across), (0..width).rfind(across)) else {
        return Vec::new();
    };
    let (Some(top), Some(bottom)) = ((0..height).find(down), (0..height).rfind(down)) else {
        return Vec::new();
    };
    // the square around the middle of what's there
    let from = (right - left).max(bottom - top) as f32 + 1.0;
    let at = |low: usize, high: usize| (low + high + 1) as f32 / 2.0 - from / 2.0;
    let (x0, y0, step) = (at(left, right), at(top, bottom), from / side as f32);
    // enough looks at each new pixel to miss nothing below it
    let looks = (step.ceil() as usize).max(2);
    let mut out = Vec::with_capacity(side * side);
    for y in 0..side {
        for x in 0..side {
            let mut sum = [0u32; 4];
            for i in 0..looks * looks {
                let part = |n: usize, i: usize| (n as f32 + (i as f32 + 0.5) / looks as f32) * step;
                let (px, py) = (x0 + part(x, i % looks), y0 + part(y, i / looks));
                if px >= 0.0 && py >= 0.0 && (px as usize) < width && (py as usize) < height {
                    for (s, v) in sum.iter_mut().zip(pixels[py as usize * width + px as usize]) {
                        *s += v as u32;
                    }
                }
            }
            let count = (looks * looks) as u32;
            out.push(sum.map(|s| ((s + count / 2) / count) as u8));
        }
    }
    out
}

/// Whether the icon is a disc rather than a tile, going by its corner.
pub fn is_round(side: usize, pixels: &[[u8; 4]]) -> bool {
    let at = side / 9;
    pixels.get(at * side + at).is_none_or(|p| p[3] < 128)
}

/// Where to look for the icon of an app, by the name the media controls have
/// for it, best first. The running program itself comes before these.
pub fn places(app: &str) -> Vec<String> {
    let mut names = vec![app];
    // a browser adds the profile to its name, desktop programs their file type
    if let Some((first, _)) = app.split_once('.')
        && !app.contains('!')
    {
        names.push(first);
    }
    names.iter().map(|n| format!(r"shell:AppsFolder\{n}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREEN: [u8; 4] = [96, 215, 30, 255];

    fn icon(side: usize, inside: impl Fn(f32, f32) -> bool) -> Vec<[u8; 4]> {
        let at = |i: usize| (i as f32 + 0.5) - side as f32 / 2.0;
        let pixel = |i: usize| if inside(at(i % side), at(i / side)) { GREEN } else { [0; 4] };
        (0..side * side).map(pixel).collect()
    }

    #[test]
    fn an_empty_border_is_cut_off() {
        let disc = trimmed(96, 96, &icon(96, |x, y| x.hypot(y) < 24.0), 24);
        assert_eq!(disc.len(), 24 * 24);
        assert_eq!((disc[12 * 24 + 12], disc[12][3] > 200, disc[0][3]), (GREEN, true, 0));
        assert!(is_round(24, &disc));
    }

    #[test]
    fn a_tile_is_no_disc() {
        let tile = trimmed(64, 64, &icon(64, |x, y| x.abs() < 28.0 && y.abs() < 28.0), 48);
        assert!(!is_round(48, &tile));
        assert_eq!(tile[0], GREEN);
    }

    #[test]
    fn a_wide_one_stays_whole() {
        let wide = trimmed(64, 64, &icon(64, |x, y| x.abs() < 30.0 && y.abs() < 10.0), 30);
        assert_eq!((wide[15 * 30][3], wide[0][3], wide[15 * 30 + 29][3]), (255, 0, 255));
    }

    #[test]
    fn nothing_there_is_no_icon() {
        assert!(trimmed(16, 16, &[[0; 4]; 256], 24).is_empty());
    }

    #[test]
    fn finds_apps_under_every_kind_of_name() {
        assert_eq!(places("Spotify.exe")[1], r"shell:AppsFolder\Spotify");
        assert_eq!(places("MSEdge.UserData.Profile1")[1], r"shell:AppsFolder\MSEdge");
        assert_eq!(places("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify").len(), 1);
        assert_eq!(places("308046B0AF4A39CB").len(), 1);
    }
}
