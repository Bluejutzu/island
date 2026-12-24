//! Adds the island to the settings file of Claude Code, and takes it out again.
//! Everything else in there stays as it is.

use serde_json::{Map, Value, json};

/// When Claude Code calls: before it does something it has to ask for, and when
/// it's done.
const EVENTS: [&str; 2] = ["PermissionRequest", "Stop"];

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
fn is_ours(hook: &Value) -> bool {
    let Some(program) = hook["command"].as_str().and_then(|c| c.trim().strip_suffix(" claude"))
    else {
        return false;
    };
    let file = program.trim_matches('"').rsplit(['/', '\\']).next().unwrap_or_default();
    let file = file.to_ascii_lowercase();
    matches!(file.trim_end_matches(".exe"), "island" | "island-command")
}

fn has_ours(event: &Value) -> bool {
    let groups = event.as_array().into_iter().flatten();
    groups.filter_map(|g| g["hooks"].as_array()).flatten().any(is_ours)
}

/// Whether Claude Code asks on the island, or `None` if the file makes no sense.
pub fn connected(text: &str) -> Option<bool> {
    let all = read(text)?;
    Some(all.get("hooks").is_some_and(|h| has_ours(&h[EVENTS[0]])))
}

/// The file with the island in it, or `None` if it can't be added.
pub fn connect(text: &str, command: &str) -> Option<String> {
    let mut all = read(text)?;
    let hooks = all.entry("hooks").or_insert_with(|| json!({})).as_object_mut()?;
    for event in EVENTS {
        let groups = hooks.entry(event).or_insert_with(|| json!([]));
        if !has_ours(groups) {
            let ours = json!({ "hooks": [{ "type": "command", "command": command }] });
            groups.as_array_mut()?.push(ours);
        }
    }
    write(all)
}

/// The file without the island.
pub fn disconnect(text: &str) -> Option<String> {
    let mut all = read(text)?;
    if let Some(hooks) = all.get_mut("hooks").and_then(Value::as_object_mut) {
        let mut emptied = Vec::new();
        for (event, groups) in hooks.iter_mut().filter(|(_, g)| has_ours(g)) {
            let Some(groups) = groups.as_array_mut() else { continue };
            groups.retain_mut(|g| {
                let Some(list) = g["hooks"].as_array_mut() else { return true };
                let before = list.len();
                list.retain(|h| !is_ours(h));
                before == list.len() || !list.is_empty()
            });
            if groups.is_empty() {
                emptied.push(event.clone());
            }
        }
        emptied.iter().for_each(|e| _ = hooks.shift_remove(e));
        if hooks.is_empty() && !emptied.is_empty() {
            all.shift_remove("hooks");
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

    #[test]
    fn comes_and_goes_without_a_trace() {
        for (before, after) in [("", "{}\n"), ("{}", "{}\n"), (THEIRS, THEIRS)] {
            assert_eq!(connected(before), Some(false));
            let with = connect(before, "island claude").unwrap();
            assert_eq!(connected(&with), Some(true));
            // twice is once
            assert_eq!(connect(&with, "island claude").as_ref(), Some(&with));
            assert_eq!(disconnect(&with).as_deref(), Some(after));
        }
        let with = connect(THEIRS, "island claude").unwrap();
        assert!(with.contains("say claude") && with.find("model") < with.find("\"a\""));
    }

    #[test]
    fn knows_its_own_command() {
        for (command, ours) in [
            ("island claude", true),
            ("\"C:/Users/me/My Apps/island-command.exe\" claude", true),
            (r"C:\bin\Island.exe claude", true),
            ("say island claude", false),
            ("island", false),
            ("islands claude", false),
        ] {
            assert_eq!(is_ours(&json!({ "command": command })), ours, "{command}");
        }
    }

    #[test]
    fn leaves_what_it_does_not_understand() {
        for text in ["[]", "{ // no", r#"{"hooks": 5}"#, r#"{"hooks": {"Stop": "x"}}"#] {
            assert_eq!(connect(text, "island claude"), None, "{text}");
        }
        assert_eq!(connected("nonsense"), None);
        let odd = r#"{"hooks":{"Stop":[{"matcher":"x"},7]}}"#;
        assert!(connect(odd, "island claude").is_some());
        assert_eq!(read(&disconnect(odd).unwrap()), read(odd));
    }
}
