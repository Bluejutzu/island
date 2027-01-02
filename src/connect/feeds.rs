//! Apps that tell the island something by themselves once they're connected, and what each
//! of them says in the island's own terms: a note, a task that goes on, or a card.

use std::path::PathBuf;

use crate::connect::google::Event;
use crate::connect::microsoft::Task;
use crate::pc::marks::{Logo, Mark};
use crate::program::slips::{Line, is_site};
use crate::program::talk::clean;

/// No longer than what's read at a glance.
const TITLE: usize = 60;
const ABOUT: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feed {
    Obs,
    Ntfy,
    Home,
    GitLab,
    Microsoft,
    Twitch,
}

impl Feed {
    pub const ALL: [Self; 6] =
        [Self::Obs, Self::Ntfy, Self::Home, Self::GitLab, Self::Microsoft, Self::Twitch];

    pub fn name(self) -> &'static str {
        match self {
            Self::Obs => "OBS",
            Self::Ntfy => "ntfy",
            Self::Home => "Home Assistant",
            Self::GitLab => "GitLab",
            Self::Microsoft => "Outlook",
            Self::Twitch => "Twitch",
        }
    }

    /// What its page on the site is called, and the file with its key.
    pub fn word(self) -> &'static str {
        match self {
            Self::Obs => "obs",
            Self::Ntfy => "ntfy",
            Self::Home => "home-assistant",
            Self::GitLab => "gitlab",
            Self::Microsoft => "microsoft",
            Self::Twitch => "twitch",
        }
    }

    pub fn logo(self) -> Option<Logo> {
        let mark = match self {
            Self::Obs => "obsstudio",
            Self::Ntfy => "ntfy",
            Self::Home => "homeassistant",
            Self::GitLab => "gitlab",
            Self::Microsoft => "microsoft",
            Self::Twitch => "twitch",
        };
        Mark::named(mark).map(Logo::Mark)
    }

    /// Other words someone might look for.
    pub fn words(self) -> &'static str {
        match self {
            Self::Obs => "connect studio recording streaming live replay websocket",
            Self::Ntfy => "connect push notifications topic server phone alerts",
            Self::Home => "connect smart home hass lights sensors doors thermostat sign in",
            Self::GitLab => "connect git merge requests reviews pipelines todo token",
            Self::Microsoft => {
                "connect microsoft 365 hotmail live account calendar events tasks todo sync sign in"
            }
            Self::Twitch => "connect streams streamers channels live games sign in",
        }
    }

    /// Its page on the site, with what to do step by step.
    pub fn guide(self) -> String {
        format!("https://islandapp.dev/app/{}#guide", self.word())
    }

    pub fn file(self) -> String {
        format!("{}.key", self.word())
    }
}

/// Something to say for a moment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Note {
    /// The island's own words.
    pub own: &'static str,
    /// And what the app said.
    pub words: String,
    /// Where that is, such as a project.
    pub from: String,
    /// What a click opens: a site, or a file in its folder.
    pub link: String,
    pub file: Option<PathBuf>,
}

impl Note {
    pub fn new(title: &str, about: &str, link: &str) -> Self {
        let (title, about) = (clean(title, TITLE), clean(about, ABOUT));
        let words = match (title.is_empty(), about.is_empty()) {
            (false, false) => format!("{title} · {about}"),
            _ => title + &about,
        };
        let link = if is_site(link) { link.into() } else { String::new() };
        Self { words, link, ..Self::default() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Word {
    Note(Note),
    /// Goes on for so many seconds already, or stands still.
    Goes {
        id: &'static str,
        title: &'static str,
        ago: f64,
        paused: bool,
    },
    Ends(&'static str),
    /// What's on its card, and where that leads. Without lines there's none.
    Card(Vec<Line>, String),
    /// Everything in its calendar, and on its lists.
    Days(Vec<Event>),
    Tasks(Vec<Task>),
}

/// Whether that's the PC itself or something in the same house, where nobody has certificates.
pub fn is_near(host: &str) -> bool {
    if let Ok(at) = host.parse::<std::net::Ipv4Addr>() {
        return at.is_loopback() || at.is_private();
    }
    let host = host.to_ascii_lowercase();
    !host.is_empty() && !host.contains('.')
        || [".local", ".lan", ".home", ".internal", ".home.arpa"].iter().any(|e| host.ends_with(e))
}

/// `https://example.com:8123` of an address, and what comes behind it. Without encryption
/// it only takes what's near.
pub fn split(address: &str, usual: &str) -> Option<(String, String)> {
    let address = address.trim();
    if address.contains(|c: char| c.is_whitespace() || c.is_control() || "\"<>\\@".contains(c)) {
        return None;
    }
    let (kind, rest) = address.split_once("://").unwrap_or((usual, address));
    let kind = kind.to_ascii_lowercase();
    let (place, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let (host, port) = place.split_once(':').map_or((place, None), |(h, p)| (h, Some(p)));
    let fits = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '.';
    let good = !host.is_empty()
        && host.chars().all(fits)
        && port.is_none_or(|p| p.parse::<u16>().is_ok_and(|p| p > 0));
    let safe = kind == "https" || kind == "http" && is_near(host);
    (good && safe).then(|| (format!("{kind}://{}", place.to_ascii_lowercase()), path.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_it_in_one_line() {
        let note = |t, a, l| Note::new(t, a, l);
        assert_eq!(note("Door", "Someone\nrang", "").words, "Door · Someone rang");
        assert_eq!(
            (note("Door", "", "").words, note("", "Rang", "").words),
            ("Door".into(), "Rang".into())
        );
        assert_eq!(note("a", "b", "https://example.com/x").link, "https://example.com/x");
        for bad in ["calc.exe", "file:///c:/x.exe", "homeassistant://x", "https://a b"] {
            assert_eq!(note("a", "b", bad).link, "");
        }
        assert!(note(&"x".repeat(500), &"y".repeat(500), "").words.chars().count() < 200);
    }

    #[test]
    fn only_goes_without_encryption_at_home() {
        for near in [
            "localhost",
            "127.0.0.1",
            "192.168.1.4",
            "10.0.0.2",
            "172.20.1.1",
            "pi",
            "homeassistant.local",
            "nas.lan",
        ] {
            assert!(is_near(near), "{near}");
            assert!(split(&format!("http://{near}:8123"), "https").is_some(), "{near}");
        }
        for far in ["example.com", "8.8.8.8", "172.32.0.1", "local.example.com", ""] {
            assert!(!is_near(far), "{far}");
            assert!(split(&format!("http://{far}/x"), "https").is_none(), "{far}");
        }
    }

    #[test]
    fn takes_an_address_apart() {
        let s = |a| split(a, "https");
        let is = |a: &str, b: &str| Some((a.to_owned(), b.to_owned()));
        assert_eq!(s(" HTTPS://Example.com/Topic?a=b "), is("https://example.com", "/Topic?a=b"));
        assert_eq!(s("ntfy.sh/door"), is("https://ntfy.sh", "/door"));
        assert_eq!(s("http://pi:8123"), is("http://pi:8123", ""));
        for bad in [
            "",
            "https://",
            "ftp://pi/x",
            "https://a b/c",
            "https://me@example.com/x",
            "https://example.com:x/",
            "https://example.com:0/",
            "https://exa\"mple.com",
            "https://[::1]/x",
        ] {
            assert_eq!(s(bad), None, "{bad}");
        }
    }

    #[test]
    fn each_has_an_icon_and_a_file_of_its_own() {
        let mut files: Vec<_> = Feed::ALL.iter().map(|f| f.file()).collect();
        files.dedup();
        assert_eq!(files.len(), Feed::ALL.len());
        assert!(Feed::ALL.iter().all(|f| f.logo().is_some()));
    }
}
