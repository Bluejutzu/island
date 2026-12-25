//! Where Genius keeps the page of a song. Its addresses are made from the artist
//! and the title, so nobody has to be asked.

/// `None` when the name can't be written the way Genius does.
pub fn page(title: &str, artist: &str) -> Option<String> {
    let (title, guests) = split(title, artist);
    let artist = slug(&names(artist, &guests).join(" and "))?;
    let title = slug(&title)?;
    let mut all = format!("{artist}-{title}-lyrics").to_lowercase();
    all[..1].make_ascii_uppercase();
    Some(format!("https://genius.com/{all}"))
}

/// The title and whoever sings it, without what players add to them.
pub fn plainly(title: &str, artist: &str) -> (String, String) {
    let (title, guests) = split(title, artist);
    (title, names(artist, &guests).into_iter().next().unwrap_or_default())
}

/// The same words in Genius' own search.
pub fn search(title: &str, artist: &str) -> String {
    let mut to = String::from("https://genius.com/search?q=");
    let (title, _) = plain(title);
    for b in format!("{artist} {title}").trim().bytes() {
        if b.is_ascii_alphanumeric() {
            to.push(b as char);
        } else {
            to.push_str(&format!("%{b:02X}"));
        }
    }
    to
}

/// A title without the artist before it, as in the names of videos, and its guests.
fn split(title: &str, artist: &str) -> (String, String) {
    let (title, guests) = plain(title);
    match title.split_once(" - ") {
        Some((who, what)) if same(who, artist) => (what.to_owned(), guests),
        _ => (title, guests),
    }
}

fn same(a: &str, b: &str) -> bool {
    let letters =
        |s: &str| s.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect::<String>();
    let (a, b) = (letters(a), letters(b));
    !a.is_empty() && b.starts_with(&a)
}

const GUESTS: [&str; 5] = ["feat. ", "feat ", "ft. ", "ft ", "with "];
const ASIDES: [&str; 10] = [
    "official", "lyric", "audio", "video", "visuali", "remaster", "version", "edit", "explicit",
    "prod",
];

/// The title without what players add to it, and the guests it named.
fn plain(title: &str) -> (String, String) {
    let mut guests = String::new();
    let mut aside = |s: &str| {
        let low = s.trim().to_lowercase();
        if let Some(g) = GUESTS.iter().find(|g| low.starts_with(*g)) {
            guests = low[g.len()..].to_owned();
            return true;
        }
        ASIDES.iter().any(|a| low.contains(a))
    };
    let mut kept = String::new();
    let mut rest = title;
    while let Some(open) = rest.find(['(', '[']) {
        let Some(close) = rest[open..].find([')', ']']).map(|c| open + c) else { break };
        kept.push_str(&rest[..open]);
        if !aside(&rest[open + 1..close]) {
            kept.push_str(&rest[open..=close]);
        }
        rest = &rest[close + 1..];
    }
    kept.push_str(rest);
    for (at, mark) in [" - ", " feat. ", " ft. "].iter().filter_map(|m| Some((kept.rfind(m)?, *m)))
    {
        if kept.is_char_boundary(at) && at < kept.len() {
            let from = if mark == " - " { at + 3 } else { at + 1 };
            if aside(&kept[from..]) {
                kept.truncate(at);
                break;
            }
        }
    }
    (kept.trim().to_owned(), guests)
}

/// Everyone the page is named after. Players list the guests too.
fn names(artist: &str, guests: &str) -> Vec<String> {
    let artist = artist.trim().trim_end_matches(" - Topic").trim_end_matches("VEVO");
    let mut list: Vec<String> = Vec::new();
    for name in artist.split([',', ';']).map(str::trim).filter(|n| !n.is_empty()) {
        // Tyler, The Creator is one person
        match list.last_mut() {
            Some(last) if name.starts_with("The ") => *last = format!("{last} {name}"),
            _ => list.push(name.to_owned()),
        }
    }
    let guest = |n: &String| guests.contains(&n.to_lowercase());
    if !list.iter().all(guest) {
        list.retain(|n| !guest(n));
    }
    list
}

fn slug(words: &str) -> Option<String> {
    let mut out = String::new();
    for c in words.chars() {
        match c {
            'a'..='z' | 'A'..='Z' | '0'..='9' => out.push(c),
            '\'' | '’' | '‘' | '.' | '"' | '“' | '”' => {}
            '&' => out.push_str(" and "),
            _ if c.is_alphabetic() => out.push_str(bare(c)?),
            _ => out.push(' '),
        }
    }
    let parts: Vec<_> = out.split_whitespace().collect();
    (!parts.is_empty()).then(|| parts.join("-"))
}

/// A letter without its accent.
fn bare(c: char) -> Option<&'static str> {
    let low = c.to_lowercase().next()?;
    [
        ("àáâãäåā", "a"),
        ("çćč", "c"),
        ("èéêëēę", "e"),
        ("ìíîïī", "i"),
        ("ñńň", "n"),
        ("òóôõöøō", "o"),
        ("ùúûüū", "u"),
        ("ýÿ", "y"),
        ("šś", "s"),
        ("žźż", "z"),
        ("ß", "ss"),
        ("æ", "ae"),
        ("œ", "oe"),
        ("ł", "l"),
        ("ğ", "g"),
    ]
    .iter()
    .find(|(all, _)| all.contains(low))
    .map(|(_, to)| *to)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_page() {
        for (title, artist, want) in [
            (
                "Where This Flower Blooms (feat. Frank Ocean)",
                "Tyler, The Creator, Frank Ocean",
                "Tyler-the-creator-where-this-flower-blooms",
            ),
            (
                "family ties (with Kendrick Lamar)",
                "Baby Keem, Kendrick Lamar",
                "Baby-keem-family-ties",
            ),
            ("Ca$ino", "Baby Keem", "Baby-keem-ca-ino"),
            (
                "Here Comes the Sun - Remastered 2009",
                "The Beatles",
                "The-beatles-here-comes-the-sun",
            ),
            ("m.A.A.d city", "Kendrick Lamar", "Kendrick-lamar-maad-city"),
            ("Don’t Stop Me Now", "Queen", "Queen-dont-stop-me-now"),
            ("Déjà Vu", "Beyoncé", "Beyonce-deja-vu"),
            ("Love & Hate", "A; B", "A-and-b-love-and-hate"),
            ("Queen – Song", "Queen", "Queen-queen-song"),
            ("Queen - Bohemian Rhapsody (Official Video)", "Queen", "Queen-bohemian-rhapsody"),
            (
                "(I Can't Get No) Satisfaction",
                "The Rolling Stones - Topic",
                "The-rolling-stones-i-cant-get-no-satisfaction",
            ),
            ("Song (feat. X", "Y", "Y-song-feat-x"),
        ] {
            let want = format!("https://genius.com/{want}-lyrics");
            assert_eq!(page(title, artist), Some(want), "{title}");
        }
    }

    #[test]
    fn other_alphabets_are_searched_for() {
        assert_eq!(page("夜に駆ける", "YOASOBI"), None);
        assert_eq!(page("Song", ""), None);
        assert_eq!(
            search("夜 (Official Video)", "A&B"),
            "https://genius.com/search?q=A%26B%20%E5%A4%9C"
        );
        assert!(search("\u{1F3A7} - x", "").is_ascii());
    }

    #[test]
    fn odd_titles_are_no_problem() {
        for t in
            ["", " - ", "((", ")(", "[]", "é (ß", "İ feat. x", " ft. ", "- - -", "(feat. ) - edit"]
        {
            for a in ["", ",", "The ", "é", "İ, x"] {
                let _ = (page(t, a), search(t, a));
            }
        }
    }
}
