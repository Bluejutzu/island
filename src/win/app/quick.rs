//! A bar that some keys bring up from anywhere: what's typed is worked out right away,
//! runs something, or becomes a note.

use island::day::calendar::short_date;
use island::day::dates;
use island::day::remind::{self, Reminder};
use island::day::timer::Timer;
use island::day::weather;
use island::day::zones;
use island::desk::clip::{self, Clip};
use island::desk::clips;
use island::desk::money;
use island::desk::quick::{self, Match, Yours};
use island::desk::snippets::{self, Asks, Snippet};
use island::desk::sums;
use island::music::next::{self, Playlist};
use island::setup::keys::Deed;
use island::setup::panel::{Part, Toggle};
use island::setup::settings::Code;
use island::shape::brain::View;
use island::shape::places::Quick;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};
use windows::core::Result;

use super::super::day::calendars::stamp;
use super::super::day::now;
use super::super::draw::ink::{ItemFace, ItemIcon, QuickFace, timer_name};
use super::super::draw::panel::Wish;
use super::super::music::next::NOT;
use super::super::pc::others;
use super::{App, Icon, Tap, Typing};

/// From here on it's a note, whatever's in it.
const LONG: usize = 60;
/// How many snippets are listed.
const SNIPPETS: usize = 5;
/// And how many playlists, until more of the name is typed.
const LISTS: usize = 7;
/// So much of a snippet is beside its name.
const BESIDE: usize = 34;

#[derive(Default)]
pub(super) struct Bar {
    /// What was typed when these were found.
    text: String,
    found: Vec<Found>,
    picked: usize,
    pub size: Quick,
    /// The town that was looked up last, and its zone.
    asked: (String, Option<(String, String)>),
    /// It's only there to choose one of these.
    lists: Option<Lists>,
}

/// The playlists a song can go to.
enum Lists {
    Asked,
    No(&'static str),
    /// What Spotify calls the song, and where it can go.
    Are(String, Vec<Playlist>),
}

/// What typed words can become.
#[derive(Clone, Debug, PartialEq)]
enum Found {
    Sum(sums::Answer),
    /// How many days, or which one, with what's said above it.
    Date(sums::Answer, String),
    Money(sums::Answer, String),
    /// There are no rates to turn money with, for this reason.
    NoRates(&'static str),
    /// Where that is, the time there, and whether the sun is up.
    Time(String, String, bool),
    Colour([u8; 3], String),
    Reminder(Reminder),
    Timer(Timer),
    Deed(Deed),
    /// A note, something that was copied, or a part of the settings.
    Match(Match),
    /// One to copy, and whether there are others.
    Snippet(Snippet, bool),
    Save(Snippet),
    /// Saves what was copied under this name.
    SaveCopied(String),
    /// Where this song goes.
    Into(String, Playlist),
    Note,
}

impl Found {
    /// Whether it's still the same row. A few go on with the clock, twice a second.
    fn is_same(&self, old: &Self) -> bool {
        let clock = |f: &Self| matches!(f, Self::Time(..) | Self::Timer(_) | Self::Reminder(_));
        let kind = std::mem::discriminant(self) == std::mem::discriminant(old);
        self == old || kind && clock(self)
    }
}

impl App {
    /// The keys for it, and again to close it.
    pub(super) fn ask_quickly(&mut self) -> Result<()> {
        if self.bar.is_some() {
            self.end_bar();
            return Ok(());
        }
        // someone is in the middle of something else there
        if matches!(self.view(), View::Guide(_) | View::Asks(_)) {
            return self.call_up(None);
        }
        self.stop_typing();
        if self.keys.is_none() {
            self.take_keys()?;
        }
        if self.keys.is_some() {
            let before = unsafe { GetForegroundWindow() };
            self.typing = Some(Typing { text: Default::default(), wrong: false, before });
            self.bar = Some(Bar::default());
        }
        Ok(())
    }

    /// The same bar, to add the song that plays to a playlist.
    pub(super) fn ask_playlist(&mut self) -> Result<()> {
        let Some(song) = self.listening.last().cloned() else { return Ok(()) };
        if !next::is_spotify(&song.app) {
            self.say(NOT.into(), Icon::Ended(false), Tap::Nothing, None);
            return Ok(());
        }
        let had = self.bar.as_ref().is_some_and(|b| b.lists.is_some());
        if self.bar.is_some() {
            self.end_bar();
        }
        if had {
            return Ok(());
        }
        self.ask_quickly()?;
        if let Some(bar) = &mut self.bar {
            bar.lists = Some(Lists::Asked);
            self.scout.lists(&song);
            self.see_bar();
        }
        Ok(())
    }

    pub(super) fn hear_lists(
        &mut self,
        said: std::result::Result<(String, Vec<Playlist>), &'static str>,
    ) {
        if let Some(lists) = self.bar.as_mut().and_then(|b| b.lists.as_mut()) {
            *lists = match said {
                Ok((uri, all)) => Lists::Are(uri, all),
                Err(why) => Lists::No(why),
            };
            self.see_bar();
        }
    }

    /// Whoever had the keyboard gets it back.
    fn end_bar(&mut self) {
        self.stop_typing();
        if !matches!(self.view(), View::Open(_)) {
            self.let_keys_go();
        }
    }

    /// Something else was typed, or time went by.
    pub(super) fn see_bar(&mut self) {
        let Some(mut bar) = self.bar.take() else { return };
        let text = self.typing.as_ref().map_or("", |t| t.text.trim()).to_owned();
        let found = self.work_out(&text, &mut bar);
        let same = found.len() == bar.found.len()
            && found.iter().zip(&bar.found).all(|(new, old)| new.is_same(old));
        if text != bar.text || !same {
            bar.picked = usual(&found);
        }
        bar.text = text;
        let large = !matches!(
            found.first(),
            None | Some(
                Found::Deed(_)
                    | Found::Match(_)
                    | Found::Note
                    | Found::Snippet(_, true)
                    | Found::Into(..)
            )
        );
        let lines = self.canvas.measure_typed(self.typing.as_ref().map_or("", |t| &t.text));
        bar.size = Quick { lines, large, items: found.len() };
        bar.found = found;
        self.bar = Some(bar);
    }

    /// The best of it first, and always the note last.
    fn work_out(&mut self, text: &str, bar: &mut Bar) -> Vec<Found> {
        match &bar.lists {
            Some(Lists::Are(uri, all)) => {
                let like = next::named(all, text).take(LISTS);
                return like.map(|p| Found::Into(uri.clone(), p.clone())).collect();
            }
            Some(_) => return Vec::new(),
            None => {}
        }
        if text.is_empty() {
            return Vec::new();
        }
        if let Some(asks) = snippets::asked(text) {
            return self.snippets_for(asks);
        }
        let short = text.chars().count() <= LONG;
        if let Some(sum) = sums::answer(text, self.more.comma) {
            return vec![Found::Sum(sum), Found::Note];
        }
        if let Some(date) = date(text) {
            return vec![date, Found::Note];
        }
        if let Some(money) = self.money(text) {
            return vec![money, Found::Note];
        }
        if let Some(there) = self.time_in(text, bar) {
            return vec![there, Found::Note];
        }
        if let Some(Clip::Colour(c)) = clip::read(text) {
            let code = if text.starts_with('#') { Code::Rgb } else { Code::Hex };
            return vec![Found::Colour(c, code.write(c)), Found::Note];
        }
        if short || remind::asked(text) {
            if let Some(r) = self.reminder(text) {
                return vec![Found::Reminder(r), Found::Note];
            }
            if let Some(t) = self.typed_timer(text).filter(|_| Timer::is_meant(text)) {
                return vec![Found::Timer(t), Found::Note];
            }
        }
        let found = if short { self.look_for(text) } else { Vec::new() };
        found.into_iter().chain([Found::Note]).collect()
    }

    fn look_for(&self, text: &str) -> Vec<Found> {
        let m = &self.more;
        let yours = Yours { snippets: &m.snippets, notes: &m.notes, clips: &m.copied.clips };
        let yours = self.settings.seeks.then_some(yours);
        let found = quick::find(text, yours).into_iter();
        let of = |m| match m {
            Match::Deed(d) => Found::Deed(d),
            Match::Snippet(s) => Found::Snippet(s, true),
            other => Found::Match(other),
        };
        found.map(of).collect()
    }

    fn snippets_for(&self, asks: Asks) -> Vec<Found> {
        let all = &self.more.snippets;
        let mut found = match asks {
            Asks::Save(s) => vec![Found::Save(s)],
            Asks::For(name) => {
                let like: Vec<_> = all.like(&name).take(SNIPPETS).cloned().collect();
                let several = like.len() > 1;
                if like.is_empty() && !name.is_empty() {
                    vec![Found::SaveCopied(name)]
                } else {
                    like.into_iter().map(|s| Found::Snippet(s, several)).collect()
                }
            }
        };
        found.push(Found::Note);
        found
    }

    fn typed_timer(&self, text: &str) -> Option<Timer> {
        Timer::read(text, self.settings.focus, self.started.elapsed().as_secs_f64())
    }

    /// `20 usd in eur`
    fn money(&mut self, text: &str) -> Option<Found> {
        let comma = self.more.comma;
        let asks = money::asks(text, comma).filter(|_| self.settings.rates)?;
        let rates = match self.more.teller.rates() {
            Ok(rates) => rates,
            Err(why) => return Some(Found::NoRates(why)),
        };
        let (_, month, day) = rates.day;
        let day = short_date(day, month.wrapping_sub(1));
        let about = format!("Rate of {day}, European Central Bank");
        Some(Found::Money(rates.turn(asks, comma)?, about))
    }

    /// `time in tokyo`
    fn time_in(&self, text: &str, bar: &mut Bar) -> Option<Found> {
        let town = zones::asks(text)?;
        if bar.asked.0 != town {
            let found = weather::search(town, 1).pop();
            bar.asked = (town.into(), found.map(|t| (t.name.into(), t.zone.into())));
        }
        let (name, zone) = bar.asked.1.as_ref()?;
        let there = now::there(zone)?;
        let light = (6..20).contains(&there.wHour);
        Some(Found::Time(name.clone(), now::clock_there(zone)?, light))
    }

    /// While it's open, the arrows choose. The rest is typed.
    pub(super) fn press_bar(&mut self, key: VIRTUAL_KEY) {
        let Some(bar) = &mut self.bar else { return };
        let many = bar.found.len().max(1);
        match key {
            VK_DOWN | VK_TAB => bar.picked = (bar.picked + 1) % many,
            VK_UP => bar.picked = (bar.picked + many - 1) % many,
            _ => {}
        }
    }

    pub(super) fn pick_found(&mut self) {
        if let Some(i) = self.bar.as_ref().map(|b| b.picked) {
            self.take_found(i);
        }
    }

    /// Ctrl and Enter: a note, whatever it is.
    pub(super) fn keep_typed(&mut self) {
        if self.bar.as_ref().is_some_and(|b| b.lists.is_some()) {
            return self.pick_found();
        }
        if let Some(i) = self.bar.as_ref().and_then(|b| b.found.len().checked_sub(1)) {
            self.take_found(i);
        }
    }

    pub(super) fn take_found(&mut self, i: usize) {
        let found = self.bar.as_ref().and_then(|b| b.found.get(i).cloned());
        let text = self.typing.as_ref().map(|t| t.text.clone());
        let (Some(found), Some(text)) = (found, text) else { return };
        if matches!(found, Found::NoRates(_)) {
            return;
        }
        match found {
            Found::Deed(d) => return self.run_found(d),
            Found::Match(Match::Note(_)) => return self.run_found(Deed::Notes),
            _ => {}
        }
        self.brain.close();
        self.end_bar();
        self.calls_until = self.now() + self.settings.notes as f64;
        match found {
            Found::Sum(s) => self.copy_found(&s.value, Icon::Ended(true)),
            Found::Date(a, _) | Found::Money(a, _) => {
                self.copy_found(&a.value, Icon::Ended(true));
            }
            Found::Time(_, time, _) => self.copy_found(&time, Icon::Ended(true)),
            Found::Colour(c, code) => self.copy_found(&code, Icon::Swatch(c)),
            Found::Timer(t) => _ = self.start_timer(t),
            Found::Snippet(s, _) => {
                if self.copy(&s.text) {
                    let words = format!(";{} is copied", s.name);
                    self.say(words, Icon::Ended(true), Tap::Nothing, None);
                }
            }
            Found::Save(s) => self.save_snippet(s),
            Found::Into(uri, list) => self.scout.add(uri, list),
            Found::SaveCopied(name) => match others::held(self.windows.island, snippets::LONGEST) {
                Some(text) if !text.trim().is_empty() => {
                    self.save_snippet(Snippet { name, text });
                }
                _ => {
                    let words = "Copy some text first".into();
                    self.say(words, Icon::Ended(false), Tap::Nothing, None);
                }
            },
            Found::Reminder(r) => {
                let words = format!("Reminder: {}", super::more::when(r.at, r.every));
                let kept = self.more.notes.remind(&r.what, r.at, r.every);
                self.kept(kept, words, Icon::Clock);
            }
            Found::Note => {
                let kept = self.more.notes.add(&text);
                self.kept(kept, "It’s on your notes".into(), Icon::Ended(true));
            }
            Found::Match(Match::Switch(t, name)) => self.flip_found(t, name),
            Found::Match(Match::Setting(s, _)) => {
                let _ = self.show_settings(s);
            }
            Found::Match(Match::App(feed)) => {
                let _ = self.show_app(feed.name());
            }
            Found::Match(Match::Copied(text)) => {
                let done = self.copy(&text);
                if self.settings.clipboard {
                    self.more.copied.clips.add(clips::What::Text(text));
                }
                if done {
                    self.say("Copied again".into(), Icon::Ended(true), Tap::Nothing, None);
                }
            }
            Found::Deed(_) | Found::Match(_) | Found::NoRates(_) => {}
        }
    }

    fn flip_found(&mut self, t: Toggle, name: &str) {
        let _ = self.fulfil(Wish::Click(Part::Toggle(t)));
        let is = if t.of(&self.settings) { "on" } else { "off" };
        self.say(format!("{name} is {is}"), Icon::Look, Tap::Nothing, None);
    }

    fn save_snippet(&mut self, s: Snippet) {
        let name = s.name.clone();
        let (words, saved) = if self.more.snippets.save(s) {
            self.keep_snippets();
            (format!("Saved as ;{name}"), true)
        } else {
            ("There are too many snippets".into(), false)
        };
        self.say(words, Icon::Ended(saved), Tap::Nothing, None);
    }

    fn copy_found(&mut self, words: &str, icon: Icon) {
        if self.copy(words) {
            self.say(format!("{words} is copied"), icon, Tap::Nothing, None);
        }
    }

    fn kept(&mut self, kept: bool, words: String, icon: Icon) {
        if !kept {
            return self.say(
                "There are too many notes".into(),
                Icon::Ended(false),
                Tap::Notes,
                None,
            );
        }
        self.more.first_note();
        self.keep_notes();
        if !self.settings.notebook {
            // someone who writes one wants to see it again
            self.change(|s| s.notebook = true);
        }
        self.say(words, icon, Tap::Notes, None);
    }

    fn run_found(&mut self, d: Deed) {
        // a page that opens keeps the keyboard, and whoever had it gets it back later
        let before = self.keys.take().map(|k| k.before);
        (self.typing, self.bar) = (None, None);
        if d.tab().is_none() {
            self.brain.close();
        }
        let _ = self.deed(d);
        match (&mut self.keys, before) {
            (Some(k), Some(b)) => k.before = b,
            (None, Some(b)) if self.windows.owns(unsafe { GetForegroundWindow() }) => {
                let _ = unsafe { SetForegroundWindow(b) };
            }
            _ => {}
        }
    }

    pub(super) fn quick_face(&self) -> Option<QuickFace> {
        let bar = self.bar.as_ref()?;
        let typed = self.typing.as_ref().map(|t| t.text.face()).unwrap_or_default();
        let items = bar.found.iter().enumerate().map(|(i, f)| self.item_face(f, i, &typed));
        let hints = match &bar.lists {
            None => QuickFace::HINTS,
            Some(l) => [
                "Which playlist?",
                match l {
                    Lists::Asked => "Looking for your playlists",
                    Lists::No(why) => why,
                    Lists::Are(_, all) if all.is_empty() => "There’s no playlist of yours yet",
                    Lists::Are(..) => "No playlist with that name",
                },
            ],
        };
        let items = items.collect();
        Some(QuickFace { size: bar.size, items, typed: typed.clone(), picked: bar.picked, hints })
    }

    fn item_face(&self, f: &Found, i: usize, typed: &str) -> ItemFace {
        let typed: String = typed.trim().into();
        let (icon, title, about, does) = match f {
            Found::Sum(s) => (ItemIcon::Sum, s.shown.clone(), typed, "Copy"),
            Found::Date(a, about) => (ItemIcon::Day, a.shown.clone(), about.clone(), "Copy"),
            Found::Money(a, about) => (ItemIcon::Sum, a.shown.clone(), about.clone(), "Copy"),
            Found::NoRates(why) => (ItemIcon::Sum, (*why).into(), typed, ""),
            Found::Time(town, time, light) => {
                (ItemIcon::Sky(*light), time.clone(), town.clone(), "Copy")
            }
            Found::Colour(c, code) => (ItemIcon::Swatch(*c), code.clone(), typed, "Copy"),
            Found::Reminder(r) => {
                let when = super::more::when(r.at, r.every);
                (ItemIcon::Clock, when, r.what.clone(), "Remind me")
            }
            Found::Timer(t) => {
                let face = t.face(self.started.elapsed().as_secs_f64());
                let about = timer_name(&face).to_owned();
                (ItemIcon::Clock, face.text, about, "Start it")
            }
            Found::Deed(d) => {
                let keys = self.settings.keys.of(*d).map(|k| k.write()).unwrap_or_default();
                return ItemFace {
                    icon: ItemIcon::Deed,
                    title: d.name().into(),
                    about: String::new(),
                    does: keys,
                };
            }
            Found::Match(m) => {
                let (icon, title, does) = match m {
                    Match::Switch(t, name) => {
                        let on = t.of(&self.settings);
                        (ItemIcon::Setting, (*name).into(), if on { "On" } else { "Off" })
                    }
                    Match::Setting(_, name) => (ItemIcon::Setting, (*name).into(), "Settings"),
                    Match::App(feed) => (ItemIcon::Setting, feed.name().into(), "Settings"),
                    Match::Note(text) => (ItemIcon::Kept, clips::says(text).0, "Notes"),
                    Match::Copied(text) => (ItemIcon::Copied, clips::says(text).0, "Copied"),
                    Match::Deed(_) | Match::Snippet(_) => return ItemFace::default(),
                };
                let does = does.to_owned();
                return ItemFace { icon, title, about: String::new(), does };
            }
            Found::Snippet(s, true) => {
                let (short, _) = clips::says(&s.text);
                let mut about: String = short.chars().take(BESIDE).collect();
                if about.len() < short.len() {
                    about.push('…');
                }
                return ItemFace {
                    icon: ItemIcon::Snippet,
                    title: format!(";{}", s.name),
                    about: String::new(),
                    does: about,
                };
            }
            Found::Snippet(s, false) => {
                (ItemIcon::Snippet, clips::says(&s.text).0, format!(";{}", s.name), "Copy")
            }
            Found::Save(s) => {
                let new = !self.more.snippets.has(&s.name);
                let words = if new { "Save it as" } else { "Change" };
                (ItemIcon::Save, format!("{words} ;{}", s.name), s.text.clone(), "Save")
            }
            Found::SaveCopied(name) => (
                ItemIcon::Save,
                format!("Save it as ;{name}"),
                "What you copied last".to_owned(),
                "Save",
            ),
            Found::Into(_, p) => (ItemIcon::List, p.name.clone(), String::new(), "Add"),
            Found::Note => {
                let picked = self.bar.as_ref().is_some_and(|b| b.picked == i);
                let keys = if picked { "Enter" } else { "Ctrl + Enter" };
                (ItemIcon::Note, "Keep it as a note".into(), String::new(), keys)
            }
        };
        ItemFace { icon, title, about, does: does.to_owned() }
    }
}

/// The one Enter takes at first. What only has the same words as a new note comes after that.
fn usual(found: &[Found]) -> usize {
    let own = |f: &Found| matches!(f, Found::Match(m) if !m.is_named());
    if found.first().is_some_and(own) { found.len() - 1 } else { 0 }
}

/// `days until 1 march`, or the day in six weeks.
fn date(text: &str) -> Option<Found> {
    let day = |d: i64| now::full_day(&stamp(d * super::more::DAY));
    let answer = |shown: String, value| sums::Answer { shown, value };
    Some(match dates::answer(text, super::more::today(), now::writes_month_first())? {
        dates::Answer::Count(many, d) => {
            let shown = match many {
                0 => "Today".into(),
                1 => "1 day".into(),
                _ => format!("{many} days"),
            };
            Found::Date(answer(shown, many.to_string()), day(d))
        }
        dates::Answer::Day(d) => Found::Date(answer(day(d), day(d)), text.into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_another_row_is_another() {
        let sum = |s: &str| Found::Sum(sums::Answer { shown: s.into(), value: s.into() });
        assert!(sum("4").is_same(&sum("4")) && !sum("4").is_same(&sum("5")));
        assert!(Found::Note.is_same(&Found::Note) && !Found::Note.is_same(&sum("4")));
        let copied = |s: &str| Found::Match(Match::Copied(s.into()));
        assert!(!copied("milk").is_same(&copied("bread")));
        // half a second later
        let timer = |now| Found::Timer(Timer::read("tea 5", [25, 5], now).unwrap());
        assert!(timer(1.0) != timer(1.5) && timer(1.0).is_same(&timer(1.5)));
        let time = |t: &str| Found::Time("Tokyo".into(), t.into(), true);
        assert!(time("14:59").is_same(&time("15:00")) && !time("14:59").is_same(&timer(1.0)));
    }

    #[test]
    fn words_that_are_only_alike_leave_enter_to_the_note() {
        let note = Found::Match(Match::Note("buy milk".into()));
        assert_eq!(usual(&[note, Found::Note]), 1);
        assert_eq!(usual(&[Found::Deed(Deed::Notes), Found::Note]), 0);
    }
}
