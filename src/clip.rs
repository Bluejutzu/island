//! What was just copied, when it's a colour or a link. Anything else is nobody's
//! business and is left alone. And how colours are written.

#[derive(Clone, Debug, PartialEq)]
pub enum Clip {
    Colour([u8; 3]),
    /// The site, and all of the link.
    Link(String, String),
}

pub fn read(text: &str) -> Option<Clip> {
    let text = text.trim();
    if text.is_empty()
        || text.len() > 2000
        || text.contains(char::is_whitespace)
            && !text.starts_with("rgb")
            && !text.starts_with("hsl")
    {
        return None;
    }
    if let Some(hex) = text.strip_prefix('#') {
        return hex_colour(hex).map(Clip::Colour);
    }
    if let Some(inside) = text.strip_prefix("rgb") {
        return rgb(inside.trim_start_matches('a')).map(Clip::Colour);
    }
    if let Some(inside) = text.strip_prefix("hsl") {
        return hsl(inside.trim_start_matches('a')).map(Clip::Colour);
    }
    let rest = text.strip_prefix("https://").or(text.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?;
    // what comes before an @ is a name or a password, which must not be shown
    let host = host.rsplit('@').next()?.trim_start_matches("www.");
    let name = host.split(':').next()?;
    let fine = name.contains('.') || name == "localhost";
    let shown = |c: char| c.is_alphanumeric() || ".-:_".contains(c);
    (fine && host.chars().all(shown)).then(|| Clip::Link(host.into(), text.into()))
}

/// `f80`, `f80c`, `ff8800` or `ff8800cc`.
fn hex_colour(hex: &str) -> Option<[u8; 3]> {
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let part = |i: usize| match hex.len() {
        3 | 4 => u8::from_str_radix(&hex[i..=i], 16).ok().map(|v| v * 17),
        6 | 8 => u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok(),
        _ => None,
    };
    Some([part(0)?, part(1)?, part(2)?])
}

/// `(255, 136, 0)`, `(255 136 0 / 50%)`.
fn rgb(text: &str) -> Option<[u8; 3]> {
    let inside = text.strip_prefix('(')?.strip_suffix(')')?;
    let mut parts = inside.split([',', ' ', '/']).filter(|p| !p.is_empty());
    let mut next = || parts.next()?.parse::<f32>().ok().filter(|v| (0.0..=255.0).contains(v));
    Some([next()? as u8, next()? as u8, next()? as u8])
}

/// `(32, 100%, 50%)`, `(32deg 100% 50% / 50%)`.
fn hsl(text: &str) -> Option<[u8; 3]> {
    let inside = text.strip_prefix('(')?.strip_suffix(')')?;
    let mut parts = inside.split([',', ' ', '/']).filter(|p| !p.is_empty());
    let hue: f32 = parts.next()?.trim_end_matches("deg").parse().ok()?;
    let mut part = || parts.next()?.strip_suffix('%')?.parse().ok();
    let (full, light): (f32, f32) = (part()?, part()?);
    let fits = hue.is_finite() && [full, light].iter().all(|v| (0.0..=100.0).contains(v));
    let (full, light) = (full / 100.0, light / 100.0);
    let reach = full * light.min(1.0 - light);
    let one = |n: f32| {
        let k = (n + hue.rem_euclid(360.0) / 30.0) % 12.0;
        let v = light - reach * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (v * 255.0).round() as u8
    };
    fits.then(|| [one(0.0), one(8.0), one(4.0)])
}

/// `#FF8800`
pub fn hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// `hsl(32, 100%, 50%)`
pub fn hsl_code(c: [u8; 3]) -> String {
    let [r, g, b] = c.map(|v| v as f32 / 255.0);
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let (light, apart) = ((most + least) / 2.0, most - least);
    let full = if apart == 0.0 { 0.0 } else { apart / (1.0 - (2.0 * light - 1.0).abs()) };
    let hue = match () {
        _ if apart == 0.0 => 0.0,
        _ if most == r => (g - b) / apart,
        _ if most == g => (b - r) / apart + 2.0,
        _ => (r - g) / apart + 4.0,
    };
    let hue = (hue * 60.0).rem_euclid(360.0).round() % 360.0;
    format!("hsl({hue:.0}, {:.0}%, {:.0}%)", full * 100.0, light * 100.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours() {
        for text in ["#ff8800", "#F80", " #ff8800cc\n", "rgb(255, 136, 0)", "rgba(255 136 0 / 50%)"]
        {
            assert_eq!(read(text), Some(Clip::Colour([255, 136, 0])), "{text}");
        }
        for text in ["#12", "#1234567", "#gggggg", "#élan", "rgb(300, 0, 0)", "rgb(1,2)", "rgb"] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn colours_by_hue() {
        for (c, code) in [
            ([255, 136, 0], "hsl(32, 100%, 50%)"),
            ([0, 0, 0], "hsl(0, 0%, 0%)"),
            ([255, 255, 255], "hsl(0, 0%, 100%)"),
            ([51, 102, 153], "hsl(210, 50%, 40%)"),
            ([255, 0, 1], "hsl(0, 100%, 50%)"),
        ] {
            assert_eq!(hsl_code(c), code);
            let Some(Clip::Colour(back)) = read(code) else { panic!("{code}") };
            assert!(c.iter().zip(back).all(|(a, b)| a.abs_diff(b) < 4), "{code}: {back:?}");
        }
        assert_eq!(read("hsla(210deg 50% 40% / 0.5)"), Some(Clip::Colour([51, 102, 153])));
        for text in ["hsl(1, 2, 3)", "hsl(1, 200%, 3%)", "hsl", "hsl(a, 1%, 1%)"] {
            assert_eq!(read(text), None, "{text}");
        }
        assert_eq!(hex([255, 136, 0]), "#FF8800");
    }

    #[test]
    fn links() {
        let host = |t: &str| match read(t) {
            Some(Clip::Link(host, all)) if all == t => host,
            _ => String::new(),
        };
        assert_eq!(host("https://www.example.com/a?b=c"), "example.com");
        assert_eq!(host("http://localhost:3000"), "localhost:3000");
        assert_eq!(host("https://me:secret@example.com/"), "example.com");
        for text in ["hello", "https://", "https://a b.com", "ftp://example.com", "hunter2", ""] {
            assert_eq!(host(text), "", "{text}");
        }
    }
}
