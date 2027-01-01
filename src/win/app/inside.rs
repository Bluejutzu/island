//! Commits, pull requests and people on GitHub, looked at without leaving the island.
//! One leads to the next, but never to another repository, and a person leads nowhere.

use island::change::{Act, Change, Commit, Found, Goal, Job, Talk, lasted, safe, short};
use island::diff::{Cut, File, Leaf, Row, cuts, digits, tree};
use island::github::{Person, Run, Stand, ago};
use island::lang::say;
use island::places::{Inner, Inside, Page, Panel};

use super::super::ink::{
    BlockFace, CodeFace, CodeRow, CommitFace, InsideFace, LeafFace, PersonFace, Stage, StepFace,
    TalkFace, What,
};
use super::hub::Hub;
use super::*;

const GITHUB: &str = "https://github.com/";
/// How many lines a turn of the wheel goes.
const LINES: isize = 3;
/// Commits are kept for whoever goes back and forth, but no more than so many bytes.
const ROOM: usize = 24 << 20;
/// How far a turn of the wheel goes through what was said.
const TURN: f32 = 48.0;
/// Seconds until it's looked again at something that still runs.
const AGAIN: Duration = Duration::from_secs(12);

/// How long it asks whether someone is sure, and says that GitHub didn't do it.
const ASKS: Duration = Duration::from_secs(5);
/// Until it's looked at what came of something.
const SOON: Duration = Duration::from_secs(2);

/// To see what the settings do to a change, without anyone's code.
const EXAMPLE: &str = "@@ -12,7 +12,9 @@\n /// When the water is highest.\n \
    fn tide(harbour: &Harbour) -> Hour {\n-    let hour = harbour.moon().rise();\n\
    +    let hour = harbour.moon().height();\n+    // later behind the pier\n\
    +    let late = 25;\n     let name = \"high water\";\n\
    -    harbour.say(name, hour)\n+    harbour.say(name, hour + late)\n }";

/// Without a picture it's only a name, which may be someone else's there.
fn has_page(p: &Person) -> bool {
    !p.bot && !p.picture.is_empty()
}

/// One thing someone went into.
pub(super) struct Level {
    goal: Goal,
    title: String,
    by: Person,
    at: i64,
    address: String,
    /// What came back, or that nothing did.
    found: Option<Option<Arc<Found>>>,
    leaves: Vec<Leaf>,
    /// The first of the list that's in sight.
    from: usize,
    code: Option<Code>,
    /// Where there's little room its lines have the page for themselves, and so does
    /// what was said about a pull request.
    open: bool,
    said: Option<Said>,
    /// The jobs of Actions, those that show their steps, and all of that in a list.
    jobs: Vec<usize>,
    steps: Vec<(usize, Option<usize>)>,
    asked: Instant,
}

/// Where each piece of what was said is, in a place this wide.
struct Said {
    wide: f32,
    tops: Vec<f32>,
    high: f32,
}

/// The file that's looked at.
struct Code {
    file: usize,
    rows: Arc<Vec<Row>>,
    digits: usize,
    /// As many letters as fit next to each other, and the rows broken into that.
    places: usize,
    cuts: Vec<Cut>,
    /// The first line in sight.
    line: usize,
}

impl Level {
    fn new(goal: Goal, title: String, by: Person, at: i64, address: String) -> Self {
        let (leaves, code) = (Vec::new(), None);
        Self {
            goal,
            title,
            by,
            at,
            address,
            found: None,
            leaves,
            from: 0,
            code,
            open: false,
            said: None,
            jobs: Vec::new(),
            steps: Vec::new(),
            asked: Instant::now(),
        }
    }

    fn talk(&self) -> Option<&Talk> {
        match self.found()? {
            Found::Pull(t) => Some(t),
            _ => None,
        }
    }

    /// What's in the list of a pull request before its commits: what was said, if
    /// that's not next to it, and all of the changes.
    fn before(&self, large: bool) -> usize {
        self.talk().map_or(0, |_| if large { 1 } else { 2 })
    }

    fn list_steps(&mut self) {
        let Some(Found::Run(_, jobs)) = self.found() else { return };
        let mut all = Vec::new();
        for (i, (_, steps)) in jobs.iter().enumerate() {
            all.push((i, None));
            if self.jobs.contains(&i) {
                all.extend((0..steps.len()).map(|s| (i, Some(s))));
            }
        }
        self.steps = all;
    }

    fn found(&self) -> Option<&Found> {
        self.found.as_ref()?.as_deref()
    }

    fn change(&self) -> Option<&Change> {
        match self.found()? {
            Found::Change(c) => Some(c),
            _ => None,
        }
    }

    fn file(&self) -> Option<&File> {
        self.change()?.files.get(self.code.as_ref()?.file)
    }

    fn settle(&mut self, found: Option<Arc<Found>>) {
        let is_first = self.found().is_none();
        match found.as_deref() {
            Some(Found::Change(c)) => {
                (self.title, self.by, self.at) = (c.title.clone(), c.by.clone(), c.at);
                self.leaves = tree(&c.files);
            }
            Some(Found::Pull(t)) => {
                (self.title, self.by, self.at) = (t.title.clone(), t.by.clone(), t.at);
                if self.talk().is_none_or(|old| old.blocks != t.blocks) {
                    self.said = None;
                }
            }
            Some(Found::Run(run, jobs)) => {
                (self.title, self.by, self.at) = (run.name.clone(), run.by.clone(), run.at);
                // whatever failed is why someone looks
                let shows = |j: &Job| matches!(j.run, Run::Failed | Run::Busy) || jobs.len() == 1;
                if is_first {
                    let all = jobs.iter().enumerate().filter(|(_, (j, _))| shows(j));
                    self.jobs = all.map(|(i, _)| i).collect();
                }
            }
            _ => {}
        }
        self.found = Some(found);
        self.list_steps();
        // code comes first, and what someone wrote about it only if there's nothing else
        let files = self.change().map_or(&[][..], |c| &c.files);
        let code = self.leaves.iter().filter_map(|l| l.file).find(|f| !files[*f].words);
        if let Some(first) = code.or((!files.is_empty()).then_some(0)) {
            self.look_at(first);
        }
    }

    fn look_at(&mut self, file: usize) {
        let Some(rows) = self.change().and_then(|c| c.files.get(file)).map(File::open) else {
            return;
        };
        let digits = if rows.iter().all(|r| r.number == 0) { 0 } else { digits(&rows) };
        self.code = Some(Code { file, rows, digits, places: 0, cuts: Vec::new(), line: 0 });
    }

    /// How long its list is.
    fn long(&self, large: bool) -> usize {
        match self.found() {
            Some(Found::Commits(all)) => all.len(),
            Some(Found::Pull(t)) => self.before(large) + t.commits.len(),
            Some(Found::Change(_)) => self.leaves.len(),
            Some(Found::Runs(all)) => all.len(),
            Some(Found::Run(..)) => self.steps.len(),
            _ => 0,
        }
    }

    /// There's nothing behind this line of the list.
    fn is_dull(&self, i: usize) -> bool {
        match self.found() {
            Some(Found::Change(_)) => self.leaves.get(i).is_some_and(|l| l.file.is_none()),
            Some(Found::Runs(all)) => {
                all.get(i).is_some_and(|j| j.goal.is_none() && j.address.is_empty())
            }
            Some(Found::Run(_, jobs)) => self.steps.get(i).is_some_and(|(job, step)| {
                step.is_some() || jobs.get(*job).is_none_or(|(_, s)| s.is_empty())
            }),
            _ => false,
        }
    }

    fn checks(&self) -> Run {
        match self.found() {
            Some(Found::Change(c)) => c.checks.run,
            Some(Found::Pull(t)) => t.checks.run,
            _ => Run::None,
        }
    }

    /// Whoever made a commit in its list, if they can be looked at.
    fn maker(&self, large: bool, i: usize) -> Option<&Person> {
        let commit = match self.found()? {
            Found::Commits(all) => all.get(i),
            Found::Pull(t) => t.commits.get(i.checked_sub(self.before(large))?),
            _ => None,
        };
        commit.map(|c| &c.by).filter(|p| has_page(p))
    }

    fn size(&self, large: bool, panel: Panel, acts: usize) -> Inside {
        let alone = self.open && !(large && panel != Panel::Open);
        let inner = match self.found() {
            None => Inner::Waits,
            Some(Found::Pull(_)) if self.open && !large => Inner::Words,
            Some(Found::Commits(_) | Found::Pull(_) | Found::Runs(_)) => Inner::Commits,
            Some(Found::Run(..)) => Inner::Steps,
            Some(Found::Person(_)) => Inner::Person,
            Some(Found::Change(_)) if alone => Inner::Code,
            Some(Found::Change(_)) => Inner::Files,
        };
        // a person needs no more room, and is only made larger
        let large = large && inner != Inner::Person;
        let panel = if large { panel } else { Panel::None };
        let acts = if matches!(inner, Inner::Commits | Inner::Steps) { acts } else { 0 };
        let less = if acts > 0 { Inside::less(inner, large) } else { 0 };
        let most = Inside::most(inner, large) - less;
        let rows = match inner {
            Inner::Code => self.code.as_ref().map_or(1, |c| c.cuts.len()).clamp(1, most),
            Inner::Words => {
                let high = self.said.as_ref().map_or(0.0, |s| s.high);
                ((high / Inside::CODE).ceil() as usize).clamp(1, most)
            }
            _ => self.long(large).min(most),
        };
        let from = self.from.min(self.long(large).saturating_sub(rows));
        let is_list = matches!(inner, Inner::Files | Inner::Steps | Inner::Commits);
        let folders = (0..rows).filter(|i| is_list && self.is_dull(from + i));
        let faces = (0..rows).filter(|i| self.maker(large, from + i).is_some());
        let is_person = matches!(self.goal, Goal::Person(_));
        Inside {
            inner,
            large,
            rows,
            folders: folders.fold(0, |all, i| all | 1 << i),
            faces: faces.fold(0, |all, i| all | 1 << i),
            // next to a pull request there's no room for it, and it's about that anyway
            person: !is_person && has_page(&self.by) && panel != Panel::Open,
            checks: self.checks() != Run::None,
            acts,
            panel,
        }
    }
}

impl App {
    /// How large the page is about what someone went into.
    pub(super) fn inside(&self) -> Option<Inside> {
        self.hub.levels.last().map(|l| self.size_of(l))
    }

    fn size_of(&self, l: &Level) -> Inside {
        l.size(self.wide, self.hub.panel(), self.acts_of(l).len())
    }

    /// What someone can do with that, if they may.
    fn acts_of(&self, l: &Level) -> Vec<Act> {
        // the island's own app there can only read
        let may = |repo| {
            !self.hub.own && self.hub.answer.repos.iter().any(|r| r.writes && r.name == repo)
        };
        match l.found() {
            Some(f) if self.settings.acts && l.goal.repo().is_some_and(may) => f.acts(&l.goal),
            _ => Vec::new(),
        }
    }

    /// How far something is that someone clicked on.
    fn stage(&self, act: &Act) -> Stage {
        match &self.hub.act {
            Some((a, Stage::Busy, _)) if a == act => Stage::Busy,
            Some((a, stage, since)) if a == act && since.elapsed() < ASKS => *stage,
            _ => Stage::Usual,
        }
    }

    fn click_act(&mut self, i: usize) {
        let acts = self.hub.levels.last().map(|l| self.acts_of(l)).unwrap_or_default();
        let Some(act) = acts.into_iter().nth(i) else { return };
        // one after the other
        if matches!(self.hub.act, Some((_, Stage::Busy, _))) {
            return;
        }
        let next = match self.stage(&act) {
            Stage::Sure => Stage::Busy,
            _ if act.sure().is_some() => Stage::Sure,
            _ => Stage::Busy,
        };
        if next == Stage::Busy {
            self.hub.keeper.act(act.clone());
        }
        self.hub.act = Some((act, next, Instant::now()));
    }

    pub(super) fn hear_done(&mut self, act: Act, went: bool) {
        if went {
            // the button stays busy until the page knows better
            self.hub.soon = Some(Instant::now() + SOON);
        } else {
            self.hub.act = Some((act, Stage::No, Instant::now()));
        }
    }

    /// Looks at something more closely, on top of what's there.
    fn go_inside(&mut self, mut level: Level) {
        self.keep_line();
        let known = self.hub.kept.iter().find(|(g, _)| *g == level.goal);
        if let Some((_, found)) = known {
            level.settle(Some(found.clone()));
        }
        if matches!(level.goal, Goal::Pull { .. }) {
            self.glides.talk = Glide::resting(0.0);
        }
        self.hub.levels.push(level);
        self.arrive_inside();
    }

    /// Out of it again. Says whether there was anything to leave.
    pub(super) fn step_out(&mut self) -> bool {
        let alone = self.inside().is_some_and(|i| matches!(i.inner, Inner::Code | Inner::Words));
        match self.hub.levels.last_mut() {
            None => return false,
            Some(l) if alone => l.open = false,
            Some(_) => self.hub.left = self.hub.levels.pop(),
        }
        self.arrive_inside();
        true
    }

    /// All the way back to the repositories.
    pub(super) fn leave_inside(&mut self) {
        if !self.hub.levels.is_empty() {
            self.hub.left = self.hub.levels.pop();
            self.hub.levels.clear();
            self.arrive_inside();
        }
    }

    /// Where the last one stands, so it's still there on the way back.
    fn keep_line(&mut self) {
        let line = self.glides.code.to() as usize;
        if let Some(c) = self.hub.levels.last_mut().and_then(|l| l.code.as_mut()) {
            c.line = line;
        }
    }

    fn arrive_inside(&mut self) {
        self.fit_code();
        if let Some(l) = self.hub.levels.last() {
            let line = l.code.as_ref().map_or(0, |c| c.line);
            self.glides.code = Glide::resting(line as f32);
        }
        self.view_since = Instant::now();
        if let Some(k) = &mut self.keys {
            k.at = None;
        }
        self.seek();
    }

    /// Asks for what isn't there yet, once.
    fn seek(&mut self) {
        let Some(l) = self.hub.levels.last().filter(|l| l.found.is_none()) else { return };
        if self.hub.seeks.as_ref() != Some(&l.goal) {
            self.hub.seeks = Some(l.goal.clone());
            self.hub.keeper.show(l.goal.clone());
        }
    }

    /// Looks again at something that still runs, as long as someone sees it.
    pub(super) fn look_again_inside(&mut self) {
        let is_seen = matches!(self.view(), View::Open(Page::Inside(_)));
        let hub = &mut self.hub;
        if hub.soon.is_some_and(|at| at <= Instant::now()) {
            (hub.soon, hub.act) = (None, None);
            if let Some(l) = hub.levels.last().filter(|_| hub.seeks.is_none()) {
                hub.seeks = Some(l.goal.clone());
                hub.keeper.show(l.goal.clone());
            }
        }
        let Some(l) = hub.levels.last_mut().filter(|_| is_seen && hub.seeks.is_none()) else {
            return;
        };
        if l.found().is_some_and(Found::is_busy) && l.asked.elapsed() >= AGAIN {
            l.asked = Instant::now();
            hub.seeks = Some(l.goal.clone());
            hub.keeper.show(l.goal.clone());
        }
    }

    pub(super) fn hear_found(&mut self, goal: Goal, found: Option<Arc<Found>>) {
        let hub = &mut self.hub;
        if hub.seeks.as_ref() == Some(&goal) {
            hub.seeks = None;
        }
        if hub.levels.is_empty() {
            return;
        }
        if let Some(f) = &found {
            for p in f.pictures() {
                if !hub.faces.contains_key(p) && !hub.guests.iter().any(|g| g == p) {
                    hub.guests.push(p.to_owned());
                }
            }
            if goal.stays() && !f.is_busy() {
                hub.kept.retain(|(g, _)| *g != goal);
                hub.kept.push((goal.clone(), f.clone()));
                let all = |kept: &[(Goal, Arc<Found>)]| kept.iter().map(|(_, f)| f.weight()).sum();
                while hub.kept.len() > 1 && ROOM < all(&hub.kept) {
                    hub.kept.remove(0);
                }
            }
        }
        let waited = hub.levels.last().is_some_and(|l| l.goal == goal && l.found.is_none());
        for l in hub.levels.iter_mut().filter(|l| l.goal == goal) {
            // what's there stays if there's nothing new
            if l.found.is_none() || found.is_some() && !matches!(l.found(), Some(Found::Change(_)))
            {
                l.settle(found.clone());
            }
        }
        if waited {
            self.arrive_inside();
        }
        self.seek();
    }

    /// Breaks the lines so they fit, whenever there's more or less room.
    pub(super) fn fit_code(&mut self) {
        self.fit_talk();
        let (wide, beside, panel) = (self.wide, self.settings.beside, self.hub.panel());
        let folded = self.hub.folded as u8 as f32;
        if self.hub.levels.is_empty() || !wide {
            self.glides.fold = Glide::resting(folded);
        }
        let Some(l) = self.hub.levels.last_mut() else { return };
        let is_person = matches!(l.goal, Goal::Person(_));
        let size = Inside { large: wide, rows: 1, panel, ..Inside::default() };
        let inner = if size.both() { Inner::Files } else { Inner::Code };
        let size = Inside { inner, ..size };
        let (Some((a, _)), false) = (size.lines(), is_person) else { return };
        let Some(c) = &mut l.code else { return };
        let places = self.canvas.places(a.right - a.left, c.digits, beside);
        if places == c.places {
            return;
        }
        // whatever was at the top stays there
        let to = self.glides.code.to() as usize;
        let row = c.cuts.get(to).map(|cut| cut.row);
        c.places = places;
        c.cuts = cuts(&c.rows, places);
        if let Some(row) = row {
            let line = c.cuts.partition_point(|cut| cut.row < row);
            self.glides.code = Glide::resting(line as f32);
        }
    }

    /// The same for what was said about a pull request.
    fn fit_talk(&mut self) {
        let small = Inside { inner: Inner::Words, rows: 1, ..Inside::default() };
        let area = small.talk().filter(|_| !self.wide).unwrap_or(Inside::TALK);
        let wide = area.right - area.left;
        let Some(l) = self.hub.levels.iter_mut().find(|l| l.talk().is_some()) else { return };
        if l.said.as_ref().is_some_and(|s| s.wide == wide) {
            return;
        }
        let blocks = l.talk().map(|t| t.blocks.clone()).unwrap_or_default();
        let (mut tops, mut high, mut before) = (Vec::with_capacity(blocks.len()), 0.0, None);
        for b in blocks.iter() {
            high += before.map_or(0.0, |shape| b.shape.below(shape));
            tops.push(high);
            high += self.canvas.measure_block(b, wide);
            before = Some(b.shape);
        }
        l.said = Some(Said { wide, tops, high });
        self.scroll_talk(0.0);
    }

    /// While the island closes the page stays as it was. After that nothing is kept.
    pub(super) fn forget_inside(&mut self) {
        if self.fades.views[INSIDE].now() > 0.0 {
            return;
        }
        self.hub.left = None;
        if self.brain.page_open() == Some(Tab::Hub) {
            return;
        }
        let hub = &mut self.hub;
        hub.levels.clear();
        hub.kept.clear();
        if !hub.guests.is_empty() {
            let known = hub.answer.pictures();
            let faces = &mut hub.faces;
            // some are still on their way
            hub.guests.retain(|g| !known.contains(&g.as_str()) && faces.remove(g).is_none());
        }
    }

    pub(super) fn scroll_inside(&mut self, by: isize) {
        let Some(size) = self.inside() else { return };
        let beside =
            size.panel == Panel::Open && self.spot.0 >= Inside::PANEL.left + places::Hub::OUT;
        if size.inner == Inner::Words || beside {
            return self.scroll_talk(by as f32 * TURN);
        }
        let tree = matches!(size.inner, Inner::Files | Inner::Steps);
        let left = size.sheet().map_or(f32::MAX, |a| a.left + places::Hub::OUT);
        if size.inner == Inner::Code || tree && self.spot.0 >= left {
            return self.scroll_code(by * LINES);
        }
        let Some(l) = self.hub.levels.last_mut() else { return };
        let most = l.long(size.large).saturating_sub(size.rows);
        let by = if tree { by * LINES } else { by };
        l.from = l.from.min(most).saturating_add_signed(by).min(most);
    }

    fn scroll_talk(&mut self, by: f32) {
        let area = self.inside().and_then(Inside::talk).unwrap_or(Inside::TALK);
        let high = self.hub.pull().and_then(|l| l.said.as_ref()).map_or(0.0, |s| s.high);
        let most = (high - (area.bottom - area.top)).max(0.0);
        self.glides.talk.aim((self.glides.talk.to() + by).clamp(0.0, most).round());
    }

    fn scroll_code(&mut self, by: isize) {
        let fits = self.inside().and_then(Inside::lines).map_or(1, |(_, fits)| fits);
        let code = self.hub.levels.last().and_then(|l| l.code.as_ref());
        let most = code.map_or(0, |c| c.cuts.len()).saturating_sub(fits);
        // from where it's going, so quick turns add up
        let to = (self.glides.code.to() as usize).saturating_add_signed(by).min(most);
        self.glides.code.aim(to as f32);
    }

    /// Goes through it with the keys: a page at a time, or by a few lines. Says
    /// whether there was anything to go through.
    pub(super) fn leaf_through(&mut self, down: bool, page: bool, at: Option<Hit>) -> bool {
        let Some(size) = self.inside().filter(|_| self.view().tab() == Some(Tab::Hub)) else {
            return false;
        };
        let way = if down { 1 } else { -1 };
        if size.inner == Inner::Words {
            self.scroll_talk(TURN * (way * if page { 4 } else { 1 }) as f32);
            return true;
        }
        if let (Some((_, fits)), true) = (size.lines(), page || size.inner == Inner::Code) {
            self.scroll_code(way * if page { fits as isize - 2 } else { LINES });
            return true;
        }
        // at the end of the list there may be more of it
        let ends = if down {
            (0..size.rows).rev().find(|i| size.folders >> i & 1 == 0)
        } else {
            (0..size.rows).find(|i| size.folders >> i & 1 == 0)
        };
        let is_end = ends.is_some_and(|i| {
            [Button::Row(i), Button::Face(i)].map(|b| Some(Hit::Button(b))).contains(&at)
        });
        if !page && !is_end {
            return false;
        }
        let Some(l) = self.hub.levels.last_mut() else { return false };
        let most = l.long(size.large).saturating_sub(size.rows);
        let by = way * if page { size.rows.max(2) as isize - 1 } else { 1 };
        let to = l.from.min(most).saturating_add_signed(by).min(most);
        let moved = to != l.from;
        l.from = to;
        moved || page
    }

    /// Whether what's clicked on the page of repositories opens here.
    pub(super) fn opens_inside(&mut self, b: Button) -> bool {
        if !self.settings.inside {
            return false;
        }
        let level = match b {
            Button::Row(i) => self.hub.lines().nth(self.first_of_hub() + i).map(|(i, _)| {
                Level::new(i.goal.clone(), i.title.clone(), i.by.clone(), i.at, i.address.clone())
            }),
            Button::Branch(i) => self.hub.side().and_then(|r| {
                let b = r.branches.get(i)?;
                let goal = Goal::Branch { repo: r.name.clone(), name: b.name.clone() };
                let address = format!("{}/commits/{}", r.address, safe(&b.name));
                Some(Level::new(goal, b.name.clone(), b.by.clone(), b.at, address))
            }),
            Button::Actions => {
                let repos = self.hub.acts(self.wide);
                let address = match &repos[..] {
                    [one] => format!("{GITHUB}{one}/actions"),
                    _ => GITHUB.into(),
                };
                let title = say("Actions").into_owned();
                let goal = Goal::Runs(repos);
                Some(Level::new(goal, title, Person::default(), 0, address))
            }
            _ => None,
        };
        level.map(|l| self.go_inside(l)).is_some()
    }

    pub(super) fn click_inside(&mut self, b: Button) -> bool {
        let View::Open(Page::Inside(size)) = self.view() else { return false };
        if b == Button::Fold {
            self.hub.folded = !self.hub.folded;
            self.glides.fold.aim(self.hub.folded as u8 as f32);
            self.arrive_after_fold();
            return true;
        }
        let Some(l) = self.hub.levels.last_mut() else { return false };
        match b {
            Button::Before => _ = self.step_out(),
            Button::Act(i) => self.click_act(i),
            Button::Site => {
                if l.address.starts_with(GITHUB) {
                    others::open(&l.address);
                }
            }
            Button::Person | Button::Face(_) => {
                let by = match b {
                    Button::Face(i) => {
                        let from = l.from.min(l.long(size.large).saturating_sub(size.rows));
                        l.maker(size.large, from + i)
                    }
                    _ => Some(&l.by),
                };
                let Some(by) = by.cloned() else { return true };
                let address = format!("{GITHUB}{}", safe(&by.name));
                let goal = Goal::Person(by.name.clone());
                self.go_inside(Level::new(goal, by.name.clone(), by, 0, address));
            }
            Button::Checks => {
                let id = match (&l.goal, l.talk()) {
                    (Goal::Commit { id, .. }, _) => Some(id.clone()),
                    (_, Some(t)) => t.commits.first().map(|c| c.id.clone()),
                    _ => None,
                };
                let repo = l.goal.repo().map(str::to_owned);
                let Some((repo, id)) = repo.zip(id) else { return true };
                let (title, address) =
                    (say("Checks").into_owned(), format!("{}/checks", l.address));
                let goal = Goal::Checks { repo, id };
                self.go_inside(Level::new(goal, title, Person::default(), 0, address));
            }
            Button::Row(i) => {
                let i = l.from.min(l.long(size.large).saturating_sub(size.rows)) + i;
                let before = l.before(size.large);
                let commit = |repo: &str, c: &Commit| {
                    let goal = Goal::Commit { repo: repo.into(), id: c.id.clone() };
                    Level::new(goal, c.words.clone(), c.by.clone(), c.at, c.address.clone())
                };
                let next = match (l.found(), &l.goal) {
                    (Some(Found::Commits(all)), Goal::Branch { repo, .. }) => {
                        all.get(i).map(|c| commit(repo, c))
                    }
                    (Some(Found::Pull(t)), Goal::Pull { repo, .. }) if i >= before => {
                        t.commits.get(i - before).map(|c| commit(repo, c))
                    }
                    (Some(Found::Pull(_)), Goal::Pull { repo, number }) if i + 1 == before => {
                        let goal = Goal::Files { repo: repo.clone(), number: *number };
                        let address = format!("{}/files", l.address);
                        Some(Level::new(goal, l.title.clone(), l.by.clone(), l.at, address))
                    }
                    (Some(Found::Runs(all)), _) => match all.get(i) {
                        Some(Job { goal: Some(goal), name, by, at, address, .. }) => {
                            let (goal, by) = (goal.clone(), by.clone());
                            Some(Level::new(goal, name.clone(), by, *at, address.clone()))
                        }
                        Some(j) if j.address.starts_with(GITHUB) => {
                            others::open(&j.address);
                            None
                        }
                        _ => None,
                    },
                    _ => None,
                };
                if let Some(next) = next {
                    self.go_inside(next);
                } else if l.talk().is_some() {
                    l.open = true;
                    self.glides.talk = Glide::resting(0.0);
                    self.arrive_inside();
                } else if let Some((job, None)) = l.steps.get(i).copied() {
                    match l.jobs.iter().position(|j| *j == job) {
                        Some(open) => _ = l.jobs.remove(open),
                        None => l.jobs.push(job),
                    }
                    l.list_steps();
                } else if let Some(file) = l.leaves.get(i).and_then(|l| l.file) {
                    l.look_at(file);
                    l.open = true;
                    self.glides.code = Glide::resting(0.0);
                    self.fit_code();
                }
            }
            _ => return false,
        }
        true
    }

    /// The page has more or less room, but it's still the same.
    fn arrive_after_fold(&mut self) {
        self.fit_code();
        self.view_since = Instant::now();
        if let Some(k) = &mut self.keys {
            k.at = None;
        }
    }

    /// Shows a made-up change, to see what the settings do to it.
    pub(super) fn show_example(&mut self) {
        let there = self.hub.levels.last().is_some_and(|l| l.code.is_some());
        if there || !self.settings.inside {
            return;
        }
        let file = |name: &str, fate, patch: &str, lines| File {
            name: name.into(),
            fate,
            patch: patch.into(),
            lines,
            ..File::default()
        };
        let files = vec![
            file("src/tide.rs", Default::default(), EXAMPLE, (4, 2)),
            file("src/moon.rs", island::diff::Fate::Added, "@@ -0,0 +1 @@\n+mod height;", (1, 0)),
        ];
        let title = say("An example").into_owned();
        let change = Change { title, lines: (5, 2), files, ..Change::default() };
        let goal = Goal::Commit { repo: String::new(), id: String::new() };
        let mut level = Level::new(goal, String::new(), Person::default(), 0, String::new());
        level.settle(Some(Arc::new(Found::Change(change))));
        level.open = true;
        self.hub.levels = vec![level];
        self.arrive_inside();
    }

    pub(super) fn inside_face(&self) -> Option<InsideFace> {
        let hub = &self.hub;
        let l = hub.levels.last().or(hub.left.as_ref())?;
        let (size, now) = (self.size_of(l), unix() as i64);
        let first = l.from.min(l.long(size.large).saturating_sub(size.rows));
        let part = |from: f32, fits: f32, long: f32| {
            (long > fits).then(|| (from / long, (from + fits) / long))
        };
        let change = l.change();
        let when = if l.at > 0 { say(&ago(now - l.at)).into_owned() } else { String::new() };
        let files = change.map(|c| count(c.files.iter().filter(|f| !f.words).count(), c.more));
        let repo = l.goal.repo().unwrap_or_default();
        let repo = repo.split('/').next_back().unwrap_or_default();

        let is_beside = size.panel == Panel::Open && l.talk().is_some();
        let ((what, label), title, about) = match &l.goal {
            // the pull request itself is next to it
            Goal::Pull { .. } if is_beside => {
                let commits = match l.talk().map_or(0, |t| t.many) {
                    1 => say("1 commit").into_owned(),
                    n => say(&format!("{n} commits")).into_owned(),
                };
                let files = l.talk().map(|t| count(t.files, false)).unwrap_or_default();
                let title = say("What changed").into_owned();
                (Default::default(), title, vec![commits, files])
            }
            Goal::Files { .. } => {
                let title = say("All changes").into_owned();
                (hub.what(l), title, vec![files.unwrap_or_default(), repo.into()])
            }
            Goal::Commit { .. } => {
                let about = vec![l.by.name.clone(), when, files.unwrap_or_default(), repo.into()];
                (hub.what(l), l.title.clone(), about)
            }
            Goal::Pull { .. } => (hub.what(l), l.title.clone(), vec![repo.into(), when]),
            Goal::Branch { .. } => {
                let about = vec![say("Latest commits").into_owned(), repo.into()];
                (hub.what(l), l.title.clone(), about)
            }
            Goal::Runs(all) => {
                let about = match all.len() {
                    1 => repo.to_owned(),
                    _ => say("All your repositories").into_owned(),
                };
                (Default::default(), l.title.clone(), vec![about])
            }
            Goal::Run { .. } => {
                let Some(Found::Run(run, _)) = l.found() else {
                    return Some(self.empty_face(l, size));
                };
                let took = run.took.map(lasted).unwrap_or_default();
                (hub.what(l), l.title.clone(), vec![run.about.clone(), took, when])
            }
            Goal::Checks { .. } => (hub.what(l), l.title.clone(), vec![repo.into()]),
            Goal::Person(_) => {
                let name = match l.found() {
                    Some(Found::Person(p)) => p.name.clone(),
                    _ => l.title.clone(),
                };
                (Default::default(), name, Vec::new())
            }
        };
        let about = match size.inner {
            // which one it is has to be clear without its list
            Inner::Code if !size.large => l.file().map(called).unwrap_or_default(),
            Inner::Words => say("Description").into_owned(),
            _ => {
                let all: Vec<_> = about.into_iter().filter(|p| !p.is_empty()).collect();
                all.join(" · ")
            }
        };

        let commit = |c: &Commit, from: Option<u64>| CommitFace {
            by: hub.emblem(&c.by.picture),
            name: c.by.name.clone(),
            run: c.checks.run,
            words: c.words.clone(),
            about: format!("{} · {}", c.short(), c.by.name),
            when: ago(now - c.at),
            pull: from.is_some(),
            foot: from.map(|n| format!("#{n}")).unwrap_or_default(),
            ..CommitFace::default()
        };
        let own = |what, words: &str, about, lines| CommitFace {
            what,
            words: say(words).into_owned(),
            about,
            lines,
            ..CommitFace::default()
        };
        let rows: Vec<_> = match l.found() {
            Some(Found::Commits(all)) => {
                all.iter().skip(first).take(size.rows).map(|c| commit(c, c.pull)).collect()
            }
            Some(Found::Pull(t)) if size.inner == Inner::Commits => {
                let said = match t.said {
                    0 => say("Nobody said anything yet"),
                    1 => say("1 comment"),
                    n => say(&format!("{n} comments")).into_owned().into(),
                };
                let words = (!size.large)
                    .then(|| own(What::Words, "Description", said.into_owned(), (0, 0)));
                let all = own(What::Changes, "All changes", count(t.files, false), t.lines);
                let commits = t.commits.iter().map(|c| commit(c, None));
                let all = words.into_iter().chain([all]).chain(commits);
                all.skip(first).take(size.rows).collect()
            }
            Some(Found::Runs(all)) => {
                let run = |j: &Job| CommitFace {
                    what: What::Actions,
                    run: j.run,
                    idle: !j.idle.is_empty(),
                    words: j.name.clone(),
                    about: j.about.clone(),
                    when: if j.at > 0 { ago(now - j.at) } else { String::new() },
                    foot: took(j),
                    ..CommitFace::default()
                };
                all.iter().skip(first).take(size.rows).map(run).collect()
            }
            _ => Vec::new(),
        };
        let steps = match l.found() {
            Some(Found::Run(_, jobs)) => {
                let one = |(job, step): &(usize, Option<usize>)| {
                    let (j, steps) = jobs.get(*job)?;
                    let it = step.map_or(Some(j), |s| steps.get(s))?;
                    Some(StepFace {
                        name: it.name.clone(),
                        run: it.run,
                        idle: !it.idle.is_empty(),
                        when: took(it),
                        open: step.is_none().then(|| l.jobs.contains(job)),
                    })
                };
                l.steps.iter().skip(first).take(size.rows).filter_map(one).collect()
            }
            _ => Vec::new(),
        };
        let person = match l.found() {
            Some(Found::Person(p)) => Some(PersonFace {
                login: p.by.name.clone(),
                about: p.about.clone(),
                counts: [p.repos, p.followers],
                since: p.since.clone(),
            }),
            _ => None,
        };
        let looks = l.code.as_ref().map(|c| c.file);
        let leaf = |leaf: &Leaf| {
            let file = leaf.file.and_then(|i| change?.files.get(i));
            LeafFace {
                deep: leaf.deep,
                name: if file.is_some_and(|f| f.words) {
                    say(&leaf.name).into_owned()
                } else {
                    leaf.name.clone()
                },
                fate: file.map(|f| f.fate),
                lines: file.map_or((0, 0), |f| f.lines),
                on: size.both() && leaf.file.is_some() && leaf.file == looks,
            }
        };
        let leaves = match size.inner {
            Inner::Files => l.leaves.iter().skip(first).take(size.rows).map(leaf).collect(),
            _ => Vec::new(),
        };
        let sheet = size.lines().and_then(|(_, fits)| Some((l.code.as_ref()?, l.file()?, fits)));
        let sheet = sheet.map(|(c, file, fits)| {
            let from = self.glides.code.now().clamp(0.0, c.cuts.len().max(1) as f32 - 1.0);
            let all = c.cuts.iter().skip(from as usize).take(fits + 1);
            let (_, folders) = file.split();
            CodeFace {
                name: called(file),
                folders: folders.into(),
                lines: file.lines,
                rows: all.map(|cut| CodeRow::of(&c.rows, cut, self.settings.syntax)).collect(),
                gone: from.fract(),
                digits: c.digits,
                at: part(from, fits as f32, c.cuts.len() as f32),
                empty: file.empty,
            }
        });
        Some(InsideFace {
            title,
            what,
            label,
            about,
            lines: match size.inner {
                Inner::Code if !size.large => l.file().map_or((0, 0), |f| f.lines),
                _ if is_beside => (0, 0),
                _ => change.map(|c| c.lines).or(l.talk().map(|t| t.lines)).unwrap_or_default(),
            },
            checks: l.checks(),
            rows,
            leaves,
            steps,
            at: match size.inner {
                Inner::Commits | Inner::Files | Inner::Steps => {
                    part(first as f32, size.rows as f32, l.long(size.large) as f32)
                }
                _ => None,
            },
            sheet,
            person,
            acts: match size.acts {
                0 => Vec::new(),
                _ => self
                    .acts_of(l)
                    .iter()
                    .map(|a| (words(a, self.stage(a)), self.stage(a)))
                    .collect(),
            },
            ..self.empty_face(l, size)
        })
    }

    /// What's the same whatever there is to see.
    fn empty_face(&self, l: &Level, size: Inside) -> InsideFace {
        let (hub, fold) = (&self.hub, self.glides.fold.now());
        let is_there = size.inner == Inner::Words || size.panel != Panel::None && fold < 1.0;
        let pull = hub.pull();
        let is_actions = matches!(l.goal, Goal::Runs(_) | Goal::Run { .. } | Goal::Checks { .. });
        InsideFace {
            size,
            by: hub.emblem(&l.by.picture),
            name: l.by.name.clone(),
            title: l.title.clone(),
            pull: pull.map(|p| hub.what(p)).unwrap_or_default(),
            fold,
            talk: pull.filter(|_| is_there).and_then(|p| self.talk_face(p, size)),
            dye: self.settings.dye,
            beside: self.settings.beside,
            empty: match (&l.found, is_actions) {
                (None, _) => ["Asking GitHub …", "It takes a moment"],
                (Some(None), true) => {
                    ["Nothing came back", "The island may not be allowed to see Actions here"]
                }
                (Some(None), _) => {
                    ["Nothing came back", "It may be too large, or there’s no internet"]
                }
                (_, true) => ["Nothing in here", "Actions didn’t run yet"],
                _ => ["Nothing in here", "No files changed"],
            },
            ..InsideFace::default()
        }
    }

    /// As much of what was said as is in sight.
    fn talk_face(&self, l: &Level, size: Inside) -> Option<TalkFace> {
        let (t, said, now) = (l.talk()?, l.said.as_ref()?, unix() as i64);
        let area = size.talk().unwrap_or(Inside::TALK);
        let (from, high) = (self.glides.talk.now(), area.bottom - area.top);
        let first = said.tops.partition_point(|top| *top <= from).saturating_sub(1);
        let last = said.tops.partition_point(|top| *top < from + high);
        let block = |i: usize| {
            let (b, top) = (t.blocks.get(i)?, *said.tops.get(i)?);
            let end = said.tops.get(i + 1).copied().unwrap_or(said.high);
            let more = t.blocks.get(i + 1).map_or(0.0, |next| next.shape.below(b.shape));
            Some(BlockFace {
                block: b.clone(),
                top: top - from,
                high: end - more - top,
                by: self.hub.emblem(&b.by.picture),
                when: if b.at > 0 { say(&ago(now - b.at)).into_owned() } else { String::new() },
            })
        };
        Some(TalkFace {
            blocks: (first..last).filter_map(block).collect(),
            at: (said.high > high).then(|| (from / said.high, (from + high) / said.high)),
        })
    }
}

fn words(act: &Act, stage: Stage) -> &'static str {
    match stage {
        Stage::Usual => act.name(),
        Stage::Sure => act.sure().unwrap_or(act.name()),
        Stage::Busy => "One moment …",
        Stage::No => "GitHub said no",
    }
}

fn count(files: usize, more: bool) -> String {
    match (files, more) {
        (1, false) => say("1 file").into_owned(),
        (n, false) => say(&format!("{n} files")).into_owned(),
        (n, true) => say(&format!("{n}+ files")).into_owned(),
    }
}

/// How long it took, or why it didn't do anything.
fn took(j: &Job) -> String {
    match j.idle {
        "" => j.took.map(lasted).unwrap_or_default(),
        idle => say(idle).into_owned(),
    }
}

/// What the island calls a file, which is only in its language if it's no real one.
fn called(f: &File) -> String {
    if f.words { say(&f.name).into_owned() } else { f.split().0.into() }
}

impl Hub {
    /// The pull request someone is in, also while they look at one of its commits.
    fn pull(&self) -> Option<&Level> {
        let left = self.left.as_ref().filter(|_| self.levels.is_empty());
        self.levels.iter().chain(left).find(|l| l.talk().is_some())
    }

    fn panel(&self) -> Panel {
        match self.pull() {
            None => Panel::None,
            Some(_) if self.folded => Panel::Folded,
            Some(_) => Panel::Open,
        }
    }

    /// The repositories whose Actions are asked for: the one that's looked at, or all.
    fn acts(&self, wide: bool) -> Vec<String> {
        let all = self.answer.repos.iter().map(|r| r.name.clone());
        match self.side().filter(|_| wide || self.is_one()) {
            Some(one) => vec![one.name.clone()],
            None => all.take(places::Hub::REPOS).collect(),
        }
    }

    /// What something is, and what to call it.
    fn what(&self, l: &Level) -> (What, String) {
        let pull = self.levels.iter().find_map(|l| match l.goal {
            Goal::Pull { number, .. } => Some(number),
            _ => None,
        });
        let ours = |words: String| say(&words).into_owned();
        let commit = |id: &str, came: Option<u64>| {
            let id = short(id);
            match (pull, came) {
                _ if id.is_empty() => Default::default(),
                (Some(n), _) => (What::Commit, ours(format!("Commit {id} in #{n}"))),
                (_, Some(n)) => (What::Commit, ours(format!("Commit {id} from #{n}"))),
                _ => (What::Commit, ours(format!("Commit {id}"))),
            }
        };
        match &l.goal {
            Goal::Pull { number, .. } | Goal::Files { number, .. } => {
                let talk = l.talk().or_else(|| self.pull()?.talk());
                let Some(t) = talk else {
                    return (What::Pull(None, false), ours(format!("Pull request #{number}")));
                };
                let is = match t.stand {
                    Stand::Merged => "Merged",
                    Stand::Closed => "Closed",
                    Stand::Open if t.draft => "Draft",
                    Stand::Open => "Open",
                };
                let words = ours(format!("{is} pull request #{number}"));
                (What::Pull(Some(t.stand), t.draft), words)
            }
            Goal::Commit { id, .. } => commit(id, l.change().and_then(|c| c.pull)),
            // those of whatever they were opened from
            Goal::Checks { id, .. } => {
                let is = |l: &&Level| matches!(l.goal, Goal::Commit { .. } | Goal::Pull { .. });
                let before = self.levels.iter().rev().find(is);
                before.map_or_else(|| commit(id, None), |b| self.what(b))
            }
            Goal::Branch { .. } => (What::Branch, ours("Branch".into())),
            Goal::Run { .. } => match l.found() {
                Some(Found::Run(run, _)) => {
                    (What::Actions, ours(format!("Run #{} of Actions", run.number)))
                }
                _ => (What::Actions, ours("Actions".into())),
            },
            Goal::Runs(_) | Goal::Person(_) => Default::default(),
        }
    }

    /// The repository all of it is in.
    pub(super) fn home(&self) -> Option<&str> {
        self.levels.iter().rev().find_map(|l| l.goal.repo())
    }
}
