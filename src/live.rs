//! Which app is using the microphone or the camera, by the name Windows keeps
//! for it.

/// An app, by the name people know and the one that leads to its icon.
#[derive(Clone, Debug, PartialEq)]
pub struct User {
    pub name: String,
    pub app: String,
}

impl User {
    /// `C:#Program Files#Zoom#bin#Zoom.exe` or `Microsoft.WindowsCamera_8wekyb3d8bbwe`.
    pub fn new(key: &str) -> Self {
        let app = if key.contains('#') { key.replace('#', "\\") } else { format!("{key}!App") };
        Self { name: app_name(key), app }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    pub microphone: Option<User>,
    pub camera: Option<User>,
    /// Whoever has the microphone and is there to call others.
    pub call: Option<User>,
}

/// The programs people call each other with, by a part of their file or id, and
/// what they're called.
const CALLS: [(&str, &str); 12] = [
    ("discord", "Discord"),
    ("teams", "Teams"),
    ("zoom", "Zoom"),
    ("slack", "Slack"),
    ("whatsapp", "WhatsApp"),
    ("webex", "Webex"),
    ("ciscocollabhost", "Webex"),
    ("skype", "Skype"),
    ("telegram", "Telegram"),
    ("signal", "Signal"),
    ("viber", "Viber"),
    ("facetime", "FaceTime"),
];

impl User {
    /// The same by the usual name of that program, if it's there for calls.
    pub fn calls(&self) -> Option<Self> {
        let file = self.app.rsplit('\\').next()?.to_lowercase();
        // the maker of an app from the Store isn't what it does
        let file = file.split('_').next()?;
        let (_, name) = CALLS.iter().find(|(part, _)| file.contains(part))?;
        Some(Self { name: (*name).into(), app: self.app.clone() })
    }
}

/// What to say when an app started to listen or watch.
#[derive(Clone, Debug, PartialEq)]
pub struct Started {
    pub camera: bool,
    pub words: String,
    pub app: String,
}

impl Live {
    /// What to say when something started since `before`.
    pub fn news(&self, before: &Live) -> Option<Started> {
        let new = |now: &Option<User>, was: &Option<User>| now.clone().filter(|_| now != was);
        if let Some(User { name, app }) = new(&self.camera, &before.camera) {
            return Some(Started { camera: true, words: format!("{name} uses the camera"), app });
        }
        let User { name, app } = new(&self.microphone, &before.microphone)?;
        Some(Started { camera: false, words: format!("{name} is listening"), app })
    }
}

pub fn app_name(key: &str) -> String {
    let plain = key.contains('#');
    let last = if plain { key.rsplit('#').next() } else { key.split('_').next() };
    let last = last.unwrap_or(key);
    let name = match last.len().checked_sub(4).and_then(|at| last.split_at_checked(at)) {
        Some((name, end)) if end.eq_ignore_ascii_case(".exe") => name,
        _ if plain => last,
        _ => last.rsplit('.').next().unwrap_or(last),
    };
    let mut out = String::new();
    for c in name.chars() {
        let last = out.chars().last();
        if out.is_empty() {
            out.extend(c.to_uppercase());
        } else {
            // WindowsCamera is two words
            if !plain && c.is_uppercase() && last.is_some_and(|l| l.is_lowercase()) {
                out.push(' ');
            }
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_people_know() {
        assert_eq!(app_name("C:#Program Files#Google#Chrome#Application#chrome.exe"), "Chrome");
        assert_eq!(app_name("C:#Users#me#AppData#Local#Discord#app-1.0#Discord.exe"), "Discord");
        assert_eq!(app_name("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "Windows Camera");
        assert_eq!(app_name("MSTeams_8wekyb3d8bbwe"), "MSTeams");
        assert_eq!(app_name("C:#é#ü.exe"), "Ü");
        assert_eq!(app_name(""), "");
    }

    #[test]
    fn knows_who_calls() {
        let name = |key: &str| User::new(key).calls().map(|u| u.name);
        assert_eq!(name("C:#Users#me#Discord#app-1.0#Discord.exe").as_deref(), Some("Discord"));
        assert_eq!(name("MSTeams_8wekyb3d8bbwe").as_deref(), Some("Teams"));
        assert_eq!(name("5319275A.WhatsAppDesktop_cv1g1gvanyjgm").as_deref(), Some("WhatsApp"));
        assert_eq!(name("C:#Zoom#obs64.exe"), None);
        assert_eq!(name("Microsoft.WindowsSoundRecorder_8wekyb3d8bbwe"), None);
    }

    #[test]
    fn says_what_started() {
        let live = |m: Option<&str>, c: Option<&str>| Live {
            microphone: m.map(User::new),
            camera: c.map(User::new),
            call: None,
        };
        let says = |now: &Live, before: &Live| now.news(before).map(|s| (s.camera, s.words, s.app));
        let (zoom, none) = (Some("C:#Zoom.exe"), Live::default());
        let app = String::from("C:\\Zoom.exe");
        let listens = (false, "Zoom is listening".into(), app.clone());
        assert_eq!(says(&live(zoom, None), &none), Some(listens));
        let both = live(zoom, zoom);
        assert_eq!(says(&both, &none), Some((true, "Zoom uses the camera".into(), app)));
        assert_eq!(says(&both, &both), None);
        assert_eq!(says(&none, &both), None);
        assert_eq!(User::new("MSTeams_8wekyb3d8bbwe").app, "MSTeams_8wekyb3d8bbwe!App");
    }
}
