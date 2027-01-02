//! The words of a song and when each of them is sung. They come from lrclib.net
//! or Lastwave, whoever has more of them. Nothing here is guessed: without times for its
//! words, a line lights up as a whole.

use serde_json::{Value, json};

use crate::day::maps::TILES;
use crate::music::adlibs::Echo;
use crate::music::genius;
use crate::setup::settings::{EARLY as MOST, Lines, Sung};

/// Who has them. Nothing is asked unless you put them on the island.
pub const LRCLIB: &str = "https://lrclib.net";
pub const LASTWAVE: &str = "https://clashgram.org";

/// How the island introduces itself to a site. Lastwave and OpenStreetMap want to know
/// where to find whoever asks, so they get the address of the code as well.
pub fn introduction(address: &str) -> String {
    let name = concat!("Island/", env!("CARGO_PKG_VERSION"));
    let is = |site: &str| address.strip_prefix(site).is_some_and(|rest| rest.starts_with('/'));
    let asks = is(LASTWAVE) || is(TILES);
    if asks { format!("{name} (+https://github.com/Bluejutzu/island)") } else { name.into() }
}
/// Versions of a song this many seconds longer or shorter have other times.
const NEAR: f64 = 3.0;
/// With this many times the letters, a verse or so is missing from the others.
const MORE: f32 = 1.1;
/// Seconds the next line takes to roll in, unless it's a fast song.
const ROLL: f64 = 0.26;
/// Room for words is made this much before them, and stays over breaks up to that
/// long. A line takes this long at most if nobody knows better.
const SOON: f64 = 0.7;
const BREAK: f64 = 7.0;
const LASTS: f64 = 9.0;
/// Everything is this much early. The eye needs a moment.
pub const EARLY: f64 = 0.05;
/// After a line, this many seconds without the next one are only music.
const PAUSE: f64 = 6.0;

/// Letters of a line and when they are sung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    /// Counted in letters.
    pub from: usize,
    pub to: usize,
    pub start: f64,
    pub end: f64,
}

/// What it says can be nothing, while only the music plays.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    /// In seconds.
    pub at: f64,
    pub words: String,
    /// Empty if nobody knows more than when the line starts.
    pub beats: Vec<Beat>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lyrics {
    pub lines: Vec<Line>,
    /// What others sing behind them at the same time.
    pub echoes: Vec<Echo>,
}

/// How far the song is in its words.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moment {
    /// The line that's sung, or -1 before the first, on its way from the last.
    pub at: f32,
    /// How many of its letters are sung, if that's known.
    pub sung: Option<f32>,
    /// The letters of the word that's sung, and for how many seconds it has been.
    pub word: Option<(usize, usize, f32)>,
    /// How far along the line is, from 0 to 1.
    pub along: f32,
    /// Something moves right now, or in that many seconds.
    pub moves: bool,
    pub next: Option<f64>,
}

impl Moment {
    pub fn line(&self) -> Option<usize> {
        let line = self.at.ceil();
        (line >= 0.0).then_some(line as usize)
    }
}

impl Lyrics {
    fn new(mut lines: Vec<(Line, Option<f64>)>) -> Option<Self> {
        lines.sort_by(|a, b| a.0.at.total_cmp(&b.0.at));
        let mut all: Vec<Line> = Vec::new();
        let starts: Vec<_> = lines.iter().map(|(l, _)| l.at).collect();
        for (i, (line, end)) in lines.into_iter().enumerate() {
            all.push(line);
            if let (Some(end), Some(next)) = (end, starts.get(i + 1))
                && next - end > PAUSE
            {
                all.push(Line { at: end + 0.5, ..Line::default() });
            }
        }
        all.iter().any(|l| !l.words.is_empty()).then_some(Self { lines: all, echoes: Vec::new() })
    }

    /// Reads `[01:23.45] words`, with one or more times in front.
    pub fn parse(text: &str) -> Option<Self> {
        let mut lines = Vec::new();
        for line in text.lines() {
            let (mut rest, mut times) = (line.trim(), Vec::new());
            while let Some((time, after)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
                let Some(at) = seconds(time) else { break };
                times.push(at);
                rest = after.trim_start();
            }
            let words = tidy(rest);
            let line = |at| (Line { at, words: words.clone(), beats: Vec::new() }, None);
            lines.extend(times.into_iter().map(line));
        }
        Self::new(lines)
    }

    /// Something to look at in the settings. It starts over again and again.
    pub fn sample() -> Self {
        let line = |at: f64, words: &str| {
            let pace = [0.16, 0.13, 0.19, 0.12, 0.22];
            let mut time = at;
            let all: Vec<_> = words
                .split(' ')
                .enumerate()
                .map(|(i, w)| {
                    let start = time;
                    time += pace[i % pace.len()] + 0.028 * w.len() as f64;
                    (w.to_owned(), start, Some(time))
                })
                .collect();
            let words = words.to_owned();
            Line { at, beats: beats(&words, &all, None), words }
        };
        let lines = vec![
            line(0.3, "Lights on the water and the night is young"),
            line(3.0, "Quick little words running off of my tongue"),
            line(5.7, "Every one lands right (yeah) when it’s sung (that’s right)"),
            line(9.4, "Then we go around"),
        ];
        Self { lines, echoes: Vec::new() }
    }

    /// To read it again later without asking anyone. Times are in milliseconds.
    pub fn write(&self) -> Value {
        let ms = |s: f64| (s * 1000.0).round() as i64;
        let line = |l: &Line| {
            let beat = |b: &Beat| json!([b.from, b.to, ms(b.start), ms(b.end)]);
            json!([ms(l.at), l.words, l.beats.iter().map(beat).collect::<Vec<_>>()])
        };
        json!({
            "lines": self.lines.iter().map(line).collect::<Vec<_>>(),
            "echoes": self.echoes.iter().map(|e| json!([ms(e.end), line(&e.line)])).collect::<Vec<_>>(),
        })
    }

    pub fn read(kept: &Value) -> Option<Self> {
        let time = |v: &Value| Some(v.as_i64()? as f64 / 1000.0);
        let line = |v: &Value| {
            let beat = |b: &Value| {
                let (from, to) = (b[0].as_u64()? as usize, b[1].as_u64()? as usize);
                Some(Beat { from, to, start: time(&b[2])?, end: time(&b[3])? })
            };
            let beats = v[2].as_array()?.iter().map(beat).collect::<Option<_>>()?;
            Some(Line { at: time(&v[0])?, words: v[1].as_str()?.into(), beats })
        };
        let echo = |e: &Value| Some(Echo { end: time(&e[0])?, line: line(&e[1])? });
        let lines = kept["lines"].as_array()?.iter().map(line).collect::<Option<Vec<_>>>()?;
        let echoes = kept["echoes"].as_array()?.iter().map(echo).collect::<Option<_>>()?;
        (!lines.is_empty()).then_some(Self { lines, echoes })
    }

    /// Whether anyone took the time to say when each word is sung.
    pub fn has_beats(&self) -> bool {
        let some = self.lines.iter().filter(|l| !l.beats.is_empty()).count();
        some > 0 && some * 2 >= self.lines.iter().filter(|l| !l.words.is_empty()).count()
    }

    /// How many letters are sung in all. A second line at the same time is often a
    /// translation, so it doesn't count.
    fn letters(&self) -> usize {
        let many = |l: &Line| l.words.chars().filter(|c| c.is_alphanumeric()).count();
        let again = |i: usize| i > 0 && self.lines[i - 1].at == self.lines[i].at;
        let lines = (0..self.lines.len()).filter(|i| !again(*i)).map(|i| many(&self.lines[i]));
        lines.chain(self.echoes.iter().map(|e| many(&e.line))).sum()
    }

    pub fn words(&self, i: usize) -> &str {
        self.lines.get(i).map_or("", |l| &l.words)
    }

    /// That time, or that of the next words if nothing is sung then. For where
    /// there should always be something to look at.
    pub fn with_words(&self, time: f64) -> f64 {
        let blank = |i: usize| self.words(i).trim().is_empty();
        let now = self.moment(time).line();
        if now.is_some_and(|i| !blank(i)) {
            return time;
        }
        let mut all = (0..self.lines.len()).filter(|i| !blank(*i));
        let next = all.clone().find(|i| now.is_none_or(|n| *i > n)).or_else(|| all.next_back());
        next.map_or(time, |i| self.lines[i].at + 0.5)
    }

    /// Whether there are words right now, or soon enough that it's not worth making
    /// room for anything else.
    pub fn sings(&self, time: f64) -> bool {
        let time = time + EARLY;
        let n = self.lines.partition_point(|l| l.at <= time);
        let next = self.lines[n..].iter().find(|l| !l.words.trim().is_empty()).map(|l| l.at);
        if next.is_some_and(|at| at - time <= SOON) {
            return true;
        }
        let Some(line) = n.checked_sub(1).map(|i| &self.lines[i]) else { return false };
        // it's known when the last word ends, or they are gone after a while
        let over = match line.beats.last() {
            _ if line.words.trim().is_empty() => line.at,
            Some(b) => b.end,
            None => line.at + LASTS,
        };
        time < over + 1.0 || next.is_some_and(|at| at - over <= BREAK)
    }

    pub fn moment(&self, time: f64) -> Moment {
        let time = time + EARLY;
        let i = self.lines.partition_point(|l| l.at <= time);
        let next = self.lines.get(i).map(|l| l.at - time);
        let Some(line) = i.checked_sub(1).map(|i| &self.lines[i]) else {
            return Moment { at: -1.0, next, ..Moment::default() };
        };
        // the last one takes a while as well
        let long = next.map_or(5.0, |n| n + time - line.at);
        let gone = time - line.at;
        // fast songs have no time for a slow roll
        let roll = ROLL.min(long * 0.4);
        let part = (gone / roll).min(1.0) as f32;
        let rolled = 1.0 - (1.0 - part).powi(3);
        let mut m = Moment {
            at: (i - 1) as f32 - 1.0 + rolled,
            along: (gone / long).clamp(0.0, 1.0) as f32,
            moves: part < 1.0,
            next,
            ..Moment::default()
        };
        let Some(first) = line.beats.first() else { return m };
        let b = line.beats.partition_point(|b| b.start <= time);
        let Some(beat) = b.checked_sub(1).map(|b| line.beats[b]) else {
            m.sung = Some(first.from as f32);
            m.next = Some(first.start - time);
            return m;
        };
        let part = ((time - beat.start) / (beat.end - beat.start).max(0.04)).min(1.0);
        m.sung = Some(beat.from as f32 + (beat.to - beat.from) as f32 * part as f32);
        // syllables have a time of their own, but are no words
        let letters: Vec<char> = line.words.chars().collect();
        let gap = |i: &usize| letters.get(*i).is_none_or(|c| c.is_whitespace());
        let from = (0..beat.from).rev().find(gap).map_or(0, |i| i + 1);
        let to = (beat.from..=letters.len()).find(gap).unwrap_or(letters.len());
        let since = line.beats.iter().find(|b| b.from >= from).map_or(beat.start, |b| b.start);
        m.word = Some((from, to, (time - since) as f32));
        m.moves |= part < 1.0;
        m.next = [line.beats.get(b).map(|b| b.start - time), next].into_iter().flatten().next();
        m
    }
}

fn tidy(words: &str) -> String {
    let words: String = words.chars().filter(|c| !c.is_control()).take(200).collect();
    words.trim().to_owned()
}

/// Finds each of the words in the line. The times are of no use if one isn't there.
fn beats(line: &str, all: &[(String, f64, Option<f64>)], end: Option<f64>) -> Vec<Beat> {
    let letters: Vec<char> = line.chars().collect();
    let mut at = 0;
    let mut list: Vec<Beat> = Vec::new();
    for (i, (word, start, stop)) in all.iter().enumerate() {
        let word: Vec<char> = word.trim().chars().collect();
        if word.is_empty() {
            continue;
        }
        let Some(from) = (at..letters.len()).find(|i| letters[*i..].starts_with(&word)) else {
            return Vec::new();
        };
        at = from + word.len();
        let next = all.get(i + 1).map(|w| w.1);
        let end = stop.or(next).or(end).unwrap_or(start + 0.4).min(next.unwrap_or(f64::MAX));
        list.push(Beat { from, to: at, start: *start, end: end.max(*start) });
    }
    if list.is_sorted_by(|a, b| a.start <= b.start) { list } else { Vec::new() }
}

fn seconds(time: &str) -> Option<f64> {
    let (minutes, seconds) = time.split_once(':')?;
    let (minutes, seconds) = (minutes.parse::<u32>().ok()?, seconds.parse::<f64>().ok()?);
    (0.0..60.0).contains(&seconds).then_some(minutes as f64 * 60.0 + seconds)
}

/// A song to look for: title, artist and how long it is, to tell versions apart.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub title: String,
    pub artist: String,
    pub length: f64,
    pub from: Lines,
    /// Only the times of whole lines are needed.
    pub lines: bool,
}

/// Seconds the lyrics of some songs come earlier than those of all others, or later below
/// 0. Whoever was changed last is first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Timings(Vec<Timing>);

#[derive(Clone, Debug, PartialEq)]
struct Timing {
    title: String,
    artist: String,
    length: f64,
    early: f32,
}

/// Nobody sets more songs right than this.
const TIMED: usize = 1000;

impl Timings {
    pub fn parse(text: &str) -> Self {
        let read = |line: &str| {
            let mut parts = line.split('\t');
            let early = parts.next()?.parse().ok().filter(|e: &f32| e.is_finite())?;
            let length = parts.next()?.parse().ok()?;
            let (title, artist) = (parts.next()?.into(), parts.next()?.into());
            Some(Timing { title, artist, length, early: early.clamp(-MOST, MOST) })
        };
        Self(text.lines().filter_map(read).take(TIMED).collect())
    }

    pub fn write(&self) -> String {
        let line = |t: &Timing| {
            let [title, artist] = [&t.title, &t.artist].map(|w| w.replace(char::is_control, " "));
            format!("{:.1}\t{:.0}\t{title}\t{artist}\n", t.early, t.length)
        };
        self.0.iter().map(line).collect()
    }

    pub fn of(&self, song: &Wanted) -> f32 {
        self.0.iter().find(|t| t.is_of(song)).map_or(0.0, |t| t.early)
    }

    pub fn set(&mut self, song: &Wanted, early: f32) {
        self.0.retain(|t| !t.is_of(song));
        if early != 0.0 {
            let (title, artist) = (song.title.clone(), song.artist.clone());
            self.0.insert(0, Timing { title, artist, length: song.length, early });
            self.0.truncate(TIMED);
        }
    }
}

impl Timing {
    fn is_of(&self, song: &Wanted) -> bool {
        let same = |a: &str, b: &str| a == b.replace(char::is_control, " ") || a == b;
        // another version is sung at other times
        let near = (self.length - song.length).abs() < 2.0;
        near && same(&self.title, &song.title) && same(&self.artist, &song.artist)
    }
}

/// What to ask for, one after the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Page {
    /// One song of lrclib.net, or everything it found.
    One,
    All,
    Lastwave,
}

impl Wanted {
    pub fn new(title: &str, artist: &str, length: f64, from: Lines, how: Sung) -> Self {
        let (title, artist) = (title.to_owned(), artist.to_owned());
        Self { title, artist, length, from, lines: how == Sung::Line }
    }

    /// What's written into the file with its words, to tell it from all others.
    pub fn key(&self) -> String {
        let Self { title, artist, length, from, lines } = self;
        // those kept from before both were compared are looked up again
        let from = if *from == Lines::Both { "the better one" } else { from.word() };
        format!("{title}\n{artist}\n{length:.0}\n{from}\n{lines}")
    }

    /// Whether it's the same version of the same song, whatever was asked for.
    pub fn is_same_song(&self, other: &Self) -> bool {
        let near = (self.length - other.length).abs() < 2.0;
        near && self.title == other.title && self.artist == other.artist
    }

    /// The best there is, of whoever may be asked.
    pub fn find(&self, mut get: impl FnMut(Page, &str) -> Option<Vec<u8>>) -> Option<Lyrics> {
        let mut ask = |page| self.read(page, &get(page, &self.address(page))?);
        let one = (self.from != Lines::Lastwave).then(|| ask(Page::One)).flatten();
        let other = (self.from != Lines::Lrclib).then(|| ask(Page::Lastwave)).flatten();
        // it's a long page, and only worth it if one of them came up short
        let all = match (&one, &other) {
            _ if self.from == Lines::Lastwave => None,
            (Some(_), Some(_)) => None,
            (Some(l), None) if self.is_enough(l) => None,
            _ => ask(Page::All),
        };
        self.best([one, other, all].into_iter().flatten())
    }

    /// The first of them, unless another one has clearly more words, or about as many
    /// and says when each is sung.
    fn best(&self, all: impl Iterator<Item = Lyrics>) -> Option<Lyrics> {
        all.reduce(|best, l| {
            let (new, old) = (l.letters() as f32, best.letters() as f32);
            let as_many = new * MORE >= old && !self.lines;
            let beats = l.has_beats() && !best.has_beats();
            if new > old * MORE || as_many && beats { l } else { best }
        })
    }

    fn address(&self, page: Page) -> String {
        let (title, artist) = genius::plainly(&self.title, &self.artist);
        let (title, artist) = (encoded(&title), encoded(&artist));
        let long = self.length.round();
        let song = format!("track_name={title}&artist_name={artist}");
        match page {
            Page::One => format!("{LRCLIB}/api/get?{song}&duration={long}"),
            Page::All => format!("{LRCLIB}/api/search?{song}"),
            Page::Lastwave => {
                format!("{LASTWAVE}/v1/lyrics?title={title}&artist={artist}&duration={long}")
            }
        }
    }

    /// The words on a page of the version that's as long as this one.
    fn read(&self, page: Page, text: &[u8]) -> Option<Lyrics> {
        let text: Value = serde_json::from_slice(text).ok()?;
        let near = |seconds: Option<f64>| (seconds.unwrap_or(f64::MAX) - self.length).abs();
        match page {
            Page::Lastwave => {
                let long = text["durationMs"].as_f64().map(|d| d / 1000.0);
                (near(long) <= NEAR).then(|| lastwave(&text))?
            }
            Page::One | Page::All => {
                let one = std::slice::from_ref(&text);
                let all = text.as_array().map_or(one, |a| a.as_slice());
                let fits = |v: &&Value| near(v["duration"].as_f64()) <= NEAR;
                let better = |v: &&Value| {
                    let beats = v["hasWordSync"].as_bool() == Some(true) && !self.lines;
                    (!beats as u8 as f64) * 10.0 + near(v["duration"].as_f64())
                };
                let mut all: Vec<_> = all.iter().filter(fits).collect();
                all.sort_by(|a, b| better(a).total_cmp(&better(b)));
                self.best(all.into_iter().filter_map(lrclib))
            }
        }
    }

    /// No other page can have anything better.
    fn is_enough(&self, l: &Lyrics) -> bool {
        self.lines || l.has_beats()
    }
}

fn lrclib(v: &Value) -> Option<Lyrics> {
    let file = v["lyricsfile"].as_str().filter(|_| v["hasWordSync"] == true).and_then(lyricsfile);
    file.or_else(|| v["syncedLyrics"].as_str().and_then(Lyrics::parse))
}

fn lastwave(v: &Value) -> Option<Lyrics> {
    let time = |v: &Value| v.as_f64().map(|t| t / 1000.0);
    let all = v["lines"].as_array()?.iter();
    // who sings in the background would only push the others away
    let (mut behind, mut all): (Vec<_>, Vec<_>) = all.partition(|l| l["isBg"] == true);
    // unless there's nobody else
    if all.iter().all(|l| l["text"].as_str().is_none_or(|t| t.trim().is_empty())) {
        std::mem::swap(&mut behind, &mut all);
    }
    let line = |l: &Value| {
        let (words, end) = (tidy(l["text"].as_str()?), time(&l["end"]));
        let none = Vec::new();
        let all = l["words"].as_array().unwrap_or(&none).iter();
        let word =
            |w: &Value| Some((w["text"].as_str()?.into(), time(&w["start"])?, time(&w["end"])));
        let all: Option<Vec<_>> = all.map(word).collect();
        let beats = beats(&words, &all.unwrap_or_default(), end);
        Some((Line { at: time(&l["start"])?, words, beats }, end))
    };
    let echo = |l: &Value| {
        let (mut line, end) = line(l)?;
        // they come in brackets or without
        let plain = |c: char| matches!(c, '(' | ')' | ' ');
        if line.words.starts_with('(') && line.words.ends_with(')') {
            let words = line.words.trim_matches(plain).to_owned();
            for b in &mut line.beats {
                (b.from, b.to) = (b.from.saturating_sub(1), (b.to - 1).min(words.chars().count()));
            }
            line.words = words;
        }
        let end = line.beats.last().map(|b| b.end).or(end).unwrap_or(line.at + 2.0);
        (!line.words.is_empty()).then_some(Echo { line, end })
    };
    let echoes = behind.into_iter().filter_map(echo).collect();
    Some(Lyrics { echoes, ..Lyrics::new(all.into_iter().filter_map(line).collect())? })
}

/// The format of lrclib.net: YAML, always written the same way.
fn lyricsfile(text: &str) -> Option<Lyrics> {
    #[derive(Default)]
    struct Read {
        words: String,
        start: Option<f64>,
        end: Option<f64>,
        all: Vec<(String, f64, Option<f64>)>,
    }
    let mut lines: Vec<Read> = Vec::new();
    // `true` while it's about a word
    let mut word = false;
    for row in text.lines().skip_while(|l| l.trim_end() != "lines:").skip(1) {
        let inner = row.trim_start();
        let deep = row.len() - inner.len();
        // the list is over
        if deep == 0 && !inner.starts_with('-') {
            break;
        }
        let (starts, rest) = inner.strip_prefix("- ").map_or((false, inner), |r| (true, r));
        if starts {
            word = deep > 0;
            if word {
                lines.last_mut()?.all.push((String::new(), f64::NAN, None));
            } else {
                lines.push(Read::default());
            }
        }
        let Some((key, value)) = rest.split_once(':') else { continue };
        // `start_ms` of a line can also come after its words
        let word = word && (deep > 2 || starts);
        let line = lines.last_mut()?;
        let time = value.trim().parse::<f64>().ok().map(|t| t / 1000.0);
        match (key, line.all.last_mut().filter(|_| word)) {
            ("text", Some(w)) => w.0 = unquoted(value),
            ("start_ms", Some(w)) => w.1 = time?,
            ("end_ms", Some(w)) => w.2 = time,
            ("text", None) => line.words = tidy(&unquoted(value)),
            ("start_ms", None) => line.start = time,
            ("end_ms", None) => line.end = time,
            _ => {}
        }
    }
    let line = |r: Read| {
        let beats = beats(&r.words, &r.all, r.end);
        Some((Line { at: r.start?, words: r.words, beats }, r.end))
    };
    Lyrics::new(lines.into_iter().filter_map(line).collect())
}

fn unquoted(value: &str) -> String {
    let v = value.trim();
    let within = |q: char| v.strip_prefix(q).and_then(|v| v.strip_suffix(q));
    if let Some(v) = within('\'') {
        return v.replace("''", "'");
    }
    // the same as in JSON, but for a few that no song needs
    within('"').map_or(v.into(), |inner| serde_json::from_str(v).unwrap_or(inner.into()))
}

pub fn encoded(words: &str) -> String {
    let mut out = String::new();
    for b in words.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOME: &str = "[ar: Harbour Lights]\n[00:10.00] Low tide\n[00:12.50]\n\
                        [00:15.00][01:15.00] Out with the boats\nno time\n[00:99.00] wrong";
    const FILE: &str = "version: '1.0'\nmetadata:\n  title: Low Tide\nlines:\n\
        - text: Look, it's low\n  start_ms: 1000\n  end_ms: 2000\n  words:\n\
        \x20 - text: 'Look, '\n    start_ms: 1000\n  - text: 'it''s '\n    start_ms: 1400\n\
        \x20 - text: low\n    start_ms: 1500\n    end_ms: 1900\n\
        - text: '- Go: now'\n  start_ms: 12000\n  end_ms: 13000\nplain: |-\n  Look\n- text: no";

    fn wanted(from: Lines, how: Sung) -> Wanted {
        let title = "Pothole (feat. Jaden Smith) - Remastered 2019";
        Wanted::new(title, "Tyler, The Creator", 200.4, from, how)
    }

    #[test]
    fn it_can_be_read_again() {
        let words = Lyrics::sample();
        let again = Lyrics::read(&words.write()).unwrap();
        assert_eq!(again.write(), words.write());
        for (a, b) in again.lines.iter().zip(&words.lines) {
            assert_eq!((&a.words, a.beats.len()), (&b.words, b.beats.len()));
            assert!((a.at - b.at).abs() < 0.001);
            assert!(a.beats.iter().zip(&b.beats).all(|(a, b)| (a.end - b.end).abs() < 0.001));
        }
        assert_eq!(Lyrics::read(&json!({ "lines": [["x"]] })), None);
    }

    #[test]
    fn there_are_always_words_to_show() {
        let l = Lyrics::parse("[00:10.00]One\n[00:14.00]\n[00:30.00]Two\n[00:34.00]").unwrap();
        let shows = |time| {
            let line = l.moment(l.with_words(time)).line().unwrap();
            l.words(line).to_owned()
        };
        for (time, words) in
            [(0.0, "One"), (12.0, "One"), (20.0, "Two"), (31.0, "Two"), (90.0, "Two")]
        {
            assert_eq!(shows(time), words, "{time}");
        }
        assert_eq!(l.with_words(12.0), 12.0);
    }

    #[test]
    fn only_lastwave_gets_our_address() {
        let name = concat!("Island/", env!("CARGO_PKG_VERSION"));
        let long = format!("{name} (+https://github.com/Bluejutzu/island)");
        assert_eq!(introduction("https://clashgram.org/v1/lyrics?title=a"), long);
        assert_eq!(introduction("https://tile.openstreetmap.org/1/0/0.png"), long);
        for other in [
            "https://lrclib.net/api/get",
            "https://clashgram.org.example/v1",
            "https://github.com/x",
        ] {
            assert_eq!(introduction(other), name);
        }
    }

    #[test]
    fn reads_lines_with_their_times() {
        let l = Lyrics::parse(SOME).unwrap();
        let times: Vec<_> = l.lines.iter().map(|l| l.at).collect();
        assert_eq!(times, [10.0, 12.5, 15.0, 75.0]);
        assert_eq!((l.words(0), l.words(1), l.words(3)), ("Low tide", "", "Out with the boats"));
        let line = |t: f64| l.moment(t).line();
        assert_eq!((line(9.9), line(10.0), line(80.0)), (None, Some(0), Some(3)));
        // nobody knows when its words are sung, so nothing is made up
        let m = l.moment(11.0);
        assert!(!l.has_beats() && m.sung.is_none() && m.word.is_none() && !m.moves);
        assert!((m.next.unwrap() - 1.45).abs() < 0.01 && l.moment(100.0).next.is_none());
        assert_eq!((Lyrics::parse(""), Lyrics::parse("[00:01.00] \nwords")), (None, None));
    }

    #[test]
    fn follows_each_word() {
        let l = lyricsfile(FILE).unwrap();
        let words: Vec<_> = l.lines.iter().map(|l| (l.at, l.words.as_str())).collect();
        // ten seconds of music are a line of their own
        assert_eq!(words, [(1.0, "Look, it's low"), (2.5, ""), (12.0, "- Go: now")]);
        let at = |t: f64| l.moment(t - EARLY);
        assert_eq!(at(1.2).sung, Some(2.5));
        assert_eq!(at(1.45).word.map(|(a, b, _)| (a, b)), Some((6, 10)));
        assert_eq!(at(1.95).sung, Some(14.0));
        assert!((at(1.95).word.unwrap().2 - 0.45).abs() < 0.001);
        assert!(at(1.45).moves && !at(1.95).moves);
        // the line after it rolls in
        assert!((0.0..0.9).contains(&at(2.52).at) && at(3.0).at == 1.0);
        assert_eq!((at(12.5).sung, at(12.5).line()), (None, Some(2)));
    }

    #[test]
    fn the_sample_lights_every_word() {
        let l = Lyrics::sample();
        assert!(l.lines.iter().all(|l| l.beats.len() == l.words.split(' ').count()));
        let ends = l.lines.windows(2).all(|w| w[0].beats.last().unwrap().end < w[1].at);
        assert!(ends && l.has_beats());
    }

    #[test]
    fn syllables_belong_to_a_word() {
        let word = |w: &str, at: f64| (w.to_string(), at, None);
        let all = [word("Fe", 1.0), word("ver ", 1.2), word("dream", 1.4)];
        let l = Line {
            at: 1.0,
            words: "Fever dream".into(),
            beats: beats("Fever dream", &all, Some(2.0)),
        };
        let l = Lyrics { lines: vec![l], echoes: Vec::new() };
        assert_eq!(
            l.moment(1.3 - EARLY).word.map(|(a, b, t)| (a, b, t > 0.29)),
            Some((0, 5, true))
        );
        // words that aren't in the line, or in no order
        assert!(beats("Fever dream", &[word("Fewer", 1.0)], None).is_empty());
        assert!(beats("a b", &[word("a", 2.0), word("b", 1.0)], None).is_empty());
    }

    #[test]
    fn asks_for_the_song_only() {
        let w = wanted(Lines::Both, Sung::Word);
        let song = "track_name=Pothole&artist_name=Tyler%20The%20Creator";
        assert_eq!(w.address(Page::One), format!("https://lrclib.net/api/get?{song}&duration=200"));
        assert_eq!(w.address(Page::All), format!("https://lrclib.net/api/search?{song}"));
        assert_eq!(
            w.address(Page::Lastwave),
            "https://clashgram.org/v1/lyrics?title=Pothole&artist=Tyler%20The%20Creator&duration=200"
        );
        assert_eq!(encoded("Björk & co"), "Bj%C3%B6rk%20%26%20co");
    }

    #[test]
    fn asks_no_more_than_it_has_to() {
        let lines = r#"{"duration":200,"syncedLyrics":"[00:01.00] words"}"#;
        let asked = |from, how, one: Option<&str>| {
            let mut list = Vec::new();
            let found = wanted(from, how).find(|p, _| {
                list.push(p);
                one.filter(|_| p == Page::One).map(|t| t.as_bytes().to_vec())
            });
            assert_eq!(found.is_some(), one.is_some() && from != Lines::Lastwave);
            list
        };
        let (one, all, other) = (Page::One, Page::All, Page::Lastwave);
        assert_eq!(asked(Lines::Both, Sung::Line, Some(lines)), [one, other]);
        // Lastwave doesn't know it, so there may be another version
        assert_eq!(asked(Lines::Both, Sung::Word, Some(lines)), [one, other, all]);
        assert_eq!(asked(Lines::Both, Sung::Word, None), [one, other, all]);
        assert_eq!(asked(Lines::Lrclib, Sung::One, Some(lines)), [one, all]);
        assert_eq!(asked(Lines::Lastwave, Sung::Word, Some(lines)), [other]);
    }

    #[test]
    fn the_one_with_more_words_wins() {
        let lrclib = |words: &str| format!(r#"{{"duration":200,"syncedLyrics":"{words}"}}"#);
        let lastwave = |beats: bool, words: &[&str]| {
            let line = |(i, w): (usize, &&str)| {
                let at = 1000 + i * 3000;
                let word = format!(r#"{{"text":"{w}","start":{at}}}"#);
                let all = if beats { word.as_str() } else { "" };
                format!(r#"{{"start":{at},"end":{},"text":"{w}","words":[{all}]}}"#, at + 2000)
            };
            let lines = words.iter().enumerate().map(line).collect::<Vec<_>>().join(",");
            format!(r#"{{"durationMs":200000,"lines":[{lines}]}}"#)
        };
        let two = lrclib("[00:01.00] low tide\\n[00:04.00] high tide");
        let found = |how, one: &str, other: &str| {
            let l = wanted(Lines::Both, how).find(|p, _| match p {
                Page::One => Some(one.as_bytes().to_vec()),
                Page::Lastwave => Some(other.as_bytes().to_vec()),
                Page::All => panic!("both had something"),
            });
            l.map(|l| (l.lines.len(), l.has_beats())).unwrap()
        };
        // a verse more is worth more than when each word is sung
        let (short, same) = (lastwave(true, &["low tide"]), &["low tide", "high tide"]);
        assert_eq!(found(Sung::Word, &two, &short), (2, false));
        assert_eq!(found(Sung::Word, &two, &lastwave(true, same)), (2, true));
        let long = lastwave(false, &["low tide", "high tide", "no tide"]);
        assert_eq!(found(Sung::Word, &two, &long), (3, false));
        assert_eq!(found(Sung::Line, &two, &long), (3, false));
        // the same again in another language isn't more
        let twice = lrclib("[00:01.00] low tide\\n[00:01.00] marea baja\\n[00:04.00] high tide");
        assert_eq!(found(Sung::Word, &twice, &lastwave(true, same)), (2, true));
    }

    #[test]
    fn another_cut_is_another_song() {
        let w = wanted(Lines::Both, Sung::Word);
        let other = |length| Wanted { length, lines: true, ..w.clone() };
        assert!(w.is_same_song(&other(w.length + 1.0)) && !w.is_same_song(&other(w.length + 9.0)));
        assert!(!w.is_same_song(&Wanted { title: "Else".into(), ..w.clone() }));
    }

    #[test]
    fn takes_the_version_that_is_as_long() {
        let one =
            |length: f64, words: &str| format!(r#"{{"duration":{length},"syncedLyrics":{words}}}"#);
        let file = serde_json::to_string(FILE).unwrap();
        let beats = format!(
            r#"{{"duration":202,"hasWordSync":true,"syncedLyrics":"[00:01.00] no","lyricsfile":{file}}}"#
        );
        let all = [
            one(180.0, r#""[00:01.00] short""#),
            one(200.0, "null"),
            one(201.0, r#""[00:01.00] right, or so it was""#),
            beats,
        ];
        let page = format!("[{}]", all.join(","));
        let found = |how, page: &str| {
            let w = wanted(Lines::Both, how);
            let l = w.read(Page::All, page.as_bytes())?;
            Some((l.words(0).to_owned(), w.is_enough(&l)))
        };
        assert_eq!(found(Sung::Line, &page), Some(("right, or so it was".into(), true)));
        assert_eq!(found(Sung::Word, &page), Some(("Look, it's low".into(), true)));
        assert_eq!(found(Sung::Word, &all[2]), Some(("right, or so it was".into(), false)));
        assert_eq!((found(Sung::Word, &all[0]), found(Sung::Word, "[]")), (None, None));
    }

    #[test]
    fn reads_what_lastwave_sends() {
        let page = |length: u32| {
            format!(
                r#"{{"durationMs":{length},"syncType":"word","lines":[
                {{"start":1000,"end":2000,"text":"Would you","isBg":false,"words":[
                {{"text":"Would","start":1000,"end":1200}},{{"text":" you","start":1300}}]}},
                {{"start":1500,"end":2000,"text":"(oh)","isBg":true}},
                {{"start":3000,"end":4000,"text":"no words"}}]}}"#
            )
        };
        let w = wanted(Lines::Lastwave, Sung::One);
        let l = w.read(Page::Lastwave, page(200_000).as_bytes()).unwrap();
        assert_eq!(l.lines.len(), 2);
        let ends: Vec<_> = l.lines[0].beats.iter().map(|b| (b.from, b.to, b.end)).collect();
        assert_eq!(ends, [(0, 5, 1.2), (6, 9, 2.0)]);
        assert!(l.lines[1].beats.is_empty());
        assert_eq!(w.read(Page::Lastwave, page(91_000).as_bytes()), None);
        assert_eq!(l.echoes.len(), 1);
        // with nobody in front, those behind are the song
        let only = page(200_000).replace("\"isBg\":false", "\"isBg\":true");
        let only = only.replace("\"no words\"", "\"\"");
        let l = w.read(Page::Lastwave, only.as_bytes()).unwrap();
        assert_eq!((l.lines[0].words.as_str(), l.echoes.len()), ("Would you", 0));
    }

    #[test]
    fn room_is_only_there_while_someone_sings() {
        let l =
            Lyrics::parse("[00:10.00]One\n[00:14.00]\n[00:18.00]Two\n[00:22.00]\n[00:50.00]Three");
        let sings = |t: f64| l.as_ref().unwrap().sings(t);
        assert!(!sings(0.0) && !sings(8.0) && sings(9.6) && sings(12.0));
        // a short break isn't worth it, a long one is
        assert!(sings(15.0) && sings(20.0) && !sings(24.0) && !sings(40.0));
        assert!(sings(49.5) && sings(55.0) && !sings(70.0));
    }

    #[test]
    fn each_song_has_its_own_timing() {
        let song = |title: &str, length| {
            Wanted::new(title, "Harbour Lights", length, Lines::Both, Sung::Word)
        };
        let (tide, salt) = (song("Low Tide", 214.0), song("Salt\tWindow", 180.0));
        let mut t = Timings::default();
        assert_eq!(t.of(&tide), 0.0);
        t.set(&tide, 0.4);
        t.set(&salt, -1.2);
        t.set(&tide, 0.5);
        assert_eq!((t.of(&tide), t.of(&salt)), (0.5, -1.2));
        // the live one is another song
        assert_eq!(t.of(&song("Low Tide", 260.0)), 0.0);
        let again = Timings::parse(&t.write());
        assert_eq!((again.of(&tide), again.of(&salt)), (0.5, -1.2));
        // on time is nothing to keep
        t.set(&tide, 0.0);
        assert_eq!((t.of(&tide), t.0.len()), (0.0, 1));
        assert_eq!(Timings::parse("x\t1\ta\tb\n9\t1\ta\n9.0\t1\ta\tb").write(), "2.0\t1\ta\tb\n");
        for i in 0..TIMED + 5 {
            t.set(&song(&i.to_string(), 100.0), 0.1);
        }
        assert_eq!((t.0.len(), t.of(&salt)), (TIMED, 0.0));
    }
}
