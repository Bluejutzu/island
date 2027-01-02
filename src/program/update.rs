//! Which version this is, and what the file about the newest one says. That file
//! is signed; the check itself is in `win/update.rs`, because Windows does it.

use std::fmt;

use crate::setup::panel::Work;

/// Where releases are, unless this build was made to try something else.
pub const RELEASES: &str = match option_env!("ISLAND_RELEASES") {
    Some(other) => other,
    None => "https://github.com/bluejutzu/island/releases",
};
/// The public half of the key that releases are signed with, 64 bytes in hex.
/// Only releases and what `tools/dev.ps1` builds have one; others never update.
pub const KEY: Option<&str> = option_env!("ISLAND_UPDATE_KEY");
/// Whether this isn't a release. Only releases are told their version when they're built.
pub const DEV: bool = option_env!("ISLAND_VERSION").is_none();
pub const SETUP: &str = "Island-Setup.exe";
/// Nothing larger than this is downloaded.
const LARGEST: usize = 64 << 20;

/// How new versions get here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Updates {
    /// Installed while nobody is using the island.
    Alone,
    /// Says so, and a click installs it.
    #[default]
    Tell,
    Off,
}

impl Updates {
    pub const ALL: &[Self] = &[Self::Alone, Self::Tell, Self::Off];
    pub const NAMES: &[&str] = &["Install them", "Tell me", "Never look"];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u32, pub u32, pub u32);

impl Version {
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.trim().split('.').map(|p| {
            let plain = !p.is_empty() && p.len() < 7 && p.bytes().all(|b| b.is_ascii_digit());
            p.parse().ok().filter(|_| plain)
        });
        let v = Self(parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(v)
    }

    /// Of this program.
    pub fn this() -> Self {
        let text = option_env!("ISLAND_VERSION").unwrap_or(env!("CARGO_PKG_VERSION"));
        Self::parse(text).unwrap_or_default()
    }
}

/// What this program calls itself: its version, or that it's a dev build and of what.
pub fn name() -> String {
    match option_env!("ISLAND_BUILD") {
        _ if !DEV => Version::this().to_string(),
        Some(build) => format!("dev {build}"),
        None => "dev".into(),
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// What this copy can do about a new version.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Able {
    Installed,
    /// Only the file, wherever someone put it.
    Loose,
    /// Made without the key to check releases with.
    Source,
    /// From the Microsoft Store, which sees to that.
    Store,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Unknown,
    Looking,
    Newest,
    Found(Version),
    /// So many percent of it are here.
    Loading(Version, u8),
    /// It's here, and takes over with a restart.
    Ready(Version),
    Failed,
}

impl Status {
    /// Whether there's something to wait for.
    pub fn work(self) -> Work {
        match self {
            Self::Looking => Work::Goes,
            Self::Loading(_, part) => Work::Gets(part.min(100)),
            _ => Work::Rests,
        }
    }

    /// How it's going, and what a click does about it.
    pub fn words(self, able: Able) -> (String, &'static str) {
        if able == Able::Source {
            return ("Built from source, so it stays as it is".into(), "Releases");
        }
        if able == Able::Store {
            return ("The Microsoft Store keeps it up to date".into(), "Open");
        }
        match self {
            Self::Unknown => ("It looks once a day".into(), "Check"),
            Self::Looking => ("Looking for a newer one…".into(), "Check"),
            Self::Newest => ("That’s the newest there is".into(), "Check"),
            Self::Found(v) if able == Able::Loose => (format!("Version {v} is out"), "Get it"),
            Self::Found(v) => (format!("Version {v} is ready to install"), "Install"),
            Self::Loading(v, part) => (format!("Getting version {v}, {part}%"), "Install"),
            Self::Ready(v) => (format!("Version {v} is here, it only needs a restart"), "Restart"),
            Self::Failed => ("That didn’t work, it tries again later".into(), "Try again"),
        }
    }
}

/// The newest version there is.
#[derive(Clone, Debug, PartialEq)]
pub struct Newest {
    pub version: Version,
    pub size: usize,
    /// Of the installer.
    pub sha256: [u8; 32],
}

impl Newest {
    pub fn address(&self) -> String {
        format!("{RELEASES}/download/v{}/{SETUP}", self.version)
    }

    pub fn page(version: Version) -> String {
        format!("{RELEASES}/tag/v{version}")
    }
}

/// The file about the newest version, which always has the same address.
pub fn address() -> String {
    format!("{RELEASES}/latest/download/update.txt")
}

pub fn unhex<const N: usize>(text: &str) -> Option<[u8; N]> {
    let text = text.trim().as_bytes();
    let digit = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let mut out = [0; N];
    if text.len() != 2 * N {
        return None;
    }
    for (o, pair) in out.iter_mut().zip(text.chunks(2)) {
        *o = digit(pair[0])? << 4 | digit(pair[1])?;
    }
    Some(out)
}

/// Takes the file apart. `genuine` gets what was signed and the signature, and
/// nothing is believed before it agrees.
pub fn read(text: &str, genuine: impl FnOnce(&[u8], &[u8; 64]) -> bool) -> Option<Newest> {
    let at = text.find("signature = ")?;
    let (signed, signature) = text.split_at(at);
    let signature = unhex(signature.trim_start_matches("signature = "))?;
    if !genuine(signed.as_bytes(), &signature) {
        return None;
    }
    let find = |name: &str| {
        let mut lines = signed.lines().filter_map(|l| l.split_once(" = "));
        lines.find(|(n, _)| *n == name).map(|(_, v)| v)
    };
    Some(Newest {
        version: Version::parse(find("version")?)?,
        size: find("size")?.parse().ok().filter(|s| (1..=LARGEST).contains(s))?,
        sha256: unhex(find("sha256")?)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_how_far_it_is() {
        let v = Version(1, 2, 3);
        let words = |s: Status| s.words(Able::Installed);
        assert_eq!(words(Status::Loading(v, 42)).0, "Getting version 1.2.3, 42%");
        assert_eq!(words(Status::Ready(v)).1, "Restart");
        let work = [Status::Looking, Status::Loading(v, 42), Status::Ready(v), Status::Failed];
        assert_eq!(work.map(Status::work), [Work::Goes, Work::Gets(42), Work::Rests, Work::Rests]);
    }

    #[test]
    fn versions_have_an_order() {
        let v = |t| Version::parse(t).unwrap();
        assert!(v("0.10.0") > v("0.9.12") && v("1.0.0") > v("0.99.99"));
        assert_eq!(v("1.2.3").to_string(), "1.2.3");
        for bad in ["", "1.2", "1.2.3.4", "1.2.x", "1.-2.3", "1.2.3-beta", "+1.2.3", "1..3"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
        assert!(Version::this() > Version::default());
    }

    #[test]
    fn only_releases_go_by_their_version() {
        assert_eq!(name().starts_with("dev"), DEV);
        assert_eq!(name() == Version::this().to_string(), !DEV);
    }

    #[test]
    fn believes_only_what_is_signed() {
        let sum = "ab".repeat(32);
        let signature = "01".repeat(64);
        let signed = format!("version = 1.2.3\nsize = 500\nsha256 = {sum}\n");
        let text = format!("{signed}signature = {signature}\n");
        let good = |what: &[u8], s: &[u8; 64]| what == signed.as_bytes() && *s == [1; 64];
        let n = read(&text, good).unwrap();
        assert_eq!((n.version, n.size, n.sha256), (Version(1, 2, 3), 500, [0xAB; 32]));
        assert_eq!(n.address(), format!("{RELEASES}/download/v1.2.3/Island-Setup.exe"));
        assert_eq!(read(&text, |_, _| false), None);
        assert_eq!(read(&signed, |_, _| true), None);
        // what comes after the signature counts for nothing
        assert_eq!(read(&format!("{text}version = 9.9.9\n"), |_, _| true), None);
        assert_eq!(read(&text.replace("500", "99999999999"), |_, _| true), None);
        assert_eq!(read(&text.replace("1.2.3", "../../x"), |_, _| true), None);
    }

    #[test]
    fn reads_hex() {
        assert_eq!(unhex::<2>("0aFF"), Some([10, 255]));
        assert_eq!((unhex::<2>("0a"), unhex::<1>("zz"), unhex::<1>("é")), (None, None, None));
    }
}
