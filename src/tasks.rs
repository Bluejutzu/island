//! What other programs say they're busy with, newest first: how far a backup is,
//! or whose turn it is in a chat with Claude.

use crate::lang::{say, say_with};
use crate::marks::Logo;
use crate::offer::{About, Offer};
use crate::song::clock;
use crate::turn::{Detail, Turn, TurnFace, told};

/// A task nobody spoke of for this long is forgotten, in seconds. Whoever
/// started it may be gone.
const FORGOTTEN: f64 = 600.0;
/// Chats say less, and what they do can take long.
const CHAT_FORGOTTEN: f64 = 3600.0;
/// One you closed can be brought back for this long.
const CLOSED: f64 = 12.0 * 3600.0;
/// One that says it's all done but not that it ended goes sooner.
const FULL: f64 = 5.0;
/// News of what a chat does can overtake the news that it's waiting or done.
const LATE: f64 = 1.5;
const MOST: usize = 16;

/// Whose turn it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Busy,
    /// It can't go on without you.
    Waiting,
    /// It's done, so it's your turn.
    Done,
    Failed,
}

impl State {
    const ALL: [(Self, &str); 4] = [
        (Self::Busy, "busy"),
        (Self::Waiting, "waiting"),
        (Self::Done, "done"),
        (Self::Failed, "failed"),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|(s, _)| *s == self).map_or("", |(_, n)| n)
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| *n == name).map(|(s, _)| *s)
    }

    pub fn is_over(self) -> bool {
        matches!(self, Self::Done | Self::Failed)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub id: String,
    pub title: String,
    /// What it's doing right now.
    pub about: String,
    pub state: State,
    /// A chat goes on after it's done.
    pub chat: bool,
    /// How far it is, from 0 to 1.
    pub part: Option<f32>,
    /// What's beside it instead of that or the time.
    pub count: Option<String>,
    /// Whoever said it is still there, and says so when it's over.
    pub held: bool,
    pub logo: Option<Logo>,
    /// What Claude's app knows of a chat.
    pub known: About,
    /// The helper that waits for you, if it isn't the chat itself.
    waits: String,
    /// What a chat did in this turn.
    doings: Turn,
    began: f64,
    /// When its state changed.
    since: f64,
    heard: f64,
    /// When you brought it back.
    back: Option<f64>,
    /// When you closed it.
    shut: Option<f64>,
}

/// What's said of a task.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct News {
    pub id: String,
    /// Empty if it's still the same.
    pub title: String,
    pub about: String,
    pub state: State,
    pub chat: bool,
    /// In the middle of a turn, so it begins no new one.
    pub known: bool,
    /// To say for a moment.
    pub words: String,
    pub part: Option<f32>,
    pub count: Option<String>,
    pub held: bool,
    /// Since how many seconds, if whoever says so knows better.
    pub ago: Option<f64>,
    /// Which of its helpers says so, if it isn't the chat itself.
    pub helper: String,
    pub logo: Option<Logo>,
    /// More about a chat.
    pub detail: Detail,
}

/// What a task looks like at one moment, in the language of the island.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskFace {
    pub title: String,
    /// The title with whose turn it is.
    pub words: String,
    pub about: String,
    pub state: State,
    pub text: String,
    /// Of the ring, from 0 to 1.
    pub part: f32,
    pub logo: Option<Logo>,
}

impl Task {
    pub fn face(&self, now: f64) -> TaskFace {
        let busy = self.state == State::Busy;
        let gone = (now - if busy { self.began } else { self.since }).max(0.0).floor();
        let (text, part) = match (self.state, self.part) {
            (State::Done, _) => ("Done".into(), 1.0),
            (State::Failed, _) => ("Error".into(), 1.0),
            (State::Waiting, _) => (clock(gone as f32), 1.0),
            (State::Busy, Some(p)) => (format!("{:.0}%", p * 100.0), p),
            (State::Busy, None) => (clock(gone as f32), (gone % 60.0 / 60.0) as f32),
        };
        let text = self.count.clone().filter(|_| busy).unwrap_or(text);
        let title = self.title.clone();
        let words = match self.state {
            State::Busy => title.clone(),
            State::Waiting => say_with("{} needs you", &title),
            State::Done => say_with("Your turn in {}", &title),
            State::Failed => say_with("{} stopped", &title),
        };
        let about = match self.state {
            State::Done => say("It’s your turn"),
            State::Failed => say("Stopped by an error"),
            _ if !self.about.is_empty() => told(&self.about),
            State::Waiting => say("Needs you"),
            State::Busy if self.chat => say("Working"),
            State::Busy => say("Running"),
        };
        let about = about.into_owned();
        TaskFace { title, words, about, state: self.state, text, part, logo: self.logo.clone() }
    }

    /// What the chat is called, or its folder as long as nobody knows.
    pub fn name(&self, said: bool) -> &str {
        if said && !self.known.title.is_empty() { &self.known.title } else { &self.title }
    }

    /// For the page of a chat. What you and it wrote is left out unless it's to
    /// be `said`.
    pub fn page(&self, now: f64, said: bool, large: bool) -> TurnFace {
        let over = self.state.is_over();
        let until = if over { self.since } else { now };
        self.doings.face(until - self.began, now, over, said, large)
    }

    /// `stays` is for those that are over. One you brought back stays a while in any case.
    fn ends(&self, stays: f64) -> f64 {
        let back = self.back.map_or(f64::NEG_INFINITY, |b| b + stays.max(60.0));
        let end = match self.state {
            _ if self.held => f64::INFINITY,
            State::Done | State::Failed => self.since + stays,
            _ if self.chat => self.heard + CHAT_FORGOTTEN,
            _ if self.part.is_some_and(|p| p >= 1.0) => self.heard + FULL,
            _ => self.heard + FORGOTTEN,
        };
        end.max(back)
    }

    fn hear(&mut self, news: News, now: f64) {
        #[rustfmt::skip]
        let News { title, about, state, chat, known, part, count, held, ago, helper, logo, detail, .. } = news;
        self.heard = now;
        self.began = ago.map_or(self.began, |a| now - a);
        let another = !known && chat && state == State::Busy;
        // a helper goes on while the chat waits for you or is done
        let helps = !helper.is_empty() && helper != self.waits;
        let late = now - self.since < LATE;
        if known && state == State::Busy && self.state != State::Busy && (helps || late) {
            return self.doings.hear_aside(&about, detail, now);
        }
        if another {
            self.doings.begin();
            self.began = now;
            self.about.clear();
        }
        self.doings.hear(&about, detail, now);
        self.waits = if state == State::Waiting { helper } else { String::new() };
        self.turn(state, now);
        // the folder it's in may change on the way
        if !title.is_empty() && !(known && chat) {
            self.title = title;
        }
        if !about.is_empty() {
            self.about = about;
        }
        (self.part, self.count, self.held) = (part, count, held);
        // whoever speaks of it again needn't repeat whose it is
        self.logo = logo.or(self.logo.take());
    }

    fn turn(&mut self, state: State, now: f64) {
        if state == self.state {
            return;
        }
        if self.state.is_over() {
            self.began = now;
        }
        (self.state, self.since) = (state, now);
        self.about.clear();
        if state == State::Done {
            self.doings.finish();
        }
    }
}

#[derive(Debug, Default)]
pub struct Tasks {
    /// Each stays in its place, so nothing jumps while you look at it.
    list: Vec<Task>,
    /// How long a chat stays when it's done, in seconds.
    pub stays: f64,
    /// Chats that left, and until when what they do doesn't bring them back.
    left: Vec<(String, f64)>,
    /// Chats you closed, the last one first. They still hear what happens.
    closed: Vec<Task>,
}

impl Tasks {
    /// `stays` is how long a chat is kept once it's over, in seconds.
    pub fn staying(stays: f64) -> Self {
        Self { stays, ..Self::default() }
    }

    pub fn all(&self) -> &[Task] {
        &self.list
    }

    pub fn get(&self, id: &str) -> Option<&Task> {
        self.list.iter().find(|t| t.id == id)
    }

    pub fn has(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    /// False when it's about something that isn't there.
    pub fn hear(&mut self, news: News, now: f64) -> bool {
        if let Some(t) = self.list.iter_mut().find(|t| t.id == news.id) {
            t.hear(news, now);
            return true;
        }
        if news.known && self.left.iter().any(|(l, until)| *l == news.id && now < *until) {
            if let Some(t) = self.closed.iter_mut().find(|t| t.id == news.id) {
                t.hear(news, now);
            }
            return false;
        }
        #[rustfmt::skip]
        let News { id, title, about, state, chat, part, count, held, ago, helper: waits, logo, detail, .. } = news;
        if state.is_over() {
            // some of what it did before may still be on its way
            if chat {
                self.leave(&id, now + LATE);
            }
            return false;
        }
        self.left.retain(|(l, _)| *l != id);
        self.closed.retain(|t| t.id != id);
        let (began, since, heard, back, shut) = (now - ago.unwrap_or(0.0), now, now, None, None);
        let mut doings = Turn::default();
        doings.hear(&about, detail, now);
        #[rustfmt::skip]
        let t = Task { id, title, about, state, chat, part, count, held, logo, known: About::default(), waits, doings, began, since, heard, back, shut };
        self.list.insert(0, t);
        self.list.truncate(MOST);
        true
    }

    /// Changes only whose turn it is.
    pub fn turn(&mut self, id: &str, state: State, now: f64) {
        if let Some(t) = self.list.iter_mut().find(|t| t.id == id) {
            t.heard = now;
            t.turn(state, now);
        }
    }

    /// What a chat is called and what it works on. One you closed may come back.
    pub fn know(&mut self, id: &str, about: About) {
        if let Some(t) = self.list.iter_mut().chain(&mut self.closed).find(|t| t.id == id) {
            t.known = about;
        }
    }

    /// What a chat that's done asks below its answer.
    pub fn offer(&mut self, id: &str, offer: Option<Offer>) {
        let done = |t: &&mut Task| t.id == id && t.state == State::Done;
        if let Some(t) = self.list.iter_mut().find(done) {
            t.doings.offer = offer;
        }
    }

    /// Whether that can be answered from here. Returns if that's news.
    pub fn can_answer(&mut self, id: &str, there: bool) -> bool {
        let t = self.list.iter_mut().find(|t| t.id == id);
        t.and_then(|t| t.doings.offer.as_mut())
            .is_some_and(|o| std::mem::replace(&mut o.there, there) != there)
    }

    /// Returns whose it was.
    pub fn end(&mut self, id: &str) -> Option<Logo> {
        self.closed.retain(|t| t.id != id);
        let at = self.list.iter().position(|t| t.id == id)?;
        self.list.remove(at).logo
    }

    /// The same for a chat that's over. It comes back with your next message there.
    pub fn dismiss(&mut self, id: &str) {
        self.end(id);
        self.leave(id, f64::INFINITY);
    }

    /// For one you've seen enough of. A chat can be brought back.
    pub fn close(&mut self, id: &str, now: f64) {
        let chat = self.get(id).filter(|t| t.chat).cloned();
        self.dismiss(id);
        self.closed.splice(..0, chat.map(|t| Task { shut: Some(now), ..t }));
        self.closed.truncate(MOST);
    }

    pub fn closed(&self) -> &[Task] {
        &self.closed
    }

    /// Brings back the last one you closed.
    pub fn reopen(&mut self, now: f64) {
        if self.closed.is_empty() {
            return;
        }
        let t = self.closed.remove(0);
        self.left.retain(|(l, _)| *l != t.id);
        self.list.insert(0, Task { back: Some(now), shut: None, ..t });
        self.list.truncate(MOST);
    }

    /// For one that seems to be gone. If it isn't, it comes back by itself.
    pub fn lose(&mut self, id: &str, now: f64) {
        if self.closed.extract_if(.., |t| t.id == id).count() > 0 {
            return;
        }
        self.end(id);
        self.leave(id, now + LATE);
    }

    fn leave(&mut self, id: &str, until: f64) {
        self.left.retain(|(l, _)| l != id);
        self.left.insert(0, (id.into(), until));
        self.left.truncate(4 * MOST);
    }

    pub fn forget(&mut self, now: f64) {
        let stays = self.stays;
        self.closed.retain(|t| t.shut.is_some_and(|s| now < s + CLOSED));
        for t in self.list.extract_if(.., |t| now >= t.ends(stays)).collect::<Vec<_>>() {
            if t.chat && t.state.is_over() {
                self.leave(&t.id, now + LATE);
            }
        }
    }

    /// Seconds until one of them looks different.
    pub fn changes_in(&self, now: f64) -> Option<f64> {
        let of = |t: &Task| {
            let counts = !t.state.is_over() && (t.part.is_none() || t.state == State::Waiting);
            let from = if t.state == State::Busy { t.began } else { t.since };
            let second = counts.then(|| 1.0 - (now - from).max(0.0).fract());
            let end = Some(t.ends(self.stays) - now).filter(|s| s.is_finite());
            [second, end]
        };
        self.list.iter().flat_map(of).flatten().reduce(f64::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::marks::Mark;

    fn news(id: &str, title: &str, part: Option<f32>) -> News {
        let held = part.is_none();
        News { id: id.into(), title: title.into(), part, held, ..News::default() }
    }

    fn chat(state: State, about: &str, known: bool) -> News {
        let title = if known { "" } else { "shop" };
        News {
            chat: true,
            held: false,
            state,
            known,
            about: about.into(),
            ..news("c", title, None)
        }
    }

    fn ids(t: &Tasks) -> Vec<&str> {
        t.list.iter().map(|t| t.id.as_str()).collect()
    }

    #[test]
    fn one_can_count_something_else() {
        let mut t = Tasks::staying(0.0);
        let load = |count: &str| News { count: Some(count.into()), ..news("l", "a.zip", None) };
        t.hear(load("3 MB"), 0.0);
        t.hear(load("9 MB"), 30.0);
        let face = t.all()[0].face(30.0);
        assert_eq!((face.text.as_str(), face.part), ("9 MB", 0.5));
    }

    #[test]
    fn one_can_have_begun_before() {
        let mut t = Tasks::default();
        let rec = |ago| News { ago: Some(ago), ..news("r", "Recording", None) };
        t.hear(rec(60.0), 100.0);
        assert_eq!(t.get("r").unwrap().face(105.0).text, "1:05");
        // it stood still for a while
        t.hear(rec(70.0), 300.0);
        assert_eq!(t.get("r").unwrap().face(301.0).text, "1:11");
    }

    #[test]
    fn each_stays_where_it_is() {
        let mut t = Tasks::default();
        t.hear(news("a", "Backup", Some(0.4)), 0.0);
        t.hear(news("b", "Build", None), 10.0);
        assert_eq!((ids(&t), t.get("b").unwrap().face(75.0).text), (vec!["b", "a"], "1:05".into()));
        t.hear(news("a", "Backup", Some(0.5)), 20.0);
        let face = t.get("a").unwrap().face(20.0);
        assert_eq!((face.words.as_str(), face.text.as_str(), face.part), ("Backup", "50%", 0.5));
        assert_eq!(ids(&t), ["b", "a"]);
        t.end("b");
        assert_eq!(ids(&t), ["a"]);
    }

    #[test]
    fn what_nobody_ends_is_forgotten() {
        let mut t = Tasks::default();
        t.hear(news("a", "Backup", Some(0.4)), 0.0);
        t.hear(news("b", "Build", None), 0.0);
        t.hear(news("c", "Copy", Some(1.0)), 0.0);
        assert_eq!(t.changes_in(4.5), Some(0.5));
        t.forget(6.0);
        assert_eq!(ids(&t), ["b", "a"]);
        assert_eq!(t.changes_in(6.25), Some(0.75));
        t.forget(1e6);
        assert_eq!(ids(&t), ["b"]);
    }

    #[test]
    fn there_is_an_end_to_it() {
        let mut t = Tasks::default();
        (0..100).for_each(|i| _ = t.hear(news(&i.to_string(), "x", None), 0.0));
        assert_eq!(t.list.len(), MOST);
    }

    #[test]
    fn its_icon_stays() {
        let (mut t, logo) = (Tasks::default(), Mark::named("docker").map(Logo::Mark));
        t.hear(News { logo: logo.clone(), ..news("a", "Build", Some(0.1)) }, 0.0);
        t.hear(news("a", "Build", Some(0.2)), 1.0);
        assert_eq!(t.get("a").unwrap().face(1.0).logo, logo);
        assert_eq!((t.end("a"), t.end("a")), (logo, None));
    }

    #[test]
    fn a_chat_takes_turns() {
        let mut t = Tasks { stays: 120.0, ..Tasks::default() };
        assert!(!t.hear(chat(State::Done, "", true), 0.0));
        // overtaken by the news that it's done
        assert!(!t.hear(chat(State::Busy, "Runs npm test", true), 0.5));
        assert!(t.hear(chat(State::Busy, "", false), 0.0));
        let face = |t: &Tasks, now| t.get("c").unwrap().face(now);
        assert_eq!(face(&t, 5.0).about, "Working");
        t.hear(chat(State::Busy, "Runs npm test", true), 5.0);
        let f = face(&t, 65.0);
        assert_eq!(
            (f.words.as_str(), f.about.as_str(), f.text.as_str()),
            ("shop", "Runs npm test", "1:05")
        );
        // it waits, whatever arrives late
        t.turn("c", State::Waiting, 70.0);
        t.hear(chat(State::Busy, "Runs rm", true), 70.5);
        let f = face(&t, 80.0);
        assert_eq!(
            (f.words.as_str(), f.about.as_str(), f.text.as_str()),
            ("shop needs you", "Needs you", "0:10")
        );
        // the time goes on from the start of the turn
        t.hear(chat(State::Busy, "Reads a.rs", true), 90.0);
        assert_eq!(
            (face(&t, 100.0).text.as_str(), face(&t, 100.0).about.as_str()),
            ("1:40", "Reads a.rs")
        );
        assert!(t.hear(chat(State::Done, "", true), 100.0));
        assert_eq!(
            (face(&t, 150.0).words, face(&t, 150.0).text),
            ("Your turn in shop".into(), "Done".into())
        );
        assert_eq!(t.changes_in(150.0), Some(70.0));
        // and starts over with the next one
        t.hear(chat(State::Busy, "", false), 160.0);
        assert_eq!(
            (face(&t, 163.0).text.as_str(), face(&t, 163.0).about.as_str()),
            ("0:03", "Working")
        );
        t.hear(chat(State::Failed, "", true), 170.0);
        t.forget(289.0);
        assert!(t.has("c"));
        t.forget(291.0);
        assert!(!t.has("c"));
    }

    #[test]
    fn what_it_asks_goes_with_the_turn() {
        let mut t = Tasks { stays: 120.0, ..Tasks::default() };
        let asks = || Some(Offer { asks: "Shall I?".into(), ..Offer::default() });
        let shown = |t: &Tasks, said| t.get("c").unwrap().page(9.0, said, false).offer;
        t.hear(chat(State::Busy, "", false), 0.0);
        // it isn't done yet
        t.offer("c", asks());
        assert_eq!(shown(&t, true), None);
        t.hear(chat(State::Done, "", true), 1.0);
        t.offer("c", asks());
        assert_eq!((shown(&t, true), shown(&t, false)), (asks(), None));
        assert!(t.can_answer("c", true) && !t.can_answer("c", true));
        assert!(!t.can_answer("d", true));
        assert!(shown(&t, true).unwrap().there);
        t.hear(chat(State::Busy, "", false), 2.0);
        t.hear(chat(State::Done, "", true), 3.0);
        assert_eq!(shown(&t, true), None);
    }

    #[test]
    fn helpers_do_not_speak_for_the_chat() {
        let mut t = Tasks { stays: 120.0, ..Tasks::default() };
        let by = |helper: &str, state| News { helper: helper.into(), ..chat(state, "", true) };
        let state = |t: &Tasks| t.get("c").unwrap().state;
        t.hear(chat(State::Busy, "", false), 0.0);
        let answer = |t: &Tasks| t.get("c").unwrap().page(50.0, true, false).answer;
        let mut asks = chat(State::Waiting, "", true);
        asks.detail.answer = "Which one?".into();
        t.hear(asks, 10.0);
        let mut step = by("a", State::Busy);
        step.detail.step = Some(crate::turn::Kind::Read);
        t.hear(step, 20.0);
        assert_eq!((state(&t), answer(&t).as_str()), (State::Waiting, "Which one?"));
        t.hear(chat(State::Busy, "", true), 30.0);
        assert_eq!(state(&t), State::Busy);
        // one that asked itself goes on by itself
        t.hear(by("a", State::Waiting), 40.0);
        t.hear(by("b", State::Busy), 50.0);
        assert_eq!(state(&t), State::Waiting);
        t.hear(by("a", State::Busy), 60.0);
        assert_eq!(state(&t), State::Busy);
        t.hear(chat(State::Done, "", true), 70.0);
        t.hear(by("a", State::Busy), 80.0);
        assert_eq!(state(&t), State::Done);
    }

    #[test]
    fn a_chat_shows_in_the_middle_of_a_turn() {
        let mut t = Tasks { stays: 60.0, ..Tasks::default() };
        let step = || News { title: "shop".into(), ..chat(State::Busy, "Runs npm test", true) };
        // the island started after the turn did
        assert!(t.hear(step(), 10.0));
        let face = t.get("c").unwrap().face(12.0);
        assert_eq!((face.title.as_str(), face.about.as_str()), ("shop", "Runs npm test"));
        // the name stays when it goes to another folder
        t.hear(News { title: "src".into(), ..step() }, 13.0);
        assert_eq!(t.get("c").unwrap().title, "shop");
        // after an hour without a word too
        t.forget(13.0 + CHAT_FORGOTTEN);
        assert!(!t.has("c") && t.hear(step(), 4000.0));
        // its window closed, but it goes on
        t.lose("c", 4010.0);
        assert!(!t.hear(step(), 4011.0) && t.hear(step(), 4012.0));
        // once it's dismissed it takes a message of yours
        t.dismiss("c");
        assert!(!t.hear(step(), 9000.0));
        assert!(t.hear(chat(State::Busy, "", false), 9001.0) && t.hear(step(), 9002.0));
        // it went on by itself long after it was done
        t.hear(chat(State::Done, "", true), 9010.0);
        t.forget(9070.0);
        assert!(!t.has("c") && !t.hear(step(), 9071.0) && t.hear(step(), 9080.0));
        // or it waits for you
        t.end("c");
        let asks = News { title: "shop".into(), ..chat(State::Waiting, "", true) };
        assert!(t.hear(asks, 9090.0) && t.get("c").unwrap().state == State::Waiting);
    }

    #[test]
    fn one_you_closed_can_come_back() {
        let mut t = Tasks { stays: 120.0, ..Tasks::default() };
        t.hear(News { title: "shop".into(), ..chat(State::Busy, "", false) }, 0.0);
        t.close("c", 0.0);
        assert!(t.all().is_empty() && t.closed().len() == 1);
        // it's done meanwhile, long before it's wanted again
        assert!(!t.hear(chat(State::Done, "", true), 60.0) && t.all().is_empty());
        t.forget(5000.0);
        t.reopen(5000.0);
        assert_eq!(
            (
                t.get("c").unwrap().face(5001.0).title.as_str(),
                t.get("c").unwrap().face(5001.0).text.as_str()
            ),
            ("shop", "Done")
        );
        assert!(t.closed().is_empty());
        t.forget(5119.0);
        assert!(t.has("c"));
        t.forget(5121.0);
        assert!(!t.has("c"));
        // a message of yours does it too, and then there's nothing to bring back
        t.hear(chat(State::Busy, "", false), 5200.0);
        t.close("c", 5200.0);
        t.hear(chat(State::Busy, "", false), 5210.0);
        assert!(t.has("c") && t.closed().is_empty());
        // nor is there once its window is gone, or half a day went by
        t.close("c", 5210.0);
        t.lose("c", 5220.0);
        assert!(t.closed().is_empty() && !t.hear(chat(State::Busy, "", true), 5300.0));
        t.hear(chat(State::Busy, "", false), 5400.0);
        t.close("c", 5400.0);
        // what it does meanwhile doesn't make that longer
        t.hear(chat(State::Busy, "", true), 5300.0 + CLOSED);
        t.forget(5399.0 + CLOSED);
        assert_eq!(t.closed().len(), 1);
        t.forget(5400.0 + CLOSED);
        assert!(t.closed().is_empty());
        t.reopen(0.0);
    }

    #[test]
    fn a_quiet_chat_goes_too() {
        let mut t = Tasks::default();
        t.hear(chat(State::Busy, "", false), 0.0);
        t.forget(FORGOTTEN + 1.0);
        assert!(t.has("c"));
        t.forget(CHAT_FORGOTTEN + 1.0);
        assert!(!t.has("c"));
    }
}
