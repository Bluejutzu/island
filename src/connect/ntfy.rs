//! Messages that are sent to a topic at ntfy, on its own site or someone's own server.

use serde_json::Value;

use crate::connect::feeds::{Note, Word, split};

/// What's less than this isn't meant to disturb anyone.
const USUAL: u64 = 3;
const LONGEST: usize = 64;
const TOPICS: usize = 10;

/// Where to listen: one topic, or several with a comma between them.
#[derive(Clone, Debug, PartialEq)]
pub struct Topic {
    site: String,
    topics: String,
    /// How to get into one that isn't for everyone, as ntfy has it in a link.
    auth: String,
}

impl Topic {
    /// `ntfy.sh/front-door`, or a whole link. Without `https` it has to say ntfy, as what was
    /// copied could be anything.
    pub fn read(link: &str) -> Option<Self> {
        let link = link.trim();
        if !link.contains("://") && !link.split('/').next().is_some_and(|h| h.contains("ntfy")) {
            return None;
        }
        let link = link.strip_prefix("ntfy://").unwrap_or(link);
        let (site, rest) = split(link, "https")?;
        let rest = rest.split('#').next()?;
        let (path, more) = rest.split_once('?').unwrap_or((rest, ""));
        let topics = path.strip_prefix('/')?.trim_end_matches('/');
        let fits = |t: &str| {
            let good = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
            (1..=LONGEST).contains(&t.len()) && t.chars().all(good)
        };
        let good = topics.split(',').all(fits) && topics.split(',').count() <= TOPICS;
        let auth = more.split('&').find_map(|p| p.strip_prefix("auth=")).unwrap_or_default();
        let safe = auth.chars().all(|c| c.is_ascii_alphanumeric() || "-_%=".contains(c));
        (good && safe).then(|| Self { site, topics: topics.into(), auth: auth.into() })
    }

    /// The same link again.
    pub fn write(&self) -> String {
        let auth =
            if self.auth.is_empty() { String::new() } else { format!("?auth={}", self.auth) };
        format!("{}/{}{auth}", self.site, self.topics)
    }

    /// What it's called, without the key.
    pub fn name(&self) -> String {
        let site = self.site.split("://").nth(1).unwrap_or_default();
        format!("{site}/{}", self.topics)
    }

    /// Where to listen, with everything since that message if there was one.
    pub fn socket(&self, since: Option<&str>) -> String {
        let site = self.site.replacen("http", "ws", 1);
        let since = since.map(|s| format!("since={s}"));
        let auth = (!self.auth.is_empty()).then(|| format!("auth={}", self.auth));
        let more: Vec<_> = since.into_iter().chain(auth).collect();
        let sign = if more.is_empty() { "" } else { "?" };
        format!("{site}/{}/ws{sign}{}", self.topics, more.join("&"))
    }
}

/// The number of a message, and what to say of it.
pub fn hear(text: &str) -> Option<(String, Option<Word>)> {
    let v: Value = serde_json::from_str(text).ok()?;
    if v["event"] != "message" {
        return None;
    }
    let id = v["id"].as_str().filter(|i| i.chars().all(|c| c.is_ascii_alphanumeric()))?;
    let text = |k: &str| v[k].as_str().unwrap_or_default();
    let loud = v["priority"].as_u64().unwrap_or(USUAL) >= USUAL;
    let title = if text("title").is_empty() { text("topic") } else { text("title") };
    let note = Note::new(title, text("message"), text("click"));
    Some((id.into(), loud.then_some(Word::Note(note))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_topic() {
        for link in
            ["ntfy.sh/front-door", "https://ntfy.sh/front-door/", " ntfy://ntfy.sh/front-door "]
        {
            let t = Topic::read(link).unwrap();
            assert_eq!(
                (t.name().as_str(), t.write().as_str()),
                ("ntfy.sh/front-door", "https://ntfy.sh/front-door")
            );
            assert_eq!(t.socket(None), "wss://ntfy.sh/front-door/ws");
            assert_eq!(t.socket(Some("aB1")), "wss://ntfy.sh/front-door/ws?since=aB1");
        }
        let own = Topic::read("http://192.168.1.4:8080/door,bell?auth=QmFzaWM").unwrap();
        assert_eq!(
            own.socket(Some("x")),
            "ws://192.168.1.4:8080/door,bell/ws?since=x&auth=QmFzaWM"
        );
        assert!(!own.name().contains("QmFzaWM"));
        assert_eq!(Topic::read(&own.write()), Some(own));
        let long = format!("ntfy.sh/{}", "x".repeat(65));
        for bad in [
            "",
            "door",
            "example.com/door",
            "ntfy.sh",
            "ntfy.sh/",
            "ntfy.sh/a/b",
            "ntfy.sh/a b",
            "ntfy.sh/ä",
            "ntfy.sh/a,,b",
            "http://example.com/door",
            "https://ntfy.sh/door?auth=a\"b",
            &long,
        ] {
            assert_eq!(Topic::read(bad), None, "{bad}");
        }
    }

    #[test]
    fn reads_messages() {
        let text = r#"{"id":"k1","event":"message","topic":"door","title":"Bell","message":"Someone rang","click":"https://example.com/cam","priority":4}"#;
        let (id, word) = hear(text).unwrap();
        let note = Note {
            words: "Bell · Someone rang".into(),
            link: "https://example.com/cam".into(),
            ..Note::default()
        };
        assert_eq!((id.as_str(), word), ("k1", Some(Word::Note(note))));
        // without a title it says where it's from
        let (_, word) =
            hear(r#"{"id":"k2","event":"message","topic":"door","message":"Rang"}"#).unwrap();
        assert!(matches!(word, Some(Word::Note(n)) if n.words == "door · Rang"));
        // quiet ones still count, so they don't come again
        assert_eq!(
            hear(r#"{"id":"k3","event":"message","message":"x","priority":2}"#),
            Some(("k3".into(), None))
        );
        for odd in [
            "",
            r#"{"event":"open"}"#,
            r#"{"event":"keepalive","id":"a"}"#,
            r#"{"id":"a&b","event":"message"}"#,
        ] {
            assert_eq!(hear(odd), None, "{odd}");
        }
    }
}
