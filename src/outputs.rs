//! What sound can come out of: what each is called, which are on the island, and which
//! is next.

/// This many fit next to each other on the island.
pub const SHOWN: usize = 3;
/// And this many are listed in the settings.
pub const MOST: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Speakers,
    Headphones,
    Screen,
}

impl Kind {
    /// Windows' number for what it looks like.
    pub fn of(windows: u32) -> Self {
        match windows {
            3 | 5 => Self::Headphones,
            9 => Self::Screen,
            _ => Self::Speakers,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Output {
    pub id: String,
    /// Such as Headphones, and whose they are.
    pub name: String,
    pub by: String,
    pub kind: Kind,
    /// Sound comes out of it right now.
    pub now: bool,
}

impl Output {
    /// As Windows writes it, which stays the same whatever else is there.
    pub fn whole(&self) -> String {
        if self.by.is_empty() { self.name.clone() } else { format!("{} ({})", self.name, self.by) }
    }

    /// As short as it can be without being mistaken for another one.
    pub fn short(&self, all: &[Self]) -> String {
        let alone = |f: fn(&Self) -> &str| all.iter().filter(|o| f(o) == f(self)).count() < 2;
        if alone(|o| &o.name) {
            self.name.clone()
        } else if !self.by.is_empty() && alone(|o| &o.by) {
            self.by.clone()
        } else {
            self.whole()
        }
    }
}

/// Those to choose from. The one in use counts, even if someone left it out.
fn chosen<'a>(all: &'a [Output], without: &[String]) -> Vec<&'a Output> {
    all.iter().filter(|o| o.now || !without.contains(&o.whole())).collect()
}

/// Those on the island, always with the one in use. None if there's no choice.
pub fn shown<'a>(all: &'a [Output], without: &[String]) -> Vec<&'a Output> {
    let list = chosen(all, without);
    if list.len() < 2 {
        return Vec::new();
    }
    let at = list.iter().position(|o| o.now).unwrap_or(0);
    let from = at.saturating_sub(1).min(list.len().saturating_sub(SHOWN));
    list.into_iter().skip(from).take(SHOWN).collect()
}

/// The one after the one in use, and after the last the first.
pub fn next<'a>(all: &'a [Output], without: &[String]) -> Option<&'a Output> {
    let list = chosen(all, without);
    let at = list.iter().position(|o| o.now).map_or(0, |i| i + 1);
    list.get(at % list.len().max(1)).copied().filter(|o| !o.now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some(names: &[(&str, &str)], now: usize) -> Vec<Output> {
        let one = |(i, (name, by)): (usize, &(&str, &str))| Output {
            id: i.to_string(),
            name: name.to_string(),
            by: by.to_string(),
            now: i == now,
            ..Output::default()
        };
        names.iter().enumerate().map(one).collect()
    }

    fn ids(list: &[&Output]) -> String {
        list.iter().map(|o| o.id.as_str()).collect()
    }

    #[test]
    fn names_are_short_unless_there_are_two() {
        let short = |all: &[Output]| all.iter().map(|o| o.short(all)).collect::<Vec<_>>();
        let all = some(&[("Speakers", "Realtek Audio"), ("Headphones", "USB Audio")], 0);
        assert_eq!(short(&all), ["Speakers", "Headphones"]);
        let all = some(&[("Speakers", "Realtek Audio"), ("Speakers", "USB Audio")], 0);
        assert_eq!(short(&all), ["Realtek Audio", "USB Audio"]);
        let all = some(&[("Speakers", "USB"), ("Speakers", "USB"), ("Line", "USB")], 0);
        assert_eq!(short(&all), ["Speakers (USB)", "Speakers (USB)", "Line"]);
    }

    #[test]
    fn the_next_one_goes_around() {
        let names = [("a", ""), ("b", ""), ("c", "")];
        let next = |now, without: &[&str]| {
            let without: Vec<_> = without.iter().map(|w| w.to_string()).collect();
            super::next(&some(&names, now), &without).map(|o| o.id.clone())
        };
        assert_eq!(next(0, &[]).unwrap(), "1");
        assert_eq!(next(2, &[]).unwrap(), "0");
        assert_eq!(next(0, &["b"]).unwrap(), "2");
        // out of one that was left out it goes on as well
        assert_eq!(next(1, &["b"]).unwrap(), "2");
        assert_eq!(next(0, &["b", "c"]), None);
        // nothing is in use while Windows moves from one to another
        assert_eq!(next(9, &[]).unwrap(), "0");
        assert_eq!(super::next(&[], &[]), None);
    }

    #[test]
    fn the_one_in_use_is_always_in_sight() {
        let names = [("a", ""), ("b", ""), ("c", ""), ("d", ""), ("e", "")];
        let seen = |now| ids(&shown(&some(&names, now), &[]));
        assert_eq!([0, 1, 2, 3, 4].map(seen), ["012", "012", "123", "234", "234"]);
        let without = ["b".to_string(), "c".into(), "d".into(), "e".into()];
        assert_eq!(ids(&shown(&some(&names, 0), &without)), "");
        assert_eq!(ids(&shown(&some(&names, 2), &without)), "02");
    }
}
