//! What's installed as the `island` command. It passes on what you type to the
//! island that's running.

#[cfg(not(windows))]
fn main() {
    eprintln!("Island only runs on Windows.");
}

#[cfg(windows)]
fn main() {
    std::process::exit(command::main());
}

#[cfg(windows)]
mod command {
    use std::env;
    use std::io::Read;
    use std::path::{Path, PathBuf};
    use std::process::Command as Program;

    use island::call::Call;
    use island::marks::Logo;
    use island::talk::{self, Command, HELP, Origin, Reply, Said};
    use island::tasks::News;
    use serde_json::{Value, json};

    /// It ends with this when nobody could be asked, or what was typed makes no
    /// sense.
    const NOBODY: i32 = 2;

    pub fn main() -> i32 {
        let words: Vec<_> =
            env::args_os().skip(1).map(|w| w.to_string_lossy().into_owned()).collect();
        match talk::command(&words) {
            Ok(Command::Help) => print!("{HELP}"),
            Ok(Command::Version) => println!("island {}", island::update::Version::this()),
            Ok(Command::Say(said)) => match say(&said) {
                Ok(Reply::Ok) => {}
                Ok(_) => return wrong("The island couldn't do that."),
                Err(_) => return wrong("The island isn't running."),
            },
            Ok(Command::Ask(question)) => match say(&Said::Ask(question.clone())) {
                Ok(Reply::Answer(i)) if i < question.answers.len() => {
                    println!("{}", question.answers[i]);
                    return (i > 0) as i32;
                }
                Ok(_) => return wrong("The island couldn't ask that now."),
                Err(_) => return wrong("The island isn't running."),
            },
            Ok(Command::Run { title, program, logo }) => return run(title, &program, logo),
            Ok(Command::Claude) => claude(),
            Err(e) => return wrong(&e),
        }
        0
    }

    fn wrong(words: &str) -> i32 {
        eprintln!("{words}");
        NOBODY
    }

    fn say(said: &Said) -> std::io::Result<Reply> {
        Call::new()?.say(said, &here())
    }

    fn here() -> Origin {
        let folder = env::current_dir().unwrap_or_default();
        Origin { folder: folder.to_string_lossy().into_owned(), ..Origin::default() }
    }

    /// Runs a program as if it was started without us, and ends like it does.
    fn run(title: String, program: &[String], logo: Option<Logo>) -> i32 {
        let id = format!("run-{}", std::process::id());
        let file = find(&program[0]);
        let logo = logo.or_else(|| Logo::read(&file.to_string_lossy()));
        let news = News { id: id.clone(), title: title.clone(), part: None, held: true, logo };
        let start = Said::Task(news);
        // it runs just as well without an island
        let mut call = Call::new().ok().and_then(|mut c| c.say(&start, &here()).ok().map(|_| c));
        let code = match Program::new(file).args(&program[1..]).status() {
            Ok(s) => s.code().unwrap_or(1),
            Err(e) => {
                eprintln!("{}: {e}", program[0]);
                127
            }
        };
        if let Some(c) = &mut call {
            let well = code == 0;
            let end = Said::End { id, words: talk::ended(&title, well), well, logo: None };
            let _ = c.say(&end, &here());
        }
        code
    }

    /// `npm` and many others are scripts, which have to be called by their whole
    /// name.
    fn find(name: &str) -> PathBuf {
        let path = Path::new(name);
        if path.extension().is_some() || path.components().count() > 1 {
            return path.into();
        }
        let folders = env::var_os("PATH").unwrap_or_default();
        let kinds = ["exe", "com", "cmd", "bat"];
        let all =
            env::split_paths(&folders).flat_map(|f| kinds.map(|k| f.join(name).with_extension(k)));
        all.into_iter().find(|f| f.is_file()).unwrap_or_else(|| path.into())
    }

    /// Answers a hook of Claude Code. Without any output it asks in the terminal,
    /// as it does without the hook, so that's what happens whenever in doubt.
    fn claude() {
        let mut text = String::new();
        if std::io::stdin().take(1 << 20).read_to_string(&mut text).is_err() {
            return;
        }
        let Ok(hook) = serde_json::from_str::<Value>(&text) else { return };
        let word = |name: &str| hook[name].as_str().unwrap_or_default();
        let whole = word("cwd");
        let note = |words| {
            let from = Origin { folder: whole.into(), ..Origin::default() };
            Call::new()?.say(&Said::Note { words, logo: talk::claudes() }, &from)
        };
        let folder = Path::new(whole).file_name();
        let folder = folder.map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        match word("hook_event_name") {
            "PermissionRequest" => {
                let Some(input) = hook["tool_input"].as_object() else { return };
                let as_text = |v: &Value| v.as_str().map_or_else(|| v.to_string(), String::from);
                let input: Vec<_> = input.iter().map(|(n, v)| (n.clone(), as_text(v))).collect();
                let (said, from) =
                    talk::claude(word("tool_name"), &input, whole, word("permission_mode"));
                let decision = match Call::new().and_then(|mut c| c.say(&said, &from)) {
                    Ok(Reply::Answer(0)) => json!({ "behavior": "allow" }),
                    Ok(Reply::Answer(1)) => {
                        json!({ "behavior": "deny", "message": "Denied on the island." })
                    }
                    _ => return,
                };
                let event = "PermissionRequest";
                let out = json!({ "hookEventName": event, "decision": decision });
                println!("{}", json!({ "hookSpecificOutput": out }));
            }
            "Stop" => {
                let place = if folder.is_empty() { folder } else { format!(", in {folder}") };
                let _ = note(format!("Claude is done{place}"));
            }
            "Notification" => {
                let _ = note(word("message").into());
            }
            _ => {}
        }
    }
}
