//! What a coding agent did since you wrote to it, for the page of its chat.
//! It's only kept while the chat is on the island, and never written down.

use std::borrow::Cow;

use crate::lang::{say, say_with};
use crate::offer::Offer;
use crate::song::clock;
use crate::talk::clean;

/// What a step is about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    Run,
    Read,
    Look,
    Change,
    Web,
    Helper,
    Plan,
    #[default]
    Other,
}

impl Kind {
    const ALL: [(Self, &str); 8] = [
        (Self::Run, "run"),
        (Self::Read, "read"),
        (Self::Look, "look"),
        (Self::Change, "change"),
        (Self::Web, "web"),
        (Self::Helper, "helper"),
        (Self::Plan, "plan"),
        (Self::Other, "other"),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|(k, _)| *k == self).map_or("other", |(_, n)| n)
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| *n == name).map(|(k, _)| *k)
    }
}

/// How far one thing on its plan is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stand {
    #[default]
    Open,
    Busy,
    Done,
}

impl Stand {
    const ALL: [(Self, &str); 3] =
        [(Self::Open, "pending"), (Self::Busy, "in_progress"), (Self::Done, "completed")];

    fn name(self) -> &'static str {
        Self::ALL.iter().find(|(s, _)| *s == self).map_or("", |(_, n)| n)
    }

    /// As Claude and Codex call it.
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| *n == name).map(|(s, _)| *s)
    }
}

/// What changed about its plan, counted from 1. With nothing in it, it's on to the next one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Moves {
    pub done: Vec<usize>,
    pub start: Option<usize>,
}

/// A file it changed, with how many lines came and went.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub path: String,
    pub added: u32,
    pub removed: u32,
}

impl Change {
    /// Its name with the folder it's in.
    pub fn name(&self) -> String {
        let mut parts: Vec<_> = self.path.rsplit(['/', '\\']).take(2).collect();
        parts.retain(|p| !p.is_empty() && !p.ends_with(':'));
        parts.reverse();
        parts.join("/")
    }
}

/// What one hook adds to what's known of a turn. Whatever is empty stays as it was.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Detail {
    /// What you wrote.
    pub asked: String,
    /// What it wrote back, or wants to know.
    pub answer: String,
    pub step: Option<Kind>,
    /// The step didn't work.
    pub failed: bool,
    /// It's over already, and wasn't told of before.
    pub past: bool,
    pub files: Vec<Change>,
    /// Its whole plan, or only what changed about it.
    pub plan: Vec<(Stand, String)>,
    pub moves: Option<Moves>,
    /// What it's busy with on the plan is done when the turn is.
    pub ends: bool,
    pub model: String,
    /// How much it may do by itself, in a word or two.
    pub manner: String,
    /// How many of its programs and helpers still run.
    pub runs: u32,
}

/// What a message can hold of each, in letters.
const ASKED: usize = 300;
const ANSWER: usize = 1500;
const WORD: usize = 40;
const FILES: usize = 24;
const PLANNED: usize = 24;
const POINT: usize = 120;

impl Detail {
    pub fn lines(&self) -> Vec<(&'static str, String)> {
        #[rustfmt::skip]
        let Self { asked, answer, step, failed, past, files, plan, moves, ends, model, manner, runs } = self;
        let yes = |on: bool| if on { "yes".into() } else { String::new() };
        let mut list = vec![
            ("asked", asked.clone()),
            ("model", model.clone()),
            ("manner", manner.clone()),
            ("step", step.map_or("", Kind::name).into()),
            ("failed", yes(*failed)),
            ("past", yes(*past)),
            ("ends", yes(*ends)),
            ("runs", if *runs > 0 { runs.to_string() } else { String::new() }),
        ];
        list.extend(answer.lines().map(|l| ("answer", l.to_owned())));
        let change = |f: &Change| format!("{} {} {}", f.added, f.removed, f.path);
        list.extend(files.iter().map(|f| ("changes", change(f))));
        list.extend(plan.iter().map(|(s, words)| ("plan", format!("{} {words}", s.name()))));
        if let Some(m) = moves {
            list.push(("moves", yes(true)));
            list.extend(m.done.iter().map(|i| ("done", i.to_string())));
            list.extend(m.start.map(|i| ("start", i.to_string())));
        }
        list.retain(|(_, v)| !v.is_empty());
        list
    }

    /// `all` finds the values of a name.
    pub fn read(all: impl Fn(&str) -> Vec<String>) -> Self {
        let one = |name: &str| all(name).into_iter().next().unwrap_or_default();
        let number = |name: &str| one(name).parse().unwrap_or(0).min(99_999);
        let change = |line: String| {
            let mut parts = line.splitn(3, ' ');
            let mut count = || Some(parts.next()?.parse().unwrap_or(0).min(99_999));
            let (added, removed) = (count()?, count()?);
            Some(Change { path: clean(parts.next()?, 200), added, removed })
        };
        let point = |line: String| {
            let (stand, words) = line.split_once(' ')?;
            Some((Stand::named(stand)?, clean(words, POINT)))
        };
        let place = |i: String| i.parse().ok();
        let moves = Moves {
            done: all("done").into_iter().filter_map(place).take(PLANNED).collect(),
            start: place(one("start")),
        };
        Self {
            asked: clean(&one("asked"), ASKED),
            answer: tidy(&all("answer").join("\n")),
            step: Kind::named(&one("step")),
            failed: one("failed") == "yes",
            past: one("past") == "yes",
            files: all("changes").into_iter().filter_map(change).take(FILES).collect(),
            plan: all("plan").into_iter().filter_map(point).take(PLANNED).collect(),
            moves: (one("moves") == "yes").then_some(moves),
            ends: one("ends") == "yes",
            model: clean(&one("model"), WORD),
            manner: clean(&one("manner"), WORD),
            runs: number("runs"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Step {
    kind: Kind,
    words: String,
    at: f64,
    failed: bool,
    past: bool,
}

/// How many of the last steps are remembered, and how many show.
const KEPT: usize = 24;
pub const STEPS: usize = 3;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn {
    asked: String,
    answer: String,
    steps: Vec<Step>,
    count: u32,
    failed: u32,
    files: Vec<Change>,
    plan: Vec<(Stand, String)>,
    ends: bool,
    model: String,
    manner: String,
    runs: u32,
    pub offer: Option<Offer>,
}

impl Turn {
    /// You wrote something again.
    pub fn begin(&mut self) {
        let (model, manner) = (std::mem::take(&mut self.model), std::mem::take(&mut self.manner));
        *self = Self { model, manner, ..Self::default() };
    }

    /// `words` say what the step does.
    pub fn hear(&mut self, words: &str, d: Detail, now: f64) {
        let set = |old: &mut String, new: String| {
            if !new.is_empty() {
                *old = new;
            }
        };
        self.failed += d.failed as u32;
        if d.failed && !d.past {
            if let Some(s) = self.steps.iter_mut().rev().find(|s| s.words == words) {
                s.failed = true;
            }
        } else if let Some(kind) = d.step {
            // it goes on, so what it wanted to know is settled
            self.answer.clear();
            self.offer = None;
            self.count += 1;
            let (failed, past) = (d.failed, d.past);
            self.steps.push(Step { kind, words: words.into(), at: now, failed, past });
            if self.steps.len() > KEPT {
                self.steps.remove(0);
            }
            for f in d.files {
                match self.files.iter_mut().find(|have| have.path == f.path) {
                    Some(have) => {
                        have.added += f.added;
                        have.removed += f.removed;
                    }
                    None => self.files.push(f),
                }
            }
            if !d.plan.is_empty() {
                (self.plan, self.ends) = (d.plan, d.ends);
            }
            if let Some(m) = d.moves {
                self.go_on(m);
            }
        }
        if !d.answer.is_empty() {
            self.offer = None;
        }
        set(&mut self.asked, d.asked);
        set(&mut self.answer, d.answer);
        set(&mut self.model, d.model);
        set(&mut self.manner, d.manner);
        self.runs = d.runs;
    }

    fn go_on(&mut self, m: Moves) {
        let find = |plan: &[(Stand, String)], s| plan.iter().position(|(o, _)| *o == s);
        let (done, start) = if m == Moves::default() {
            let done = find(&self.plan, Stand::Busy);
            (done.into_iter().collect(), find(&self.plan, Stand::Open))
        } else {
            let from_0 = |i: usize| i.checked_sub(1);
            (m.done.into_iter().filter_map(from_0).collect::<Vec<_>>(), m.start.and_then(from_0))
        };
        let done = done.into_iter().map(|i| (i, Stand::Done));
        for (i, stand) in done.chain(start.map(|i| (i, Stand::Busy))) {
            if let Some(p) = self.plan.get_mut(i) {
                p.0 = stand;
            }
        }
    }

    /// The same for what goes on beside it, which doesn't settle anything.
    pub fn hear_aside(&mut self, words: &str, d: Detail, now: f64) {
        let (answer, runs) = (std::mem::take(&mut self.answer), self.runs);
        let offer = self.offer.take();
        self.hear(words, d, now);
        (self.answer, self.runs, self.offer) = (answer, runs, offer);
    }

    /// It went well, so what it was still busy with is done as well.
    pub fn finish(&mut self) {
        if self.ends {
            let busy = self.plan.iter_mut().filter(|(s, _)| *s == Stand::Busy);
            busy.for_each(|(s, _)| *s = Stand::Done);
        }
    }

    /// `took` is how long the turn has been going, or was. There's only room for all of it
    /// if it's `large`.
    pub fn face(&self, took: f64, now: f64, over: bool, said: bool, large: bool) -> TurnFace {
        let last = |f: &Change| f.path.rsplit(['/', '\\']).next().unwrap_or_default().to_owned();
        let mut names: Vec<_> = self.files.iter().rev().take(3).map(last).collect();
        if self.files.len() > 3 {
            names.truncate(2);
            names.push(say(&format!("{} more", self.files.len() - 2)).into_owned());
        }
        let answer = if said { self.answer.clone() } else { String::new() };
        let shown = match large {
            true => KEPT,
            false if answer.is_empty() => STEPS,
            false => 0,
        };
        let steps = self.steps.iter().rev().take(shown);
        let steps = steps.enumerate().map(|(i, s)| StepFace {
            kind: s.kind,
            words: s.words.clone(),
            // how long the one that's going on has taken
            text: if i == 0 && !over && !s.past {
                clock((now - s.at).max(0.0).floor() as f32)
            } else {
                String::new()
            },
            failed: s.failed,
        });
        // first, as the end is what's cut off
        let runs =
            if self.runs > 0 { format!("{} still running", self.runs) } else { String::new() };
        let mut about = vec![runs, self.model.clone(), self.manner.clone()];
        about.retain(|a| !a.is_empty());
        TurnFace {
            about: about.join("  ·  "),
            asked: if said { self.asked.clone() } else { String::new() },
            answer,
            steps: steps.collect(),
            files: names.join(", "),
            took: clock(took.max(0.0).floor() as f32),
            count: self.count,
            failed: self.failed,
            changed: self.files.len() as u32,
            added: self.files.iter().map(|f| f.added).sum(),
            removed: self.files.iter().map(|f| f.removed).sum(),
            changes: self.files.iter().rev().filter(|_| large).cloned().collect(),
            plan: if large && said { self.plan.clone() } else { Vec::new() },
            offer: self.offer.clone().filter(|_| said && over),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepFace {
    pub kind: Kind,
    pub words: String,
    pub text: String,
    pub failed: bool,
}

/// What the page of a chat shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TurnFace {
    /// Its model, and what it may do.
    pub about: String,
    pub asked: String,
    pub answer: String,
    /// The last one first.
    pub steps: Vec<StepFace>,
    pub files: String,
    pub took: String,
    pub count: u32,
    pub failed: u32,
    pub changed: u32,
    pub added: u32,
    pub removed: u32,
    /// Each file, the last one first.
    pub changes: Vec<Change>,
    pub plan: Vec<(Stand, String)>,
    pub offer: Option<Offer>,
}

/// What you typed of a prompt. The apps put blocks of their own in it, such as
/// `<system-reminder>`, or write all of it when a check failed.
pub fn typed(prompt: &str) -> String {
    if prompt.trim_start().starts_with("[SYSTEM NOTIFICATION") {
        return String::new();
    }
    let yours = without(prompt, |name| name.contains('-'));
    // your own words say more than what you pasted beside them
    let typed = without(&yours, |name| name == PASTED);
    if !typed.trim().is_empty() {
        return typed;
    }
    let tag = |l: &str| l.trim().trim_start_matches(['<', '/']).starts_with(PASTED);
    yours.lines().filter(|l| !tag(l)).collect::<Vec<_>>().join("\n")
}

const PASTED: &str = "pasted_content";

/// The text without the blocks that are called so. They begin on a line of their own, or
/// right after another one.
fn without(text: &str, called: impl Fn(&str) -> bool) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while !rest.is_empty() {
        if let Some(after) = past_block(rest, &called) {
            rest = after;
            continue;
        }
        let line = rest.find('\n').map_or(rest.len(), |i| i + 1);
        out += &rest[..line];
        rest = &rest[line..];
    }
    out
}

/// What comes after the block that this begins with.
fn past_block(text: &str, called: impl Fn(&str) -> bool) -> Option<&str> {
    let inner = text.trim_start().strip_prefix('<')?;
    let letter = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
    let name = &inner[..inner.find(|c| !letter(c))?];
    if !called(name) {
        return None;
    }
    let end = format!("</{name}");
    let ends = inner.match_indices(&end).find_map(|(i, _)| {
        let rest = &inner[i + end.len()..];
        rest.starts_with(['>', ' ']).then(|| rest.split_once('>').map_or("", |(_, r)| r))
    });
    // those of the apps can be cut off, but anything else that isn't closed is yours
    let theirs = ["-event", "-notification", "-reminder"].iter().any(|e| name.ends_with(e));
    ends.or(theirs.then_some(""))
}

/// Text with the marks of Markdown taken out, on one line.
pub fn plain(text: &str) -> String {
    clean(&bare(text).join(" "), ANSWER)
}

/// The same with its paragraphs and points on lines of their own.
pub fn lined(text: &str) -> String {
    tidy(&bare(text).join("\n"))
}

/// Without empty lines, or anything that can't be seen.
fn tidy(text: &str) -> String {
    let lines = text.lines().map(|l| clean(l, ANSWER)).filter(|l| !l.is_empty());
    let text = lines.collect::<Vec<_>>().join("\n");
    if text.chars().count() <= ANSWER {
        return text;
    }
    text.chars().take(ANSWER - 1).chain(['…']).collect()
}

fn bare(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    // more than what's shown needn't be looked at
    for line in text.lines().take(80) {
        let line = line.trim();
        let ruled = line.starts_with("```") || line.chars().all(|c| "-*_|: ".contains(c));
        if line.is_empty() || ruled {
            continue;
        }
        let row = line.strip_prefix('|').and_then(|l| l.strip_suffix('|'));
        let row = row.map(|r| r.split('|').map(str::trim).collect::<Vec<_>>().join(" · "));
        let line = row.as_deref().unwrap_or(line);
        let rest = line.trim_start_matches('#').trim_start_matches("> ").trim_start();
        let point = ["- ", "* ", "+ "].iter().find_map(|p| rest.strip_prefix(p));
        let rest = point.map_or_else(|| rest.to_owned(), |r| format!("• {r}"));
        let bare = rest.replace("**", "").replace("__", "").replace('`', "");
        out.push(unlinked(&bare));
    }
    out
}

/// `[words](address)` is only `words`.
fn unlinked(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once('[') {
        out += before;
        let link = after.split_once("](").and_then(|(words, more)| {
            let (_, end) = more.split_once(')')?;
            (!words.contains(['[', ']'])).then_some((words, end))
        });
        match link {
            Some((words, end)) => {
                out += words;
                rest = end;
            }
            None => {
                out.push('[');
                rest = after;
            }
        }
    }
    out + rest
}

/// How everything begins that the island says of a chat by itself, before a name or a command.
const OURS: [&str; 15] = [
    "Needs your OK: ",
    "Running ",
    "Reading ",
    "Looking for ",
    "Editing ",
    "Opening ",
    "Searching for ",
    "Using ",
    "Ran ",
    "Read ",
    "Looked for ",
    "Edited ",
    "Opened ",
    "Searched for ",
    "Used ",
];
/// And all it says without one.
const WHOLE: [&str; 7] = [
    "Running a command",
    "Looking for tools",
    "Sending out a helper",
    "Making a plan",
    "Ran a command",
    "Sent out a helper",
    "Made a plan",
];

/// What a chat is doing, in the language of the island. What the chat calls it stays as it is,
/// and so does the name of what it does that with.
pub fn told(words: &str) -> Cow<'_, str> {
    if WHOLE.contains(&words) {
        return say(words);
    }
    let Some((ours, theirs)) =
        OURS.iter().find_map(|o| words.strip_prefix(o).map(|theirs| (*o, theirs)))
    else {
        return Cow::Borrowed(words);
    };
    match ours {
        "Needs your OK: " => format!("{}: {}", say("Needs your OK"), told(theirs)).into(),
        // Claude also describes its own commands like that, such as `Read the config`
        "Read " if theirs.contains(' ') => Cow::Borrowed(words),
        _ => say_with(&format!("{ours}{{}}"), theirs).into(),
    }
}

/// `claude-opus-4-8` is Opus 4.8.
pub fn model(id: &str) -> String {
    let id = id.split('[').next().unwrap_or_default();
    let Some((_, own)) = id.split_once("claude-") else {
        return match id.strip_prefix("gpt-") {
            Some(rest) => clean(&format!("GPT-{rest}"), WORD),
            None => clean(id, WORD),
        };
    };
    let (mut words, mut numbers) = (Vec::new(), Vec::new());
    for p in own.split('-') {
        if p.len() <= 2 && p.bytes().all(|b| b.is_ascii_digit()) && !p.is_empty() {
            numbers.push(p);
        } else if p.bytes().all(|b| b.is_ascii_lowercase()) && !p.is_empty() {
            words.push(p[..1].to_uppercase() + &p[1..]);
        }
    }
    let all = [words.join(" "), numbers.join(".")];
    clean(&all.join(" "), WORD)
}

/// How many lines come and go when `old` becomes `new`.
pub fn changed(old: &str, new: &str) -> (u32, u32) {
    let (old, new): (Vec<_>, Vec<_>) = (old.lines().collect(), new.lines().collect());
    let same = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
    let (old, new) = (&old[same..], &new[same..]);
    let same = old.iter().rev().zip(new.iter().rev()).take_while(|(a, b)| a == b).count();
    ((new.len() - same) as u32, (old.len() - same) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(kind: Kind) -> Detail {
        Detail { step: Some(kind), ..Detail::default() }
    }

    #[test]
    fn a_turn_adds_up() {
        let mut t = Turn::default();
        t.hear(
            "",
            Detail { asked: "Fix it".into(), model: "Opus 4.8".into(), ..Detail::default() },
            0.0,
        );
        t.hear("Runs npm test", step(Kind::Run), 1.0);
        t.hear("Runs npm test", Detail { failed: true, ..step(Kind::Run) }, 4.0);
        for f in ["a/cart.ts", "a/cart.ts", "b/api.ts"] {
            let files = vec![Change { path: f.into(), added: 3, removed: 1 }];
            let d = Detail { files, ..step(Kind::Change) };
            t.hear("Changes it", d, 5.0);
        }
        let big = t.face(9.0, 9.0, false, true, true);
        let each: Vec<_> = big.changes.iter().map(|c| (c.name(), c.added, c.removed)).collect();
        assert_eq!(each, [("b/api.ts".into(), 3, 1), ("a/cart.ts".into(), 6, 2)]);
        assert_eq!(big.steps.len(), 4);
        let f = t.face(9.0, 9.0, false, true, false);
        assert_eq!((f.count, f.failed, f.changed, f.added, f.removed), (4, 1, 2, 9, 3));
        assert_eq!((f.took.as_str(), f.files.as_str()), ("0:09", "api.ts, cart.ts"));
        assert_eq!((f.steps.len(), f.steps[0].text.as_str()), (STEPS, "0:04"));
        assert_eq!((f.asked.as_str(), f.about.as_str()), ("Fix it", "Opus 4.8"));
        // the answer takes the place of the steps, if anyone may see it
        t.hear("", Detail { answer: "Done.".into(), runs: 1, ..Detail::default() }, 10.0);
        let face = |said| t.face(9.0, 9.0, true, said, false);
        let (f, quiet) = (face(true), face(false));
        assert_eq!((f.answer.as_str(), f.steps.len()), ("Done.", 0));
        assert!(f.about.starts_with("1 still running"));
        assert_eq!((quiet.asked, quiet.answer, quiet.steps.len()), ("".into(), "".into(), STEPS));
        // and the next turn starts from nothing, with the same model
        t.begin();
        let f = t.face(0.0, 11.0, false, true, false);
        assert_eq!((f.count, f.asked.as_str(), f.about.as_str()), (0, "", "Opus 4.8"));
    }

    #[test]
    fn a_failed_step_is_marked() {
        let mut t = Turn::default();
        t.hear("Runs a", step(Kind::Run), 0.0);
        t.hear("Runs b", step(Kind::Run), 0.0);
        t.hear("Runs a", Detail { failed: true, ..step(Kind::Run) }, 1.0);
        let f = t.face(1.0, 1.0, false, true, false);
        let marks: Vec<_> = f.steps.iter().map(|s| s.failed).collect();
        assert_eq!(marks, [false, true]);
    }

    #[test]
    fn what_is_over_has_no_clock() {
        let mut t = Turn::default();
        let past = |failed| Detail { past: true, failed, ..step(Kind::Run) };
        t.hear("Ran a", past(true), 0.0);
        t.hear("Ran b", past(false), 1.0);
        let face = t.face(5.0, 5.0, false, true, false);
        let steps: Vec<_> = face.steps.iter().map(|s| (&*s.words, &*s.text, s.failed)).collect();
        assert_eq!(steps, [("Ran b", "", false), ("Ran a", "", true)]);
        assert_eq!((face.count, face.failed), (2, 1));
    }

    #[test]
    fn many_files_are_summed_up() {
        let mut t = Turn::default();
        let files = ["a", "b", "c", "d", "e"];
        let files = files.map(|f| Change { path: f.into(), ..Change::default() }).to_vec();
        t.hear("x", Detail { files, ..step(Kind::Change) }, 0.0);
        assert_eq!(t.face(0.0, 0.0, true, true, false).files, "e, d, 3 more");
    }

    #[test]
    fn a_plan_goes_on() {
        use Stand::*;
        let mut t = Turn::default();
        let plan = ["a", "b", "c", "d"].map(|p| (if p == "a" { Busy } else { Open }, p.into()));
        t.hear("", Detail { plan: plan.to_vec(), ends: true, ..step(Kind::Plan) }, 0.0);
        let stands = |t: &Turn, large| {
            let plan = t.face(0.0, 0.0, false, true, large).plan;
            plan.iter().map(|(s, _)| *s).collect::<Vec<_>>()
        };
        let moves = |done: &[usize], start| {
            let moves = Some(Moves { done: done.to_vec(), start });
            Detail { moves, ..step(Kind::Plan) }
        };
        t.hear("", moves(&[], None), 1.0);
        assert_eq!(stands(&t, true), [Done, Busy, Open, Open]);
        assert!(stands(&t, false).is_empty());
        t.hear("", moves(&[2, 0, 9], Some(4)), 2.0);
        assert_eq!(stands(&t, true), [Done, Done, Open, Busy]);
        t.finish();
        assert_eq!(stands(&t, true), [Done, Done, Open, Done]);
        assert!(t.face(0.0, 0.0, false, false, true).plan.is_empty());
        t.begin();
        assert!(stands(&t, true).is_empty());
    }

    #[test]
    fn a_file_has_its_folder() {
        for (path, is) in
            [("C:\\shop\\src\\cart.ts", "src/cart.ts"), ("C:\\a.ts", "a.ts"), ("/a.ts", "a.ts")]
        {
            assert_eq!(Change { path: path.into(), ..Change::default() }.name(), is);
        }
    }

    #[test]
    fn details_survive_the_trip() {
        let d = Detail {
            asked: "Fix = it".into(),
            answer: "I did = it\n• one\n• two".into(),
            step: Some(Kind::Web),
            failed: true,
            past: true,
            files: vec![
                Change { path: "my shop/a.rs".into(), added: 4, removed: 2 },
                Change { path: "b.rs".into(), ..Change::default() },
            ],
            plan: vec![(Stand::Done, "Find it".into()), (Stand::Busy, "Fix = it".into())],
            moves: Some(Moves { done: vec![1, 2], start: Some(3) }),
            ends: true,
            model: "Opus 4.8".into(),
            manner: "Asks first".into(),
            runs: 1,
        };
        let onward = Detail { moves: Some(Moves::default()), ..Detail::default() };
        for d in [d, onward, Detail::default()] {
            let lines = d.lines();
            let all = |name: &str| {
                lines.iter().filter(|(n, _)| *n == name).map(|(_, v)| v.clone()).collect()
            };
            assert_eq!(Detail::read(all), d);
        }
        assert!(Kind::ALL.iter().all(|(k, n)| Kind::named(n) == Some(*k) && k.name() == *n));
    }

    #[test]
    fn markdown_becomes_plain() {
        for (text, is) in [
            (
                "## Done\n\nI fixed `cart.ts`.\n- **one**\n- two",
                "Done I fixed cart.ts. • one • two",
            ),
            ("See [the docs](https://a.b/c) [x] and a[1]", "See the docs [x] and a[1]"),
            ("```rust\nlet a = 1;\n```\n---\nok", "let a = 1; ok"),
            ("| File | Lines |\n| --- | :-: |\n| `a.rs` | 4 |", "File · Lines a.rs · 4"),
            ("", ""),
        ] {
            assert_eq!(plain(text), is);
        }
        assert!(plain(&"word ".repeat(2000)).chars().count() <= ANSWER);
        assert!(lined(&"word\n".repeat(2000)).chars().count() <= ANSWER);
        assert!(lined(&"word ".repeat(2000)).chars().count() <= ANSWER);
    }

    #[test]
    fn an_answer_keeps_its_lines() {
        let text = "## Done\n\nI fixed `cart.ts`.\n\n- **one**\n  - two\r\n\n\nAll of it.";
        assert_eq!(lined(text), "Done\nI fixed cart.ts.\n• one\n• two\nAll of it.");
    }

    #[test]
    fn only_what_you_typed_counts() {
        let reminds = "<system-reminder>\n# Rules\n\n<b>Be brief</b>\n</system-reminder>";
        for (prompt, is) in [
            ("Fix it\n\nand test it".into(), "Fix it\n\nand test it"),
            (format!("{reminds}\nFix it"), "Fix it"),
            (format!("{reminds}{reminds}Fix it"), "Fix it"),
            (format!("Fix it\n{reminds}"), "Fix it"),
            (format!("{reminds}\n<ci-monitor-event>\nIt failed\n</ci-monitor-event>"), ""),
            ("<task-notification>\n<status>done</status>\n</task-notification>".into(), ""),
            ("<ci-monitor-event>A check failed".into(), ""),
            ("[SYSTEM NOTIFICATION - NOT USER INPUT]\nIt is done".into(), ""),
            ("<command-name>/compact</command-name>\n  <command-args></command-args>".into(), ""),
            ("<pasted_content id=\"3a\">\nA log\n</pasted_content id=\"3a\">\nWhy?".into(), "Why?"),
            ("<pasted_content id=\"3a\">\nA log\n</pasted_content id=\"3a\">".into(), "A log"),
            // whatever else looks like that is yours
            ("<div> isn't closed".into(), "<div> isn't closed"),
            ("<my-button> isn't closed".into(), "<my-button> isn't closed"),
            ("What is <system-reminder>?".into(), "What is <system-reminder>?"),
            ("Is a < b-c?".into(), "Is a < b-c?"),
        ] {
            assert_eq!(typed(&prompt).trim(), is, "{prompt}");
        }
    }

    #[test]
    fn models_have_short_names() {
        for (id, is) in [
            ("claude-opus-4-8", "Opus 4.8"),
            ("claude-opus-4-6[1m]", "Opus 4.6"),
            ("claude-sonnet-4-5-20250929", "Sonnet 4.5"),
            ("claude-3-5-haiku-20241022", "Haiku 3.5"),
            ("us.anthropic.claude-opus-5-v1:0", "Opus 5"),
            ("gpt-5.1-codex", "GPT-5.1-codex"),
            ("", ""),
        ] {
            assert_eq!(model(id), is, "{id}");
        }
    }

    #[test]
    fn counts_changed_lines() {
        for (old, new, is) in [
            ("a\nb\nc", "a\nx\ny\nc", (2, 1)),
            ("", "a\nb", (2, 0)),
            ("a", "", (0, 1)),
            ("a\na", "a\na\na", (1, 0)),
            ("a", "a", (0, 0)),
        ] {
            assert_eq!(changed(old, new), is, "{old:?} to {new:?}");
        }
    }
}
