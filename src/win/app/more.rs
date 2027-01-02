//! Notes, what was copied, downloads, calls, meetings and what was listened to:
//! each has a list on one of the pages, and some of them the small island.

use island::day::calendar::{self, Meeting, until};
use island::day::remind::{self, Every, Reminder};
use island::desk::clips::{self, What};
use island::desk::loads::{self, Loads, News as LoadNews};
use island::desk::notes::{LONGEST, Line, Notes, Voice};
use island::desk::snippets::Snippets;
use island::music::song::shades;
use island::music::stats::Likeness;
use island::music::week::{self, Top, Week};
use island::music::wraps::{Play, Plays, Sheet, Span, Wrap, starts_over};
use island::pc::calls::Calls;
use island::setup::settings;
use island::shape::ease::{DECEL, ease};
use island::shape::places::{Board, End, Pane, Panes};

use super::super::connect::google::Google;
use super::super::day::calendars::{self, Calendars, stamp, wall};
use super::super::desk::loads::{Behind, Folder, Recent, bring_back, hidden};
use super::super::desk::pipette::Found;
use super::super::desk::rates::Teller;
use super::super::desk::reads::Read;
use super::super::draw::images;
use super::super::draw::ink::{
    BoardFace, CallFace, Portrait, RowFace, RowIcon, WrapFace, WrapWords,
};
use super::super::music::faces::{Face, Faces};
use super::super::pc::calls::Listeners;
use super::backups::Backups;
use super::copied::Copied;
use super::feeds::Feeds;
use super::toasts::Told;
use super::voice::{VOICE, Voices};
use super::*;

/// Tasks of the island itself.
const CALL: &str = "own:call";
const MEET: &str = "own:meet";
const LOAD: &str = "own:load:";
const NOTE: &str = "own:note:";

const SNIPPETS: &str = "snippets.locked";
const NOTES: &str = "notes.locked";
const WEEK: &str = "week.locked";
const WRAPS: &str = "wraps.locked";
const PICKED: &str = "colours.locked";
const LANGUAGES: &str = "ms-settings:regionlanguage";
/// How many colours from the screen are kept.
const PICKS: usize = 8;
/// The view with a list.
const BOARD: usize = 22;

/// Seconds until a download shows, and until it's offered to hide its browser.
const LOADS: f64 = 1.5;
const OFFERS: f64 = 4.0;
/// A meeting counts as about to start for this many seconds after it did.
const LATE: i64 = 5 * 60;
/// How often what was listened to is written down.
const WRITES: Duration = Duration::from_secs(60);
/// Shorter calls aren't worth a word afterwards.
const CALLED: f64 = 60.0;
pub(super) const DAY: i64 = 86_400;
/// How many letters of a note surely fit into its line.
const READS: usize = 48;
/// For how long `In 10 min` puts a reminder off.
const LATER: i64 = 10 * 60;

/// Someone who might get what a calendar's site said.
pub(super) struct Answer {
    pub(super) address: String,
    /// `None` if it never worked, with the reason.
    pub(super) meetings: Option<Vec<Meeting>>,
    pub(super) colour: Option<[u8; 3]>,
    about: String,
}

pub(super) struct More {
    pub(super) notes: Notes,
    pub(super) voices: Voices,
    /// A comma is what's in front of less than one here, and not a point.
    pub(super) comma: bool,
    pub(super) teller: Teller,
    pub(super) copied: Copied,
    /// Colours from the screen, the newest first. They stay when the rest goes.
    pub(super) picks: Vec<String>,
    /// The next thing that's copied comes from here.
    pub(super) own_copy: bool,
    folder: Option<Folder>,
    loads: Loads,
    recent: Vec<Recent>,
    /// Which browser has which file.
    whose: Vec<(String, String)>,
    behind: Option<Behind>,
    /// Downloads that were spoken of, and those someone was asked about.
    shown: Vec<u32>,
    offered: Vec<u32>,
    pub(super) snippets: Snippets,
    pub(super) calendars: Calendars,
    pub(super) google: Google,
    pub(super) feeds: Feeds,
    pub(super) backups: Backups,
    pub(super) answers: Vec<Answer>,
    /// The one that's about to start, and the last that was announced.
    pub(super) next: Option<Meeting>,
    told: Option<(String, i64)>,
    week: Week,
    week_path: PathBuf,
    /// Since when it's not written down yet.
    unsaved: Option<Instant>,
    heard_at: Option<Instant>,
    /// Every play, for those who want a look back, and the day someone last asked for news.
    plays: Plays,
    plays_path: PathBuf,
    asked: i64,
    /// The day old plays were let go of.
    tidied: i64,
    /// How far the song was a moment ago, in seconds.
    was_at: f32,
    wraps: [Option<Arc<Wrap>>; 2],
    /// The pictures in them, and when each came.
    faces: Faces,
    faced: Vec<(Likeness, Face, Instant)>,
    /// Whether they're wanted, as of the last look at the settings.
    pictured: bool,
    /// The one that's looked at, and which of its pages.
    wrapped: Option<(Span, Sheet)>,
    /// The same before the last turn.
    turned: Option<(Span, Sheet)>,
    /// The songs and artists of the last seven days, and all of it in seconds.
    tops: [Vec<Top>; 2],
    total: f32,
    /// What was listened to is on the page with the player.
    looks_back: Option<Pane>,
    /// The list on the shelf, the one that showed last, and its first line.
    pub(super) pane: Pane,
    seen: Pane,
    from: usize,
    listeners: Listeners,
    calls: Calls,
    call: Option<(User, f64)>,
    pub(super) told_by: Told,
    pub(super) links: Links,
    /// What someone took off the island, though it goes on.
    away: Vec<String>,
    /// What was last on the small island with a button.
    face: Option<CallFace>,
}

impl More {
    pub(super) fn new(window: HWND, store: &Store) -> Self {
        // an island that had to stop may have left a browser out of sight
        bring_back(&hidden());
        let week = Week::parse(&store.read(WEEK));
        let notes = Notes::parse(&store.read(NOTES));
        Self {
            voices: Voices::new(store, &notes),
            notes,
            snippets: Snippets::parse(&store.read(SNIPPETS)),
            comma: now::writes_commas(),
            teller: Teller::default(),
            copied: Copied::new(window, store),
            picks: {
                let known = store.read(PICKED);
                let lines = known.lines().filter(|l| island::desk::clip::read(l).is_some());
                lines.take(PICKS).map(String::from).collect()
            },
            own_copy: false,
            folder: None,
            loads: Loads::default(),
            recent: Vec::new(),
            whose: Vec::new(),
            behind: None,
            shown: Vec::new(),
            offered: Vec::new(),
            calendars: Calendars::new(window, store.path.with_file_name("calendars.key")),
            google: Google::new(window, store.path.with_file_name("google.key")),
            feeds: Feeds::new(window, store),
            backups: Backups::new(window, store),
            answers: Vec::new(),
            next: None,
            told: None,
            week,
            week_path: store.path.with_file_name(WEEK),
            unsaved: None,
            heard_at: None,
            plays: Plays::parse(&store.read(WRAPS)),
            plays_path: store.path.with_file_name(WRAPS),
            asked: 0,
            tidied: 0,
            was_at: 0.0,
            wraps: [None, None],
            faces: Faces::new(window),
            faced: Vec::new(),
            pictured: false,
            wrapped: None,
            turned: None,
            tops: Default::default(),
            total: 0.0,
            looks_back: None,
            pane: Pane::Files,
            seen: Pane::Files,
            from: 0,
            listeners: Listeners::new(),
            calls: Calls::default(),
            call: None,
            told_by: Told::default(),
            links: Links::default(),
            away: Vec::new(),
            face: None,
        }
    }

    /// The list starts at the top again, where the newest is.
    pub(super) fn first_note(&mut self) {
        self.from = 0;
    }

    fn write_week(&mut self) {
        self.unsaved = None;
        store::keep(&self.week_path, &self.week.write());
    }

    /// The song that played is over.
    fn end_play(&mut self) {
        if self.plays.end().is_some() {
            self.write_plays();
        }
    }

    fn write_plays(&self) {
        store::keep(&self.plays_path, &self.plays.write());
    }

    fn see_wraps(&mut self) {
        let today = today();
        self.wraps = [Span::Week, Span::Month].map(|s| self.plays.wrap(s, today).map(Arc::new));
    }

    fn see_week(&mut self) {
        let today = today();
        self.tops = [false, true].map(|artists| self.week.top(today, 7, artists));
        self.total = self.week.total(today, 7);
    }

    fn browser_of(&self, part: &str) -> Option<&String> {
        self.whose.iter().find(|(p, _)| p == part).map(|(_, b)| b)
    }
}

impl Drop for More {
    fn drop(&mut self) {
        if self.unsaved.is_some() {
            self.write_week();
        }
        self.end_play();
        // whoever quits in the middle of one still has it
        if let Some(Ok(_)) = self.voices.end(&mut self.notes) {
            store::keep(&self.week_path.with_file_name(NOTES), &self.notes.write());
        }
    }
}

pub(super) fn utc() -> i64 {
    unix() as i64
}

pub(super) fn today() -> i64 {
    wall(utc()).div_euclid(DAY)
}

/// `Today`, `Tomorrow` or `Mon 28`.
fn day_of(m: &Meeting) -> String {
    day_at(wall(m.start))
}

pub(super) fn day_at(start: i64) -> String {
    match start.div_euclid(DAY) - today() {
        // it goes on since before
        ..=0 => "Today".into(),
        1 => "Tomorrow".into(),
        _ => now::day(&stamp(start)),
    }
}

/// `18:00`, with its day if that's another one.
fn time_at(at: i64) -> String {
    let time = now::clock(&stamp(at));
    if at.div_euclid(DAY) == today() { time } else { format!("{}, {time}", day_at(at)) }
}

/// The same for a reminder that may come back.
pub(super) fn when(at: i64, every: Option<Every>) -> String {
    match every {
        Some(e) => format!("{}, {}", e.says(at), now::clock(&stamp(at))),
        None => time_at(at),
    }
}

/// `Voice note, 0:42`, where there's no room for its bars.
fn spoken(v: Voice) -> String {
    format!("{}, {}", "Voice note", island::music::song::clock(v.seconds as f32))
}

/// Which task a reminder is on the small island.
fn note_id(l: &Line) -> String {
    format!("{NOTE}{}", l.id)
}

impl App {
    /// The lists on the shelf.
    pub(super) fn panes(&self) -> Panes {
        let set = &self.settings;
        Panes::default()
            .with(Pane::Files, true)
            .with(Pane::Notes, set.notebook)
            .with(Pane::Copied, set.clipboard || self.has_copies())
            .with(Pane::Loads, set.loads && self.more.folder.is_some())
    }

    /// How many lines a list has.
    fn long(&self, pane: Pane) -> usize {
        let m = &self.more;
        match pane {
            Pane::Files => self.shelf.len(),
            Pane::Wrap => 0,
            Pane::Notes => m.notes.all().len(),
            Pane::Copied => self.many_copied(),
            Pane::Loads => m.loads.list.len() + m.recent.len(),
            Pane::Songs => m.tops[0].len(),
            Pane::Artists => m.tops[1].len(),
            Pane::Now => 0,
            Pane::Missed => self.missed().count(),
        }
    }

    fn end_of(&self, pane: Pane, i: usize) -> End {
        let m = &self.more;
        match pane {
            Pane::Copied => End::Two,
            Pane::Missed => self.missed_end(),
            Pane::Loads => match m.loads.list.get(i) {
                Some(l) if m.behind.is_some() || m.browser_of(&l.part).is_some() => End::Word,
                Some(_) => End::Nothing,
                None => End::Sign,
            },
            Pane::Notes => match m.notes.all().get(i) {
                Some(l) if let Some(v) = l.voice => match self.is_open(v) {
                    true => End::Plays,
                    false => End::Voice,
                },
                Some(l) if l.rang && !l.done => End::Word,
                // what doesn't fit can be read somewhere else
                Some(l) if l.text.chars().count() > READS => End::Sign,
                _ => End::Nothing,
            },
            _ => End::Nothing,
        }
    }

    pub(super) fn board_of(&self, pane: Pane) -> Board {
        let (_, most) = pane.row();
        let from = self.first_line(pane);
        let rows = (self.long(pane) - from).min(most);
        let mut ends = [End::Nothing; 5];
        for (i, end) in ends.iter_mut().enumerate().take(rows) {
            *end = self.end_of(pane, from + i);
        }
        let panes = match pane {
            Pane::Songs | Pane::Artists => {
                let has = |p: &&Pane| **p != Pane::Wrap || self.settings.wraps;
                let all = Pane::WEEK.iter().filter(has);
                all.fold(Panes::default(), |all, p| all.with(*p, true))
            }
            Pane::Missed => Panes::going(),
            _ => self.panes(),
        };
        Board { pane, panes, rows, ends, records: pane == Pane::Notes && self.records() }
    }

    /// A list can have become shorter meanwhile.
    pub(super) fn first_line(&self, pane: Pane) -> usize {
        let from = if pane == self.more.seen { self.more.from } else { 0 };
        from.min(self.long(pane).saturating_sub(pane.row().1))
    }

    /// The list that's on the shelf, unless that's the files.
    pub(super) fn board(&self) -> Option<Board> {
        let pane = self.more.pane;
        (pane != Pane::Files && self.panes().has(pane)).then(|| self.board_of(pane))
    }

    pub(super) fn week_board(&self) -> Option<Board> {
        self.more.looks_back.map(|p| self.board_of(p))
    }

    /// Everything on the list that's open, or closes.
    pub(super) fn board_face(&self) -> BoardFace {
        let pane = self.more.seen;
        let board = self.board_of(pane);
        let from = self.first_line(pane);
        let types = pane == Pane::Notes || pane == Pane::Copied && self.is_searching();
        let typed = self.typing.as_ref().filter(|_| types);
        let (head, empty) = self.board_words(pane);
        let noted = typed.filter(|_| pane == Pane::Notes);
        let full = self.more.notes.is_full();
        let comes = match noted.and_then(|t| self.reminder(&t.text)) {
            _ if full && noted.is_some_and(|t| t.wrong) => "There are too many notes".into(),
            Some(r) if r.every.is_some() => when(r.at, r.every),
            Some(r) => format!("{}, {}", day_at(r.at), now::clock(&stamp(r.at))),
            None => String::new(),
        };
        BoardFace {
            board,
            rows: (from..from + board.rows).map(|i| self.row_face(pane, i)).collect(),
            typed: typed.map(|t| t.text.face()),
            comes,
            head,
            empty,
            hears: self.hears().filter(|_| board.records),
        }
    }

    /// What's beside its headings, and in it as long as it's empty.
    fn board_words(&self, pane: Pane) -> (String, [&'static str; 2]) {
        match pane {
            Pane::Notes => {
                let time = self.recorded().unwrap_or_default();
                (time, ["No notes", "Type a line above, and tick it off once it’s done"])
            }
            Pane::Copied => (String::new(), self.no_copies()),
            Pane::Loads => {
                (String::new(), ["No downloads", "What your browser downloads shows up here"])
            }
            Pane::Songs | Pane::Artists => (
                format!("{} in 7 days", week::lasted(self.more.total)),
                ["Nothing counted yet", "A song counts once it played for half a minute"],
            ),
            Pane::Missed => {
                (String::new(), ["Nothing missed", "What your apps sent you waits here"])
            }
            Pane::Files | Pane::Wrap | Pane::Now => (String::new(), [""; 2]),
        }
    }

    fn row_face(&self, pane: Pane, i: usize) -> RowFace {
        let m = &self.more;
        let row = |icon, title: String, about: String| RowFace {
            icon,
            title,
            about,
            ..RowFace::default()
        };
        let face = match pane {
            Pane::Files | Pane::Wrap | Pane::Now => None,
            Pane::Missed => self.missed_face(i),
            Pane::Notes
                if let Some((l, v)) = m.notes.all().get(i).and_then(|l| Some((l, l.voice?))) =>
            {
                let said = wall((v.id / 1000) as i64);
                let time = stamp(said);
                Some(RowFace {
                    done: l.done,
                    text: match said.div_euclid(DAY) == today() {
                        true => now::clock(&time),
                        false => now::day(&time),
                    },
                    voice: Some(self.voice_face(v, i - self.first_line(pane))),
                    ..row(RowIcon::Tick(l.done), spoken(v), String::new())
                })
            }
            Pane::Notes => m.notes.all().get(i).map(|l| RowFace {
                // one that comes back has its next time already
                soon: l.rang || self.tasks.get(&note_id(l)).is_some(),
                done: l.done,
                text: match &l.there {
                    _ if l.done => String::new(),
                    Some(t) => t.due.map(|d| day_at(d * DAY)).unwrap_or_default(),
                    None => l.at.map(|at| when(at, l.every)).unwrap_or_default(),
                },
                end: if l.rang { "In 10 min" } else { "copy" },
                ..row(RowIcon::Tick(l.done), l.text.clone(), String::new())
            }),
            Pane::Copied => self.copied_face(i),
            Pane::Loads => match m.loads.list.get(i) {
                Some(l) => {
                    let part = ((self.now() - l.began) / 60.0).fract() as f32;
                    let end = if m.behind.is_some() { "Show" } else { "Hide browser" };
                    let icon = RowIcon::Ring((part * 60.0).floor() / 60.0);
                    Some(RowFace { end, ..row(icon, l.title().into(), l.about()) })
                }
                None => m.recent.get(i - m.loads.list.len()).map(|r| {
                    let gone = r.when.elapsed().map_or(0, |d| d.as_secs());
                    let mut about = format!("{}, {}", loads::sized(r.size), loads::ago(gone));
                    if let Some(site) = &r.from {
                        about = format!("{about}, {site}");
                    }
                    let done = self.shelf.all().contains(&r.path);
                    let icon = RowIcon::Photo(self.thumb(&r.path));
                    let end = if done { "done" } else { "add" };
                    RowFace { end, ..row(icon, shelf::name(&r.path), about) }
                }),
            },
            Pane::Songs | Pane::Artists => {
                m.tops[(pane == Pane::Artists) as usize].get(i).map(|t| {
                    let often = week::often(t.times).to_owned();
                    let about = if t.by.is_empty() { often } else { format!("{}, {often}", t.by) };
                    RowFace {
                        text: week::lasted(t.seconds),
                        ..row(RowIcon::Rank(i + 1), t.name.clone(), about)
                    }
                })
            }
        };
        face.unwrap_or_default()
    }

    /// Whether that line of the list is kept, or on the shelf already.
    pub(super) fn row_is_on(&self, i: usize) -> bool {
        let Some(pane) = self.board().map(|b| b.pane) else { return false };
        let row = self.row_face(pane, self.first_line(pane) + i);
        row.pinned || row.end == "done" || row.voice.is_some_and(|v| v.plays)
    }

    /// The files whose pictures are about to be seen.
    pub(super) fn wants_thumbs(&self) -> Vec<PathBuf> {
        let pane = Pane::Loads;
        if self.more.seen != pane || self.fades.views[BOARD].now() <= 0.0 {
            return Vec::new();
        }
        let first = self.first_line(pane).saturating_sub(self.more.loads.list.len());
        self.more.recent.iter().skip(first).take(pane.row().1).map(|r| r.path.clone()).collect()
    }

    /// Another list may be on show, and what was ticked off goes with its page.
    pub(super) fn turn_board(&mut self, view: View) {
        let pane = match view {
            View::Open(places::Page::Board(b)) => b.pane,
            _ => Pane::Files,
        };
        if pane != Pane::Notes && self.more.notes.sweep() {
            self.keep_notes();
            self.tidy_voices();
        }
        if pane != Pane::Files && pane != self.more.seen {
            (self.more.seen, self.more.from) = (pane, 0);
            self.fades.views[BOARD].again();
        }
        if self.brain.page_open() != Some(Tab::Going) {
            self.more.told_by.looks = false;
        }
        if self.more.looks_back.is_some() && self.brain.page_open() != Some(Tab::Music) {
            self.more.looks_back = None;
        }
        if self.more.wrapped.is_some() && self.brain.page_open() != Some(Tab::Music) {
            self.old_wrap = self.wrap_face();
            self.more.wrapped = None;
        }
    }

    pub(super) fn is_writing(&self) -> bool {
        let writes = |b: Board| b.pane == Pane::Notes && !b.records;
        matches!(self.view(), View::Open(places::Page::Board(b)) if writes(b))
    }

    /// The voice note in a line of the list that's open.
    pub(super) fn voice_in(&self, row: usize) -> Option<Voice> {
        let View::Open(places::Page::Board(b)) = self.view() else { return None };
        let line = self.more.notes.all().get(self.first_line(b.pane) + row);
        line.filter(|_| b.pane == Pane::Notes)?.voice
    }

    /// How many letters fit into what's typed right now.
    pub(super) fn longest(&self) -> usize {
        let long = self.is_writing() || self.bar.is_some() || self.is_on_agenda();
        if long { LONGEST } else { LONGEST_NAME }
    }

    pub(super) fn keep_picks(&self) {
        let lines: String = self.more.picks.iter().map(|p| format!("{p}\n")).collect();
        self.store.keep(PICKED, &lines);
    }

    /// Someone picked something from the screen, or didn't want to any more.
    pub(super) fn hear_picked(&mut self) {
        match self.pipette.picked() {
            Some(Found::Colour(c)) => self.keep_colour(c),
            Some(Found::Words(read)) => self.keep_words(read),
            None => {}
        }
    }

    fn keep_words(&mut self, read: Read) {
        self.calls_until = self.now() + self.settings.notes as f64;
        let words = match read {
            Read::Words(text) => {
                let listed = self.settings.clipboard;
                if listed {
                    self.more.copied.clips.add(What::Text(text.clone()));
                }
                if !self.copy(&text) {
                    return;
                }
                let words = match text.lines().count() {
                    1 => "The text is copied".to_string(),
                    n => format!("{n} lines are copied"),
                };
                let tap = if listed { Tap::Copied } else { Tap::Nothing };
                return self.say(self.smile(&words, ":)"), Icon::Text, tap, None);
            }
            Read::Nothing => self.smile("No text there", ":("),
            Read::NoLanguage => {
                let words = "Add a language Windows can read".into();
                return self.say(words, Icon::Text, Tap::Link(LANGUAGES.into()), None);
            }
        };
        self.say(words, Icon::Text, Tap::Nothing, None);
    }

    fn keep_colour(&mut self, c: [u8; 3]) {
        let code = self.settings.code.write(c);
        self.more.picks.retain(|p| *p != code);
        self.more.picks.insert(0, code.clone());
        self.more.picks.truncate(PICKS);
        self.keep_picks();
        self.calls_until = self.now() + self.settings.notes as f64;
        if self.copy(&code) {
            self.say(format!("{code} is copied"), Icon::Swatch(c), Tap::Copied, None);
        }
    }

    pub(super) fn keep_snippets(&mut self) {
        self.store.keep(SNIPPETS, &self.more.snippets.write());
    }

    /// What they're called and how each begins, for the settings.
    pub(super) fn snippet_facts(&self) -> Vec<(String, String)> {
        let all = self.more.snippets.all().iter();
        all.map(|s| (format!(";{}", s.name), clips::says(&s.text).0)).collect()
    }

    pub(super) fn remove_snippet(&mut self, i: usize) {
        self.more.snippets.remove(i);
        self.keep_snippets();
    }

    pub(super) fn keep_notes(&mut self) {
        self.store.keep(NOTES, &self.more.notes.write());
        // those with a time are in the calendar as well
        self.see_days();
    }

    pub(super) fn reminder(&self, text: &str) -> Option<Reminder> {
        remind::read(text, wall(utc()))
    }

    /// Enter was pressed there. The next one can follow right away.
    pub(super) fn write_note(&mut self) {
        let Some(text) = self.typing.as_ref().map(|t| t.text.clone()) else { return };
        let reminder = self.reminder(&text);
        let Some(t) = &mut self.typing else { return };
        let added = match &reminder {
            Some(r) => self.more.notes.remind(&r.what, r.at, r.every),
            None => self.more.notes.add(&text),
        };
        if added {
            t.text.clear();
            self.more.from = 0;
            self.keep_notes();
        } else {
            t.wrong = true;
        }
    }

    /// Something was typed for a timer that's a reminder instead.
    pub(super) fn reminds(&mut self) -> bool {
        let Some(t) = self.typing.as_ref().filter(|_| self.settings.notebook) else { return false };
        let Some(r) = self.reminder(&t.text).filter(|r| r.clock) else { return false };
        if Timer::is_long(&t.text, &r.what) {
            return false;
        }
        if !self.more.notes.remind(&r.what, r.at, r.every) {
            return false;
        }
        self.keep_notes();
        self.stop_typing();
        self.brain.close();
        self.say(format!("Reminder: {}", when(r.at, r.every)), Icon::Clock, Tap::Notes, None);
        true
    }

    /// Says what someone wanted to hear of again. It stays on the small island until
    /// they saw it.
    fn see_notes(&mut self) {
        if !self.settings.notebook {
            return;
        }
        let due = self.more.notes.ring(wall(utc()));
        let Some(last) = due.last() else { return };
        for l in &due {
            let news = tasks::News {
                id: note_id(l),
                title: l.text.clone(),
                about: "Reminder".to_owned(),
                count: l.at.map(|at| now::clock(&stamp(at))),
                part: Some(1.0),
                held: true,
                ..tasks::News::default()
            };
            self.tasks.hear(news, self.now());
        }
        self.keep_notes();
        self.stage.pick(Going::Task(note_id(last)));
        self.calls_until = self.now() + self.settings.notes as f64;
        self.say_needed(None, last.text.clone(), Icon::Clock, Tap::Notes);
        self.chime();
        self.see_tasks();
    }

    /// Someone saw it. True if it was on the small island.
    fn quiet_note(&mut self, i: usize) -> bool {
        let id = self.more.notes.all().get(i).map(note_id);
        let Some(id) = id.filter(|id| self.tasks.get(id).is_some()) else { return false };
        self.tasks.end(&id);
        self.see_tasks();
        true
    }

    pub(super) fn scroll_board(&mut self, by: isize) {
        let View::Open(places::Page::Board(b)) = self.view() else { return };
        let most = self.long(b.pane) - b.rows;
        self.more.from = self.first_line(b.pane).saturating_add_signed(by).min(most);
    }

    pub(super) fn open_week(&mut self) {
        self.more.see_week();
        self.looked.clear();
        // the look back would be on top of it
        self.leave_week();
        self.open(Tab::Music);
        self.more.looks_back = Some(Pane::Songs);
    }

    /// The look back, at whichever there is.
    pub(super) fn open_wrap(&mut self, span: Option<Span>) {
        self.more.see_wraps();
        let [week, month] = &self.more.wraps;
        let first = if week.is_none() && month.is_some() { Span::Month } else { Span::Week };
        self.looked.clear();
        self.open(Tab::Music);
        self.more.wrapped = Some((span.unwrap_or(first), Sheet::default()));
        self.more.turned = None;
        self.view_since = Instant::now();
        self.ask_faces();
    }

    /// The pictures of the look back that's open, as far as they aren't there yet.
    fn ask_faces(&mut self) {
        let all = |w: &Arc<Wrap>| w.likenesses().concat();
        let known: Vec<_> = self.more.wraps.iter().flatten().flat_map(all).collect();
        self.more.faced.retain(|(l, ..)| known.contains(l));
        let mut wanted = self.wrap().map(all).unwrap_or_default();
        wanted.retain(|l| self.more.faced.iter().all(|(have, ..)| have != l));
        if !self.settings.wrap_pictures {
            wanted.clear();
        }
        self.more.faces.ask(wanted);
    }

    pub(super) fn hear_faces(&mut self) {
        let more = &mut self.more;
        for (l, face) in more.faces.found.try_iter() {
            if more.faced.iter().all(|(have, ..)| *have != l) {
                more.faced.push((l, face, Instant::now()));
            }
        }
    }

    fn wrap(&self) -> Option<&Arc<Wrap>> {
        self.more.wraps[self.more.wrapped?.0 as usize].as_ref()
    }

    pub(super) fn wrap_size(&self) -> Option<places::Back> {
        let (span, sheet) = self.more.wrapped?;
        let sheets = if self.wrap().is_some() { Sheet::ALL.len() } else { 0 };
        Some(places::Back { at: sheet as usize, sheets, month: span == Span::Month })
    }

    /// The colours behind the page of it that shows.
    pub(super) fn wrap_colours(&self) -> [Colour; 4] {
        let sheet = self.more.wrapped.map_or(Sheet::default(), |(_, s)| s);
        let Some(w) = self.wrap() else { return shades([0.55, 0.36, 0.96]) };
        let all = if self.settings.wrap_pictures { w.likenesses() } else { Default::default() };
        w.palette(sheet, |singer, i| {
            let l = all[singer as usize].get(i)?;
            self.more.faced.iter().find(|(have, ..)| have == l)?.1.palette
        })
    }

    pub(super) fn wrap_face(&self) -> Option<WrapFace> {
        let (span, sheet) = self.more.wrapped?;
        let wrap = self.wrap().cloned();
        let at = |day: i64| stamp(day * DAY);
        let of = |w: &Wrap| {
            let month = w.span == Span::Month;
            WrapWords {
                when: now::between(&at(w.from), &at(w.to - 1), month && w.whole),
                hour: now::hour(w.hour() as u8),
                hours: [0, 6, 12, 18].map(now::hour),
                day: if month {
                    now::day(&at(w.day().0))
                } else {
                    now::day_name(&at(w.day().0), false)
                },
                each: (w.from..w.to)
                    .map(|d| if month { now::day(&at(d)) } else { now::day_name(&at(d), false) })
                    .collect(),
                days: match month {
                    true => Vec::new(),
                    false => (w.from..w.to).map(|d| now::day_name(&at(d), true)).collect(),
                },
            }
        };
        let words = wrap.as_ref().map(|w| of(w)).unwrap_or_default();
        let old = self.more.turned.filter(|t| t.0 == span && t.1 != sheet).map(|t| t.1);
        let on = old.is_none_or(|o| (o as usize) < sheet as usize);
        let time = if self.flowing(self.view()) { self.flowed } else { STILL };
        let shown = |l: &Likeness| {
            let (_, face, since) = self.more.faced.iter().find(|(have, ..)| have == l)?;
            let age = since.elapsed().as_secs_f32();
            let seen = if self.motion { ease(DECEL, (age / 0.6).min(1.0)) } else { 1.0 };
            Some(Portrait { face: face.clone(), seen })
        };
        let faces = wrap.as_ref().filter(|_| self.settings.wrap_pictures).map(|w| w.likenesses());
        let faces = faces.unwrap_or_default().map(|all| all.iter().map(shown).collect());
        Some(WrapFace { size: self.wrap_size()?, sheet, wrap, words, faces, old, on, time })
    }

    /// To the page before or after. True if it's one of these.
    pub(super) fn turn_wrap(&mut self, on: bool) -> bool {
        let there = self.wrap().is_some();
        let old = self.more.wrapped;
        let Some((_, sheet)) = self.more.wrapped.as_mut() else { return false };
        let to = (*sheet as usize).saturating_add_signed(if on { 1 } else { -1 });
        if let Some(s) = Sheet::ALL.get(to).filter(|s| there && *s != sheet) {
            *sheet = *s;
            self.more.turned = old;
            self.view_since = Instant::now();
        }
        true
    }

    pub(super) fn open_pane(&mut self, pane: Pane) {
        self.more.pane = pane;
        self.open(Tab::Shelf);
    }

    /// The same by some keys, and again to close it.
    pub(super) fn call_pane(&mut self, pane: Pane) -> Result<()> {
        if !self.panes().has(pane) {
            // that's where to turn it on
            let to = if pane == Pane::Loads { Section::Loads } else { Section::Shelf };
            return self.show_settings(to);
        }
        let other = std::mem::replace(&mut self.more.pane, pane) != pane;
        if other && self.view().tab() == Some(Tab::Shelf) {
            return Ok(());
        }
        self.call_up(Some(Tab::Shelf))
    }

    /// Back from what was listened to, if that's open.
    pub(super) fn leave_week(&mut self) -> bool {
        if self.more.wrapped.is_some() {
            self.old_wrap = self.wrap_face();
        }
        self.more.wrapped.take().is_some() || self.more.looks_back.take().is_some()
    }

    /// A click on something only this knows of.
    pub(super) fn click_more(&mut self, b: Button) -> bool {
        let board = match self.view() {
            View::Open(places::Page::Board(b)) => Some(b.pane),
            _ => None,
        };
        match (b, board) {
            (Button::Pane(Pane::Wrap), _) => self.open_wrap(None),
            (Button::Span(month), _) => {
                self.open_wrap(Some(if month { Span::Month } else { Span::Week }));
            }
            (Button::Turn(on), _) if self.more.wrapped.is_some() => _ = self.turn_wrap(on),
            (Button::Leave, _) if self.more.wrapped.is_some() => _ = self.leave_week(),
            (Button::Tab(Tab::Music), _) if self.more.wrapped.is_some() => {
                (self.more.wrapped, self.more.looks_back) = (None, None);
            }
            (Button::Pane(p), _) => {
                self.stop_typing();
                match p.tab() {
                    Tab::Music => self.more.looks_back = Some(p),
                    Tab::Going => self.more.told_by.looks = p == Pane::Missed,
                    _ => self.more.pane = p,
                }
            }
            (Button::Leave | Button::Tab(Tab::Music), Some(Pane::Songs | Pane::Artists)) => {
                self.leave_week();
            }
            (Button::Clear, Some(Pane::Copied)) => {
                self.clear_copied();
                self.more.picks.clear();
                self.keep_picks();
            }
            (Button::Clear, Some(Pane::Missed)) => self.clear_missed(),
            (Button::Tab(Tab::Going), Some(Pane::Missed)) => self.more.told_by.looks = false,
            (Button::Folder, _) => {
                if let Some(f) = &self.more.folder {
                    others::open(&f.path.to_string_lossy());
                }
            }
            (Button::Write, _) => self.start_typing(),
            (Button::Record, _) => self.record(),
            (Button::Delete, Some(Pane::Notes)) => self.drop_voice(),
            (Button::Faster, _) => self.voice_faster(),
            (Button::Join, _) if self.stops_voice() => self.end_voice(),
            (Button::Join, _) => {
                if let Some(link) = self.more.next.as_ref().and_then(|m| m.link.clone()) {
                    others::open(&link);
                }
            }
            (Button::Row(i), Some(pane)) => self.pick_row(pane, self.first_line(pane) + i),
            (Button::RowEnd(i), Some(pane)) => self.end_row(pane, self.first_line(pane) + i),
            (Button::Pin(i), Some(Pane::Missed)) => {
                self.snooze_missed(self.first_line(Pane::Missed) + i);
            }
            (Button::Pin(i), Some(pane)) => self.pin_copy(self.first_line(pane) + i),
            _ => return false,
        }
        true
    }

    fn pick_row(&mut self, pane: Pane, i: usize) {
        match pane {
            Pane::Notes => {
                // for today, one that comes back is done with that
                if self.quiet_note(i) && self.more.notes.all()[i].every.is_some() {
                    return;
                }
                self.more.notes.tick(i);
                self.tick_there(i);
                self.keep_notes();
            }
            Pane::Copied => self.copy_again(i),
            Pane::Missed => self.pick_missed(i),
            Pane::Loads => {
                let Some(r) = self.recent(i) else { return };
                // a click that's only a look shouldn't start a program
                if loads::runs(&shelf::name(&r.path)) {
                    others::show_in_folder(&r.path);
                } else {
                    others::open(&r.path.to_string_lossy());
                }
            }
            _ => {}
        }
    }

    fn end_row(&mut self, pane: Pane, i: usize) {
        match pane {
            Pane::Notes if let Some(v) = self.more.notes.all().get(i).and_then(|l| l.voice) => {
                self.play_voice(v);
            }
            Pane::Notes if self.end_of(pane, i) == End::Sign => {
                let text = self.more.notes.all()[i].text.clone();
                self.brain.close();
                if self.copy(&text) {
                    self.say("The note is copied".into(), Icon::Ended(true), Tap::Nothing, None);
                }
            }
            Pane::Notes => {
                self.quiet_note(i);
                self.more.notes.later(i, wall(utc()) + LATER);
                self.keep_notes();
            }
            Pane::Copied => self.forget_copy(i),
            Pane::Missed => self.end_missed(i),
            Pane::Loads => match self.more.loads.list.get(i).map(|l| l.part.clone()) {
                Some(part) => self.hide_browser(&part),
                None => {
                    if let Some(r) = self.recent(i) {
                        self.put_on_shelf(vec![r.path]);
                    }
                }
            },
            _ => {}
        }
    }

    fn recent(&self, i: usize) -> Option<Recent> {
        self.more.recent.get(i.checked_sub(self.more.loads.list.len())?).cloned()
    }

    /// The file of a line that can be dragged off its list.
    pub(super) fn file_in(&self, row: usize) -> Option<PathBuf> {
        let View::Open(places::Page::Board(b)) = self.view() else { return None };
        let i = self.first_line(b.pane) + row;
        self.recent(i).filter(|_| b.pane == Pane::Loads).map(|r| r.path)
    }

    /// What the clock shows in so many seconds.
    pub(super) fn clock_in(&self, seconds: f32) -> String {
        now::clock(&stamp(wall(utc()) + seconds as i64))
    }

    /// Words with a smiley at their end, unless those are switched off.
    pub(super) fn smile(&self, words: &str, face: &str) -> String {
        self.smiling(words.to_owned(), face)
    }

    pub(super) fn smiling(&self, words: String, face: &str) -> String {
        if self.settings.smileys && !face.is_empty() { format!("{words} {face}") } else { words }
    }

    /// Puts the browser of a download out of sight, or brings it back.
    pub(super) fn hide_browser(&mut self, part: &str) {
        if self.more.behind.take().is_some() {
            return;
        }
        let Some(file) = self.more.browser_of(part).cloned() else { return };
        self.more.behind = Behind::hide(&file, hidden());
        let words = match &self.more.behind {
            Some(b) => format!("{} goes on out of sight", b.name),
            None => self.smile("There’s no window to hide", ":o"),
        };
        self.say_for(Some(Logo::App(file)), words, Icon::Words, Tap::Loads);
    }

    /// Something else is in the folder with downloads.
    pub(super) fn hear_loads(&mut self) {
        let Some(f) = &self.more.folder else { return };
        let looks: Vec<_> = f.looks.try_iter().collect();
        for look in looks {
            let news = self.more.loads.look(&look.files, self.now());
            (self.more.recent, self.more.whose) = (look.recent, look.whose);
            for n in news {
                let (id, name) = match n {
                    LoadNews::Began(_) => continue,
                    LoadNews::Done(id, name) => (id, Some(name)),
                    LoadNews::Gone(id) => (id, None),
                };
                self.end_load(id, name);
            }
        }
        self.see_loads();
    }

    fn end_load(&mut self, id: u32, name: Option<String>) {
        self.tasks.end(&format!("{LOAD}{id}"));
        self.more.offered.retain(|o| *o != id);
        let shown = self.more.shown.extract_if(.., |s| *s == id).count() > 0;
        if self.more.loads.list.is_empty()
            && let Some(b) = self.more.behind.take()
            && name.is_some()
            && self.settings.behind == After::Close
        {
            // otherwise it's back by now
            b.close();
        }
        let Some(name) = name else { return };
        let Some(file) = self.more.folder.as_ref().map(|f| f.path.join(&name)) else { return };
        if self.settings.keeps_loads {
            self.put_on_shelf(vec![file.clone()]);
        }
        if shown {
            let words = self.smiling(format!("{name} is here"), ":)");
            self.say(words, Icon::Photo(None), Tap::Loads, Some(file));
        }
    }

    /// Those that take longer than a moment have a place on the small island.
    fn see_loads(&mut self) {
        let now = self.now();
        let mut offer = None;
        for l in &self.more.loads.list {
            let id = format!("{LOAD}{}", l.id);
            if now - l.began < LOADS || self.more.away.contains(&id) {
                continue;
            }
            if !self.more.shown.contains(&l.id) {
                self.more.shown.push(l.id);
            }
            let browser = self.more.browser_of(&l.part);
            let news = tasks::News {
                id,
                title: l.title().into(),
                about: l.about(),
                count: Some(loads::sized(l.size)),
                held: true,
                logo: browser.map(|b| Logo::App(b.clone())),
                ..tasks::News::default()
            };
            self.tasks.hear(news, now);
            if let Some(b) = browser
                && now - l.began > OFFERS
                && self.more.behind.is_none()
                && !self.more.offered.contains(&l.id)
            {
                offer = Some((l.id, l.part.clone(), b.clone()));
            }
        }
        if let Some((id, part, browser)) = offer.filter(|_| self.notice.is_none()) {
            self.more.offered.push(id);
            let words = format!("Click to hide {} until it’s done", others::name_of(&browser));
            self.say_for(Some(Logo::App(browser)), words, Icon::Words, Tap::Behind(part));
        }
        self.see_tasks();
    }

    /// Whoever uses the microphone for a call.
    fn see_call(&mut self) {
        let (now, wanted) = (self.now(), self.settings.in_call);
        let heard = self.more.listeners.look(wanted);
        self.more.calls.look(now, heard, self.privacy.live().call.as_ref());
        let user = self.more.calls.now.as_ref().map(|c| c.user.clone()).filter(|_| wanted);
        if self.more.call.as_ref().map(|(u, _)| u) == user.as_ref() {
            return;
        }
        crash::detail(|| format!("a call {}", if user.is_some() { "began" } else { "ended" }));
        if let Some((u, since)) = self.more.call.take() {
            self.tasks.end(CALL);
            if now - since > CALLED && self.settings.in_call {
                let long = island::music::song::clock((now - since) as f32);
                let words = format!("A call of {long} in {}", u.name);
                self.say_for(Some(Logo::App(u.app)), words, Icon::Words, Tap::Nothing);
            }
        }
        if let Some(u) = user {
            let news = tasks::News {
                id: CALL.into(),
                title: u.name.clone(),
                about: "In a call".to_owned(),
                held: true,
                logo: Some(Logo::App(u.app.clone())),
                ..tasks::News::default()
            };
            self.tasks.hear(news, now);
            // without a place beside the song, it takes the middle
            if !self.settings.second {
                self.stage.pick(Going::Task(CALL.into()));
            }
            self.calls_until = now + self.settings.notes as f64;
            self.more.call = Some((u, now));
        }
    }

    /// What calendars said that were asked.
    pub(super) fn hear_calendars(&mut self) {
        for (address, said) in self.more.calendars.said.try_iter().collect::<Vec<_>>() {
            if !self.more.calendars.list.iter().any(|a| a.address == address) {
                continue; // it was taken off meanwhile
            }
            let at = self.more.answers.iter().position(|a| a.address == address);
            let before = at.map(|i| self.more.answers.swap_remove(i));
            let answer = match said {
                calendars::Said::Meetings(name, colour, meetings) => {
                    self.more.calendars.name(&address, name);
                    let now = utc();
                    let next = |m: &&Meeting| m.end > now && m.start < now + 14 * DAY;
                    let about = match meetings.iter().filter(next).count() {
                        1 => "1 meeting in the next days".into(),
                        n => format!("{n} meetings in the next days"),
                    };
                    Answer { address, meetings: Some(meetings), colour, about }
                }
                calendars::Said::NoCalendar => {
                    let about = "There’s no calendar behind this link".into();
                    Answer { address, meetings: None, colour: None, about }
                }
                // without internet the old ones are better than none
                calendars::Said::Nothing => {
                    let about = "No answer. It tries again soon".into();
                    let (meetings, colour) =
                        before.map_or((None, None), |b| (b.meetings, b.colour));
                    Answer { address, meetings, colour, about }
                }
            };
            self.more.answers.push(answer);
        }
        self.hear_google();
        self.see_days();
    }

    pub(super) fn see_meetings(&mut self) {
        let now = utc();
        let ahead = (self.settings.ahead * 60.0) as i64;
        let key = |m: &Meeting| format!("{MEET}{}{}", m.start, m.id);
        let next = self.days.coming(LATE).find(|m| {
            let left = m.start - now;
            ahead > 0
                && !m.all_day
                && (-LATE..=ahead).contains(&left)
                && !self.more.away.contains(&key(m))
        });
        self.more.next = next.cloned();
        let Some(m) = self.more.next.clone() else {
            self.tasks.end(MEET);
            return;
        };
        let left = m.start - now;
        let count = match until(left) {
            Some(w) => w.trim_start_matches("in ").to_owned(),
            None => String::new(),
        };
        let place = m.link.as_deref().map(calendar::room_name).unwrap_or(&m.place);
        let news = tasks::News {
            id: MEET.into(),
            title: m.title.clone(),
            about: if place.is_empty() { "Next meeting".to_owned() } else { place.into() },
            count: Some(count),
            part: Some((left as f32 / ahead as f32).clamp(0.0, 1.0)),
            held: true,
            ..tasks::News::default()
        };
        self.tasks.hear(news, self.now());
        let this = (m.id.clone(), m.start);
        if left <= 0 && self.more.told.as_ref() != Some(&this) {
            self.more.told = Some(this);
            // one that began before the island did is no news
            if left > -60 {
                self.calls_until = self.now() + self.settings.notes as f64;
                let (words, tap) = match m.link {
                    Some(l) => (format!("Click to join {}", m.title), Tap::Link(l)),
                    None => (format!("{} starts now", m.title), Tap::Open(Tab::Calendar)),
                };
                self.say_needed(None, words, Icon::Clock, tap);
            }
        }
    }

    /// Adds the calendar whose link was copied.
    pub(super) fn add_calendar(&mut self) {
        let link = others::pasted(self.windows.island).and_then(|t| calendar::address(&t));
        let words = match link {
            Some(_) if self.more.calendars.list.len() >= calendar::CALENDARS => {
                "There’s no room for another one"
            }
            Some(link) => {
                self.more.calendars.add(link);
                self.went(Part::Calendar, true);
                "Getting your calendar"
            }
            None => {
                self.went(Part::Calendar, false);
                "Copy the link of a calendar first"
            }
        };
        self.tell_of_change(words.into(), None);
    }

    pub(super) fn remove_calendar(&mut self, i: usize) {
        if let Some(gone) = self.more.calendars.remove(i) {
            self.more.answers.retain(|a| a.address != gone.address);
            self.see_days();
            let words = format!("{} is gone from here", gone.title());
            self.tell_of_change(words, None);
        }
    }

    /// For the settings: what each is called, and how it's going.
    pub(super) fn calendar_facts(&self) -> Vec<(String, String, [f32; 4])> {
        let about = |address: &str| {
            let answer = self.more.answers.iter().find(|a| a.address == address);
            answer.map_or("Asking for it …".into(), |a| a.about.clone())
        };
        let list = self.more.calendars.list.iter().enumerate();
        list.map(|(i, a)| {
            let about = match a.hidden {
                true => "Hidden. A click on it in the big calendar shows it again".into(),
                false => about(&a.address),
            };
            (a.title().to_owned(), about, self.calendar_colour(i))
        })
        .collect()
    }

    /// Counts what plays, if that's wanted.
    fn hear_week(&mut self) {
        let now = Instant::now();
        let gone = self.more.heard_at.replace(now).map_or(0.0, |t| (now - t).as_secs_f32());
        // the same song once more is another time it played
        let time = self.now();
        let at = self.listening.last().and_then(|s| Some((s.position(time), s.timeline?.length)));
        let was = std::mem::replace(&mut self.more.was_at, at.map_or(0.0, |(p, _)| p));
        if at.is_some_and(|(p, length)| starts_over(was, p, length)) {
            self.starts_song();
        }
        let only = self.settings.only_songs;
        if self.more.plays.only_songs != only {
            self.more.plays.only_songs = only;
            self.more.see_wraps();
        }
        let song = self.listening.last().filter(|s| s.playing && !s.title.is_empty());
        // nobody writes down the words of a video
        let sung = song.is_some_and(|s| self.has_words(s));
        let is_song = |s: &&Song| {
            sung || !s.video && apps::is_song(&s.app, &s.title, &s.artist, &s.spot.album)
        };
        let song = song.filter(|s| !only || is_song(s));
        if let Some(s) = song.filter(|_| self.settings.listening) {
            self.more.week.hear(today(), &s.title, &s.artist, gone);
            self.more.unsaved.get_or_insert(now);
        }
        if let Some(s) = song.filter(|_| self.settings.wraps) {
            // one without a colour gets another once it's looked back at
            let c = if s.accent == PEACH { [0.5; 3] } else { s.accent };
            let whole = |c: Colour| c.map(|v| (v * 255.0).round() as u8);
            let play = Play {
                at: wall(utc()),
                seconds: 0.0,
                colour: whole(c),
                flow: s.cover.as_ref().map(|_| s.palette.map(whole)),
                app: s.app.clone(),
                title: s.title.clone(),
                artist: s.artist.clone(),
                album: s.spot.album.clone(),
                song: sung,
            };
            if self.more.plays.hear(play, gone).is_some() {
                self.more.write_plays();
            }
        } else if !self.settings.wraps {
            self.more.end_play();
        }
        self.tell_of_wraps();
        if self.more.unsaved.is_some_and(|t| t.elapsed() > WRITES) {
            self.more.write_week();
            self.more.see_week();
        }
    }

    pub(super) fn starts_song(&mut self) {
        self.more.week.starts();
        self.more.end_play();
    }

    /// Once a week and a month are over, there's something to look back on.
    fn tell_of_wraps(&mut self) {
        let today = today();
        // what's too old goes, whether someone still wants wraps or not
        if self.more.tidied != today {
            self.more.tidied = today;
            if self.more.plays.tidy(today) {
                self.more.write_plays();
            }
        }
        // not in the middle of something else
        let busy = self.notice.is_some() || self.brain.is_open() || self.now() < 20.0;
        if !self.settings.wraps || busy || !self.is_seen() || self.more.asked == today {
            return;
        }
        self.more.asked = today;
        let news = self.more.plays.news(today);
        if news.is_some() {
            self.more.write_plays();
        }
        let words = match news {
            Some(Span::Week) => "Your week in music is ready",
            Some(Span::Month) => "Your month in music is ready",
            None => return,
        };
        self.say(words.into(), Icon::Look, Tap::Wrap(news.unwrap_or_default()), None);
    }

    pub(super) fn forget_week(&mut self) {
        self.more.week = Week::default();
        self.more.plays = Plays::default();
        self.more.write_plays();
        self.more.wraps = [None, None];
        self.more.faced.clear();
        self.more.write_week();
        self.more.see_week();
    }

    /// Everything someone wrote, copied or added.
    pub(super) fn forget_more(&mut self) {
        self.forget_week();
        (0..self.more.notes.all().len()).for_each(|i| _ = self.quiet_note(i));
        self.more.notes = Notes::default();
        self.forget_voices();
        self.forget_backups();
        self.forget_copied();
        self.more.picks.clear();
        self.keep_picks();
        self.more.snippets = Snippets::default();
        self.keep_snippets();
        while !self.more.calendars.list.is_empty() {
            self.more.calendars.remove(0);
        }
        self.more.answers.clear();
        self.more.google.unlink();
        self.forget_feeds();
        self.forget_days();
    }

    /// Every half a second.
    pub(super) fn look_at_more(&mut self) {
        self.hear_week();
        self.see_notes();
        self.see_voice();
        self.see_bar();
        self.see_call();
        self.see_meetings();
        self.tell_of_hub();
        self.tell_of_feeds();
        self.tell_of_toasts();
        self.look_again_inside();
        images::tidy();
        if self.more.behind.as_mut().is_some_and(Behind::is_back) {
            // someone opened it, so the rest of it comes back as well
            self.more.behind = None;
        }
    }

    /// What someone has to know who reads the log.
    fn introduce(&self) {
        let motion = if self.motion { "on" } else { "off" };
        crash::detail(|| {
            format!(
                "detailed log is on: Windows {}, motion {motion}, by {:?}",
                store::build(),
                self.updater.able
            )
        });
        for s in screens::all() {
            let [left, top, right, bottom] = s.area;
            crash::detail(|| {
                let on = if s.name == self.screen.name { ", the island is here" } else { "" };
                let (wide, high) = (right - left, bottom - top);
                format!("screen: {wide} x {high} at {left}, {top}, scale {:.2}{on}", s.scale)
            });
        }
        let links = Agent::ALL.iter().zip(self.links).map(|(a, l)| format!("{} {l:?}", a.name()));
        crash::detail(|| format!("links: {}", links.collect::<Vec<_>>().join(", ")));
        crash::detail(|| {
            let own = settings::changes(&Settings::default(), &self.settings);
            format!("not as usual in the settings: {}", own.join(", "))
        });
    }

    /// What the settings want of all this.
    pub(super) fn follow_more(&mut self) {
        if crash::details(self.settings.details) {
            self.introduce();
        }
        let set = &self.settings;
        if !set.clipboard {
            self.clear_copied();
        }
        let set = &self.settings;
        if set.loads && self.more.folder.is_none() {
            self.more.folder = Folder::new(self.windows.island);
        } else if !set.loads && self.more.folder.is_some() {
            self.more.folder = None;
            self.more.behind = None;
            self.more.shown.clear();
            for l in std::mem::take(&mut self.more.loads).list {
                self.tasks.end(&format!("{LOAD}{}", l.id));
            }
        }
        self.lookup.keeps(self.settings.keeps_words);
        images::keep(self.settings.keeps_pictures);
        let pictured = self.settings.wrap_pictures;
        if std::mem::replace(&mut self.more.pictured, pictured) != pictured {
            // one that's open gets them right away, or no more of them
            self.ask_faces();
        }
        images::keep_maps(self.settings.maps);
        self.see_call();
        self.see_days();
        self.follow_hub();
        self.follow_feeds();
        self.follow_toasts();
        if self.more.week.is_empty() != self.more.tops[0].is_empty() {
            self.more.see_week();
        }
    }

    /// Goes where this belongs, if it's one of the island's own. `far` is for more
    /// than a look at it.
    pub(super) fn go_to_own(&mut self, id: &str, far: bool) -> bool {
        if id == MEET {
            self.open_next();
        } else if id.starts_with(LOAD) {
            self.open_pane(Pane::Loads);
        } else if id.starts_with(NOTE) {
            self.tasks.end(id);
            self.open_pane(Pane::Notes);
        } else if id == VOICE {
            self.open_pane(Pane::Notes);
        } else if let Some((u, _)) = self.more.call.as_ref().filter(|_| id == CALL && far) {
            let file = u.app.rsplit('\\').next().unwrap_or(&u.app);
            others::show_player(file);
            self.brain.close();
        } else {
            return self.go_to_hub(id) || far && self.go_to_obs(id);
        }
        true
    }

    /// It goes on, but nobody wants to see it.
    pub(super) fn take_off(&mut self, id: &str) {
        if let Some(m) = self.more.next.as_ref().filter(|_| id == MEET) {
            self.more.away.push(format!("{MEET}{}{}", m.start, m.id));
        } else if id.starts_with(LOAD) {
            self.more.away.push(id.into());
        } else if id == VOICE {
            self.end_voice();
        } else {
            self.take_off_run(id);
        }
        let many = self.more.away.len().saturating_sub(50);
        self.more.away.drain(..many);
    }

    /// Those with a button on the small island: true to join something or end a voice
    /// note, false for the microphone.
    pub(super) fn has_button(&self, id: &str) -> Option<bool> {
        if id == VOICE || id == MEET && self.more.next.as_ref()?.link.is_some() {
            return Some(true);
        }
        (id == CALL && self.more.calls.now.is_some()).then_some(false)
    }

    /// The button on the small island is the one of a voice note.
    fn stops_voice(&self) -> bool {
        let main = self.main();
        matches!(self.view(), View::Call(..))
            && matches!(main, Some(Going::Task(id)) if id == VOICE)
    }

    /// Remembers it for when it goes.
    pub(super) fn see_call_face(&mut self, id: &str) -> bool {
        let (Some(joins), Some(t)) = (self.has_button(id), self.tasks.get(id)) else {
            return false;
        };
        let task = t.face(self.now());
        let by = self.emblem(task.logo.as_ref());
        let muted = (!joins).then(|| self.call_muted());
        self.more.face = Some(CallFace { task, by, muted, stops: id == VOICE, hears: None });
        true
    }

    pub(super) fn call_muted(&self) -> bool {
        self.more.calls.now.as_ref().is_some_and(|c| c.muted)
    }

    pub(super) fn mute_call(&mut self) {
        if let Some(c) = &mut self.more.calls.now {
            c.muted = !c.muted;
            self.more.listeners.mute(&c.user.app, c.muted);
        }
    }

    /// The call, for its place beside the island.
    pub(super) fn call_beside(
        &self,
        id: &str,
        task: &TaskFace,
        by: Option<Emblem>,
    ) -> Option<CallFace> {
        let muted = Some(self.call_muted());
        (id == CALL).then(|| CallFace { task: task.clone(), by, muted, stops: false, hears: None })
    }

    pub(super) fn is_call(a: &Going) -> bool {
        matches!(a, Going::Task(id) if id == CALL)
    }

    /// The window of whoever is called with.
    pub(super) fn go_to_call(&mut self) {
        self.go_to_own(CALL, true);
    }

    pub(super) fn call_face(&self) -> Option<CallFace> {
        let face = self.more.face.clone()?;
        Some(CallFace { hears: self.hears().filter(|_| face.stops), ..face })
    }

    /// For the overview: the next meeting, the notes, and what was listened to.
    pub(super) fn home_more(&self) -> [(String, String); 3] {
        let m = &self.more;
        let own = |words: &str| words.to_owned();
        let coming = || self.days.coming(LATE);
        let meeting = match coming().find(|m| !m.all_day).or_else(|| coming().next()) {
            Some(next) => {
                let when = match until(next.start - utc()) {
                    _ if next.all_day => day_of(next),
                    Some(w) => w,
                    None => {
                        let time = now::clock(&stamp(wall(next.start)));
                        format!("{}, {time}", day_of(next))
                    }
                };
                (next.title.clone(), when)
            }
            None => (own("No meetings"), "The next days are free".into()),
        };
        let mut open = m.notes.open();
        let title = |l: &Line| l.voice.map_or_else(|| l.text.clone(), spoken);
        let notes = match (open.next(), open.count()) {
            _ if let Some(l) = m.notes.next() => {
                (l.text.clone(), l.at.map(|at| when(at, l.every)).unwrap_or_default())
            }
            (Some(first), 0) => (title(first), "1 note".into()),
            (Some(first), n) => (title(first), format!("{} notes", n + 1)),
            (None, _) => (own("No notes"), "Write one".into()),
        };
        let week = match m.tops[1].first().or(m.tops[0].first()) {
            Some(t) => (t.name.clone(), format!("{} this week", week::lasted(m.total))),
            None => (own("Your week"), "Nothing counted yet".into()),
        };
        [meeting, notes, week].map(|(title, about)| (title, own(&about)))
    }
}
