//! How things are called in the detailed log. It says what happened and why, but never
//! what someone wrote, listens to or is told.

use crate::chats::agents::Agent;
use crate::program::talk::Said;
use crate::program::tasks::State;

/// Sites it asks for the same things on every PC. Any other could be someone's own.
const SITES: [&str; 20] = [
    "bing.com",
    "clashgram.org",
    "deezer.com",
    "dzcdn.net",
    "ecb.europa.eu",
    "genius.com",
    "github.com",
    "githubusercontent.com",
    "gitlab.com",
    "googleapis.com",
    "graph.microsoft.com",
    "kworb.net",
    "login.microsoftonline.com",
    "lrclib.net",
    "ntfy.sh",
    "open-meteo.com",
    "openstreetmap.org",
    "spotify.com",
    "twitch.tv",
    "wikipedia.org",
];

pub fn site(host: &str) -> &str {
    let known = |s: &str| host.strip_suffix(s).is_some_and(|h| h.is_empty() || h.ends_with('.'));
    if SITES.iter().any(|s| known(s)) { host } else { "another site" }
}

/// `Open(Player(Layout { .. }))` is `Open Player`.
pub fn bare(debug: &str) -> String {
    let parts = debug.split(['(', ')', '{', ' ', ',']).filter(|p| !p.is_empty()).take(2);
    let name = |p: &&str| {
        p.starts_with(|c: char| c.is_ascii_uppercase()) && p.chars().all(char::is_alphanumeric)
    };
    parts.take_while(name).collect::<Vec<_>>().join(" ")
}

/// Enough of its number to tell it from the others. Other tasks go by their words.
pub fn chat(id: &str) -> String {
    let own =
        Agent::ALL.iter().find_map(|a| Some((a, id.strip_prefix(a.word())?.strip_prefix('-')?)));
    own.map_or("a task".into(), |(a, number)| {
        format!("{} {}", a.name(), number.chars().take(6).collect::<String>())
    })
}

pub fn said(said: &Said) -> String {
    let long = |words: &str| words.chars().count();
    match said {
        Said::Note { words, .. } => format!("a note of {} letters", long(words)),
        Said::Task(n) => {
            let what = match (n.state, n.detail.step) {
                (State::Busy, _) if n.chat && !n.known => "starts with what you asked".into(),
                (State::Busy, _) if n.detail.failed => "a step failed".into(),
                (State::Busy, Some(k)) => format!("goes on with a step ({})", k.name()),
                (State::Busy, None) => "goes on".into(),
                (State::Waiting, _) => "waits for you".into(),
                (State::Done, _) => "is done".into(),
                (State::Failed, _) => "stopped by an error".into(),
            };
            let by = if n.helper.is_empty() { "" } else { ", says a helper" };
            let runs = match n.detail.runs {
                0 => String::new(),
                r => format!(", {r} still running"),
            };
            format!("{}: {what}{runs}{by}", chat(&n.id))
        }
        Said::End { id, well, .. } => {
            format!("{}: {}", chat(id), if *well { "went well" } else { "failed" })
        }
        Said::Drop(id) => format!("{}: is gone or was interrupted", chat(id)),
        Said::Ask(q) => {
            format!("a question of {} letters with {} answers", long(&q.detail), q.answers.len())
        }
        Said::Left(q) => {
            format!("a question of {} letters that no click can answer", long(&q.detail))
        }
        Said::Shelf(files) => format!("{} files for the shelf", files.len()),
        Said::Timer(_) => "a timer".into(),
        Said::Show(slip) => format!("a card with {} lines", slip.lines.len()),
        Said::Hide(_) => "a card goes".into(),
        Said::Settings { .. } => "the settings are asked for".into(),
        Said::Connect(ally) => format!("a link asks to connect {}", ally.name()),
        Said::Quit => "asked to quit".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chats::turn::{Change, Detail, Kind, Stand};
    use crate::program::talk::Question;
    use crate::program::tasks::News;

    #[test]
    fn says_nothing_of_yours() {
        let own = "secret";
        let id = format!("claude-0123456789-{own}");
        let detail = Detail {
            asked: own.into(),
            answer: own.into(),
            files: vec![Change { path: own.into(), ..Change::default() }],
            plan: vec![(Stand::Busy, own.into())],
            step: Some(Kind::Run),
            runs: 2,
            ..Detail::default()
        };
        let (title, about, words) = (own.to_string(), own.to_string(), own.to_string());
        let news =
            News { id: id.clone(), title, about, words, chat: true, detail, ..News::default() };
        let q = Question {
            title: own.into(),
            detail: own.into(),
            answers: vec![own.into()],
            ..Question::default()
        };
        for s in [
            Said::Note { words: own.into(), logo: None },
            Said::Task(Box::new(news.clone())),
            Said::Task(Box::new(News {
                id: own.into(),
                state: State::Waiting,
                helper: own.into(),
                ..news.clone()
            })),
            Said::End { id: own.into(), words: own.into(), well: true, logo: None },
            Said::Drop(id),
            Said::Ask(q.clone()),
            Said::Left(q),
            Said::Shelf(vec![own.into()]),
            Said::Timer(own.into()),
        ] {
            let line = said(&s);
            assert!(!line.is_empty() && !line.contains(own), "{line}");
        }
        let step = Said::Task(Box::new(News { known: true, ..news }));
        assert_eq!(said(&step), "Claude 012345: goes on with a step (run), 2 still running");
    }

    #[test]
    fn names_only_what_is_the_same_for_everyone() {
        assert_eq!((site("api.github.com"), site("lrclib.net")), ("api.github.com", "lrclib.net"));
        for own in ["calendar.example.com", "github.com.example", "notgithub.com", ""] {
            assert_eq!(site(own), "another site");
        }
        for (debug, name) in [
            ("Rest", "Rest"),
            ("Idle(120.5)", "Idle"),
            ("Open(Player(Layout { wide: 3.0 }))", "Open Player"),
            ("Open(Nothing)", "Open Nothing"),
            ("Task(\"secret\")", "Task"),
        ] {
            assert_eq!(bare(debug), name);
        }
    }
}
