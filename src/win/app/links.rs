//! Says when something the island is connected to needs someone: it let go by itself, or
//! couldn't be connected.

use super::*;

/// How often it looks whether coding agents still know the island.
const LOOKS: Duration = Duration::from_secs(10 * 60);

/// What can be connected.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ally {
    Spotify,
    Google,
    GitHub,
    Agent(Agent),
}

impl Ally {
    fn name(self) -> &'static str {
        match self {
            Self::Spotify => "Spotify",
            Self::Google => "Google Calendar",
            Self::GitHub => "GitHub",
            Self::Agent(a) => a.name(),
        }
    }

    fn logo(self) -> Option<Logo> {
        match self {
            Self::Spotify => Mark::named("spotify").map(Logo::Mark),
            Self::Google => None,
            Self::GitHub => Mark::named("github").map(Logo::Mark),
            Self::Agent(a) => a.logo(),
        }
    }

    fn part(self) -> Part {
        match self {
            Self::Spotify => Part::Spotify,
            Self::Google => Part::Google,
            Self::GitHub => Part::GitHub,
            Self::Agent(_) => Part::Connect,
        }
    }
}

/// What there is to say about one of them.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Need {
    Done,
    /// It couldn't be connected.
    Failed,
    /// It was connected, and isn't any more.
    Lost,
}

impl Need {
    /// What a connection that's another one now means, if anything.
    fn of(was: next::Link, now: next::Link) -> Option<Self> {
        use next::Link::{No, On, Waits};
        match (was, now) {
            (Waits, On) => Some(Self::Done),
            (On, No(_)) => Some(Self::Lost),
            (Waits, No(_)) => Some(Self::Failed),
            _ => None,
        }
    }

    fn words(self, name: &str) -> String {
        match self {
            Self::Done => format!("{name} is connected"),
            Self::Failed => format!("{name} didn’t connect, click to see why"),
            Self::Lost => format!("{name} got disconnected, click to fix it"),
        }
    }
}

pub(super) struct Links {
    /// What's still to be said, about each at most once.
    waits: Vec<(Ally, Need)>,
    looked: Instant,
    /// Nothing to speak of, as someone only changed their mind.
    pub(super) quits: bool,
    /// It was said that something saved can't be read.
    unread: bool,
}

impl Default for Links {
    fn default() -> Self {
        Self { waits: Vec::new(), looked: Instant::now(), quits: false, unread: false }
    }
}

impl App {
    /// A button in the settings is done with what it began.
    pub(super) fn went(&mut self, part: Part, well: bool) {
        if let Some(s) = &mut self.settings_window {
            s.ended(part, well);
        }
    }

    fn needs(&mut self, who: Ally, need: Need) {
        self.more.links.waits.retain(|(w, _)| *w != who);
        self.more.links.waits.push((who, need));
    }

    /// The connection to one of them was like that, and is like this now.
    pub(super) fn see_link(&mut self, who: Ally, was: next::Link, now: next::Link) {
        let Some(need) = Need::of(was, now) else { return };
        if need != Need::Lost {
            self.went(who.part(), need == Need::Done);
        }
        self.needs(who, need);
    }

    /// Looks whether the coding agents still know the island. Something else may have
    /// written their settings.
    pub(super) fn see_agents(&mut self) {
        self.more.links.looked = Instant::now();
        let before = std::mem::replace(&mut self.links, Agent::ALL.map(store::link));
        for (agent, (was, now)) in Agent::ALL.into_iter().zip(before.into_iter().zip(self.links)) {
            let quiet = self.settings.quiet.iter().any(|q| q.eq_ignore_ascii_case(agent.app()));
            let knew = matches!(was, Link::On | Link::Old);
            if knew && matches!(now, Link::Off | Link::Broken) && !quiet {
                self.needs(Ally::Agent(agent), Need::Lost);
            }
        }
    }

    pub(super) fn connect(&mut self, agent: Agent, on: bool) {
        let now = store::connect(agent, on);
        self.links[agent as usize] = now;
        let well = (now == Link::On) == on;
        self.went(Part::Connect, well);
        if on && !well {
            self.needs(Ally::Agent(agent), Need::Failed);
        }
        if now == Link::On {
            self.change(|s| {
                s.commands = true;
                s.quiet.retain(|q| !q.eq_ignore_ascii_case(agent.app()));
            });
        }
    }

    /// Someone clicked on the note about it, and wants it back or to know why not.
    pub(super) fn mend(&mut self, who: Ally, again: bool) -> Result<()> {
        let can = |l: next::Link| again && !matches!(l, next::Link::On | next::Link::Waits);
        match who {
            Ally::Spotify => {
                self.show_settings(Section::Spotify)?;
                if can(self.scout.link) {
                    self.link_spotify();
                }
            }
            Ally::Google => {
                self.show_settings(Section::Calendar)?;
                if can(self.more.google.link) {
                    self.link_google();
                }
            }
            Ally::GitHub => {
                self.show_settings(Section::GitHub)?;
                if can(self.hub.link) {
                    self.link_hub();
                }
            }
            Ally::Agent(agent) if again => {
                self.connect(agent, true);
                if self.links[agent as usize] == Link::On {
                    self.needs(who, Need::Done);
                }
            }
            Ally::Agent(agent) => {
                self.show_settings(Section::Apps)?;
                if let Some(s) = &mut self.settings_window {
                    s.show_app(agent.app());
                }
            }
        }
        Ok(())
    }

    /// Says what there is to say about connections, one after the other. A connection an
    /// older version made knows less, such as no chats at all, and nobody would look for
    /// that in the settings.
    pub(super) fn tell_of_links(&mut self) {
        if self.more.links.looked.elapsed() > LOOKS {
            self.see_agents();
        }
        let busy = self.notice.is_some() || self.shows_around() || self.now() < TELLS;
        if !busy && self.shown && !self.away && !self.more.links.unread && store::has_unread() {
            self.more.links.unread = true;
            let words = "Some of what you saved can’t be read. Start the island again".into();
            return self.say(words, Icon::Ended(false), Tap::Nothing, None);
        }
        if !self.settings.links {
            self.more.links.waits.clear();
            return;
        }
        if busy {
            return;
        }
        if !self.shown || self.away {
            // that's old news by the time someone sees it
            self.more.links.waits.retain(|(_, n)| *n != Need::Done);
            return;
        }
        if !self.more.links.waits.is_empty() {
            let (who, need) = self.more.links.waits.remove(0);
            let tap = match need {
                Need::Done => Tap::Nothing,
                _ => Tap::Mend(who, need == Need::Lost),
            };
            let icon = Icon::Ended(need == Need::Done);
            return self.say_for(who.logo(), need.words(who.name()), icon, tap);
        }
        let set = &self.settings;
        let quiet = |a: &Agent| set.quiet.iter().any(|q| q.eq_ignore_ascii_case(a.app()));
        let old = |a: &Agent| {
            let i = *a as usize;
            self.links[i] == Link::Old && !self.told_links[i] && !quiet(a)
        };
        if let Some(agent) = Agent::ALL.into_iter().find(old).filter(|_| set.commands) {
            self.told_links[agent as usize] = true;
            let words = format!("{} can do more now, click to add it", agent.name());
            self.say_for(agent.logo(), words, Icon::Words, Tap::Mend(Ally::Agent(agent), true));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use next::Link::{No, Off, On, Waits};

    #[test]
    fn only_what_matters_is_said() {
        assert_eq!(Need::of(Waits, On), Some(Need::Done));
        assert_eq!(Need::of(Waits, No("")), Some(Need::Failed));
        assert_eq!(Need::of(On, No("")), Some(Need::Lost));
        // whoever lets go of it, or stops halfway, knows that
        for (was, now) in [(On, Off), (Waits, Off), (Off, Waits), (On, Waits), (On, On)] {
            assert_eq!(Need::of(was, now), None);
        }
    }
}
