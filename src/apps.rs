//! Which apps' songs count, and how the names Windows has for an app belong
//! together: `Spotify.exe` or `SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify` for
//! the media controls, and the program's file for the sound.

use crate::live::app_name;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Who {
    #[default]
    All,
    NoBrowsers,
    /// Only those that were picked.
    Picked,
}

/// Whose songs show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Apps {
    pub who: Who,
    /// Whatever `who` says about them.
    pub with: Vec<String>,
    pub without: Vec<String>,
}

fn holds(list: &[String], app: &str) -> bool {
    list.iter().any(|a| a.eq_ignore_ascii_case(app))
}

impl Apps {
    pub fn count(&self, app: &str) -> bool {
        if holds(&self.with, app) {
            return true;
        }
        !holds(&self.without, app)
            && match self.who {
                Who::All => true,
                Who::NoBrowsers => !is_browser(app),
                Who::Picked => false,
            }
    }

    pub fn flip(&mut self, app: &str) {
        let now = self.count(app);
        for list in [&mut self.with, &mut self.without] {
            list.retain(|a| !a.eq_ignore_ascii_case(app));
        }
        if self.count(app) == now {
            let list = if now { &mut self.without } else { &mut self.with };
            list.push(app.to_owned());
        }
    }

    /// Picking starts from the ones that count now.
    pub fn choose(&mut self, who: Who, known: &[String]) {
        if who != self.who {
            let picked = known.iter().filter(|a| who == Who::Picked && self.count(a));
            *self = Self { who, with: picked.cloned().collect(), without: Vec::new() };
        }
    }

    /// Every app there's something to say about: those that played lately, and
    /// those with a word in the settings.
    pub fn known(&self, lately: &[String]) -> Vec<String> {
        let mut list: Vec<String> = Vec::new();
        for app in lately.iter().chain(&self.with).chain(&self.without) {
            if !holds(&list, app) {
                list.push(app.clone());
            }
        }
        list
    }
}

/// Firefox goes by a number made from the folder it's in.
fn is_firefox(app: &str) -> bool {
    let id = app.split(';').next().unwrap_or(app);
    id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn is_browser(app: &str) -> bool {
    const BROWSERS: [&str; 12] = [
        "chrome",
        "chromium",
        "msedge",
        "firefox",
        "opera",
        "brave",
        "vivaldi",
        "arc",
        "zen",
        "librewolf",
        "waterfox",
        "iexplore",
    ];
    let app = app.to_lowercase();
    // a page installed as an app of its own is there on purpose
    if app.contains("_crx_") {
        return false;
    }
    let mut words = app.split(|c: char| !c.is_alphanumeric());
    is_firefox(&app) || words.any(|w| BROWSERS.contains(&w))
}

/// What people call it.
pub fn name(app: &str) -> String {
    if is_firefox(app) {
        return "Firefox".into();
    }
    let (package, inside) = app.split_once('!').unwrap_or((app, ""));
    let lower = app.to_lowercase();
    for (part, name) in [
        ("zunemusic", "Media Player"),
        ("zunevideo", "Films & TV"),
        ("spotify", "Spotify"),
        ("msedge", "Edge"),
        ("microsoftedge", "Edge"),
    ] {
        if lower.contains(part) {
            return name.into();
        }
    }
    // the part inside the package is often just called App
    let inside = inside.rsplit('.').next().unwrap_or(inside);
    let key = if !inside.is_empty() && !inside.eq_ignore_ascii_case("app") {
        inside.to_owned()
    } else if package.to_lowercase().ends_with(".exe") {
        format!("#{package}")
    } else if package.contains('_') {
        package.to_owned()
    } else {
        // `Chrome.Default` and `com.squirrel.TIDAL.TIDAL`
        let (first, last) = (package.split('.').next(), package.rsplit('.').next());
        let short = if is_browser(package) { first } else { last };
        short.unwrap_or(package).to_owned()
    };
    app_name(&key)
}

/// Whether the sound of the program at `path` is that of the app that plays.
pub fn plays(app: &str, path: &str) -> bool {
    let (app, path) = (app.to_lowercase(), path.to_lowercase());
    let file = path.rsplit('\\').next().unwrap_or(&path);
    if app == file {
        return true;
    }
    // a package `name_hash` lives in the folder `name_1.2.3.4_x64__hash`
    let package = app.split('!').next().unwrap_or(&app);
    if let Some((name, hash)) = package.rsplit_once('_') {
        let (start, end) = (format!("{name}_"), format!("__{hash}"));
        return path.split('\\').any(|f| f.starts_with(&start) && f.ends_with(&end));
    }
    let Some(program) = file.strip_suffix(".exe") else { return false };
    if is_firefox(&app) {
        return program == "firefox";
    }
    !program.is_empty() && app.split('.').any(|part| part == program)
}

#[cfg(test)]
mod tests {
    use super::*;

    const STORE: &str = "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify";

    #[test]
    fn knows_browsers() {
        for app in ["Chrome", "MSEdge", "308046B0AF4A39CB", "firefox.exe", "Chrome.Profile 1"] {
            assert!(is_browser(app), "{app}");
        }
        let not = ["Spotify.exe", STORE, "Chrome._crx_cinhimbnkkaeohfgghhklpknlk", "Search.exe"];
        for app in not {
            assert!(!is_browser(app), "{app}");
        }
    }

    #[test]
    fn names_people_know() {
        for (app, want) in [
            ("Spotify.exe", "Spotify"),
            (STORE, "Spotify"),
            ("MSEdge", "Edge"),
            ("Chrome", "Chrome"),
            ("Chrome.Default", "Chrome"),
            ("308046B0AF4A39CB", "Firefox"),
            ("Microsoft.ZuneMusic_8wekyb3d8bbwe!Microsoft.ZuneMusic", "Media Player"),
            ("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App", "Apple Music Win"),
            ("com.squirrel.TIDAL.TIDAL", "TIDAL"),
            ("foobar2000.exe", "Foobar2000"),
        ] {
            assert_eq!(name(app), want);
        }
    }

    #[test]
    fn finds_the_sound_of_a_player() {
        let packaged = r"C:\Program Files\WindowsApps\SpotifyAB.SpotifyMusic_1.2.3.4_x64__zpdnekdrzrea0\Spotify.exe";
        assert!(plays("Spotify.exe", r"C:\Users\me\AppData\Roaming\Spotify\Spotify.exe"));
        assert!(plays(STORE, packaged) && !plays(STORE, r"C:\Spotify.exe"));
        assert!(plays("MSEdge", r"C:\x\msedge.exe") && plays("Chrome.Default", r"C:\chrome.exe"));
        assert!(plays("308046B0AF4A39CB", r"C:\Mozilla Firefox\firefox.exe"));
        assert!(!plays("Spotify.exe", r"C:\x\chrome.exe") && !plays("", r"C:\x\chrome.exe"));
    }

    #[test]
    fn everyone_counts_until_you_say_otherwise() {
        let known = ["Spotify.exe", "Chrome", "vlc.exe"].map(String::from);
        let mut a = Apps::default();
        let on = |a: &Apps| known.iter().map(|k| a.count(k)).collect::<Vec<_>>();
        assert_eq!(on(&a), [true; 3]);
        a.flip("vlc.exe");
        assert_eq!((on(&a), a.without.len()), (vec![true, true, false], 1));
        a.flip("VLC.exe");
        assert_eq!(a, Apps::default());
        a.choose(Who::NoBrowsers, &known);
        assert_eq!(on(&a), [true, false, true]);
        a.flip("Chrome");
        assert_eq!((on(&a), a.with.len()), (vec![true; 3], 1));
        a.flip("Chrome");
        a.flip("vlc.exe");
        // picking starts from what's there
        a.choose(Who::Picked, &known);
        assert_eq!(on(&a), [true, false, false]);
        assert!(!a.count("new.exe"));
        a.flip("Spotify.exe");
        assert_eq!(on(&a), [false; 3]);
        assert_eq!(a.known(&known), known);
    }
}
