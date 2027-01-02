//! A look back at the music of a week or a month. For those who want it, every song
//! that played is written down, on this PC only.

use crate::day::calendar::{date, days};
use crate::music::song::{Colour, PEACH, shades};
use crate::music::stats::Likeness;
use crate::music::week::{Day, Top, lasted, often};
use crate::pc::apps;

/// A month to look back on, the one before it to compare, and what's begun of the next.
const KEEPS: Day = 100;
const DAY: i64 = 86_400;
/// Less than this, and it only came by.
const TOUCHED: f32 = 5.0;
/// Whoever leaves a song before that didn't want it.
const SKIPS: f32 = 30.0;
/// More than this between two looks, and the PC was asleep.
const GAP: f32 = 3.0;
/// Between two songs of one go, in seconds.
const REST: i64 = 15 * 60;
/// So much there has to be to look back on it.
const ENOUGH: usize = 5;
/// How many are in a list.
const LIST: usize = 5;

/// One time a song played.
#[derive(Clone, Debug, PartialEq)]
pub struct Play {
    /// When it began, in seconds since 1970 by the clock on the wall.
    pub at: i64,
    pub seconds: f32,
    /// The colour of its cover, and the four that flow behind the song.
    pub colour: [u8; 3],
    pub flow: Option<[[u8; 3]; 4]>,
    pub app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    /// Something else showed that it's a song, such as its lyrics.
    pub song: bool,
}

/// Red, green and blue from `c8285a`.
fn hex(c: &str) -> Option<[u8; 3]> {
    let c = u32::from_str_radix(c, 16).ok()?;
    Some([c >> 16, c >> 8, c].map(|v| v as u8))
}

fn clean(text: &str) -> String {
    text.replace(['\t', '\r', '\n'], " ")
}

impl Play {
    fn read(line: &str) -> Option<Self> {
        let mut parts = line.split('\t');
        let mut next = || parts.next();
        let (at, seconds) = (next()?.parse().ok()?, next()?.parse::<f32>().ok()?);
        let c = next()?;
        let colour = hex(c.get(..6)?)?;
        let more = |i: usize| c.get(6 * i + 6..6 * i + 12).and_then(hex);
        let flow = more(0).zip(more(1)).zip(more(2).zip(more(3)));
        let flow = flow.map(|((a, b), (c, d))| [a, b, c, d]);
        let mut word = || next().map(String::from);
        let (app, title, artist, album) = (word()?, word()?, word()?, word()?);
        let fine = seconds.is_finite() && seconds >= 0.0 && !title.is_empty();
        let song = next() == Some("song");
        fine.then_some(Self { at, seconds, colour, flow, app, title, artist, album, song })
    }

    pub fn write(&self) -> String {
        let all = std::iter::once(self.colour).chain(self.flow.into_iter().flatten());
        let c: String = all.flatten().map(|v| format!("{v:02x}")).collect();
        let words = [&self.app, &self.title, &self.artist, &self.album].map(|w| clean(w));
        let song = if self.song { "\tsong" } else { "" };
        format!("{}\t{:.0}\t{c}\t{}{song}\n", self.at, self.seconds, words.join("\t"))
    }

    fn is_song(&self) -> bool {
        self.song || apps::is_song(&self.app, &self.title, &self.artist, &self.album)
    }

    fn day(&self) -> Day {
        self.at.div_euclid(DAY)
    }

    fn skipped(&self) -> bool {
        self.seconds < SKIPS
    }

    fn is(&self, other: &Self) -> bool {
        self.title == other.title && self.artist == other.artist
    }
}

/// Whether the same song began again, from where it was a moment ago and where it is now.
/// Going back a bit in the middle of it isn't that.
pub fn starts_over(before: f32, now: f32, length: f32) -> bool {
    let edge = (length / 4.0).min(15.0);
    now < edge && before > length - edge && now < before
}

/// How long a look back is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Span {
    #[default]
    Week,
    Month,
}

impl Span {
    pub fn other(self) -> Self {
        if self == Self::Week { Self::Month } else { Self::Week }
    }

    /// The first day of the one a day is in. Weeks start on Monday.
    fn start(self, day: Day) -> Day {
        match self {
            // 1970 began on a Thursday
            Self::Week => day - (day + 3).rem_euclid(7),
            Self::Month => {
                let (year, month, _) = date(day);
                days(year, month, 1)
            }
        }
    }

    /// The last one that's over, as its first day and the one after it.
    pub fn last(self, today: Day) -> (Day, Day) {
        let end = self.start(today);
        (self.start(end - 1), end)
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Plays {
    all: Vec<Play>,
    now: Option<Play>,
    /// The first days of the last week and month someone was told about.
    told: [Day; 2],
    /// Videos that were written down don't count.
    pub only_songs: bool,
}

impl Plays {
    pub fn parse(text: &str) -> Self {
        let mut told = [0; 2];
        let first = text.lines().next().and_then(|l| l.strip_prefix("told\t"));
        for (t, word) in told.iter_mut().zip(first.unwrap_or_default().split('\t')) {
            *t = word.parse().unwrap_or(0);
        }
        let all = text.lines().filter_map(Play::read).collect();
        Self { all, told, ..Self::default() }
    }

    pub fn write(&self) -> String {
        let [week, month] = self.told;
        let plays: String = self.all.iter().map(Play::write).collect();
        if plays.is_empty() && self.told == [0; 2] {
            return plays;
        }
        format!("told\t{week}\t{month}\n{plays}")
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// This song played for `seconds` more. What was on before it is returned once it's
    /// over, to be written down.
    pub fn hear(&mut self, song: Play, seconds: f32) -> Option<Play> {
        let before = if self.now.as_ref().is_some_and(|n| n.is(&song)) { None } else { self.end() };
        let now = self.now.get_or_insert(Play { seconds: 0.0, ..song.clone() });
        if (0.0..=GAP).contains(&seconds) {
            now.seconds += seconds;
        }
        // covers and albums come a little later than names
        (now.colour, now.flow, now.album) = (song.colour, song.flow, song.album);
        now.song |= song.song;
        before
    }

    /// The song is over, or starts again.
    pub fn end(&mut self) -> Option<Play> {
        let play = self.now.take().filter(|p| p.seconds >= TOUCHED && !p.title.is_empty())?;
        self.all.push(play.clone());
        Some(play)
    }

    /// Lets go of what nobody will look back on. True if there was any.
    pub fn tidy(&mut self, today: Day) -> bool {
        let before = self.all.len();
        self.all.retain(|p| p.day() > today - KEEPS && p.day() <= today + 1);
        before != self.all.len()
    }

    fn counted(&self) -> impl Iterator<Item = &Play> {
        self.all.iter().filter(|p| !self.only_songs || p.is_song())
    }

    fn between(&self, from: Day, to: Day) -> Vec<&Play> {
        let mut all: Vec<_> = self.counted().filter(|p| (from..to).contains(&p.day())).collect();
        all.sort_by_key(|p| p.at);
        all
    }

    fn enough(&self, from: Day, to: Day) -> bool {
        self.between(from, to).iter().filter(|p| !p.skipped()).count() >= ENOUGH
    }

    /// A week or a month that's over and that nobody was told about yet.
    pub fn news(&mut self, today: Day) -> Option<Span> {
        let mut found = None;
        for span in [Span::Week, Span::Month] {
            let (from, to) = span.last(today);
            if self.told[span as usize] < from && self.enough(from, to) {
                self.told[span as usize] = from;
                found = Some(span);
            }
        }
        found
    }

    /// The last one that's over, or what there is so far if that's the first.
    pub fn wrap(&self, span: Span, today: Day) -> Option<Wrap> {
        let (from, to) = span.last(today);
        if self.enough(from, to) {
            return Some(self.of(span, from, to, true));
        }
        self.enough(to, today + 1).then(|| self.of(span, to, today + 1, false))
    }

    fn of(&self, span: Span, from: Day, to: Day, whole: bool) -> Wrap {
        let every = self.between(from, to);
        let heard: Vec<_> = every.iter().copied().filter(|p| !p.skipped()).collect();
        let total: f32 = heard.iter().map(|p| p.seconds).sum();
        let songs = tops(&heard, |p| (p.title.clone(), p.artist.clone()));
        let artists = tops(&heard, |p| (p.artist.clone(), String::new()));
        let albums = tops(&heard, |p| (p.album.clone(), p.artist.clone()));

        let mut hours = [0.0; 24];
        let mut each = vec![0.0; (to - from) as usize];
        for p in &heard {
            hours[(p.at.rem_euclid(DAY) / 3600) as usize] += p.seconds;
            each[(p.day() - from) as usize] += p.seconds;
        }
        let known = self.counted().map(Play::day).min().is_some_and(|d| d + 6 < from);
        let older = |p: &&Play| p.day() < from && !p.skipped();
        let new = |t: &&(Top, Colour)| !self.counted().filter(older).any(|p| p.artist == t.0.name);
        let new = known.then(|| artists.iter().filter(new).count());
        // only what's just as long is worth comparing, and was counted from about its start
        let (start, _) = span.last(from);
        let fair = whole && self.counted().any(|p| p.day() <= start + (from - start) / 3);
        let before = if fair { self.between(start, from) } else { Vec::new() };
        let earlier: f32 = before.iter().filter(|p| !p.skipped()).map(|p| p.seconds).sum();
        let more = (earlier > 600.0).then(|| ((total / earlier - 1.0) * 100.0).round() as i32);
        let skipped = every.len() - heard.len();
        let kind = Kind::of(&heard, total, &songs, &artists, &hours, skipped, new);
        let by = |a: &(Top, Colour)| songs.iter().find(|s| s.0.by == a.0.name);
        let known = artists.iter().take(LIST).map(|a| by(a).map(|s| s.0.name.clone()));
        let known: Vec<_> = known.map(Option::unwrap_or_default).collect();
        // what flowed behind a song when it last played
        let flow = |title: &str, artist: &str| {
            let is = |p: &&&Play| p.title == title && p.artist == artist && p.flow.is_some();
            let of = heard.iter().rev().find(is)?.flow?;
            Some(of.map(|c| c.map(|v| v as f32 / 255.0)))
        };
        let of = |(t, _): &(Top, Colour)| flow(&t.name, &t.by);
        let both = artists.iter().zip(&known).map(|((t, _), song)| flow(song, &t.name));
        let flows = [songs.iter().take(LIST).map(of).collect(), both.collect()];
        let race = race(&heard, &artists[..artists.len().min(LIST)], from, each.len());
        Wrap {
            span,
            from,
            to,
            whole,
            total,
            more,
            plays: heard.len(),
            skipped,
            new,
            longest: longest(&heard),
            again: again(&heard),
            count: [songs.len(), artists.len()],
            songs: songs.into_iter().take(LIST).collect(),
            artists: artists.into_iter().take(LIST).collect(),
            known,
            flows,
            album: albums.into_iter().next().map(|a| a.0),
            hours,
            stripes: stripes(&heard, from, each.len()),
            race,
            each,
            kind,
        }
    }
}

/// What played longest, by whatever tells one from the other, and its colour.
fn tops(all: &[&Play], of: impl Fn(&Play) -> (String, String)) -> Vec<(Top, Colour)> {
    let mut list: Vec<(Top, f32, [u8; 3])> = Vec::new();
    for p in all {
        let (name, by) = of(p);
        if name.is_empty() {
            continue;
        }
        match list.iter_mut().find(|(t, ..)| t.name == name && t.by == by) {
            Some((t, longest, colour)) => {
                t.seconds += p.seconds;
                t.times += 1;
                if p.seconds > *longest {
                    (*longest, *colour) = (p.seconds, p.colour);
                }
            }
            None => {
                list.push((Top { name, by, seconds: p.seconds, times: 1 }, p.seconds, p.colour))
            }
        }
    }
    list.sort_by(|(a, ..), (b, ..)| b.seconds.total_cmp(&a.seconds).then(a.name.cmp(&b.name)));
    list.into_iter().map(|(t, _, c)| (t, c.map(|v| v as f32 / 255.0))).collect()
}

/// The longest go without a real break.
fn longest(all: &[&Play]) -> f32 {
    let (mut best, mut now, mut end) = (0.0f32, 0.0, i64::MIN);
    for p in all {
        if p.at.saturating_sub(end) > REST {
            now = 0.0;
        }
        now += p.seconds;
        end = p.at + p.seconds as i64;
        best = best.max(now);
    }
    best
}

/// What played most often on one day: how often, and which day.
fn again(all: &[&Play]) -> Option<(String, u32, Day)> {
    let mut list: Vec<(&Play, u32)> = Vec::new();
    for p in all {
        match list.iter_mut().find(|(o, _)| o.is(p) && o.day() == p.day()) {
            Some((_, n)) => *n += 1,
            None => list.push((p, 1)),
        }
    }
    // the first of those that are just as often
    let best = list.into_iter().rev().max_by_key(|(_, n)| *n).filter(|(_, n)| *n > 2)?;
    Some((best.0.title.clone(), best.1, best.0.day()))
}

/// The colours of each day, as parts of it, in the order they played.
fn stripes(all: &[&Play], from: Day, many: usize) -> Vec<Vec<(Colour, f32)>> {
    let mut list = vec![Vec::new(); many];
    for p in all {
        let day: &mut Vec<(Colour, f32)> = &mut list[(p.day() - from) as usize];
        let colour = p.colour.map(|v| v as f32 / 255.0);
        match day.last_mut().filter(|(c, _)| *c == colour) {
            Some((_, s)) => *s += p.seconds,
            None => day.push((colour, p.seconds)),
        }
    }
    for day in &mut list {
        let total: f32 = day.iter().map(|(_, s)| s).sum();
        day.iter_mut().for_each(|(_, s)| *s /= total);
        // too thin to see
        day.retain(|(_, s)| *s > 0.012);
    }
    list
}

/// For how long each of those artists had played after each day.
fn race(all: &[&Play], artists: &[(Top, Colour)], from: Day, many: usize) -> Vec<Vec<f32>> {
    let mut list = vec![vec![0.0; artists.len()]; many];
    for p in all {
        if let Some(a) = artists.iter().position(|(t, _)| t.name == p.artist) {
            for day in &mut list[(p.day() - from) as usize..] {
                day[a] += p.seconds;
            }
        }
    }
    list
}

/// What someone is like, going by their music.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Night,
    Morning,
    Again,
    Loyal,
    Restless,
    Explorer,
    Weekend,
    Steady,
}

impl Kind {
    fn of(
        heard: &[&Play],
        total: f32,
        songs: &[(Top, Colour)],
        artists: &[(Top, Colour)],
        hours: &[f32; 24],
        skipped: usize,
        new: Option<usize>,
    ) -> Self {
        let part = |s: f32| s / total.max(1.0);
        let within = |of: &[usize]| part(of.iter().map(|h| hours[*h]).sum());
        let plays = heard.len();
        let first =
            |l: &[(Top, Colour)]| l.first().map_or((0.0, 0), |t| (part(t.0.seconds), t.0.times));
        let weekend = heard.iter().filter(|p| (p.day() + 3).rem_euclid(7) > 4);
        match () {
            _ if first(songs).1 >= 8 && first(songs).0 > 0.15 => Self::Again,
            _ if within(&[22, 23, 0, 1, 2, 3, 4]) > 0.35 => Self::Night,
            _ if within(&[5, 6, 7, 8]) > 0.35 => Self::Morning,
            _ if first(artists).0 > 0.45 => Self::Loyal,
            _ if skipped > plays && plays + skipped >= 20 => Self::Restless,
            _ if new.is_some_and(|n| n * 2 > artists.len() && n >= 5) => Self::Explorer,
            _ if songs.len() * 10 > plays * 9 && plays >= 20 => Self::Explorer,
            _ if part(weekend.map(|p| p.seconds).sum()) > 0.6 => Self::Weekend,
            _ => Self::Steady,
        }
    }

    /// What that's called, and why.
    pub fn says(self) -> (&'static str, &'static str) {
        match self {
            Self::Night => ("Night owl", "Most of your music plays after ten"),
            Self::Morning => ("Early bird", "The day starts with a song"),
            Self::Again => ("On repeat", "When you like a song, you really like it"),
            Self::Loyal => ("True fan", "One artist has your heart"),
            Self::Restless => ("Always looking", "You know quickly what you don’t want"),
            Self::Explorer => ("Explorer", "There’s always something new to hear"),
            Self::Weekend => ("Weekend listener", "Music is for days off"),
            Self::Steady => ("All-rounder", "A bit of everything, all day long"),
        }
    }
}

/// All there is to say about a week or a month.
#[derive(Clone, Debug, PartialEq)]
pub struct Wrap {
    pub span: Span,
    /// Its first day, and the one after its last.
    pub from: Day,
    pub to: Day,
    /// It's over, and not only what there is so far.
    pub whole: bool,
    pub total: f32,
    /// Percent more or less than the one before.
    pub more: Option<i32>,
    pub plays: usize,
    pub skipped: usize,
    /// Artists that never played before, once there's a before.
    pub new: Option<usize>,
    pub longest: f32,
    pub again: Option<(String, u32, Day)>,
    /// How many songs and artists there were.
    pub count: [usize; 2],
    pub songs: Vec<(Top, Colour)>,
    pub artists: Vec<(Top, Colour)>,
    /// The song each of those artists was played most with.
    pub known: Vec<String>,
    /// What flows behind each of those songs and artists, if that's known.
    pub flows: [Vec<Option<[Colour; 4]>>; 2],
    pub album: Option<Top>,
    pub hours: [f32; 24],
    pub each: Vec<f32>,
    pub stripes: Vec<Vec<(Colour, f32)>>,
    /// For how long each of those artists had played after each day.
    pub race: Vec<Vec<f32>>,
    pub kind: Kind,
}

/// The pages of one, in this order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sheet {
    #[default]
    Opening,
    Total,
    Song,
    Songs,
    Artists,
    Hours,
    Facts,
    Colours,
    Kind,
    /// All of it once more, on one page.
    Sum,
}

impl Sheet {
    pub const ALL: [Self; 10] = [
        Self::Opening,
        Self::Total,
        Self::Song,
        Self::Songs,
        Self::Artists,
        Self::Hours,
        Self::Facts,
        Self::Colours,
        Self::Kind,
        Self::Sum,
    ];
}

/// For covers without a colour, so it's never grey.
const OWN: [Colour; 8] = [
    [0.98, 0.45, 0.33],
    [0.55, 0.36, 0.96],
    [0.10, 0.68, 0.62],
    [0.95, 0.33, 0.55],
    [0.24, 0.50, 0.98],
    [0.98, 0.66, 0.20],
    [0.30, 0.74, 0.40],
    [0.80, 0.34, 0.86],
];

/// Strong enough to fill a page with, or none if it's grey.
fn vivid(c: Colour) -> Option<Colour> {
    let high = c.iter().copied().fold(0.0, f32::max);
    let low = c.iter().copied().fold(1.0, f32::min);
    if high < 0.12 || (high - low) / high < 0.25 || c == PEACH {
        return None;
    }
    Some(c.map(|v| v / high * 0.92))
}

impl Wrap {
    /// The pictures of its songs, and after them those of its artists. The first of each is
    /// on show larger.
    pub fn likenesses(&self) -> [Vec<Likeness>; 2] {
        let of = |title: &str, artist: &str, singer, i| Likeness {
            title: title.into(),
            artist: artist.into(),
            singer,
            large: i == 0,
        };
        let songs = self.songs.iter().enumerate().map(|(i, (t, _))| of(&t.name, &t.by, false, i));
        let artists = self.artists.iter().zip(&self.known).enumerate();
        [songs.collect(), artists.map(|(i, ((t, _), song))| of(song, &t.name, true, i)).collect()]
    }

    /// The colours behind a page: what flows behind its songs while they play, each in
    /// turn. `pictured` has those of the pictures that came for the songs and artists.
    pub fn palette(
        &self,
        sheet: Sheet,
        pictured: impl Fn(bool, usize) -> Option<[Colour; 4]>,
    ) -> [Colour; 4] {
        let i = sheet as usize;
        let singer = sheet == Sheet::Artists;
        let all = if singer { &self.artists } else { &self.songs };
        let at = if matches!(sheet, Sheet::Song | Sheet::Artists) { 0 } else { i };
        // a song has its own, and an artist only that of a song
        let which = at % all.len().max(1);
        let flow = self.flows[singer as usize].get(which).copied().flatten();
        let pictured = pictured(singer, which);
        if let Some(c) = if singer { pictured.or(flow) } else { flow.or(pictured) } {
            return c;
        }
        // from before that was written down
        let of = |i: usize| {
            let own = all.get(i % all.len().max(1)).and_then(|t| vivid(t.1));
            own.unwrap_or(OWN[i % OWN.len()])
        };
        let (a, b) = (of(at), OWN[(i + 1) % OWN.len()]);
        let [first, dark, ..] = shades(a);
        let [other, _, soft, _] = shades(b);
        [first, dark, other, soft].map(|c| c.map(|v| v * 0.95))
    }

    /// How it stood between those artists that far along, from 0 to 1: for how long
    /// each had played by then, and its place, which is between two on the way there.
    pub fn standing(&self, along: f32) -> Vec<(f32, f32)> {
        let last = self.race.len().saturating_sub(1);
        let along = along.clamp(0.0, 1.0);
        let at = along * self.race.len() as f32;
        let day = |i: usize, a: usize| i.checked_sub(1).map_or(0.0, |i| self.race[i.min(last)][a]);
        let now: Vec<f32> = (0..self.artists.len().min(self.race.first().map_or(0, Vec::len)))
            .map(|a| {
                let (from, to) = (day(at as usize, a), day(at as usize + 1, a));
                from + (to - from) * at.fract()
            })
            .collect();
        // two that are close are on their way past each other, but not at the end
        let most = now.iter().copied().fold(1.0, f32::max);
        let close = (most * 0.12 * (1.0 - along)).max(1e-3);
        let behind = |a: usize, b: usize| {
            let first = if a < b { 1e-3 } else { -1e-3 };
            (((now[b] - now[a] - first) / close + 1.0) / 2.0).clamp(0.0, 1.0)
        };
        (0..now.len())
            .map(|a| (now[a], (0..now.len()).filter(|b| *b != a).map(|b| behind(a, b)).sum()))
            .collect()
    }

    /// The hour with the most music.
    pub fn hour(&self) -> usize {
        let best = |a: &usize, b: &usize| self.hours[*a].total_cmp(&self.hours[*b]);
        (0..24).max_by(best).unwrap_or(0)
    }

    /// The day with the most of it, and how much.
    pub fn day(&self) -> (Day, f32) {
        let best = self.each.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1));
        best.map_or((self.from, 0.0), |(i, s)| (self.from + i as Day, *s))
    }

    /// `18% more than the week before`.
    pub fn compares(&self) -> Option<String> {
        let than = match self.span {
            Span::Week => "than the week before",
            Span::Month => "than the month before",
        };
        Some(match self.more? {
            0 => "As much as the time before".into(),
            m if m > 0 => format!("{m}% more {than}"),
            m => format!("{}% less {than}", -m),
        })
    }

    /// Numbers and what they are.
    pub fn facts(&self) -> Vec<(String, &'static str)> {
        let mut list = vec![(lasted(self.longest), "The longest without a break")];
        if let Some((_, n, _)) = &self.again {
            list.push((often(*n), "The same song in one day"));
        }
        let new = self.new.filter(|n| *n > 0);
        list.extend(new.map(|n| (n.to_string(), "Artists you hadn’t heard before")));
        let all = self.plays + self.skipped;
        list.push((format!("{}%", self.skipped * 100 / all.max(1)), "Of the songs were skipped"));
        let album = self.album.as_ref().filter(|a| a.times > 2);
        list.extend(album.map(|a| (a.name.clone(), "Your album")));
        let days = self.each.iter().filter(|s| **s > 0.0).count();
        list.push((format!("{days} of {}", self.each.len()), "Days with music"));
        list.truncate(4);
        list
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Monday, December 21, 2026.
    const MONDAY: Day = 20_808;

    #[test]
    fn it_flows_as_the_songs_did() {
        let flow = Some([[255, 0, 0], [0, 255, 0], [0, 0, 255], [51, 51, 51]]);
        let one = Play { flow, ..play(MONDAY, 12, "Sky", "A", 300.0) };
        assert_eq!(Play::read(one.write().trim_end()), Some(one.clone()));
        let mut all = vec![one];
        all.extend((0..5).map(|i| play(MONDAY, 13 + i, &format!("{i}"), "B", 40.0)));
        let w = some(all).wrap(Span::Week, MONDAY + 7).unwrap();
        let red = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.2; 3]];
        assert_eq!(w.palette(Sheet::Song, |_, _| None), red);
        assert_eq!(w.palette(Sheet::Artists, |_, _| None), red);
        // the picture of an artist is more like them, and a song's own is what flowed
        let picture = |_: bool, _: usize| Some([[0.5; 3]; 4]);
        assert_eq!(w.palette(Sheet::Artists, picture), [[0.5; 3]; 4]);
        assert_eq!(w.palette(Sheet::Song, picture), red);
        assert_eq!(w.palette(Sheet::Songs, picture), [[0.5; 3]; 4]);
    }

    fn play(day: Day, hour: i64, title: &str, artist: &str, seconds: f32) -> Play {
        Play {
            at: day * DAY + hour * 3600,
            seconds,
            colour: [200, 40, 90],
            flow: None,
            app: "Spotify.exe".into(),
            title: title.into(),
            artist: artist.into(),
            album: format!("{artist} LP"),
            song: false,
        }
    }

    fn some(all: Vec<Play>) -> Plays {
        Plays { all, ..Plays::default() }
    }

    #[test]
    fn weeks_and_months_start_where_they_should() {
        assert_eq!(date(MONDAY), (2026, 12, 21));
        assert_eq!(Span::Week.last(MONDAY), (MONDAY - 7, MONDAY));
        assert_eq!(Span::Week.last(MONDAY + 6), (MONDAY - 7, MONDAY));
        assert_eq!(Span::Week.last(MONDAY + 7), (MONDAY, MONDAY + 7));
        let (from, to) = Span::Month.last(MONDAY);
        assert_eq!((date(from), date(to)), ((2026, 11, 1), (2026, 12, 1)));
        let (from, to) = Span::Month.last(days(2027, 1, 1));
        assert_eq!((date(from), date(to)), ((2026, 12, 1), (2027, 1, 1)));
    }

    #[test]
    fn songs_are_written_down_once_they_are_over() {
        let mut p = Plays::default();
        let song = |t: &str| play(MONDAY, 20, t, "A", 0.0);
        let hear = |p: &mut Plays, t: &str, seconds: usize| {
            (0..seconds).filter_map(|_| p.hear(song(t), 1.0)).count()
        };
        assert_eq!(hear(&mut p, "One", 100), 0);
        assert_eq!(hear(&mut p, "Two", 3), 1);
        // that one only came by
        assert_eq!(hear(&mut p, "Three", 10), 0);
        // the PC slept
        p.hear(song("Three"), 4000.0);
        assert_eq!(p.end().map(|p| p.seconds), Some(10.0));
        assert_eq!(p.end(), None);
        let names: Vec<_> = p.all.iter().map(|p| (&*p.title, p.skipped())).collect();
        assert_eq!(names, [("One", false), ("Three", true)]);
        // and once more as it was
        p.told = [5, 0];
        assert_eq!(Plays::parse(&p.write()), p);
        assert_eq!(Plays::parse("x\n1\t2\n1\tNaN\tffffff\ta\tb\tc\td\n").all, []);
        assert!(p.tidy(MONDAY + KEEPS));
        assert!(p.is_empty());
        assert_eq!(Plays::default().write(), "");
    }

    #[test]
    fn videos_stay_out_of_it() {
        let video = |i: i64, song| Play {
            app: "Chrome".into(),
            album: String::new(),
            song,
            ..play(MONDAY, 8 + i, &format!("Video {i}"), "Somebody", 900.0)
        };
        let songs = (0..5).map(|i| play(MONDAY, 14 + i, &format!("{i}"), "A", 200.0));
        let mut p = some(songs.chain([video(0, false), video(1, true)]).collect());
        assert_eq!(p.wrap(Span::Week, MONDAY).unwrap().plays, 7);
        p.only_songs = true;
        let w = p.wrap(Span::Week, MONDAY).unwrap();
        assert_eq!((w.plays, &*w.songs[0].0.name), (6, "Video 1"));
        // what showed that it's one is written down as well
        let again = Plays { only_songs: true, ..Plays::parse(&p.write()) };
        assert_eq!(again, p);
    }

    #[test]
    fn a_song_on_repeat_counts_each_time() {
        assert!(starts_over(199.8, 0.3, 200.0));
        // some players let one flow into the next
        assert!(starts_over(188.0, 0.0, 200.0));
        assert!(!starts_over(100.0, 0.0, 200.0));
        assert!(!starts_over(199.0, 150.0, 200.0));
        assert!(!starts_over(10.0, 10.5, 200.0));
        assert!(!starts_over(0.0, 0.0, 0.0));
    }

    #[test]
    fn it_tells_once() {
        let week = (0..6).map(|i| play(MONDAY - 6 + i, 20, "One", "A", 200.0)).collect();
        let mut p = some(week);
        assert_eq!(p.news(MONDAY - 1), None);
        assert_eq!(p.news(MONDAY), Some(Span::Week));
        assert_eq!(p.news(MONDAY + 1), None);
        // the month is over as well some day
        assert_eq!(p.news(days(2027, 1, 1)), Some(Span::Month));
        assert_eq!(p.news(days(2027, 1, 2)), None);
        // there's nothing to say about a few songs
        assert_eq!(some(vec![play(MONDAY - 1, 9, "One", "A", 200.0)]).news(MONDAY), None);
    }

    #[test]
    fn it_sums_up_a_week() {
        let mut all: Vec<_> = (0..9).map(|i| play(MONDAY - 5, 8 + i, "One", "A", 200.0)).collect();
        all.extend((0..4).map(|i| play(MONDAY - 3, 20, &format!("Song {i}"), "B", 250.0)));
        all.push(play(MONDAY - 3, 21, "Nope", "C", 9.0));
        // the week before, and long ago
        all.extend((0..5).map(|i| play(MONDAY - 12, 10 + i, "Old", "B", 280.0)));
        let w = some(all).wrap(Span::Week, MONDAY + 2).unwrap();
        assert_eq!((w.from, w.to, w.whole), (MONDAY - 7, MONDAY, true));
        assert_eq!((w.total, w.more), (2800.0, Some(100)));
        assert_eq!(w.compares().unwrap(), "100% more than the week before");
        assert_eq!((w.plays, w.skipped, w.count), (13, 1, [5, 2]));
        assert_eq!((&*w.songs[0].0.name, w.songs[0].0.times), ("One", 9));
        assert_eq!((&*w.artists[0].0.name, w.artists[0].0.seconds), ("A", 1800.0));
        assert_eq!((w.hour(), w.day()), (20, (MONDAY - 5, 1800.0)));
        assert_eq!(w.again, Some(("One".into(), 9, MONDAY - 5)));
        assert_eq!((w.kind, w.stripes.len()), (Kind::Again, 7));
        assert_eq!(w.stripes[2].len(), 1);
        // the second one was behind all the time
        assert_eq!(w.race[1], [0.0, 0.0]);
        assert_eq!((&w.race[2], &w.race[6]), (&vec![1800.0, 0.0], &vec![1800.0, 1000.0]));
        assert_eq!(w.standing(1.0), [(1800.0, 0.0), (1000.0, 1.0)]);
        assert_eq!(w.standing(0.5).len(), 2);
        assert_eq!(w.facts().len(), 4);
    }

    #[test]
    fn the_first_one_shows_what_there_is_so_far() {
        let all = (0..6).map(|i| play(MONDAY, 23, &format!("{i}"), "A", 200.0)).collect();
        let p = some(all);
        let w = p.wrap(Span::Week, MONDAY + 1).unwrap();
        assert_eq!((w.whole, w.to, w.more, w.new), (false, MONDAY + 2, None, None));
        assert_eq!(w.kind, Kind::Night);
        assert_eq!(p.wrap(Span::Week, MONDAY + 20), None);
    }

    #[test]
    fn its_pages_are_never_grey() {
        let all = (0..6)
            .map(|i| Play { colour: [90; 3], ..play(MONDAY, 12, &format!("{i}"), "A", 90.0) });
        let w = some(all.collect()).wrap(Span::Week, MONDAY).unwrap();
        for s in Sheet::ALL {
            let [c, ..] = w.palette(s, |_, _| None);
            let (high, low) =
                (c.iter().copied().fold(0.0, f32::max), c.iter().copied().fold(1.0, f32::min));
            assert!(high - low > 0.2, "{s:?} {c:?}");
        }
    }
}
