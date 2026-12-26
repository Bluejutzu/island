//! What to say about an island that had to stop.

/// `left` is what it left behind: the number Windows has for it, or words of its own.
pub fn why(left: &str) -> String {
    let left = left.trim();
    let number = left.strip_prefix("0x").and_then(|n| u32::from_str_radix(n, 16).ok());
    let words = match number {
        None => return short(left),
        Some(0xC000_0374) => "Its memory got mixed up",
        Some(0xC000_0005) => "It looked for something in its memory that wasn’t there",
        Some(0xC000_00FD) => "It went round in circles until there was no room left",
        Some(0xC000_0006) => "Windows couldn’t read its file any more",
        Some(_) => "Windows had to close it",
    };
    words.into()
}

/// As much of it as fits on the island.
fn short(words: &str) -> String {
    const MOST: usize = 160;
    let words = words.lines().next().unwrap_or_default();
    let mut out: String = words.chars().take(MOST).collect();
    if out.len() < words.len() {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_the_numbers_mean() {
        assert_eq!(why("0xC0000374"), "Its memory got mixed up");
        assert_eq!(why("0xC0001234\n"), "Windows had to close it");
        assert_eq!(why("panicked at a.rs:1: no"), "panicked at a.rs:1: no");
        assert_eq!(why(&"é".repeat(500)).chars().count(), 161);
    }
}
