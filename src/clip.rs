//! What was just copied, when it's a colour or a link. Anything else is nobody's
//! business and is left alone.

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
        || text.contains(char::is_whitespace) && !text.starts_with("rgb")
    {
        return None;
    }
    if let Some(hex) = text.strip_prefix('#') {
        return hex_colour(hex).map(Clip::Colour);
    }
    if let Some(inside) = text.strip_prefix("rgb") {
        return rgb(inside.trim_start_matches('a')).map(Clip::Colour);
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
