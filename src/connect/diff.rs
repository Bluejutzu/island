//! What changed in a file: its lines, the words that are different in them, and the
//! colours of all that. Also the files of a change as a small tree.

use std::collections::BTreeMap;
use std::ops::Range;
use std::sync::{Arc, OnceLock};

use crate::music::song::Colour;
use crate::setup::settings::Dye;

/// Letters of a line that are kept. Whatever is longer was made by a program.
const LONG: usize = 1000;
/// Lines and letters of one file that are read. The rest of it is on GitHub.
const ROWS: usize = 4000;
const LETTERS: usize = 400_000;
/// Folders in folders in the tree. Below that a file has the rest of them in its name.
const DEEP: usize = 8;
/// What a tab is as wide as.
const TAB: usize = 4;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    /// It was there before.
    #[default]
    Same,
    New,
    Gone,
    /// Stands for this many lines that nothing changed in.
    Skip,
    /// Not code but what someone wrote about it.
    Words,
    /// There's more of it than anyone reads here.
    Rest,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Plain,
    Comment,
    Text,
    Number,
    /// One the language has itself, such as `if`.
    Word,
    /// What's called, and what something is.
    Call,
    Kind,
    Sign,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Row {
    pub side: Side,
    /// Which line it is, or how many of them for a `Skip`.
    pub number: usize,
    pub text: Vec<char>,
    /// The letters that are different from the line it took the place of.
    pub marked: Range<usize>,
    /// Where each colour starts.
    pub tokens: Vec<(usize, Token)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fate {
    #[default]
    Changed,
    Added,
    Removed,
    Renamed,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct File {
    /// With all its folders.
    pub name: String,
    pub fate: Fate,
    /// How many lines are new and gone.
    pub lines: (u64, u64),
    /// As it came, as only the one that's looked at is taken apart.
    pub patch: String,
    /// What to say if there is none.
    pub empty: &'static str,
    /// It's no file, but what someone wrote about the change.
    pub words: bool,
    /// Its lines, if there was time to take it apart before anyone looks.
    pub ready: OnceLock<Arc<Vec<Row>>>,
}

impl File {
    /// Its name, and the folders it's in.
    pub fn split(&self) -> (&str, &str) {
        self.name.rsplit_once('/').map_or((&self.name, ""), |(at, name)| (name, at))
    }

    /// What someone wrote.
    pub fn about(name: &str, text: &str) -> Self {
        Self { name: name.into(), patch: text.trim().into(), words: true, ..Self::default() }
    }

    /// Its lines, at once if they are ready.
    pub fn open(&self) -> Arc<Vec<Row>> {
        self.ready.get().cloned().unwrap_or_else(|| Arc::new(self.rows()))
    }

    /// As many of its lines as anyone reads here.
    fn rows(&self) -> Vec<Row> {
        if !self.words {
            return read(&self.patch, &self.name);
        }
        let row = |l: &str| Row { side: Side::Words, text: clean(l), ..Row::default() };
        let mut rows = Vec::new();
        let mut letters = 0;
        for line in self.patch.lines() {
            if is_much(&mut rows, letters) {
                break;
            }
            rows.push(row(line));
            letters += rows.last().map_or(0, |r| r.text.len());
        }
        rows
    }
}

/// How many letters the largest number of a line has.
pub fn digits(rows: &[Row]) -> usize {
    let numbers = rows.iter().filter(|r| r.side != Side::Skip).map(|r| r.number);
    numbers.max().unwrap_or(0).max(10).ilog10() as usize + 1
}

/// Says so in a last row once there's too much.
fn is_much(rows: &mut Vec<Row>, letters: usize) -> bool {
    let much = rows.len() >= ROWS || letters >= LETTERS;
    if much {
        rows.push(Row { side: Side::Rest, ..Row::default() });
    }
    much
}

/// Letters as they can be drawn. Those that turn others around could make code look
/// like something else, so they show.
fn clean(line: &str) -> Vec<char> {
    let mut out = Vec::new();
    for c in line.chars() {
        match c {
            _ if out.len() >= LONG => {
                out.push('…');
                break;
            }
            '\t' => out.resize(out.len() + TAB - out.len() % TAB, ' '),
            '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => out.push('\u{fffd}'),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// Where a part starts, before and after, out of `@@ -10,6 +10,7 @@`.
fn part(line: &str) -> Option<(usize, usize)> {
    let mut words = line.strip_prefix("@@ -")?.split(' ');
    let start = |w: &str| -> Option<usize> {
        let (at, many) = w.split_once(',').unwrap_or((w, "1"));
        // without any lines it's the one before
        Some(at.parse::<u32>().ok()? as usize + (many == "0") as usize)
    };
    Some((start(words.next()?)?, start(words.next()?.strip_prefix('+')?)?))
}

/// The lines of a patch, as GitHub has it for each file.
pub fn read(patch: &str, name: &str) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    let (mut old, mut new) = (1, 1);
    let speech = Speech::of(name);
    // a comment over many lines goes on before and after the change
    let mut open = [false; 2];
    let mut letters = 0;
    for line in patch.lines() {
        if is_much(&mut rows, letters) {
            break;
        }
        if let Some((o, n)) = part(line) {
            if n > new {
                rows.push(Row { side: Side::Skip, number: n - new, ..Row::default() });
            }
            (old, new, open) = (o, n, [false; 2]);
            continue;
        }
        let (side, text) = match line.as_bytes().first() {
            Some(b'+') => (Side::New, &line[1..]),
            Some(b'-') => (Side::Gone, &line[1..]),
            Some(b' ') => (Side::Same, &line[1..]),
            None => (Side::Same, ""),
            // about the end of the file
            Some(_) => continue,
        };
        let number = if side == Side::Gone { old } else { new };
        old += (side != Side::New) as usize;
        new += (side != Side::Gone) as usize;
        let text = clean(text);
        letters += text.len();
        let tokens = speech.tokens(&text, &mut open[(side == Side::Gone) as usize]);
        if side == Side::Same {
            open[1] = open[0];
        }
        rows.push(Row { side, number, text, tokens, ..Row::default() });
    }
    mark(&mut rows);
    rows
}

/// Finds what's different in lines that took the place of as many others.
fn mark(rows: &mut [Row]) {
    let mut i = 0;
    while i < rows.len() {
        let run = |from: usize, side| rows[from..].iter().take_while(|r| r.side == side).count();
        let gone = run(i, Side::Gone);
        let new = run(i + gone, Side::New);
        if gone == new {
            for at in i..i + gone {
                if let Some([a, b]) = differs(&rows[at].text, &rows[at + gone].text) {
                    (rows[at].marked, rows[at + gone].marked) = (a, b);
                }
            }
        }
        i += (gone + new).max(1);
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The letters between what two lines have in common, if that's enough. Whole words only.
fn differs(a: &[char], b: &[char]) -> Option<[Range<usize>; 2]> {
    let inside = |all: &[char], at: usize| {
        at > 0 && at < all.len() && is_word(all[at - 1]) && is_word(all[at])
    };
    let mut from = a.iter().zip(b).take_while(|(a, b)| a == b).count();
    while inside(a, from) || inside(b, from) {
        from -= 1;
    }
    let (a_rest, b_rest) = (&a[from..], &b[from..]);
    let mut end = a_rest.iter().rev().zip(b_rest.iter().rev()).take_while(|(a, b)| a == b).count();
    while end > 0 && (inside(a, a.len() - end) || inside(b, b.len() - end)) {
        end -= 1;
    }
    let solid = |all: &[char]| all.iter().filter(|c| !c.is_whitespace()).count();
    let kept = solid(&a[..from]) + solid(&a[a.len() - end..]);
    let enough = kept * 3 >= solid(a).max(solid(b));
    enough.then(|| [from..a.len() - end, from..b.len() - end])
}

/// What's known of a language: enough to tell its words from comments.
#[derive(Clone, Copy, Default)]
struct Speech {
    /// It's code, so words can have a colour.
    code: bool,
    line: &'static str,
    block: Option<(&'static str, &'static str)>,
    quotes: &'static str,
}

/// Those most languages have.
#[rustfmt::skip]
const WORDS: &[&str] = &[
    "abstract", "as", "async", "await", "break", "case", "catch", "class", "const", "continue",
    "crate", "def", "default", "defer", "delete", "do", "elif", "else", "end", "enum", "except",
    "export", "extends", "extern", "final", "finally", "fn", "for", "foreach", "from", "func",
    "function", "go", "if", "impl", "implements", "import", "in", "instanceof", "interface", "is",
    "lambda", "let", "local", "loop", "match", "mod", "move", "mut", "namespace", "new", "not",
    "or", "and", "override", "package", "param", "pass", "private", "protected", "pub", "public",
    "raise", "readonly", "ref", "return", "select", "self", "static", "struct", "super", "switch",
    "then", "this", "throw", "trait", "try", "type", "typeof", "unsafe", "use", "using", "var",
    "void", "where", "while", "with", "yield",
];
const VALUES: &[&str] =
    &["true", "false", "null", "nil", "None", "True", "False", "undefined", "NULL"];

impl Speech {
    fn of(name: &str) -> Self {
        let file = name.rsplit('/').next().unwrap_or(name).to_lowercase();
        let kind = file.rsplit('.').next().unwrap_or_default();
        let slashes = Self { code: true, line: "//", block: Some(("/*", "*/")), quotes: "\"'`" };
        match kind {
            // a single one is mostly a lifetime there
            "rs" => Self { quotes: "\"", ..slashes },
            "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "c" | "h" | "cc" | "cpp" | "hpp"
            | "cs" | "java" | "go" | "swift" | "kt" | "kts" | "dart" | "zig" | "php" | "scala"
            | "json" | "jsonc" | "glsl" | "hlsl" | "wgsl" | "gradle" | "proto" | "scss"
            | "less" => slashes,
            "css" => Self { line: "", ..slashes },
            "py" | "sh" | "bash" | "zsh" | "rb" | "toml" | "yml" | "yaml" | "ps1" | "psm1"
            | "r" | "pl" | "ex" | "exs" | "nix" | "tf" | "cmake" | "dockerfile" | "makefile" => {
                Self { line: "#", block: None, quotes: "\"'", ..slashes }
            }
            "lua" | "luau" | "sql" | "hs" | "elm" => {
                Self { line: "--", block: None, quotes: "\"'", ..slashes }
            }
            "html" | "xml" | "svg" | "vue" | "svelte" | "astro" | "xaml" => {
                Self { code: false, line: "", block: Some(("<!--", "-->")), quotes: "\"" }
            }
            _ => Self::default(),
        }
    }

    /// Where each colour starts. `open` while a comment goes on in the next line.
    fn tokens(self, text: &[char], open: &mut bool) -> Vec<(usize, Token)> {
        let mut all: Vec<(usize, Token)> = Vec::new();
        if !self.code && self.block.is_none() {
            return all;
        }
        let starts = |at: usize, what: &str| {
            !what.is_empty() && what.chars().enumerate().all(|(i, c)| text.get(at + i) == Some(&c))
        };
        let mut at = 0;
        while at < text.len() {
            let (from, c) = (at, text[at]);
            let token = if let Some((begins, ends)) = self.block
                && (*open || starts(at, begins))
            {
                let first = if *open { at } else { at + begins.len() };
                let end = (first..text.len()).find(|i| starts(*i, ends));
                *open = end.is_none();
                at = end.map_or(text.len(), |e| e + ends.len());
                Token::Comment
            } else if starts(at, self.line) && (self.line != "#" || at == 0 || text[at - 1] == ' ')
            {
                at = text.len();
                Token::Comment
            } else if self.quotes.contains(c) {
                match closes(text, at) {
                    Some(end) => {
                        at = end;
                        Token::Text
                    }
                    // it goes on in other lines, and nobody knows in which
                    None => {
                        at += 1;
                        Token::Sign
                    }
                }
            } else if is_word(c) {
                let number = c.is_ascii_digit();
                let goes = |c: &char| is_word(*c) || number && *c == '.';
                at += text[at..].iter().take_while(|c| goes(c)).count();
                if self.code { word(text, from, at) } else { Token::Plain }
            } else {
                at += 1;
                if c.is_whitespace() || !self.code { Token::Plain } else { Token::Sign }
            };
            if all.last().is_none_or(|(_, t)| *t != token) {
                all.push((from, token));
            }
        }
        all
    }
}

/// Where something in quotes ends, if it does in this line.
fn closes(text: &[char], from: usize) -> Option<usize> {
    let mut at = from + 1;
    while let Some(c) = text.get(at) {
        match c {
            '\\' => at += 2,
            c if *c == text[from] => return Some(at + 1),
            _ => at += 1,
        }
    }
    None
}

fn word(text: &[char], from: usize, to: usize) -> Token {
    let own: String = text[from..to].iter().collect();
    let first = text[from];
    match own.as_str() {
        _ if first.is_ascii_digit() => Token::Number,
        w if VALUES.contains(&w) => Token::Number,
        w if WORDS.contains(&w) => Token::Word,
        // also what Rust calls with a !
        _ if matches!(text[to..], ['(', ..] | ['!', '(', ..]) => Token::Call,
        _ if first.is_uppercase() && own.contains(|c: char| c.is_lowercase()) => Token::Kind,
        _ => Token::Plain,
    }
}

/// How many places a letter takes, as those of some scripts are as wide as two.
pub fn wide(c: char) -> usize {
    1 + matches!(c, '\u{1100}'..='\u{115f}' | '\u{2e80}'..='\u{a4cf}' | '\u{ac00}'..='\u{d7a3}'
        | '\u{f900}'..='\u{faff}' | '\u{fe30}'..='\u{fe6f}' | '\u{ff00}'..='\u{ff60}'
        | '\u{1f300}'..='\u{1faff}' | '\u{20000}'..='\u{3fffd}') as usize
}

/// A row, or as much of it as fits next to each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub row: usize,
    pub from: usize,
    pub to: usize,
}

/// Breaks rows that are longer than this many places.
pub fn cuts(rows: &[Row], places: usize) -> Vec<Cut> {
    let places = places.max(8);
    let mut all = Vec::with_capacity(rows.len());
    for (row, r) in rows.iter().enumerate() {
        let mut from = 0;
        loop {
            let mut taken = 0;
            let fits = r.text[from..].iter().take_while(|c| {
                taken += wide(**c);
                taken <= places
            });
            let mut to = from + fits.count();
            if to < r.text.len() {
                // between two words, unless that leaves half of it empty
                let gap = r.text[from..to].iter().rposition(|c| *c == ' ');
                to = gap.filter(|g| *g > places / 2).map_or(to, |g| from + g + 1);
            }
            all.push(Cut { row, from, to });
            from = to;
            if from >= r.text.len() {
                break;
            }
        }
    }
    all
}

/// A line of the tree: a folder, or one of the files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leaf {
    pub deep: usize,
    pub name: String,
    pub file: Option<usize>,
}

/// The files in their folders. A folder with nothing but another one is a single line.
pub fn tree(files: &[File]) -> Vec<Leaf> {
    let mut all = Vec::new();
    let words = files.iter().enumerate().filter(|(_, f)| f.words);
    all.extend(words.map(|(i, f)| Leaf { deep: 0, name: f.name.clone(), file: Some(i) }));
    let names = files.iter().enumerate().filter(|(_, f)| !f.words);
    grow(names.map(|(i, f)| (f.name.as_str(), i)).collect(), 0, &mut all);
    all
}

fn grow(mut names: Vec<(&str, usize)>, deep: usize, all: &mut Vec<Leaf>) {
    names.sort_unstable();
    let mut folders: BTreeMap<&str, Vec<(&str, usize)>> = BTreeMap::new();
    let mut files = Vec::new();
    for (name, i) in names {
        match name.split_once('/').filter(|_| deep < DEEP) {
            Some((folder, rest)) => folders.entry(folder).or_default().push((rest, i)),
            None => files.push(Leaf { deep, name: name.into(), file: Some(i) }),
        }
    }
    for (folder, mut inside) in folders {
        let mut name = folder.to_owned();
        while let Some((next, _)) = inside[0].0.split_once('/')
            && inside.iter().all(|(n, _)| n.split_once('/').is_some_and(|(f, _)| f == next))
        {
            name = format!("{name}/{next}");
            inside.iter_mut().for_each(|(n, _)| *n = &n[next.len() + 1..]);
        }
        all.push(Leaf { deep, name, file: None });
        grow(inside, deep + 1, all);
    }
    all.extend(files);
}

/// What a diff is painted with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paints {
    pub new: Colour,
    pub gone: Colour,
    tokens: [Colour; 8],
}

const fn hex(c: u32) -> Colour {
    [(c >> 16) as f32 / 255.0, (c >> 8 & 255) as f32 / 255.0, (c & 255) as f32 / 255.0]
}

impl Paints {
    pub fn token(&self, t: Token) -> Colour {
        self.tokens[t as usize]
    }

    /// Each has the colours of `Token`, in that order.
    pub const fn of(dye: Dye) -> Self {
        let (new, gone, t) = match dye {
            // those of Pierre's dark theme
            Dye::Pierre => (
                0x07c480,
                0xff2e3f,
                [0xfafafa, 0x737373, 0x5ecc71, 0x68cdf2, 0xff678d, 0x9d6afb, 0xd568ea, 0x737373],
            ),
            Dye::Island => (
                0x6bd98c,
                0xff7d74,
                [0xf5f0ec, 0x8f8782, 0xffc48c, 0xffe08a, 0xff8f73, 0x8fc9ff, 0xc9b2ff, 0x9c948f],
            ),
            // most who can't tell red from green can tell these
            Dye::Blue => (
                0x4aa3ff,
                0xff9f43,
                [0xf4f6f8, 0x858b92, 0xa9d4ff, 0xffe19a, 0xd9c2ff, 0x8fe0e6, 0xf2c6de, 0x8e949b],
            ),
            Dye::Quiet => (
                0xe6e6e6,
                0x8c8c8c,
                [0xededed, 0x7d7d7d, 0xc4c4c4, 0xd6d6d6, 0xffffff, 0xe0e0e0, 0xd6d6d6, 0x8c8c8c],
            ),
        };
        let mut tokens = [[0.0; 3]; 8];
        let mut i = 0;
        while i < t.len() {
            tokens[i] = hex(t[i]);
            i += 1;
        }
        Self { new: hex(new), gone: hex(gone), tokens }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATCH: &str = "@@ -10,4 +10,5 @@ fn tide()\n let a = 1;\n-let high = low(2);\n+let high = \
                         deep(2);\n+// new\n \n@@ -40,2 +41,1 @@\n-gone\n same\n\\ No newline at end";

    #[test]
    fn reads_a_patch() {
        let rows = read(PATCH, "src/tide.rs");
        let all: Vec<_> = rows.iter().map(|r| (r.side, r.number)).collect();
        use Side::*;
        let want = [
            (Skip, 9),
            (Same, 10),
            (Gone, 11),
            (New, 11),
            (New, 12),
            (Same, 13),
            (Skip, 27),
            (Gone, 40),
            (Same, 41),
        ];
        assert_eq!(all, want);
        assert_eq!(read("@@ -0,0 +1 @@\n+one", "a")[0].side, New);
        assert_eq!(read("@@ -1,2 +0,0 @@\n-one\n-two", "a").len(), 2);
        assert_eq!(read("", "a"), []);
    }

    #[test]
    fn finds_the_words_that_changed() {
        let words = |a: &str, b: &str| {
            let rows = read(&format!("@@ -1 +1 @@\n-{a}\n+{b}"), "a.rs");
            let of = |r: &Row| r.text[r.marked.clone()].iter().collect::<String>();
            [of(&rows[0]), of(&rows[1])]
        };
        assert_eq!(words("let high = low(2);", "let high = deep(2);"), ["low", "deep"]);
        // whole words, not the letters they share
        assert_eq!(words("call(harbour, 1)", "call(harvest, 1)"), ["harbour", "harvest"]);
        assert_eq!(words("call(a)", "call(a, b)"), ["", ", b"]);
        // nothing in common is just another line
        assert_eq!(words("one", "something else"), ["", ""]);
        assert_eq!(words("same", "same"), ["", ""]);
        assert_eq!(words("aaaa aaaa", "aaaa"), [" aaaa", ""]);
    }

    fn painted(name: &str, line: &str) -> Vec<(String, Token)> {
        let text = clean(line);
        let all = Speech::of(name).tokens(&text, &mut false);
        let ends = all.iter().skip(1).map(|(at, _)| *at).chain([text.len()]);
        let one =
            |((from, t), to): (&(usize, Token), usize)| (text[*from..to].iter().collect(), *t);
        all.iter().zip(ends).map(one).collect()
    }

    #[test]
    fn tells_code_from_comments() {
        use Token::*;
        let all = painted("a.rs", "let x = Tide::rise(\"a // b\", 12); // high");
        let has = |w: &str, t| assert!(all.contains(&(w.into(), t)), "{w} in {all:?}");
        has("let", Word);
        has("Tide", Kind);
        has("rise", Call);
        has("\"a // b\"", Text);
        has("12", Number);
        has("// high", Comment);
        assert_eq!(painted("a.md", "it's # \"fine\""), []);
        // what isn't closed here isn't a text
        assert!(painted("a.js", "don't stop").iter().all(|(_, t)| *t != Text));
        assert_eq!(painted("a.py", "x = 1 # y").last().unwrap().1, Comment);
        let mut open = false;
        let line = |l: &str, open: &mut bool| Speech::of("a.ts").tokens(&clean(l), open);
        assert_eq!(line("/* one", &mut open), [(0, Comment)]);
        assert_eq!(line("two */ x", &mut open), [(0, Comment), (6, Plain)]);
        assert!(!open);
    }

    #[test]
    fn nothing_hides_in_a_line() {
        assert_eq!(clean("a\tb\u{202e}c\u{7}"), ['a', ' ', ' ', ' ', 'b', '\u{fffd}', 'c']);
        assert_eq!(clean(&"x".repeat(5000)).len(), LONG + 1);
    }

    #[test]
    fn much_of_it_is_no_trouble() {
        let started = std::time::Instant::now();
        let line = "-let a = \"b\";\n+let a = /* c */ call(1);\n";
        let long = File { patch: line.repeat(200_000), name: "a.rs".into(), ..File::default() };
        let rows = long.rows();
        assert_eq!((rows.len(), rows[ROWS].side), (ROWS + 1, Side::Rest));
        assert!(cuts(&rows, 60).len() == rows.len());
        // a few lines without an end, as programs write them
        let wide = File { patch: "+x('a');".repeat(500_000), ..File::default() };
        assert_eq!(wide.rows()[0].text.len(), LONG + 1);
        let wide = File { patch: format!("+{}\n", "ab".repeat(LONG)).repeat(ROWS), ..wide };
        assert!(wide.rows().len() < 500 && cuts(&wide.rows(), 8).len() < 100_000);
        let words = File::about("Message", &"tide\n".repeat(100_000));
        assert_eq!(words.rows().len(), ROWS + 1);
        // folders without an end
        let file = |i: usize| File { name: format!("{}{i}", "a/b/".repeat(i)), ..File::default() };
        let files: Vec<_> = (0..1000).map(file).collect();
        let all = tree(&files);
        assert_eq!(all.iter().filter(|l| l.file.is_some()).count(), 1000);
        assert!(all.iter().all(|l| l.deep <= DEEP));
        assert!(started.elapsed().as_secs() < 10, "{:?}", started.elapsed());
    }

    #[test]
    fn long_lines_go_on_below() {
        let row = |t: &str| Row { text: clean(t), ..Row::default() };
        let of = |t: &str| {
            let r = [row(t)];
            let all = cuts(&r, 10);
            all.iter().map(|c| r[0].text[c.from..c.to].iter().collect()).collect::<Vec<String>>()
        };
        assert_eq!(of(""), [""]);
        assert_eq!(of("0123456789"), ["0123456789"]);
        assert_eq!(of("0123456789a"), ["0123456789", "a"]);
        assert_eq!(of("one two three"), ["one two ", "three"]);
        assert_eq!(of("潮潮潮潮潮潮"), ["潮潮潮潮潮", "潮"]);
    }

    #[test]
    fn files_are_in_their_folders() {
        let file = |name: &str| File { name: name.into(), ..File::default() };
        let names =
            ["src/win/app/hub.rs", "README.md", "src/diff.rs", "site/a/b.ts", "site/a/c.ts"];
        let mut files: Vec<_> = names.map(file).into();
        files.push(File::about("Message", "hello"));
        let all = tree(&files);
        let all: Vec<_> = all.iter().map(|l| (l.deep, l.name.as_str(), l.file)).collect();
        let want = [
            (0, "Message", Some(5)),
            (0, "site/a", None),
            (1, "b.ts", Some(3)),
            (1, "c.ts", Some(4)),
            (0, "src", None),
            (1, "win/app", None),
            (2, "hub.rs", Some(0)),
            (1, "diff.rs", Some(2)),
            (0, "README.md", Some(1)),
        ];
        assert_eq!(all, want);
        assert_eq!(tree(&[]), []);
    }
}
