//! What Claude Code, Codex and Copilot say when they call: what they want to do,
//! and whose turn it is.

use serde_json::{Map, Value, json};

use crate::chats::turn::{self, Change, Detail, Kind, Moves, Stand};
use crate::pc::marks::{Logo, Mark};
use crate::program::history::IN_TERMINAL;
use crate::program::talk::{ANSWER, ANSWERS, DETAIL, Origin, Question, Said, clean, hidden};
use crate::program::tasks::{News, State};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Agent {
    Claude,
    /// Of ChatGPT.
    Codex,
    /// The one for the terminal. It only tells, as it would ask here for what you allowed
    /// long ago as well.
    Copilot,
}

impl Agent {
    pub const ALL: [Self; 3] = [Self::Claude, Self::Codex, Self::Copilot];

    /// What comes after `island`.
    pub fn word(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
            Self::Copilot => "copilot",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Codex => "Codex",
            Self::Copilot => "Copilot",
        }
    }

    /// The whole name of the program.
    pub fn program(self) -> &'static str {
        match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
            Self::Copilot => "Copilot CLI",
        }
    }

    /// What it's called among the apps.
    pub fn app(self) -> &'static str {
        match self {
            Self::Claude => "Claude",
            Self::Codex => "ChatGPT",
            Self::Copilot => "Copilot",
        }
    }

    pub fn mark(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "chatgpt",
            Self::Copilot => "copilot",
        }
    }

    pub fn logo(self) -> Option<Logo> {
        Mark::named(self.mark()).map(Logo::Mark)
    }
}

type Inputs = [(String, String)];

/// What a tool is given, as words.
fn texts(input: &Value) -> Vec<(String, String)> {
    let as_text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), String::from);
    let all = input.as_object().into_iter().flatten().filter(|(_, v)| !v.is_null());
    all.map(|(n, v)| (n.clone(), as_text(v))).collect()
}

fn find<'a>(inputs: &'a Inputs, names: &[&str]) -> &'a str {
    let of = |n: &&str| inputs.iter().find(|(m, _)| m == n).map(|(_, v)| v.as_str());
    names.iter().find_map(of).unwrap_or_default()
}

const PATCHES: [&str; 3] = ["*** Update File: ", "*** Add File: ", "*** Delete File: "];

/// The first file in a patch of Codex.
fn patched(patch: &str) -> &str {
    patch
        .lines()
        .find_map(|l| PATCHES.iter().find_map(|s| l.strip_prefix(s)))
        .unwrap_or_default()
        .trim()
}

fn last(path: &str) -> &str {
    path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or_default()
}

/// `mcp__github__create_issue` is `create_issue` of `github`.
fn parts(tool: &str) -> (String, &str) {
    let mut parts = tool.strip_prefix("mcp__").unwrap_or(tool).splitn(2, "__");
    let first = clean(parts.next().unwrap_or_default(), 24).replace('_', " ");
    (first, parts.next().unwrap_or_default())
}

/// What it wants to do with one of its tools: in words, with what, and the
/// permission that takes.
fn wants<'a>(tool: &'a str, inputs: &'a Inputs) -> (String, &'a str, String) {
    let find = |names: &[&str]| find(inputs, names);
    let (does, with, right) = match tool {
        "Bash" | "PowerShell" => ("run", find(&["command"]), "Run commands"),
        "Read" => ("read", find(&["file_path"]), "Read files"),
        "Glob" | "Grep" => ("look for", find(&["pattern"]), "Read files"),
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => {
            ("change", find(&["file_path", "notebook_path"]), "Change files")
        }
        "apply_patch" => ("change", patched(find(&["command"])), "Change files"),
        "WebFetch" => ("open", find(&["url"]), "Open web pages"),
        "WebSearch" => ("search for", find(&["query"]), "Search the web"),
        _ => {
            let (first, second) = parts(tool);
            return (format!("use {first}"), second, format!("Use {first}"));
        }
    };
    (does.into(), with, right.into())
}

/// Whether a command says enough as it is. Others are too long to make sense of.
fn short(command: &str) -> bool {
    let odd = |c: char| c.is_control() || "|;&<>$\"'`(){}".contains(c);
    (1..=30).contains(&command.chars().count()) && !command.contains(odd)
}

/// Some connectors only have a number, so there it's what they're used for.
fn used(tool: &str) -> String {
    let (first, second) = parts(tool);
    let id = tool.strip_prefix("mcp__").and_then(|t| t.split("__").next()).unwrap_or_default();
    let numbered = id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    let second = second.replace(['_', '-'], " ");
    match (numbered, second.is_empty()) {
        (_, true) => first,
        (true, _) => second,
        _ => format!("{first}: {second}"),
    }
}

/// What it's doing with one of its tools, in a few words.
fn doing(tool: &str, inputs: &Inputs) -> String {
    let (_, with, _) = wants(tool, inputs);
    let words = match tool {
        "Bash" | "PowerShell" => match find(inputs, &["description"]).trim() {
            "" if short(with) => format!("Running {with}"),
            "" => "Running a command".into(),
            why => why.into(),
        },
        "Read" => format!("Reading {}", last(with)),
        "Glob" | "Grep" => format!("Looking for {with}"),
        "ToolSearch" => "Looking for tools".into(),
        "Skill" => format!("Using {}", find(inputs, &["skill"])),
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" | "apply_patch" => {
            format!("Editing {}", last(with))
        }
        "WebFetch" => {
            let site = with.split_once("://").map_or(with, |(_, rest)| rest);
            format!("Opening {}", site.split('/').next().unwrap_or(site))
        }
        "WebSearch" => format!("Searching for {with}"),
        "Task" | "Agent" => "Sending out a helper".into(),
        t if plans(t) => "Making a plan".into(),
        _ => format!("Using {}", used(tool)),
    };
    clean(&words, 80)
}

/// The same once it's over.
fn did(words: &str) -> String {
    const PAST: [(&str, &str); 9] = [
        ("Running ", "Ran "),
        ("Reading ", "Read "),
        ("Looking for ", "Looked for "),
        ("Editing ", "Edited "),
        ("Opening ", "Opened "),
        ("Searching for ", "Searched for "),
        ("Sending out a helper", "Sent out a helper"),
        ("Making a plan", "Made a plan"),
        ("Using ", "Used "),
    ];
    let past = |(now, then): &(&str, &str)| Some(format!("{then}{}", words.strip_prefix(now)?));
    PAST.iter().find_map(past).unwrap_or_else(|| words.into())
}

fn plans(tool: &str) -> bool {
    matches!(tool, "TodoWrite" | "TaskCreate" | "TaskUpdate" | "update_plan")
        || tool.ends_with("__update_plan")
}

/// What there is to know about a step before it happens.
fn step(tool: &str, input: &Value) -> Detail {
    let word = |v: &Value, name: &str| v[name].as_str().unwrap_or_default().to_owned();
    let mut d = Detail::default();
    let kind = match tool {
        "Bash" | "PowerShell" => Kind::Run,
        "Read" => Kind::Read,
        "Glob" | "Grep" => Kind::Look,
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => {
            let path = ["file_path", "notebook_path"].map(|n| word(input, n)).concat();
            let mut file = Change { path, ..Change::default() };
            let one = [input.clone()];
            for e in input["edits"].as_array().map_or(&one[..], Vec::as_slice) {
                let new = ["new_string", "content", "new_source"].map(|n| word(e, n)).concat();
                let (added, removed) = turn::changed(&word(e, "old_string"), &new);
                file.added += added;
                file.removed += removed;
            }
            d.files.extend(Some(file).filter(|f| !f.path.is_empty()));
            Kind::Change
        }
        "apply_patch" => {
            for l in input["command"].as_str().unwrap_or_default().lines() {
                let file = PATCHES.iter().find_map(|p| l.strip_prefix(p));
                let file = file.map(|f| Change { path: f.trim().into(), ..Change::default() });
                d.files.extend(file);
                if let Some(f) = d.files.last_mut() {
                    f.added += l.starts_with('+') as u32;
                    f.removed += l.starts_with('-') as u32;
                }
            }
            Kind::Change
        }
        "WebFetch" | "WebSearch" => Kind::Web,
        "Task" | "Agent" => Kind::Helper,
        t if plans(t) => {
            d = planned(input);
            // the list below a message in Claude's app
            d.ends = t.ends_with("ccd_turn__update_plan");
            Kind::Plan
        }
        _ => Kind::Other,
    };
    Detail { step: Some(kind), ..d }
}

/// Its plan, which each tool calls something else, or what changed about it.
fn planned(input: &Value) -> Detail {
    let list = ["items", "todos", "plan"].iter().find_map(|n| input[*n].as_array());
    let point = |p: &Value| {
        let words = ["content", "step"].iter().find_map(|n| p[*n].as_str())?;
        let stand = p["status"].as_str().and_then(Stand::named).unwrap_or_default();
        Some((stand, turn::plain(words)))
    };
    let place = |v: &Value| v.as_u64().map(|i| i as usize);
    let moves = Moves {
        done: input["done"].as_array().into_iter().flatten().filter_map(place).collect(),
        start: place(&input["start"]),
    };
    let moved = input["advance"] == true || moves != Moves::default();
    Detail {
        plan: list.into_iter().flatten().filter_map(point).collect(),
        moves: moved.then_some(moves),
        ..Detail::default()
    }
}

/// One of Copilot's tools the way Claude has it.
fn translated(tool: &str, input: &Value) -> (String, Value) {
    if let Some(patch) = input.as_str().filter(|p| p.contains("*** ")) {
        return ("apply_patch".into(), json!({ "command": patch }));
    }
    let tool = match tool {
        "bash" => "Bash",
        "powershell" => "PowerShell",
        "view" => "Read",
        "create" => "Write",
        "edit" => "Edit",
        "grep" | "rg" => "Grep",
        "glob" => "Glob",
        "web_fetch" => "WebFetch",
        "web_search" => "WebSearch",
        "task" => "Agent",
        "update_todo" => "TodoWrite",
        "ask_user" => ASKS,
        other => other,
    };
    let name = |n: &str| match n {
        "path" => "file_path".into(),
        "file_text" => "content".into(),
        "old_str" => "old_string".into(),
        "new_str" => "new_string".into(),
        other => String::from(other),
    };
    let all = input.as_object().into_iter().flatten();
    (tool.into(), all.map(|(n, v)| (name(n), v.clone())).collect::<Map<_, _>>().into())
}

/// The last answer in the file where Copilot keeps a chat, as it doesn't say that itself.
pub fn last_answer(file: &str) -> Option<String> {
    let lines = file.lines().rev().filter_map(|l| serde_json::from_str::<Value>(l).ok());
    let mut turn = lines.take_while(|l| l["type"] != "user.message");
    turn.find_map(|l| {
        let own = l["type"] == "assistant.message" && l["data"]["parentToolCallId"].is_null();
        let words = l["data"]["content"].as_str().filter(|w| own && !w.trim().is_empty())?;
        Some(words.to_owned())
    })
}

/// The tool it asks you with.
const ASKS: &str = "AskUserQuestion";

/// Those of its tools that wait for you, for its settings.
pub const WAITS: &str = "AskUserQuestion|ExitPlanMode|mcp__.*__request_.*";
/// The ends of those that ask whether it may use something.
const ACCESS: [&str; 4] = [
    "computer-use__request_access",
    "computer-use__request_full_control",
    "Claude_Browser__request_access",
    "ccd_directory__request_directory",
];

/// What it waits for with one of its tools, and the words of that.
fn waiting(tool: &str, input: &Value) -> Option<(&'static str, String)> {
    Some(match tool {
        ASKS | "request_user_input" => ("has a question", questions(input)),
        "ExitPlanMode" => ("has a plan", turn::lined(input["plan"].as_str().unwrap_or_default())),
        t if ACCESS.iter().any(|a| t.ends_with(a)) => ("needs your OK", String::new()),
        _ => return None,
    })
}

/// What it wants to know, with what there is to choose from.
fn questions(input: &Value) -> String {
    let one = |q: &Value| {
        let labels = q["options"].as_array().into_iter().flatten();
        let labels: Vec<_> = labels.filter_map(|o| o["label"].as_str()).collect();
        format!("{}\n{}", q["question"].as_str().unwrap_or_default(), labels.join(" / "))
    };
    let all: Vec<_> = input["questions"].as_array().into_iter().flatten().map(one).collect();
    turn::plain(&all.join("\n"))
}

/// Its questions with what there is to choose from, if clicks can answer all of them.
fn choices(input: &Value) -> Option<Vec<(&str, Vec<&str>)>> {
    let list = input["questions"].as_array().filter(|l| !l.is_empty())?;
    let all: Vec<_> = list.iter().map(choice).collect::<Option<_>>()?;
    // the answers go by the words of the question
    let twice = (1..all.len()).any(|i| all[..i].iter().any(|(q, _)| *q == all[i].0));
    (!twice).then_some(all)
}

/// That takes a few short answers and nothing to look at.
fn choice(q: &Value) -> Option<(&str, Vec<&str>)> {
    let words = q["question"].as_str()?;
    let read = (1..=DETAIL).contains(&turn::plain(words).chars().count());
    let options = q["options"].as_array()?;
    let labels: Vec<_> = options.iter().filter_map(|o| o["label"].as_str()).collect();
    let plain = q["multiSelect"] != true && options.iter().all(|o| o["preview"].is_null());
    let whole = labels.iter().all(|l| !l.is_empty() && clean(l, ANSWER) == *l);
    // one more is for answering it there
    let fits = (1..ANSWERS).contains(&labels.len()) && labels.len() == options.len();
    (read && plain && whole && fits).then_some((words, labels))
}

/// One of its questions, with a click for each answer.
fn picks(agent: Agent, input: &Value, folder: &str, at: usize) -> Said {
    let all = choices(input);
    let count = all.as_ref().map_or(0, Vec::len);
    let of = if count > 1 { format!(" ({} of {count})", at + 1) } else { String::new() };
    let one = all.and_then(|all| all.into_iter().nth(at));
    let asks = one.is_some();
    let detail = one.as_ref().map_or_else(|| questions(input), |(words, _)| turn::plain(words));
    let labels = one.map_or(Vec::new(), |(_, labels)| labels).into_iter().chain([IN_TERMINAL]);
    let q = Question {
        title: format!("{} has a question{of}{}", agent.name(), place(folder)),
        detail,
        answers: labels.map(String::from).collect(),
        whole: true,
        logo: agent.logo(),
    };
    if asks { Said::Ask(q) } else { Said::Left(q) }
}

/// Its next question after so many answers, if there's another one.
pub fn next(agent: Agent, hook: &Value, answered: usize) -> Option<Said> {
    if hook["tool_name"] != ASKS {
        return None;
    }
    let input = &hook["tool_input"];
    let more = answered < choices(input)?.len();
    more.then(|| picks(agent, input, hook["cwd"].as_str().unwrap_or_default(), answered))
}

/// What to tell it after a click on each of these answers. Without anything it asks by
/// itself.
pub fn decide(hook: &Value, answers: &[usize]) -> Option<Value> {
    if hook["tool_name"] == ASKS {
        let mut input = hook["tool_input"].clone();
        let all = choices(&hook["tool_input"])?;
        let pick = |((q, labels), i): (&(&str, Vec<&str>), &usize)| {
            Some((q.to_string(), json!(labels.get(*i)?)))
        };
        let picked = all.iter().zip(answers).map(pick).collect::<Option<Map<_, _>>>()?;
        input["answers"] = Value::Object(picked);
        return Some(json!({ "behavior": "allow", "updatedInput": input }));
    }
    match answers {
        [0] => Some(json!({ "behavior": "allow" })),
        [1] => Some(json!({ "behavior": "deny", "message": "Denied on the island." })),
        _ => None,
    }
}

/// What to say when it asks there and not on the island: that it waits for you.
pub fn waits(agent: Agent, hook: &Value) -> Option<(Said, Origin)> {
    if hook["hook_event_name"] != "PermissionRequest" {
        return None;
    }
    let mut hook = hook.clone();
    hook["hook_event_name"] = json!(ASKS_THERE);
    hear(agent, &hook)
}

/// No hook of theirs is called that.
const ASKS_THERE: &str = "asks there";

/// If it ends with a question, that comes first, as it's what you're waited for with.
fn question_first(text: &str) -> Option<String> {
    let text = text.trim();
    let (before, last) = text.rsplit_once("\n\n").unwrap_or(("", text));
    let asks = last.trim_end_matches(['*', '_', ' ']).ends_with('?');
    asks.then(|| format!("{last}\n{before}"))
}

/// How much it may do by itself, in a word or two.
fn manner(name: &str) -> &str {
    match name {
        "default" => "Asks first",
        "acceptEdits" => "Edits freely",
        "plan" => "Only plans",
        "auto" => "Decides itself",
        "dontAsk" => "Only what’s allowed",
        "bypassPermissions" => "Never asks",
        other => other,
    }
}

/// How much it may do by itself.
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

/// What it asks for, and where that comes from. It's left to the terminal when
/// it can't be shown whole or there's more to it than is known here, because
/// nobody should allow what they can't see. Changes to files are left there too:
/// it shows them.
fn asks(agent: Agent, tool: &str, inputs: &Inputs, folder: &str, how: &str) -> (Said, Origin) {
    let (does, detail, right) = wants(tool, inputs);
    let asks = matches!(tool, "Bash" | "PowerShell" | "Read" | "WebFetch" | "WebSearch");
    // such as leaving its sandbox, which the command doesn't say
    let known = inputs.iter().all(|(n, _)| KNOWN.contains(&n.as_str()));
    // where Codex says why it asks
    let why = find(inputs, &["description"]);
    let detail = if agent == Agent::Codex && !why.is_empty() {
        format!("{detail} ({why})")
    } else {
        detail.to_owned()
    };
    let plain = !detail.chars().any(|c| c.is_control() || hidden(c));
    let fits = plain && (1..=SHOWN_WHOLE).contains(&detail.trim().chars().count());
    let q = Question {
        title: format!("{} wants to {does}{}", agent.name(), place(folder)),
        detail: clean(&detail, DETAIL),
        answers: ["Allow", "Deny", IN_TERMINAL].map(String::from).to_vec(),
        whole: true,
        logo: agent.logo(),
    };
    let (folder, mode) = (folder.into(), mode(how).into());
    let origin = Origin { folder, right, mode, ..Origin::default() };
    (if asks && known && fits { Said::Ask(q) } else { Said::Left(q) }, origin)
}

fn place(folder: &str) -> String {
    let last = clean(last(folder), 30);
    if last.is_empty() { last } else { format!(", in {last}") }
}

/// What the island should hear when an agent calls one of its hooks.
pub fn hear(agent: Agent, hook: &Value) -> Option<(Said, Origin)> {
    let word = |name: &str| hook[name].as_str().unwrap_or_default();
    let (name, folder, tool) = (agent.name(), word("cwd"), word("tool_name"));
    // Copilot has two names for it
    let chat = match [word("session_id"), word("sessionId")].concat().as_str() {
        "" => String::new(),
        id => clean(&format!("{}-{id}", agent.word()), 80),
    };
    let inputs = || texts(&hook["tool_input"]);
    // a helper has its own
    let model =
        if word("agent_id").is_empty() { turn::model(word("model")) } else { String::new() };
    let known = || Detail {
        model: model.clone(),
        manner: manner(word("permission_mode")).into(),
        ..Detail::default()
    };
    // the island may hear of a chat for the first time in the middle of a turn
    let title = || Some(clean(last(folder), 30)).filter(|t| !t.is_empty()).unwrap_or(name.into());
    let news = || News {
        id: chat.clone(),
        title: title(),
        chat: true,
        known: true,
        logo: agent.logo(),
        detail: known(),
        helper: clean(word("agent_id"), 80),
        ..News::default()
    };
    let turn = |state, does: &str, answer: String| {
        let words = format!("{name} {does}{}", place(folder));
        let runs = hook["background_tasks"].as_array().map_or(0, |a| a.len() as u32);
        let detail = Detail { answer, runs, ..known() };
        Said::Task(Box::new(News { state, words, detail, ..news() }))
    };
    let origin = Origin { folder: folder.into(), chat: chat.clone(), ..Origin::default() };
    let said = match word("hook_event_name") {
        "PermissionRequest" if tool == ASKS => picks(agent, &hook["tool_input"], folder, 0),
        "PermissionRequest" if hook["tool_input"].is_object() => {
            let (said, origin) = asks(agent, tool, &inputs(), folder, word("permission_mode"));
            return Some((said, Origin { chat, ..origin }));
        }
        "Notification" if agent == Agent::Copilot => {
            let words = turn::plain(word("message"));
            match word("notification_type") {
                "permission_prompt" => turn(State::Waiting, "needs your OK", words),
                "elicitation_dialog" => turn(State::Waiting, "has a question", words),
                _ => return None,
            }
        }
        "Notification" if word("notification_type") != "idle_prompt" => {
            let words = format!("{}{}", clean(word("message"), 46), place(folder));
            Said::Note { words, logo: agent.logo() }
        }
        "Stop" => {
            let text = word("last_assistant_message");
            match question_first(text) {
                Some(text) => turn(State::Done, "has a question", turn::lined(&text)),
                None => turn(State::Done, "is done", turn::lined(text)),
            }
        }
        _ if chat.is_empty() => return None,
        "UserPromptSubmit" => {
            let about = clean(word("session_title"), 60);
            let asked = turn::plain(&turn::typed(word("prompt")));
            let detail = Detail { asked, ..known() };
            Said::Task(Box::new(News { about, known: false, detail, ..news() }))
        }
        ASKS_THERE => match waiting(tool, &hook["tool_input"]) {
            Some((does, text)) => turn(State::Waiting, does, text),
            None => {
                let about = clean(&format!("Needs your OK: {}", doing(tool, &inputs())), 80);
                let words = format!("{name} needs your OK{}", place(folder));
                Said::Task(Box::new(News { state: State::Waiting, words, about, ..news() }))
            }
        },
        // it only says so afterwards, because it would wait for the island before each step
        event @ ("PostToolUse" | "PostToolUseFailure") if agent == Agent::Copilot => {
            let (tool, input) = translated(tool, &hook["tool_input"]);
            if tool == ASKS {
                return Some((Said::Task(Box::new(news())), origin));
            }
            let about = did(&doing(&tool, &texts(&input)));
            let failed = event == "PostToolUseFailure";
            let detail = Detail { failed, past: true, ..step(&tool, &input) };
            Said::Task(Box::new(News { about, detail, ..news() }))
        }
        "ErrorOccurred" if hook["recoverable"] != true => {
            let why = hook["error"]["message"].as_str().unwrap_or_default();
            turn(State::Failed, "stopped by an error", turn::plain(why))
        }
        // you answered, so it goes on
        "PostToolUse" => Said::Task(Box::new(news())),
        "PreToolUse" => match waiting(tool, &hook["tool_input"]) {
            Some((does, text)) => turn(State::Waiting, does, text),
            None => {
                let (d, about) = (step(tool, &hook["tool_input"]), doing(tool, &inputs()));
                let mut detail = Detail { model: known().model, manner: known().manner, ..d };
                // a helper has a plan of its own
                if !word("agent_id").is_empty() {
                    (detail.plan, detail.moves) = (Vec::new(), None);
                }
                Said::Task(Box::new(News { about, detail, ..news() }))
            }
        },
        "PostToolUseFailure" => {
            let detail = Detail { failed: true, ..known() };
            Said::Task(Box::new(News { about: doing(tool, &inputs()), detail, ..news() }))
        }
        "StopFailure" => {
            let why = word("last_assistant_message");
            let why = if why.is_empty() { word("error_details") } else { why };
            turn(State::Failed, "stopped by an error", turn::plain(why))
        }
        // you did that yourself, so there's nothing to say
        "Interrupt" | "SessionEnd" => Said::Drop(chat),
        _ => return None,
    };
    Some((said, origin))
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
    use serde_json::json;

    fn input(name: &str, v: &str) -> Vec<(String, String)> {
        vec![(name.to_owned(), v.to_owned())]
    }

    #[test]
    fn it_is_only_allowed_what_can_be_seen() {
        let ask =
            |tool, inputs: &[_]| asks(Agent::Claude, tool, inputs, r"C:\code\island", "default");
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

    #[test]
    fn codex_says_why() {
        let mut inputs = input("command", "npm install");
        inputs.push(("description".into(), "needs the network".into()));
        let (said, _) = asks(Agent::Codex, "Bash", &inputs, "/code/shop", "");
        let Said::Ask(q) = said else { panic!("{said:?}") };
        assert_eq!(q.title, "Codex wants to run, in shop");
        assert_eq!(q.detail, "npm install (needs the network)");
        let patch = "*** Begin Patch\n*** Update File: src/cart.ts\n@@\n-a\n+b\n*** End Patch";
        let (said, _) = asks(Agent::Codex, "apply_patch", &input("command", patch), "", "");
        let Said::Left(q) = said else { panic!("{said:?}") };
        assert_eq!((q.title.as_str(), q.detail.as_str()), ("Codex wants to change", "src/cart.ts"));
    }

    #[test]
    fn a_click_answers_its_question() {
        let hook = |tool: &str, input: Value| {
            json!({
                "hook_event_name": "PermissionRequest", "session_id": "7f",
                "cwd": "/code/shop", "tool_name": tool, "tool_input": input,
            })
        };
        let asks = |input: &Value| match hear(Agent::Claude, &hook(ASKS, input.clone())) {
            Some((Said::Ask(q), from)) if from.chat == "claude-7f" => Some(q),
            Some((Said::Left(_), _)) => None,
            other => panic!("{other:?}"),
        };
        let labels = [json!({ "label": "Push both" }), json!({ "label": "Not yet" })];
        let one = json!({ "question": "Push them?", "header": "Push", "options": labels });
        let input = json!({ "questions": [one] });
        let q = asks(&input).unwrap();
        assert_eq!(
            (q.title.as_str(), q.detail.as_str()),
            ("Claude has a question, in shop", "Push them?")
        );
        assert_eq!(q.answers, ["Push both", "Not yet", IN_TERMINAL]);
        let says = decide(&hook(ASKS, input.clone()), &[1]).unwrap();
        assert_eq!(says["behavior"], "allow");
        assert_eq!(says["updatedInput"]["questions"], input["questions"]);
        assert_eq!(says["updatedInput"]["answers"], json!({ "Push them?": "Not yet" }));
        assert_eq!(decide(&hook(ASKS, input.clone()), &[2]), None);
        assert_eq!(next(Agent::Claude, &hook(ASKS, input), 1), None);
        // several are asked one after the other
        let two =
            json!({ "question": "Where?", "options": [{ "label": "Here" }, { "label": "There" }] });
        let both = hook(ASKS, json!({ "questions": [one, two] }));
        assert_eq!(
            asks(&both["tool_input"]).unwrap().title,
            "Claude has a question (1 of 2), in shop"
        );
        let Some(Said::Ask(q)) = next(Agent::Claude, &both, 1) else { panic!() };
        assert_eq!(
            (q.title.as_str(), q.detail.as_str()),
            ("Claude has a question (2 of 2), in shop", "Where?")
        );
        assert_eq!(next(Agent::Claude, &both, 2), None);
        let says = decide(&both, &[0, 1]).unwrap();
        assert_eq!(
            says["updatedInput"]["answers"],
            json!({ "Push them?": "Push both", "Where?": "There" })
        );
        // the rest is asked there then
        assert!(decide(&both, &[0]).is_some() && decide(&both, &[0, 2]).is_none());
        // more than one click can say is asked there
        let with = |name: &str, v: Value| {
            let mut q = one.clone();
            q[name] = v;
            json!({ "questions": [q] })
        };
        let long = json!([{ "label": "x".repeat(ANSWER + 1) }]);
        let seen = json!([{ "label": "This", "preview": "a picture" }]);
        let many = json!((0..5).map(|i| json!({ "label": i.to_string() })).collect::<Vec<_>>());
        for input in [
            json!({ "questions": [one, one] }),
            json!({ "questions": [] }),
            with("multiSelect", json!(true)),
            with("options", long),
            with("options", seen),
            with("options", many),
            with("question", json!("")),
        ] {
            assert_eq!(asks(&input), None, "{input}");
        }
        // whether it may do something is still only that
        let run = hook("Bash", json!({ "command": "ls" }));
        assert_eq!(decide(&run, &[0]), Some(json!({ "behavior": "allow" })));
        assert_eq!(
            (decide(&run, &[1]).unwrap()["behavior"].as_str(), decide(&run, &[2])),
            (Some("deny"), None)
        );
        assert_eq!(next(Agent::Claude, &run, 1), None);
    }

    #[test]
    fn says_when_it_asks_there() {
        let waits = |tool: &str, input: Value| {
            let hook = json!({
                "hook_event_name": "PermissionRequest", "session_id": "7f", "agent_id": "a1",
                "cwd": "/code/shop", "tool_name": tool, "tool_input": input,
            });
            match waits(Agent::Claude, &hook) {
                Some((Said::Task(n), _)) if n.state == State::Waiting && n.known => {
                    assert_eq!((n.id.as_str(), n.helper.as_str()), ("claude-7f", "a1"));
                    (n.words, n.about, n.detail.answer)
                }
                other => panic!("{other:?}"),
            }
        };
        let (words, about, _) = waits("Edit", json!({ "file_path": "/code/shop/cart.ts" }));
        assert_eq!(
            (words.as_str(), about.as_str()),
            ("Claude needs your OK, in shop", "Needs your OK: Editing cart.ts")
        );
        let (_, about, _) = waits("Bash", json!({ "command": "a | b" }));
        assert_eq!(about, "Needs your OK: Running a command");
        let q = |words: &str| json!({ "question": words, "options": [{ "label": "Yes" }] });
        let (words, _, text) = waits(ASKS, json!({ "questions": [q("Now?"), q("Here?")] }));
        assert_eq!(
            (words.as_str(), text.as_str()),
            ("Claude has a question, in shop", "Now? Yes Here? Yes")
        );
        assert_eq!(
            waits("ExitPlanMode", json!({ "plan": "First" })).0,
            "Claude has a plan, in shop"
        );
        // only what it has to ask for
        let done = json!({ "hook_event_name": "Stop", "session_id": "7f" });
        assert_eq!(super::waits(Agent::Claude, &done), None);
    }

    #[test]
    fn tells_whose_turn_it_is() {
        let hear = |event: &str, tool: &str, input: Value| {
            let hook = json!({
                "session_id": "7f", "cwd": r"C:\code\shop", "hook_event_name": event,
                "tool_name": tool, "tool_input": input, "session_title": "Fix the cart",
                "prompt": "Fix *the* `cart`", "model": "claude-opus-4-8",
                "permission_mode": "plan", "last_assistant_message": "All **done**.",
                "background_tasks": [{ "id": "1" }], "error": "exit 1",
            });
            let (said, from) = super::hear(Agent::Claude, &hook)?;
            assert_eq!(Said::read(&said.write_from(&from)), Some(said.clone()));
            Some(said)
        };
        let task = |event: &str, tool: &str, input| match hear(event, tool, input) {
            Some(Said::Task(n)) => {
                assert!(n.chat && n.id == "claude-7f" && n.logo == Agent::Claude.logo());
                n
            }
            other => panic!("{other:?}"),
        };
        let n = task("UserPromptSubmit", "", Value::Null);
        assert_eq!((n.title.as_str(), n.about.as_str(), n.known), ("shop", "Fix the cart", false));
        let d = &n.detail;
        assert_eq!((d.asked.as_str(), d.model.as_str()), ("Fix *the* cart", "Opus 4.8"));
        assert_eq!(d.manner, "Only plans");
        for (tool, input, about) in [
            ("Bash", json!({ "command": "npm test" }), "Running npm test"),
            ("Bash", json!({ "command": "npm test\nls" }), "Running a command"),
            (
                "PowerShell",
                json!({ "command": "$a = 1; ls", "description": "List the files" }),
                "List the files",
            ),
            ("Edit", json!({ "file_path": r"C:\code\shop\src\cart.ts" }), "Editing cart.ts"),
            ("WebFetch", json!({ "url": "https://docs.rs/x/y?z" }), "Opening docs.rs"),
            ("Skill", json!({ "skill": "review" }), "Using review"),
            ("mcp__github__create_issue", json!({}), "Using github: create issue"),
            (
                "mcp__01234567-89ab-cdef-0123-456789abcdef__list-files",
                json!({}),
                "Using list files",
            ),
            ("mcp__app__update_plan", json!({}), "Making a plan"),
        ] {
            let n = task("PreToolUse", tool, input);
            assert_eq!((n.about.as_str(), n.state, n.known), (about, State::Busy, true));
            assert_eq!(n.title, "shop");
            assert!(n.words.is_empty());
        }
        let edit = json!({ "file_path": "a.ts", "old_string": "a\nb", "new_string": "a\nc\nd" });
        let d = task("PreToolUse", "Edit", edit).detail;
        let file = |path: &str, added, removed| Change { path: path.into(), added, removed };
        assert_eq!((d.step, d.files), (Some(Kind::Change), vec![file("a.ts", 2, 1)]));
        let patch = "*** Update File: a.ts\n+x\n-y\n+z\n*** Add File: b.ts\n+x";
        let d = task("PreToolUse", "apply_patch", json!({ "command": patch })).detail;
        assert_eq!(d.files, [file("a.ts", 2, 1), file("b.ts", 1, 0)]);
        for (tool, input) in [
            ("TodoWrite", json!({ "todos": [{ "content": "Fix it", "status": "in_progress" }] })),
            ("update_plan", json!({ "plan": [{ "step": "Fix it", "status": "in_progress" }] })),
            (
                "mcp__ccd_turn__update_plan",
                json!({ "items": [{ "content": "Fix it", "status": "in_progress" }] }),
            ),
        ] {
            let d = task("PreToolUse", tool, input).detail;
            assert_eq!(d.plan, [(Stand::Busy, "Fix it".into())]);
            assert_eq!((d.ends, d.moves), (tool.starts_with("mcp"), None));
        }
        let moves = |input| task("PreToolUse", "mcp__ccd_turn__update_plan", input).detail.moves;
        assert_eq!(moves(json!({ "advance": true })), Some(Moves::default()));
        let to = Moves { done: vec![1], start: Some(3) };
        assert_eq!(moves(json!({ "done": [1], "start": 3 })), Some(to));
        assert_eq!(task("PreToolUse", "TaskCreate", json!({ "subject": "x" })).detail.moves, None);
        let edits =
            json!({ "file_path": "a", "edits": [{ "new_string": "x" }, { "old_string": "y" }] });
        let d = task("PreToolUse", "MultiEdit", edits).detail;
        assert_eq!(d.files, [file("a", 1, 1)]);
        let n = task("PostToolUseFailure", "Bash", json!({ "command": "npm test" }));
        assert!(n.detail.failed && n.about == "Running npm test" && n.words.is_empty());
        let asks = json!({ "questions": [{ "question": "Which one?",
            "options": [{ "label": "Postgres" }, { "label": "SQLite" }] }] });
        let n = task("PreToolUse", "AskUserQuestion", asks);
        assert_eq!(n.detail.answer, "Which one? Postgres / SQLite");
        let n = task("PreToolUse", "AskUserQuestion", json!({ "questions": [] }));
        assert_eq!((n.words.as_str(), n.state), ("Claude has a question, in shop", State::Waiting));
        for (tool, words) in [
            ("ExitPlanMode", "Claude has a plan, in shop"),
            ("mcp__computer-use__request_access", "Claude needs your OK, in shop"),
        ] {
            let n = task("PreToolUse", tool, json!({}));
            assert_eq!((n.words.as_str(), n.state), (words, State::Waiting));
        }
        // that's for a file of someone else's
        assert_eq!(task("PreToolUse", "mcp__drive__request_access", json!({})).state, State::Busy);
        let n = task("PostToolUse", "AskUserQuestion", json!({}));
        assert!(n.state == State::Busy && n.known && n.words.is_empty());
        let n = task("Stop", "", Value::Null);
        assert_eq!((n.words.as_str(), n.state), ("Claude is done, in shop", State::Done));
        assert_eq!((n.detail.answer.as_str(), n.detail.runs), ("All done.", 1));
        assert_eq!(
            question_first("I built it.\n\n**Push it?**").unwrap(),
            "**Push it?**\nI built it."
        );
        assert!(question_first("Why? Because.").is_none() && question_first("").is_none());
        assert_eq!(task("StopFailure", "", Value::Null).state, State::Failed);
        for event in ["SessionEnd", "Interrupt"] {
            assert_eq!(hear(event, "", Value::Null), Some(Said::Drop("claude-7f".into())));
        }
        assert_eq!(hear("SessionStart", "", Value::Null), None);
        assert_eq!(super::hear(Agent::Codex, &json!({ "hook_event_name": "PreToolUse" })), None);
        // what the app writes isn't what you asked
        let prompt = "<system-reminder>\nBe brief.\n</system-reminder>\nFix **it**";
        let asks = json!({ "hook_event_name": "UserPromptSubmit", "session_id": "7f",
            "cwd": "/code/shop", "prompt": prompt });
        let Some((Said::Task(n), _)) = super::hear(Agent::Claude, &asks) else { panic!() };
        assert_eq!(n.detail.asked, "Fix it");
        // whoever calls without one can still be done
        let bare = super::hear(Agent::Codex, &json!({ "hook_event_name": "Stop" }));
        assert!(matches!(bare, Some((Said::Task(n), _)) if n.words == "Codex is done"));
    }

    #[test]
    fn copilot_tells_what_it_did() {
        let hear = |event: &str, more: Value| {
            let mut hook = json!({ "hook_event_name": event, "session_id": "7f",
                "timestamp": "2026-12-27T18:00:00Z", "cwd": r"C:\code\shop" });
            hook.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            let (said, from) = super::hear(Agent::Copilot, &hook)?;
            assert_eq!(Said::read(&said.write_from(&from)), Some(said.clone()));
            Some(said)
        };
        let task = |event: &str, more: Value| match hear(event, more) {
            Some(Said::Task(n)) if n.id == "copilot-7f" && n.chat => n,
            other => panic!("{other:?}"),
        };
        let n = task("UserPromptSubmit", json!({ "prompt": "Fix the cart" }));
        assert_eq!((n.detail.asked.as_str(), n.title.as_str()), ("Fix the cart", "shop"));
        // by its own name or by that of Claude
        for (tool, input, about, kind) in [
            ("powershell", json!({ "command": "npm test" }), "Ran npm test", Kind::Run),
            ("Bash", json!({ "command": "a | b", "description": "Run it" }), "Run it", Kind::Run),
            ("view", json!({ "path": r"C:\code\shop\cart.ts" }), "Read cart.ts", Kind::Read),
            ("rg", json!({ "pattern": "total", "paths": "." }), "Looked for total", Kind::Look),
            ("web_fetch", json!({ "url": "https://docs.rs/x" }), "Opened docs.rs", Kind::Web),
            ("task", json!({ "prompt": "x" }), "Sent out a helper", Kind::Helper),
            ("github-list", json!({}), "Used github-list", Kind::Other),
        ] {
            let n = task("PostToolUse", json!({ "tool_name": tool, "tool_input": input }));
            assert_eq!((n.about.as_str(), n.detail.step), (about, Some(kind)));
            assert!(n.state == State::Busy && n.known && n.detail.past && !n.detail.failed);
        }
        let file = |added, removed| Change { path: "a.ts".into(), added, removed };
        let edit = json!({ "path": "a.ts", "old_str": "a\nb", "new_str": "a\nc\nd" });
        let patch = json!("*** Begin Patch\n*** Update File: a.ts\n-b\n+c\n+d");
        for (tool, input) in [("edit", edit), ("Edit", patch)] {
            let n = task("PostToolUse", json!({ "tool_name": tool, "tool_input": input }));
            assert_eq!((n.about.as_str(), &n.detail.files[..]), ("Edited a.ts", &[file(2, 1)][..]));
        }
        let run = json!({ "tool_name": "bash", "tool_input": { "command": "npm test" } });
        assert!(task("PostToolUseFailure", run).detail.failed);
        // you answered
        let n = task("PostToolUse", json!({ "tool_name": "ask_user", "tool_input": {} }));
        assert!(n.state == State::Busy && n.about.is_empty() && n.detail.step.is_none());
        for (kind, words) in [
            ("permission_prompt", "Copilot needs your OK, in shop"),
            ("elicitation_dialog", "Copilot has a question, in shop"),
        ] {
            let more = json!({ "notification_type": kind, "message": "Really?" });
            let n = task("Notification", more);
            assert_eq!((n.words.as_str(), n.state), (words, State::Waiting));
            assert_eq!(n.detail.answer, "Really?");
        }
        let idle = json!({ "notification_type": "agent_idle", "message": "x" });
        assert_eq!(hear("Notification", idle), None);
        let n = task("Stop", json!({ "last_assistant_message": "Fixed.\n\nPush it?" }));
        assert_eq!((n.words.as_str(), n.state), ("Copilot has a question, in shop", State::Done));
        let error =
            |again: bool| json!({ "error": { "message": "No quota" }, "recoverable": again });
        let n = task("ErrorOccurred", error(false));
        assert_eq!((n.state, n.detail.answer.as_str()), (State::Failed, "No quota"));
        assert_eq!(hear("ErrorOccurred", error(true)), None);
        assert_eq!(hear("SessionEnd", json!({})), Some(Said::Drop("copilot-7f".into())));
        // here it has the other name
        let other = json!({ "hook_event_name": "Notification", "sessionId": "7f",
            "notification_type": "permission_prompt" });
        let Some((Said::Task(n), _)) = super::hear(Agent::Copilot, &other) else { panic!() };
        assert_eq!(n.id, "copilot-7f");
    }

    #[test]
    fn finds_the_last_answer_of_copilot() {
        let line = |kind: &str, data: Value| json!({ "type": kind, "data": data }).to_string();
        let says = |words: &str| line("assistant.message", json!({ "content": words }));
        let helper = json!({ "content": "From a helper", "parentToolCallId": "1" });
        let mut all = vec![
            line("user.message", json!({ "content": "One" })),
            says("First."),
            line("user.message", json!({ "content": "Two" })),
            says("Second."),
            says(""),
            line("assistant.message", helper),
            "{ half a li".into(),
        ];
        assert_eq!(last_answer(&all.join("\n")).as_deref(), Some("Second."));
        // an older answer isn't one to this
        all.push(line("user.message", json!({ "content": "Three" })));
        assert_eq!(last_answer(&all.join("\n")), None);
        assert_eq!(last_answer(""), None);
    }
}
