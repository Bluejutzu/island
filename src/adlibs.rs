//! What's called out behind the words of a song, such as (yeah). It can stay in
//! its line, be left out, or show in a place of its own at its own time.

use crate::censor::censored;
use crate::lyrics::{Beat, EARLY, Line, Lyrics};
use crate::settings::{Adlibs, Censor, Extra, Settings, Thing};

/// Seconds one is already there before it comes.
const AHEAD: f64 = 3.5;
/// And after it's over.
const AFTER: f64 = 0.45;
/// How long it takes to fade in or out.
const FADE: f64 = 0.22;
/// Without a time for its end it's gone after this many seconds.
const LONGEST: f64 = 4.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Echo {
    pub line: Line,
    pub end: f64,
}

/// One of them right now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Called {
    pub which: usize,
    /// How much of it shows.
    pub seen: f32,
    /// How many letters of it are out. All or none, if nobody knows better.
    pub sung: f32,
}

/// Lyrics the way someone wants to see them.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub words: Lyrics,
    /// Only those that have a place of their own.
    pub echoes: Vec<Echo>,
}

impl Shown {
    pub fn new(l: &Lyrics, how: Adlibs, censor: Censor) -> Self {
        let starts: Vec<f64> = l.lines.iter().map(|l| l.at).collect();
        let mut echoes = Vec::new();
        let mut lines = Vec::new();
        for (i, line) in l.lines.iter().enumerate() {
            if how == Adlibs::Within {
                lines.push(line.clone());
                continue;
            }
            let (words, out) = apart(line);
            let next = starts.get(i + 1).copied().unwrap_or(f64::MAX);
            echoes.extend(out.into_iter().map(|line| {
                let end = line.beats.last().map(|b| b.end);
                let end = end.unwrap_or(next.min(line.at + LONGEST));
                Echo { line, end }
            }));
            // the line before stays when nothing else is sung
            if line.words.is_empty() || !words.words.is_empty() {
                lines.push(words);
            }
        }
        if how == Adlibs::Apart {
            echoes.extend(l.echoes.iter().cloned());
            echoes.sort_by(|a, b| a.line.at.total_cmp(&b.line.at));
        } else {
            echoes.clear();
        }
        let clean = |l: &mut Line| l.words = censored(&l.words, censor);
        lines.iter_mut().for_each(clean);
        echoes.iter_mut().for_each(|e| clean(&mut e.line));
        Self { words: Lyrics { lines, echoes: Vec::new() }, echoes }
    }

    /// The one that's called out, or comes next. And the seconds until that
    /// changes, 0 while it's moving.
    pub fn called(&self, time: f64) -> (Option<Called>, Option<f64>) {
        let from = |i: usize| {
            let at = self.echoes[i].line.at;
            let before = i.checked_sub(1).map_or(f64::MIN, |i| self.echoes[i].end + AFTER);
            // it doesn't wait for another one that's still there
            (at - AHEAD).max(before).min(at)
        };
        let after = (0..self.echoes.len()).find(|i| from(*i) > time);
        let next = after.map(|i| from(i) - time);
        let count = after.unwrap_or(self.echoes.len());
        let Some(which) = count.checked_sub(1) else { return (None, next) };
        let Echo { line, end } = &self.echoes[which];
        let gone = end + AFTER;
        if time >= gone {
            return (None, next);
        }
        let fade = |t: f64| (t / FADE).clamp(0.0, 1.0);
        let seen = fade(time - from(which)).min(fade(gone - time));
        let all = line.words.chars().count() as f64;
        let sung = match line.beats.partition_point(|b| b.start <= time) {
            0 if line.beats.is_empty() => all * fade(time - line.at),
            0 => 0.0,
            b => {
                let b = &line.beats[b - 1];
                let part = ((time - b.start) / (b.end - b.start).max(0.04)).min(1.0);
                b.from as f64 + (b.to - b.from) as f64 * part
            }
        };
        let changes = [line.at, gone - FADE].into_iter().map(|t| t - time).filter(|t| *t > 0.0);
        let changes = changes.chain(next).fold(f64::MAX, f64::min);
        let moves = seen < 1.0 || time >= line.at && time < *end;
        let called = Called { which, seen: seen as f32, sung: sung as f32 };
        (Some(called), Some(if moves { 0.0 } else { changes }))
    }
}

/// The words of a song, for the player and for the small island.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub player: Shown,
    pub small: Shown,
}

impl Heard {
    pub fn new(l: &Lyrics, s: &Settings) -> Self {
        let (player, small) = Self::ways(s);
        let shown = |how| Shown::new(l, how, s.censor);
        Self { player: shown(player), small: shown(small) }
    }

    /// What's called out on the small island, in step with its words.
    pub fn called(&self, time: f64) -> (Option<Called>, Option<f64>) {
        self.small.called(time + EARLY)
    }

    /// Where each of them has what's called out.
    pub fn ways(s: &Settings) -> (Adlibs, Adlibs) {
        let player = if s.calls { Adlibs::Within } else { Adlibs::Hidden };
        let room = s.extras.has(Extra::Bars) && s.small.contains(&Thing::Bars);
        let small = match s.adlibs {
            // without bars there's no such place
            Adlibs::Apart if !room => Adlibs::Within,
            how => how,
        };
        (player, small)
    }
}

/// Takes what's in brackets out of a line. The rest and each of them keep their
/// times.
fn apart(line: &Line) -> (Line, Vec<Line>) {
    let letters: Vec<char> = line.words.chars().collect();
    let mut deep = 0;
    // which part each letter is in: none for the line itself
    let mut parts: Vec<Option<usize>> = Vec::new();
    let mut count = 0;
    for c in &letters {
        let opens = matches!(c, '(' | '（');
        let closes = matches!(c, ')' | '）') && deep > 0;
        if opens {
            deep += 1;
            count += (deep == 1) as usize;
        }
        parts.push((deep > 0).then(|| count - 1));
        deep -= closes as usize;
    }
    if count == 0 {
        return (line.clone(), Vec::new());
    }
    let only = |part: Option<usize>| {
        let bracket = |c: char| matches!(c, '(' | ')' | '（' | '）');
        let mut keep: Vec<usize> = Vec::new();
        for (i, c) in letters.iter().enumerate() {
            let mine = parts[i] == part && !(part.is_some() && bracket(*c));
            // no two spaces where something was taken out
            let gap = c.is_whitespace() && keep.last().is_none_or(|k| letters[*k].is_whitespace());
            if mine && !gap {
                keep.push(i);
            }
        }
        let loose = |i: &usize| letters[*i].is_whitespace() || letters[*i] == ',';
        while keep.last().is_some_and(loose) {
            keep.pop();
        }
        // only commas and such are nothing to sing
        if !keep.iter().any(|i| letters[*i].is_alphanumeric()) {
            keep.clear();
        }
        let to = |i: usize| keep.partition_point(|k| *k < i);
        let beat = |b: &Beat| Beat { from: to(b.from), to: to(b.to), ..*b };
        let beats: Vec<_> = line.beats.iter().map(beat).filter(|b| b.from < b.to).collect();
        let first = beats.first().map(|b| b.start).filter(|_| part.is_some());
        Line {
            at: first.unwrap_or(line.at),
            words: keep.iter().map(|i| letters[*i]).collect(),
            beats,
        }
    };
    let out = (0..count).map(|i| only(Some(i))).filter(|l| !l.words.is_empty()).collect();
    (only(None), out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(at: f64, words: &str) -> Line {
        let mut time = at;
        let mut from = 0;
        let mut beats = Vec::new();
        for w in words.split(' ') {
            let to = from + w.chars().count();
            beats.push(Beat { from, to, start: time, end: time + 0.4 });
            (time, from) = (time + 0.5, to + 1);
        }
        Line { at, words: words.into(), beats }
    }

    fn song(lines: Vec<Line>) -> Lyrics {
        Lyrics { lines, echoes: Vec::new() }
    }

    #[test]
    fn a_line_comes_apart_with_its_times() {
        let (rest, out) = apart(&line(10.0, "One two, (oh yeah) three (what)"));
        assert_eq!(rest.words, "One two, three");
        assert_eq!(out.iter().map(|l| l.words.as_str()).collect::<Vec<_>>(), ["oh yeah", "what"]);
        // each beat still has its letters
        let sung = |l: &Line| -> Vec<(String, f64)> {
            let cut = |b: &Beat| l.words.chars().skip(b.from).take(b.to - b.from).collect();
            l.beats.iter().map(|b| (cut(b), b.start)).collect()
        };
        let own = |all: &[(&str, f64)]| all.iter().map(|(w, t)| (w.to_string(), *t)).collect();
        let is: Vec<_> = own(&[("One", 10.0), ("two,", 10.5), ("three", 12.0)]);
        assert_eq!(sung(&rest), is);
        let is: Vec<_> = own(&[("oh", 11.0), ("yeah", 11.5)]);
        assert_eq!((sung(&out[0]), out[0].at, out[1].at), (is, 11.0, 12.5));
    }

    #[test]
    fn odd_brackets_do_no_harm() {
        for (words, rest, out) in [
            ("(yeah", "", vec!["yeah"]),
            ("yeah) go", "yeah) go", vec![]),
            ("a (b (c) d) e", "a e", vec!["b c d"]),
            ("()", "", vec![]),
            ("so, (yeah)", "so", vec!["yeah"]),
            ("nothing here", "nothing here", vec![]),
        ] {
            let (a, b) = apart(&Line { words: words.into(), ..Line::default() });
            assert_eq!(a.words, rest, "{words}");
            assert_eq!(b.iter().map(|l| l.words.as_str()).collect::<Vec<_>>(), out, "{words}");
        }
    }

    #[test]
    fn each_way_shows_what_it_says() {
        let l = song(vec![line(1.0, "Go (hey)"), line(5.0, "(yeah yeah)"), line(9.0, "On")]);
        let words = |how| {
            let s = Shown::new(&l, how, Censor::Off);
            let all: Vec<_> = s.words.lines.iter().map(|l| l.words.clone()).collect();
            (all.join("|"), s.echoes.len())
        };
        assert_eq!(words(Adlibs::Within), ("Go (hey)|(yeah yeah)|On".into(), 0));
        // a line of nothing else doesn't leave a hole
        assert_eq!(words(Adlibs::Hidden), ("Go|On".into(), 0));
        assert_eq!(words(Adlibs::Apart), ("Go|On".into(), 2));
    }

    #[test]
    fn one_waits_until_it_is_called() {
        let l = song(vec![line(10.0, "Go now (hey you)"), line(20.0, "On")]);
        let s = Shown::new(&l, Adlibs::Apart, Censor::Off);
        let at = |t: f64| s.called(t);
        // nothing for a long time, and it says for how long
        assert_eq!(at(2.0), (None, Some(5.5)));
        // it's there ahead of time, but nothing of it is out
        let (c, next) = at(9.0);
        assert_eq!((c.unwrap().seen, c.unwrap().sung, next), (1.0, 0.0, Some(2.0)));
        // word by word
        let (c, next) = at(11.45);
        assert_eq!((c.unwrap().sung, next), (3.0, Some(0.0)));
        assert_eq!(at(11.95).0.unwrap().sung, 7.0);
        assert_eq!(at(13.0), (None, None));
    }

    #[test]
    fn each_place_has_its_own_way() {
        let mut s = Settings { adlibs: Adlibs::Apart, calls: false, ..Settings::default() };
        s.small = [Thing::Cover, Thing::Words, Thing::Bars];
        let h = Heard::new(&Lyrics::sample(), &s);
        assert_eq!((h.player.echoes.len(), h.small.echoes.len()), (0, 2));
        assert_eq!(h.player.words.lines[2].words, "Every one lands right when it’s sung");
        // with no bars they go back into their line
        s.small[2] = Thing::Time;
        assert_eq!(Heard::ways(&s), (Adlibs::Hidden, Adlibs::Within));
        s.adlibs = Adlibs::Hidden;
        assert_eq!(Heard::ways(&s).1, Adlibs::Hidden);
    }

    #[test]
    fn two_in_a_row_follow_each_other() {
        let l = song(vec![line(10.0, "(hey) go (you)"), line(20.0, "On")]);
        let s = Shown::new(&l, Adlibs::Apart, Censor::Off);
        let which = |t: f64| s.called(t).0.map(|c| c.which);
        assert_eq!(
            (which(10.2), which(10.8), which(11.0), which(11.3)),
            (Some(0), Some(0), Some(1), Some(1))
        );
    }

    #[test]
    fn without_times_they_come_with_their_line() {
        let plain = |at, words: &str| Line { at, words: words.into(), beats: Vec::new() };
        let l = song(vec![plain(10.0, "Go (hey)"), plain(12.0, "On")]);
        let s = Shown::new(&l, Adlibs::Apart, Censor::Off);
        assert_eq!((s.echoes[0].line.at, s.echoes[0].end), (10.0, 12.0));
        assert_eq!(s.called(9.0).0.unwrap().sung, 0.0);
        assert_eq!(s.called(11.0).0.unwrap().sung, 3.0);
    }
}
