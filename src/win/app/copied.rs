//! What was copied: the list of it, its pins, and what's looked for there.

use std::collections::HashMap;

use island::desk::clip::Clip as Read;
use island::desk::clips::{self, Clips, What};
use island::shape::places::{Pane, Tab};
use windows::Win32::Foundation::HWND;

use super::super::desk::shots::{Done, Shot, Shots};
use super::super::draw::ink::{RowFace, RowIcon};
use super::super::pc::others;
use super::super::program::store::{self, Store};
use super::{App, Icon, Tap};

const KEPT: &str = "clips.locked";

pub(super) struct Copied {
    pub clips: Clips,
    shots: Shots,
    /// The pictures of the list.
    seen: HashMap<u64, Shot>,
}

/// One on the list: a colour from the screen, or anything else.
#[derive(Clone, Copy)]
enum Line<'a> {
    Clip(usize, &'a clips::Clip),
    Pick(&'a String),
}

impl Copied {
    pub fn new(window: HWND, store: &Store) -> Self {
        let clips = Clips::parse(&store.read(KEPT));
        let shots = Shots::start(window);
        for c in clips.all() {
            if let What::Picture(id, ..) = c.what {
                shots.load(id, store.pinned(id));
            }
        }
        Self { clips, shots, seen: HashMap::new() }
    }
}

impl App {
    /// Someone types what to look for in there.
    pub(super) fn is_searching(&self) -> bool {
        self.bar.is_none()
            && self.more.pane == Pane::Copied
            && self.brain.page_open() == Some(Tab::Shelf)
            && self.panes().has(Pane::Copied)
    }

    fn lines(&self) -> Vec<Line<'_>> {
        let typed = self.typing.as_ref().filter(|_| self.is_searching());
        let sought = typed.map(|t| t.text.trim().to_lowercase()).unwrap_or_default();
        let picture = "Picture";
        let all = self.more.copied.clips.all();
        let known = |p: &&String| !all.iter().any(|c| matches!(&c.what, What::Text(t) if t == *p));
        let clips = all.iter().enumerate();
        let clips = clips.filter(|(_, c)| sought.is_empty() || c.fits(&sought, picture));
        let picks = self.more.picks.iter().filter(known);
        let picks = picks.filter(|p| p.to_lowercase().contains(&sought));
        clips.map(|(i, c)| Line::Clip(i, c)).chain(picks.map(Line::Pick)).collect()
    }

    pub(super) fn has_copies(&self) -> bool {
        !self.more.picks.is_empty() || !self.more.copied.clips.all().is_empty()
    }

    pub(super) fn many_copied(&self) -> usize {
        self.lines().len()
    }

    /// What it says while there's nothing to see.
    pub(super) fn no_copies(&self) -> [&'static str; 2] {
        let typed = self.typing.as_ref().is_some_and(|t| !t.text.trim().is_empty());
        if typed && self.is_searching() {
            ["Nothing like that", "Try another word, or press Escape to see all of it"]
        } else {
            ["Nothing copied yet", "What you copy shows up here until the island quits"]
        }
    }

    pub(super) fn copied_face(&self, i: usize) -> Option<RowFace> {
        let line = self.lines().get(i).copied()?;
        let (text, pinned) = match line {
            Line::Pick(p) => (p, false),
            Line::Clip(_, c) => match &c.what {
                What::Text(t) => (t, c.pinned),
                What::Picture(id, wide, high) => {
                    let small = self.more.copied.seen.get(id).map(|s| s.small.clone());
                    return Some(RowFace {
                        icon: RowIcon::Photo(small),
                        title: "Picture".to_owned(),
                        about: format!("{wide} × {high}"),
                        pinned: c.pinned,
                        ..RowFace::default()
                    });
                }
            },
        };
        let (title, mut about) = clips::says(text);
        if self.more.picks.contains(text) {
            about = "From the screen".into();
        }
        let icon = match island::desk::clip::read(text) {
            Some(Read::Colour(c)) => RowIcon::Swatch(c),
            Some(Read::Link(..)) => RowIcon::Link,
            None => RowIcon::Words,
        };
        let about = about.to_owned();
        Some(RowFace { icon, title, about, pinned, ..RowFace::default() })
    }

    /// Puts words where pasting finds them, or says that it couldn't.
    pub(super) fn copy(&mut self, words: &str) -> bool {
        let done = others::copy_words(self.windows.island, words);
        self.did_copy(done)
    }

    fn did_copy(&mut self, done: bool) -> bool {
        if done {
            self.more.own_copy = true;
        } else {
            let words = "That couldn’t be copied".into();
            self.say(words, Icon::Ended(false), Tap::Nothing, None);
        }
        done
    }

    /// Something was copied somewhere. False if that was the island itself.
    pub(super) fn remember_copied(&mut self) -> bool {
        if std::mem::take(&mut self.more.own_copy) {
            return false;
        }
        if self.settings.clipboard {
            let window = self.windows.island;
            if let Some(text) = others::held(window, clips::LONGEST) {
                self.more.copied.clips.add(What::Text(text));
                self.tidy_copied();
            } else if let Some(p) = others::held_picture(window) {
                self.more.copied.shots.keep(p);
            }
        }
        true
    }

    pub(super) fn hear_shots(&mut self) {
        for done in self.more.copied.shots.ready().collect::<Vec<_>>() {
            let copied = &mut self.more.copied;
            match done {
                Done::Kept(s) if self.settings.clipboard => {
                    copied.clips.add(What::Picture(s.id, s.wide, s.high));
                    copied.seen.insert(s.id, s);
                }
                Done::Kept(_) => {}
                Done::Loaded(s) => _ = copied.seen.insert(s.id, s),
                Done::Lost(id) => {
                    copied.clips.lose(id);
                    self.keep_pins();
                }
                Done::Given(png, dib) => {
                    let done = others::copy_picture(self.windows.island, &png, &dib);
                    if self.did_copy(done) {
                        self.say("Copied again".into(), Icon::Ended(true), Tap::Nothing, None);
                    }
                }
            }
        }
        self.tidy_copied();
    }

    /// Pictures that aren't on the list any more go.
    fn tidy_copied(&mut self) {
        let copied = &mut self.more.copied;
        copied.seen.retain(|id, _| copied.clips.has(*id));
    }

    fn keep_pins(&self) {
        self.store.keep(KEPT, &self.more.copied.clips.write());
    }

    pub(super) fn copy_again(&mut self, i: usize) {
        let what = match self.lines().get(i) {
            Some(Line::Clip(_, c)) => c.what.clone(),
            Some(Line::Pick(p)) => What::Text((*p).clone()),
            None => return,
        };
        // a picture takes a moment, and it's said once it's there
        let done = match &what {
            What::Text(t) => self.copy(t),
            What::Picture(id, ..) => {
                let Some(s) = self.more.copied.seen.get(id) else { return };
                self.more.copied.shots.give(s.png.clone());
                false
            }
        };
        if self.settings.clipboard {
            self.more.copied.clips.add(what);
        }
        self.brain.close();
        if done {
            self.say("Copied again".into(), Icon::Ended(true), Tap::Nothing, None);
        }
    }

    pub(super) fn forget_copy(&mut self, i: usize) {
        match self.lines().get(i) {
            Some(&Line::Clip(at, c)) => {
                let what = c.what.clone();
                self.unkeep(&what);
                self.more.copied.clips.remove(at);
                if let What::Text(t) = &what {
                    self.more.picks.retain(|p| p != t);
                }
            }
            Some(&Line::Pick(p)) => {
                let gone = p.clone();
                self.more.picks.retain(|p| *p != gone);
            }
            None => return,
        }
        self.keep_picks();
        self.keep_pins();
        self.tidy_copied();
    }

    /// The file of a pinned picture.
    fn unkeep(&self, what: &What) {
        if let What::Picture(id, ..) = what {
            let _ = std::fs::remove_file(self.store.pinned(*id));
        }
    }

    pub(super) fn pin_copy(&mut self, i: usize) {
        let at = match self.lines().get(i) {
            Some(&Line::Clip(at, _)) => at,
            Some(&Line::Pick(p)) => {
                let what = What::Text(p.clone());
                let clips = &mut self.more.copied.clips;
                clips.add(what.clone());
                clips.all().iter().position(|c| c.what == what).unwrap_or(usize::MAX)
            }
            None => return,
        };
        let Some(c) = self.more.copied.clips.all().get(at).cloned() else { return };
        if !self.more.copied.clips.pin(at) {
            return self.say(
                "There are too many pins".into(),
                Icon::Ended(false),
                Tap::Nothing,
                None,
            );
        }
        if c.pinned {
            self.unkeep(&c.what);
        } else if let What::Picture(id, ..) = c.what
            && let Some(s) = self.more.copied.seen.get(&id)
        {
            store::keep_bytes(&self.store.pinned(id), &s.png);
        }
        self.keep_pins();
    }

    /// All but the pinned ones.
    pub(super) fn clear_copied(&mut self) {
        self.more.copied.clips.clear();
        self.tidy_copied();
    }

    pub(super) fn forget_copied(&mut self) {
        for c in self.more.copied.clips.all() {
            self.unkeep(&c.what);
        }
        self.more.copied.clips = Clips::default();
        self.keep_pins();
        self.tidy_copied();
    }
}
