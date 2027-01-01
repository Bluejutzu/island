//! A closer look at a file on the shelf, and what becomes of a zip.

use std::sync::mpsc::{Receiver, Sender, channel};

use super::*;
use crate::win::carry::{Seen, Shows};
use crate::win::ink::PeekFace;

/// The view with it.
const PEEK: usize = 31;
/// The big island shows it this much larger.
const LARGER: f32 = 1.3;

struct Look {
    file: PathBuf,
    about: String,
    shows: Shows,
}

pub(super) struct Peek {
    open: Option<Look>,
    /// The last one, while its page goes away.
    left: Option<PeekFace>,
    tell: Sender<Seen>,
    found: Receiver<Seen>,
}

impl Default for Peek {
    fn default() -> Self {
        let (tell, found) = channel();
        Self { open: None, left: None, tell, found }
    }
}

impl App {
    /// The file someone looks at, as long as it's on the shelf.
    pub(super) fn peeked(&self) -> Option<PathBuf> {
        let file = &self.peek.open.as_ref()?.file;
        let there = self.more.pane == places::Pane::Files && self.shelf.all().contains(file);
        there.then(|| file.clone())
    }

    /// Whether there are others to go on to, if someone looks at one.
    pub(super) fn peek_size(&self) -> Option<bool> {
        self.peeked().map(|_| self.shelf.len() > 1)
    }

    pub(super) fn peek_face(&self) -> Option<PeekFace> {
        let Some(l) = &self.peek.open else { return self.peek.left.clone() };
        Some(PeekFace {
            name: shelf::name(&l.file),
            about: l.about.clone(),
            others: self.shelf.len() > 1,
            shows: l.shows.clone(),
        })
    }

    pub(super) fn peek_at(&mut self, file: PathBuf) {
        let wide = places::PEEK.right - places::PEEK.left;
        let side = (wide * LARGER * self.screen.scale).ceil() as i32;
        carry::look(file.clone(), side, self.peek.tell.clone(), self.windows.island);
        self.peek.open = Some(Look { file, about: String::new(), shows: Shows::Waits });
        self.view_since = Instant::now();
        self.more.pane = places::Pane::Files;
        if self.brain.page_open() != Some(Tab::Shelf) {
            self.open(Tab::Shelf);
        }
    }

    pub(super) fn hear_peek(&mut self) {
        for seen in self.peek.found.try_iter() {
            if let Some(l) = self.peek.open.as_mut().filter(|l| l.file == seen.file) {
                (l.about, l.shows) = (seen.about, seen.shows);
                self.view_since = Instant::now();
            }
        }
    }

    pub(super) fn turn_peek(&mut self, on: bool) {
        if let Some(next) = self.peeked().and_then(|f| self.shelf.beside(&f, on).cloned()) {
            self.peek_at(next);
        }
    }

    /// Back to the shelf, where the arrows are at that file then.
    pub(super) fn leave_peek(&mut self) {
        self.peek.left = self.peek_face();
        let Some(l) = self.peek.open.take() else { return };
        let at = self.shelf.reveal(&l.file).map(|i| Hit::Button(Button::Tile(i)));
        if let Some(k) = &mut self.keys {
            k.at = at;
        }
    }

    /// It's gone with its page, or with the file.
    pub(super) fn see_peek(&mut self) {
        let gone = self.brain.page_open() != Some(Tab::Shelf) || self.peeked().is_none();
        if self.peek.open.is_some() && gone {
            self.peek.left = self.peek_face();
            self.peek.open = None;
        }
        if self.peek.open.is_none() && self.fades.views[PEEK].now() <= 0.0 {
            self.peek.left = None;
        }
    }

    pub(super) fn click_peek(&mut self, b: Button) -> bool {
        if !matches!(self.view(), View::Open(places::Page::Peek(_))) {
            return false;
        }
        match b {
            Button::Before | Button::Tab(Tab::Shelf) => self.leave_peek(),
            Button::Turn(on) => self.turn_peek(on),
            Button::Peeked => {
                if let Some(f) = self.peeked() {
                    others::open(&f.to_string_lossy());
                }
            }
            _ => return false,
        }
        true
    }

    pub(super) fn zip(&mut self, files: Vec<PathBuf>) {
        self.zipper.zip(files, island::lang::say("Files").into_owned(), self.windows.island);
        let words = "Zipping, that can take a moment".into();
        self.say(words, Icon::Shelf, Tap::Open(Tab::Shelf), None);
    }

    pub(super) fn hear_zips(&mut self) {
        for zip in self.zipper.done.try_iter().collect::<Vec<_>>() {
            let Some(zip) = zip else {
                let words = self.smile("That couldn’t be zipped", ":(");
                self.say(words, Icon::Shelf, Tap::Open(Tab::Shelf), None);
                continue;
            };
            let words = self.smiling(say_with("{} is ready", &shelf::name(&zip)), ":)");
            self.put_on_shelf(vec![zip.clone()]);
            self.say_own(words, Icon::Photo(None), Tap::Open(Tab::Shelf), Some(zip));
        }
    }
}
