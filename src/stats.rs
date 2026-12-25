//! What's known about a song, its album and whoever made them. It's put together
//! from three places, and each page says what came from where.

use std::collections::HashMap;

use serde_json::Value;

use crate::genius;
use crate::lang::{self, Speech};
use crate::lyrics::encoded;

/// How many songs and albums the page of an artist lists.
const POPULAR: usize = 10;
const ALBUMS: usize = 6;
/// No album has more than this.
const SONGS: usize = 1000;
/// A description ends with the sentence that gets it past this.
const ENOUGH: usize = 420;
/// Two versions of a song aren't further apart, in seconds.
const NEAR: f64 = 4.0;

/// Whoever is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Kworb,
    Deezer,
    Wikipedia,
}

impl Source {
    pub const ALL: [Self; 3] = [Self::Kworb, Self::Deezer, Self::Wikipedia];

    pub fn name(self) -> &'static str {
        match self {
            Self::Kworb => "kworb.net",
            Self::Deezer => "Deezer",
            Self::Wikipedia => "Wikipedia",
        }
    }

    /// What it knows.
    pub fn about(self) -> &'static str {
        match self {
            Self::Kworb => "Streams and listeners on Spotify, counted once a day",
            Self::Deezer => "Songs, albums, artists, dates and pictures",
            Self::Wikipedia => "Descriptions, under CC BY-SA 4.0",
        }
    }

    pub fn home(self) -> &'static str {
        match self {
            Self::Kworb => "https://kworb.net/spotify/",
            Self::Deezer => "https://www.deezer.com",
            Self::Wikipedia => "https://en.wikipedia.org",
        }
    }
}

impl Source {
    /// Whether an address is one of its own pages. Nothing else is ever opened.
    pub fn owns(self, address: &str) -> bool {
        let site = self.home().trim_end_matches("/spotify/");
        address.strip_prefix(site).is_some_and(|rest| rest.starts_with('/'))
    }
}

/// Where Deezer keeps its pictures.
fn picture(v: &Value) -> String {
    let at = text(v);
    let (host, rest) = at.strip_prefix("https://").and_then(|a| a.split_once('/')).unzip();
    let theirs = host.is_some_and(|h: &str| h.ends_with(".dzcdn.net"));
    // one without a name is only a grey shape, for those that have none
    let real = rest.is_some_and(|r: &str| !r.contains("//"));
    if theirs && real { at } else { String::new() }
}

/// Where a link inside the island leads to. The numbers are Deezer's.
#[derive(Clone, Debug, PartialEq)]
pub enum Goal {
    /// What plays, by the names its player has for it.
    Playing {
        title: String,
        artist: String,
        length: f64,
    },
    Song(u64),
    Album(u64),
    Artist(u64),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Song,
    Album,
    Artist,
}

/// One line that leads somewhere else.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    /// Its number, if it has one.
    pub about: String,
    /// At its end.
    pub text: String,
    /// Where its small picture is.
    pub picture: String,
    /// Whose song it is, when it isn't by whoever the page is about.
    pub of: String,
    pub to: Goal,
}

impl Entry {
    fn new(name: String, to: Goal) -> Self {
        let none = String::new;
        Self { name, about: none(), text: none(), picture: none(), of: none(), to }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Streams {
    pub all: u64,
    pub daily: Option<i64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    pub kind: Kind,
    pub name: String,
    /// Whoever it's by, which leads to their page.
    pub by: Option<Entry>,
    /// Where its picture is.
    pub picture: String,
    pub streams: Option<Streams>,
    /// Each month, of an artist.
    pub listeners: Option<u64>,
    /// Up to three numbers and what they are.
    pub facts: Vec<(String, &'static str)>,
    pub lists: Vec<(&'static str, Vec<Entry>)>,
    pub words: String,
    /// Who said what's on this page, and where exactly.
    pub sources: Vec<(Source, String)>,
    /// There's more to come.
    pub waits: bool,
}

/// Somebody on kworb.net: their page and how many listen each month.
#[derive(Clone, Debug, PartialEq)]
struct Known {
    id: String,
    listeners: u64,
}

/// What was read before, for as long as the island runs.
#[derive(Debug, Default)]
pub struct Library {
    /// By name.
    people: HashMap<String, Known>,
    /// The streams of someone's songs and albums, by title.
    songs: HashMap<String, Counts>,
    albums: HashMap<String, Counts>,
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Counts {
    all: Option<Streams>,
    titles: HashMap<String, Streams>,
}

type Get<'a> = &'a mut dyn FnMut(Source, &str) -> Option<Vec<u8>>;

impl Goal {
    /// Finds everything about it and tells it bit by bit, the quickest first.
    /// `None` when there's no such thing.
    pub fn find(
        &self,
        library: &mut Library,
        get: Get,
        tell: &mut dyn FnMut(&Sheet),
    ) -> Option<Sheet> {
        let mut sheet = match self {
            Self::Playing { title, artist, length } => {
                song(playing(title, artist, *length, get)?, get)?
            }
            Self::Song(id) => song(*id, get)?,
            Self::Album(id) => album(*id, get)?,
            Self::Artist(id) => artist(*id, get)?,
        };
        sheet.sources.retain(|(s, at)| s.owns(at));
        sheet.waits = true;
        tell(&sheet);
        library.count(&mut sheet, get);
        tell(&sheet);
        describe(&mut sheet, get);
        sheet.sources.retain(|(s, at)| s.owns(at));
        sheet.waits = false;
        Some(sheet)
    }
}

/// The letters and digits of a title, without guests and the like.
pub(crate) fn key(title: &str) -> String {
    let (plain, _) = genius::plainly(title, "");
    plain.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// The same for whoever sings.
pub(crate) fn who(name: &str) -> String {
    name.to_lowercase().chars().filter(|c| c.is_alphanumeric()).collect()
}

fn json(get: Get, from: Source, address: &str) -> Option<Value> {
    let v: Value = serde_json::from_slice(&get(from, address)?).ok()?;
    // Deezer says so inside the page
    (v.get("error").is_none()).then_some(v)
}

pub(crate) fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_owned()
}

pub(crate) fn list(v: &Value) -> &[Value] {
    v["data"].as_array().map_or(&[], |a| a)
}

const DEEZER: &str = "https://api.deezer.com";

/// What a look back wants a picture of: a cover, or whoever sings that song.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Likeness {
    pub title: String,
    pub artist: String,
    pub singer: bool,
    pub large: bool,
}

impl Likeness {
    /// Where that picture is.
    pub fn find(&self, get: Get) -> Option<String> {
        let v = found(&self.title, &self.artist, f64::NAN, get)?;
        let at = match (self.singer, self.large) {
            (false, false) => &v["album"]["cover_medium"],
            (false, true) => &v["album"]["cover_big"],
            (true, false) => &v["artist"]["picture_medium"],
            (true, true) => &v["artist"]["picture_xl"],
        };
        Some(picture(at)).filter(|a| !a.is_empty())
    }
}

/// Deezer's number for what plays.
fn playing(title: &str, artist: &str, length: f64, get: Get) -> Option<u64> {
    found(title, artist, length, get)?["id"].as_u64()
}

/// What Deezer has for that song.
fn found(title: &str, artist: &str, length: f64, get: Get) -> Option<Value> {
    let (plain, first) = genius::plainly(title, artist);
    let (wanted, by) = (key(&plain), who(&first));
    if wanted.is_empty() {
        return None;
    }
    let near = |v: &Value| (v["duration"].as_f64().unwrap_or(f64::MAX) - length).abs();
    let words = [format!("artist:\"{first}\" track:\"{plain}\""), format!("{first} {plain}")];
    words.iter().find_map(|w| {
        let found =
            json(get, Source::Deezer, &format!("{DEEZER}/search?q={}&limit=25", encoded(w)))?;
        let fits = |v: &&Value| {
            let name = who(&text(&v["artist"]["name"]));
            // some players name everybody in one line
            let theirs = !name.is_empty() && (name == by || who(artist).contains(&name));
            theirs && key(&text(&v["title"])) == wanted
        };
        let all: Vec<_> = list(&found).iter().filter(fits).collect();
        // the same version, or else the one Deezer finds most likely
        let same = all.iter().find(|v| near(v) <= NEAR);
        same.or(all.first()).map(|v| (**v).clone())
    })
}

fn person(v: &Value) -> Option<Entry> {
    let who = Entry::new(text(&v["name"]), Goal::Artist(v["id"].as_u64()?));
    Some(Entry { picture: picture(&v["picture_small"]), ..who })
}

/// Everyone but the first.
fn guests(v: &Value) -> Vec<Entry> {
    let first = &v["artist"]["id"];
    let all = v["contributors"].as_array().map_or(&[][..], |a| a);
    all.iter().filter(|c| c["id"] != *first).filter_map(person).collect()
}

fn song(id: u64, get: Get) -> Option<Sheet> {
    let v = json(get, Source::Deezer, &format!("{DEEZER}/track/{id}"))?;
    let of = &v["album"];
    let mut sheet = Sheet {
        name: text(&v["title"]),
        by: person(&v["artist"]),
        picture: picture(&of["cover_big"]),
        sources: vec![(Source::Deezer, text(&v["link"]))],
        ..Sheet::default()
    };
    sheet.fact(day(&text(&v["release_date"])), "Released");
    sheet.fact(long(v["duration"].as_u64()?), "Length");
    if let Some(n) = v["track_position"].as_u64().filter(|n| *n > 0) {
        sheet.fact(format!("No. {n}"), "On the album");
    }
    sheet.list("Featuring", guests(&v));
    if let Some(id) = of["id"].as_u64() {
        let (name, text) = (text(&of["title"]), day(&text(&of["release_date"])));
        let picture = picture(&of["cover_small"]);
        let to = Entry::new(name, Goal::Album(id));
        sheet.list("Album", vec![Entry { text, picture, ..to }]);
    }
    Some(sheet)
}

fn album(id: u64, get: Get) -> Option<Sheet> {
    let v = json(get, Source::Deezer, &format!("{DEEZER}/album/{id}"))?;
    let mut sheet = Sheet {
        kind: Kind::Album,
        name: text(&v["title"]),
        by: person(&v["artist"]),
        picture: picture(&v["cover_big"]),
        sources: vec![(Source::Deezer, text(&v["link"]))],
        ..Sheet::default()
    };
    sheet.fact(day(&text(&v["release_date"])), "Released");
    sheet.fact(long(v["duration"].as_u64().unwrap_or(0)), "Length");
    // long ones have only the first songs on that page
    let count = v["nb_tracks"].as_u64().unwrap_or(0) as usize;
    let more = (list(&v["tracks"]).len() < count)
        .then(|| json(get, Source::Deezer, &format!("{DEEZER}/album/{id}/tracks?limit={SONGS}")));
    let songs = list(more.as_ref().and_then(|m| m.as_ref()).unwrap_or(&v["tracks"])).iter();
    let songs: Vec<_> = songs
        .enumerate()
        .filter_map(|(i, t)| {
            let (name, about) = (text(&t["title"]), format!("{}", i + 1));
            let to = Entry::new(name, Goal::Song(t["id"].as_u64()?));
            Some(Entry { about, text: long(t["duration"].as_u64().unwrap_or(0)), ..to })
        })
        .collect();
    sheet.fact(songs.len().to_string(), if songs.len() == 1 { "Song" } else { "Songs" });
    sheet.list("Songs", songs);
    sheet.list("With", guests(&v));
    Some(sheet)
}

fn artist(id: u64, get: Get) -> Option<Sheet> {
    let v = json(get, Source::Deezer, &format!("{DEEZER}/artist/{id}"))?;
    let mut sheet = Sheet {
        kind: Kind::Artist,
        name: text(&v["name"]),
        picture: picture(&v["picture_xl"]),
        sources: vec![(Source::Deezer, text(&v["link"]))],
        ..Sheet::default()
    };
    let top = json(get, Source::Deezer, &format!("{DEEZER}/artist/{id}/top?limit={POPULAR}"));
    let songs = top.iter().flat_map(list).enumerate().filter_map(|(i, t)| {
        let (name, about) = (text(&t["title"]), format!("{}", i + 1));
        let picture = picture(&t["album"]["cover_small"]);
        let by = &t["artist"];
        let guest = by["id"].as_u64().is_some_and(|by| by != id);
        let of = if guest { text(&by["name"]) } else { String::new() };
        let to = Entry::new(name, Goal::Song(t["id"].as_u64()?));
        Some(Entry { about, picture, of, ..to })
    });
    sheet.list("Popular", songs.collect());
    let all = json(get, Source::Deezer, &format!("{DEEZER}/artist/{id}/albums?limit=100"));
    let mut albums: Vec<_> =
        all.iter().flat_map(list).filter(|a| a["record_type"] == "album").collect();
    albums.sort_by_key(|a| std::cmp::Reverse(text(&a["release_date"])));
    // the same one is there once for each edition
    let mut seen = Vec::new();
    let albums = albums.into_iter().filter_map(|a| {
        let name = text(&a["title"]);
        let same = key(&name);
        let new = !seen.contains(&same);
        seen.push(same);
        let year = text(&a["release_date"]).get(..4).unwrap_or_default().to_owned();
        let to = Entry::new(name, Goal::Album(a["id"].as_u64()?));
        new.then_some(Entry { text: year, picture: picture(&a["cover_small"]), ..to })
    });
    sheet.list("Albums", albums.take(ALBUMS).collect());
    Some(sheet)
}

impl Sheet {
    fn fact(&mut self, value: String, name: &'static str) {
        if !value.is_empty() {
            self.facts.push((value, name));
        }
    }

    fn list(&mut self, name: &'static str, entries: Vec<Entry>) {
        if !entries.is_empty() {
            self.lists.push((name, entries));
        }
    }

    /// Something to look at, about nobody real.
    pub fn sample(kind: Kind) -> Self {
        let entry = |i: usize, name: &str, text: &str| {
            let about = if i > 0 { i.to_string() } else { String::new() };
            let to = Entry::new(name.into(), Goal::Song(i as u64));
            // they only have to be there, since nobody asks for them
            let picture = if kind == Kind::Album { String::new() } else { name.into() };
            Entry { about, text: text.into(), picture, ..to }
        };
        let songs = |all: &[(&str, &str)]| {
            all.iter().enumerate().map(|(i, (n, t))| entry(i + 1, n, t)).collect::<Vec<_>>()
        };
        let mut s = Self {
            kind,
            by: (kind != Kind::Artist).then(|| entry(0, "Harbour Lights", "")),
            sources: Source::ALL.map(|s| (s, format!("{}/", s.home()))).to_vec(),
            ..Self::default()
        };
        let fact = |v: &str, n| (v.to_owned(), n);
        let (name, all, daily) = match kind {
            Kind::Song => {
                s.facts = vec![
                    fact("12 Jun 2026", "Released"),
                    fact("3:34", "Length"),
                    fact("No. 4", "On the album"),
                ];
                s.lists = vec![
                    ("Featuring", vec![entry(0, "Paper Boats", ""), entry(0, "Night Ferry", "")]),
                    ("Album", vec![entry(0, "Slow Water", "12 Jun 2026")]),
                ];
                ("Low Tide", 1_733_900_827, 620_041)
            }
            Kind::Album => {
                s.facts = vec![
                    fact("12 Jun 2026", "Released"),
                    fact("42:10", "Length"),
                    fact("6", "Songs"),
                ];
                let all = [("Anchor", "88.2M"), ("Driftwood", "210M"), ("Low Tide", "1.73B")];
                let more = [("Night Ferry", "64.0M"), ("Salt", "41.7M"), ("Shore", "9.31M")];
                s.lists = vec![("Songs", songs(&[all, more].concat()))];
                ("Slow Water", 4_481_089_551, 1_242_493)
            }
            Kind::Artist => {
                s.listeners = Some(50_120_334);
                let all = [("Low Tide", "1.73B"), ("Paper Moon", "902M"), ("Anchor", "88.2M")];
                let mut all = songs(&all);
                all[1].of = "Paper Boats".into();
                let albums = vec![entry(0, "Slow Water", "2026"), entry(0, "First Light", "2023")];
                s.lists = vec![("Popular", all), ("Albums", albums)];
                ("Harbour Lights", 27_171_882_961, 9_880_760)
            }
        };
        s.name = name.into();
        s.streams = Some(Streams { all, daily: Some(daily) });
        s.words = format!(
            "{name} is made up. A few sentences about it stand here, as long as they usually \
             are, so it’s easy to see how they break and how much room is left around them."
        );
        s
    }

    /// Every line that leads somewhere, from top to bottom.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.lists.iter().flat_map(|(_, l)| l)
    }

    /// What's written below the large number.
    pub fn streamed(&self) -> String {
        let daily = self.streams.and_then(|s| s.daily).filter(|d| *d > 0);
        let daily = daily.map_or(String::new(), |d| format!("  ·  {} a day", grouped(d as u64)));
        format!("Streams on Spotify{daily}")
    }
}

const KWORB: &str = "https://kworb.net/spotify";

impl Library {
    /// How often it was streamed, and what's listed on it.
    fn count(&mut self, sheet: &mut Sheet, get: Get) {
        let by = sheet.by.as_ref().map_or(&sheet.name, |b| &b.name);
        let Some(known) = self.person(by, get) else { return };
        let id = &known.id;
        let songs = Self::counts(&mut self.songs, id, "songs", get);
        let titles = songs.map(|c| &c.titles);
        let mut page = "songs";
        match sheet.kind {
            Kind::Song => {
                sheet.streams = titles.and_then(|t| t.get(&key(&sheet.name))).copied();
            }
            Kind::Album => {
                page = "albums";
                let albums = Self::counts(&mut self.albums, id, page, get);
                sheet.streams = albums.and_then(|c| c.titles.get(&key(&sheet.name))).copied();
            }
            Kind::Artist => {
                sheet.streams = songs.and_then(|c| c.all);
                sheet.listeners = Some(known.listeners);
            }
        }
        let mut any = sheet.streams.is_some() || sheet.listeners.is_some();
        for (_, list) in sheet.lists.iter_mut().filter(|(n, _)| matches!(*n, "Songs" | "Popular")) {
            for e in list {
                if let Some(s) = titles.and_then(|t| t.get(&key(&e.name))) {
                    (e.text, any) = (short(s.all), true);
                }
            }
        }
        if any {
            sheet.sources.insert(0, (Source::Kworb, format!("{KWORB}/artist/{id}_{page}.html")));
        }
    }

    fn person(&mut self, name: &str, get: Get) -> Option<Known> {
        if self.people.is_empty() {
            let page = get(Source::Kworb, &format!("{KWORB}/listeners.html"))?;
            for row in rows(&String::from_utf8_lossy(&page)) {
                let Some((id, listeners)) = row.link.split_once("artist/").and_then(|(_, l)| {
                    Some((l.split_once("_songs")?.0.to_owned(), *row.numbers.first()?))
                }) else {
                    continue;
                };
                let known = Known { id, listeners: listeners.max(0) as u64 };
                // of two with the same name, the one more people listen to
                self.people.entry(who(&row.name)).or_insert(known);
            }
        }
        self.people.get(&who(name)).cloned()
    }

    fn counts<'a>(
        have: &'a mut HashMap<String, Counts>,
        id: &str,
        page: &str,
        get: Get,
    ) -> Option<&'a Counts> {
        if !have.contains_key(id) {
            let text = get(Source::Kworb, &format!("{KWORB}/artist/{id}_{page}.html"))?;
            have.insert(id.to_owned(), counts(&String::from_utf8_lossy(&text)));
        }
        have.get(id)
    }
}

/// One line of a table on kworb.net.
#[derive(Debug, Default, PartialEq)]
struct Line {
    link: String,
    name: String,
    numbers: Vec<i64>,
}

fn rows(page: &str) -> Vec<Line> {
    let cells = |row: &str| -> Vec<String> {
        row.split("<td").skip(1).filter_map(|c| Some(c.split_once('>')?.1.into())).collect()
    };
    let read = |row: &str| {
        let cells = cells(row.split("</tr>").next()?);
        // the first ones only count them
        let at = cells.iter().position(|c| c.contains("<a ")).unwrap_or(0);
        let cell = cells.get(at)?;
        let link = cell.split_once("href=\"").and_then(|(_, l)| Some(l.split_once('"')?.0));
        let link = link.unwrap_or_default().to_owned();
        let numbers = cells[at + 1..].iter();
        let numbers = numbers.map_while(|n| bare(n).replace(',', "").trim().parse().ok());
        Some(Line { link, name: bare(cell), numbers: numbers.collect() })
    };
    page.split("<tr").skip(1).filter_map(read).collect()
}

/// Without anything in pointy brackets.
fn bare(html: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in html.chars() {
        match c {
            '<' => inside = true,
            '>' if inside => inside = false,
            c if !inside => out.push(c),
            _ => {}
        }
    }
    let out = out.replace("&quot;", "\"").replace("&#39;", "'").replace("&#039;", "'");
    out.replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&").trim().to_owned()
}

fn counts(page: &str) -> Counts {
    let mut out = Counts::default();
    let mut daily = None;
    for row in rows(page) {
        let Some(all) = row.numbers.first().copied() else { continue };
        if row.link.is_empty() {
            match row.name.as_str() {
                "Streams" => out.all = Some(Streams { all: all.max(0) as u64, daily: None }),
                "Daily" => daily = Some(all),
                _ => {}
            }
            continue;
        }
        let streams = Streams { all: all.max(0) as u64, daily: row.numbers.get(1).copied() };
        // a star is for songs by someone else, and the most streamed is first
        out.titles.entry(key(row.name.trim_start_matches(['*', ' ']))).or_insert(streams);
    }
    if let Some(all) = &mut out.all {
        all.daily = daily;
    }
    out.titles.remove("");
    out
}

const WIKIPEDIA: &str = "https://en.wikipedia.org";

/// The start of its article, if there's one that is about it for sure.
fn describe(sheet: &mut Sheet, get: Get) {
    let by = sheet.by.as_ref().map_or("", |b| &b.name);
    let (words, signs): (_, &[&str]) = match sheet.kind {
        Kind::Song => ("song", &["song", "single", "track"]),
        Kind::Album => ("album", &["album", "mixtape", "extended play", "soundtrack", " ep "]),
        Kind::Artist => (
            "musician",
            &[
                "rapper",
                "singer",
                "musician",
                "band",
                "duo",
                "group",
                "producer",
                "dj",
                "disc jockey",
                "composer",
                "songwriter",
                "pianist",
                "guitarist",
                "orchestra",
            ],
        ),
    };
    let name = genius::plainly(&sheet.name, "").0;
    let words = encoded(format!("{name} {by} {words}").trim());
    let address = format!("{WIKIPEDIA}/w/rest.php/v1/search/page?q={words}&limit=5");
    let Some(found) = json(get, Source::Wikipedia, &address) else { return };
    let fits = |p: &&Value| {
        let title = text(&p["title"]);
        let title = title.split(" (").next().unwrap_or_default();
        let about = format!("{} {}", text(&p["description"]), bare(&text(&p["excerpt"])));
        let about = format!(" {} ", about.to_lowercase());
        who(title) == who(&name)
            && who(&about).contains(&who(by))
            && signs.iter().any(|s| about.contains(s))
    };
    let Some(page) = found["pages"].as_array().and_then(|all| all.iter().find(fits)) else {
        return;
    };
    let address = format!("{WIKIPEDIA}/api/rest_v1/page/summary/{}", encoded(&text(&page["key"])));
    let Some(page) = json(get, Source::Wikipedia, &address) else { return };
    sheet.words = beginning(&text(&page["extract"]));
    if !sheet.words.is_empty() {
        let from = text(&page["content_urls"]["desktop"]["page"]);
        sheet.sources.push((Source::Wikipedia, from));
    }
}

/// Whole sentences, until it's enough.
fn beginning(all: &str) -> String {
    let all = all.split_whitespace().collect::<Vec<_>>().join(" ");
    let ends = all.match_indices(". ").map(|(i, _)| i + 1);
    let end = ends.into_iter().find(|i| *i >= ENOUGH).unwrap_or(all.len());
    all[..end].to_owned()
}

/// 1,733,900,827
pub fn grouped(n: u64) -> String {
    let digits = n.to_string();
    // as it's written there
    let thousands = match Speech::now() {
        Speech::English => ',',
        Speech::German | Speech::Spanish => '.',
        Speech::French => '\u{a0}',
    };
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(thousands);
        }
        out.push(c);
    }
    out
}

/// 1.73B
pub fn short(n: u64) -> String {
    let speech = Speech::now();
    let units = match speech {
        Speech::English => ["K", "M", "B"],
        Speech::German => [" Tsd.", " Mio.", " Mrd."],
        Speech::Spanish => [" mil", " M", " mil M"],
        Speech::French => [" k", " M", " Md"],
    };
    let (by, unit) = match n {
        0..1_000 => return n.to_string(),
        1_000..1_000_000 => (1e3, units[0]),
        1_000_000..1_000_000_000 => (1e6, units[1]),
        _ => (1e9, units[2]),
    };
    // never rounded up to the next unit
    let v = n as f64 / by;
    let places = if v < 10.0 { 2 } else { u32::from(v < 100.0) };
    let most = 10f64.powi(places as i32);
    let number = format!("{:.*}", places as usize, (v * most).floor() / most);
    match speech {
        Speech::English => number + unit,
        _ => number.replace('.', ",") + unit,
    }
}

fn long(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    match (h, seconds) {
        (_, 0) => String::new(),
        (0, _) => format!("{m}:{s:02}"),
        _ => format!("{h} h {m} min"),
    }
}

/// 25 Dec 2020
fn day(date: &str) -> String {
    let mut parts = date.split('-').map(|p| p.parse::<usize>().unwrap_or(0));
    let (year, month, day) = (parts.next(), parts.next(), parts.next());
    match (year, month.and_then(|m| Some(lang::date(day?, m.checked_sub(1)?))), day) {
        (Some(y), Some(date), Some(d)) if y > 0 && d > 0 => format!("{date} {y}"),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A few lines of each page, as they were at the end of 2026.
    fn page(from: Source, address: &str) -> Option<Vec<u8>> {
        let text = match (from, address) {
            (Source::Deezer, a) if a.contains("/search?q=artist%3A%22Nobody") => r#"{"data":[]}"#,
            (Source::Deezer, a) if a.contains("/search?") => {
                r#"{"data":[
                {"id":1,"title":"Sky (Live)","duration":193,"artist":{"name":"Playboi Carti"}},
                {"id":2,"title":"Sky","duration":240,"artist":{"name":"Playboi Carti"}},
                {"id":3,"title":"Sky","duration":193,"artist":{"name":"Playboi Carti"}},
                {"id":4,"title":"Sky","duration":193,"artist":{"name":"Someone Else"}}]}"#
            }
            (Source::Deezer, a) if a.ends_with("/track/3") => {
                r#"{"title":"Sky","duration":193,"track_position":19,"release_date":"2020-12-25",
                "link":"https://www.deezer.com/track/3","artist":{"id":9,"name":"Playboi Carti"},
                "contributors":[{"id":9,"name":"Playboi Carti"},{"id":8,"name":"A Guest"}],
                "album":{"id":7,"title":"Whole Lotta Red","cover_big":"https://e.dzcdn.net/c.jpg",
                "release_date":"2020-12-25"}}"#
            }
            (Source::Deezer, a) if a.ends_with("/album/7") => {
                r#"{"title":"Whole Lotta Red","release_date":"2020-12-25","duration":3784,"nb_tracks":3,
                "link":"https://www.deezer.com/x","artist":{"id":9,"name":"Playboi Carti"},"cover_big":"c",
                "contributors":[{"id":9,"name":"Playboi Carti"}],"tracks":{"data":[
                {"id":5,"title":"Rockstar Made","duration":193},
                {"id":3,"title":"Sky","duration":193}]}}"#
            }
            (Source::Deezer, a) if a.contains("/album/7/tracks?") => {
                r#"{"data":[{"id":5,"title":"Rockstar Made","duration":193},
                {"id":3,"title":"Sky","duration":193},
                {"id":31,"title":"Over","duration":166}]}"#
            }
            (Source::Deezer, a) if a.ends_with("/artist/9") => {
                r#"{"id":9,"name":"Playboi Carti","link":"https://www.deezer.com/x","picture_xl":"https://evil.example/dzcdn.net/p.jpg"}"#
            }
            (Source::Deezer, a) if a.contains("/artist/9/top") => {
                r#"{"data":[{"id":6,"title":"FE!N (feat. Playboi Carti)",
                "artist":{"id":4,"name":"Travis Scott"},
                "album":{"cover_small":"https://cdn-images.dzcdn.net/u.jpg"}},
                {"id":3,"title":"Sky","artist":{"id":9,"name":"Playboi Carti"}}]}"#
            }
            (Source::Deezer, a) if a.contains("/artist/9/albums") => {
                r#"{"data":[
                {"id":71,"title":"Die Lit","record_type":"album","release_date":"2018-05-11"},
                {"id":7,"title":"Whole Lotta Red","record_type":"album","release_date":"2020-12-25"},
                {"id":72,"title":"@ MEH","record_type":"single","release_date":"2020-04-16"},
                {"id":73,"title":"Die Lit","record_type":"album","release_date":"2018-05-11"}]}"#
            }
            (Source::Deezer, _) => r#"{"error":{"code":800}}"#,
            (Source::Kworb, a) if a.ends_with("listeners.html") => {
                r#"<tr><th>#</th></tr><tr><td>1</td><td class="text"><div>
                <a href="artist/AA_songs.html">Playboi Carti</a></div></td><td>50,000,001</td></tr>"#
            }
            (Source::Kworb, a) if a.ends_with("AA_songs.html") => {
                r#"<tr> <th></th></tr><tr><td class="text">Streams</td><td>27,171,882,961</td></tr>
                <tr><td class="text">Daily</td><td>9,880,760</td></tr>
                <tr><td class="text"><div>* <a href="https://t/1" target="_blank">FE!N (feat. Playboi
                Carti)</a></div></td><td>1,733,900,827</td><td>620,041</td></tr>
                <tr><td class="text"><div><a href="https://t/2">Sky</a></div></td><td>900,000,000</td>
                <td>-5</td></tr><tr><td class="text"><div><a href="https://t/3">Sky</a></div></td>
                <td>12</td><td>1</td></tr>"#
            }
            (Source::Kworb, _) => {
                r#"<tr><td class="text"><div><a href="https://a/7">Whole Lotta Red</a></div></td>
                <td>4,481,089,551</td><td>1,242,493</td></tr>"#
            }
            (Source::Wikipedia, a) if a.ends_with("summary/Whole_Lotta_Red") => {
                r#"{"extract":"Whole Lotta Red is an album.",
                "content_urls":{"desktop":{"page":"https://en.wikipedia.org/wiki/WLR"}}}"#
            }
            (Source::Wikipedia, a) if a.contains("album") => {
                r#"{"pages":[
                {"key":"EP","title":"Whole Lotta Red (EP)","description":"2020 EP by Mario Judah",
                "excerpt":""},{"key":"Whole_Lotta_Red","title":"Whole Lotta Red",
                "description":"2020 studio album by Playboi Carti","excerpt":null}]}"#
            }
            (Source::Wikipedia, _) => {
                r#"{"pages":[{"key":"Sky","title":"Sky","description":"What's above",
                "excerpt":"The sky is above."}]}"#
            }
        };
        Some(text.as_bytes().to_vec())
    }

    fn find(goal: Goal) -> (Vec<Sheet>, Option<Sheet>) {
        let mut told = Vec::new();
        let sheet =
            goal.find(&mut Library::default(), &mut page, &mut |s: &Sheet| told.push(s.clone()));
        (told, sheet)
    }

    fn carti(title: &str) -> Goal {
        Goal::Playing { title: title.into(), artist: "Playboi Carti".into(), length: 194.0 }
    }

    #[test]
    fn a_song_has_its_streams_and_leads_on() {
        let (told, s) = find(carti("Sky"));
        let s = s.unwrap();
        assert_eq!(told.len(), 2);
        assert!(told[0].waits && told[0].streams.is_none() && !s.waits);
        assert_eq!(s.streams, Some(Streams { all: 900_000_000, daily: Some(-5) }));
        assert_eq!(s.streamed(), "Streams on Spotify");
        let facts: Vec<_> = s.facts.iter().map(|(v, _)| v.as_str()).collect();
        assert_eq!(facts, ["25 Dec 2020", "3:13", "No. 19"]);
        let to: Vec<_> = s.entries().map(|e| (e.name.as_str(), e.to.clone())).collect();
        assert_eq!(to, [("A Guest", Goal::Artist(8)), ("Whole Lotta Red", Goal::Album(7))]);
        assert_eq!(s.by.unwrap().to, Goal::Artist(9));
        assert_eq!(s.picture, "https://e.dzcdn.net/c.jpg");
        // the article about the sky isn't about this song
        assert_eq!(s.words, "");
        let from: Vec<_> = s.sources.iter().map(|(s, _)| *s).collect();
        assert_eq!(from, [Source::Kworb, Source::Deezer]);
    }

    #[test]
    fn a_video_names_its_artist_first() {
        assert_eq!(find(carti("Playboi Carti - Sky (Official Video)")).1.unwrap().name, "Sky");
        assert!(find(carti("Somebody - Sky")).1.is_none());
    }

    #[test]
    fn an_album_lists_its_songs() {
        let s = find(Goal::Album(7)).1.unwrap();
        assert_eq!(s.streams.unwrap().all, 4_481_089_551);
        assert_eq!(s.facts[1..], [("1 h 3 min".into(), "Length"), ("3".into(), "Songs")]);
        let songs: Vec<_> = s.entries().map(|e| (e.about.as_str(), e.text.as_str())).collect();
        // without streams it's how long they are
        assert_eq!(songs, [("1", "3:13"), ("2", "900M"), ("3", "2:46")]);
        assert_eq!(s.words, "Whole Lotta Red is an album.");
        assert_eq!(s.sources[0], (Source::Kworb, format!("{KWORB}/artist/AA_albums.html")));
        assert_eq!(s.sources[2], (Source::Wikipedia, "https://en.wikipedia.org/wiki/WLR".into()));
    }

    #[test]
    fn an_artist_has_popular_songs_and_albums() {
        let s = find(Goal::Artist(9)).1.unwrap();
        assert_eq!((s.kind, s.listeners), (Kind::Artist, Some(50_000_001)));
        assert_eq!(s.streamed(), "Streams on Spotify  ·  9,880,760 a day");
        let all: Vec<_> = s.entries().map(|e| (e.name.as_str(), e.text.as_str())).collect();
        let songs = [("FE!N (feat. Playboi Carti)", "1.73B"), ("Sky", "900M")];
        assert_eq!(all, [&songs[..], &[("Whole Lotta Red", "2020"), ("Die Lit", "2018")]].concat());
        // the first one is somebody else's song
        let of = |i: usize| (&*s.lists[0].1[i].of, &*s.lists[0].1[i].picture);
        assert_eq!(of(0), ("Travis Scott", "https://cdn-images.dzcdn.net/u.jpg"));
        assert_eq!(of(1), ("", ""));
    }

    #[test]
    fn only_their_own_pages_open() {
        for s in Source::ALL {
            assert!(s.owns(&format!("{}/x", s.home().trim_end_matches('/'))), "{s:?}");
        }
        for at in ["https://www.deezer.com.evil.example/", "http://www.deezer.com/", "calc.exe", ""]
        {
            assert!(!Source::Deezer.owns(at), "{at}");
        }
        assert_eq!(find(Goal::Artist(9)).1.unwrap().picture, "");
    }

    #[test]
    fn a_look_back_finds_its_pictures() {
        let mut get = |_: Source, a: &str| {
            assert!(a.starts_with("https://api.deezer.com/search?q="), "{a}");
            let text = r#"{"data":[
                {"id":1,"title":"Sky","artist":{"name":"Someone Else"},
                "album":{"cover_big":"https://cdn-images.dzcdn.net/images/cover/x/1.jpg"}},
                {"id":2,"title":"Sky","artist":{"name":"Playboi Carti",
                "picture_medium":"https://cdn-images.dzcdn.net/images/artist/a/250.jpg",
                "picture_xl":"https://cdn-images.dzcdn.net/images/artist//1000.jpg"},
                "album":{"cover_medium":"https://evil.example/c.jpg",
                "cover_big":"https://cdn-images.dzcdn.net/images/cover/c/500.jpg"}}]}"#;
            Some(text.into())
        };
        let mut find = |singer, large| {
            let (title, artist) = ("Sky".into(), "Playboi Carti".into());
            Likeness { title, artist, singer, large }.find(&mut get)
        };
        let at = |a: &str| Some(format!("https://cdn-images.dzcdn.net/images/{a}.jpg"));
        assert_eq!(find(false, true), at("cover/c/500"));
        assert_eq!(find(true, false), at("artist/a/250"));
        // from elsewhere, and one that's only a grey shape
        assert_eq!((find(false, false), find(true, true)), (None, None));
    }

    #[test]
    fn nobody_knows_everything() {
        let nobody = Goal::Playing { title: "Sky".into(), artist: "Nobody".into(), length: 193.0 };
        assert_eq!(find(nobody), (Vec::new(), None));
        assert_eq!(find(carti("Another one")).1, None);
        assert_eq!(find(carti("…")).1, None);
        assert_eq!(find(Goal::Song(99)).1, None);
        // the page is still there without the others
        let mut only = |s: Source, a: &str| (s == Source::Deezer).then(|| page(s, a)).flatten();
        let s = Goal::Album(7).find(&mut Library::default(), &mut only, &mut |_| {}).unwrap();
        assert_eq!((s.streams, s.words.as_str(), s.sources.len()), (None, "", 1));
    }

    #[test]
    fn numbers_are_easy_to_read() {
        assert_eq!(
            [0, 999, 1_000, 1_733_900_827].map(grouped),
            ["0", "999", "1,000", "1,733,900,827"]
        );
        let all = [999, 1_000, 99_999, 999_999, 12_345_678, 1_999_999_999].map(short);
        assert_eq!(all, ["999", "1.00K", "99.9K", "999K", "12.3M", "1.99B"]);
        assert_eq!(
            (day("2020-12-25"), day("0000-00-00"), day("")),
            ("25 Dec 2020".into(), String::new(), String::new())
        );
        assert_eq!([0, 59, 193, 3784].map(long), ["", "0:59", "3:13", "1 h 3 min"]);
        assert_eq!(bare("<b>Rock &amp; <i>Roll</i></b>"), "Rock & Roll");
        let words = format!("{}. Second. Third.", "é".repeat(ENOUGH));
        assert_eq!(beginning(&words), format!("{}.", "é".repeat(ENOUGH)));
    }

    /// The real pages: cargo test --lib really -- --ignored --nocapture
    #[test]
    #[ignore]
    fn really_finds_them() {
        let mut get = |_: Source, a: &str| {
            let out = std::process::Command::new("curl")
                .args(["-sSgfm", "20", "-A", &crate::lyrics::introduction(a), a])
                .output()
                .ok()?;
            if !out.status.success() {
                println!("{a}: {}", String::from_utf8_lossy(&out.stderr));
            }
            out.status.success().then_some(out.stdout)
        };
        let mut library = Library::default();
        let playing = |title: &str, artist: &str, length| Goal::Playing {
            title: title.into(),
            artist: artist.into(),
            length,
        };
        for goal in [
            playing("Sky", "Playboi Carti", 193.0),
            playing("Bohemian Rhapsody - Remastered 2011", "Queen", 354.0),
            playing("Timeless (feat Playboi Carti)", "The Weeknd, Playboi Carti", 256.0),
            Goal::Album(195721422),
            Goal::Artist(10002824),
        ] {
            let s = goal.find(&mut library, &mut get, &mut |_| {});
            println!("{goal:?}\n{s:#?}\n");
        }
    }
}
