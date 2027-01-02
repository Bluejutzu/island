//! Which of the files in a repository is its own icon.

use serde_json::Value;

use crate::connect::github::word;

/// Larger ones are pictures of something else.
const LARGE: u64 = 1 << 20;
/// How many are tried before it's the one GitHub has.
const TRIES: usize = 5;

/// Folders with things of others, or that are only there to try something.
#[rustfmt::skip]
const NOT_IN: &[&str] = &[
    "node_modules", "vendor", "third_party", "third-party", "test", "tests", "__tests__",
    "fixtures", "example", "examples", "template", "templates", "samples", "dist", "target",
];

/// How well a file fits, the lowest first: favicons, then icons, then logos and whatever
/// else is in a folder for the brand.
fn rank(path: &str, repo: &str) -> Option<(usize, usize, usize, usize)> {
    let path = path.to_lowercase();
    let mut folders: Vec<_> = path.split('/').collect();
    let (stem, kind) = folders.pop()?.rsplit_once('.')?;
    // one that's drawn is sharp at any size
    let kind = ["svg", "ico", "png", "webp", "jpg", "jpeg"].iter().position(|k| *k == kind)?;
    if folders.iter().any(|f| NOT_IN.contains(f)) {
        return None;
    }
    let brand = folders.iter().any(|f| ["brand", "branding", "logo", "logos"].contains(f));
    let kinds = [
        stem.starts_with("favicon"),
        ["apple-icon", "apple-touch-icon", "icon", "app-icon", "appicon"]
            .iter()
            .any(|n| stem.strip_prefix(n).is_some_and(|r| !r.starts_with(char::is_alphabetic))),
        stem == "logo" || stem == repo,
        brand && ["icon", "logo", "mark", "symbol"].iter().any(|n| stem.contains(n)),
        brand,
    ];
    // a name written out doesn't fit into a square
    let written = ["wordmark", "banner", "lockup", "wide"].iter().any(|n| stem.contains(n));
    let first = kinds.iter().position(|k| *k).filter(|_| !written)?;
    let size = stem.rsplit(|c: char| !c.is_ascii_digit()).find(|n| !n.is_empty());
    let size = size.and_then(|n| n.parse().ok()).unwrap_or(0usize).min(1024);
    Some((first, folders.len(), kind, 1024 - size))
}

/// Those that could be it, the best first, out of the list of all files.
pub fn find(page: &[u8], repo: &str) -> Vec<String> {
    let repo = repo.to_lowercase();
    // one after the other, as there can be a hundred thousand of them
    let text = std::str::from_utf8(page).unwrap_or_default();
    let list = text.find("\"tree\"").map_or("", |at| &text[at..]);
    let one = |f: &str| serde_json::from_str::<Value>(&f[f.find('{')?..]).ok();
    let files = list.split_inclusive('}').filter_map(one);
    let files = files.filter(|f| f["type"] == "blob" && f["size"].as_u64() <= Some(LARGE));
    let ranked = files.filter_map(|f| {
        let path = word(&f, "path");
        Some((rank(&path, &repo)?, path))
    });
    let mut all: Vec<_> = ranked.collect();
    all.sort();
    all.truncate(TRIES);
    all.into_iter().map(|(_, path)| path).collect()
}

/// It fits where icons are, without much of it missing.
pub fn is_square(width: u32, height: u32) -> bool {
    let (short, long) = (width.min(height), width.max(height));
    short >= 16 && short * 5 >= long * 4
}

/// What Windows leaves out of a drawing, which then looks like something else.
const NOT_DRAWN: [&str; 6] = ["<style", "<text", "<mask", "<filter", "<foreignObject", "<image"];

/// How large a drawing is, if all of it can be drawn.
pub fn drawn(svg: &str) -> Option<(f32, f32)> {
    if NOT_DRAWN.iter().any(|n| svg.contains(n)) {
        return None;
    }
    let start = svg.find("<svg")?;
    let tag = &svg[start..start + svg[start..].find('>')?];
    let of = |name: &str| {
        let at = tag.find(&format!(" {name}="))? + name.len() + 2;
        let quote = tag[at..].chars().next().filter(|c| "\"'".contains(*c))?;
        tag[at + 1..].split(quote).next()
    };
    let size = |name| of(name)?.trim_end_matches("px").parse::<f32>().ok().filter(|v| *v > 0.0);
    let Some(view) = of("viewBox") else { return Some((size("width")?, size("height")?)) };
    let mut all = view.split([' ', ',']).filter(|p| !p.is_empty()).skip(2);
    let mut next = || all.next()?.parse::<f32>().ok().filter(|v| *v > 0.0);
    Some((next()?, next()?))
}

/// Something dark that's cut out can't be seen on black, so it gets a light tile.
/// The colours are blue, green, red and how solid it is, times that.
pub fn lighten(pixels: &mut [[u8; 4]]) {
    let solid: u64 = pixels.iter().map(|p| p[3] as u64).sum();
    let light: u64 = pixels.iter().map(|p| (p[0] as u64 + p[1] as u64 + p[2] as u64) / 3).sum();
    let holes = pixels.iter().filter(|p| p[3] < 128).count();
    if holes * 10 < pixels.len() || light * 4 > solid {
        return;
    }
    for p in pixels {
        let rest = (255 - p[3]) as u16 * 240 / 255;
        *p = [p[0], p[1], p[2], p[3]].map(|c| (c as u16 + rest).min(255) as u8);
        p[3] = 255;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn best(paths: &[&str]) -> Vec<String> {
        let tree: Vec<_> =
            paths.iter().map(|p| json!({ "path": p, "type": "blob", "size": 900 })).collect();
        find(json!({ "tree": tree }).to_string().as_bytes(), "harbour")
    }

    #[test]
    fn favicons_come_first() {
        let all = [
            "README.md",
            "brand/logo-wordmark.svg",
            "brand/mark.svg",
            "app/apple-icon.png",
            "apps/web/public/favicon-16x16.png",
            "apps/web/public/favicon-32x32.png",
            "node_modules/x/favicon.ico",
            "assets/harbour.ico",
            "assets/boats.png",
            "src/icons.ts",
            "src/iconic.svg",
        ];
        let want = [
            "apps/web/public/favicon-32x32.png",
            "apps/web/public/favicon-16x16.png",
            "app/apple-icon.png",
            "assets/harbour.ico",
            "brand/mark.svg",
        ];
        assert_eq!(best(&all), want);
        assert_eq!(best(&["a/b/favicon.ico", "public/favicon.ico"])[0], "public/favicon.ico");
        assert_eq!(best(&["src/main.rs"]), [""; 0]);
        assert_eq!(find(b"{\"message\":\"Not Found\"}", "x"), [""; 0]);
    }

    #[test]
    fn only_what_fits() {
        assert!(is_square(32, 32) && is_square(100, 90));
        assert!(!is_square(310, 150) && !is_square(8, 8));
        assert_eq!(drawn("<?xml?><svg width='9' viewBox=\"0 0 512 256\">"), Some((512.0, 256.0)));
        assert_eq!(drawn("<svg width=\"24px\" height=\"24\"><path/>"), Some((24.0, 24.0)));
        assert_eq!(drawn("<svg width=\"100%\" height=\"100%\">"), None);
        assert_eq!(drawn("<svg viewBox=\"0 0 0 5\">"), None);
        assert_eq!(drawn("hello"), None);
        assert_eq!(drawn("<svg viewBox=\"0 0 9 9\"><style>.a{}</style></svg>"), None);
    }

    #[test]
    fn dark_ones_get_a_tile() {
        let (black, none) = ([0, 0, 0, 255], [0; 4]);
        let mut icon = [black, none, none, black];
        lighten(&mut icon);
        assert_eq!(icon, [black, [240, 240, 240, 255], [240, 240, 240, 255], black]);
        for fine in [[[0, 90, 255, 255], none, none, none], [black; 4]] {
            let mut icon = fine;
            lighten(&mut icon);
            assert_eq!(icon, fine);
        }
    }
}
