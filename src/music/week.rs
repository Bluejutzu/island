//! What someone listens to, counted on this PC only.

/// Days since 1970, by the clock on the wall.
pub type Day = i64;

/// It forgets what's older than this.
const DAYS: Day = 31;
/// A song counts once it played for this many seconds.
const COUNTS: f32 = 30.0;
/// More than this between two looks, and the PC was asleep.
const GAP: f32 = 3.0;

/// How much of one song was heard on one day.
#[derive(Clone, Debug, PartialEq)]
struct Heard {
    day: Day,
    title: String,
    artist: String,
    seconds: f32,
    times: u32,
}

/// A song or an artist, for how long, and how often.
#[derive(Clone, Debug, PartialEq)]
pub struct Top {
    pub name: String,
    /// Who a song is by.
    pub by: String,
    pub seconds: f32,
    pub times: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Week {
    all: Vec<Heard>,
    /// How long this one has played since it came up.
    now: Option<(String, String, f32)>,
}

fn clean(text: &str) -> String {
    text.replace(['\t', '\r', '\n'], " ")
}

impl Week {
    pub fn parse(text: &str) -> Self {
        let line = |l: &str| {
            let mut parts = l.split('\t');
            let mut next = || parts.next();
            let (day, seconds) = (next()?.parse().ok()?, next()?.parse::<f32>().ok()?);
            let times = next()?.parse().ok()?;
            let (title, artist) = (next()?.into(), next()?.into());
            let fine = seconds.is_finite() && seconds >= 0.0;
            fine.then_some(Heard { day, title, artist, seconds, times })
        };
        Self { all: text.lines().filter_map(line).collect(), now: None }
    }

    pub fn write(&self) -> String {
        let line = |h: &Heard| {
            let (title, artist) = (clean(&h.title), clean(&h.artist));
            format!("{}\t{:.0}\t{}\t{title}\t{artist}\n", h.day, h.seconds, h.times)
        };
        self.all.iter().map(line).collect()
    }

    /// This song played for `seconds` more.
    pub fn hear(&mut self, day: Day, title: &str, artist: &str, seconds: f32) {
        if title.is_empty() || !(0.0..=GAP).contains(&seconds) {
            return;
        }
        let same = self.now.as_ref().is_some_and(|(t, a, _)| (&**t, &**a) == (title, artist));
        if !same {
            self.now = Some((title.into(), artist.into(), 0.0));
        }
        let before = self.now.as_ref().map_or(0.0, |(_, _, s)| *s);
        let after = before + seconds;
        if let Some((_, _, s)) = &mut self.now {
            *s = after;
        }
        if after < COUNTS {
            return;
        }
        // from here on it counts, with what was heard until now
        let first = before < COUNTS;
        let more = if first { after } else { seconds };
        let is = |h: &&mut Heard| h.day == day && h.title == title && h.artist == artist;
        match self.all.iter_mut().find(is) {
            Some(h) => {
                h.seconds += more;
                h.times += first as u32;
            }
            None => {
                self.all.retain(|h| h.day > day - DAYS);
                let (title, artist) = (title.into(), artist.into());
                self.all.push(Heard { day, title, artist, seconds: more, times: 1 });
            }
        }
    }

    /// It starts over, even with the same one.
    pub fn starts(&mut self) {
        self.now = None;
    }

    fn since(&self, today: Day, days: Day) -> impl Iterator<Item = &Heard> {
        self.all.iter().filter(move |h| h.day > today - days && h.day <= today)
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    /// Seconds of the last few days, all together.
    pub fn total(&self, today: Day, days: Day) -> f32 {
        self.since(today, days).map(|h| h.seconds).sum()
    }

    /// The same for each of them, the oldest first.
    pub fn each(&self, today: Day, days: Day) -> Vec<f32> {
        let of = |d: Day| self.since(today, days).filter(|h| h.day == d).map(|h| h.seconds).sum();
        (today - days + 1..=today).map(of).collect()
    }

    /// What played longest, `artists` or songs.
    pub fn top(&self, today: Day, days: Day, artists: bool) -> Vec<Top> {
        let mut list: Vec<Top> = Vec::new();
        for h in self.since(today, days) {
            let (name, by) =
                if artists { (&h.artist, String::new()) } else { (&h.title, h.artist.clone()) };
            if name.is_empty() {
                continue;
            }
            match list.iter_mut().find(|t| t.name == *name && t.by == by) {
                Some(t) => {
                    t.seconds += h.seconds;
                    t.times += h.times;
                }
                None => {
                    list.push(Top { name: name.clone(), by, seconds: h.seconds, times: h.times });
                }
            }
        }
        list.sort_by(|a, b| b.seconds.total_cmp(&a.seconds).then(a.name.cmp(&b.name)));
        list
    }
}

/// `45 min` or `3 h 20 min`.
pub fn lasted(seconds: f32) -> String {
    let minutes = (seconds / 60.0).round() as u32;
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// `once`, `twice`, `5 times`.
pub fn often(times: u32) -> String {
    match times {
        1 => "once".into(),
        2 => "twice".into(),
        n => format!("{n} times"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(w: &mut Week, day: Day, title: &str, artist: &str, seconds: usize) {
        w.starts();
        (0..seconds * 2).for_each(|_| w.hear(day, title, artist, 0.5));
    }

    #[test]
    fn counts_what_was_really_heard() {
        let mut w = Week::default();
        play(&mut w, 100, "Skipped", "A", 20);
        assert!(w.is_empty());
        play(&mut w, 100, "One", "A", 200);
        play(&mut w, 101, "One", "A", 100);
        play(&mut w, 101, "Two", "B", 250);
        let names = |artists| {
            let top = w.top(101, 7, artists);
            top.iter().map(|t| (t.name.clone(), t.seconds, t.times)).collect::<Vec<_>>()
        };
        assert_eq!(names(false), [("One".into(), 300.0, 2), ("Two".into(), 250.0, 1)]);
        assert_eq!(names(true), [("A".into(), 300.0, 2), ("B".into(), 250.0, 1)]);
        assert_eq!((w.total(101, 7), w.total(101, 1)), (550.0, 350.0));
        assert_eq!(w.each(101, 3), [0.0, 200.0, 350.0]);
        assert!(w.top(110, 7, true).is_empty());
        assert_eq!(Week::parse(&w.write()).all, w.all);
    }

    #[test]
    fn a_sleeping_pc_hears_nothing() {
        let mut w = Week::default();
        play(&mut w, 1, "One", "A", 31);
        w.hear(1, "One", "A", 4000.0);
        w.hear(1, "One", "A", -1.0);
        assert_eq!(w.total(1, 1), 31.0);
        // and a month later it's all gone
        play(&mut w, 40, "New", "A", 31);
        assert_eq!(w.all.len(), 1);
    }

    #[test]
    fn nonsense_is_left_out() {
        let w = Week::parse("x\n1\t2\n3\tNaN\t1\ta\tb\n5\t60\t2\ta\tb\n");
        assert_eq!(w.all.len(), 1);
        assert_eq!(
            [30.0, 2700.0, 12000.0, 7200.0].map(lasted),
            ["1 min", "45 min", "3 h 20 min", "2 h"]
        );
        assert_eq!([1, 2, 5].map(often), ["once", "twice", "5 times"]);
    }
}
