//! How busy the PC is, from what Windows counts since it started.

use std::collections::HashMap;

use crate::lang::decimal;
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
    /// The same as above for each core, and every program that runs, only for the page.
    pub cores: Vec<(u64, u64)>,
    pub runs: Vec<Run>,
}

/// A program that runs, and what it had of the processor so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Run {
    pub id: usize,
    /// When it started, as numbers are used again.
    pub born: i64,
    pub name: String,
    pub spent: u64,
    pub memory: u64,
}

/// All that run under the same name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct App {
    pub name: String,
    /// In percent, once it's known.
    pub cpu: Option<f32>,
    pub memory: u64,
}

/// The most of them there's room for.
pub const APPS: usize = 10;

/// In percent, and bytes a second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Load {
    pub cpu: Option<u8>,
    pub memory: Option<u8>,
    pub net: Option<(u64, u64)>,
    /// How many bytes of the memory are taken, and all there are.
    pub ram: Option<(u64, u64)>,
}

/// What only its page tells.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Close {
    pub cores: Vec<u8>,
    pub apps: Vec<App>,
    /// How much is on the drive with Windows, and how much fits.
    pub disk: Option<(u64, u64)>,
    /// How many minutes the PC has been on.
    pub on: u64,
}

/// How many looks it remembers.
pub const LOOKS: usize = 60;
/// The least a graph of the network is measured against, in bytes a second.
const LITTLE: u64 = 100_000;

/// A line from 0 to 1, with gaps where nobody looked.
pub type Trace = [Option<f32>; LOOKS];

/// What came of the last looks, the newest one last.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Past {
    at: f64,
    list: Vec<Load>,
}

impl Past {
    pub fn add(&mut self, at: f64, load: Load) {
        let gone = (at - self.at) / EACH;
        if gone < 0.6 {
            // a look in between only makes the last one newer
            self.list.pop();
        } else if !self.list.is_empty() {
            let missed = (gone.round() - 1.0).clamp(0.0, LOOKS as f64) as usize;
            self.list.extend((0..missed).map(|_| Load::default()));
        }
        self.list.push(load);
        self.list.drain(..self.list.len().saturating_sub(LOOKS));
        self.at = at;
    }

    fn trace(&self, part: impl Fn(&Load) -> Option<f32>) -> Trace {
        let mut out = [None; LOOKS];
        let first = LOOKS - self.list.len();
        self.list.iter().zip(&mut out[first..]).for_each(|(l, o)| *o = part(l));
        out
    }

    pub fn cpu(&self) -> Trace {
        self.trace(|l| Some(l.cpu? as f32 / 100.0))
    }

    pub fn memory(&self) -> Trace {
        self.trace(|l| Some(l.memory? as f32 / 100.0))
    }

    /// What came in and went out, both measured against the most of the two, or each
    /// against its own.
    pub fn net(&self, apart: bool) -> [Trace; 2] {
        let all = || self.list.iter().filter_map(|l| l.net);
        let most = |most: Option<u64>| most.unwrap_or(0).max(LITTLE);
        let (down, up) = (most(all().map(|n| n.0).max()), most(all().map(|n| n.1).max()));
        let (down, up) = if apart { (down, up) } else { (down.max(up), down.max(up)) };
        [
            self.trace(|l| Some(l.net?.0 as f32 / down as f32)),
            self.trace(|l| Some(l.net?.1 as f32 / up as f32)),
        ]
    }

    /// The most the processor had to do.
    pub fn most(&self) -> Option<u8> {
        self.list.iter().filter_map(|l| l.cpu).max()
    }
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

    /// How busy each core was since then.
    pub fn cores(&self, old: &Self) -> Vec<u8> {
        let part = |((idle, all), (idle_before, all_before)): (&(u64, u64), &(u64, u64))| {
            let all = all.saturating_sub(*all_before);
            let idle = idle.saturating_sub(*idle_before).min(all);
            ((all - idle) as f64 / all.max(1) as f64 * 100.0).round() as u8
        };
        self.cores.iter().zip(&old.cores).map(part).collect()
    }

    /// What keeps it busiest, all of one name together.
    pub fn apps(&self, old: Option<&Self>) -> Vec<App> {
        let old = old.filter(|o| !o.runs.is_empty() && self.all > o.all);
        let before: HashMap<_, _> = old.iter().flat_map(|o| &o.runs).map(|r| (r.id, r)).collect();
        let mut all: HashMap<&str, App> = HashMap::new();
        for r in &self.runs {
            let app = all.entry(&r.name).or_default();
            app.memory += r.memory;
            if let Some(o) = old {
                // one that's new did all of it since then
                let same = before.get(&r.id).filter(|b| b.born == r.born);
                let spent = r.spent.saturating_sub(same.map_or(0, |b| b.spent));
                let part = spent as f64 / (self.all - o.all) as f64 * 100.0;
                *app.cpu.get_or_insert(0.0) += part as f32;
            }
        }
        let mut list: Vec<_> =
            all.into_iter().map(|(name, a)| App { name: name.to_owned(), ..a }).collect();
        // what hardly does anything goes by its memory, so they don't swap places all the time
        let busy = |a: &App| (a.cpu.unwrap_or(0.0) * 2.0).round() as u32;
        list.sort_by(|a, b| {
            busy(b).cmp(&busy(a)).then(b.memory.cmp(&a.memory)).then(a.name.cmp(&b.name))
        });
        list.truncate(APPS);
        list
    }
}

pub fn percent(v: Option<u8>) -> String {
    v.map_or("–".into(), |v| format!("{v}%"))
}

/// `2.3%`
pub fn share(v: Option<f32>) -> String {
    v.map_or("–".into(), |v| decimal(&format!("{:.1}%", v.min(100.0))))
}

fn gb(bytes: u64) -> f64 {
    bytes as f64 / (1u64 << 30) as f64
}

/// `9.8 of 15.9 GB`, counted the way Windows does.
pub fn part((taken, all): (u64, u64)) -> String {
    if gb(all) < 100.0 {
        decimal(&format!("{:.1} of {:.1} GB", gb(taken), gb(all)))
    } else {
        format!("{:.0} of {:.0} GB", gb(taken), gb(all))
    }
}

/// `340 MB`, counted the same way.
pub fn room(bytes: u64) -> String {
    match bytes as f64 / (1u64 << 20) as f64 {
        mb if mb < 1000.0 => format!("{mb:.0} MB"),
        mb if mb >= 102_400.0 => format!("{:.0} GB", gb(bytes)),
        _ => decimal(&format!("{:.1} GB", gb(bytes))),
    }
}

/// `3 d 4 h`
pub fn lasting(minutes: u64) -> String {
    match (minutes / 1440, minutes / 60 % 24, minutes % 60) {
        (0, 0, m) => format!("{m} min"),
        (0, h, m) => format!("{h} h {m} min"),
        (d, h, _) => format!("{d} d {h} h"),
    }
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
        let old = Count {
            at: 10.0,
            idle: 1000,
            all: 4000,
            nets: vec![(1, 500, 100)],
            ..Count::default()
        };
        let nets = vec![(1, 2_000_500, 1100), (2, 9_000_000, 9_000_000)];
        let new = Count { at: 12.0, idle: 1750, all: 5000, nets, ..Count::default() };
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
    fn it_remembers_the_last_looks() {
        let load = |cpu, down| Load { cpu: Some(cpu), net: Some((down, 0)), ..Load::default() };
        let mut past = Past::default();
        assert_eq!((past.cpu(), past.most()), ([None; LOOKS], None));
        past.add(100.0, load(50, 1_000_000));
        past.add(102.4, load(20, 500_000));
        assert_eq!(past.cpu()[LOOKS - 3..], [None, Some(0.5), Some(0.2)]);
        assert_eq!((past.net(false)[0][LOOKS - 1], past.most()), (Some(0.5), Some(50)));
        // right after the last one
        past.add(102.8, load(30, 500_000));
        assert_eq!(past.cpu()[LOOKS - 3..], [None, Some(0.5), Some(0.3)]);
        // nothing is made up for the time nobody looked
        past.add(108.8, load(10, 0));
        assert_eq!(past.cpu()[LOOKS - 4..], [Some(0.3), None, None, Some(0.1)]);
        past.add(9000.0, load(40, 1000));
        assert_eq!((past.most(), past.cpu()[LOOKS - 2]), (Some(40), None));
        // next to nothing doesn't look like much
        assert_eq!(past.net(false)[0][LOOKS - 1], Some(0.01));
    }

    #[test]
    fn the_busiest_come_first() {
        let run = |id, born, name: &str, spent, memory| {
            let name = name.to_owned();
            Run { id, born, name, spent, memory }
        };
        let cores = vec![(100, 200), (0, 200)];
        let runs = vec![run(1, 5, "a", 100, 10), run(2, 5, "b", 0, 500), run(3, 5, "c", 900, 1)];
        let old = Count { at: 1.0, all: 1000, cores, runs, ..Count::default() };
        let cores = vec![(150, 300), (0, 300)];
        let runs = vec![
            run(1, 5, "a", 300, 10),
            run(4, 9, "a", 50, 20),
            run(2, 5, "b", 0, 500),
            // the same number, but another one
            run(3, 9, "c", 100, 1),
        ];
        let new = Count { at: 3.0, all: 2000, cores, runs, ..Count::default() };
        assert_eq!(new.cores(&old), [50, 100]);
        let app = |name: &str, cpu, memory| App { name: name.into(), cpu, memory };
        let all = [app("a", Some(25.0), 30), app("c", Some(10.0), 1), app("b", Some(0.0), 500)];
        assert_eq!(new.apps(Some(&old)), all);
        assert_eq!(new.apps(None)[0], app("b", None, 500));
    }

    #[test]
    fn it_is_written_short() {
        assert_eq!(part((10 << 30, 16 << 30)), "10.0 of 16.0 GB");
        assert_eq!(part((200 << 30, 931 << 30)), "200 of 931 GB");
        assert_eq!((room(340 << 20), room(3 << 29)), ("340 MB".into(), "1.5 GB".into()));
        assert_eq!([lasting(12), lasting(200), lasting(4560)], ["12 min", "3 h 20 min", "3 d 4 h"]);
        assert_eq!((share(Some(2.34)), share(None)), ("2.3%".into(), "–".into()));
        assert_eq!((percent(Some(7)), percent(None)), ("7%".into(), "–".into()));
        assert_eq!((speed(Some(1_240_000)), speed(Some(80))), ("1.2 MB/s".into(), "80 B/s".into()));
    }
}
