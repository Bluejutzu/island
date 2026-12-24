//! What other programs say they're busy with, newest first.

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
    since: f64,
    heard: f64,
}

/// What a task looks like at one moment.
#[derive(Clone, Debug, PartialEq)]
pub struct TaskFace {
    pub title: String,
    pub text: String,
    /// Of the ring, from 0 to 1.
    pub part: f32,
}

impl Task {
    pub fn face(&self, now: f64) -> TaskFace {
        let gone = (now - self.since).max(0.0).floor();
        let (text, part) = match self.part {
            Some(p) => (format!("{:.0}%", p * 100.0), p),
            None => (clock(gone as f32), (gone % 60.0 / 60.0) as f32),
        };
        TaskFace { title: self.title.clone(), text, part }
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

    pub fn hear(&mut self, id: String, title: String, part: Option<f32>, held: bool, now: f64) {
        let since = self.0.iter().find(|t| t.id == id).map_or(now, |t| t.since);
        self.end(&id);
        self.0.insert(0, Task { id, title, part, held, since, heard: now });
        self.0.truncate(MOST);
    }

    pub fn end(&mut self, id: &str) {
        self.0.retain(|t| t.id != id);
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

    #[test]
    fn the_last_one_spoken_of_shows() {
        let mut t = Tasks::default();
        t.hear("a".into(), "Backup".into(), Some(0.4), false, 0.0);
        t.hear("b".into(), "Build".into(), None, true, 10.0);
        assert_eq!(t.newest().unwrap().face(75.0).text, "1:05");
        t.hear("a".into(), "Backup".into(), Some(0.5), false, 20.0);
        let face = t.newest().unwrap().face(20.0);
        assert_eq!((face.title.as_str(), face.text.as_str(), face.part), ("Backup", "50%", 0.5));
        t.end("a");
        assert_eq!(t.newest().unwrap().id, "b");
    }

    #[test]
    fn what_nobody_ends_is_forgotten() {
        let mut t = Tasks::default();
        t.hear("a".into(), "Backup".into(), Some(0.4), false, 0.0);
        t.hear("b".into(), "Build".into(), None, true, 0.0);
        t.hear("c".into(), "Copy".into(), Some(1.0), false, 0.0);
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
        (0..100).for_each(|i| t.hear(i.to_string(), "x".into(), None, true, 0.0));
        assert_eq!(t.0.len(), MOST);
    }
}
