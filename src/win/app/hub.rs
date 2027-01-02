//! The repositories on GitHub someone looks after: their page, what's said when something
//! happens there, and checks that run.

use island::connect::change::{Act, Found, Goal};
use island::connect::github::{
    Answer, Checks, Event as Happened, Item, Matter, Mood, Repo, Run, Tell, Whose, ago, items, news,
};
use island::pc::apps::GITHUB;
use island::shape::places::Hub as Size;

use super::super::connect::github::{Keeper, Said};
use super::super::draw::ink::{HubBranch, HubFace, HubRow, HubSide, Source, Stage, What};
use super::super::draw::panel::{HubFacts, Watched};
use super::inside::Level;
use super::*;

/// Checks that run are tasks of the island itself.
const HUB: &str = "own:hub:";
/// More news at once than that are only on the page.
const WAITS: usize = 3;

type Face = (Arc<Picture>, Option<[Colour; 4]>);

pub(super) struct Hub {
    pub(super) keeper: Keeper,
    pub(super) link: next::Link,
    /// Whether that's with the island's own app, not with the command line.
    pub(super) own: bool,
    /// What to type on GitHub's page.
    code: String,
    /// The names it was asked about, or that it shouldn't ask, and what came back.
    asked: Option<(Option<Vec<String>>, bool)>,
    pub(super) answer: Answer,
    items: Vec<Item>,
    pub(super) faces: HashMap<String, Face>,
    /// Whether repositories have their own icon.
    badges: bool,
    /// The only repository someone wants to see right now, and the first line.
    only: Option<String>,
    from: usize,
    /// What someone went into, one after the other, and what's asked for now.
    pub(super) levels: Vec<Level>,
    pub(super) seeks: Option<Goal>,
    /// What someone clicked on there, how far that is and since when.
    pub(super) act: Option<(Act, Stage, Instant)>,
    /// GitHub needs a moment until it says what came of that.
    pub(super) soon: Option<Instant>,
    /// The last one that was left, until it's out of sight.
    pub(super) left: Option<Level>,
    /// The pull request next to its commits is only a strip.
    pub(super) folded: bool,
    /// Commits that were looked at, and the pictures of people who are only in there.
    pub(super) kept: Vec<(Goal, Arc<Found>)>,
    pub(super) guests: Vec<String>,
    /// What's still to be said.
    waits: VecDeque<Happened>,
    /// Checks on the small island, and those someone took off it.
    runs: Vec<String>,
    away: Vec<String>,
}

impl Hub {
    pub(super) fn new(window: HWND, store: &Store) -> Self {
        let file = store.path.with_file_name("github.key");
        Self {
            link: if file.exists() { next::Link::On } else { next::Link::Off },
            keeper: Keeper::new(window, file),
            own: false,
            code: String::new(),
            asked: None,
            answer: Answer::default(),
            items: Vec::new(),
            faces: HashMap::new(),
            badges: true,
            levels: Vec::new(),
            seeks: None,
            act: None,
            soon: None,
            left: None,
            folded: false,
            kept: Vec::new(),
            guests: Vec::new(),
            only: None,
            from: 0,
            waits: VecDeque::new(),
            runs: Vec::new(),
            away: Vec::new(),
        }
    }

    pub(super) fn emblem(&self, address: &str) -> Option<Emblem> {
        self.picture(address).map(Emblem::Picture)
    }

    pub(super) fn picture(&self, address: &str) -> Option<Arc<Picture>> {
        self.faces.get(address).map(|(p, _)| p.clone())
    }

    /// Its own icon, or the one GitHub has as long as there's no other.
    fn face(&self, r: &Repo) -> Option<&Face> {
        let own = self.faces.get(&r.address).filter(|_| self.badges);
        own.or_else(|| self.faces.get(&r.icon))
    }

    fn icon(&self, r: &Repo) -> Option<Emblem> {
        self.face(r).map(|(p, _)| Emblem::Picture(p.clone()))
    }

    pub(super) fn is_one(&self) -> bool {
        self.only.is_some()
    }

    fn is_on(&self) -> bool {
        self.link == next::Link::On
    }

    /// The lines of the page, with the repository of each.
    pub(super) fn lines(&self) -> impl Iterator<Item = (&Item, &Repo)> {
        let all = self.items.iter().filter_map(|i| Some((i, self.answer.repos.get(i.repo)?)));
        all.filter(|(_, r)| self.only.as_ref().is_none_or(|o| *o == r.name))
    }

    /// The one that's looked at more closely, which gives the page its colours.
    pub(super) fn side(&self) -> Option<&Repo> {
        match &self.only {
            Some(o) => self.answer.repos.iter().find(|r| r.name == *o),
            None => self.lines().next().map(|(_, r)| r).or(self.answer.repos.first()),
        }
    }
}

impl App {
    pub(super) fn has_hub(&self) -> bool {
        let quiet = |q: &String| q.eq_ignore_ascii_case(GITHUB);
        self.hub.is_on() && !self.settings.quiet.iter().any(quiet)
    }

    /// Someone who connects it wants to see it.
    fn wake_hub(&mut self) {
        self.change(|s| s.quiet.retain(|q| !q.eq_ignore_ascii_case(GITHUB)));
    }

    fn whose(&self) -> Whose {
        Whose { mine: self.settings.doings, bots: self.settings.bots }
    }

    /// Connects GitHub, or lets go of it.
    pub(super) fn link_hub(&mut self) {
        match self.hub.link {
            next::Link::On => self.hub.keeper.unlink(),
            next::Link::Waits => {
                self.more.links.quits = true;
                self.hub.keeper.back();
            }
            _ => {
                self.wake_hub();
                self.hub.keeper.link();
            }
        }
    }

    pub(super) fn link_hub_again(&mut self) {
        if self.hub.own { self.hub.keeper.link() } else { self.hub.keeper.borrow() }
    }

    /// Uses the sign-in of the command line instead.
    pub(super) fn borrow_hub(&mut self) {
        self.wake_hub();
        self.hub.keeper.borrow();
    }

    pub(super) fn hear_hub(&mut self) {
        for said in self.hub.keeper.said.try_iter().collect::<Vec<_>>() {
            match said {
                Said::Link(link) => {
                    let was = std::mem::replace(&mut self.hub.link, link);
                    let quits = std::mem::take(&mut self.more.links.quits);
                    if !quits {
                        self.see_link(Ally::GitHub, was, link);
                    }
                    self.hub.code.clear();
                    match link {
                        next::Link::On => self.hub.asked = None,
                        next::Link::Waits => {}
                        _ => {
                            self.hub.answer = Answer::default();
                            self.hub.waits.clear();
                        }
                    }
                    self.see_weather(); // there's a page more or less
                    self.follow_hub();
                }
                Said::Own(own) => self.hub.own = own,
                Said::Code(code) => {
                    // it's typed right away
                    self.copy(&code);
                    self.hub.code = code;
                }
                Said::Answer(new) if self.has_hub() => {
                    self.compare(&new);
                    let known = new.pictures();
                    self.hub.guests.retain(|g| !known.contains(&g.as_str()));
                    self.hub.answer = *new;
                }
                Said::Answer(_) => {}
                Said::Picture(address, picture, colours) => {
                    self.hub.faces.insert(address, (picture, colours));
                }
                Said::Shown(goal, found) => self.hear_found(goal, found),
                Said::Done(act, went) => self.hear_done(act, went),
            }
        }
        self.see_hub();
    }

    /// Finds out what happened since the last answer.
    fn compare(&mut self, new: &Answer) {
        let mut came = Vec::new();
        for r in &new.repos {
            let old = self.hub.answer.repos.iter().find(|o| o.name == r.name);
            let watch = self.settings.watches.iter().find(|w| w.name.eq_ignore_ascii_case(&r.name));
            let (Some(old), Some(w)) = (old, watch) else { continue };
            let all = news(old, r, w, &new.me.name, self.whose());
            came.extend(all.into_iter().filter(|e| w.tell(e.matter) == Tell::Note));
        }
        came.truncate(WAITS);
        self.hub.waits.extend(came);
        // while nobody sees them, newer ones matter more
        let many = self.hub.waits.len().saturating_sub(WAITS);
        self.hub.waits.drain(..many);
    }

    /// Asks about those someone chose, whenever that changed.
    pub(super) fn follow_hub(&mut self) {
        let watches = self.settings.watches.iter().map(|w| w.name.clone());
        let names = self.has_hub().then(|| watches.collect::<Vec<_>>());
        if names.is_none() {
            self.hub.answer = Answer::default();
            self.hub.waits.clear();
            self.hub.levels.clear();
        }
        self.hub.badges = self.settings.badges;
        if !self.settings.inside {
            self.leave_inside();
        }
        let asks = (names, self.settings.badges);
        if self.hub.is_on() && self.hub.asked.as_ref() != Some(&asks) {
            self.hub.asked = Some(asks.clone());
            self.hub.keeper.look(asks.0, asks.1);
        }
        self.see_hub();
    }

    fn see_hub(&mut self) {
        let watches = &self.settings.watches;
        let chosen = |r: &Repo| watches.iter().any(|w| w.name.eq_ignore_ascii_case(&r.name));
        self.hub.answer.repos.retain(chosen);
        self.hub.items = items(&self.hub.answer.repos, watches, self.whose());
        let there = |o: &String| self.hub.answer.repos.iter().any(|r| r.name == *o);
        if !self.hub.only.as_ref().is_none_or(there) {
            self.hub.only = None;
        }
        self.see_runs();
    }

    /// Your own checks are on the small island while they run.
    fn see_runs(&mut self) {
        let mut runs = Vec::new();
        let mut all = Vec::new();
        for i in self.hub.items.iter().filter(|_| self.settings.runs) {
            let Some(r) = self.hub.answer.repos.get(i.repo) else { continue };
            let watch = self.settings.watches.iter().find(|w| w.name.eq_ignore_ascii_case(&r.name));
            let wanted = watch.is_some_and(|w| w.tell(Matter::Checks) != Tell::Off);
            let id = format!("{HUB}{}", i.address);
            let mine = i.by.name == self.hub.answer.me.name && i.checks.run == Run::Busy;
            if !wanted || !mine || self.hub.away.contains(&id) {
                continue;
            }
            all.push(tasks::News {
                id: id.clone(),
                title: i.title.clone(),
                about: format!("{} {}", r.short(), i.mark),
                count: Some(count(i.checks)),
                part: Some(i.checks.part()),
                held: true,
                logo: Mark::named("github").map(Logo::Mark),
                ..tasks::News::default()
            });
            runs.push(id);
        }
        let now = self.now();
        all.into_iter().for_each(|n| _ = self.tasks.hear(n, now));
        for id in std::mem::replace(&mut self.hub.runs, runs) {
            if !self.hub.runs.contains(&id) {
                self.tasks.end(&id);
            }
        }
    }

    /// Says what happened, one after the other.
    pub(super) fn tell_of_hub(&mut self) {
        let busy = self.notice.is_some_and(|(_, until)| self.now() < until);
        if busy || !self.is_seen() || self.hub.waits.is_empty() {
            return;
        }
        let Some(e) = self.hub.waits.pop_front() else { return };
        let (icon, face) = match e.mood {
            Mood::Good => (Icon::Ended(true), " :)"),
            Mood::Bad => (Icon::Ended(false), " :("),
            Mood::Plain => (Icon::Words, ""),
        };
        let face = if self.settings.smileys { face } else { "" };
        let words = match e.about.is_empty() {
            true => format!("{}{face}", e.words),
            false => format!("{}{face} · {}", e.words, e.about),
        };
        let github = Mark::named("github");
        // once is enough
        let (logo, mark) = match e.by.picture.is_empty() {
            true => (github.map(Logo::Mark), None),
            false => (Some(Logo::App(e.by.picture)), github),
        };
        let name = e.repo.rsplit('/').next().unwrap_or_default().to_owned();
        let note = Note { words, icon, by: None, from: Some(Source { name, mark }) };
        let tap = if e.address.is_empty() { Tap::Open(Tab::Hub) } else { Tap::Link(e.address) };
        self.say_note(Saying { note, tap, file: None, logo, needed: false });
    }

    /// Goes to the page if this is one of its tasks.
    pub(super) fn go_to_hub(&mut self, id: &str) -> bool {
        let is = id.starts_with(HUB);
        if is {
            self.open(Tab::Hub);
        }
        is
    }

    pub(super) fn take_off_run(&mut self, id: &str) {
        if id.starts_with(HUB) {
            self.hub.away.push(id.into());
            let many = self.hub.away.len().saturating_sub(50);
            self.hub.away.drain(..many);
        }
    }

    pub(super) fn hub_size(&self) -> Size {
        let (large, side) = (self.wide, self.hub.side().filter(|_| self.wide));
        Size {
            rows: self.hub.lines().count().min(Size::most(large)),
            repos: self.hub.answer.repos.len().min(Size::REPOS),
            large,
            branches: side.map_or(0, |r| r.branches.len().min(Size::BRANCHES)),
            version: side.is_some_and(|r| r.release.is_some()),
        }
    }

    /// The colours of the repository its page is about, once its picture is there.
    pub(super) fn hub_colours(&self) -> Option<[Colour; 4]> {
        let home = self.hub.home();
        let home = self.hub.answer.repos.iter().find(|r| Some(r.name.as_str()) == home);
        self.hub.face(home.or(self.hub.side())?)?.1
    }

    pub(super) fn first_of_hub(&self) -> usize {
        self.hub.from.min(self.hub.lines().count() - self.hub_size().rows)
    }

    pub(super) fn scroll_hub(&mut self, by: isize) {
        if self.inside().is_some() {
            return self.scroll_inside(by);
        }
        self.hub.from = self.first_of_hub().saturating_add_signed(by);
        self.hub.from = self.first_of_hub();
    }

    pub(super) fn click_hub(&mut self, b: Button) -> bool {
        let View::Open(places::Page::Hub(_)) = self.view() else { return self.click_inside(b) };
        if self.opens_inside(b) {
            return true;
        }
        let side = self.hub.side();
        let link = match b {
            Button::Repo(i) => {
                let name = self.hub.answer.repos.get(i).map(|r| r.name.clone());
                self.hub.only = name.filter(|n| self.hub.only.as_ref() != Some(n));
                self.hub.from = 0;
                return true;
            }
            Button::Repos => {
                let _ = self.show_settings(Section::GitHub);
                return true;
            }
            Button::Row(i) => {
                self.hub.lines().nth(self.first_of_hub() + i).map(|(i, _)| i.address.clone())
            }
            Button::Site => side.map(|r| r.address.clone()),
            Button::Actions => side.map(|r| format!("{}/actions", r.address)),
            Button::Version => side.and_then(|r| r.release.as_ref()).map(|(_, at, _)| at.clone()),
            Button::Branch(i) => side.and_then(|r| r.branches.get(i)).map(|b| b.address.clone()),
            _ => return false,
        };
        if let Some(link) = link.filter(|l| !l.is_empty()) {
            others::open(&link);
        }
        true
    }

    pub(super) fn hub_face(&self) -> HubFace {
        let (hub, size, now) = (&self.hub, self.hub_size(), unix() as i64);
        let repos = hub.answer.repos.iter().take(size.repos).map(|r| {
            let on = hub.only.as_ref().map(|o| *o == r.name);
            (hub.icon(r), r.short().to_owned(), on)
        });
        let over = match self.hover {
            Some(Hit::Button(Button::Repo(i))) => hub.answer.repos.get(i).map(|r| r.name.clone()),
            Some(Hit::Button(Button::Actions)) if !size.large => Some("Actions".into()),
            _ => None,
        };
        let yours = hub.lines().filter(|(i, _)| i.why.is_yours()).count();
        let row = |(i, r): (&Item, &Repo)| HubRow {
            what: match i.goal {
                Goal::Pull { .. } => What::Pull(None, false),
                _ => What::Commit,
            },
            by: hub.emblem(&i.by.picture),
            name: i.by.name.clone(),
            title: i.title.clone(),
            about: format!("{} {} · {}", r.short(), i.mark, i.why.words()),
            yours: i.why.is_yours(),
            run: i.checks.run,
            part: i.checks.part(),
            count: if i.checks.run == Run::Busy { count(i.checks) } else { ago(now - i.at) },
            lines: Some(i.lines).filter(|l| size.large && *l != (0, 0)),
            people: i.people.iter().filter_map(|p| hub.emblem(&p.picture)).take(3).collect(),
        };
        let branch = |b: &island::connect::github::Branch| HubBranch {
            by: hub.emblem(&b.by.picture),
            person: b.by.name.clone(),
            name: b.name.clone(),
            words: b.words.clone(),
            run: b.checks.run,
            when: ago(now - b.at),
        };
        let side = hub.side().filter(|_| size.large).map(|r| HubSide {
            icon: hub.icon(r),
            name: r.short().to_owned(),
            whose: r.name.split('/').next().unwrap_or_default().to_owned(),
            version: r.release.as_ref().map(|(tag, ..)| tag.clone()),
            branches: r.branches.iter().take(size.branches).map(branch).collect(),
            counts: [r.open.0, r.open.1, r.stars],
        });
        HubFace {
            size,
            repos: repos.collect(),
            head: match yours {
                // which one the pointer is on
                _ if over.is_some() => over.unwrap_or_default(),
                0 => "Nothing waits for you".into(),
                1 => "1 needs you".into(),
                n => format!("{n} need you"),
            },
            rows: hub.lines().skip(self.first_of_hub()).take(size.rows).map(row).collect(),
            side,
            empty: match (self.settings.watches.is_empty(), size.repos) {
                (true, _) => ["No repositories yet", "Choose the ones you want to hear of"],
                (_, 0) => ["Asking GitHub …", "It takes a moment"],
                _ => ["All quiet", "Pull requests and pushes show up here"],
            },
        }
    }

    pub(super) fn hub_facts(&self) -> HubFacts {
        let known =
            |name: &str| self.hub.answer.repos.iter().find(|r| r.name.eq_ignore_ascii_case(name));
        let asks = self.hub.is_on() && self.hub.answer == Answer::default();
        let watched = self.settings.watches.iter().map(|w| match known(&w.name) {
            Some(r) => Watched {
                about: match r.branches.first() {
                    Some(b) => format!("{} pushed to {}", b.by.name, b.name),
                    None => "Nothing in there yet".to_owned(),
                },
                icon: self.hub.icon(r),
                branches: r.branches.iter().map(|b| b.name.clone()).collect(),
            },
            None => Watched {
                about: match (self.hub.is_on(), asks) {
                    (false, _) => "Needs GitHub to be connected",
                    _ if !self.has_hub() => "It may not use the island right now",
                    (_, true) => "Asking for it …",
                    _ => "GitHub doesn’t show this one to you",
                }
                .into(),
                ..Watched::default()
            },
        });
        HubFacts {
            link: self.hub.link,
            own: self.hub.own,
            code: self.hub.code.clone(),
            me: self.hub.answer.me.name.clone(),
            watched: watched.collect(),
            others: self.hub.answer.others.clone(),
        }
    }

    pub(super) fn forget_hub(&mut self) {
        self.hub.keeper.unlink();
        (self.hub.link, self.hub.answer) = (next::Link::Off, Answer::default());
        self.hub.waits.clear();
        self.hub.levels.clear();
        self.see_hub();
    }
}

fn count(c: Checks) -> String {
    format!("{}/{}", c.done, c.all)
}
