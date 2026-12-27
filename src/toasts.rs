//! What other apps tell through Windows' notifications: which of them are new, whose may
//! show, and in which words.

use std::collections::VecDeque;

/// So many wait until the one before them is gone. Older ones are still in Windows.
const WAITS: usize = 3;
/// This many apps are listed in the settings.
pub const MOST: usize = 24;
/// More letters than that never fit on the island.
const LETTERS: usize = 160;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Toast {
    /// Windows' name for the app, and the one people know.
    pub app: String,
    pub name: String,
    /// What it says, the title first.
    pub lines: Vec<String>,
}

impl Toast {
    /// All of it in one line. `None` if there's nothing in it but pictures.
    pub fn words(&self) -> Option<String> {
        let line = |l: &String| l.split_whitespace().collect::<Vec<_>>().join(" ");
        let lines: Vec<_> = self.lines.iter().map(line).filter(|l| !l.is_empty()).collect();
        let (title, rest) = lines.split_first()?;
        let all =
            if rest.is_empty() { title.clone() } else { format!("{title}: {}", rest.join(" ")) };
        Some(all.chars().take(LETTERS).collect())
    }
}

/// Which notifications someone looked at already, by Windows' numbers for them.
#[derive(Debug, Default)]
pub struct Seen(Option<Vec<u32>>);

impl Seen {
    /// Those that came since the last look. What was there at the first one is no news.
    pub fn look(&mut self, now: Vec<u32>) -> Vec<u32> {
        let before = self.0.as_ref().unwrap_or(&now);
        let new = now.iter().filter(|id| !before.contains(id)).copied().collect();
        self.0 = Some(now);
        new
    }

    /// Nobody looked so far.
    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }
}

/// Those that wait for their turn, and who sent something so far.
#[derive(Debug, Default)]
pub struct Toasts {
    waits: VecDeque<Toast>,
    /// What people call them, and Windows' names.
    senders: Vec<(String, String)>,
}

impl Toasts {
    /// This app has sent something, now or before.
    pub fn meet(&mut self, name: &str, app: &str) {
        match self.senders.iter_mut().find(|(n, _)| n == name) {
            Some((_, known)) if known.is_empty() => *known = app.into(),
            Some(_) => {}
            None => self.senders.push((name.into(), app.into())),
        }
    }

    pub fn hear(&mut self, toast: Toast) {
        self.meet(&toast.name, &toast.app);
        self.waits.push_back(toast);
        while self.waits.len() > WAITS {
            self.waits.pop_front();
        }
    }

    /// The next one to show, without those of apps that may not.
    pub fn next(&mut self, without: &[String]) -> Option<Toast> {
        self.waits.retain(|t| !without.contains(&t.name));
        self.waits.pop_front()
    }

    pub fn clear(&mut self) {
        self.waits.clear();
    }

    /// The apps to choose from by their names, with Windows' name if it's known, and
    /// whether they may show.
    pub fn apps(&self, without: &[String]) -> Vec<(String, String, bool)> {
        let mut all = self.senders.clone();
        let new = without.iter().filter(|w| !self.senders.iter().any(|(n, _)| n == *w));
        all.extend(new.map(|w| (w.clone(), String::new())));
        all.sort_by_key(|(name, _)| name.to_lowercase());
        all.truncate(MOST);
        all.into_iter().map(|(n, app)| (n.clone(), app, !without.contains(&n))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toast(name: &str, lines: &[&str]) -> Toast {
        let lines = lines.iter().map(|l| l.to_string()).collect();
        Toast { app: format!("{name}!App"), name: name.into(), lines }
    }

    #[test]
    fn all_of_it_is_one_line() {
        let words = |lines: &[&str]| toast("Chat", lines).words();
        assert_eq!(words(&["Sam", "Lunch\r\nat  one?"]).unwrap(), "Sam: Lunch at one?");
        assert_eq!(words(&["Sam", "", "Lunch?", "Yes"]).unwrap(), "Sam: Lunch? Yes");
        assert_eq!(words(&["Backup is done"]).unwrap(), "Backup is done");
        assert_eq!((words(&[]), words(&[" ", ""])), (None, None));
        assert_eq!(words(&["ü".repeat(900).as_str()]).unwrap().chars().count(), LETTERS);
    }

    #[test]
    fn what_was_there_before_is_no_news() {
        let mut s = Seen::default();
        assert!(s.is_empty() && s.look(vec![1, 2]).is_empty() && !s.is_empty());
        assert_eq!(s.look(vec![1, 2, 3]), [3]);
        // one that's gone in Windows isn't new either
        assert!(s.look(vec![3]).is_empty());
        assert_eq!(s.look(vec![3, 4, 5]), [4, 5]);
    }

    #[test]
    fn only_a_few_wait() {
        let mut t = Toasts::default();
        ["a", "b", "c", "d"].iter().for_each(|n| t.hear(toast(n, &["Hello"])));
        // left out while it waits
        let without = ["c".to_string()];
        assert_eq!(t.next(&without).unwrap().name, "b");
        assert_eq!(t.next(&without).unwrap().name, "d");
        assert_eq!(t.next(&without), None);
        t.hear(toast("a", &["Hello"]));
        t.clear();
        assert_eq!(t.next(&[]), None);
    }

    #[test]
    fn everyone_who_sent_something_is_on_the_list() {
        let mut t = Toasts::default();
        t.meet("Mail", "mail!App");
        t.meet("Mail", "mail!App");
        t.hear(toast("chat", &["Hello"]));
        let without = ["Mail".to_string(), "Games".into()];
        let all = t.apps(&without);
        let all: Vec<_> = all.iter().map(|(n, a, on)| (n.as_str(), a.as_str(), *on)).collect();
        // also those that were left out and are silent since
        assert_eq!(
            all,
            [("chat", "chat!App", true), ("Games", "", false), ("Mail", "mail!App", false)]
        );
        t.meet("Games", "");
        t.meet("Games", "games!App");
        assert!(t.apps(&[]).contains(&("Games".into(), "games!App".into(), true)));
        (0..60).for_each(|i| t.meet(&format!("App {i}"), "x"));
        assert_eq!(t.apps(&without).len(), MOST);
    }
}
