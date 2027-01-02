//! The marks of well-known sites and programs, and whose icon goes with what
//! another program says.

use std::path::Path;

const ALL: &str = include_str!("../../assets/marks.txt");

/// 24 units square.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark {
    pub name: &'static str,
    pub colour: [f32; 3],
    shape: &'static str,
}

/// Name, colour, sites, programs, shape.
fn lines() -> impl Iterator<Item = [&'static str; 5]> {
    let whole = |l: &'static str| l.split('|').collect::<Vec<_>>().try_into().ok();
    ALL.lines().filter(|l| !l.starts_with('#')).filter_map(whole)
}

fn find(fits: impl Fn(&[&'static str; 5]) -> bool) -> Option<Mark> {
    lines().find(fits).map(Mark::new)
}

impl Mark {
    fn new([name, colour, _, _, shape]: [&'static str; 5]) -> Self {
        let part =
            |i: usize| u8::from_str_radix(&colour[i..i + 2], 16).unwrap_or(255) as f32 / 255.0;
        Self { name, colour: [part(0), part(2), part(4)], shape }
    }

    /// For a page in a browser.
    pub fn svg(&self) -> String {
        format!(
            "<svg viewBox=\"0 0 24 24\" aria-hidden=\"true\"><path d=\"{}\"/></svg>",
            self.shape
        )
    }

    pub fn all() -> impl Iterator<Item = Self> {
        lines().map(Self::new)
    }

    pub fn named(name: &str) -> Option<Self> {
        find(|l| l[0].eq_ignore_ascii_case(name))
    }

    /// Of `github.com`, and of `gist.github.com` as well.
    pub fn site(host: &str) -> Option<Self> {
        let host = host.split(':').next().unwrap_or_default().to_ascii_lowercase();
        let of = |s: &str| host.strip_suffix(s).is_some_and(|r| r.is_empty() || r.ends_with('.'));
        find(|l| l[2].split(' ').any(|s| !s.is_empty() && of(s)))
    }

    /// Of what's called `npm` or `C:\Tools\npm.cmd`.
    pub fn program(name: &str) -> Option<Self> {
        let name = name.rsplit(['\\', '/']).next()?;
        let name = name.rsplit_once('.').map_or(name, |(n, _)| n);
        find(|l| l[3].split(' ').any(|p| !p.is_empty() && p.eq_ignore_ascii_case(name)))
    }

    pub fn pieces(&self) -> Vec<Piece> {
        pieces(self.shape).unwrap_or_default()
    }
}

/// Whose icon stands beside something.
#[derive(Clone, Debug, PartialEq)]
pub enum Logo {
    Mark(Mark),
    /// An app, by its file or the name Windows has for it.
    App(String),
}

impl Logo {
    /// A mark's name, or the file of a program.
    pub fn read(text: &str) -> Option<Self> {
        let file = text.contains(['\\', '/']);
        let mark = if file { Mark::program(text) } else { Mark::named(text) };
        let app = || Path::new(text).is_absolute().then(|| Self::App(text.into()));
        mark.map(Self::Mark).or_else(app)
    }

    pub fn write(&self) -> &str {
        match self {
            Self::Mark(m) => m.name,
            Self::App(a) => a,
        }
    }
}

type At = (f32, f32);

/// A part of an outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Piece {
    Start(At),
    Line(At),
    Curve(At, At, At),
    Arc { size: At, turned: f32, large: bool, clockwise: bool, to: At },
    Close,
}

struct Reader<'a> {
    text: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn next(&mut self) -> Option<u8> {
        while self.text.get(self.at).is_some_and(|c| c.is_ascii_whitespace() || *c == b',') {
            self.at += 1;
        }
        self.text.get(self.at).copied()
    }

    /// `-.5.5` is two numbers.
    fn number(&mut self) -> Option<f32> {
        self.next()?;
        let from = self.at;
        let (mut dot, mut power) = (false, false);
        while let Some(c) = self.text.get(self.at) {
            let first = self.at == from || matches!(self.text[self.at - 1], b'e' | b'E');
            match c {
                b'0'..=b'9' => {}
                b'-' | b'+' if first => {}
                b'.' if !dot && !power => dot = true,
                b'e' | b'E' if !power => power = true,
                _ => break,
            }
            self.at += 1;
        }
        std::str::from_utf8(&self.text[from..self.at]).ok()?.parse().ok()
    }

    /// The two of an arc can stick to what follows.
    fn flag(&mut self) -> Option<bool> {
        let c = self.next()?;
        self.at += 1;
        matches!(c, b'0' | b'1').then_some(c == b'1')
    }
}

/// Reads the shape of an SVG path.
fn pieces(text: &str) -> Option<Vec<Piece>> {
    let mut r = Reader { text: text.as_bytes(), at: 0 };
    let mut out = Vec::new();
    let (mut at, mut start) = ((0.0, 0.0), (0.0, 0.0));
    // what a smooth curve goes on from
    let (mut bend, mut pull) = (None, None);
    let mut what = b'M';
    while let Some(c) = r.next() {
        if c.is_ascii_alphabetic() {
            what = c;
            r.at += 1;
        }
        let near: At = if what.is_ascii_lowercase() { at } else { (0.0, 0.0) };
        let point = |r: &mut Reader| Some((near.0 + r.number()?, near.1 + r.number()?));
        let (mut new, mut far) = (None, None);
        match what.to_ascii_uppercase() {
            b'M' => {
                at = point(&mut r)?;
                start = at;
                out.push(Piece::Start(at));
                // more points after it are lines
                what = if what == b'm' { b'l' } else { b'L' };
            }
            b'Z' => {
                at = start;
                // some are closed twice, which Direct2D doesn't take
                if out.last() != Some(&Piece::Close) {
                    out.push(Piece::Close);
                }
            }
            kind => {
                // a figure can go on right after the last one was closed
                if out.last() == Some(&Piece::Close) {
                    out.push(Piece::Start(at));
                }
                match kind {
                    b'L' | b'H' | b'V' => {
                        at = match kind {
                            b'L' => point(&mut r)?,
                            b'H' => (near.0 + r.number()?, at.1),
                            _ => (at.0, near.1 + r.number()?),
                        };
                        out.push(Piece::Line(at));
                    }
                    b'C' | b'S' => {
                        let (x, y) = bend.unwrap_or(at);
                        let smooth = (2.0 * at.0 - x, 2.0 * at.1 - y);
                        let a = if kind == b'C' { point(&mut r)? } else { smooth };
                        let b = point(&mut r)?;
                        at = point(&mut r)?;
                        new = Some(b);
                        out.push(Piece::Curve(a, b, at));
                    }
                    b'A' => {
                        let size = (r.number()?, r.number()?);
                        let turned = r.number()?;
                        let (large, clockwise) = (r.flag()?, r.flag()?);
                        at = point(&mut r)?;
                        out.push(Piece::Arc { size, turned, large, clockwise, to: at });
                    }
                    b'Q' | b'T' => {
                        let from = at;
                        let (x, y) = pull.unwrap_or(at);
                        let smooth = (2.0 * at.0 - x, 2.0 * at.1 - y);
                        let q = if kind == b'Q' { point(&mut r)? } else { smooth };
                        at = point(&mut r)?;
                        far = Some(q);
                        let to = |p: At| (p.0 + (q.0 - p.0) / 1.5, p.1 + (q.1 - p.1) / 1.5);
                        out.push(Piece::Curve(to(from), to(at), at));
                    }
                    _ => return None,
                }
            }
        }
        (bend, pull) = (new, far);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mark_has_a_shape() {
        assert!(lines().count() > 25);
        assert_eq!(lines().count(), ALL.lines().filter(|l| !l.starts_with('#')).count());
        for l in lines() {
            let m = Mark::named(l[0]).unwrap();
            let list = pieces(m.shape).unwrap_or_else(|| panic!("{}", m.name));
            assert!(matches!(list[0], Piece::Start(_)), "{}", m.name);
            assert!(!list.windows(2).any(|p| p == [Piece::Close; 2]), "{}", m.name);
            for p in &list {
                let to = match *p {
                    Piece::Start(a) | Piece::Line(a) | Piece::Curve(_, _, a) => a,
                    Piece::Arc { to, .. } => to,
                    Piece::Close => continue,
                };
                let inside = |v: f32| (-0.05..=24.05).contains(&v);
                assert!(inside(to.0) && inside(to.1), "{} {p:?}", m.name);
            }
            assert!(m.colour.iter().fold(0.0f32, |a, b| a.max(*b)) > 0.35, "{} is dark", m.name);
        }
    }

    #[test]
    fn reads_a_path() {
        use Piece::*;
        let list = pieces("M1 2h3v-.5.5z m1,1 2 2C1 1 2 2 3 3s1 1 2 2").unwrap();
        let first = [Start((1.0, 2.0)), Line((4.0, 2.0)), Line((4.0, 1.5)), Line((4.0, 2.0))];
        assert_eq!(list[..4], first);
        assert_eq!(list[4..7], [Close, Start((2.0, 3.0)), Line((4.0, 5.0))]);
        assert_eq!(list[8], Curve((4.0, 4.0), (4.0, 4.0), (5.0, 5.0)));
        let arc = pieces("M0 0a1 2 0 013 4").unwrap()[1];
        let want =
            Arc { size: (1.0, 2.0), turned: 0.0, large: false, clockwise: true, to: (3.0, 4.0) };
        assert_eq!(arc, want);
        // a smooth one mirrors where the last one came from
        let round = pieces("M0 0 Q1 1 2 0 T4 0").unwrap()[2];
        assert_eq!(round, pieces("M2 0 Q3 -1 4 0").unwrap()[1]);
        assert_eq!(pieces("M0 0 B1 1"), None);
        assert_eq!(pieces("M0"), None);
    }

    #[test]
    fn finds_the_right_one() {
        let name = |m: Option<Mark>| m.map_or("", |m| m.name);
        assert_eq!(name(Mark::site("gist.github.com")), "github");
        assert_eq!(name(Mark::site("X.com")), "x");
        assert_eq!(name(Mark::site("notgithub.com")), "");
        assert_eq!(name(Mark::site("netflix.com:443")), "netflix");
        assert_eq!(name(Mark::site("")), "");
        assert_eq!(name(Mark::program(r"C:\Program Files\nodejs\npm.CMD")), "npm");
        assert_eq!(name(Mark::program("cargo")), "rust");
        assert_eq!(name(Mark::program("cmd.exe")), "");
        assert_eq!(name(Mark::program("")), "");
    }

    #[test]
    fn whose_it_is() {
        let here = std::env::temp_dir().join("tool.exe").to_string_lossy().into_owned();
        assert_eq!(Logo::read(&here), Some(Logo::App(here.clone())));
        assert!(matches!(Logo::read("Claude"), Some(Logo::Mark(_))));
        for none in ["", "tool", "../tool.exe"] {
            assert_eq!(Logo::read(none), None);
        }
    }
}
