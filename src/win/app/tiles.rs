//! Moving the cards of the overview about on the island itself.

use island::setup::settings::Card;
use island::shape::brain::View;
use island::shape::ease::Glide;
use island::shape::places::{Area, Button, Cards, Hit, Page, carried};

use super::App;

/// Where the cards are on their way to where they belong.
#[derive(Default)]
pub struct Tiles {
    /// The left, the top and the width of each.
    at: Vec<(Card, [Glide; 3])>,
    /// The one that's held, and which point of it the pointer has, with how far that is
    /// from its left as a part of its width.
    held: Option<(Card, (f32, f32))>,
    /// It has been somewhere else since.
    moved: bool,
}

impl Tiles {
    pub fn step(&mut self, dt: f32) {
        self.at.iter_mut().flat_map(|(_, all)| all).for_each(|g| g.step(dt));
    }

    pub fn moving(&self) -> bool {
        self.at.iter().flat_map(|(_, all)| all).any(Glide::moving)
    }

    pub fn places(&self, cards: Cards) -> Vec<Area> {
        let now = |(i, card)| match self.at.iter().find(|(c, _)| *c == card) {
            Some((_, all)) => {
                let (to, [left, top, wide]) = (cards.place(i), all.map(|g| g.now()));
                Area::new(left, top, left + wide, top + to.bottom - to.top)
            }
            None => cards.place(i),
        };
        cards.all().map(now).collect()
    }

    pub fn lifted(&self, cards: Cards) -> Option<usize> {
        self.held.and_then(|(card, _)| cards.find(card))
    }
}

impl App {
    /// The card that's held comes along, and the others make room for it.
    pub(super) fn carry_tile(&mut self, i: usize, far: bool) {
        let (view, cards) = (self.view(), self.cards());
        if !matches!(view, View::Open(Page::Home(_))) {
            return;
        }
        let (x, y) = self.spot;
        let (x, y) = self.fit(view).map_or((x, y), |f| f.back(x, y));
        if self.tiles.held.is_none() {
            let Some(card) = cards.get(i).filter(|c| far && self.settings.has_card(*c)) else {
                return;
            };
            let a = cards.place(i);
            let by = ((x - a.left) / (a.right - a.left), y - a.top);
            self.tiles.held = Some((card, by));
        }
        let Some((card, by)) = self.tiles.held else { return };
        let shown = |all: &[_]| self.cards_of(all);
        if let Some(all) = carried(&self.settings.cards, card, (x, y), shown) {
            self.settings.cards = all;
            self.tiles.moved = true;
        }
        let cards = self.cards();
        let Some(i) = cards.find(card) else { return };
        // what's pressed is told by its number
        self.held = Some(Hit::Button(Button::Card(i)));
        let (to, page) = (cards.place(i), Page::Home(cards));
        let Some((_, all)) = self.tiles.at.iter_mut().find(|(c, _)| *c == card) else { return };
        all[2].aim(to.right - to.left);
        let wide = all[2].now();
        let left = (x - by.0 * wide).clamp(6.0, (434.0 - wide).max(6.0));
        let top = (y - by.1).clamp(6.0, page.height() - (to.bottom - to.top) - 6.0);
        [all[0], all[1]] = [left, top].map(Glide::resting);
    }

    /// True if one was carried, so this was no click.
    pub(super) fn put_tile_down(&mut self) -> bool {
        let held = self.tiles.held.take().is_some();
        if std::mem::take(&mut self.tiles.moved) {
            self.save();
            self.follow_settings();
        }
        held
    }

    /// Sends the cards to where they belong.
    pub(super) fn see_tiles(&mut self) {
        if self.held.is_none() {
            self.put_tile_down();
        }
        let View::Open(Page::Home(cards)) = self.view else {
            self.put_tile_down();
            self.tiles.at.clear();
            return;
        };
        let motion = self.motion;
        self.tiles.at.retain(|(c, _)| cards.find(*c).is_some());
        for (i, card) in cards.all() {
            let a = cards.place(i);
            let to = [a.left, a.top, a.right - a.left];
            match self.tiles.at.iter_mut().find(|(c, _)| *c == card) {
                Some(_) if self.tiles.held.is_some_and(|(c, _)| c == card) => {}
                Some((_, all)) => all.iter_mut().zip(to).for_each(|(g, to)| {
                    g.aim(to);
                    if !motion {
                        g.jump();
                    }
                }),
                None => self.tiles.at.push((card, to.map(Glide::resting))),
            }
        }
    }
}
