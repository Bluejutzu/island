//! What OBS, ntfy, Home Assistant, GitLab, Microsoft and Twitch say, on the island.

use std::collections::VecDeque;

use island::connect::feeds::{Feed, Note, Word};
use island::connect::gitlab::{self, Token};
use island::connect::google::Event;
use island::connect::home;
use island::connect::ntfy::Topic;
use island::program::slips::Slip;

use super::super::connect::feeds::{Line, News as Heard};
use super::super::draw::ink::{self, Source};
use super::*;

const OBS: &str = "own:obs:";
/// More at once are only noise.
const WAITS: usize = 5;

pub(super) struct Feeds {
    lines: [Line; Feed::ALL.len()],
    /// What's still to be said, one after the other.
    waits: VecDeque<(Feed, Note)>,
    /// What's in Outlook's calendar.
    pub(super) events: Vec<Event>,
}

impl Feeds {
    pub(super) fn new(window: HWND, store: &Store) -> Self {
        let line = |f: Feed| Line::new(f, window, store.path.with_file_name(f.file()));
        Self { lines: Feed::ALL.map(line), waits: VecDeque::new(), events: Vec::new() }
    }

    pub(super) fn link(&self, feed: Feed) -> next::Link {
        self.lines[feed as usize].link
    }

    /// For the settings: how it's going, and what each is connected to.
    pub(super) fn facts(&self) -> [(next::Link, String); Feed::ALL.len()] {
        Feed::ALL.map(|f| (self.link(f), self.lines[f as usize].name.clone()))
    }
}

impl App {
    fn is_quiet(&self, feed: Feed) -> bool {
        self.settings.quiet.iter().any(|q| q.eq_ignore_ascii_case(feed.name()))
    }

    /// Connects one of them, or lets go of it.
    pub(super) fn link_feed(&mut self, feed: Feed) {
        let line = &mut self.more.feeds.lines[feed as usize];
        if matches!(line.link, next::Link::On | next::Link::Waits) {
            line.unlink();
            return self.clear_feed(feed);
        }
        let copied = others::pasted(self.windows.island).unwrap_or_default();
        let tint = self.accent();
        let line = &mut self.more.feeds.lines[feed as usize];
        let why = match feed {
            Feed::Obs => {
                line.link("on".into());
                None
            }
            Feed::Home => {
                let usual = home::USUAL.map(String::from);
                line.sign_in(home::address(&copied).into_iter().chain(usual).collect(), tint);
                None
            }
            Feed::Microsoft | Feed::Twitch => {
                line.sign_in(Vec::new(), tint);
                None
            }
            Feed::Ntfy => match Topic::read(&copied) {
                Some(topic) => {
                    line.link(topic.write());
                    None
                }
                None => Some("Copy the address of a topic first, such as ntfy.sh/my-topic"),
            },
            Feed::GitLab => match Token::read(&copied) {
                Some(token) => {
                    line.link(token.write());
                    None
                }
                None => {
                    others::open(&gitlab::makes());
                    Some("Make a token in your browser and copy it, then click again")
                }
            },
        };
        if let Some(why) = why {
            line.link = next::Link::No(why);
            return self.went(Part::Feed(feed), false);
        }
        // someone who connects it wants to see it
        self.change(|s| s.quiet.retain(|q| !q.eq_ignore_ascii_case(feed.name())));
    }

    /// Listens to those that are connected, and to nobody else.
    pub(super) fn follow_feeds(&mut self) {
        for feed in Feed::ALL {
            let quiet = self.is_quiet(feed);
            let line = &mut self.more.feeds.lines[feed as usize];
            if line.link != next::Link::On || quiet != line.is_open() {
                continue;
            }
            if quiet {
                line.hang_up();
                self.clear_feed(feed);
            } else {
                line.listen();
            }
        }
    }

    /// Nothing it said is on the island any more.
    fn clear_feed(&mut self, feed: Feed) {
        self.more.feeds.waits.retain(|(f, _)| *f != feed);
        match feed {
            Feed::Obs => {
                island::connect::obs::gone().into_iter().for_each(|w| self.hear_word(feed, w))
            }
            Feed::Home | Feed::Twitch => {
                self.hear_word(feed, Word::Card(Vec::new(), String::new()));
            }
            Feed::Ntfy | Feed::GitLab => {}
            Feed::Microsoft => {
                self.more.feeds.events.clear();
                self.hear_word(feed, Word::Tasks(Vec::new()));
            }
        }
    }

    pub(super) fn hear_feeds(&mut self) {
        for feed in Feed::ALL {
            let news: Vec<_> = self.more.feeds.lines[feed as usize].news.try_iter().collect();
            for n in news {
                match n {
                    Heard::Link(link) => {
                        let line = &mut self.more.feeds.lines[feed as usize];
                        let was = std::mem::replace(&mut line.link, link);
                        if link != next::Link::On {
                            self.clear_feed(feed);
                        }
                        self.see_link(Ally::Feed(feed), was, link);
                    }
                    Heard::Words(words) => words.into_iter().for_each(|w| self.hear_word(feed, w)),
                }
            }
        }
    }

    fn hear_word(&mut self, feed: Feed, word: Word) {
        let now = self.now();
        match word {
            Word::Note(note) => {
                let waits = &mut self.more.feeds.waits;
                waits.push_back((feed, note));
                // the newest ones matter most
                waits.drain(..waits.len().saturating_sub(WAITS));
            }
            Word::Goes { id, title, ago, paused } => {
                let news = tasks::News {
                    id: id.into(),
                    title: title.to_owned(),
                    count: paused.then(|| "Paused".to_owned()),
                    held: true,
                    ago: Some(ago),
                    logo: feed.logo(),
                    ..tasks::News::default()
                };
                self.tasks.hear(news, now);
            }
            Word::Ends(id) => _ = self.tasks.end(id),
            Word::Card(lines, link) => {
                let id = format!("own:{}", feed.word());
                if lines.is_empty() {
                    self.slips.drop(&id);
                } else {
                    let title = feed.name().into();
                    let slip = Slip { id, title, lines, link, lasts: None, logo: feed.logo() };
                    self.slips.hear(slip, unix() as i64);
                }
                self.line_up();
            }
            Word::Days(events) => {
                self.more.feeds.events = events;
                self.see_days();
            }
            Word::Tasks(tasks) => {
                let tasks = tasks.into_iter().map(|t| (t.title, t.there)).collect();
                self.more.notes.bring(tasks);
                // those with a day are in the calendar as well
                self.see_days();
            }
        }
    }

    /// Ticks off a line of the notes where it's from, if that's somewhere else.
    pub(super) fn tick_there(&self, i: usize) {
        let Some(l) = self.more.notes.all().get(i) else { return };
        if let Some(there) = &l.there {
            self.more.feeds.lines[Feed::Microsoft as usize].tick(there.id.clone(), l.done);
        }
    }

    /// Says what came in, one after the other.
    pub(super) fn tell_of_feeds(&mut self) {
        let busy = self.notice.is_some_and(|(_, until)| self.now() < until);
        if busy || !self.is_seen() || self.more.feeds.waits.is_empty() {
            return;
        }
        let Some((feed, note)) = self.more.feeds.waits.pop_front() else { return };
        let words = match (note.own.is_empty(), note.words.is_empty()) {
            (true, _) => note.words,
            (_, true) => note.own.to_owned(),
            _ => format!("{} · {}", note.own, note.words),
        };
        let tap = match note.file {
            Some(file) => Tap::Folder(file),
            None if note.link.is_empty() => Tap::Nothing,
            None => Tap::Link(note.link),
        };
        let from = Some(note.from).filter(|f| !f.is_empty());
        let from = from.map(|name| Source { name, mark: None });
        let note = ink::Note { words, icon: Icon::Words, by: None, from };
        self.say_note(Saying { note, tap, file: None, logo: feed.logo(), needed: false });
    }

    /// Brings up OBS if this is about it.
    pub(super) fn go_to_obs(&mut self, id: &str) -> bool {
        let is = id.starts_with(OBS);
        if is {
            others::show_player("obs64.exe");
            self.brain.close();
        }
        is
    }

    /// Forgets all of them, and their keys.
    pub(super) fn forget_feeds(&mut self) {
        for feed in Feed::ALL {
            self.more.feeds.lines[feed as usize].unlink();
            self.clear_feed(feed);
        }
    }
}
