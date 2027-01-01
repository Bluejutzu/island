//! The tour on the real island: where its cursor goes, and what's open for it.

use island::motion::Spring;
use island::tour::{Did, Press, Stop, Tour, hit, spots};

use super::super::ink::TourFace;
use super::*;

/// How its cursor moves: a little past where it's going, and back.
const FEEL: (f32, f32) = (0.18, 0.62);

pub(super) struct Touring {
    tour: Tour,
    /// The cursor, what it says, and the four sides of the ring.
    springs: [Spring; 8],
    seen: Fade,
    since: Instant,
    over: Option<Press>,
    /// It's on its way out.
    ends: bool,
}

impl App {
    /// Someone is being shown around, so everything else waits.
    pub(super) fn shows_around(&self) -> bool {
        self.guide.is_some() || self.tours()
    }

    pub(super) fn tours(&self) -> bool {
        self.touring.as_ref().is_some_and(|t| !t.ends)
    }

    fn stop(&self) -> Option<Stop> {
        self.touring.as_ref().filter(|t| !t.ends).map(|t| t.tour.stop())
    }

    /// What it's about stays open, wherever the pointer is.
    pub(super) fn tour_holds(&self) -> bool {
        self.stop().is_some_and(Stop::on_page)
    }

    pub(super) fn tour_tabs(&self) -> bool {
        self.stop() == Some(Stop::Tabs)
    }

    pub(super) fn start_tour(&mut self) {
        let s = &self.settings;
        let there = [
            (Stop::Volume, s.wheel == Wheel::Volume),
            (Stop::Keys, s.keys.of(Deed::Open).is_some()),
            (Stop::Quick, s.keys.of(Deed::Quick).is_some()),
        ];
        let without: Vec<_> = there.iter().filter(|(_, on)| !on).map(|(s, _)| *s).collect();
        // it comes from below, like someone who joins in
        let from = [330.0, 420.0, 342.0, 430.0, -40.0, 0.0, 40.0, 30.0];
        self.touring = Some(Touring {
            tour: Tour::new(&without),
            springs: from.map(Spring::resting),
            seen: Fade::default(),
            since: Instant::now(),
            over: None,
            ends: false,
        });
        self.set_the_scene();
    }

    fn end_tour(&mut self) {
        if let Some(t) = &mut self.touring {
            t.ends = true;
        }
        self.brain.close();
        self.let_keys_go();
    }

    /// Opens or closes what the next stop is about.
    fn set_the_scene(&mut self) {
        match self.stop() {
            Some(Stop::Tabs) if self.brain.is_open() => {}
            Some(Stop::Tabs) => self.open(self.signals().first()),
            Some(Stop::Shelf) => self.open_pane(places::Pane::Files),
            _ => {
                self.brain.close();
                self.let_keys_go();
            }
        }
    }

    fn go_on(&mut self) {
        let Some(t) = &mut self.touring else { return };
        t.since = Instant::now();
        if t.tour.go_on() { self.set_the_scene() } else { self.end_tour() }
    }

    pub(super) fn tour_did(&mut self, what: Did) {
        let now = self.now();
        if let Some(t) = &mut self.touring {
            t.tour.did(what, now);
        }
    }

    /// Goes on once something was tried.
    pub(super) fn see_tour(&mut self) {
        let (page, now) = (self.brain.page_open(), self.now());
        let (asks, menu) = (matches!(self.view(), View::Quick(_)), self.menu.is_some());
        let Some(t) = &mut self.touring else { return };
        if t.ends {
            if t.seen.now() <= 0.0 {
                self.touring = None;
            }
            return;
        }
        let tried = t.tour.tried();
        let goes = t.tour.look(page, asks, menu, now);
        if t.tour.tried() && !tried {
            t.since = Instant::now();
        }
        if goes {
            self.go_on();
        }
    }

    pub(super) fn aim_tour(&mut self, view: View) {
        let (pose, away, edge) = (self.body.target(), self.away, self.screen.edge);
        let Some(t) = &mut self.touring else { return };
        let s = spots(t.tour.stop(), view, pose, edge);
        let r = s.ring;
        let to = [s.tip.0, s.tip.1, s.says.0, s.says.1, r.left, r.top, r.right, r.bottom];
        t.springs.iter_mut().zip(to).for_each(|(s, to)| s.to = to);
        t.seen.show(!t.ends && !away);
        if !self.motion {
            t.springs.iter_mut().for_each(|s| *s = Spring::resting(s.to));
            t.seen.jump();
        }
    }

    pub(super) fn step_tour(&mut self, dt: f32) {
        if let Some(t) = &mut self.touring {
            t.springs.iter_mut().for_each(|s| s.step(dt.min(0.05), FEEL.0, FEEL.1));
            t.seen.step(dt);
        }
    }

    pub(super) fn tour_moves(&self) -> bool {
        self.touring.as_ref().is_some_and(|t| {
            t.ends
                || t.seen.moving()
                || t.springs.iter().any(Spring::moving)
                || self.motion && t.since.elapsed().as_secs_f32() < ARRIVED
        })
    }

    pub(super) fn tour_goes_in(&self) -> Option<f64> {
        self.touring.as_ref()?.tour.goes_in(self.now())
    }

    /// The pointer is there, measured from the middle of the island, and from `gap` above it.
    pub(super) fn point_at_tour(&mut self, x: f32, y: f32) {
        if let Some(t) = &mut self.touring {
            t.over = hit((t.springs[2].to, t.springs[3].to), x, y).filter(|_| !t.ends);
        }
    }

    /// Whether a click was meant for it.
    pub(super) fn press_tour(&mut self, x: f32, y: f32) -> bool {
        self.point_at_tour(x, y);
        match self.touring.as_ref().and_then(|t| t.over) {
            Some(Press::Skip) => self.end_tour(),
            Some(Press::Next) => self.go_on(),
            Some(Press::Nothing) => {}
            None => return false,
        }
        true
    }

    pub(super) fn tour_face(&self) -> Option<TourFace> {
        let t = self.touring.as_ref().filter(|t| t.seen.now() > 0.0)?;
        let stop = t.tour.stop();
        let [mut title, words] = stop.words().map(String::from);
        if t.tour.tried() {
            title = self.smile("Just like that", ":)");
        }
        let deed = if stop == Stop::Quick { Deed::Quick } else { Deed::Open };
        let keys = self.settings.keys.of(deed).map(|k| k.write()).unwrap_or_default();
        let [x, y, left, top, a, b, c, d] = t.springs.map(|s| s.at);
        let since = t.since.elapsed().as_secs_f32();
        Some(TourFace {
            tip: (x, y),
            says: (left, top),
            ring: places::Area::new(a, b, c, d),
            seen: t.seen.now(),
            title,
            words: words.replace("{}", &keys),
            count: t.tour.count(),
            last: t.tour.is_last(),
            over: t.over,
            age: if self.motion && since < ARRIVED { since } else { 9.0 },
        })
    }
}
