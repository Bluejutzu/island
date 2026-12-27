//! Shows what other apps tell through Windows, one after the other.

use island::toasts::{Toast, Toasts};

use super::super::toasts::{News, Reader};
use super::*;

#[derive(Default)]
pub(super) struct Told {
    /// Only while someone wants to see them.
    reader: Option<Reader>,
    all: Toasts,
    pub(super) refused: bool,
}

impl App {
    /// What the settings want of it.
    pub(super) fn follow_toasts(&mut self) {
        let told = &mut self.more.told_by;
        if !self.settings.toasts {
            told.reader = None;
            told.refused = false;
            told.all.clear();
        } else if told.reader.is_none() {
            told.reader = Some(Reader::start());
        }
    }

    pub(super) fn tell_of_toasts(&mut self) {
        let told = &mut self.more.told_by;
        let Some(reader) = &told.reader else { return };
        for n in reader.news() {
            match n {
                News::Refused(no) => told.refused = no,
                News::From(name, app) => told.all.meet(&name, &app),
                News::New(toast) => told.all.hear(toast),
            }
        }
        if !self.can_call() {
            // Windows keeps them for later
            return self.more.told_by.all.clear();
        }
        if self.notice.is_some_and(|(_, until)| self.now() < until) || self.shows_around() {
            return;
        }
        if let Some(t) = self.more.told_by.all.next(&self.settings.toasts_without) {
            self.show_toast(&t);
        }
    }

    fn show_toast(&mut self, t: &Toast) {
        let words = t.words().filter(|_| self.settings.toast_words);
        let ours = words.is_none();
        let words = words.unwrap_or_else(|| format!("Something new from {}", t.name));
        let note = Note { words, icon: Icon::Words, by: None, ours };
        self.say_note(note, Tap::App(t.app.clone()), None);
        if let Some(s) = &mut self.saying {
            s.logo = Some(Logo::App(t.app.clone()));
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
