//! What the `island` command says to the island. Each message is a few lines of
//! `name=value` and ends with an empty one.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use crate::agents::Agent;
use crate::allies::Ally;
use crate::brain::Asking;
use crate::lang::{say, say_where, say_with};
use crate::marks::Logo;
use crate::slips::{self, Slip};
use crate::tasks::{News, State};
use crate::turn::Detail;

/// The most answers a question can have.
pub const ANSWERS: usize = 5;
/// Longer than this isn't a message any more.
pub const LONGEST: usize = 16 << 10;

#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// Words that show for a moment.
    Note {
        words: String,
        logo: Option<Logo>,
    },
    /// Something is going on, and from 0 to 1 how far it is, if anyone knows.
    /// One that's `held` goes away when whoever said it does.
    Task(Box<News>),
    /// It's over, and whether that went well.
    End {
        id: String,
        words: String,
        well: bool,
        logo: Option<Logo>,
    },
    /// It's just gone.
    Drop(String),
    Ask(Question),
    /// A question that's asked elsewhere, only for the history.
    Left(Question),
    /// Files for the shelf.
    Shelf(Vec<PathBuf>),
    /// Such as `tea 5`.
    Timer(String),
    /// A card of its own, and when that goes.
    Show(Box<Slip>),
    Hide(String),
    /// Opens the settings.
    Settings {
        /// The island was started once more, rather than asked for them.
        again: bool,
    },
    /// A link wants this connected, which is asked about first.
    Connect(Ally),
    /// Makes room for another version.
    Quit,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Question {
    pub title: String,
    pub detail: String,
    pub answers: Vec<String>,
    /// Whether the title is the island's own, so it's said in its language.
    pub ours: bool,
    /// How many of the answers are, from the last one on.
    pub known: usize,
    /// Better not asked at all than with some of its details missing.
    pub whole: bool,
    /// Whose question it is.
    pub logo: Option<Logo>,
}

impl Question {
    /// How much room it needs with this many lines of detail.
    pub fn size(&self, lines: usize) -> Asking {
        let answers = self.answers.len();
        let most = [ANSWER, 24, 15, 11].get(answers.max(1) - 1).copied().unwrap_or(0);
        let below = self.shown().any(|a| a.chars().count() > most);
        Asking { lines, answers, below }
    }

    /// The title as it's drawn. What someone else wrote is never translated.
    pub fn heading(&self) -> Cow<'_, str> {
        if self.ours { say_where(&self.title).into() } else { Cow::Borrowed(&self.title) }
    }

    /// The same for the answers.
    pub fn shown(&self) -> impl Iterator<Item = Cow<'_, str>> {
        let theirs = self.answers.len().saturating_sub(self.known);
        let all = self.answers.iter().enumerate();
        all.map(move |(i, a)| if i < theirs { Cow::Borrowed(a.as_str()) } else { say(a) })
    }
}

/// Where a message comes from, by its own account.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Origin {
    pub folder: String,
    /// What it has to be allowed.
    pub right: String,
    /// How much it may do by itself.
    pub mode: String,
    /// The chat it's about, by the id of its task.
    pub chat: String,
}

impl Origin {
    fn lines(&self) -> [(&'static str, &str); 4] {
        let Self { folder, right, mode, chat } = self;
        [("folder", folder), ("right", right), ("mode", mode), ("from", chat)]
    }

    pub fn read(text: &str) -> Self {
        let find = |name: &str| {
            let of = |l: &str| {
                l.split_once('=').filter(|(n, _)| *n == name).map(|(_, v)| clean(v, FOLDER))
            };
            text.lines().find_map(of).unwrap_or_default()
        };
        Self {
            folder: find("folder"),
            right: clean(&find("right"), TITLE),
            mode: clean(&find("mode"), TITLE),
            chat: clean(&find("from"), TITLE),
        }
    }
}

const FOLDER: usize = 260;

/// What the island says back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Reply {
    Ok,
    /// It can't or doesn't want to.
    No,
    /// Which of the answers was clicked.
    Answer(usize),
}

impl Reply {
    pub fn write(self) -> String {
        match self {
            Self::Ok => "ok\n".into(),
            Self::No => "no\n".into(),
            Self::Answer(i) => format!("answer={i}\n"),
        }
    }

    pub fn read(line: &str) -> Self {
        let line = line.trim();
        let answer = line.strip_prefix("answer=").and_then(|i| i.parse().ok());
        answer.map_or(if line == "ok" { Self::Ok } else { Self::No }, Self::Answer)
    }
}

/// Marks without a shape, some of which turn the direction of what follows, so
/// that it reads as something else.
pub fn hidden(c: char) -> bool {
    matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}' | '\u{feff}')
}

/// One line, without anything that can't be seen.
pub fn clean(text: &str, longest: usize) -> String {
    let text: String = text
        .chars()
        .filter(|c| !hidden(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.chars().count() <= longest {
        return words;
    }
    words.chars().take(longest - 1).chain(['…']).collect()
}

const TITLE: usize = 80;
/// What fits below the title of a question.
pub const DETAIL: usize = 400;
pub const ANSWER: usize = 56;

impl Said {
    /// With where it comes from.
    pub fn write_from(&self, from: &Origin) -> String {
        let mut out = self.write();
        out.pop();
        for (name, value) in from.lines().into_iter().filter(|(_, v)| !v.is_empty()) {
            out += &format!("{name}={}\n", value.replace(char::is_control, " "));
        }
        out.push('\n');
        out
    }

    pub fn logo(&self) -> Option<&Logo> {
        match self {
            Self::Note { logo, .. } | Self::End { logo, .. } => logo.as_ref(),
            Self::Task(news) => news.logo.as_ref(),
            Self::Show(slip) => slip.logo.as_ref(),
            Self::Ask(q) | Self::Left(q) => q.logo.as_ref(),
            _ => None,
        }
    }

    pub fn write(&self) -> String {
        let mut out = String::new();
        let mut line = |name: &str, value: &str| {
            out.push_str(name);
            out.push('=');
            out.extend(value.chars().map(|c| if c.is_control() { ' ' } else { c }));
            out.push('\n');
        };
        match self {
            Self::Note { words, .. } => line("note", words),
            Self::Task(news) => {
                let News { id, title, about, state, chat, known, words, .. } = &**news;
                let News { part, held, helper, detail, .. } = &**news;
                line("task", id);
                for (name, value) in
                    [("title", title), ("about", about), ("words", words), ("helper", helper)]
                {
                    if !value.is_empty() {
                        line(name, value);
                    }
                }
                if *state != State::Busy {
                    line("state", state.name());
                }
                for (name, on) in [("chat", chat), ("known", known)] {
                    if *on {
                        line(name, "yes");
                    }
                }
                if let Some(p) = part {
                    line("part", &p.to_string());
                }
                if *held {
                    line("held", "yes");
                }
                detail.lines().iter().for_each(|(n, v)| line(n, v));
            }
            Self::End { id, words, well, .. } => {
                line("end", id);
                line("words", words);
                line("well", if *well { "yes" } else { "no" });
            }
            Self::Drop(id) => line("drop", id),
            Self::Ask(q) | Self::Left(q) => {
                line(if matches!(self, Self::Ask(_)) { "ask" } else { "left" }, &q.title);
                line("detail", &q.detail);
                q.answers.iter().for_each(|a| line("answer", a));
                for (name, on) in [("whole", q.whole), ("ours", q.ours)] {
                    if on {
                        line(name, "yes");
                    }
                }
                if q.known > 0 {
                    line("known", &q.known.to_string());
                }
            }
            Self::Shelf(files) => {
                line("shelf", "");
                files.iter().for_each(|f| line("file", &f.to_string_lossy()));
            }
            Self::Timer(text) => line("timer", text),
            Self::Show(slip) => {
                line("show", &slip.id);
                line("title", &slip.title);
                slip.lines.iter().for_each(|l| line("line", &l.write()));
                if !slip.link.is_empty() {
                    line("link", &slip.link);
                }
                if let Some(m) = slip.lasts {
                    line("for", &m.to_string());
                }
            }
            Self::Hide(id) => line("hide", id),
            Self::Settings { again } => line("settings", if *again { "again" } else { "" }),
            Self::Connect(ally) => line("connect", ally.word()),
            Self::Quit => line("quit", ""),
        }
        if let Some(l) = self.logo() {
            line("logo", l.write());
        }
        out.push('\n');
        out
    }

    pub fn read(text: &str) -> Option<Self> {
        let list: Vec<_> = text.lines().filter_map(|l| l.split_once('=')).collect();
        let all = |name: &str| {
            let of = move |(n, v): &(&str, &str)| (*n == name).then(|| v.to_string());
            list.iter().filter_map(of).collect::<Vec<_>>()
        };
        let one = |name: &str| all(name).into_iter().next().unwrap_or_default();
        let title = |name: &str| Some(clean(&one(name), TITLE)).filter(|t| !t.is_empty());
        let logo = Logo::read(&one("logo"));
        let (first, value) = *list.first()?;
        Some(match first {
            "note" => Self::Note { words: title("note")?, logo },
            "task" => {
                let part = one("part").parse().ok().filter(|p: &f32| p.is_finite());
                let (title, known) = (clean(&one("title"), TITLE), one("known") == "yes");
                if title.is_empty() && !known {
                    return None;
                }
                Self::Task(Box::new(News {
                    id: clean(value, TITLE),
                    title,
                    about: clean(&one("about"), TITLE),
                    state: State::named(&one("state")).unwrap_or_default(),
                    chat: one("chat") == "yes",
                    known,
                    words: clean(&one("words"), TITLE),
                    part: part.map(|p| p.clamp(0.0, 1.0)),
                    count: None,
                    held: one("held") == "yes",
                    ago: None,
                    helper: clean(&one("helper"), TITLE),
                    logo,
                    detail: Detail::read(all),
                }))
            }
            "end" => Self::End {
                id: clean(value, TITLE),
                words: title("words")?,
                well: one("well") == "yes",
                logo,
            },
            "drop" => Self::Drop(clean(value, TITLE)),
            "ask" | "left" => {
                let mut answers = all("answer");
                answers.truncate(ANSWERS);
                answers.iter_mut().for_each(|a| *a = clean(a, ANSWER));
                answers.retain(|a| !a.is_empty());
                let mut known = one("known").parse().unwrap_or(0);
                if answers.is_empty() {
                    (answers, known) = (vec!["Yes".into(), "No".into()], 2);
                }
                let detail = clean(&one("detail"), DETAIL);
                let (whole, ours) = (one("whole") == "yes", one("ours") == "yes");
                let q =
                    Question { title: title(first)?, detail, answers, ours, known, whole, logo };
                if first == "ask" { Self::Ask(q) } else { Self::Left(q) }
            }
            // relative ones would be counted from the island's own folder
            "shelf" => {
                let files = all("file").into_iter().map(PathBuf::from);
                Self::Shelf(files.filter(|f| f.is_absolute()).collect())
            }
            "timer" => Self::Timer(clean(value, TITLE)),
            "show" => {
                let lines = all("line");
                let lines: Vec<_> = lines.iter().filter_map(|l| slips::Line::read(l)).collect();
                if lines.is_empty() {
                    return None;
                }
                Self::Show(Box::new(Slip {
                    id: clean(value, TITLE),
                    title: title("title")?,
                    lines: lines.into_iter().take(slips::LINES).collect(),
                    link: Some(one("link")).filter(|l| slips::is_site(l)).unwrap_or_default(),
                    lasts: one("for").parse().ok(),
                    logo,
                }))
            }
            "hide" => Self::Hide(clean(value, TITLE)),
            "settings" => Self::Settings { again: value == "again" },
            "connect" => Self::Connect(Ally::named(value)?),
            "quit" => Self::Quit,
            _ => return None,
        })
    }
}

/// What someone typed.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Say(Said),
    Ask(Question),
    /// Runs a program and tells how it went.
    Run {
        title: String,
        program: Vec<String>,
        logo: Option<Logo>,
    },
    /// Hears from Claude Code, Codex or Copilot, which describe what's up on the input,
    /// and answers for you.
    Hook(Agent),
    Help,
    Version,
}

pub const HELP: &str = "\
island push \"Backup\" [--progress 40] [--done | --failed] [--id backup]
    Shows words for a moment, or how far something is.
island ask \"Deploy?\" [--text \"to production\"] [Yes No ...]
    Waits for a click and prints the answer. Ends with 0 for the first answer,
    1 for any other and 2 when nobody could be asked.
island run [--title Build] cargo build --release
    Runs a program and tells you when it's done.
island shelf photo.png notes.pdf
    Puts files on the shelf.
island timer tea 5
    Starts a timer. \"sleep 30\" pauses the music at the end instead of ringing,
    and \"focus 25 5\" goes from work to a break and back.
island show server --title \"Server\" --line \"Disk|91 %|91\" --line \"Up|12 days\"
    Keeps a card on the island, with a page of its own. Each line has a name, what
    it says and, if you like, how full its bar is. Show it again to change it.
    --link https://... adds a way there, and --for 30 takes the card away when it
    wasn't shown again for 30 minutes.
island hide server
    Takes the card away.
island settings
    Opens the settings.
island claude, island codex, island copilot
    For the hooks of Claude Code, Codex and Copilot: whose turn it is, and for the
    first two also allow or deny with a click.
island --version

push, ask, run and show take --icon with a name such as claude, github or docker, or
with the file of a program.
";

/// Makes sense of the words after `island`, or says what's wrong with them.
pub fn command(words: &[String]) -> Result<Command, String> {
    let Some((first, rest)) = words.split_first() else { return Ok(Command::Help) };
    match first.as_str() {
        "push" => push(rest),
        "ask" => ask(rest),
        "run" => run(rest),
        "shelf" if rest.is_empty() => Err("Which files?".into()),
        "shelf" => {
            let whole = |f: &String| std::path::absolute(f).map_err(|e| format!("{f}: {e}"));
            Ok(Command::Say(Said::Shelf(rest.iter().map(whole).collect::<Result<_, _>>()?)))
        }
        "timer" if rest.is_empty() => Err("How long? For example: island timer tea 5".into()),
        "timer" => Ok(Command::Say(Said::Timer(rest.join(" ")))),
        "show" => show(rest),
        "hide" if rest.is_empty() => Err("Which card? For example: island hide server".into()),
        "hide" => Ok(Command::Say(Said::Hide(rest.join(" ")))),
        "claude" => Ok(Command::Hook(Agent::Claude)),
        "codex" => Ok(Command::Hook(Agent::Codex)),
        "copilot" => Ok(Command::Hook(Agent::Copilot)),
        "settings" => Ok(Command::Say(Said::Settings { again: false })),
        "quit" => Ok(Command::Say(Said::Quit)),
        "help" | "--help" | "-h" => Ok(Command::Help),
        "--version" | "-V" => Ok(Command::Version),
        other => Err(format!("There is no “{other}”. island help lists what there is.")),
    }
}

fn after<'a>(name: &str, rest: &mut impl Iterator<Item = &'a String>) -> Result<String, String> {
    rest.next().cloned().ok_or_else(|| format!("Something is missing after {name}."))
}

/// The name of a mark, or a file.
fn icon(text: &str) -> Result<Option<Logo>, String> {
    let known =
        || Logo::read(&std::path::absolute(text).ok().filter(|p| p.exists())?.to_string_lossy());
    let logo = Logo::read(text).or_else(known);
    logo.map(Some).ok_or(format!("There is no icon called {text}."))
}

fn push(words: &[String]) -> Result<Command, String> {
    let (mut title, mut id, mut part, mut end) = (Vec::new(), None, None, None);
    let mut logo = None;
    let mut rest = words.iter();
    while let Some(w) = rest.next() {
        match w.as_str() {
            "--icon" => logo = icon(&after(w, &mut rest)?)?,
            "--id" => id = Some(after(w, &mut rest)?),
            "--progress" => {
                let v = after(w, &mut rest)?;
                let number = v.trim_end_matches('%').parse::<f32>().ok();
                let number = number.filter(|n| (0.0..=100.0).contains(n));
                part = Some(number.ok_or(format!("{v} is not a number from 0 to 100."))? / 100.0);
            }
            "--done" => end = Some(true),
            "--failed" => end = Some(false),
            flag if flag.starts_with("--") => return Err(format!("There is no {flag}.")),
            _ => title.push(w.as_str()),
        }
    }
    let title = title.join(" ");
    if title.is_empty() {
        return Err("What should it say?".into());
    }
    let id = id.unwrap_or_else(|| title.clone());
    Ok(Command::Say(match (end, part) {
        (Some(well), _) => Said::End { id, words: ended(&title, well), well, logo },
        (None, Some(_)) => Said::Task(Box::new(News { id, title, part, logo, ..News::default() })),
        (None, None) => Said::Note { words: title, logo },
    }))
}

pub fn ended(title: &str, well: bool) -> String {
    format!("{} {}", clean(title, 40), if well { "is done" } else { "failed" })
}

/// The same in the language of the island, or whatever else was written as it is.
pub fn how_it_ended(words: &str) -> String {
    match (words.strip_suffix(" is done"), words.strip_suffix(" failed")) {
        (Some(title), _) => say_with("{} is done", title),
        (_, Some(title)) => say_with("{} failed", title),
        _ => words.into(),
    }
}

fn ask(words: &[String]) -> Result<Command, String> {
    let (mut list, mut detail, mut logo) = (Vec::new(), String::new(), None);
    let mut rest = words.iter();
    while let Some(w) = rest.next() {
        match w.as_str() {
            "--icon" => logo = icon(&after(w, &mut rest)?)?,
            "--text" => detail = after(w, &mut rest)?,
            flag if flag.starts_with("--") => return Err(format!("There is no {flag}.")),
            _ => list.push(w.clone()),
        }
    }
    if list.is_empty() {
        return Err("What's the question?".into());
    }
    let title = list.remove(0);
    if list.len() > ANSWERS {
        return Err(format!("{ANSWERS} answers are the most that fit."));
    }
    let mut known = 0;
    if list.is_empty() {
        (list, known) = (vec!["Yes".into(), "No".into()], 2);
    }
    Ok(Command::Ask(Question { title, detail, answers: list, known, logo, ..Question::default() }))
}

fn show(words: &[String]) -> Result<Command, String> {
    let (mut slip, mut name) = (Slip::default(), Vec::new());
    let mut rest = words.iter();
    while let Some(w) = rest.next() {
        match w.as_str() {
            "--icon" => slip.logo = icon(&after(w, &mut rest)?)?,
            "--title" => slip.title = after(w, &mut rest)?,
            "--link" => {
                slip.link = after(w, &mut rest)?;
                if !slips::is_site(&slip.link) {
                    return Err(format!("{} is not a link to a site.", slip.link));
                }
            }
            "--for" => {
                let v = after(w, &mut rest)?;
                let minutes = v.parse().ok().filter(|m| *m > 0);
                slip.lasts = Some(minutes.ok_or(format!("{v} is not a number of minutes."))?);
            }
            "--line" => {
                let text = after(w, &mut rest)?;
                let line = slips::Line::read(&text);
                slip.lines.push(line.ok_or(format!("“{text}” is no line, such as Disk|91 %|91."))?);
            }
            flag if flag.starts_with("--") => return Err(format!("There is no {flag}.")),
            _ => name.push(w.as_str()),
        }
    }
    slip.id = name.join(" ");
    if slip.id.is_empty() {
        return Err("Which card? For example: island show server --line \"Up|12 days\"".into());
    }
    if slip.lines.is_empty() {
        return Err("What should be on it? For example: --line \"Up|12 days\"".into());
    }
    if slip.lines.len() > slips::LINES {
        return Err(format!("{} lines are the most that fit.", slips::LINES));
    }
    if slip.title.is_empty() {
        slip.title = slip.id.clone();
    }
    Ok(Command::Say(Said::Show(Box::new(slip))))
}

fn run(words: &[String]) -> Result<Command, String> {
    let mut rest = words.iter();
    let (mut title, mut logo) = (None, None);
    let mut program = Vec::new();
    while let Some(w) = rest.next() {
        match w.as_str() {
            "--icon" => logo = icon(&after(w, &mut rest)?)?,
            "--title" => title = Some(after(w, &mut rest)?),
            "--" => break,
            // from here on they belong to the program
            _ => {
                program.push(w.clone());
                break;
            }
        }
    }
    program.extend(rest.cloned());
    if program.is_empty() {
        return Err("Which program? For example: island run cargo build".into());
    }
    let title = title.unwrap_or_else(|| {
        let name = Path::new(&program[0]).file_stem().map(|s| s.to_string_lossy().into_owned());
        let what = program.get(1).filter(|w| !w.starts_with('-')).cloned().unwrap_or_default();
        clean(&format!("{} {what}", name.unwrap_or_default()), 40)
    });
    Ok(Command::Run { title, program, logo })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(line: &str) -> Result<Command, String> {
        command(&line.split('|').map(String::from).collect::<Vec<_>>())
    }

    #[test]
    fn what_is_said_arrives() {
        let file = std::env::temp_dir().join("a=b.png");
        let held =
            News { held: true, logo: Logo::read(&file.to_string_lossy()), ..News::default() };
        for said in [
            Said::Note { words: "a = b".into(), logo: Agent::Claude.logo() },
            Said::Task(Box::new(News {
                id: "x".into(),
                title: "y".into(),
                part: Some(0.4),
                ..held.clone()
            })),
            Said::Task(Box::new(News { id: "x".into(), title: "y".into(), ..News::default() })),
            Said::Task(Box::new(News {
                id: "x".into(),
                about: "Runs a=b".into(),
                state: State::Waiting,
                words: "Come here".into(),
                helper: "a1".into(),
                chat: true,
                known: true,
                ..News::default()
            })),
            Said::End { id: "x".into(), words: "Backup failed".into(), well: false, logo: None },
            Said::Drop("x".into()),
            Said::Ask(Question {
                title: "Deploy?".into(),
                detail: "to production".into(),
                answers: vec!["Yes".into(), "Later".into()],
                ours: true,
                known: 1,
                whole: true,
                logo: Agent::Claude.logo(),
            }),
            Said::Shelf(vec![file]),
            Said::Timer("tea 5".into()),
            Said::Show(Box::new(Slip {
                id: "nas".into(),
                title: "At home".into(),
                lines: ["Disk|91 %|25", "Up|a = b"]
                    .iter()
                    .filter_map(|l| slips::Line::read(l))
                    .collect(),
                link: "https://example.com/a?b=c".into(),
                lasts: Some(30),
                logo: Agent::Claude.logo(),
            })),
            Said::Hide("nas".into()),
            Said::Settings { again: false },
            Said::Settings { again: true },
            Said::Connect(Ally::Google),
            Said::Quit,
        ] {
            let text = said.write();
            assert!(text.ends_with("\n\n") && !text.trim_end().contains("\n\n"));
            assert_eq!(Said::read(&text), Some(said));
        }
    }

    #[test]
    fn replies_arrive_too() {
        for r in [Reply::Ok, Reply::No, Reply::Answer(0), Reply::Answer(3)] {
            assert_eq!(Reply::read(&r.write()), r);
        }
        // half a word is no answer
        assert_eq!((Reply::read(""), Reply::read("answer=")), (Reply::No, Reply::No));
    }

    #[test]
    fn nothing_sneaks_in() {
        // a new line can't start another field
        let q = Question { title: "a\nanswer=Allow".into(), ..Default::default() };
        let Some(Said::Ask(q)) = Said::read(&Said::Ask(q).write()) else { panic!() };
        assert_eq!((q.title.as_str(), q.answers.len()), ("a answer=Allow", 2));
        assert_eq!(clean("rm\u{202e} x\u{200b}y\tz", 80), "rm xy z");
        assert_eq!(clean("abcdef", 4), "abc…");
        let below = |all: &[&str]| {
            let answers = all.iter().map(|a| a.to_string()).collect();
            Question { answers, ..Default::default() }.size(1).below
        };
        assert!(!below(&["Allow", "Deny", "In the terminal"]) && !below(&["Yes", "No"]));
        assert!(below(&["Push both (Recommended)", "Not yet", "In the terminal"]));
        for bad in [
            "",
            "\n",
            "note=",
            "what=x",
            "ask=\nanswer=x",
            "task=x",
            "task=x\nabout=y",
            "show=x\ntitle=x",
            "connect=nobody",
        ] {
            assert_eq!(Said::read(bad), None, "{bad:?}");
        }
        assert_eq!(Said::read("shelf=\nfile=notes.txt\n"), Some(Said::Shelf(vec![])));
        let far = "task=x\ntitle=x\npart=7\n";
        assert!(matches!(Said::read(far), Some(Said::Task(n)) if n.part == Some(1.0)));
    }

    #[test]
    fn understands_what_is_typed() {
        let say = |s| Ok(Command::Say(s));
        assert_eq!(
            typed("push|All|good"),
            say(Said::Note { words: "All good".into(), logo: None })
        );
        let task = |part| {
            let (id, title) = ("Backup".into(), "Backup".into());
            Said::Task(Box::new(News { id, title, part: Some(part), ..News::default() }))
        };
        assert_eq!(typed("push|Backup|--progress|40%"), say(task(0.4)));
        let end =
            Said::End { id: "b".into(), words: "Backup is done".into(), well: true, logo: None };
        assert_eq!(typed("push|Backup|--id|b|--done"), say(end));
        assert_eq!(typed("timer|tea|5"), say(Said::Timer("tea 5".into())));
        let Ok(Command::Ask(q)) = typed("ask|Deploy?|--text|now") else { panic!() };
        assert_eq!((q.detail.as_str(), q.answers.len()), ("now", 2));
        let Ok(Command::Say(Said::Show(s))) =
            typed("show|nas|--line|All good|--for|30|--link|https://example.com")
        else {
            panic!()
        };
        assert_eq!((s.id.as_str(), s.title.as_str(), s.lasts), ("nas", "nas", Some(30)));
        for bad in ["show", "show|nas", "show|nas|--line", "show|nas|--for|x", "hide"] {
            assert!(typed(bad).is_err(), "{bad}");
        }
        let run = |title: &str, program: &[&str]| {
            let program = program.iter().map(|p| p.to_string()).collect();
            Ok(Command::Run { title: title.into(), program, logo: None })
        };
        assert_eq!(
            typed("run|cargo|build|--release"),
            run("cargo build", &["cargo", "build", "--release"])
        );
        assert_eq!(typed("run|--title|B|--|x|--title|y"), run("B", &["x", "--title", "y"]));
        for bad in ["push", "push|x|--progress|900", "push|x|--nope", "ask", "run", "what", "shelf"]
        {
            assert!(typed(bad).is_err(), "{bad}");
        }
    }
}
