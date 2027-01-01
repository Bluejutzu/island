//! What can be connected, and the links that ask for it, such as `island://connect/spotify`.
//! Any page can have one, so all a link can do is name something from this list.

use crate::agents::Agent;
use crate::feeds::Feed;
use crate::marks::{Logo, Mark};
use crate::talk::Question;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ally {
    Spotify,
    Google,
    GitHub,
    Feed(Feed),
    Agent(Agent),
}

/// What a link that asks to connect something starts with.
const LINK: &str = "island://connect/";

impl Ally {
    pub const ALL: [Self; 12] = [
        Self::Spotify,
        Self::Google,
        Self::GitHub,
        Self::Feed(Feed::Obs),
        Self::Feed(Feed::Ntfy),
        Self::Feed(Feed::Home),
        Self::Feed(Feed::GitLab),
        Self::Feed(Feed::Microsoft),
        Self::Feed(Feed::Twitch),
        Self::Agent(Agent::Claude),
        Self::Agent(Agent::Codex),
        Self::Agent(Agent::Copilot),
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify",
            Self::Google => "Google Calendar",
            Self::GitHub => "GitHub",
            Self::Feed(f) => f.name(),
            Self::Agent(a) => a.name(),
        }
    }

    /// What its page on the site is called, and so the end of its link.
    pub fn word(self) -> &'static str {
        match self {
            Self::Spotify => "spotify",
            Self::Google => "google-calendar",
            Self::GitHub => "github",
            Self::Feed(f) => f.word(),
            Self::Agent(a) => a.word(),
        }
    }

    pub fn logo(self) -> Option<Logo> {
        match self {
            Self::Spotify => Mark::named("spotify").map(Logo::Mark),
            Self::Google => Mark::named("googlecalendar").map(Logo::Mark),
            Self::GitHub => Mark::named("github").map(Logo::Mark),
            Self::Feed(f) => f.logo(),
            Self::Agent(a) => a.logo(),
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.word() == word)
    }

    /// What this link wants to have connected, if it's one of ours.
    pub fn linked(link: &str) -> Option<Self> {
        let (start, word) = link.split_at_checked(LINK.len())?;
        // some browsers add that
        let word = word.strip_suffix('/').unwrap_or(word);
        Self::named(word).filter(|_| start.eq_ignore_ascii_case(LINK))
    }

    /// What's asked before a link gets its way. The first answer is yes.
    pub fn question(self) -> Question {
        let detail = match self {
            Self::Agent(_) => {
                "A link asked for this. It adds hooks for the island, and Disconnect takes them out again."
            }
            Self::Feed(Feed::Obs) => {
                "A link asked for this. The island only listens to the OBS on this PC."
            }
            Self::Feed(Feed::Ntfy) => {
                "A link asked for this. It shows what’s sent to the topic whose address you copied."
            }
            Self::Feed(Feed::GitLab) => {
                "A link asked for this. It uses the token you copied, or helps you make one."
            }
            _ => {
                "A link asked for this. You sign in in your browser, and the key stays on this PC."
            }
        };
        Question {
            title: format!("Connect {}?", self.name()),
            detail: detail.into(),
            answers: vec!["Connect".into(), "Not now".into()],
            ours: true,
            known: 2,
            logo: self.logo(),
            ..Question::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_names_one_of_them() {
        for a in Ally::ALL {
            assert_eq!(Ally::linked(&format!("island://connect/{}", a.word())), Some(a));
            assert!(a.logo().is_some(), "{}", a.name());
        }
        for link in ["ISLAND://Connect/spotify", "island://connect/spotify/"] {
            assert_eq!(Ally::linked(link), Some(Ally::Spotify), "{link}");
        }
    }

    #[test]
    fn and_can_do_nothing_else() {
        for link in [
            "",
            "island:",
            "island://connect/",
            "island://connect/nobody",
            "island://connect/spotify//",
            "island://connect/spotify?client=1",
            "island://connect/spotify#x",
            "island://connect/spotify\" --quit",
            "island://connect/../spotify",
            "island://quit",
            "https://connect/spotify",
            "island://connecté/spotify",
            "--quit",
        ] {
            assert_eq!(Ally::linked(link), None, "{link}");
        }
    }

    /// Each has a page there that says so, with a button.
    #[test]
    fn the_site_knows_all_of_them() {
        let site = include_str!("../site/app/apps.ts");
        for a in Ally::ALL {
            let word = a.word();
            let there = [format!("\n  {word}: {{"), format!("\n  \"{word}\": {{")];
            assert!(there.iter().any(|t| site.replace('\r', "").contains(t)), "{word}");
        }
    }

    #[test]
    fn asks_in_every_language() {
        use crate::lang::Speech;
        for a in Ally::ALL {
            let q = a.question();
            assert!(q.ours && q.known == q.answers.len());
            for speech in [Speech::German, Speech::Spanish, Speech::French] {
                for words in [&q.title, &q.detail, &q.answers[0], &q.answers[1]] {
                    assert_ne!(speech.say(words), words.as_str());
                }
            }
        }
    }
}
