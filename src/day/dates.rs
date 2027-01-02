//! Counts days: `days until 1 March`, `Tage seit 24.12.2020` or `today + 6 weeks`. The
//! words of English, German, Spanish and French count, as with reminders.

use crate::day::calendar::{date, days, weekday};
use crate::day::remind::{AHEAD, WEEK, is};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    /// So many days, and the other one of the two that isn't today.
    Count(i64, i64),
    Day(i64),
}

const DAYS: &str = "day days tag tage días dias día dia jours jour";
const UNTIL: &str = "until till til to bis hasta avant jusqu'au jusqu’au jusqu'à jusqu’à";
const SINCE: &str = "since seit desde depuis";
const HOW_MANY: [&str; 5] = ["how many ", "wie viele ", "cuántos ", "cuantos ", "combien de "];
/// They say nothing in a date.
const SMALL: &str = "the of on zum zu dem den der am el la de del le du au à";
const WITHIN: &str = "in en dans";
const FROM: &str = "from after ab nach desde après";
const NOW: &str = "now jetzt ahora maintenant";

/// What people write, and how many days and months one of it has.
const UNITS: [(&str, i64, i64); 4] = [
    ("day days tag tage tagen día días dia dias jour jours", 1, 0),
    ("week weeks woche wochen semana semanas semaine semaines", 7, 0),
    ("month months monat monate monaten mes meses mois", 0, 1),
    ("year years jahr jahre jahren año años an ans", 0, 12),
];

const MONTHS: [&str; 12] = [
    "january jan januar jänner enero ene janvier janv",
    "february feb februar febrero février fevrier févr",
    "march mar märz maerz mär marzo mars",
    "april apr abril abr avril avr",
    "may mai mayo",
    "june jun juni junio juin",
    "july jul juli julio juillet juil",
    "august aug agosto ago août aout",
    "september sep sept septiembre septembre",
    "october oct oktober okt octubre octobre",
    "november nov noviembre novembre",
    "december dec dezember dez diciembre dic décembre decembre déc",
];

/// Which one is meant if nobody says the year.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Next,
    Last,
}

/// What's asked for, if it is. With `month_first`, people here write 12/24 and not 24/12.
pub fn answer(text: &str, today: i64, month_first: bool) -> Option<Answer> {
    if text.len() > 100 {
        return None;
    }
    let lower = text.trim().trim_end_matches(['?', '=', ' ']).to_lowercase();
    let asks = HOW_MANY.iter().find_map(|h| lower.strip_prefix(h)).unwrap_or(&lower);
    let apart = asks.replace('+', " + ").replace('−', " - ");
    let words: Vec<_> = apart.split_whitespace().collect();
    let d = Dates { today, month_first };
    d.count(&words).or_else(|| d.moved(&words).map(Answer::Day))
}

struct Dates {
    today: i64,
    month_first: bool,
}

impl Dates {
    fn count(&self, words: &[&str]) -> Option<Answer> {
        let [unit, side, day @ ..] = words else { return None };
        let side = match (is(DAYS, unit), is(UNTIL, side), is(SINCE, side)) {
            (true, true, _) => Side::Next,
            (true, _, true) => Side::Last,
            _ => return None,
        };
        let day = self.day(day, side)?;
        let many = if side == Side::Next { day - self.today } else { self.today - day };
        (many >= 0).then_some(Answer::Count(many, day))
    }

    /// `today + 6 weeks`, `in 30 days` or `2 weeks from Friday`.
    fn moved(&self, words: &[&str]) -> Option<i64> {
        if let [within, rest @ ..] = words
            && is(WITHIN, within)
        {
            return add(self.today, long(rest)?, 1);
        }
        if let Some(at) = words.iter().position(|w| ["+", "-", "plus", "minus"].contains(w)) {
            let by = if ["+", "plus"].contains(&words[at]) { 1 } else { -1 };
            return add(self.day(&words[..at], Side::Next)?, long(&words[at + 1..])?, by);
        }
        let at = words.iter().position(|w| is(FROM, w))?;
        let from = match &words[at + 1..] {
            [now] if is(NOW, now) => self.today,
            day => self.day(day, Side::Next)?,
        };
        add(from, long(&words[..at])?, 1)
    }

    fn day(&self, words: &[&str], side: Side) -> Option<i64> {
        let words: Vec<_> =
            words.iter().map(|w| w.trim_end_matches(',')).filter(|w| !is(SMALL, w)).collect();
        match words[..] {
            [one] => {
                if let Some((_, ahead)) = AHEAD.iter().find(|(all, _)| is(all, one)) {
                    return Some(self.today + ahead);
                }
                if let Some(w) = WEEK.iter().position(|all| is(all, one)) {
                    let ahead = (w as i64 - weekday(self.today)).rem_euclid(7);
                    return Some(match side {
                        Side::Next => self.today + if ahead == 0 { 7 } else { ahead },
                        Side::Last => self.today + ahead - 7,
                    });
                }
                self.numbers(one, side)
            }
            [_, _] | [_, _, _] => {
                let month = |w: &str| {
                    let w = w.trim_end_matches('.');
                    MONTHS.iter().position(|all| is(all, w)).map(|m| m as i64 + 1)
                };
                let (month, day) = match (month(words[0]), month(words[1])) {
                    (Some(m), None) => (m, words[1]),
                    (None, Some(m)) => (m, words[0]),
                    _ => return None,
                };
                self.find(words.get(2).copied(), month, nth(day)?, side)
            }
            _ => None,
        }
    }

    /// `1.3.`, `24/12/2026` or `2026-12-24`.
    fn numbers(&self, text: &str, side: Side) -> Option<i64> {
        let sign = ['.', '/', '-'].into_iter().find(|s| text.contains(*s))?;
        let text = if sign == '.' { text.trim_end_matches('.') } else { text };
        let parts: Vec<_> = text.split(sign).collect();
        if !parts.iter().all(|p| (1..=4).contains(&p.len())) {
            return None;
        }
        let (day, month, year) = match parts[..] {
            [y, m, d] if y.len() == 4 => (d, m, Some(y)),
            // 1-3 is more likely from one to three
            [_, _] if sign == '-' => return None,
            [m, d] if sign != '.' && self.month_first => (d, m, None),
            [m, d, y] if sign != '.' && self.month_first => (d, m, Some(y)),
            [d, m] => (d, m, None),
            [d, m, y] => (d, m, Some(y)),
            _ => return None,
        };
        self.find(year, number(month)?, number(day)?, side)
    }

    fn find(&self, year: Option<&str>, month: i64, day: i64, side: Side) -> Option<i64> {
        if let Some(y) = year {
            let year = match y.len() {
                2 => 2000 + number(y)?,
                4 => number(y)?,
                _ => return None,
            };
            return exact(year, month, day);
        }
        let (now, ..) = date(self.today);
        // the 29th of February can be eight years away
        (0..=8).find_map(|n| match side {
            Side::Next => exact(now + n, month, day).filter(|d| *d >= self.today),
            Side::Last => exact(now - n, month, day).filter(|d| *d <= self.today),
        })
    }
}

fn number(text: &str) -> Option<i64> {
    text.bytes().all(|b| b.is_ascii_digit()).then(|| text.parse().ok())?
}

/// `1`, `1.`, `1st` or `1er`.
fn nth(text: &str) -> Option<i64> {
    let end = text.find(|c: char| !c.is_ascii_digit()).unwrap_or(text.len());
    let (day, rest) = text.split_at(end);
    ["", ".", "st", "nd", "rd", "th", "er"].contains(&rest).then(|| number(day))?
}

/// That day, if there is one, in years Windows has a calendar for.
fn exact(year: i64, month: i64, day: i64) -> Option<i64> {
    if !(1601..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let found = days(year, month, day);
    (date(found) == (year, month, day)).then_some(found)
}

/// How many days and months `6 weeks` or `6weeks` are.
fn long(words: &[&str]) -> Option<(i64, i64)> {
    let (many, unit) = match words {
        [one] => one.split_at(one.find(|c: char| !c.is_ascii_digit())?),
        [many, unit] => (*many, *unit),
        _ => return None,
    };
    let many = number(many).filter(|_| many.len() <= 5)?;
    let (_, days, months) = UNITS.iter().find(|(all, ..)| is(all, unit))?;
    Some((many * days, many * months))
}

/// A month after the 31st is the last day of the next one, if that's shorter.
fn add(from: i64, (more, months): (i64, i64), by: i64) -> Option<i64> {
    let (year, month, day) = date(from + more * by);
    let all = year * 12 + month - 1 + months * by;
    let (year, month) = (all.div_euclid(12), all.rem_euclid(12) + 1);
    (0..4).find_map(|less| exact(year, month, day - less))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Friday, 25 December 2026.
    fn of(text: &str) -> String {
        let write = |d| {
            let (y, m, d) = date(d);
            format!("{y}-{m:02}-{d:02}")
        };
        match answer(text, days(2026, 12, 25), false) {
            Some(Answer::Count(n, d)) => format!("{n} {}", write(d)),
            Some(Answer::Day(d)) => write(d),
            None => String::new(),
        }
    }

    #[test]
    fn counts_days() {
        for (text, is) in [
            ("days until 1 March", "66 2027-03-01"),
            ("Days until March 1st?", "66 2027-03-01"),
            ("how many days until the 1st of march", "66 2027-03-01"),
            ("days to march 1, 2028", "432 2028-03-01"),
            ("days until 25 december", "0 2026-12-25"),
            ("days until 29 february", "431 2028-02-29"),
            ("days until friday", "7 2027-01-01"),
            ("days until tomorrow", "1 2026-12-26"),
            ("days since 1 march", "299 2026-03-01"),
            ("days since friday", "7 2026-12-18"),
            ("days since 24/12/2020", "2192 2020-12-24"),
            ("days since 2020-12-24", "2192 2020-12-24"),
            ("Tage bis 1. März", "66 2027-03-01"),
            ("Tage bis zum 1.3.", "66 2027-03-01"),
            ("wie viele Tage bis 1.3.27", "66 2027-03-01"),
            ("Tage seit 24.12.2020", "2192 2020-12-24"),
            ("días hasta el 1 de marzo", "66 2027-03-01"),
            ("jours jusqu'au 1er mars", "66 2027-03-01"),
            ("jours depuis le 1 mars", "299 2026-03-01"),
        ] {
            assert_eq!(of(text), is, "{text}");
        }
    }

    #[test]
    fn finds_the_day_after_a_while() {
        for (text, is) in [
            ("today + 30 days", "2027-01-24"),
            ("today+30days", "2027-01-24"),
            ("today - 2 weeks", "2026-12-11"),
            ("in 6 weeks", "2027-02-05"),
            ("in 2 months", "2027-02-25"),
            ("31 january + 1 month", "2027-02-28"),
            ("29 february 2028 + 1 year", "2029-02-28"),
            ("90 days from now", "2027-03-25"),
            ("2 weeks after 1 march", "2027-03-15"),
            ("heute + 30 Tage", "2027-01-24"),
            ("in 3 Monaten", "2027-03-25"),
            ("hoy + 2 semanas", "2027-01-08"),
            ("dans 10 jours", "2027-01-04"),
        ] {
            assert_eq!(of(text), is, "{text}");
        }
    }

    #[test]
    fn leaves_everything_else_alone() {
        for text in [
            "",
            "days",
            "days until",
            "days until then",
            "days until 31 february",
            "days until 31.2.2027",
            "days until 1 march 2020",
            "days since 1 march 2030",
            "days until 5",
            "in 5 min",
            "in 5",
            "in 30 days call Sam",
            "call Sam in 30 days",
            "5 + 3",
            "5 + 3 days",
            "1 march",
            "today",
            "today + 999999 days",
            "today + 99999 years",
            "days until 1-3",
        ] {
            assert_eq!(of(text), "", "{text}");
        }
    }

    #[test]
    fn reads_numbers_in_the_order_of_here() {
        let day = |text, month_first| match answer(text, days(2026, 12, 25), month_first) {
            Some(Answer::Count(_, d)) => date(d),
            other => panic!("{other:?}"),
        };
        assert_eq!(day("days until 3/4", true), (2027, 3, 4));
        assert_eq!(day("days until 3/4", false), (2027, 4, 3));
        assert_eq!(day("days until 3/4/28", true), (2028, 3, 4));
        // nobody writes points with the month first
        assert_eq!(day("days until 3.4.", true), (2027, 4, 3));
    }
}
