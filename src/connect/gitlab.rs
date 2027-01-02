//! The to-do list someone has at GitLab: what they're asked to review, where they're mentioned,
//! and what failed.

use serde_json::Value;

use crate::connect::feeds::{Note, Word, split};
use crate::program::talk::clean;

pub const SITE: &str = "https://gitlab.com";
/// The last ones are enough, as it asks again soon.
const PAGE: &str = "/api/v4/todos?state=pending&per_page=20";

/// A token someone made for the island, and the GitLab it's for.
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub site: String,
    key: String,
}

impl Token {
    /// The token alone, or behind the address of someone's own GitLab.
    pub fn read(text: &str) -> Option<Self> {
        let mut words = text.split_whitespace();
        let (first, second, none) = (words.next()?, words.next(), words.next().is_none());
        let (site, key) = match second {
            Some(key) => (split(first, "https")?.0, key),
            None => (SITE.into(), first),
        };
        let good = |c: char| c.is_ascii_alphanumeric() || "-_.".contains(c);
        let is = key.starts_with("glpat-") && (20..=300).contains(&key.len());
        (none && is && key.chars().all(good)).then(|| Self { site, key: key.into() })
    }

    pub fn write(&self) -> String {
        format!("{} {}", self.site, self.key)
    }

    pub fn page(&self) -> String {
        format!("{}{PAGE}", self.site)
    }

    pub fn header(&self) -> String {
        format!("PRIVATE-TOKEN: {}", self.key)
    }
}

/// Where to make one that may look and change nothing.
pub fn makes() -> String {
    format!("{SITE}/-/user_settings/personal_access_tokens?name=Island&scopes=read_api")
}

/// What's on the list, the newest last. `None` if that's no list.
pub fn read(page: &[u8]) -> Option<Vec<(u64, Word)>> {
    let v: Value = serde_json::from_slice(page).ok()?;
    let mut all: Vec<_> = v.as_array()?.iter().filter_map(item).collect();
    all.sort_by_key(|(id, _)| *id);
    Some(all)
}

fn item(v: &Value) -> Option<(u64, Word)> {
    let own = match v["action_name"].as_str()? {
        "assigned" => "Assigned to you",
        "mentioned" | "directly_addressed" => "You were mentioned",
        "build_failed" => "Checks failed",
        "approval_required" | "added_approver" => "Needs your approval",
        "review_requested" => "Waits for your review",
        "review_submitted" => "There’s a review",
        "review_approved" => "Approved",
        "review_changes_requested" => "Changes requested",
        "unmergeable" => "Can’t be merged",
        "merge_train_removed" => "Taken off the merge train",
        _ => "New on your to-do list",
    };
    let text = |s: &Value| s.as_str().unwrap_or_default().to_owned();
    let title = text(&v["target"]["title"]);
    let title = if title.is_empty() { text(&v["body"]) } else { title };
    let note = Note::new(&title, "", &text(&v["target_url"]));
    let from = clean(&text(&v["project"]["name"]), 40);
    Some((v["id"].as_u64()?, Word::Note(Note { own, from, ..note })))
}

/// What came since the last look. At the first one nothing is new.
pub fn news(all: Vec<(u64, Word)>, last: &mut Option<u64>) -> Vec<Word> {
    let newest = all.last().map_or(0, |(id, _)| *id);
    let before = last.replace(newest.max(last.unwrap_or_default()));
    let Some(before) = before else { return Vec::new() };
    all.into_iter().filter(|(id, _)| *id > before).map(|(_, w)| w).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "glpat-example-example";

    #[test]
    fn reads_a_token() {
        let t = Token::read(&format!(" {KEY}\n")).unwrap();
        assert_eq!((t.site.as_str(), Token::read(&t.write())), (SITE, Some(t.clone())));
        assert_eq!(t.header(), format!("PRIVATE-TOKEN: {KEY}"));
        let own = Token::read(&format!("git.example.com/groups {KEY}")).unwrap();
        assert!(own.page().starts_with("https://git.example.com/api/v4/todos?"));
        for bad in [
            "",
            "glpat-",
            "ghp_0123456789abcdefghij",
            "glpat-example\r\nexample-more",
            "http://example.com glpat-example-example",
            "a b c",
        ] {
            assert_eq!(Token::read(bad), None, "{bad}");
        }
    }

    fn page(ids: &[u64]) -> Vec<u8> {
        let one = |id: &u64| {
            serde_json::json!({
                "id": id, "action_name": "review_requested", "project": { "name": "harbour" },
                "target": { "title": "Winter hours" }, "target_url": "https://gitlab.com/quay/harbour/-/merge_requests/4",
            })
        };
        Value::from(ids.iter().map(one).collect::<Vec<_>>()).to_string().into_bytes()
    }

    #[test]
    fn says_what_is_new() {
        let all = read(&page(&[9, 7])).unwrap();
        let Word::Note(n) = &all[1].1 else { panic!() };
        assert_eq!(
            (all[1].0, n.own, n.words.as_str(), n.from.as_str()),
            (9, "Waits for your review", "Winter hours", "harbour")
        );
        assert!(n.link.ends_with("/merge_requests/4"));
        let mut last = None;
        assert!(news(all.clone(), &mut last).is_empty());
        assert!(news(all, &mut last).is_empty());
        assert_eq!(news(read(&page(&[12, 9, 10])).unwrap(), &mut last).len(), 2);
        // one that was done doesn't bring back the others
        assert!(news(read(&page(&[9])).unwrap(), &mut last).is_empty());
        assert!(news(read(&page(&[12])).unwrap(), &mut last).is_empty());
        // the first one on an empty list is news
        let mut last = None;
        assert!(news(read(&page(&[])).unwrap(), &mut last).is_empty());
        assert_eq!(news(read(&page(&[3])).unwrap(), &mut last).len(), 1);
        assert!(read(b"{\"message\":\"401\"}").is_none() && read(b"").is_none());
    }
}
