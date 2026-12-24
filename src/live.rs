//! Which app is using the microphone or the camera, by the name Windows keeps
//! for it.

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    /// The apps' names.
    pub microphone: Option<String>,
    pub camera: Option<String>,
}

impl Live {
    /// What to say when something started since `before`.
    pub fn news(&self, before: &Live) -> Option<(bool, String)> {
        let started = |now: &Option<String>, was: &Option<String>| now.is_some() && now != was;
        if started(&self.camera, &before.camera) {
            return self.camera.clone().map(|app| (true, format!("{app} uses the camera")));
        }
        let app = self.microphone.clone().filter(|_| started(&self.microphone, &before.microphone));
        app.map(|app| (false, format!("{app} is listening")))
    }
}

/// `C:#Program Files#Zoom#bin#Zoom.exe` or `Microsoft.WindowsCamera_8wekyb3d8bbwe`.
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
            microphone: m.map(Into::into),
            camera: c.map(Into::into),
        };
        let none = Live::default();
        assert_eq!(live(Some("Zoom"), None).news(&none), Some((false, "Zoom is listening".into())));
        let both = live(Some("Zoom"), Some("Zoom"));
        assert_eq!(both.news(&none), Some((true, "Zoom uses the camera".into())));
        assert_eq!(both.news(&both), None);
        assert_eq!(none.news(&both), None);
    }
}
