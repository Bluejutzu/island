//! Stars for words that not everyone wants to see in lyrics. Each letter becomes
//! one star, so the rest stays where it is and lights up when it's sung.

use std::sync::OnceLock;

use crate::setup::settings::Censor;

/// One per line, turned by 13 letters so nobody has to read them. With a `*` at
/// its end it's any word that starts like that, and with another in front any
/// that has it somewhere. Those with a `!` are fine.
const WORDS: &str = include_str!("censor.txt");

struct Words {
    exact: Vec<String>,
    starts: Vec<String>,
    within: Vec<String>,
    fine: Vec<String>,
}

fn turned(c: char) -> char {
    match c {
        'a'..='z' => ((c as u8 - b'a' + 13) % 26 + b'a') as char,
        c => c,
    }
}

fn list() -> &'static Words {
    static LIST: OnceLock<Words> = OnceLock::new();
    LIST.get_or_init(|| {
        let mut w = Words { exact: vec![], starts: vec![], within: vec![], fine: vec![] };
        for line in WORDS.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let word: String = line.chars().filter(char::is_ascii_lowercase).map(turned).collect();
            let to = match (line.starts_with('!'), line.starts_with('*'), line.ends_with('*')) {
                (true, ..) => &mut w.fine,
                (_, true, _) => &mut w.within,
                (_, _, true) => &mut w.starts,
                _ => &mut w.exact,
            };
            to.push(word);
        }
        w
    })
}

/// What someone means by a letter, such as `$` for an s.
fn meant(c: char) -> Option<char> {
    let c = c.to_lowercase().next()?;
    Some(match c {
        '$' => 's',
        '@' | 'à' | 'á' | 'â' | 'ä' => 'a',
        '0' | 'ó' | 'ö' => 'o',
        '1' | '!' | 'í' => 'i',
        '3' | 'é' | 'è' => 'e',
        'ü' | 'ú' => 'u',
        c if c.is_alphabetic() => c,
        _ => return None,
    })
}

/// Runs of three or more of the same letter are only sung for longer.
fn squeezed(word: &str, to: usize) -> String {
    let letters: Vec<char> = word.chars().collect();
    let same = |a: &char, b: &char| a == b;
    let runs = letters.chunk_by(same);
    runs.flat_map(|r| r.iter().take(if r.len() > 2 { to } else { 2 })).collect()
}

fn is_listed(word: &str) -> bool {
    let w = list();
    let has = |all: &[String], word: &str| all.iter().any(|o| o == word);
    if has(&w.fine, word) {
        return false;
    }
    // more of them, or someone's
    let ends = ["", "s", "es", "z"];
    let exact = ends.iter().any(|e| word.strip_suffix(e).is_some_and(|w2| has(&w.exact, w2)));
    exact
        || w.starts.iter().any(|s| word.starts_with(s.as_str()))
        || w.within.iter().any(|s| word.contains(s.as_str()))
}

/// Whether a word belongs behind stars.
fn is_explicit(word: &[char]) -> bool {
    let star = |i: &usize| word[*i] == '*';
    // whoever wrote it down has done half of it already
    if word.len() > 2 && word[0].is_alphabetic() && (1..word.len() - 1).any(|i| star(&i)) {
        return true;
    }
    if !word.iter().any(|c| c.is_alphabetic()) {
        return false;
    }
    // an `!` at its end is only loud
    let mut end = word.len();
    while end > 0 && word[end - 1] == '!' {
        end -= 1;
    }
    let plain: String = word[..end].iter().copied().filter_map(meant).collect();
    let long = squeezed(&plain, 1) != plain;
    is_listed(&plain)
        || long && (is_listed(&squeezed(&plain, 1)) || is_listed(&squeezed(&plain, 2)))
}

/// How many letters stay at the start and at the end.
fn kept(how: Censor, long: usize) -> (usize, usize) {
    match how {
        Censor::Off => (long, 0),
        Censor::Full => (0, 0),
        Censor::Partial => (1, 0),
        // the longer it is, the more of it stays
        Censor::Lean => match long {
            0..=2 => (1, 0),
            3..=5 => (1, 1),
            6..=7 => (2, 1),
            8..=9 => (2, 2),
            _ => (3, 2),
        },
    }
}

/// The same line with as many letters.
pub fn censored(line: &str, how: Censor) -> String {
    if how == Censor::Off {
        return line.into();
    }
    let mut letters: Vec<char> = line.chars().collect();
    let part = |c: char| c.is_alphanumeric() || matches!(c, '$' | '@' | '*' | '!' | '\'' | '’');
    let mut at = 0;
    while at < letters.len() {
        let end = (at..letters.len()).find(|i| !part(letters[*i])).unwrap_or(letters.len());
        if end == at {
            at += 1;
            continue;
        }
        let word = &mut letters[at..end];
        if is_explicit(word) {
            // what's around the word stays, such as in 'word'!
            let edge = |c: &char| matches!(c, '\'' | '’' | '!');
            let from = word.iter().take_while(|c| edge(c)).count();
            let to = word.len() - word.iter().rev().take_while(|c| edge(c)).count();
            // and so does the end of someone's
            let to = match (from..to).rev().find(|i| matches!(word[*i], '\'' | '’')) {
                Some(i) if i > from + 1 && to - i <= 3 => i,
                _ => to,
            };
            let (first, last) = kept(how, to - from);
            word[from + first..to - last].fill('*');
        }
        at = end;
    }
    letters.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words here are turned as well.
    fn check(line: &str, how: Censor) -> String {
        censored(&turn(line), how)
    }

    fn turn(line: &str) -> String {
        let one = |c: char| {
            let t = turned(c.to_ascii_lowercase());
            if c.is_uppercase() { t.to_ascii_uppercase() } else { t }
        };
        line.chars().map(one).collect()
    }

    #[test]
    fn each_way_keeps_its_letters() {
        let line = "Jung gur shpx, Fuvggl!";
        assert_eq!(check(line, Censor::Off), turn(line));
        assert_eq!(check(line, Censor::Full), "What the ****, ******!");
        assert_eq!(check(line, Censor::Partial), "What the f***, S*****!");
        assert_eq!(check(line, Censor::Lean), "What the f**k, Sh***y!");
        // longer ones keep more
        assert_eq!(check("zbgureshpxre", Censor::Lean), "mot*******er");
    }

    #[test]
    fn it_finds_them_however_they_are_written() {
        for word in [
            "SHPX",
            "shpxva'",
            "shhhhpx",
            "$uvg",
            "ovgpu’f",
            "ohyyfuvg",
            "nffubyr",
            "nffrf",
            "s**x",
            "avttnf",
            "avttnnn",
            "ovgpurf",
        ] {
            let shown = check(word, Censor::Full);
            assert!(!shown.contains(|c: char| c.is_alphabetic() && c != 's'), "{shown}");
        }
        assert_eq!(check("ovgpu’f", Censor::Full), "*****’s");
        assert_eq!(check("(nff-xvpxre)", Censor::Full), "(***-kicker)");
    }

    #[test]
    fn what_only_looks_alike_stays() {
        let line = "Assistants pass the class, a cocktail in Scunthorpe, Dickens and shiitake, \
                    snigger, grass, peacock, hello, 5 * 3 = 15, wow!!! 100 ♪ Yeah*";
        for how in [Censor::Full, Censor::Partial, Censor::Lean] {
            assert_eq!(censored(line, how), line.to_owned());
        }
    }

    #[test]
    fn nothing_moves() {
        for line in ["(Shpx) é $uvg ’gvy ovgpurf qvr", "nff", "", "♪ — *"] {
            let line = turn(line);
            for how in [Censor::Full, Censor::Partial, Censor::Lean] {
                assert_eq!(censored(&line, how).chars().count(), line.chars().count());
            }
        }
    }
}
