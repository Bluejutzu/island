//! A bar that some keys bring up from anywhere: what's typed is worked out right away,
//! runs something, or becomes a note.

use island::brain::View;
use island::clip::{self, Clip};
use island::keys::Deed;
use island::lang::say;
use island::places::Quick;
use island::remind::{self, Reminder};
use island::settings::Code;
use island::sums;
use island::timer::Timer;
use island::weather;
use island::zones;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};
use windows::core::Result;

use super::super::ink::{ItemFace, ItemIcon, QuickFace};
use super::super::{now, others};
use super::{App, Icon, Tap, Typing};

/// From here on it's a note, whatever's in it.
const LONG: usize = 60;
/// How many of the things keys can do are listed.
const DEEDS: usize = 3;

#[derive(Default)]
pub(super) struct Bar {
    found: Vec<Found>,
    picked: usize,
    pub size: Quick,
    /// The town that was looked up last, and its zone.
    asked: (String, Option<(String, String)>),
}

/// What typed words can become.
#[derive(Clone, Debug, PartialEq)]
enum Found {
    Sum(sums::Answer),
    /// Where that is, the time there, and whether the sun is up.
    Time(String, String, bool),
    Colour([u8; 3], String),
    Reminder(Reminder),
    Timer(Timer),
    Deed(Deed),
    Note,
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
            self.typing = Some(Typing { text: String::new(), wrong: false, before });
            self.bar = Some(Bar::default());
        }
        Ok(())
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
        let text = self.typing.as_ref().map_or("", |t| t.text.trim());
        let found = self.work_out(text, &mut bar);
        if found.len() != bar.found.len() {
            bar.picked = 0;
        }
        let large = !matches!(found.first(), None | Some(Found::Deed(_) | Found::Note));
        let lines = self.canvas.measure_typed(self.typing.as_ref().map_or("", |t| &t.text));
        bar.size = Quick { lines, large, items: found.len() };
        bar.found = found;
        self.bar = Some(bar);
    }

    /// The best of it first, and always the note last.
    fn work_out(&self, text: &str, bar: &mut Bar) -> Vec<Found> {
        if text.is_empty() {
            return Vec::new();
        }
        let short = text.chars().count() <= LONG;
        if let Some(sum) = sums::answer(text, self.more.comma) {
            return vec![Found::Sum(sum), Found::Note];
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
        let deeds = if short { Deed::find(text, |n| say(n).into_owned()) } else { Vec::new() };
        deeds.into_iter().take(DEEDS).map(Found::Deed).chain([Found::Note]).collect()
    }

    fn typed_timer(&self, text: &str) -> Option<Timer> {
        Timer::read(text, self.settings.focus, self.started.elapsed().as_secs_f64())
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
        if let Some(i) = self.bar.as_ref().and_then(|b| b.found.len().checked_sub(1)) {
            self.take_found(i);
        }
    }

    pub(super) fn take_found(&mut self, i: usize) {
        let found = self.bar.as_ref().and_then(|b| b.found.get(i).cloned());
        let text = self.typing.as_ref().map(|t| t.text.clone());
        let (Some(found), Some(text)) = (found, text) else { return };
        if let Found::Deed(d) = found {
            return self.run_found(d);
        }
        self.brain.close();
        self.end_bar();
        self.calls_until = self.now() + self.settings.notes as f64;
        match found {
            Found::Sum(s) => self.copy_found(&s.value, Icon::Ended(true)),
            Found::Time(_, time, _) => self.copy_found(&time, Icon::Ended(true)),
            Found::Colour(c, code) => self.copy_found(&code, Icon::Swatch(c)),
            Found::Timer(t) => self.start_timer(t),
            Found::Reminder(r) => {
                let words = format!("Reminder: {}", super::more::when(r.at, r.every));
                let kept = self.more.notes.remind(&r.what, r.at, r.every);
                self.kept(kept, words, Icon::Clock);
            }
            Found::Note => {
                let kept = self.more.notes.add(&text);
                self.kept(kept, "It’s on your notes".into(), Icon::Ended(true));
            }
            Found::Deed(_) => {}
        }
    }

    fn copy_found(&mut self, words: &str, icon: Icon) {
        others::copy_words(self.windows.island, words);
        self.more.own_copy = true;
        self.say(format!("{words} is copied"), icon, Tap::Nothing, None);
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
        let typed = self.typing.as_ref().map(|t| t.text.clone()).unwrap_or_default();
        let items = bar.found.iter().enumerate().map(|(i, f)| self.item_face(f, i, &typed));
        Some(QuickFace { size: bar.size, items: items.collect(), typed, picked: bar.picked })
    }

    fn item_face(&self, f: &Found, i: usize, typed: &str) -> ItemFace {
        let typed: String = typed.trim().into();
        let (icon, title, about, does) = match f {
            Found::Sum(s) => (ItemIcon::Sum, s.shown.clone(), typed, "Copy"),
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
                (ItemIcon::Clock, face.text, face.label, "Start it")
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
            Found::Note => {
                let keys = if i == 0 { "Enter" } else { "Ctrl + Enter" };
                (ItemIcon::Note, "Keep it as a note".into(), String::new(), keys)
            }
        };
        ItemFace { icon, title, about, does: does.into() }
    }
}
