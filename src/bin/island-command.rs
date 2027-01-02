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
    use std::fs::File;
    use std::io::{Read, Seek, SeekFrom};
    use std::path::{Path, PathBuf};
    use std::process::Command as Program;

    use island::chats::agents::{self, Agent};
    use island::pc::marks::Logo;
    use island::program::call::Call;
    use island::program::talk::{self, Command, HELP, Origin, Reply, Said};
    use island::program::tasks::News;
    use serde_json::{Value, json};

    /// It ends with this when nobody could be asked, or what was typed makes no
    /// sense.
    const NOBODY: i32 = 2;

    pub fn main() -> i32 {
        let words: Vec<_> =
            env::args_os().skip(1).map(|w| w.to_string_lossy().into_owned()).collect();
        match talk::command(&words) {
            Ok(Command::Help) => print!("{HELP}"),
            Ok(Command::Version) => println!("island {}", island::program::update::name()),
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
            Ok(Command::Hook(agent)) => hook(agent),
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
        let news =
            News { id: id.clone(), title: title.clone(), held: true, logo, ..News::default() };
        let start = Said::Task(Box::new(news));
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

    /// The end of the file is enough, as those of long chats are large.
    fn answer_in(file: &str) -> Option<String> {
        const END: u64 = 2 << 20;
        let mut file = File::open(file).ok()?;
        let from = file.metadata().ok()?.len().saturating_sub(END);
        file.seek(SeekFrom::Start(from)).ok()?;
        let mut text = Vec::new();
        file.take(END).read_to_end(&mut text).ok()?;
        agents::last_answer(&String::from_utf8_lossy(&text))
    }

    /// Answers a hook of Claude Code, Codex or Copilot. Without any output they ask in the
    /// terminal, as they do without the hook, so that's what happens whenever in
    /// doubt.
    fn hook(agent: Agent) {
        let mut text = String::new();
        if std::io::stdin().take(4 << 20).read_to_string(&mut text).is_err() {
            return;
        }
        let Ok(mut hook) = serde_json::from_str::<Value>(&text) else { return };
        if agent == Agent::Copilot && hook["hook_event_name"] == "Stop" {
            let answer = hook["transcript_path"].as_str().and_then(answer_in);
            hook["last_assistant_message"] = json!(answer);
        }
        let Some((said, from)) = agents::hear(agent, &hook) else { return };
        let Ok(mut call) = Call::new() else { return };
        let (mut said, mut answers) = (said, Vec::new());
        let decision = loop {
            match call.say(&said, &from) {
                // nothing else is answered
                Ok(Reply::Answer(i)) if matches!(said, Said::Ask(_)) => answers.push(i),
                Ok(_) => {
                    if let Some((news, from)) = agents::waits(agent, &hook) {
                        let _ = call.say(&news, &from);
                    }
                    return;
                }
                Err(_) => return,
            }
            let Some(decision) = agents::decide(&hook, &answers) else { return };
            match agents::next(agent, &hook, answers.len()) {
                Some(more) => said = more,
                None => break decision,
            }
        };
        let out = json!({ "hookEventName": "PermissionRequest", "decision": decision });
        println!("{}", json!({ "hookSpecificOutput": out }));
    }
}
