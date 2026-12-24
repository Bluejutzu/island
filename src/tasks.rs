//! What other programs say they're busy with, newest first.

use crate::marks::Logo;
use crate::song::clock;

/// A task nobody spoke of for this long is forgotten, in seconds. Whoever
/// started it may be gone.
const FORGOTTEN: f64 = 600.0;
/// One that says it's all done but not that it ended goes sooner.
const FULL: f64 = 5.0;
const MOST: usize = 16;

#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub id: String,
    pub title: String,
    /// How far it is, from 0 to 1.
    pub part: Option<f32>,
    /// Whoever said it is still there, and says so when it's over.
    pub held: bool,
    pub logo: Option<Logo>,
    since: f64,
    heard: f64,
}

/// What's said of a task.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct News {
    pub id: String,
    pub title: String,
    pub part: Option<f32>,
    pub held: bool,
    pub logo: Option<Logo>,
}

/// What a task looks like at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskFace {
    pub title: String,
    pub text: String,
    /// Of the ring, from 0 to 1.
    pub part: f32,
    pub logo: Option<Logo>,
}

impl Task {
    pub fn face(&self, now: f64) -> TaskFace {
        let gone = (now - self.since).max(0.0).floor();
        let (text, part) = match self.part {
            Some(p) => (format!("{:.0}%", p * 100.0), p),
            None => (clock(gone as f32), (gone % 60.0 / 60.0) as f32),
        };
        TaskFace { title: self.title.clone(), text, part, logo: self.logo.clone() }
    }

    fn ends(&self) -> f64 {
        let after = if self.part.is_some_and(|p| p >= 1.0) { FULL } else { FORGOTTEN };
        if self.held { f64::INFINITY } else { self.heard + after }
    }
}

#[derive(Debug, Default)]
pub struct Tasks(Vec<Task>);

impl Tasks {
    /// The one that was spoken of last.
    pub fn newest(&self) -> Option<&Task> {
        self.0.first()
    }

    pub fn has(&self, id: &str) -> bool {
        self.0.iter().any(|t| t.id == id)
    }

    pub fn hear(&mut self, news: News, now: f64) {
        let News { id, title, part, held, logo } = news;
        let since = self.0.iter().find(|t| t.id == id).map_or(now, |t| t.since);
        // whoever speaks of it again needn't repeat whose it is
        let logo = logo.or(self.end(&id));
        self.0.insert(0, Task { id, title, part, held, logo, since, heard: now });
        self.0.truncate(MOST);
    }

    /// Returns whose it was.
    pub fn end(&mut self, id: &str) -> Option<Logo> {
        let at = self.0.iter().position(|t| t.id == id)?;
        self.0.remove(at).logo
    }

    pub fn forget(&mut self, now: f64) {
        self.0.retain(|t| now < t.ends());
    }

    /// Seconds until the newest one looks different.
    pub fn changes_in(&self, now: f64) -> Option<f64> {
        let t = self.newest()?;
        let second = t.part.is_none().then(|| 1.0 - (now - t.since).max(0.0).fract());
        let end = Some(t.ends() - now).filter(|s| s.is_finite());
        [second, end].into_iter().flatten().reduce(f64::min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::marks::Mark;

    fn news(id: &str, title: &str, part: Option<f32>) -> News {
        News { id: id.into(), title: title.into(), part, held: part.is_none(), logo: None }
    }

    #[test]
    fn the_last_one_spoken_of_shows() {
        let mut t = Tasks::default();
        t.hear(news("a", "Backup", Some(0.4)), 0.0);
        t.hear(news("b", "Build", None), 10.0);
        assert_eq!(t.newest().unwrap().face(75.0).text, "1:05");
        t.hear(news("a", "Backup", Some(0.5)), 20.0);
        let face = t.newest().unwrap().face(20.0);
        assert_eq!((face.title.as_str(), face.text.as_str(), face.part), ("Backup", "50%", 0.5));
        t.end("a");
        assert_eq!(t.newest().unwrap().id, "b");
    }

    #[test]
    fn what_nobody_ends_is_forgotten() {
        let mut t = Tasks::default();
        t.hear(news("a", "Backup", Some(0.4)), 0.0);
        t.hear(news("b", "Build", None), 0.0);
        t.hear(news("c", "Copy", Some(1.0)), 0.0);
        assert_eq!(t.changes_in(1.0), Some(4.0));
        t.forget(6.0);
        assert_eq!(t.newest().unwrap().id, "b");
        assert_eq!(t.changes_in(6.25), Some(0.75));
        t.forget(1e6);
        assert_eq!((t.0.len(), t.newest().unwrap().id.as_str()), (1, "b"));
    }

    #[test]
    fn there_is_an_end_to_it() {
        let mut t = Tasks::default();
        (0..100).for_each(|i| t.hear(news(&i.to_string(), "x", None), 0.0));
        assert_eq!(t.0.len(), MOST);
    }

    #[test]
    fn its_icon_stays() {
        let (mut t, logo) = (Tasks::default(), Mark::named("docker").map(Logo::Mark));
        t.hear(News { logo: logo.clone(), ..news("a", "Build", Some(0.1)) }, 0.0);
        t.hear(news("a", "Build", Some(0.2)), 1.0);
        assert_eq!(t.newest().unwrap().face(1.0).logo, logo);
        assert_eq!((t.end("a"), t.end("a")), (logo, None));
    }
}
