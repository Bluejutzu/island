//! What's called out behind the words of a song, such as (yeah). It can stay in
//! its line, be left out, or show in a place of its own at its own time.

use crate::music::censor::censored;
use crate::music::lyrics::{Beat, EARLY, Line, Lyrics};
use crate::setup::settings::{Adlibs, Censor, Extra, Settings, Thing};

/// Seconds one is already there before it comes.
const AHEAD: f64 = 3.5;
/// And after it's over.
const AFTER: f64 = 0.45;
/// How long it takes to fade in or out.
const FADE: f64 = 0.22;
/// Without a time for its end it's gone after this many seconds.
const LONGEST: f64 = 4.0;
/// If another one follows within this many seconds, it's there already instead
/// of the place closing and opening again.
const SOON: f64 = 10.0;
/// How long their place takes to open or close.
const OPENS: f64 = 0.4;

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

/// What's in the place of its own at some time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    pub call: Option<Called>,
    /// How far it's open. The words of the song have the room otherwise.
    pub open: f32,
    /// Letters of the longest that's there until it closes.
    pub letters: usize,
    /// Seconds until something about it changes, 0 while it moves.
    pub next: Option<f64>,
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

    /// The one that's called out, or comes next.
    pub fn called(&self, time: f64) -> Place {
        let gone = |i: usize| self.echoes[i].end + AFTER;
        // it follows the one before it right away
        let follows = |i: usize| {
            i > 0 && i < self.echoes.len() && self.echoes[i].line.at - gone(i - 1) < SOON
        };
        let from = |i: usize| {
            let at = self.echoes[i].line.at;
            let before = i.checked_sub(1).map_or(f64::MIN, gone);
            // it doesn't wait for another one that's still there
            if follows(i) { before } else { (at - AHEAD).max(before) }.min(at)
        };
        let after = (0..self.echoes.len()).find(|i| from(*i) > time);
        let next = after.map(|i| from(i) - time);
        let count = after.unwrap_or(self.echoes.len());
        let Some(which) = count.checked_sub(1) else { return Place { next, ..Place::default() } };
        let first = (0..=which).rev().find(|i| !follows(*i)).unwrap_or(0);
        let last = (which + 1..).take_while(|i| follows(*i)).last().unwrap_or(which);
        let long = self.echoes[first..=last].iter().map(|e| e.line.words.chars().count());
        let letters = long.max().unwrap_or(0);
        let opened = from(first);
        let opens = ((time - opened) / OPENS).min(1.0);
        let Echo { line, .. } = &self.echoes[which];
        let gone = gone(which);
        if time >= gone {
            let closes = (1.0 - (time - gone) / OPENS).max(0.0);
            let next = if closes > 0.0 { Some(0.0) } else { next };
            return Place { call: None, open: smooth(closes), letters, next };
        }
        let end = &self.echoes[which].end;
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
        let moves = seen < 1.0 || opens < 1.0 || time >= line.at && time < *end;
        let call = Some(Called { which, seen: seen as f32, sung: sung as f32 });
        let next = Some(if moves { 0.0 } else { changes });
        Place { call, open: smooth(opens), letters, next }
    }
}

/// Slow at both ends.
fn smooth(t: f64) -> f32 {
    (t * t * (3.0 - 2.0 * t)) as f32
}

/// The words of a song, for the player and for the small island.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub player: Shown,
    pub small: Shown,
    /// And for the big player.
    pub large: Shown,
}

impl Heard {
    pub fn new(l: &Lyrics, s: &Settings) -> Self {
        let (player, small, large) = Self::ways(s);
        let shown = |how| Shown::new(l, how, s.censor);
        let mut large = shown(large);
        // a song of nothing but adlibs has no line they could be below
        if !large.echoes.is_empty() && large.words.lines.iter().all(|l| l.words.is_empty()) {
            large = shown(Adlibs::Within);
        }
        Self { player: shown(player), small: shown(small), large }
    }

    /// What's called out on the small island, in step with its words. Nothing if
    /// this song has none of it.
    pub fn called(&self, time: f64) -> Option<Place> {
        (!self.small.echoes.is_empty()).then(|| self.small.called(time + EARLY))
    }

    /// Where each of them has what's called out.
    pub fn ways(s: &Settings) -> (Adlibs, Adlibs, Adlibs) {
        let player = if s.calls { Adlibs::Within } else { Adlibs::Hidden };
        let room = s.extras.has(Extra::Bars) && s.small.contains(&Thing::Bars);
        let small = match s.adlibs {
            // without bars there's no such place
            Adlibs::Apart if !room => Adlibs::Within,
            how => how,
        };
        let large = if s.calls && s.aside { Adlibs::Apart } else { player };
        (player, small, large)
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
    fn a_song_of_nothing_but_adlibs_is_there_on_the_big_player() {
        let set = Settings::default();
        let heard = |all: &[&str]| {
            let lines = all.iter().enumerate().map(|(i, w)| line(10.0 * i as f64, w)).collect();
            Heard::new(&song(lines), &set).large
        };
        let only = heard(&["(oh yeah)", "(what)"]);
        assert_eq!((only.words.lines[1].words.as_str(), only.echoes.len()), ("(what)", 0));
        let both = heard(&["(oh yeah)", "One (what)"]);
        assert_eq!((both.words.lines.len(), both.echoes.len()), (1, 2));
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
        let at = |t: f64| {
            let p = s.called(t);
            (p.call, p.next)
        };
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
    fn their_place_stays_open_while_more_of_them_follow() {
        let song = |second: f64| {
            let l = song(vec![line(10.0, "(hey)"), line(second, "(you)"), line(60.0, "On")]);
            Shown::new(&l, Adlibs::Apart, Censor::Off)
        };
        let s = song(18.0);
        // it opens for the first, and the second one waits there right away
        let (closed, open) = (s.called(6.4), s.called(8.0));
        assert_eq!((closed.open, open.open), (0.0, 1.0));
        for t in 0..90 {
            let p = s.called(9.0 + t as f64 / 10.0);
            assert_eq!(p.open, 1.0, "{t}");
        }
        let p = s.called(12.0).call.unwrap();
        assert_eq!((p.which, p.seen, p.sung), (1, 1.0, 0.0));
        let last = s.called(20.0);
        assert_eq!((last.call, last.open, last.next), (None, 0.0, None));
        // one that comes much later doesn't
        let s = song(40.0);
        let p = s.called(12.0);
        assert_eq!((p.call, p.open, p.next), (None, 0.0, Some(24.5)));
        // on its way it says so
        let p = s.called(36.7);
        assert!(p.open > 0.0 && p.open < 1.0 && p.next == Some(0.0));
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
        assert_eq!(Heard::ways(&s), (Adlibs::Hidden, Adlibs::Within, Adlibs::Hidden));
        s.calls = true;
        assert_eq!(Heard::ways(&s).2, Adlibs::Apart);
        s.aside = false;
        assert_eq!(Heard::ways(&s).2, Adlibs::Within);
        s.adlibs = Adlibs::Hidden;
        assert_eq!(Heard::ways(&s).1, Adlibs::Hidden);
    }

    #[test]
    fn two_in_a_row_follow_each_other() {
        let l = song(vec![line(10.0, "(hey) go (you)"), line(20.0, "On")]);
        let s = Shown::new(&l, Adlibs::Apart, Censor::Off);
        let which = |t: f64| s.called(t).call.map(|c| c.which);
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
        assert_eq!(s.called(9.0).call.unwrap().sung, 0.0);
        assert_eq!(s.called(11.0).call.unwrap().sung, 3.0);
    }
}
