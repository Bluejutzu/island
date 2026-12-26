//! How busy the PC is, from what Windows counts since it started.

use crate::loads::sized;

/// Seconds between two looks, and until the first one says something.
pub const EACH: f64 = 2.0;
pub const FIRST: f64 = 0.4;
/// After a longer gap, such as while the PC slept, it starts over.
const GAP: f64 = 10.0;

/// What Windows has counted so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Count {
    /// In seconds.
    pub at: f64,
    /// The time all cores had nothing to do, and all of their time.
    pub idle: u64,
    pub all: u64,
    /// What each network adapter got and sent, in bytes.
    pub nets: Vec<(u64, u64, u64)>,
}

/// In percent, and bytes a second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Load {
    pub cpu: Option<u8>,
    pub memory: Option<u8>,
    pub net: Option<(u64, u64)>,
}

impl Count {
    /// It's time to look again.
    pub fn is_old(&self, now: f64, known: bool) -> bool {
        now - self.at >= if known { EACH } else { FIRST }
    }

    /// What happened since the one before.
    pub fn since(&self, old: &Self) -> (Option<u8>, Option<(u64, u64)>) {
        let time = self.at - old.at;
        if !(0.1..GAP).contains(&time) {
            return (None, None);
        }
        let all = self.all.saturating_sub(old.all);
        let idle = self.idle.saturating_sub(old.idle).min(all);
        let cpu = (all > 0).then(|| ((all - idle) as f64 / all as f64 * 100.0).round() as u8);
        // one that's new may have counted for a long time
        let (mut down, mut up) = (0, 0);
        for (id, got, sent) in &self.nets {
            if let Some((_, before, sent_before)) = old.nets.iter().find(|n| n.0 == *id) {
                down += got.saturating_sub(*before);
                up += sent.saturating_sub(*sent_before);
            }
        }
        let each = |bytes: u64| (bytes as f64 / time) as u64;
        (cpu, Some((each(down), each(up))))
    }
}

pub fn percent(v: Option<u8>) -> String {
    v.map_or("–".into(), |v| format!("{v}%"))
}

/// `1.2 MB/s`
pub fn speed(v: Option<u64>) -> String {
    v.map_or("–".into(), |v| format!("{}/s", sized(v)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_what_happened_meanwhile() {
        let old = Count { at: 10.0, idle: 1000, all: 4000, nets: vec![(1, 500, 100)] };
        let nets = vec![(1, 2_000_500, 1100), (2, 9_000_000, 9_000_000)];
        let new = Count { at: 12.0, idle: 1750, all: 5000, nets };
        assert_eq!(new.since(&old), (Some(25), Some((1_000_000, 500))));
        // an adapter that started over
        let less = Count { nets: vec![(1, 0, 0)], ..new.clone() };
        assert_eq!(less.since(&old).1, Some((0, 0)));
        // the PC slept, or it's the same moment
        assert_eq!(Count { at: 900.0, ..new.clone() }.since(&old), (None, None));
        assert_eq!(new.since(&new), (None, None));
        assert!(new.is_old(12.5, false) && !new.is_old(12.5, true) && new.is_old(14.0, true));
    }

    #[test]
    fn it_is_written_short() {
        assert_eq!((percent(Some(7)), percent(None)), ("7%".into(), "–".into()));
        assert_eq!((speed(Some(1_240_000)), speed(Some(80))), ("1.2 MB/s".into(), "80 B/s".into()));
    }
}
