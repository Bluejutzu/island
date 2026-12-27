//! What Claude's app asks below its last answer, and the buttons to answer that with. The
//! app keeps both in the file of the chat.

use serde_json::Value;

use crate::talk::{ANSWER, clean};

/// More buttons than that aren't shown.
const MOST: usize = 4;
/// Longer than this isn't a question any more.
const LONGEST: usize = 300;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offer {
    /// The answer it's below.
    pub after: String,
    /// What the chat is called, which is on its window while it's the open one.
    pub title: String,
    pub asks: String,
    /// The words on the buttons, or none if one of them can't be told.
    pub answers: Vec<String>,
    /// They can be pressed right now.
    pub there: bool,
}

/// Whether the file that begins like this is the one of that chat.
pub fn is_of(start: &str, session: &str) -> bool {
    !session.is_empty() && start.contains(&format!("\"cliSessionId\":\"{session}\""))
}

impl Offer {
    /// Nothing while the chat works, or if it's about an answer before the last one.
    pub fn read(file: &str) -> Option<Self> {
        let all: Value = serde_json::from_str(file).ok()?;
        let (last, below) = (all["lastAssistantUuid"].as_str()?, &all["answerBox"]);
        if !all["turnOpenAt"].is_null() || below["afterUuid"].as_str() != Some(last) {
            return None;
        }
        let asks = clean(below["ask"].as_str()?, LONGEST);
        let buttons = below["actions"].as_array()?;
        // some only have a name inside the app, and half of a choice is none
        let label = |b: &Value| {
            let words = b["label"].as_str()?;
            (!words.is_empty() && clean(words, ANSWER) == words).then(|| words.to_owned())
        };
        let mut answers: Vec<String> =
            buttons.iter().map(label).collect::<Option<_>>().unwrap_or_default();
        let twice = (1..answers.len()).any(|i| answers[..i].contains(&answers[i]));
        if twice || answers.len() > MOST {
            answers.clear();
        }
        let title = all["title"].as_str().unwrap_or_default().to_owned();
        let any = !asks.is_empty() && !buttons.is_empty();
        let after = last.to_owned();
        any.then_some(Self { after, title, asks, answers, there: false })
    }

    /// Whether the chat is the one that's open in a window with this title.
    pub fn is_open_in(&self, window: &str) -> bool {
        let rest = window.strip_prefix(&self.title).filter(|_| !self.title.is_empty());
        rest.is_some_and(|r| r.is_empty() || r.starts_with(" — ") || r.starts_with(" - "))
    }

    /// Where its buttons begin among all of those in the window. They're one after the other,
    /// and only there once. A single one could be any that's called the same.
    pub fn place(&self, all: &[String]) -> Option<usize> {
        let n = self.answers.len();
        if n < 2 {
            return None;
        }
        let mut places = (0..all.len()).filter(|i| all[*i..].starts_with(&self.answers));
        places.next().filter(|_| places.next().is_none())
    }

    /// How many buttons there are, and how many fit beside each other. If they can't be
    /// pressed from here, it's one to go there.
    pub fn buttons(&self) -> (usize, usize) {
        if !self.there || self.answers.is_empty() {
            return (1, 1);
        }
        let longest = self.answers.iter().map(|a| a.chars().count()).max().unwrap_or(0);
        let n = self.answers.len();
        let fits = |n: usize| longest <= [ANSWER, 24, 15, 11][n - 1];
        (n, if fits(n) { n } else { 1 + (n > 1 && fits(2)) as usize })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(open: &str, after: &str, actions: &str) -> String {
        format!(
            r#"{{"recordKind":"ccd","sessionId":"local_1","cliSessionId":"ab-12","title":"Cart","turnOpenAt":{open},"lastAssistantUuid":"x","answerBox":{{"afterUuid":"{after}","recap":"Done.","ask":"Shall I  list them?","actions":{actions}}}}}"#
        )
    }

    #[test]
    fn it_is_about_the_last_answer() {
        let both = r#"[{"label":"List them"},{"label":"Not now"}]"#;
        let o = Offer::read(&file("null", "x", both)).unwrap();
        assert_eq!((o.title.as_str(), o.asks.as_str()), ("Cart", "Shall I list them?"));
        assert_eq!(o.after, "x");
        assert_eq!(o.answers, ["List them", "Not now"]);
        assert!(!o.there);
        assert_eq!(Offer::read(&file("17", "x", both)), None);
        assert_eq!(Offer::read(&file("null", "y", both)), None);
        assert_eq!(Offer::read(&file("null", "x", "[]")), None);
        for broken in ["", "{}", "[]", r#"{"lastAssistantUuid":"x","answerBox":7}"#] {
            assert_eq!(Offer::read(broken), None);
        }
    }

    #[test]
    fn half_of_a_choice_is_none() {
        for some in [
            r#"[{"action":"commit"},{"label":"Not now"}]"#,
            r#"[{"label":"Yes"},{"label":"Yes"}]"#,
            r#"[{"label":"Yes\u202e"}]"#,
            r#"[{"label":"1"},{"label":"2"},{"label":"3"},{"label":"4"},{"label":"5"}]"#,
        ] {
            let o = Offer::read(&file("null", "x", some)).unwrap();
            assert!(o.answers.is_empty(), "{some}");
            assert_eq!(Offer { there: true, ..o }.buttons(), (1, 1));
        }
    }

    #[test]
    fn the_file_and_the_window_are_the_right_ones() {
        let f = file("null", "x", "[]");
        assert!(is_of(&f, "ab-12"));
        assert!(!is_of(&f, "ab-1") && !is_of(&f, "local_1") && !is_of(&f, ""));
        let o = Offer { title: "Cart".into(), ..Offer::default() };
        assert!(o.is_open_in("Cart — Claude") && o.is_open_in("Cart"));
        assert!(!o.is_open_in("Cart total — Claude") && !o.is_open_in("Claude"));
        assert!(!Offer::default().is_open_in(" — Claude"));
    }

    #[test]
    fn its_buttons_are_the_ones_side_by_side() {
        let words = |all: &[&str]| all.iter().map(|a| a.to_string()).collect::<Vec<_>>();
        let of = |all: &[&str]| Offer { answers: words(all), ..Offer::default() };
        let o = of(&["Commit", "Not now"]);
        assert_eq!(o.place(&words(&["Commit", "Send", "Commit", "Not now", "Close"])), Some(2));
        assert_eq!(o.place(&words(&["Commit", "Send", "Not now"])), None);
        assert_eq!(o.place(&words(&["Not now", "Commit"])), None);
        let twice = words(&["Commit", "Not now", "Commit", "Not now"]);
        assert_eq!(o.place(&twice), None);
        assert_eq!(of(&["Commit"]).place(&words(&["Commit"])), None);
        assert_eq!(of(&[]).place(&words(&["Commit"])), None);
    }

    #[test]
    fn short_ones_are_beside_each_other() {
        let of = |all: &[&str]| {
            let answers = all.iter().map(|a| a.to_string()).collect();
            Offer { answers, there: true, ..Offer::default() }.buttons()
        };
        assert_eq!(of(&["Yes", "No", "Later"]), (3, 3));
        assert_eq!(of(&["Yes, and push it", "No", "Later"]), (3, 2));
        assert_eq!(of(&["Yes, and push it to the branch", "No"]), (2, 1));
        assert_eq!(of(&["Go on"]), (1, 1));
        let o = Offer { answers: vec!["Yes".into(), "No".into()], ..Offer::default() };
        assert_eq!(o.buttons(), (1, 1));
    }
}
