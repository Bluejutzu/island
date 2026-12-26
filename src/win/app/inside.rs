//! Commits, pull requests and people on GitHub, looked at without leaving the island.
//! One leads to the next, but never to another repository, and a person leads nowhere.

use island::change::{Change, Found, Goal, safe};
use island::diff::{Cut, File, Leaf, Row, cuts, digits, tree};
use island::github::{Person, ago};
use island::lang::say;
use island::places::{Inner, Inside, Page};

use super::super::ink::{CodeFace, CodeRow, CommitFace, InsideFace, LeafFace, PersonFace};
use super::hub::Hub;
use super::*;

const GITHUB: &str = "https://github.com/";
/// How many lines a turn of the wheel goes.
const LINES: isize = 3;
/// Commits are kept for whoever goes back and forth, but no more than so many bytes.
const ROOM: usize = 24 << 20;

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
    /// On the small island its lines have the page for themselves.
    open: bool,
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
        Self { goal, title, by, at, address, found: None, leaves, from: 0, code, open: false }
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
        if let Some(Found::Change(c)) = found.as_deref() {
            (self.title, self.by, self.at) = (c.title.clone(), c.by.clone(), c.at);
            self.leaves = tree(&c.files);
        }
        self.found = Some(found);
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
    fn long(&self) -> usize {
        match self.found() {
            Some(Found::Commits(all)) => all.len(),
            Some(Found::Change(_)) => self.leaves.len(),
            _ => 0,
        }
    }

    /// Whoever made a commit in its list, if they can be looked at.
    fn maker(&self, i: usize) -> Option<&Person> {
        let Some(Found::Commits(all)) = self.found() else { return None };
        all.get(i).map(|c| &c.by).filter(|p| has_page(p))
    }

    fn size(&self, large: bool) -> Inside {
        let inner = match self.found() {
            None => Inner::Waits,
            Some(Found::Commits(_)) => Inner::Commits,
            Some(Found::Person(_)) => Inner::Person,
            Some(Found::Change(_)) if self.open && !large => Inner::Code,
            Some(Found::Change(_)) => Inner::Files,
        };
        // a person needs no more room, and is only made larger
        let large = large && inner != Inner::Person;
        let most = Inside::most(inner, large);
        let rows = match inner {
            Inner::Code => self.code.as_ref().map_or(1, |c| c.cuts.len()).clamp(1, most),
            _ => self.long().min(most),
        };
        let from = self.from.min(self.long().saturating_sub(rows));
        let folder = |i: usize| self.leaves.get(from + i).is_some_and(|l| l.file.is_none());
        let folders = (0..rows).filter(|i| inner == Inner::Files && folder(*i));
        let faces = (0..rows).filter(|i| self.maker(from + i).is_some());
        let is_person = matches!(self.goal, Goal::Person(_));
        Inside {
            inner,
            large,
            rows,
            folders: folders.fold(0, |all, i| all | 1 << i),
            faces: faces.fold(0, |all, i| all | 1 << i),
            person: !is_person && has_page(&self.by),
            commits: self.change().is_some_and(|c| c.commits > 0),
        }
    }
}

impl App {
    /// How large the page is about what someone went into.
    pub(super) fn inside(&self) -> Option<Inside> {
        self.hub.levels.last().map(|l| l.size(self.wide))
    }

    /// Looks at something more closely, on top of what's there.
    fn go_inside(&mut self, mut level: Level) {
        self.keep_line();
        let known = self.hub.kept.iter().find(|(g, _)| *g == level.goal);
        if let Some((_, found)) = known {
            level.settle(Some(found.clone()));
        }
        self.hub.levels.push(level);
        self.arrive_inside();
    }

    /// Out of it again. Says whether there was anything to leave.
    pub(super) fn step_out(&mut self) -> bool {
        let wide = self.wide;
        match self.hub.levels.last_mut() {
            None => return false,
            Some(l) if l.open && !wide => l.open = false,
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
            if goal.stays() {
                hub.kept.retain(|(g, _)| *g != goal);
                hub.kept.push((goal.clone(), f.clone()));
                let all = |kept: &[(Goal, Arc<Found>)]| kept.iter().map(|(_, f)| f.weight()).sum();
                while hub.kept.len() > 1 && ROOM < all(&hub.kept) {
                    hub.kept.remove(0);
                }
            }
        }
        for l in hub.levels.iter_mut().filter(|l| l.goal == goal && l.found.is_none()) {
            l.settle(found.clone());
        }
        if hub.levels.last().is_some_and(|l| l.goal == goal) {
            self.arrive_inside();
        }
        self.seek();
    }

    /// Breaks the lines so they fit, whenever there's more or less room.
    pub(super) fn fit_code(&mut self) {
        let (wide, beside) = (self.wide, self.settings.beside);
        let Some(l) = self.hub.levels.last_mut() else { return };
        let is_person = matches!(l.goal, Goal::Person(_));
        let inner = if wide { Inner::Files } else { Inner::Code };
        let size = Inside { inner, large: wide, rows: 1, ..Inside::default() };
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
        let tree = size.inner == Inner::Files;
        let left = size.sheet().map_or(f32::MAX, |a| a.left + places::Hub::OUT);
        if size.inner == Inner::Code || tree && self.spot.0 >= left {
            return self.scroll_code(by * LINES);
        }
        let Some(l) = self.hub.levels.last_mut() else { return };
        let most = l.long().saturating_sub(size.rows);
        let by = if tree { by * LINES } else { by };
        l.from = l.from.min(most).saturating_add_signed(by).min(most);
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
        let most = l.long().saturating_sub(size.rows);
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
            _ => None,
        };
        level.map(|l| self.go_inside(l)).is_some()
    }

    pub(super) fn click_inside(&mut self, b: Button) -> bool {
        let View::Open(Page::Inside(size)) = self.view() else { return false };
        let Some(l) = self.hub.levels.last_mut() else { return false };
        match b {
            Button::Before => _ = self.step_out(),
            Button::Site => {
                if l.address.starts_with(GITHUB) {
                    others::open(&l.address);
                }
            }
            Button::Person | Button::Face(_) => {
                let by = match b {
                    Button::Face(i) => {
                        let from = l.from.min(l.long().saturating_sub(size.rows));
                        l.maker(from + i)
                    }
                    _ => Some(&l.by),
                };
                let Some(by) = by.cloned() else { return true };
                let address = format!("{GITHUB}{}", safe(&by.name));
                let goal = Goal::Person(by.name.clone());
                self.go_inside(Level::new(goal, by.name.clone(), by, 0, address));
            }
            Button::Commits => {
                let Goal::Pull { repo, number } = l.goal.clone() else { return true };
                let address = format!("{}/commits", l.address);
                let goal = Goal::Commits { repo, number };
                let next = Level::new(goal, l.title.clone(), l.by.clone(), l.at, address);
                self.go_inside(next);
            }
            Button::Row(i) => {
                let i = l.from.min(l.long().saturating_sub(size.rows)) + i;
                let next = match (l.found(), l.goal.repo()) {
                    (Some(Found::Commits(all)), Some(repo)) => all.get(i).map(|c| {
                        let goal = Goal::Commit { repo: repo.into(), id: c.id.clone() };
                        Level::new(goal, c.words.clone(), c.by.clone(), c.at, c.address.clone())
                    }),
                    _ => None,
                };
                if let Some(next) = next {
                    self.go_inside(next);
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
        let l = self.hub.levels.last().or(self.hub.left.as_ref())?;
        let (size, now) = (l.size(self.wide), unix() as i64);
        let first = l.from.min(l.long().saturating_sub(size.rows));
        let part = |from: f32, fits: usize, long: usize| {
            (long > fits).then(|| (from / long as f32, (from + fits as f32) / long as f32))
        };
        let repo = l.goal.repo().unwrap_or_default();
        let repo = repo.split('/').next_back().unwrap_or_default();
        let change = l.change();
        let when = if l.at > 0 { say(&ago(now - l.at)).into_owned() } else { String::new() };
        let file = change.map(|c| match (c.files.iter().filter(|f| !f.words).count(), c.more) {
            (1, false) => say("1 file").into_owned(),
            (n, false) => say(&format!("{n} files")).into_owned(),
            (n, true) => say(&format!("{n}+ files")).into_owned(),
        });
        let about = match &l.goal {
            _ if size.inner == Inner::Code => vec![l.file().map(called).unwrap_or_default()],
            Goal::Branch { .. } => vec![repo.into(), say("Latest commits").into_owned()],
            Goal::Commits { number, .. } => vec![format!("{repo} #{number}"), when],
            Goal::Commit { .. } => {
                vec![l.by.name.clone(), repo.into(), when, file.unwrap_or_default()]
            }
            Goal::Pull { number, .. } => {
                vec![l.by.name.clone(), format!("{repo} #{number}"), when, file.unwrap_or_default()]
            }
            Goal::Person(_) => Vec::new(),
        };
        let about: Vec<_> = about.into_iter().filter(|p| !p.is_empty()).collect();
        let rows = match l.found() {
            Some(Found::Commits(all)) => {
                let row = |c: &island::change::Commit| CommitFace {
                    by: self.hub.emblem(&c.by.picture),
                    name: c.by.name.clone(),
                    words: c.words.clone(),
                    when: ago(now - c.at),
                };
                all.iter().skip(first).take(size.rows).map(row).collect()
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
        let title = match l.found() {
            Some(Found::Person(p)) => p.name.clone(),
            _ => l.title.clone(),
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
                on: size.large && leaf.file.is_some() && leaf.file == looks,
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
                at: part(from, fits, c.cuts.len()),
                empty: file.empty,
            }
        });
        let commits = change.map_or(0, |c| c.commits);
        Some(InsideFace {
            size,
            by: self.hub.emblem(&l.by.picture),
            name: l.by.name.clone(),
            title,
            about: about.join(" · "),
            lines: match size.inner {
                Inner::Code => l.file().map_or((0, 0), |f| f.lines),
                _ => change.map_or((0, 0), |c| c.lines),
            },
            commits: if commits == 1 { "1 commit".into() } else { format!("{commits} commits") },
            rows,
            leaves,
            at: match size.inner {
                Inner::Commits | Inner::Files => part(first as f32, size.rows, l.long()),
                _ => None,
            },
            sheet,
            person,
            dye: self.settings.dye,
            beside: self.settings.beside,
            empty: match &l.found {
                None => ["Asking GitHub …", "It takes a moment"],
                Some(None) => ["Nothing came back", "It may be too large, or there’s no internet"],
                Some(Some(_)) => ["Nothing in here", "No files changed"],
            },
        })
    }
}

/// What the island calls a file, which is only in its language if it's no real one.
fn called(f: &File) -> String {
    if f.words { say(&f.name).into_owned() } else { f.split().0.into() }
}

impl Hub {
    /// The repository all of it is in.
    pub(super) fn home(&self) -> Option<&str> {
        self.levels.iter().rev().find_map(|l| l.goal.repo())
    }
}
