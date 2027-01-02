//! The big player: a song with a large cover on the left, and all of its words on
//! the right, which move along as they're sung.

use crate::music::adlibs::Shown;
use crate::music::lyrics::{Beat, Line};
use crate::shape::places::Area;

pub const WIDE: f32 = 760.0;
pub const HIGH: f32 = 392.0;
/// The side of the cover, which is as wide as everything below it.
pub const COVER: Area = Area { left: 28.0, top: 26.0, right: 236.0, bottom: 234.0 };
/// Where the words are.
pub const WORDS: Area = Area { left: 284.0, top: 14.0, right: 732.0, bottom: 338.0 };
/// The line that's sung is this far down there.
const FOCUS: f32 = 0.40;
/// How high a row of a line is, one of what's called out, and what's between two lines.
pub const ROW: f32 = 30.0;
pub const CALL: f32 = 20.0;
const GAP: f32 = 15.0;
/// Adlibs this much before a line belong to it already.
const EARLY: f64 = 0.35;

/// The heart and the playlists, at the end of the title and of who sings it.
pub const HEART: Area = Area { left: 214.0, top: 243.0, right: 236.0, bottom: 265.0 };
pub const LISTS: Area = Area { left: 214.0, top: 265.0, right: 236.0, bottom: 287.0 };

/// Where both of those end.
pub fn names(heart: bool) -> f32 {
    if heart { HEART.left - 6.0 } else { COVER.right }
}

/// Where the name of the next song is.
pub const THEN: Area = Area { left: 284.0, top: 350.0, right: 492.0, bottom: 374.0 };

/// One line of the song, broken into rows that fit.
#[derive(Clone, Debug, PartialEq)]
pub struct Tall {
    /// Nothing while only the music plays.
    pub words: Vec<Row>,
    /// What's called out behind it, in the order it comes.
    pub calls: Vec<Row>,
    /// The same as one line, to know how much of it is sung.
    call: Line,
    pub top: f32,
    pub high: f32,
}

/// Some letters of a line, and where they start in it.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub words: String,
    pub from: usize,
}

impl Row {
    pub fn letters(&self) -> usize {
        self.words.chars().count()
    }

    /// How many of its own letters are sung when `sung` of the whole line are.
    pub fn lit(&self, sung: f32) -> f32 {
        (sung - self.from as f32).clamp(0.0, self.letters() as f32)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Verses {
    pub lines: Vec<Tall>,
    /// How large the words are, and everything between them.
    pub size: f32,
}

/// Breaks a line where it's too long, between two words. `ends` has how far each
/// letter goes.
fn rows(words: &str, ends: &[f32], room: f32) -> Vec<Row> {
    let letters: Vec<char> = words.chars().collect();
    let end = |i: usize| i.checked_sub(1).and_then(|i| ends.get(i)).copied().unwrap_or(0.0);
    let (mut list, mut from) = (Vec::new(), 0);
    let mut row = |from: usize, to: usize| {
        let words: String = letters[from..to].iter().collect();
        list.push(Row { words: words.trim_end().to_owned(), from });
    };
    let gaps = (0..letters.len()).filter(|i| letters[*i].is_whitespace());
    let mut last = 0;
    for to in gaps.chain([letters.len()]) {
        // one word alone has to stay as it is
        if end(to) - end(from) > room && last > from {
            row(from, last);
            from = last;
        }
        last = to + 1;
    }
    if from < letters.len() {
        row(from, letters.len());
    }
    list
}

/// The same, but so that no word is left alone on the last row if it can be helped.
fn even_rows(words: &str, ends: &[f32], room: f32) -> Vec<Row> {
    let most = rows(words, ends, room);
    if most.len() < 2 {
        return most;
    }
    let tighter = (10..20).map(|i| rows(words, ends, room * i as f32 / 20.0));
    tighter.into_iter().find(|r| r.len() == most.len()).unwrap_or(most)
}

/// Several of them as one line, with a gap in between.
fn joined(all: &[(&Line, f64)]) -> Line {
    let mut out = Line { at: all.first().map_or(0.0, |(l, _)| l.at), ..Line::default() };
    for (line, end) in all {
        if !out.words.is_empty() {
            out.words.push_str("   ");
        }
        let from = out.words.chars().count();
        out.words.push_str(&line.words);
        if line.beats.is_empty() {
            let to = out.words.chars().count();
            let end = end.min(line.at + 0.4);
            out.beats.push(Beat { from, to, start: line.at, end });
        }
        let moved = |b: &Beat| Beat { from: b.from + from, to: b.to + from, ..*b };
        out.beats.extend(line.beats.iter().map(moved));
    }
    out
}

/// How many letters of a line are sung by then.
fn sung(line: &Line, time: f64) -> f32 {
    let Some(b) = line.beats.partition_point(|b| b.start <= time).checked_sub(1) else {
        return 0.0;
    };
    let b = &line.beats[b];
    let part = ((time - b.start) / (b.end - b.start).max(0.04)).min(1.0);
    b.from as f32 + (b.to - b.from) as f32 * part as f32
}

impl Verses {
    /// `measure` tells how far each letter of a line goes, or of a call, before
    /// they're made as large as `size`.
    pub fn new(s: &Shown, room: f32, size: f32, measure: &dyn Fn(&str, bool) -> Vec<f32>) -> Self {
        let (mut top, room) = (0.0, room / size);
        let all = &s.words.lines;
        let line = |i: usize| {
            let l = &all[i];
            let (from, to) = (l.at - EARLY, all.get(i + 1).map_or(f64::MAX, |n| n.at - EARLY));
            let first = i == 0;
            let mine = s.echoes.iter().filter(|e| e.line.at < to && (first || e.line.at >= from));
            let call = joined(&mine.map(|e| (&e.line, e.end)).collect::<Vec<_>>());
            let words = even_rows(&l.words, &measure(&l.words, false), room);
            let calls = rows(&call.words, &measure(&call.words, true), room);
            let high = size * (ROW * words.len().max(1) as f32 + CALL * calls.len() as f32);
            let tall = Tall { words, calls, call, top, high };
            top += high + GAP * size;
            tall
        };
        Self { lines: (0..all.len()).map(line).collect(), size }
    }

    /// How far down line `i` has its middle. Only its own words count, not what's
    /// called out behind them.
    fn middle(&self, i: isize) -> f32 {
        let last = self.lines.len() as isize - 1;
        let l = &self.lines[i.clamp(0, last) as usize];
        // the first one waits a little lower
        l.top
            + self.size * ROW * l.words.len().max(1) as f32 / 2.0
            + if i < 0 { -26.0 } else { 0.0 }
    }

    /// How far everything has gone up when that line is sung.
    pub fn scrolled(&self, at: f32) -> f32 {
        if self.lines.is_empty() {
            return 0.0;
        }
        let (first, part) = (at.floor(), at - at.floor());
        let (a, b) = (self.middle(first as isize), self.middle(first as isize + 1));
        let focus = WORDS.top + (WORDS.bottom - WORDS.top) * FOCUS;
        a + (b - a) * part - focus
    }

    /// The ends of how far someone can look around from there.
    pub fn around(&self, scrolled: f32) -> (f32, f32) {
        let end = self.scrolled(self.lines.len() as f32 - 1.0);
        ((self.scrolled(0.0) - scrolled).min(0.0), (end - scrolled).max(0.0))
    }

    /// How much of what's called out behind a line is out, in letters.
    pub fn called(&self, i: usize, time: f64) -> f32 {
        self.lines.get(i).map_or(0.0, |l| sung(&l.call, time))
    }

    /// What's called out behind this line, or before the next one, isn't over yet.
    pub fn calls(&self, i: usize, time: f64) -> bool {
        let ends = |l: &Tall| l.call.beats.last().is_some_and(|b| time < b.end);
        self.lines.get(i).is_some_and(ends)
    }

    /// The line at that height, if there's something to jump to.
    pub fn at(&self, y: f32, scrolled: f32) -> Option<usize> {
        if !(WORDS.top..WORDS.bottom).contains(&y) {
            return None;
        }
        let (y, half) = (y + scrolled, GAP * self.size / 2.0);
        self.lines.iter().position(|l| y >= l.top - half && y < l.top + l.high + half)
    }

    /// How much of something this far down is in sight. It fades at both ends.
    pub fn seen(y: f32) -> f32 {
        let edge = (y - WORDS.top + 6.0).min(WORDS.bottom + 6.0 - y);
        (edge / 46.0).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::lyrics::Lyrics;
    use crate::setup::settings::{Adlibs, Censor};

    /// Every letter is 10 wide.
    fn even(words: &str, _: bool) -> Vec<f32> {
        (1..=words.chars().count()).map(|i| i as f32 * 10.0).collect()
    }

    #[test]
    fn long_lines_break_between_words() {
        let list = |words: &str| {
            let list = rows(words, &even(words, false), 100.0);
            list.into_iter().map(|r| (r.words, r.from)).collect::<Vec<_>>()
        };
        let row = |words: &str, from| (words.to_owned(), from);
        assert_eq!(list("short"), [row("short", 0)]);
        assert_eq!(list("one two three four"), [row("one two", 0), row("three four", 8)]);
        assert_eq!(list("extraordinarily so"), [row("extraordinarily", 0), row("so", 16)]);
        assert_eq!(list(""), []);
        let words = "and the tide goes out";
        let list = even_rows(words, &even(words, false), 180.0);
        assert_eq!(
            list.iter().map(|r| r.words.as_str()).collect::<Vec<_>>(),
            ["and the tide", "goes out"]
        );
        // a row lights up after the one above it
        let two = Row { words: "three four".into(), from: 8 };
        assert_eq!((two.lit(5.0), two.lit(10.0), two.lit(40.0)), (0.0, 2.0, 10.0));
    }

    #[test]
    fn what_is_called_out_stays_with_its_line() {
        let text = "[00:01.00]Go on (yeah) now (what)\n[00:05.00]And on\n[00:09.00]";
        let lyrics = Lyrics::parse(text).unwrap();
        let s = Shown::new(&lyrics, Adlibs::Apart, Censor::Off);
        let v = Verses::new(&s, 400.0, 1.0, &even);
        let calls: Vec<_> = v.lines.iter().map(|l| l.calls.len()).collect();
        assert_eq!((v.lines.len(), calls), (3, vec![1, 0, 0]));
        assert_eq!(v.lines[0].words[0].words, "Go on now");
        assert_eq!(v.lines[0].calls[0].words, "yeah   what");
        assert_eq!(v.called(0, 0.5), 0.0);
        assert_eq!(v.called(0, 6.0), 11.0);
        assert!(v.calls(0, 1.1) && !v.calls(0, 6.0) && !v.calls(1, 5.5));
        // each is below the one before it, also where only the music plays
        assert!(v.lines.windows(2).all(|w| w[1].top >= w[0].top + w[0].high));
        assert!(v.lines[2].words.is_empty() && v.lines[2].high == ROW);
    }

    #[test]
    fn goes_along_with_the_song() {
        let text: String = (0..20).map(|i| format!("[00:{i:02}.00]line {i}\n")).collect();
        let s = Shown::new(&Lyrics::parse(&text).unwrap(), Adlibs::Within, Censor::Off);
        let v = Verses::new(&s, 400.0, 1.0, &even);
        let steps: Vec<_> = (-4..76).map(|i| v.scrolled(i as f32 / 4.0)).collect();
        assert!(steps.is_sorted());
        // what's sung can be clicked where it is
        for i in [0, 7, 19] {
            let y = WORDS.top + (WORDS.bottom - WORDS.top) * FOCUS;
            assert_eq!(v.at(y, v.scrolled(i as f32)), Some(i));
            assert_eq!(Verses::seen(y), 1.0);
        }
        assert_eq!(v.at(WORDS.bottom + 5.0, 0.0), None);
        // from the middle there's something to see both ways, but no further than its ends
        let (up, down) = v.around(v.scrolled(10.0));
        assert!(up < -300.0 && down > 300.0);
        assert_eq!(v.around(v.scrolled(0.0)).0, 0.0);
        assert_eq!(v.around(v.scrolled(19.0)).1, 0.0);
        // larger words take more room, and break sooner
        let long = Shown::new(
            &Lyrics::parse("[00:01.00]one two three four five").unwrap(),
            Adlibs::Within,
            Censor::Off,
        );
        let high = |size| Verses::new(&long, 260.0, size, &even).lines[0].high;
        assert_eq!((high(1.0), high(0.8), high(1.3)), (ROW, ROW * 0.8, ROW * 1.3 * 2.0));
    }
}
