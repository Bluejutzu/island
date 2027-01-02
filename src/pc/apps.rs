//! Which apps' songs count, and how the names Windows has for an app belong
//! together: `Spotify.exe` or `SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify` for
//! the media controls, and the program's file for the sound.

use crate::connect::allies::Ally;
use crate::pc::live::app_name;
use crate::pc::marks::{Logo, Mark};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Who {
    #[default]
    All,
    NoBrowsers,
    /// Only those that were picked.
    Picked,
}

impl Who {
    pub const ALL: &[Self] = &[Self::All, Self::NoBrowsers, Self::Picked];
    pub const NAMES: &[&str] = &["Every app", "No browsers", "Only picked ones"];
}

/// Whose songs show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Apps {
    pub who: Who,
    /// Whatever `who` says about them.
    pub with: Vec<String>,
    pub without: Vec<String>,
}

/// Also when one of them is only what people call it.
fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || name(a).eq_ignore_ascii_case(&name(b))
}

fn holds(list: &[String], app: &str) -> bool {
    list.iter().any(|a| same(a, app))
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
            list.retain(|a| !same(a, app));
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Music,
    Video,
    Browser,
    /// Says and asks things with the `island` command.
    Tool,
}

/// Which of them to list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Only {
    #[default]
    All,
    /// Those that can be connected.
    Allies,
    Kind(Kind),
}

/// An app that's worth knowing.
pub struct Known {
    pub name: &'static str,
    pub kind: Kind,
    pub mark: &'static str,
    pub about: &'static str,
    /// What's in the names Windows has for it, if that isn't its own.
    keys: &'static [&'static str],
}

const fn app(
    kind: Kind,
    name: &'static str,
    mark: &'static str,
    about: &'static str,
    keys: &'static [&'static str],
) -> Known {
    Known { name, kind, mark, about, keys }
}

/// Has a page of its own, with the repositories.
pub const GITHUB: &str = "GitHub";

/// Those whose names begin alike have the longer one first.
#[rustfmt::skip]
const DIRECTORY: [Known; 59] = {
    use Kind::*;
    [
        app(Tool, "Claude", "claude", "Claude Code asks here, and shows whose turn it is", &[]),
        app(Tool, "ChatGPT", "chatgpt", "Codex asks here, and shows whose turn it is", &[]),
        app(Tool, GITHUB, "github", "Pull requests, checks and pushes of your repositories", &[]),
        app(Tool, "Google Calendar", "googlecalendar", "Your week, the next meeting, and new events", &[]),
        app(Tool, "Outlook", "microsoft", "Your calendar at Microsoft, and your tasks from To Do", &[]),
        app(Tool, "Home Assistant", "homeassistant", "A few things from your smart home, and its notifications", &[]),
        app(Tool, "OBS", "obsstudio", "How long you’ve been recording or live", &[]),
        app(Tool, "ntfy", "ntfy", "Messages from your own scripts and servers", &[]),
        app(Music, "Spotify", "spotify", "Songs, playlists and podcasts, with shuffle and repeat", &["spotify"]),
        app(Music, "Apple Music", "applemusic", "Songs from the catalogue and your own library", &["applemusic"]),
        app(Music, "YouTube Music", "youtubemusic", "Songs, live versions and music videos", &["youtube-music", "youtubemusic", "youtube music"]),
        app(Music, "TIDAL", "tidal", "Songs in high quality, with their credits", &["tidal"]),
        app(Music, "Deezer", "deezer", "Songs, and a mix that never ends", &["deezer"]),
        app(Music, "Amazon Music", "", "Songs and podcasts that come with Prime", &["amazonmusic", "amazon music"]),
        app(Music, "SoundCloud", "soundcloud", "Mixes, remixes and artists nobody knows yet", &["soundcloud"]),
        app(Music, "Qobuz", "", "Albums in studio quality", &["qobuz"]),
        app(Music, "Plexamp", "plex", "The music on your own Plex server", &["plexamp"]),
        app(Music, "Media Player", "", "The player that comes with Windows", &["zunemusic"]),
        app(Music, "iTunes", "itunes", "Your library, and what you bought in the store", &["itunes"]),
        app(Music, "foobar2000", "foobar2000", "Your own music files, just the way you like it", &["foobar2000"]),
        app(Music, "MusicBee", "", "Your own music files, neatly sorted", &["musicbee"]),
        app(Music, "AIMP", "", "Your own music files and radio stations", &["aimp"]),
        app(Music, "Winamp", "winamp", "Your own music files, like in the old days", &["winamp"]),
        app(Music, "Audible", "audible", "The audiobook you’re listening to", &["audible"]),
        app(Music, "Pocket Casts", "pocketcasts", "The podcast you’re listening to", &["pocketcasts", "pocket casts"]),
        app(Video, "VLC", "vlc", "Films and songs in any format there is", &["vlc"]),
        app(Video, "Netflix", "netflix", "Films and series", &["netflix"]),
        app(Video, "Films & TV", "", "The films app that comes with Windows", &["zunevideo"]),
        app(Video, "Plex", "plex", "The films on your own Plex server", &["plex"]),
        app(Video, "Kodi", "kodi", "Films and series, made for the large screen", &["kodi"]),
        app(Video, "mpv", "mpv", "Films in any format, without anything around them", &["mpv"]),
        app(Video, "Twitch", "twitch", "Live streams, and who’s live of those you follow", &["twitch"]),
        app(Video, "Crunchyroll", "crunchyroll", "Anime, new episodes included", &["crunchyroll"]),
        app(Browser, "Chrome", "chrome", "Videos and songs from any of its tabs", &[]),
        app(Browser, "Edge", "", "Videos and songs from any of its tabs", &["msedge", "microsoftedge"]),
        app(Browser, "Firefox", "firefox", "Videos and songs from any of its tabs", &[]),
        app(Browser, "Opera", "opera", "Videos and songs from any of its tabs", &[]),
        app(Browser, "Brave", "brave", "Videos and songs from any of its tabs", &[]),
        app(Browser, "Vivaldi", "vivaldi", "Videos and songs from any of its tabs", &[]),
        app(Browser, "Arc", "arc", "Videos and songs from any of its tabs", &[]),
        app(Browser, "Zen", "zen", "Videos and songs from any of its tabs", &[]),
        app(Tool, "Gemini", "gemini", "How long it takes, and how it went, with island run", &[]),
        app(Tool, "Copilot", "copilot", "Copilot CLI shows whose turn it is", &[]),
        app(Tool, "Cursor", "cursor", "How long it takes, and how it went, with island run", &[]),
        app(Tool, "Ollama", "ollama", "How long it takes, and how it went, with island run", &[]),
        app(Tool, "Perplexity", "perplexity", "How long it takes, and how it went, with island run", &[]),
        app(Tool, "Git", "git", "How long it takes, and how it went, with island run", &[]),
        app(Tool, "Docker", "docker", "How long it takes, and how it went, with island run", &[]),
        app(Tool, "npm", "npm", "How long it takes, and how it went, with island run", &[]),
        app(Tool, "pnpm", "pnpm", "How long it takes, and how it went, with island run", &[]),
        app(Tool, "Yarn", "yarn", "How long it takes, and how it went, with island run", &[]),
        app(Tool, "Bun", "bun", "How long it takes, and how it went, with island run", &[]),
        app(Tool, "Deno", "deno", "How long it takes, and how it went, with island run", &[]),
        app(Tool, "Node", "node", "How long it takes, and how it went, with island run", &[]),
        app(Tool, "Rust", "rust", "How long it takes, and how it went, with island run", &[]),
        app(Tool, "Python", "python", "How long it takes, and how it went, with island run", &[]),
        app(Tool, "Go", "go", "How long it takes, and how it went, with island run", &[]),
        app(Tool, "GitLab", "gitlab", "Reviews, mentions and failed checks from your to-do list", &[]),
        app(Tool, "Codeberg", "codeberg", "How long it takes, and how it went, with island run", &[]),
    ]
};

pub fn known(name: &str) -> Option<&'static Known> {
    DIRECTORY.iter().find(|k| k.name.eq_ignore_ascii_case(name))
}

/// What people call whoever has this icon.
pub fn speaker(logo: &Logo) -> String {
    match logo {
        Logo::Mark(m) => {
            let known = DIRECTORY.iter().find(|k| k.kind == Kind::Tool && k.mark == m.name);
            known.map_or_else(|| app_name(m.name), |k| k.name.into())
        }
        Logo::App(file) => name(file.rsplit(['\\', '/']).next().unwrap_or(file)),
    }
}

/// One of the apps on the page that lists them.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    /// What the settings know it by.
    pub id: String,
    pub name: String,
    pub about: String,
    pub kind: Kind,
    /// Whether it may be on the island.
    pub on: bool,
    /// It was there already.
    pub seen: bool,
    /// It's connected.
    pub joined: bool,
    /// Whose icon it has: a mark, or an app.
    pub logo: String,
}

impl Card {
    /// What to connect, if it's one of those.
    pub fn ally(&self) -> Option<Ally> {
        Ally::ALL.into_iter().find(|a| a.app() == self.name)
    }
}

/// Those in `joined`, which are connected, then those that were there lately, and then
/// all others worth knowing. `spoke` are the ones that used the command, with their icons,
/// and `quiet` those that may not.
pub fn directory(
    apps: &Apps,
    lately: &[String],
    spoke: &[(String, String)],
    quiet: &[String],
    joined: &[Ally],
) -> Vec<Card> {
    let mut list: Vec<Card> = Vec::new();
    let hushed = |name: &str| quiet.iter().any(|q| q.eq_ignore_ascii_case(name));
    // one that plays and can be connected is there once, so it's off if either is
    let allied = |name: &str| Ally::ALL.iter().any(|a| a.app() == name);
    let plays = |app: &str, name: &str| apps.count(app) && !(allied(name) && hushed(name));
    let about = |k: Option<&Known>, other: &str| k.map_or(other, |k| k.about).to_string();
    for app in lately {
        let name = name(app);
        let of = known(&name);
        let other = if is_browser(app) { Kind::Browser } else { Kind::Music };
        list.push(Card {
            id: app.clone(),
            about: about(of, "Played something lately"),
            kind: of.map_or(other, |k| k.kind),
            on: plays(app, &name),
            seen: true,
            joined: false,
            logo: app.clone(),
            name,
        });
    }
    for (name, logo) in spoke {
        let same = |c: &Card| c.name.eq_ignore_ascii_case(name);
        let once = allied(name) && known(name).is_some_and(|k| k.kind != Kind::Tool);
        if once || list.iter().any(|c| c.kind == Kind::Tool && same(c)) {
            continue;
        }
        list.push(Card {
            id: name.clone(),
            about: about(known(name), "Used the island command lately"),
            kind: Kind::Tool,
            on: !hushed(name),
            seen: true,
            joined: false,
            logo: logo.clone(),
            name: name.clone(),
        });
    }
    for k in &DIRECTORY {
        if list.iter().any(|c| c.name.eq_ignore_ascii_case(k.name)) {
            continue;
        }
        list.push(Card {
            id: k.name.into(),
            name: k.name.into(),
            about: k.about.into(),
            kind: k.kind,
            on: if k.kind == Kind::Tool { !hushed(k.name) } else { plays(k.name, k.name) },
            seen: false,
            joined: false,
            logo: k.mark.into(),
        });
    }
    for c in &mut list {
        c.joined = c.ally().is_some_and(|a| joined.contains(&a));
    }
    list.sort_by_key(|c| (!c.joined, !c.seen));
    list
}

/// Which of them are looked for, by a kind or a few letters.
pub fn found(all: &[Card], only: Only, words: &str) -> Vec<usize> {
    let words = words.trim().to_lowercase();
    let has = |c: &Card| {
        let more = match c.ally() {
            Some(Ally::Feed(f)) => f.words(),
            _ => "",
        };
        let texts: [&str; 3] = [&c.name, &c.about, more];
        texts.iter().any(|t| t.to_lowercase().contains(&words))
    };
    let fits = |c: &Card| {
        let listed = match only {
            Only::All => true,
            Only::Allies => c.ally().is_some(),
            Only::Kind(k) => k == c.kind,
        };
        listed && has(c)
    };
    (0..all.len()).filter(|i| fits(&all[*i])).collect()
}

/// The icon of an app, when its own can't be had.
pub fn mark(app: &str) -> Option<Mark> {
    let of = known(&name(app)).map_or(app, |k| k.mark);
    Mark::named(of)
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

/// Whether it's surely a song, although a browser or an app for films plays it. Windows is
/// no help there, as browsers call everything music.
pub fn is_song(app: &str, title: &str, artist: &str, album: &str) -> bool {
    const SAYS: [&str; 8] = [
        "official video",
        "official music video",
        "music video",
        "official audio",
        "audio",
        "lyric",
        "visualizer",
        "visualiser",
    ];
    let films = known(&name(app)).is_some_and(|k| k.kind == Kind::Video);
    let lower = app.to_lowercase();
    // YouTube as an app of its own, which YouTube Music isn't
    let page = lower.contains("youtube") && !lower.contains("music");
    if !films && !page && !is_browser(app) || !album.trim().is_empty() {
        return true;
    }
    // YouTube's own channels for artists
    let channel = artist.ends_with(" - Topic") || artist.to_lowercase().ends_with("vevo");
    let title = title.to_lowercase();
    let aside = title.split(['(', '[']).skip(1).filter_map(|p| p.split([')', ']']).next());
    channel || aside.map(str::trim).any(|p| SAYS.iter().any(|s| p.starts_with(s)))
}

/// What people call it.
pub fn name(app: &str) -> String {
    if is_firefox(app) {
        return "Firefox".into();
    }
    let (package, inside) = app.split_once('!').unwrap_or((app, ""));
    let lower = app.to_lowercase();
    // Perplexity isn't Plex
    let named = DIRECTORY.iter().find(|k| app.eq_ignore_ascii_case(k.name));
    let known = || DIRECTORY.iter().find(|k| k.keys.iter().any(|p| lower.contains(p)));
    if let Some(k) = named.or_else(known) {
        return k.name.into();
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
            ("AppleInc.AppleMusicWin_nzyj5cx40ttqa!App", "Apple Music"),
            ("com.squirrel.TIDAL.TIDAL", "TIDAL"),
            ("foobar2000.exe", "foobar2000"),
            ("Plexamp.exe", "Plexamp"),
            ("Plex.exe", "Plex"),
            ("Harp.exe", "Harp"),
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

    #[test]
    fn the_directory_lists_everyone_once() {
        let lately = ["Spotify.exe", "Chrome", "Harp.exe"].map(String::from);
        let spoke = [("npm", "npm"), ("Harp", "C:\\Harp.exe")].map(|(a, b)| (a.into(), b.into()));
        let quiet = ["Npm".to_string()];
        let mut a = Apps::default();
        let all = |a: &Apps| directory(a, &lately, &spoke, &quiet, &[]);
        let list = all(&a);
        let find =
            |list: &[Card], name: &str| list.iter().find(|c| c.name == name).cloned().unwrap();
        assert_eq!(list.iter().filter(|c| c.seen).count(), 5);
        assert!(list.windows(2).all(|w| w[0].seen || !w[1].seen));
        for name in ["Spotify", "npm", "Chrome", "Netflix"] {
            assert_eq!(list.iter().filter(|c| c.name == name).count(), 1, "{name}");
        }
        assert_eq!((find(&list, "npm").on, find(&list, "Git").on), (false, true));
        // one that never played can be left out, by the name on its card
        a.flip(&find(&list, "Netflix").id);
        assert!(!a.count("4DF9E0F8.Netflix_mcm4njqhnhss8!Netflix.App"));
        assert!(!find(&all(&a), "Netflix").on);
        a.flip("4DF9E0F8.Netflix_mcm4njqhnhss8!Netflix.App");
        assert_eq!(a, Apps::default());
        let names = |kind, words| {
            found(&list, kind, words).iter().map(|i| list[*i].name.clone()).collect::<Vec<_>>()
        };
        assert_eq!(names(Only::All, " TID"), ["TIDAL"]);
        assert_eq!(names(Only::Kind(Kind::Browser), "").len(), 8);
        assert_eq!(names(Only::Kind(Kind::Music), "firefox"), Vec::<String>::new());
        // and by what they're for
        assert_eq!(names(Only::Allies, "smart home"), ["Home Assistant"]);
        assert_eq!(names(Only::All, "hotmail"), ["Outlook"]);
        assert_eq!(names(Only::Allies, "").len(), Ally::ALL.len());
    }

    /// Whatever it did already, and whatever is connected.
    #[test]
    fn everyone_to_connect_is_there_once() {
        let who = |a: &Ally| (a.app().to_string(), a.word().to_string());
        let spoke: Vec<_> = Ally::ALL.iter().map(who).collect();
        let played = ["Spotify.exe", "TwitchInteractive.Twitch_abc!App"].map(String::from);
        for joined in [&[][..], &Ally::ALL[..]] {
            for (lately, spoke) in [(&[][..], &[][..]), (&played[..], &spoke[..])] {
                let list = directory(&Apps::default(), lately, spoke, &[], joined);
                for a in Ally::ALL {
                    let own: Vec<_> = list.iter().filter(|c| c.name == a.app()).collect();
                    assert_eq!(own.len(), 1, "{a:?}");
                    assert_eq!((own[0].ally(), own[0].on), (Some(a), true));
                    assert_eq!(own[0].joined, !joined.is_empty());
                }
                // those come first
                let first = list.iter().take_while(|c| c.joined).count();
                assert_eq!(first, joined.len());
                assert!(list[first..].windows(2).all(|w| w[0].seen || !w[1].seen));
            }
        }
        // off is off, whether that was said about its streams or its notes
        let hushed = ["Twitch".to_string()];
        let list = directory(&Apps::default(), &[], &[], &hushed, &[]);
        assert!(list.iter().any(|c| c.name == "Twitch" && !c.on));
    }

    #[test]
    fn everyone_worth_knowing_has_an_icon_that_exists() {
        for k in &DIRECTORY {
            assert!(k.mark.is_empty() || Mark::named(k.mark).is_some(), "{}", k.name);
            assert_eq!(name(k.name), k.name);
            assert!(k.about.chars().count() <= 70, "{}", k.about);
        }
        let of = |t: &str| speaker(&Logo::read(t).unwrap());
        assert_eq!(
            (of("claude"), of("rust"), of("figma")),
            ("Claude".into(), "Rust".into(), "Figma".into())
        );
        assert_eq!(mark("Spotify.exe").unwrap().name, "spotify");
        assert_eq!(mark("npm").unwrap().name, "npm");
    }

    #[test]
    fn a_video_is_no_song_unless_it_says_so() {
        let is = |app, title, artist, album| is_song(app, title, artist, album);
        assert!(is("Spotify.exe", "Low Tide", "Harbour Lights", ""));
        assert!(is("some.player.exe", "Low Tide", "", ""));
        for app in ["Chrome", "MSEdge", "308046B0AF4A39CB", "vlc.exe", "youtube.com-1234!App"] {
            assert!(!is(app, "How to fix a tap", "Somebody", ""), "{app}");
            assert!(!is(app, "I made audio gear (part 2)", "Somebody", ""), "{app}");
            assert!(is(app, "Low Tide", "Harbour Lights", "Low Tide LP"), "{app}");
            assert!(is(app, "Low Tide", "Harbour Lights - Topic", ""), "{app}");
            assert!(is(app, "Low Tide", "HarbourLightsVEVO", ""), "{app}");
            assert!(is(app, "Low Tide [Official Video]", "Harbour Lights", ""), "{app}");
            assert!(is(app, "Low Tide (Live) (Lyric Video)", "Harbour Lights", ""), "{app}");
        }
    }
}
