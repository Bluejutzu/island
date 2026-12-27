//! What Claude Code or Codex did since you wrote to it, for the page of its chat.
//! It's only kept while the chat is on the island, and never written down.

use std::borrow::Cow;

use crate::lang::say;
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
    /// The files it changes, with how many lines come and go.
    pub files: Vec<String>,
    pub added: u32,
    pub removed: u32,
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
const FILES: usize = 8;

impl Detail {
    pub fn lines(&self) -> Vec<(&'static str, String)> {
        let Self { asked, answer, step, failed, files, added, removed, model, manner, runs } = self;
        let mut list = vec![
            ("asked", asked.clone()),
            ("answer", answer.clone()),
            ("model", model.clone()),
            ("manner", manner.clone()),
            ("step", step.map_or("", Kind::name).into()),
            ("failed", if *failed { "yes".into() } else { String::new() }),
        ];
        for (name, n) in [("added", added), ("removed", removed), ("runs", runs)] {
            list.push((name, if *n > 0 { n.to_string() } else { String::new() }));
        }
        list.extend(files.iter().map(|f| ("changes", f.clone())));
        list.retain(|(_, v)| !v.is_empty());
        list
    }

    /// `all` finds the values of a name.
    pub fn read(all: impl Fn(&str) -> Vec<String>) -> Self {
        let one = |name: &str| all(name).into_iter().next().unwrap_or_default();
        let number = |name: &str| one(name).parse().unwrap_or(0).min(99_999);
        let mut files = all("changes");
        files.truncate(FILES);
        files.iter_mut().for_each(|f| *f = clean(f, 200));
        Self {
            asked: clean(&one("asked"), ASKED),
            answer: clean(&one("answer"), ANSWER),
            step: Kind::named(&one("step")),
            failed: one("failed") == "yes",
            files,
            added: number("added"),
            removed: number("removed"),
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
    files: Vec<String>,
    added: u32,
    removed: u32,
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
        if d.failed {
            self.failed += 1;
            if let Some(s) = self.steps.iter_mut().rev().find(|s| s.words == words) {
                s.failed = true;
            }
        } else if let Some(kind) = d.step {
            // it goes on, so what it wanted to know is settled
            self.answer.clear();
            self.offer = None;
            self.count += 1;
            self.steps.push(Step { kind, words: words.into(), at: now, failed: false });
            if self.steps.len() > KEPT {
                self.steps.remove(0);
            }
            for f in d.files {
                if !self.files.contains(&f) {
                    self.files.push(f);
                }
            }
            self.added += d.added;
            self.removed += d.removed;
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

    /// The same for what goes on beside it, which doesn't settle anything.
    pub fn hear_aside(&mut self, words: &str, d: Detail, now: f64) {
        let (answer, runs) = (std::mem::take(&mut self.answer), self.runs);
        let offer = self.offer.take();
        self.hear(words, d, now);
        (self.answer, self.runs, self.offer) = (answer, runs, offer);
    }

    /// `took` is how long the turn has been going, or was.
    pub fn face(&self, took: f64, now: f64, over: bool, said: bool) -> TurnFace {
        let last = |path: &str| path.rsplit(['/', '\\']).next().unwrap_or_default().to_owned();
        let mut names: Vec<_> = self.files.iter().rev().take(3).map(|f| last(f)).collect();
        if self.files.len() > 3 {
            names.truncate(2);
            names.push(format!("{} more", self.files.len() - 2));
        }
        let answer = if said { self.answer.clone() } else { String::new() };
        let steps = self.steps.iter().rev().take(if answer.is_empty() { STEPS } else { 0 });
        let steps = steps.enumerate().map(|(i, s)| StepFace {
            kind: s.kind,
            words: s.words.clone(),
            // how long the one that's going on has taken
            text: if i == 0 && !over {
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
            added: self.added,
            removed: self.removed,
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
    clean(&out.join(" "), ANSWER)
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

/// How everything begins that the island says of a chat by itself.
const OURS: [&str; 13] = [
    "Running",
    "Reading ",
    "Looking for ",
    "Editing ",
    "Opening ",
    "Searching for ",
    "Sending out a helper",
    "Making a plan",
    "Using ",
    "Working",
    "Needs you",
    "It’s your turn",
    "Stopped by an error",
];

/// What a chat is doing, in the language of the island. What the chat calls it stays as it is.
pub fn told(words: &str) -> Cow<'_, str> {
    if OURS.iter().any(|o| words.starts_with(o)) { say(words) } else { Cow::Borrowed(words) }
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
            let d = Detail { files: vec![f.into()], added: 3, removed: 1, ..step(Kind::Change) };
            t.hear("Changes it", d, 5.0);
        }
        let f = t.face(9.0, 9.0, false, true);
        assert_eq!((f.count, f.failed, f.changed, f.added, f.removed), (4, 1, 2, 9, 3));
        assert_eq!((f.took.as_str(), f.files.as_str()), ("0:09", "api.ts, cart.ts"));
        assert_eq!((f.steps.len(), f.steps[0].text.as_str()), (STEPS, "0:04"));
        assert_eq!((f.asked.as_str(), f.about.as_str()), ("Fix it", "Opus 4.8"));
        // the answer takes the place of the steps, if anyone may see it
        t.hear("", Detail { answer: "Done.".into(), runs: 1, ..Detail::default() }, 10.0);
        let (f, quiet) = (t.face(9.0, 9.0, true, true), t.face(9.0, 9.0, true, false));
        assert_eq!((f.answer.as_str(), f.steps.len()), ("Done.", 0));
        assert!(f.about.starts_with("1 still running"));
        assert_eq!((quiet.asked, quiet.answer, quiet.steps.len()), ("".into(), "".into(), STEPS));
        // and the next turn starts from nothing, with the same model
        t.begin();
        let f = t.face(0.0, 11.0, false, true);
        assert_eq!((f.count, f.asked.as_str(), f.about.as_str()), (0, "", "Opus 4.8"));
    }

    #[test]
    fn a_failed_step_is_marked() {
        let mut t = Turn::default();
        t.hear("Runs a", step(Kind::Run), 0.0);
        t.hear("Runs b", step(Kind::Run), 0.0);
        t.hear("Runs a", Detail { failed: true, ..step(Kind::Run) }, 1.0);
        let marks: Vec<_> = t.face(1., 1., false, true).steps.iter().map(|s| s.failed).collect();
        assert_eq!(marks, [false, true]);
    }

    #[test]
    fn many_files_are_summed_up() {
        let mut t = Turn::default();
        let files = ["a", "b", "c", "d", "e"].map(String::from).to_vec();
        t.hear("x", Detail { files, ..step(Kind::Change) }, 0.0);
        assert_eq!(t.face(0.0, 0.0, true, true).files, "e, d, 3 more");
    }

    #[test]
    fn details_survive_the_trip() {
        let d = Detail {
            asked: "Fix = it".into(),
            answer: "I did".into(),
            step: Some(Kind::Web),
            failed: true,
            files: vec!["a.rs".into(), "b.rs".into()],
            added: 4,
            removed: 2,
            model: "Opus 4.8".into(),
            manner: "Asks first".into(),
            runs: 1,
        };
        for d in [d, Detail::default()] {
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
