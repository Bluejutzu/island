//! Towns to know the time in. Which time zone each is in comes with the list of towns;
//! what time it is there is something Windows knows.

use crate::day::weather::Place;

/// As many fit on a card.
pub const CITIES: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct City {
    pub name: String,
    /// What Windows calls its time zone.
    pub zone: String,
}

impl City {
    /// `Tokyo = Tokyo Standard Time; Porto = GMT Standard Time`
    pub fn list(words: &str) -> Vec<Self> {
        let mut all: Vec<Self> = Vec::new();
        for (name, zone) in words.split(';').filter_map(|p| p.split_once('=')) {
            let (name, zone) = (Place::named(name.trim()).replace('=', ""), zone.trim());
            let new = Self { name, zone: zone.into() };
            let fine = !new.name.is_empty() && !zone.is_empty() && zone.len() < 100;
            if fine && all.len() < CITIES && !all.contains(&new) {
                all.push(new);
            }
        }
        all
    }

    pub fn write(all: &[Self]) -> String {
        let all: Vec<_> = all.iter().map(|c| format!("{} = {}", c.name, c.zone)).collect();
        if all.is_empty() { "none".into() } else { all.join("; ") }
    }
}

/// How someone asks for the time somewhere else, in English, German, Spanish and French.
const ASKS: [&str; 16] = [
    "time in ",
    "the time in ",
    "what time is it in ",
    "what's the time in ",
    "uhrzeit in ",
    "zeit in ",
    "wie spät ist es in ",
    "wie viel uhr ist es in ",
    "hora en ",
    "la hora en ",
    "qué hora es en ",
    "que hora es en ",
    "heure à ",
    "heure a ",
    "l'heure à ",
    "quelle heure est-il à ",
];

/// The town in `time in tokyo`.
pub fn asks(text: &str) -> Option<&str> {
    let text = text.trim().trim_end_matches('?').trim_end();
    let small = text.to_lowercase();
    let ask = ASKS.iter().find(|a| small.starts_with(**a))?;
    text.get(ask.len()..).map(str::trim).filter(|t| t.chars().count() > 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn come_back_the_same() {
        let city = |name: &str, zone: &str| City { name: name.into(), zone: zone.into() };
        let all = [
            city("Tokyo", "Tokyo Standard Time"),
            city("Ciudad de México", "Central Standard Time (Mexico)"),
        ];
        assert_eq!(City::list(&City::write(&all)), all);
        assert_eq!(City::list(&City::write(&[])), []);
        assert_eq!(City::list("Tokyo; = x; y =; a = b; a = b"), [city("a", "b")]);
        assert_eq!(City::list("a = 1; b = 2; c = 3; d = 4").len(), CITIES);
    }

    #[test]
    fn hears_which_town_is_meant() {
        for (text, town) in [
            ("time in tokyo", "tokyo"),
            ("Time in New York?", "New York"),
            ("Wie spät ist es in Lissabon", "Lissabon"),
            ("¿", ""),
            ("qué hora es en Lima", "Lima"),
            ("Quelle heure est-il à Montréal ?", "Montréal"),
            ("time in t", ""),
            ("bedtime in tokyo", ""),
        ] {
            assert_eq!(asks(text).unwrap_or_default(), town, "{text}");
        }
    }
}
