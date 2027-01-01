//! Says when something the island is connected to needs someone: it let go by itself, or
//! couldn't be connected.

use super::*;

/// How often it looks whether coding agents still know the island.
const LOOKS: Duration = Duration::from_secs(10 * 60);
/// How long a link waits for the island to come out. After that, the settings do.
const COMES: Duration = Duration::from_secs(3);

/// The button in the settings that connects it.
fn part(who: Ally) -> Part {
    match who {
        Ally::Spotify => Part::Spotify,
        Ally::Google => Part::Google,
        Ally::GitHub => Part::GitHub,
        Ally::Feed(feed) => Part::Feed(feed),
        Ally::Agent(_) => Part::Connect,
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
    /// What a link wants connected, and since when.
    pub(super) wanted: Option<(Ally, Instant)>,
    /// The same once it's asked about.
    asked: Option<Ally>,
    /// It was said that something saved can't be read.
    unread: bool,
}

impl Default for Links {
    fn default() -> Self {
        let (waits, looked) = (Vec::new(), Instant::now());
        Self { waits, looked, quits: false, wanted: None, asked: None, unread: false }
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
            self.went(part(who), need == Need::Done);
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
                    self.open_spotify();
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
            Ally::Feed(feed) => {
                self.show_settings(Section::Feeds)?;
                if can(self.more.feeds.link(feed)) {
                    self.link_feed(feed);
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

    fn is_linked(&self, who: Ally) -> bool {
        match who {
            Ally::Spotify => self.scout.link == next::Link::On,
            Ally::Google => self.more.google.link == next::Link::On,
            Ally::GitHub => self.hub.link == next::Link::On,
            Ally::Feed(feed) => self.more.feeds.link(feed) == next::Link::On,
            Ally::Agent(agent) => store::link(agent) == Link::On,
        }
    }

    /// Asks whether to do what a link wants, as any page can have one.
    pub(super) fn ask_to_connect(&mut self) -> Result<()> {
        let Some((who, since)) = self.more.links.wanted else { return Ok(()) };
        if self.shows_around() {
            return Ok(());
        }
        if !self.can_call() {
            if since.elapsed() > COMES {
                self.more.links.wanted = None;
                self.mend(who, false)?;
            }
            return Ok(());
        }
        self.more.links.wanted = None;
        // only the last one counts
        let first = self.questions.front().is_some_and(|q| q.from == LINKED);
        self.questions.retain(|q| q.from != LINKED);
        if self.is_linked(who) {
            self.see_questions(first);
            let words = Need::Done.words(who.name());
            self.say_for(who.logo(), words, Icon::Ended(true), Tap::Nothing);
            return Ok(());
        }
        let mut question = who.question();
        // what programs ask is never translated, but this is its own
        question.detail = say(&question.detail).into_owned();
        let lines = self.canvas.measure_lines(&question.detail).min(places::LINES);
        let (reply, _) = std::sync::mpsc::channel();
        let (entry, chat) = (None, String::new());
        self.more.links.asked = Some(who);
        self.questions.push_back(Waiting { question, lines, from: LINKED, reply, entry, chat });
        self.see_questions(first || self.questions.len() == 1);
        Ok(())
    }

    pub(super) fn answer_link(&mut self, reply: Reply) {
        if let Some(who) = self.more.links.asked.take().filter(|_| reply == Reply::Answer(0)) {
            let _ = self.mend(who, true);
        }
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
