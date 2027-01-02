//! Shows what other apps tell through Windows, one after the other, and lists what
//! someone missed.

use island::pc::inbox::{Inbox, Missed};
use island::pc::toasts::{Toast, Toasts};
use island::shape::places::{End, Pane};

use super::super::day::calendars::{stamp, wall};
use super::super::draw::ink::{RowFace, RowIcon, Source};
use super::super::pc::toasts::{News, Reader};
use super::more::{DAY, today, utc};
use super::*;

/// For how long one of them is put off, in seconds.
const LATER: i64 = 60 * 60;

#[derive(Default)]
pub(super) struct Told {
    /// Only while someone wants to see them.
    reader: Option<Reader>,
    all: Toasts,
    pub(super) refused: bool,
    inbox: Inbox,
    /// The list of those is open.
    pub(super) looks: bool,
    /// How many came while the island couldn't show any.
    meanwhile: usize,
}

impl App {
    /// What the settings want of it.
    pub(super) fn follow_toasts(&mut self) {
        let told = &mut self.more.told_by;
        if !self.settings.toasts {
            told.reader = None;
            told.refused = false;
            told.all.clear();
            told.inbox.clear();
            told.meanwhile = 0;
        } else if told.reader.is_none() {
            told.reader = Some(Reader::start());
        }
    }

    pub(super) fn tell_of_toasts(&mut self) {
        let told = &mut self.more.told_by;
        let Some(reader) = &told.reader else { return };
        let mut came = 0;
        for n in reader.news() {
            match n {
                News::Refused(no) => told.refused = no,
                News::From(name, app) => told.all.meet(&name, &app),
                News::New(toast) => {
                    came += !self.settings.toasts_without.contains(&toast.name) as usize;
                    told.all.hear(toast);
                }
                News::All(all) => told.inbox.hear(all),
            }
        }
        if !self.can_call() {
            // Windows keeps them for later
            self.more.told_by.meanwhile += came;
            return self.more.told_by.all.clear();
        }
        if self.notice.is_some_and(|(_, until)| self.now() < until) || self.shows_around() {
            return;
        }
        let meanwhile = std::mem::take(&mut self.more.told_by.meanwhile);
        if meanwhile > 0 && self.misses() {
            let words = match meanwhile {
                1 => "You missed a notification".to_string(),
                n => format!("You missed {n} notifications"),
            };
            return self.say(words, Icon::Words, Tap::Missed, None);
        }
        if let Some(t) = self.more.told_by.all.next(&self.settings.toasts_without) {
            self.show_toast(&t);
        }
    }

    fn show_toast(&mut self, t: &Toast) {
        let words = t.words().filter(|_| self.settings.toast_words);
        let words = words.unwrap_or_else(|| format!("Something new from {}", t.name));
        // its icon alone doesn't say much for an app nobody knows
        let named = words.contains(&t.name);
        let from = (!named).then(|| Source { name: t.name.clone(), mark: None });
        let note = Note { words, icon: Icon::Words, by: None, from };
        let (tap, logo) = (Tap::App(t.app.clone()), Some(Logo::App(t.app.clone())));
        self.say_note(Saying { note, tap, file: None, logo, needed: false });
    }

    /// There's something on the list with those.
    pub(super) fn misses(&self) -> bool {
        self.settings.missed && self.missed().next().is_some()
    }

    pub(super) fn missed(&self) -> impl Iterator<Item = &Missed> {
        self.more.told_by.inbox.list(&self.settings.toasts_without)
    }

    /// The list, if someone looks at it.
    pub(super) fn missed_board(&self) -> Option<places::Board> {
        let looks = self.more.told_by.looks && self.settings.missed && self.settings.toasts;
        looks.then(|| self.board_of(Pane::Missed))
    }

    /// A note is what says it again, so there have to be some.
    pub(super) fn missed_end(&self) -> End {
        if self.settings.notebook { End::Two } else { End::Sign }
    }

    pub(super) fn missed_face(&self, i: usize) -> Option<RowFace> {
        let m = self.missed().nth(i)?;
        let Toast { app, name, .. } = &m.toast;
        let (title, about) = match self.settings.toast_words {
            true => m.says(),
            false => (name.clone(), String::new()),
        };
        // one icon for all of them, and for the first in sight
        let leads = self.more.told_by.inbox.leads(&self.settings.toasts_without, i);
        let icon = match leads || i == self.first_line(Pane::Missed) {
            true => RowIcon::App(self.icon(app).map(Emblem::Picture), name.clone()),
            false => RowIcon::App(None, String::new()),
        };
        let here = wall(m.at);
        let time = stamp(here);
        let text = match here.div_euclid(DAY) == today() {
            true => now::clock(&time),
            false => now::day(&time),
        };
        Some(RowFace { icon, title, about, text, ..RowFace::default() })
    }

    /// A click on one of them goes to its app, as Windows' own does.
    pub(super) fn pick_missed(&mut self, i: usize) {
        let Some(m) = self.missed().nth(i).cloned() else { return };
        self.brain.close();
        others::open_app(&m.toast.app);
        self.take_off_missed(vec![m.id]);
    }

    pub(super) fn end_missed(&mut self, i: usize) {
        let id = self.missed().nth(i).map(|m| m.id);
        self.take_off_missed(id.into_iter().collect());
    }

    pub(super) fn clear_missed(&mut self) {
        let all = self.missed().map(|m| m.id).collect();
        self.take_off_missed(all);
    }

    /// It's a reminder from now on, so it's there after a restart as well.
    pub(super) fn snooze_missed(&mut self, i: usize) {
        let Some(m) = self.missed().nth(i).cloned() else { return };
        let text = m.toast.words().unwrap_or_else(|| m.toast.name.clone());
        if self.more.notes.remind(&text, wall(utc()) + LATER, None) {
            self.keep_notes();
            self.take_off_missed(vec![m.id]);
        } else {
            // it can't be read below an open page
            self.brain.close();
            self.say("There are too many notes".into(), Icon::Ended(false), Tap::Notes, None);
        }
    }

    fn take_off_missed(&mut self, ids: Vec<u32>) {
        let told = &mut self.more.told_by;
        ids.iter().for_each(|id| told.inbox.take(*id));
        if let Some(r) = &told.reader {
            r.take_off(ids);
        }
    }

    /// What one looks like, for whoever changes that.
    pub(super) fn show_sample_toast(&mut self) {
        let words = if self.settings.toast_words {
            "This is what a notification looks like"
        } else {
            "Something new from Island"
        };
        self.say(words.into(), Icon::Words, Tap::Nothing, None);
    }

    /// The apps to choose from: their names, Windows' names, and whether they may.
    pub(super) fn senders(&self) -> Vec<(String, String, bool)> {
        self.more.told_by.all.apps(&self.settings.toasts_without)
    }

    /// Lets one of them show, or not any more.
    pub(super) fn flip_sender(&mut self, i: usize) {
        let Some((name, app, _)) = self.senders().into_iter().nth(i) else { return };
        // it stays on the list
        self.more.told_by.all.meet(&name, &app);
        self.change(|s| match s.toasts_without.iter().position(|n| *n == name) {
            Some(at) => _ = s.toasts_without.remove(at),
            None => s.toasts_without.push(name),
        });
    }
}
