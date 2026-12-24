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
    fn says_what_started() {
        let live = |m: Option<&str>, c: Option<&str>| Live {
            microphone: m.map(User::new),
            camera: c.map(User::new),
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
