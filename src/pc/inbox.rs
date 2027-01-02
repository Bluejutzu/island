//! What someone missed: the notifications Windows still has, by app.

use crate::pc::toasts::Toast;

#[derive(Clone, Debug, PartialEq)]
pub struct Missed {
    /// Windows' number for it.
    pub id: u32,
    pub toast: Toast,
    /// Seconds since 1970.
    pub at: i64,
}

impl Missed {
    /// Who it's from or what it's about, and what it says below that.
    pub fn says(&self) -> (String, String) {
        let line = |l: &String| l.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut lines = self.toast.lines.iter().map(line).filter(|l| !l.is_empty());
        let title = lines.next().unwrap_or_else(|| self.toast.name.clone());
        let rest = lines.collect::<Vec<_>>().join(" ");
        let rest = if rest.is_empty() && title != self.toast.name {
            self.toast.name.clone()
        } else {
            rest
        };
        (title, rest)
    }
}

/// Nothing of it is saved, as Windows has it anyway.
#[derive(Debug, Default)]
pub struct Inbox {
    /// The app with the newest one first, and below each other those of one app.
    all: Vec<Missed>,
    /// Taken off here, while Windows still gets to that.
    gone: Vec<u32>,
}

impl Inbox {
    /// Everything Windows has right now.
    pub fn hear(&mut self, mut all: Vec<Missed>) {
        self.gone.retain(|id| all.iter().any(|m| m.id == *id));
        all.retain(|m| !self.gone.contains(&m.id));
        let newest = |name: &str| all.iter().filter(|m| m.toast.name == name).map(|m| m.at).max();
        let mut keyed: Vec<_> = all
            .iter()
            .map(|m| ((newest(&m.toast.name), m.toast.name.clone(), m.at, m.id), m.clone()))
            .collect();
        keyed.sort_by(|(a, _), (b, _)| b.cmp(a));
        self.all = keyed.into_iter().map(|(_, m)| m).collect();
    }

    /// Without those of apps that may not show.
    pub fn list<'a>(&'a self, without: &'a [String]) -> impl Iterator<Item = &'a Missed> {
        self.all.iter().filter(|m| !without.contains(&m.toast.name))
    }

    /// Whether this one is the first of its app.
    pub fn leads(&self, without: &[String], i: usize) -> bool {
        let name = |i: usize| self.list(without).nth(i).map(|m| &m.toast.name);
        i == 0 || name(i) != name(i - 1)
    }

    pub fn take(&mut self, id: u32) {
        self.all.retain(|m| m.id != id);
        self.gone.push(id);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn missed(id: u32, name: &str, at: i64) -> Missed {
        let lines = vec!["Sam".into(), format!("Hello {id}")];
        Missed { id, toast: Toast { app: String::new(), name: name.into(), lines }, at }
    }

    fn ids(b: &Inbox, without: &[String]) -> Vec<u32> {
        b.list(without).map(|m| m.id).collect()
    }

    #[test]
    fn those_of_one_app_are_together() {
        let mut b = Inbox::default();
        b.hear(vec![missed(1, "Chat", 10), missed(2, "Mail", 20), missed(3, "Chat", 30)]);
        assert_eq!(ids(&b, &[]), [3, 1, 2]);
        assert_eq!([0, 1, 2].map(|i| b.leads(&[], i)), [true, false, true]);
        assert_eq!(ids(&b, &["Chat".into()]), [2]);
        // two apps at the same moment don't mix
        b.hear((0..6).map(|i| missed(i, ["Chat", "Mail"][i as usize % 2], 5)).collect());
        assert_eq!(ids(&b, &[]), [5, 3, 1, 4, 2, 0]);
    }

    #[test]
    fn what_was_taken_off_stays_off() {
        let mut b = Inbox::default();
        let all = || vec![missed(1, "Chat", 10), missed(2, "Mail", 20)];
        b.hear(all());
        b.take(2);
        // Windows still had it
        b.hear(all());
        assert_eq!(ids(&b, &[]), [1]);
        b.hear(vec![missed(1, "Chat", 10)]);
        assert!(b.gone.is_empty());
    }

    #[test]
    fn says_who_and_what() {
        let says = |lines: &[&str]| {
            let lines = lines.iter().map(|l| l.to_string()).collect();
            let m = missed(1, "Chat", 1);
            Missed { toast: Toast { lines, ..m.toast.clone() }, ..m }.says()
        };
        let both = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(says(&["Sam", "Lunch\r\nat  one?", "Yes"]), both("Sam", "Lunch at one? Yes"));
        assert_eq!(says(&["Backup is done"]), both("Backup is done", "Chat"));
        assert_eq!(says(&["", " "]), both("Chat", ""));
    }
}
