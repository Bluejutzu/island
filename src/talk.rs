//! What the `island` command says to the island. Each message is a few lines of
//! `name=value` and ends with an empty one.

use std::path::{Path, PathBuf};

use crate::marks::{Logo, Mark};
use crate::tasks::News;

/// The most answers a question can have.
pub const ANSWERS: usize = 4;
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
    Task(News),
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
    /// Makes room for another version.
    Quit,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Question {
    pub title: String,
    pub detail: String,
    pub answers: Vec<String>,
    /// Better not asked at all than with some of its details missing.
    pub whole: bool,
    /// Whose question it is.
    pub logo: Option<Logo>,
}

/// Where a message comes from, by its own account.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Origin {
    pub folder: String,
    /// What it has to be allowed.
    pub right: String,
    /// How much it may do by itself.
    pub mode: String,
}

impl Origin {
    fn lines(&self) -> [(&'static str, &str); 3] {
        [("folder", &self.folder), ("right", &self.right), ("mode", &self.mode)]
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
fn hidden(c: char) -> bool {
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
const ANSWER: usize = 24;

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
            Self::Note { logo, .. } | Self::Task(News { logo, .. }) | Self::End { logo, .. } => {
                logo.as_ref()
            }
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
            Self::Task(News { id, title, part, held, .. }) => {
                line("task", id);
                line("title", title);
                if let Some(p) = part {
                    line("part", &p.to_string());
                }
                if *held {
                    line("held", "yes");
                }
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
                if q.whole {
                    line("whole", "yes");
                }
            }
            Self::Shelf(files) => {
                line("shelf", "");
                files.iter().for_each(|f| line("file", &f.to_string_lossy()));
            }
            Self::Timer(text) => line("timer", text),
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
                Self::Task(News {
                    id: clean(value, TITLE),
                    title: title("title")?,
                    part: part.map(|p| p.clamp(0.0, 1.0)),
                    held: one("held") == "yes",
                    logo,
                })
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
                if answers.is_empty() {
                    answers = vec!["Yes".into(), "No".into()];
                }
                let detail = clean(&one("detail"), DETAIL);
                let whole = one("whole") == "yes";
                let q = Question { title: title(first)?, detail, answers, whole, logo };
                if first == "ask" { Self::Ask(q) } else { Self::Left(q) }
            }
            // relative ones would be counted from the island's own folder
            "shelf" => {
                let files = all("file").into_iter().map(PathBuf::from);
                Self::Shelf(files.filter(|f| f.is_absolute()).collect())
            }
            "timer" => Self::Timer(clean(value, TITLE)),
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
    /// Answers for Claude Code, which describes what it wants on the input.
    Claude,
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
    Starts a timer. \"sleep 30\" pauses the music at the end instead of ringing.
island claude
    For Claude Code's PermissionRequest hook: allow or deny with a click.
island --version

push, ask and run take --icon with a name such as claude, github or docker, or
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
        "claude" => Ok(Command::Claude),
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
        (None, Some(_)) => Said::Task(News { id, title, part, held: false, logo }),
        (None, None) => Said::Note { words: title, logo },
    }))
}

pub fn ended(title: &str, well: bool) -> String {
    format!("{} {}", clean(title, 40), if well { "is done" } else { "failed" })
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
    if list.is_empty() {
        list = vec!["Yes".into(), "No".into()];
    }
    Ok(Command::Ask(Question { title, detail, answers: list, whole: false, logo }))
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

pub fn claudes() -> Option<Logo> {
    Mark::named("claude").map(Logo::Mark)
}

/// What Claude Code wants to do with one of its tools: in words, with what, and
/// the permission that takes.
fn wants<'a>(tool: &'a str, inputs: &'a [(String, String)]) -> (String, &'a str, String) {
    let find = |names: &[&str]| {
        let of = |n: &&str| inputs.iter().find(|(m, _)| m == n).map(|(_, v)| v.as_str());
        names.iter().find_map(of).unwrap_or_default()
    };
    let (does, with, right) = match tool {
        "Bash" | "PowerShell" => ("run", find(&["command"]), "Run commands"),
        "Read" => ("read", find(&["file_path"]), "Read files"),
        "Glob" | "Grep" => ("look for", find(&["pattern"]), "Read files"),
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => {
            ("change", find(&["file_path", "notebook_path"]), "Change files")
        }
        "WebFetch" => ("open", find(&["url"]), "Open web pages"),
        "WebSearch" => ("search for", find(&["query"]), "Search the web"),
        // such as `mcp__github__create_issue`
        _ => {
            let mut parts = tool.strip_prefix("mcp__").unwrap_or(tool).splitn(2, "__");
            let first = clean(parts.next().unwrap_or_default(), 24).replace('_', " ");
            return (
                format!("use {first}"),
                parts.next().unwrap_or_default(),
                format!("Use {first}"),
            );
        }
    };
    (does.into(), with, right.into())
}

/// How much Claude Code may do by itself.
fn mode(name: &str) -> &str {
    match name {
        "default" => "Asks before it does something",
        "acceptEdits" => "Changes files without asking",
        "plan" => "Only plans",
        "auto" => "Decides by itself what to ask",
        "dontAsk" => "Doesn’t do what isn’t allowed yet",
        "bypassPermissions" => "Does everything without asking",
        other => other,
    }
}

/// What Claude Code asks for, and where that comes from. It's left to the
/// terminal when it can't be shown whole or there's more to it than is known
/// here, because nobody should allow what they can't see. Changes to files are
/// left there too: it shows them.
pub fn claude(tool: &str, inputs: &[(String, String)], folder: &str, how: &str) -> (Said, Origin) {
    let (does, detail, right) = wants(tool, inputs);
    let asks = matches!(tool, "Bash" | "PowerShell" | "Read" | "WebFetch" | "WebSearch");
    // such as leaving its sandbox, which the command doesn't say
    let known = inputs.iter().all(|(n, _)| KNOWN.contains(&n.as_str()));
    let plain = !detail.chars().any(|c| c.is_control() || hidden(c));
    let fits = plain && (1..=SHOWN_WHOLE).contains(&detail.trim().chars().count());
    let last =
        clean(folder.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or(""), 30);
    let place = if last.is_empty() { last } else { format!(", in {last}") };
    let q = Question {
        title: format!("Claude wants to {does}{place}"),
        detail: clean(detail, DETAIL),
        answers: ["Allow", "Deny", "In the terminal"].map(String::from).to_vec(),
        whole: true,
        logo: claudes(),
    };
    let origin = Origin { folder: folder.into(), right, mode: mode(how).into() };
    (if asks && known && fits { Said::Ask(q) } else { Said::Left(q) }, origin)
}

/// Longer than this nobody reads on an island.
const SHOWN_WHOLE: usize = 300;
/// What a tool can be given that says nothing of note.
const KNOWN: [&str; 12] = [
    "command",
    "description",
    "timeout",
    "run_in_background",
    "file_path",
    "offset",
    "limit",
    "pages",
    "url",
    "prompt",
    "query",
    "allowed_domains",
];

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
            Said::Note { words: "a = b".into(), logo: claudes() },
            Said::Task(News { id: "x".into(), title: "y".into(), part: Some(0.4), ..held.clone() }),
            Said::Task(News { id: "x".into(), title: "y".into(), ..News::default() }),
            Said::End { id: "x".into(), words: "Backup failed".into(), well: false, logo: None },
            Said::Drop("x".into()),
            Said::Ask(Question {
                title: "Deploy?".into(),
                detail: "to production".into(),
                answers: vec!["Yes".into(), "Later".into()],
                whole: true,
                logo: claudes(),
            }),
            Said::Shelf(vec![file]),
            Said::Timer("tea 5".into()),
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
        for bad in ["", "\n", "note=", "what=x", "ask=\nanswer=x"] {
            assert_eq!(Said::read(bad), None, "{bad:?}");
        }
        assert_eq!(Said::read("shelf=\nfile=notes.txt\n"), Some(Said::Shelf(vec![])));
        let far = "task=x\ntitle=x\npart=7\n";
        assert!(matches!(Said::read(far), Some(Said::Task(News { part: Some(1.0), .. }))));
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
            Said::Task(News { id, title, part: Some(part), ..News::default() })
        };
        assert_eq!(typed("push|Backup|--progress|40%"), say(task(0.4)));
        let end =
            Said::End { id: "b".into(), words: "Backup is done".into(), well: true, logo: None };
        assert_eq!(typed("push|Backup|--id|b|--done"), say(end));
        assert_eq!(typed("timer|tea|5"), say(Said::Timer("tea 5".into())));
        let Ok(Command::Ask(q)) = typed("ask|Deploy?|--text|now") else { panic!() };
        assert_eq!((q.detail.as_str(), q.answers.len()), ("now", 2));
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

    #[test]
    fn claude_is_only_allowed_what_can_be_seen() {
        let input = |name: &str, v: &str| vec![(name.to_owned(), v.to_owned())];
        let ask = |tool, inputs: &[_]| claude(tool, inputs, r"C:\code\island", "default");
        let (said, from) = ask("Bash", &input("command", "npm test"));
        let Said::Ask(q) = said.clone() else { panic!("{said:?}") };
        assert_eq!(q.title, "Claude wants to run, in island");
        assert_eq!((q.detail.as_str(), q.answers[0].as_str()), ("npm test", "Allow"));
        assert_eq!(
            (from.folder.as_str(), from.right.as_str()),
            (r"C:\code\island", "Run commands")
        );
        assert_eq!(from.mode, "Asks before it does something");
        let text = said.write_from(&from);
        assert_eq!((Said::read(&text), Origin::read(&text)), (Some(said), from));
        // what isn't asked here is still told, but as something that can't be seen
        let left = |(said, _)| match said {
            Said::Left(q) => q.title + ": " + &q.detail,
            other => panic!("{other:?}"),
        };
        for bad in [&"x".repeat(500), "ls\nrm -rf x", "ls \u{202e}x", " "] {
            left(ask("Bash", &input("command", bad)));
        }
        let mut free = input("command", "ls");
        free.push(("dangerouslyDisableSandbox".into(), "true".into()));
        assert_eq!(left(ask("Bash", &free)), "Claude wants to run, in island: ls");
        let change = ask("Write", &input("file_path", "x"));
        assert_eq!(change.1.right, "Change files");
        assert_eq!(left(change), "Claude wants to change, in island: x");
        left(ask("Bash", &input("description", "harmless")));
        assert_eq!(
            left(ask("New", &input("command", "x"))),
            "Claude wants to use New, in island: "
        );
        let mcp = ask("mcp__my_notes__add", &[]);
        assert_eq!(mcp.1.right, "Use my notes");
        let (said, from) = mcp;
        let text = said.write_from(&from);
        assert_eq!((Said::read(&text), Origin::read(&text)), (Some(said), from));
    }
}
