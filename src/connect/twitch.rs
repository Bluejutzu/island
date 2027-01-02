//! Who's live at Twitch of those someone follows: how it's asked, and what's new.

use serde_json::Value;

use crate::connect::feeds::{Note, Word};
use crate::connect::github::when;
use crate::music::lyrics::encoded;
use crate::program::slips::{LINES, Line};
use crate::program::talk::clean;

/// The island's own app at Twitch, which has no secret.
pub const CLIENT: &str = "yh3q3oedc6bviwcwt2dilf3vxtv6yl";
pub const LOGIN: &str = "https://id.twitch.tv/oauth2";
pub const API: &str = "https://api.twitch.tv/helix";
const SITE: &str = "https://www.twitch.tv/";
/// Who someone follows, and nothing else.
const SCOPE: &str = "user%3Aread%3Afollows";
/// Whoever started longer ago isn't news any more, such as after the PC slept.
const FRESH: i64 = 15 * 60;
const WORDS: usize = 40;

/// Asks for a page where someone can say yes.
pub fn asks() -> String {
    format!("client_id={CLIENT}&scopes={SCOPE}")
}

pub fn with_token(refresh: &str) -> String {
    format!("grant_type=refresh_token&refresh_token={}&client_id={CLIENT}", encoded(refresh))
}

pub struct Door {
    /// Where to say yes. The code is in there already.
    pub page: String,
    secret: String,
    /// Seconds between two tries, and until it's too late.
    pub every: u64,
    pub lasts: u64,
}

impl Door {
    pub fn read(page: &[u8]) -> Option<Self> {
        let v: Value = serde_json::from_slice(page).ok()?;
        let (page, secret) = (v["verification_uri"].as_str()?, v["device_code"].as_str()?);
        let good = page.starts_with(SITE) && !secret.is_empty();
        let every = v["interval"].as_u64().unwrap_or(5).max(1);
        let lasts = v["expires_in"].as_u64().unwrap_or(900);
        good.then(|| Self { page: page.into(), secret: secret.into(), every, lasts })
    }

    /// Asks whether someone said yes.
    pub fn form(&self) -> String {
        let kind = "urn:ietf:params:oauth:grant-type:device_code";
        format!("{}&device_code={}&grant_type={kind}", asks(), encoded(&self.secret))
    }

    /// Whether nobody said anything yet.
    pub fn waits(page: &[u8]) -> bool {
        let v: Option<Value> = serde_json::from_slice(page).ok();
        v.is_some_and(|v| v["message"] == "authorization_pending")
    }
}

/// Whose key that is.
pub fn who(page: &[u8]) -> Option<String> {
    let v: Value = serde_json::from_slice(page).ok()?;
    let id = v["user_id"].as_str()?;
    let good = !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit());
    good.then(|| id.to_owned())
}

/// Those who are live, from `after` on if there were more.
pub fn follows(who: &str, after: &str) -> String {
    format!("/streams/followed?user_id={who}&first=100&after={}", encoded(after))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Live {
    /// Its name in links.
    login: String,
    name: String,
    /// What's played, or whatever it is.
    about: String,
    since: i64,
}

/// Who's live, the ones with the most viewers first, and where it goes on.
pub fn read(page: &[u8]) -> Option<(Vec<Live>, String)> {
    let v: Value = serde_json::from_slice(page).ok()?;
    let all = v["data"].as_array()?.iter().filter_map(live).collect();
    Some((all, v["pagination"]["cursor"].as_str().unwrap_or_default().to_owned()))
}

fn live(v: &Value) -> Option<Live> {
    let text = |k: &str| clean(v[k].as_str().unwrap_or_default(), WORDS);
    let login = v["user_login"].as_str()?;
    let good = !login.is_empty() && login.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
    let name = Some(text("user_name")).filter(|n| !n.is_empty()).unwrap_or(login.into());
    let about = Some(text("game_name")).filter(|n| !n.is_empty()).unwrap_or(text("title"));
    good.then(|| Live { login: login.into(), name, about, since: when(&v["started_at"]) })
}

/// The card with the first of them. Nobody means there's none.
pub fn card(all: &[Live]) -> Word {
    let line = |l: &Live| Line { name: l.name.clone(), value: l.about.clone(), part: None };
    Word::Card(all.iter().take(LINES).map(line).collect(), format!("{SITE}directory/following"))
}

/// Who was live lately, and when that was.
#[derive(Default)]
pub struct Seen(Option<Vec<(String, i64)>>);

impl Seen {
    /// Says who began since the last look. At the first one nobody is new, and neither is
    /// someone who was only gone for a moment.
    pub fn news(&mut self, all: &[Live], now: i64) -> Vec<Word> {
        let first = self.0.is_none();
        let seen = self.0.get_or_insert_default();
        seen.retain(|(_, at)| now - at < FRESH);
        let mut news = Vec::new();
        for l in all {
            if let Some((_, at)) = seen.iter_mut().find(|(login, _)| *login == l.login) {
                *at = now;
                continue;
            }
            seen.push((l.login.clone(), now));
            if !first && now - l.since < FRESH {
                let note = Note::new(&l.name, &l.about, &format!("{SITE}{}", l.login));
                news.push(Word::Note(Note { own: "Live now", ..note }));
            }
        }
        news
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_798_801_200;

    fn someone(login: &str, ago: i64) -> Live {
        let (login, name) = (login.to_owned(), login.to_uppercase());
        Live { login, name, about: "Chess".into(), since: NOW - ago }
    }

    #[test]
    fn opens_only_its_own_page() {
        let page = |to: &str| {
            serde_json::json!({ "device_code": "se cret", "user_code": "ABCDEFGH", "interval": 5,
                "expires_in": 1800, "verification_uri": to })
            .to_string()
        };
        let door = Door::read(page("https://www.twitch.tv/activate?device-code=A").as_bytes());
        let door = door.unwrap();
        assert_eq!((door.every, door.lasts), (5, 1800));
        assert!(door.form().contains("&device_code=se%20cret&grant_type=urn:"));
        for bad in ["http://www.twitch.tv/x", "https://www.twitch.tv.example.com/", "calc.exe"] {
            assert!(Door::read(page(bad).as_bytes()).is_none(), "{bad}");
        }
        assert!(Door::waits(br#"{"status":400,"message":"authorization_pending"}"#));
        assert!(!Door::waits(br#"{"status":400,"message":"invalid device code"}"#));
        assert!(!Door::waits(b""));
        assert_eq!(who(br#"{"user_id":"4711"}"#).as_deref(), Some("4711"));
        assert!(who(br#"{"user_id":"1&x=2"}"#).is_none() && who(b"{}").is_none());
    }

    #[test]
    fn reads_who_is_live() {
        let page = br#"{"data":[
            {"user_login":"harbour_chess","user_name":"Harbour","game_name":"Chess","title":"Hi","started_at":"2027-01-01T11:00:00Z"},
            {"user_login":"quay","user_name":"","game_name":"","title":"Only\ntalking","started_at":"2027-01-01T10:00:00Z"},
            {"user_login":"../x","user_name":"Odd","started_at":"2027-01-01T10:00:00Z"}
        ],"pagination":{"cursor":"ab=="}}"#;
        let (all, more) = read(page).unwrap();
        assert_eq!((all.len(), more.as_str(), all[0].since), (2, "ab==", NOW));
        let Word::Card(lines, link) = card(&all) else { panic!() };
        let lines: Vec<_> = lines.iter().map(|l| (l.name.as_str(), l.value.as_str())).collect();
        assert_eq!(lines, [("Harbour", "Chess"), ("quay", "Only talking")]);
        assert!(link.starts_with(SITE));
        assert!(follows("1", &more).ends_with("&after=ab%3D%3D"));
        assert!(matches!(card(&[]), Word::Card(l, _) if l.is_empty()));
        assert!(read(b"{}").is_none() && read(br#"{"data":[]}"#).unwrap().1.is_empty());
    }

    #[test]
    fn says_who_just_started() {
        let mut seen = Seen::default();
        assert!(seen.news(&[someone("a", 60)], NOW).is_empty());
        let news = seen.news(&[someone("a", 60), someone("b", 60), someone("c", 7200)], NOW);
        let [Word::Note(n)] = &news[..] else { panic!("{news:?}") };
        assert_eq!((n.own, n.words.as_str()), ("Live now", "B · Chess"));
        assert_eq!(n.link, "https://www.twitch.tv/b");
        // one that was cut off and comes right back
        assert!(seen.news(&[], NOW + 60).is_empty());
        assert!(seen.news(&[someone("b", -120)], NOW + 180).is_empty());
        // and one that's back in the evening
        assert_eq!(seen.news(&[someone("b", -36_000)], NOW + 36_060).len(), 1);
        // the first one after nobody was live counts
        let mut seen = Seen::default();
        assert!(seen.news(&[], NOW).is_empty());
        assert_eq!(seen.news(&[someone("a", 60)], NOW).len(), 1);
    }
}
