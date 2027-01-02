//! Adds the island to the settings of Claude Code, Codex and Copilot, and takes it out
//! again. Everything else in there stays as it is.

use serde_json::{Map, Value, json};

use crate::chats::agents::{Agent, WAITS};
use crate::program::update::Version;

/// How long they wait for the island, in seconds. It answers right away, except
/// when it asks you.
const SOON: u32 = 5;
/// Codex wants to be quicker than that at the end.
const SOONER: u32 = 3;

/// When they call: before they do something they have to ask for, and whenever
/// it's someone else's turn.
///
/// `stops` is whether it knows of a hook for being interrupted. A Claude Code that
/// doesn't would complain about it whenever it starts.
fn events(agent: Agent, stops: bool) -> Vec<(&'static str, Value)> {
    let soon = || json!({ "timeout": SOON });
    let sooner = || json!({ "timeout": SOONER });
    // nobody should wait for the island before each step
    let aside = json!({ "timeout": SOON, "async": true });
    if agent == Agent::Copilot {
        // it can't call aside, and one that fails before a step would forbid that step
        return vec![
            ("Stop", soon()),
            ("UserPromptSubmit", soon()),
            ("PostToolUse", soon()),
            ("PostToolUseFailure", soon()),
            (TELLS, soon()),
            ("ErrorOccurred", soon()),
            ("SessionEnd", soon()),
        ];
    }
    // the island may be gone some day, which shouldn't hold anyone up
    let ask = if agent == Agent::Claude { json!({ "onFailure": "continue" }) } else { json!({}) };
    let mut list = vec![
        ("PermissionRequest", ask),
        ("Stop", soon()),
        ("UserPromptSubmit", soon()),
        ("PreToolUse", aside.clone()),
        ("SessionEnd", sooner()),
    ];
    if stops {
        list.push(("Interrupt", sooner()));
    }
    if agent == Agent::Claude {
        list.push(("StopFailure", soon()));
        list.push(("PostToolUseFailure", aside.clone()));
        list.push((ANSWERED, aside));
    }
    list
}

/// This one is only for those of its tools that wait for you.
const ANSWERED: &str = "PostToolUse";
/// Copilot tells many things with this one, and this is what's worth a call.
const TELLS: &str = "Notification";
const WORTH: &str = "permission_prompt|elicitation_dialog";

/// Whether this version of Claude Code can say that it was interrupted.
pub fn knows_stops(version: Version) -> bool {
    version >= Version(2, 1, 335)
}

/// How the island's command is started.
#[derive(Clone, Debug, PartialEq)]
pub enum Program {
    /// By a name every shell knows.
    Named(&'static str),
    /// By its file, without a shell.
    File(String),
}

impl Program {
    fn hook(&self, agent: Agent, how: Value) -> Value {
        let word = agent.word();
        let mut hook = match self {
            // without a shell, which would take longer than the island. The one in VS Code
            // reads the same file, and leaves out those
            _ if agent == Agent::Copilot => {
                let file = match self {
                    Self::Named(name) => name,
                    Self::File(f) => f.as_str(),
                };
                json!({ "type": "command", "exec": file, "args": [word] })
            }
            Self::Named(name) => json!({ "type": "command", "command": format!("{name} {word}") }),
            Self::File(f) if agent == Agent::Claude => {
                json!({ "type": "command", "command": f, "args": [word] })
            }
            Self::File(f) => json!({ "type": "command", "command": format!("\"{f}\" {word}") }),
        };
        if let (Some(hook), Value::Object(how)) = (hook.as_object_mut(), how) {
            hook.extend(how);
        }
        hook
    }
}

/// How much of it is in there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connected {
    No,
    /// An older version did that, which knew less.
    Partly,
    Yes,
}

fn read(text: &str) -> Option<Map<String, Value>> {
    let text = text.trim_start_matches('\u{feff}').trim();
    if text.is_empty() {
        return Some(Map::new());
    }
    match serde_json::from_str(text).ok()? {
        Value::Object(all) => Some(all),
        _ => None,
    }
}

/// `island claude`, or the same with the whole name of its file.
fn is_ours(hook: &Value, agent: Agent) -> bool {
    let command = hook["command"].as_str().or(hook["exec"].as_str()).unwrap_or_default().trim();
    let program = if hook["args"] == json!([agent.word()]) {
        command
    } else {
        match command.strip_suffix(agent.word()).and_then(|c| c.strip_suffix(' ')) {
            Some(program) => program,
            None => return false,
        }
    };
    let file = program.trim_matches('"').rsplit(['/', '\\']).next().unwrap_or_default();
    let file = file.to_ascii_lowercase();
    matches!(file.trim_end_matches(".exe"), "island" | "island-command")
}

fn has_ours(event: &Value, agent: Agent) -> bool {
    let mut groups = event.as_array().into_iter().flatten();
    // those of Copilot aren't in groups
    let ours = |g: &Value| g["hooks"].as_array().into_iter().flatten().any(|h| is_ours(h, agent));
    groups.any(|g| is_ours(g, agent) || ours(g))
}

/// Whether it asks on the island, or `None` if the file makes no sense.
pub fn connected(text: &str, agent: Agent, stops: bool) -> Option<Connected> {
    let all = read(text)?;
    let Some(hooks) = all.get("hooks") else { return Some(Connected::No) };
    let has = |e: &str| has_ours(&hooks[e], agent);
    let all = events(agent, stops);
    Some(if !has(all[0].0) {
        Connected::No
    } else if all.iter().all(|(e, _)| has(e)) {
        Connected::Yes
    } else {
        Connected::Partly
    })
}

/// The file with the island in it, or `None` if it can't be added.
pub fn connect(text: &str, agent: Agent, program: &Program, stops: bool) -> Option<String> {
    let mut all = read(text)?;
    if agent == Agent::Copilot {
        all.entry("version").or_insert(json!(1));
    }
    let hooks = all.entry("hooks").or_insert_with(|| json!({})).as_object_mut()?;
    for (event, how) in events(agent, stops) {
        let groups = hooks.entry(event).or_insert_with(|| json!([]));
        if !has_ours(groups, agent) {
            let hook = program.hook(agent, how);
            let copilot = agent == Agent::Copilot;
            let mut group = if copilot { hook } else { json!({ "hooks": [hook] }) };
            if event == TELLS {
                group["matcher"] = json!(WORTH);
            } else if event == ANSWERED && !copilot {
                group["matcher"] = json!(WAITS);
            }
            groups.as_array_mut()?.push(group);
        }
    }
    write(all)
}

/// The file without the island.
pub fn disconnect(text: &str, agent: Agent) -> Option<String> {
    let mut all = read(text)?;
    if let Some(hooks) = all.get_mut("hooks").and_then(Value::as_object_mut) {
        let mut emptied = Vec::new();
        for (event, groups) in hooks.iter_mut().filter(|(_, g)| has_ours(g, agent)) {
            let Some(groups) = groups.as_array_mut() else { continue };
            groups.retain_mut(|g| {
                if is_ours(g, agent) {
                    return false;
                }
                let list = g.get_mut("hooks").and_then(Value::as_array_mut);
                let Some(list) = list else { return true };
                let before = list.len();
                list.retain(|h| !is_ours(h, agent));
                before == list.len() || !list.is_empty()
            });
            if groups.is_empty() {
                emptied.push(event.clone());
            }
        }
        emptied.iter().for_each(|e| _ = hooks.shift_remove(e));
        if hooks.is_empty() && !emptied.is_empty() {
            all.shift_remove("hooks");
            if agent == Agent::Copilot {
                all.shift_remove("version");
            }
        }
    }
    write(all)
}

fn write(all: Map<String, Value>) -> Option<String> {
    serde_json::to_string_pretty(&Value::Object(all)).ok().map(|t| t + "\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEIRS: &str = r#"{
  "model": "opus",
  "hooks": {
    "Stop": [
      {
        "hooks": [
          {
            "type": "command",
            "command": "say claude"
          }
        ]
      }
    ]
  },
  "a": 1
}
"#;

    const NAMED: Program = Program::Named("island");

    #[test]
    fn comes_and_goes_without_a_trace() {
        for agent in Agent::ALL {
            for program in [NAMED, Program::File("C:/My Apps/island-command.exe".into())] {
                for (before, after) in [("", "{}\n"), ("{}", "{}\n"), (THEIRS, THEIRS)] {
                    // that one has a file of its own
                    if agent == Agent::Copilot && before == THEIRS {
                        continue;
                    }
                    assert_eq!(connected(before, agent, true), Some(Connected::No));
                    let with = connect(before, agent, &program, true).unwrap();
                    assert_eq!(connected(&with, agent, true), Some(Connected::Yes));
                    // twice is once
                    assert_eq!(connect(&with, agent, &program, true).as_ref(), Some(&with));
                    assert_eq!(disconnect(&with, agent).as_deref(), Some(after));
                    // one isn't the other
                    let other = Agent::ALL.into_iter().find(|a| *a != agent).unwrap();
                    assert_eq!(connected(&with, other, true), Some(Connected::No));
                }
            }
        }
        let with = connect(THEIRS, Agent::Claude, &NAMED, true).unwrap();
        assert!(with.contains("say claude") && with.find("model") < with.find("\"a\""));
        // it needn't hear of each step twice
        assert_eq!(with.matches("matcher").count(), 1);
    }

    #[test]
    fn learns_what_is_new() {
        // one that would complain gets everything but that
        let less = connect("", Agent::Claude, &NAMED, false).unwrap();
        assert!(!less.contains("Interrupt") && less.contains("StopFailure"));
        assert_eq!(connected(&less, Agent::Claude, false), Some(Connected::Yes));
        assert_eq!(connected(&less, Agent::Claude, true), Some(Connected::Partly));
        let knows = |v: &str| knows_stops(Version::parse(v).unwrap());
        assert!(knows("2.1.335") && knows("2.2.0") && !knows("2.1.99"));
        // what version 0.1 wrote
        let hook = json!([{ "hooks": [{ "type": "command", "command": "island claude" }] }]);
        let old = json!({ "hooks": { "PermissionRequest": hook, "Stop": hook } }).to_string();
        assert_eq!(connected(&old, Agent::Claude, true), Some(Connected::Partly));
        let new = connect(&old, Agent::Claude, &NAMED, true).unwrap();
        assert_eq!(connected(&new, Agent::Claude, true), Some(Connected::Yes));
        assert_eq!(new.matches("island claude").count(), events(Agent::Claude, true).len());
        assert_eq!(disconnect(&new, Agent::Claude).as_deref(), Some("{}\n"));
    }

    #[test]
    fn only_a_question_may_take_long() {
        for agent in Agent::ALL {
            for (event, how) in events(agent, true) {
                assert_eq!(how["timeout"].is_null(), event == "PermissionRequest", "{event}");
                let aside = agent != Agent::Copilot && event.contains("ToolUse");
                assert_eq!(how["async"] == true, aside, "{event}");
            }
        }
    }

    #[test]
    fn copilot_has_its_own_way() {
        let file = Program::File("C:/My Apps/island-command.exe".into());
        let with = connect("", Agent::Copilot, &file, false).unwrap();
        let all: Value = serde_json::from_str(&with).unwrap();
        assert_eq!(all["version"], 1);
        let own = json!({ "type": "command", "exec": "C:/My Apps/island-command.exe",
            "args": ["copilot"], "timeout": SOON });
        assert_eq!(all["hooks"]["Stop"], json!([own]));
        assert_eq!(all["hooks"][TELLS][0]["matcher"], WORTH);
        // it would ask for what's allowed, or hold up each step
        assert!(!with.contains("PermissionRequest") && !with.contains("PreToolUse"));
        let more = with.replace("\"Stop\": [", "\"Stop\": [ { \"command\": \"say done\" },");
        let left = read(&disconnect(&more, Agent::Copilot).unwrap()).unwrap();
        assert_eq!(left["hooks"], json!({ "Stop": [{ "command": "say done" }] }));
    }

    #[test]
    fn knows_its_own_command() {
        for (command, ours) in [
            ("island claude", true),
            ("\"C:/Users/me/My Apps/island-command.exe\" claude", true),
            (r"C:\bin\Island.exe claude", true),
            ("say island claude", false),
            ("island", false),
            ("island codex", false),
            ("islands claude", false),
        ] {
            let hook = json!({ "command": command });
            assert_eq!(is_ours(&hook, Agent::Claude), ours, "{command}");
        }
        let file = json!({ "command": "C:/x/island-command.exe", "args": ["codex"] });
        assert!(is_ours(&file, Agent::Codex) && !is_ours(&file, Agent::Claude));
    }

    #[test]
    fn leaves_what_it_does_not_understand() {
        for text in ["[]", "{ // no", r#"{"hooks": 5}"#, r#"{"hooks": {"Stop": "x"}}"#] {
            assert_eq!(connect(text, Agent::Claude, &NAMED, true), None, "{text}");
        }
        assert_eq!(connected("nonsense", Agent::Claude, true), None);
        let odd = r#"{"hooks":{"Stop":[{"matcher":"x"},7]}}"#;
        assert!(connect(odd, Agent::Claude, &NAMED, true).is_some());
        assert_eq!(read(&disconnect(odd, Agent::Claude).unwrap()), read(odd));
    }
}
