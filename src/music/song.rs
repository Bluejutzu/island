//! What's playing, and for how long the island should care about it.

use std::sync::Arc;

use crate::music::next::Spot;
use crate::setup::settings::Paused;

pub type Colour = [f32; 3];

/// Used when a cover has no colour of its own.
pub const PEACH: Colour = [1.0, 0.769, 0.604];

/// Players drop out for a moment between songs.
const GAP: f64 = 1.5;
/// After a click, what we expect counts for more than what the player still says.
const TRUST: f64 = 0.8;

/// A square picture; each pixel is blue, green, red, opacity.
#[derive(Debug)]
pub struct Cover {
    pub id: u64,
    pub side: usize,
    pub pixels: Vec<[u8; 4]>,
}

impl PartialEq for Cover {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}

impl Cover {
    /// Cuts the middle square out of a picture whose colours are already
    /// multiplied by their opacity, and puts it on a dark tile.
    pub fn new(width: usize, height: usize, pixels: &[[u8; 4]], spotify: bool) -> Option<Self> {
        let mut side = width.min(height);
        if side == 0 || pixels.len() < width * height {
            return None;
        }
        let (mut left, mut top) = ((width - side) / 2, (height - side) / 2);
        // Spotify hands over the cover on a see-through card with its logo below
        if spotify && width == height && pixels[height / 2 * width + width / 60][3] == 0 {
            (left, top, side) = (width * 33 / 300, 0, width * 234 / 300);
        }
        let mut square = Vec::with_capacity(side * side);
        for y in top..top + side {
            for p in &pixels[y * width + left..][..side] {
                let tile = [48u32, 44, 44];
                let through = 255 - p[3] as u32;
                let mix = |i: usize| (p[i] as u32 + tile[i] * through / 255).min(255) as u8;
                square.push([mix(0), mix(1), mix(2), 255]);
            }
        }
        // FNV-1a: only has to tell covers apart
        let id = square
            .as_flattened()
            .iter()
            .fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x0100_0000_01b3));
        Some(Self { id, side, pixels: square })
    }

    /// The same picture with every new pixel the average of the ones it covers,
    /// so a tiny cover stays clean. Never makes it larger.
    pub fn shrunk(&self, side: usize) -> (usize, Vec<[u8; 4]>) {
        let side = side.clamp(1, self.side);
        let span = |i: usize| (i * self.side / side, ((i + 1) * self.side).div_ceil(side));
        let mut out = Vec::with_capacity(side * side);
        for y in 0..side {
            let (top, bottom) = span(y);
            for x in 0..side {
                let (left, right) = span(x);
                let mut sum = [0u32; 4];
                for row in top..bottom {
                    for p in &self.pixels[row * self.side + left..row * self.side + right] {
                        for (s, v) in sum.iter_mut().zip(p) {
                            *s += *v as u32;
                        }
                    }
                }
                let count = ((bottom - top) * (right - left)) as u32;
                out.push(sum.map(|s| ((s + count / 2) / count) as u8));
            }
        }
        (side, out)
    }

    /// The colour the cover is remembered by, light enough to read on black.
    pub fn accent(&self) -> Colour {
        const HUES: usize = 24;
        let mut bins = [([0.0f32; 3], 0.0f32); HUES];
        for p in self.pixels.iter().step_by((self.pixels.len() / 4096).max(1)) {
            let c = [p[2], p[1], p[0]].map(|v| v as f32 / 255.0);
            let (high, low) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
            let vivid = high - low;
            if vivid < 0.12 {
                continue;
            }
            let hue = if high == c[0] {
                ((c[1] - c[2]) / vivid).rem_euclid(6.0)
            } else if high == c[1] {
                (c[2] - c[0]) / vivid + 2.0
            } else {
                (c[0] - c[1]) / vivid + 4.0
            };
            let (sum, weight) = &mut bins[(hue / 6.0 * HUES as f32) as usize % HUES];
            let w = vivid * vivid * high;
            *weight += w;
            for (s, v) in sum.iter_mut().zip(c) {
                *s += v * w;
            }
        }
        let (sum, weight) = bins.into_iter().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
        // next to nothing in the picture has a colour
        if weight < 0.002 * self.pixels.len().min(4096) as f32 {
            return [0.92, 0.92, 0.94];
        }
        let c = sum.map(|s| s / weight);
        let light = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let lift = ((0.5 - light) / (1.0 - light)).max(0.0);
        c.map(|v| v + (1.0 - v) * lift)
    }
}

impl Cover {
    /// Four colours for behind the song: the ones there's most of, as different
    /// from each other as the cover allows.
    pub fn palette(&self) -> [Colour; 4] {
        // coarse cubes of red, green and blue
        const SIDE: usize = 6;
        let mut bins = vec![([0.0f32; 3], 0.0f32); SIDE * SIDE * SIDE];
        for p in self.pixels.iter().step_by((self.pixels.len() / 4096).max(1)) {
            let c = [p[2], p[1], p[0]].map(|v| v as f32 / 255.0);
            let at = c.map(|v| ((v * SIDE as f32) as usize).min(SIDE - 1));
            let vivid = c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2]);
            // a little colour goes a long way next to a lot of grey
            let w = 0.08 + vivid;
            let (sum, weight) = &mut bins[(at[0] * SIDE + at[1]) * SIDE + at[2]];
            *weight += w;
            for (s, v) in sum.iter_mut().zip(c) {
                *s += v * w;
            }
        }
        let mut left: Vec<(Colour, f32)> = bins
            .into_iter()
            .filter(|(_, w)| *w > 0.0)
            .map(|(sum, w)| (sum.map(|s| s / w), w))
            .collect();
        let mut out: Vec<Colour> = Vec::with_capacity(4);
        while out.len() < 4 {
            let apart = |c: &Colour| {
                let far = |o: &Colour| c.iter().zip(o).map(|(a, b)| (a - b).powi(2)).sum::<f32>();
                out.iter().map(|o| far(o).sqrt()).fold(0.6, f32::min)
            };
            let best = left
                .iter()
                .enumerate()
                .map(|(i, (c, w))| (i, w * apart(c).powi(2)))
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .filter(|(_, score)| *score > 1e-3);
            match best {
                Some((i, _)) => out.push(left.swap_remove(i).0),
                // a cover of one colour: lighter and darker ones of the same
                None => {
                    let c = out.first().copied().unwrap_or([0.3; 3]);
                    out.push(shade(c, [1.0, 0.55, 0.8, 0.35][out.len()]));
                }
            }
        }
        [out[0], out[1], out[2], out[3]]
    }
}

/// The same colour, but light enough to read on black and for dark words on it.
pub fn lifted(c: Colour) -> Colour {
    let light = 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let part = ((0.55 - light) / (1.0 - light).max(0.01)).max(0.0);
    c.map(|v| v + (1.0 - v) * part)
}

fn shade(c: Colour, by: f32) -> Colour {
    c.map(|v| v * by)
}

/// Colours for a song without a cover, made from one.
pub fn shades(c: Colour) -> [Colour; 4] {
    [shade(c, 0.8), shade(c, 0.4), shade(c, 0.6), shade(c, 0.25)]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repeat {
    Off,
    One,
    All,
}

impl Repeat {
    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timeline {
    /// Seconds into the song at the moment `at`.
    pub position: f32,
    pub at: f64,
    pub length: f32,
    pub rate: f32,
    pub seekable: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub previous: bool,
    pub toggle: bool,
    pub next: bool,
    pub timeline: Option<Timeline>,
    pub cover: Option<Arc<Cover>>,
    pub accent: Colour,
    pub palette: [Colour; 4],
    /// `None` when the player can't, or doesn't say.
    pub shuffle: Option<bool>,
    pub repeat: Option<Repeat>,
    /// Windows' name for the app that plays it.
    pub app: String,
    /// Where it is on its album, if the player says.
    pub spot: Spot,
    /// The player says it's a video. Browsers never do.
    pub video: bool,
}

impl Song {
    /// Without a name or anything else.
    pub fn nothing() -> Self {
        Self {
            title: String::new(),
            artist: String::new(),
            playing: false,
            previous: false,
            toggle: false,
            next: false,
            timeline: None,
            cover: None,
            accent: PEACH,
            palette: shades(PEACH),
            shuffle: None,
            repeat: None,
            app: String::new(),
            spot: Spot::default(),
            video: false,
        }
    }

    pub fn is(&self, other: &Song) -> bool {
        (&self.title, &self.artist) == (&other.title, &other.artist)
    }

    /// Seconds into the song, counted on from the last time the player said.
    pub fn position(&self, now: f64) -> f32 {
        let Some(t) = self.timeline else { return 0.0 };
        let since = if self.playing { (now - t.at).max(0.0) as f32 * t.rate } else { 0.0 };
        (t.position + since).clamp(0.0, t.length)
    }

    /// How many seconds of it are still to come, and how long that takes.
    pub fn left(&self, position: f32) -> (f32, f32) {
        let Some(t) = self.timeline else { return (0.0, 0.0) };
        // both are cut, so they change together
        let left = (t.length.floor() - position.floor()).max(0.0);
        (left, left / if t.rate > 0.1 { t.rate } else { 1.0 })
    }

    fn move_to(&mut self, position: f32, now: f64) {
        if let Some(t) = &mut self.timeline {
            (t.position, t.at) = (position.clamp(0.0, t.length), now);
        }
    }
}

/// Follows the player, and smooths over its gaps and delays.
#[derive(Debug)]
pub struct Listening {
    song: Option<Song>,
    quiet_since: Option<f64>,
    gone_since: Option<f64>,
    trust_until: f64,
    /// A paused song stays on the island this long before it goes back to the lip.
    pub lingers: f64,
}

impl Default for Listening {
    fn default() -> Self {
        let lingers = Paused::default().for_long();
        Self { song: None, quiet_since: None, gone_since: None, trust_until: 0.0, lingers }
    }
}

impl Listening {
    pub fn new(lingers: f64) -> Self {
        Self { lingers, ..Default::default() }
    }

    /// The song, or `None` when nothing is playing.
    pub fn song(&self, now: f64) -> Option<&Song> {
        self.last().filter(|_| self.gone_since.is_none_or(|t| now - t < GAP))
    }

    /// The song even after it's gone, for as long as it's still fading out.
    pub fn last(&self) -> Option<&Song> {
        self.song.as_ref()
    }

    /// Whether the song is worth showing without being asked.
    pub fn active(&self, now: f64) -> bool {
        self.song(now).is_some() && self.quiet_since.is_none_or(|t| now - t < self.lingers)
    }

    /// Since when it's paused.
    pub fn quiet_since(&self) -> Option<f64> {
        self.quiet_since
    }

    /// Seconds until `active` or `song` may change by itself.
    pub fn changes_in(&self, now: f64) -> Option<f64> {
        let quiet = self.quiet_since.map(|t| t + self.lingers - now);
        let gone = self.gone_since.map(|t| t + GAP - now);
        [quiet, gone].into_iter().flatten().filter(|s| *s > 0.0 && s.is_finite()).reduce(f64::min)
    }

    /// The player said something new. True when it's a different song.
    pub fn update(&mut self, song: Option<Song>, now: f64) -> bool {
        let Some(mut song) = song else {
            self.gone_since.get_or_insert(now);
            return false;
        };
        let before = self.song.take().filter(|_| self.gone_since.is_none_or(|t| now - t < GAP));
        let same = before.as_ref().is_some_and(|b| b.is(&song));
        if let Some(b) = &before
            && same
            && now < self.trust_until
        {
            song.playing = b.playing;
            song.timeline = b.timeline;
            (song.shuffle, song.repeat) = (b.shuffle, b.repeat);
        }
        if song.playing {
            self.quiet_since = None;
        } else if self.quiet_since.is_none() {
            // one that was already paused when we found it isn't news
            self.quiet_since = Some(if before.is_some() { now } else { f64::NEG_INFINITY });
        }
        self.gone_since = None;
        self.song = Some(song);
        !same
    }

    /// Shows the answer to a click at once, before the player confirms it.
    pub fn toggle(&mut self, now: f64) {
        if let Some(s) = &mut self.song {
            let position = s.position(now);
            s.move_to(position, now);
            s.playing = !s.playing;
            self.quiet_since = (!s.playing).then_some(now);
            self.trust_until = now + TRUST;
        }
    }

    /// Returns what it should be from now on.
    pub fn shuffle(&mut self, now: f64) -> Option<bool> {
        let on = self.song.as_mut()?.shuffle.as_mut()?;
        *on = !*on;
        self.trust_until = now + TRUST;
        Some(*on)
    }

    pub fn repeat(&mut self, now: f64) -> Option<Repeat> {
        let how = self.song.as_mut()?.repeat.as_mut()?;
        *how = how.next();
        self.trust_until = now + TRUST;
        Some(*how)
    }

    /// `part` runs from 0 to 1. Returns the new position in seconds.
    pub fn seek(&mut self, part: f32, now: f64) -> Option<f32> {
        let song = self.song.as_mut()?;
        let position = part.clamp(0.0, 1.0) * song.timeline?.length;
        song.move_to(position, now);
        self.trust_until = now + TRUST;
        Some(position)
    }
}

/// `3:07`, or `1:02:33` from an hour on.
pub fn clock(seconds: f32) -> String {
    let s = seconds.max(0.0) as u32;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// Five bars dancing to no sound in particular, from 0 to 1. `level` 0 lays them flat.
pub fn bars(time: f64, level: f32) -> [f32; 5] {
    const HEIGHTS: [[f32; 5]; 5] = [
        [0.35, 0.9, 0.5, 1.0, 0.4],
        [0.8, 0.4, 1.0, 0.55, 0.75],
        [0.5, 1.0, 0.35, 0.8, 0.55],
        [1.0, 0.5, 0.8, 0.3, 0.95],
        [0.4, 0.75, 0.45, 0.9, 0.35],
    ];
    std::array::from_fn(|i| {
        let along = (time / (1.1 + i as f64 * 0.13)).fract() as f32 * 5.0;
        let (from, part) = (along as usize % 5, along.fract());
        let ease = part * part * (3.0 - 2.0 * part);
        let height = HEIGHTS[i][from] + (HEIGHTS[i][(from + 1) % 5] - HEIGHTS[i][from]) * ease;
        0.2 + (height - 0.2) * level
    })
}

pub const WAVE: usize = 16;

/// A wide row that does the same, tallest around its middle.
pub fn wave(time: f64, level: f32) -> [f32; WAVE] {
    std::array::from_fn(|i| {
        let (x, t) = (i as f32, (time % 3600.0) as f32);
        let a = (t * 5.1 + x * 0.9).sin();
        let b = (t * 3.3 - x * 1.7).sin();
        let c = (t * 7.7 + x * 2.9).sin();
        let height = 0.55 + 0.45 * (0.45 * a + 0.35 * b + 0.2 * c);
        let middle = (x + 0.5) / WAVE as f32 * 2.0 - 1.0;
        let hill = 1.0 - 0.55 * middle * middle;
        0.12 + (height * hill - 0.12).max(0.0) * level
    })
}

/// Videos and some players put the artist into the title.
pub fn names(title: &str, artist: &str) -> (String, String) {
    if artist.is_empty()
        && let Some((who, what)) = title.split_once(" - ")
        && !who.trim().is_empty()
        && !what.trim().is_empty()
    {
        return (what.trim().into(), who.trim().into());
    }
    (title.into(), artist.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_artist_in_the_title() {
        let of = |t, a| names(t, a);
        assert_eq!(
            of("Harbour Lights - Low - Tide", ""),
            ("Low - Tide".into(), "Harbour Lights".into())
        );
        assert_eq!(of("Low - Tide", "Harbour Lights").0, "Low - Tide");
        assert_eq!(of(" - Tide", ""), (" - Tide".into(), String::new()));
        assert_eq!(of("Tide", ""), ("Tide".into(), String::new()));
    }

    fn song(title: &str, playing: bool) -> Song {
        Song {
            title: title.into(),
            artist: "Harbour Lights".into(),
            playing,
            previous: true,
            toggle: true,
            next: true,
            timeline: Some(Timeline {
                position: 10.0,
                at: 0.0,
                length: 200.0,
                rate: 1.0,
                seekable: true,
            }),
            cover: None,
            accent: PEACH,
            palette: shades(PEACH),
            shuffle: Some(false),
            repeat: Some(Repeat::Off),
            app: String::new(),
            spot: Spot::default(),
            video: false,
        }
    }

    #[test]
    fn counts_on_only_while_playing() {
        assert_eq!(song("a", true).position(5.0), 15.0);
        assert_eq!(song("a", false).position(5.0), 10.0);
        assert_eq!(song("a", true).position(5000.0), 200.0);
    }

    #[test]
    fn a_pause_lingers_then_goes() {
        let mut l = Listening::default();
        assert!(l.update(Some(song("a", true)), 0.0));
        assert!(l.active(500.0));
        assert!(!l.update(Some(song("a", false)), 500.0));
        assert!(l.active(507.0) && !l.active(509.0));
        assert!(l.song(509.0).is_some());
        assert_eq!(l.changes_in(507.0), Some(1.0));
    }

    #[test]
    fn a_pause_can_last_or_not() {
        for (how, soon, late) in [(Paused::Leaves, false, false), (Paused::Stays, true, true)] {
            let mut l = Listening { lingers: how.for_long(), ..Default::default() };
            l.update(Some(song("a", true)), 0.0);
            l.update(Some(song("a", false)), 10.0);
            assert!(l.active(10.5));
            assert_eq!((l.active(12.0), l.active(9000.0)), (soon, late));
            assert_eq!(l.changes_in(12.0), None);
            // still, one that was paused before the island started isn't news
            let mut l = Listening { lingers: how.for_long(), ..Default::default() };
            l.update(Some(song("a", false)), 0.0);
            assert!(!l.active(0.0) && l.changes_in(0.0).is_none());
        }
    }

    #[test]
    fn an_old_pause_is_not_news() {
        let mut l = Listening::default();
        l.update(Some(song("a", false)), 3.0);
        assert!(!l.active(3.0) && l.song(3.0).is_some());
    }

    #[test]
    fn a_gap_between_songs_does_not_flicker() {
        let mut l = Listening::default();
        l.update(Some(song("a", true)), 0.0);
        l.update(None, 10.0);
        assert!(l.active(11.0));
        assert!(!l.active(11.6) && l.song(11.6).is_none() && l.last().is_some());
        assert!(l.update(Some(song("b", true)), 12.0) && l.active(12.0));
    }

    #[test]
    fn a_click_shows_at_once_and_late_news_does_not_undo_it() {
        let mut l = Listening::default();
        l.update(Some(song("a", true)), 0.0);
        l.toggle(5.0);
        assert!(!l.last().unwrap().playing);
        assert_eq!(l.last().unwrap().position(9.0), 15.0);
        l.update(Some(song("a", true)), 5.1); // still the old state
        assert!(!l.last().unwrap().playing);
        l.update(Some(song("a", true)), 6.0); // it really didn't pause
        assert!(l.last().unwrap().playing);
        // a new song is always believed
        l.toggle(7.0);
        l.update(Some(song("b", true)), 7.1);
        assert!(l.last().unwrap().playing);
    }

    #[test]
    fn seeking_holds_its_place() {
        let mut l = Listening::default();
        l.update(Some(song("a", true)), 0.0);
        assert_eq!(l.seek(0.5, 20.0), Some(100.0));
        l.update(Some(song("a", true)), 20.2);
        assert_eq!(l.last().unwrap().position(21.0), 101.0);
    }

    #[test]
    fn clocks() {
        assert_eq!([0.0, 187.9, 3753.0].map(clock), ["0:00", "3:07", "1:02:33"]);
    }

    #[test]
    fn bars_stay_in_range_and_lie_flat() {
        for i in 0..500 {
            assert!(bars(i as f64 * 0.037, 1.0).iter().all(|b| (0.2..=1.0).contains(b)));
        }
        assert_eq!(bars(3.3, 0.0), [0.2; 5]);
    }

    #[test]
    fn covers_are_cut_square_and_made_solid() {
        let red = [0, 0, 255, 255];
        let mut wide = vec![[0, 0, 0, 0]; 6 * 2];
        for y in 0..2 {
            (wide[y * 6 + 2], wide[y * 6 + 3]) = (red, red);
        }
        let c = Cover::new(6, 2, &wide, false).unwrap();
        assert_eq!((c.side, c.pixels.as_slice()), (2, [red; 4].as_slice()));
        let clear = Cover::new(2, 2, &[[0; 4]; 4], false).unwrap();
        assert_eq!(clear.pixels[0], [48, 44, 44, 255]);
        assert!(clear.id != c.id);
        assert!(Cover::new(0, 5, &[], false).is_none());
    }

    #[test]
    fn spotify_covers_lose_their_card() {
        let mut card = vec![[0; 4]; 300 * 300];
        for y in 0..234 {
            card[y * 300 + 33..y * 300 + 267].fill([0, 200, 0, 255]);
        }
        let c = Cover::new(300, 300, &card, true).unwrap();
        assert_eq!(c.side, 234);
        assert!(c.pixels.iter().all(|p| *p == [0, 200, 0, 255]));
        // and one without a card is left alone
        assert_eq!(Cover::new(300, 300, &[[9, 9, 9, 255]; 90000], true).unwrap().side, 300);
    }

    #[test]
    fn shrinking_averages() {
        let mut p = vec![[0, 0, 0, 255]; 16];
        p[..8].fill([200, 100, 0, 255]);
        let c = Cover::new(4, 4, &p, false).unwrap();
        assert_eq!(c.shrunk(1), (1, vec![[100, 50, 0, 255]]));
        assert_eq!(
            c.shrunk(2).1,
            [[200, 100, 0, 255], [200, 100, 0, 255], [0, 0, 0, 255], [0, 0, 0, 255]]
        );
        assert_eq!(c.shrunk(99).0, 4);
        assert_eq!(c.shrunk(3).1.len(), 9);
    }

    #[test]
    fn accents_are_vivid_and_readable() {
        let light = |c: Colour| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let mut p = vec![[70, 66, 64, 255]; 100];
        p[..15].fill([120, 20, 10, 255]); // dark blue on grey
        let blue = Cover::new(10, 10, &p, false).unwrap().accent();
        assert!(blue[2] > blue[0] + 0.1 && light(blue) > 0.49, "{blue:?}");
        let grey = Cover::new(10, 10, &[[90, 90, 90, 255]; 100], false).unwrap().accent();
        assert_eq!(grey, [0.92, 0.92, 0.94]);
    }

    #[test]
    fn any_accent_can_be_read() {
        let light = |c: Colour| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let blue = lifted([0.0, 0.47, 0.83]);
        assert!(blue[2] > blue[0] && (0.54..0.57).contains(&light(blue)), "{blue:?}");
        assert!(light(lifted([0.0; 3])) > 0.54 && lifted(PEACH) == PEACH);
    }

    #[test]
    fn a_palette_has_the_colours_you_would_name() {
        let (red, blue, grey) = ([20, 20, 200, 255], [200, 60, 20, 255], [120, 120, 120, 255]);
        let mut p = vec![grey; 100];
        p[..25].fill(red);
        p[25..45].fill(blue);
        let all = Cover::new(10, 10, &p, false).unwrap().palette();
        assert!(all[..2].iter().any(|c| c[0] > 0.7 && c[2] < 0.2), "{all:?}");
        assert!(all[..2].iter().any(|c| c[2] > 0.7 && c[0] < 0.2), "{all:?}");
        // one flat colour still gives four that differ
        let flat = Cover::new(10, 10, &[red; 100], false).unwrap().palette();
        assert!(flat[0][0] > flat[2][0] && flat[2][0] > flat[1][0] && flat[1][0] > flat[3][0]);
    }

    #[test]
    fn repeat_goes_round() {
        let mut l = Listening::default();
        l.update(Some(song("a", true)), 0.0);
        assert_eq!((l.repeat(1.0), l.repeat(1.0)), (Some(Repeat::All), Some(Repeat::One)));
        assert_eq!((l.repeat(1.0), l.shuffle(1.0)), (Some(Repeat::Off), Some(true)));
        // the player hasn't caught up yet
        l.update(Some(song("a", true)), 1.2);
        assert_eq!(l.song(1.2).unwrap().shuffle, Some(true));
        l.update(Some(song("a", true)), 3.0);
        assert_eq!(l.song(3.0).unwrap().shuffle, Some(false));
    }
}
