//! What people write on GitHub, taken apart into pieces that are easy to draw: headings,
//! lists, code and the like, without any of the signs in between.

use crate::github::{Person, Run};

/// Letters of one text that are read. The rest of it is on GitHub.
const LETTERS: usize = 8000;
/// Longer ones are drawn as several, so nothing out of sight has to be.
const PIECE: usize = 1200;
/// How far away the other end of something in between stars may be.
const NEAR: usize = 400;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    Title,
    Head,
    #[default]
    Text,
    /// How deep in the list, with its number or a dot in `mark`.
    Point(u8),
    Quote,
    Code,
    /// Something to know at a glance, and how that went.
    Fact(Run),
    /// Between two things people wrote.
    Rule,
    /// Who wrote what's next, and when.
    Who,
}

/// Letters are counted as Windows does, which is by UTF-16.
type Part = (u32, u32);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    pub shape: Shape,
    pub text: String,
    pub mark: String,
    pub bold: Vec<Part>,
    pub code: Vec<Part>,
    pub by: Person,
    pub at: i64,
    /// The island says it, in its language.
    pub ours: bool,
}

impl Block {
    pub fn new(shape: Shape, text: &str) -> Self {
        Self { shape, text: text.into(), ..Self::default() }
    }

    pub fn ours(shape: Shape, text: &str) -> Self {
        Self { ours: true, ..Self::new(shape, text) }
    }
}

impl Shape {
    /// How far it stays away from what's above it.
    pub fn below(self, before: Self) -> f32 {
        match (before, self) {
            (Self::Point(_), Self::Point(_)) | (Self::Title, _) => 4.0,
            (Self::Fact(_), Self::Fact(_)) | (Self::Who, _) => 5.0,
            (Self::Rule, _) | (_, Self::Rule) => 11.0,
            (_, Self::Head) => 14.0,
            _ => 8.0,
        }
    }

    /// How far its words are from the left.
    pub fn inset(self) -> f32 {
        match self {
            Self::Point(deep) => 16.0 + 14.0 * deep as f32,
            Self::Quote => 12.0,
            Self::Code => 10.0,
            Self::Fact(_) => 20.0,
            Self::Who => 28.0,
            _ => 0.0,
        }
    }
}

/// The pieces of a text, in their order.
pub fn read(text: &str) -> Vec<Block> {
    let whole = text.chars().nth(LETTERS).is_none();
    let text: String = text.chars().take(LETTERS).filter(|c| *c != '\r').collect();
    let text = plain(&text);
    let mut all = Vec::new();
    let mut lines = text.lines();
    // what goes on in the next line
    let mut open: Option<(Shape, String, String)> = None;
    while let Some(line) = lines.next() {
        let (words, deep) = (line.trim(), line.len() - line.trim_start().len());
        if let Some(fence) = ["```", "~~~"].into_iter().find(|f| words.starts_with(f)) {
            close(&mut open, &mut all);
            let code: Vec<_> =
                lines.by_ref().take_while(|l| !l.trim().starts_with(fence)).collect();
            let code = code.join("\n").replace('\t', "    ");
            pieces(&code).for_each(|p| all.push(Block::new(Shape::Code, p)));
            continue;
        }
        if words.is_empty() {
            close(&mut open, &mut all);
            continue;
        }
        let (shape, mark, words) = shape(words, deep);
        // the line below the head of a table
        if shape == Shape::Text && words.is_empty() {
            continue;
        }
        let goes_on = open.as_ref().is_some_and(|(before, ..)| match shape {
            Shape::Text => !matches!(before, Shape::Head | Shape::Rule),
            Shape::Quote => *before == Shape::Quote,
            _ => false,
        });
        match &mut open {
            Some((_, _, text)) if goes_on => {
                text.push('\n');
                text.push_str(&words);
            }
            _ => {
                close(&mut open, &mut all);
                open = Some((shape, mark, words));
            }
        }
    }
    close(&mut open, &mut all);
    if !whole {
        all.push(Block::ours(Shape::Text, "The rest is on GitHub"));
    }
    all
}

/// Closes what went on until here.
fn close(open: &mut Option<(Shape, String, String)>, all: &mut Vec<Block>) {
    let Some((shape, mark, words)) = open.take() else { return };
    if shape == Shape::Rule {
        return all.push(Block::new(shape, ""));
    }
    for (i, piece) in pieces(&words).enumerate() {
        let mut b = inline(piece);
        b.shape = shape;
        if i == 0 {
            b.mark.clone_from(&mark);
        }
        if !b.text.trim().is_empty() {
            all.push(b);
        }
    }
}

/// Parts of it that aren't too long.
fn pieces(text: &str) -> impl Iterator<Item = &str> {
    let mut rest = text;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let end = rest.char_indices().nth(PIECE).map_or(rest.len(), |(i, _)| i);
        let cut = match rest[..end].rfind(['\n', ' ']) {
            Some(i) if end < rest.len() && i > 0 => i,
            _ => end,
        };
        let (piece, after) = rest.split_at(cut);
        rest = after.strip_prefix(['\n', ' ']).unwrap_or(after);
        Some(piece)
    })
}

/// What a line is, going by how it starts.
fn shape(line: &str, deep: usize) -> (Shape, String, String) {
    let is = |shape, mark: &str, words: &str| (shape, mark.to_owned(), words.trim().to_owned());
    let hashes = line.len() - line.trim_start_matches('#').len();
    if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
        return is(Shape::Head, "", line[hashes..].trim_end_matches('#'));
    }
    let bare: String = line.chars().filter(|c| *c != ' ').collect();
    let one = |c: char| bare.len() > 2 && bare.chars().all(|b| b == c);
    if one('-') || one('*') || one('_') {
        return is(Shape::Rule, "", "");
    }
    if let Some(rest) = line.strip_prefix('>') {
        return is(Shape::Quote, "", rest.trim_start_matches(['>', ' ']));
    }
    let point = Shape::Point((deep / 2).min(3) as u8);
    if let Some(rest) = ["- ", "* ", "+ "].into_iter().find_map(|m| line.strip_prefix(m)) {
        let rest = rest.trim_start();
        return match rest.get(..4).map(str::to_ascii_lowercase).as_deref() {
            Some("[ ] ") => is(point, "☐", &rest[4..]),
            Some("[x] ") => is(point, "☑", &rest[4..]),
            _ => is(point, "•", rest),
        };
    }
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if (1..=3).contains(&digits)
        && let Some(rest) = line[digits..].strip_prefix(". ")
    {
        return is(point, &format!("{}.", &line[..digits]), rest);
    }
    if line.starts_with('|') {
        let cells = line.split('|').map(str::trim).filter(|c| !c.is_empty());
        let cells: Vec<_> = cells.filter(|c| !c.chars().all(|c| "-: ".contains(c))).collect();
        return is(Shape::Text, "", &cells.join(" · "));
    }
    is(Shape::Text, "", line)
}

/// Without notes nobody is meant to see, and without tags.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if let Some(note) = rest.strip_prefix("<!--") {
            rest = note.find("-->").map_or("", |end| &note[end + 3..]);
            continue;
        }
        let is_tag = rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/');
        let end = rest.char_indices().take(NEAR).find(|(_, c)| *c == '>').map(|(i, _)| i);
        match end.filter(|_| is_tag) {
            Some(end) => {
                let tag = rest[1..end].to_ascii_lowercase();
                // an address in there is all there is to see
                if tag.starts_with("http") {
                    out.push_str(&rest[1..end]);
                } else if tag.starts_with("br") || tag.starts_with("/p") || tag == "/summary" {
                    out.push('\n');
                }
                rest = &rest[end + 1..];
            }
            None => {
                out.push('<');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    for (sign, is) in
        [("&lt;", "<"), ("&gt;", ">"), ("&nbsp;", " "), ("&quot;", "\""), ("&amp;", "&")]
    {
        out = out.replace(sign, is);
    }
    out
}

/// Links, stars and the like within a line.
fn inline(text: &str) -> Block {
    let c: Vec<char> = text.chars().collect();
    let mut b = Block::default();
    let mut at = 0;
    let mut length = 0u32;
    let (mut bold, mut ends) = (None, Vec::new());
    let find = |from: usize, what: &[char]| {
        let to = c.len().min(from + NEAR);
        (from..to).find(|i| c[*i..].starts_with(what))
    };
    let put = |b: &mut Block, one: char, length: &mut u32| {
        b.text.push(one);
        *length += one.len_utf16() as u32;
    };
    while at < c.len() {
        let next = c.get(at + 1).copied().unwrap_or(' ');
        let before = if at == 0 { ' ' } else { c[at - 1] };
        match c[at] {
            '\\' if next.is_ascii_punctuation() => {
                put(&mut b, next, &mut length);
                at += 2;
                continue;
            }
            '`' => {
                let many = c[at..].iter().take_while(|c| **c == '`').count();
                let sign = vec!['`'; many];
                if let Some(end) = find(at + many, &sign) {
                    let from = length;
                    c[at + many..end].iter().for_each(|one| put(&mut b, *one, &mut length));
                    b.code.push((from, length));
                    at = end + many;
                    continue;
                }
            }
            '!' if next == '[' => {
                // a picture, of which there's only its name
                at += 1;
                continue;
            }
            '[' => {
                let end = find(at + 1, &[']', '(']);
                if let Some((middle, end)) = end.and_then(|m| Some((m, find(m + 2, &[')'])?))) {
                    // what's in there may have stars as well
                    ends.push((middle, end + 1));
                    at += 1;
                    continue;
                }
            }
            '*' | '_' if next == c[at] => {
                match bold.take() {
                    Some(from) => b.bold.push((from, length)),
                    None if find(at + 2, &[next, next]).is_some() => bold = Some(length),
                    None => {
                        put(&mut b, next, &mut length);
                        put(&mut b, next, &mut length);
                    }
                }
                at += 2;
                continue;
            }
            // these only lean, which is left out, but stay in the middle of a name
            sign @ ('*' | '_') => {
                let opens = !next.is_whitespace() && !before.is_alphanumeric();
                let closes = !before.is_whitespace() && !next.is_alphanumeric();
                if opens && find(at + 1, &[sign]).is_some() || closes && ends.contains(&(at, 0)) {
                    if let Some(end) = find(at + 1, &[sign]).filter(|_| opens) {
                        ends.push((end, 0));
                    }
                    at += 1;
                    continue;
                }
            }
            _ => {}
        }
        if let Some((_, to)) = ends.iter().find(|(m, to)| *m == at && *to > 0) {
            at = *to;
            continue;
        }
        put(&mut b, c[at], &mut length);
        at += 1;
    }
    if let Some(from) = bold {
        b.bold.push((from, length));
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(text: &str) -> Vec<(Shape, String)> {
        read(text).into_iter().map(|b| (b.shape, b.text)).collect()
    }

    #[test]
    fn finds_what_is_what() {
        let text = "# The tide\n\nIt comes\nand goes.\n\n- one\n  - [x] two\n1. three\n\n> said\n> so\n\n\
                    ```rust\nfn tide() {}\n```\n---\n| a | b |\n|---|:-:|\n| c | d |";
        let is = |s, t: &str| (s, t.to_owned());
        assert_eq!(
            texts(text),
            [
                is(Shape::Head, "The tide"),
                is(Shape::Text, "It comes\nand goes."),
                is(Shape::Point(0), "one"),
                is(Shape::Point(1), "two"),
                is(Shape::Point(0), "three"),
                is(Shape::Quote, "said\nso"),
                is(Shape::Code, "fn tide() {}"),
                is(Shape::Rule, ""),
                is(Shape::Text, "a · b\nc · d"),
            ]
        );
        let marks: Vec<_> =
            read(text).into_iter().map(|b| b.mark).filter(|m| !m.is_empty()).collect();
        assert_eq!(marks, ["•", "☑", "1."]);
    }

    #[test]
    fn leaves_out_the_signs() {
        let one = |t: &str| read(t).remove(0);
        let b = one("**Look** at `a_b` in [the *harbour*](https://github.com/a/b), 2 * 3 * 4");
        assert_eq!(b.text, "Look at a_b in the harbour, 2 * 3 * 4");
        assert_eq!((b.bold, b.code), (vec![(0, 4)], vec![(8, 11)]));
        assert_eq!(one("some_long_name and _this_").text, "some_long_name and this");
        assert_eq!(one("![A lamp](https://x.y/z.png) \\*so\\*").text, "A lamp *so*");
        assert_eq!(one("a <b>c</b> <!-- no\none --> &lt;d> 1 < 2").text, "a c  <d> 1 < 2");
        // letters above the first 65536 count twice for Windows
        assert_eq!(one("🌊 **x**").bold, [(3, 4)]);
        assert_eq!(read(""), []);
        assert_eq!(read("<!-- only a note"), []);
    }

    #[test]
    fn strange_texts_are_no_trouble() {
        for one in ["*", "_a", "[", "`", "**", "<", "![", "\\", "[](", "> ", "- ", "|", "🌊*"] {
            let all = read(&one.repeat(20_000));
            let letters: usize = all.iter().map(|b| b.text.chars().count()).sum();
            assert!(letters <= LETTERS + 40, "{one}");
            assert!(all.iter().all(|b| b.text.chars().count() <= PIECE + 1), "{one}");
        }
    }
}
