//! Pictures from the internet, such as covers and artists. Windows doesn't keep what's
//! downloaded this way, so the island does, for a day. Pieces of maps stay for a week, as
//! OpenStreetMap asks for.

use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use windows::core::Result;

use crate::win::program::lock::{random, seal, unseal};
use crate::win::program::store;
use crate::win::program::update::get;

/// More than any picture needs.
const MOST: usize = 8 << 20;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const WEEK: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// So many bytes at most, all together.
const ROOM: u64 = 100 << 20;
/// How often it's looked for those that are too old.
const LOOKS: Duration = Duration::from_secs(30 * 60);

/// Held while they're written or deleted, so nothing is written after it was switched off.
static KEEPS: Mutex<bool> = Mutex::new(false);
/// The same for maps, which are there or not.
static MAPS: Mutex<bool> = Mutex::new(false);
static LOOKED: Mutex<Option<Instant>> = Mutex::new(None);

fn hold<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The picture at an address, from this PC if it was there in the last 24 hours.
pub fn load<T>(address: &str, read: impl Fn(&[u8]) -> Result<T>) -> Result<T> {
    load_by(address, || get(address, MOST), read)
}

/// The same for one that has to be asked for in another way.
pub fn load_by<T>(
    address: &str,
    get: impl Fn() -> Result<Vec<u8>>,
    read: impl Fn(&[u8]) -> Result<T>,
) -> Result<T> {
    load_from(&KEEPS, Kept(store::pictures(), DAY), address, get, read)
}

/// A piece of a map.
pub fn load_map<T>(address: &str, read: impl Fn(&[u8]) -> Result<T>) -> Result<T> {
    load_from(&MAPS, Kept(store::maps(), WEEK), address, || get(address, MOST), read)
}

fn load_from<T>(
    wanted: &Mutex<bool>,
    kept: Kept,
    address: &str,
    get: impl Fn() -> Result<Vec<u8>>,
    read: impl Fn(&[u8]) -> Result<T>,
) -> Result<T> {
    if *hold(wanted)
        && let Some(p) = kept.find(address).and_then(|data| read(&data).ok())
    {
        return Ok(p);
    }
    let data = get()?;
    // what can't be read isn't worth keeping
    let p = read(&data)?;
    let keeps = hold(wanted);
    if *keeps {
        kept.keep(address, &data);
    }
    Ok(p)
}

/// Whether they stay for a day. If not, those that did go.
pub fn keep(on: bool) {
    let mut keeps = hold(&KEEPS);
    *keeps = on;
    if !on {
        store::forget_pictures();
    }
}

pub fn keep_maps(on: bool) {
    let mut keeps = hold(&MAPS);
    *keeps = on;
    if !on {
        store::forget_maps();
    }
}

/// Lets go of old ones now and then.
pub fn tidy() {
    let mut looked = hold(&LOOKED);
    if looked.is_none_or(|t| t.elapsed() > LOOKS) {
        *looked = Some(Instant::now());
        std::thread::spawn(|| {
            for (keeps, kept) in
                [(&KEEPS, Kept(store::pictures(), DAY)), (&MAPS, Kept(store::maps(), WEEK))]
            {
                let _keeps = hold(keeps);
                kept.tidy(ROOM);
            }
        });
    }
}

/// A file for each picture, and for how long.
struct Kept(PathBuf, Duration);

/// Without what's in there nobody finds out which picture a file is by its name.
const NAMES: &str = "names";

impl Kept {
    fn secret(&self) -> Vec<u8> {
        let file = self.0.join(NAMES);
        if let Some(s) = fs::read(&file).ok().and_then(|s| unseal(&s)) {
            return s;
        }
        let new = random::<16>().unwrap_or_default().to_vec();
        if let Some(sealed) = seal(&new) {
            let _ = fs::create_dir_all(&self.0);
            let _ = fs::write(file, sealed);
        }
        new
    }

    fn file(&self, address: &str) -> PathBuf {
        let mut number = DefaultHasher::new();
        (self.secret(), address).hash(&mut number);
        self.0.join(format!("{:016x}.locked", number.finish()))
    }

    fn find(&self, address: &str) -> Option<Vec<u8>> {
        let file = self.file(address);
        (age(&file)? < self.1).then(|| unseal(&fs::read(file).ok()?))?
    }

    fn keep(&self, address: &str, data: &[u8]) {
        // covers tell what someone listens to
        let Some(data) = seal(data) else { return };
        let file = self.file(address);
        let part = file.with_extension("part");
        // losing one is no reason to bother anyone
        let _ = fs::create_dir_all(&self.0);
        let _ = fs::write(&part, data).and_then(|()| fs::rename(&part, &file));
    }

    /// Lets go of what's too old, and of the oldest if there's too much.
    fn tidy(&self, room: u64) {
        let all = fs::read_dir(&self.0).into_iter().flatten().flatten();
        let size = |p: &Path| fs::metadata(p).map_or(0, |m| m.len());
        let all = all
            .map(|f| f.path())
            .filter(|f| !f.ends_with(NAMES))
            .filter_map(|p| Some((age(&p)?, size(&p), p)));
        let mut all: Vec<_> = all.collect();
        all.sort();
        let mut taken = 0;
        for (age, size, file) in all {
            taken += size;
            // older islands didn't lock them
            let plain = file.extension().is_none_or(|e| e != "locked");
            if age >= self.1 || taken > room || plain {
                let _ = fs::remove_file(file);
            }
        }
    }
}

/// How long ago it came.
fn age(file: &Path) -> Option<Duration> {
    let at = fs::metadata(file).and_then(|m| m.modified()).ok()?;
    // a clock that was set back makes it new
    Some(SystemTime::now().duration_since(at).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_stay_for_a_day() {
        let folder = std::env::temp_dir().join("island-pictures-test");
        let _ = fs::remove_dir_all(&folder);
        let kept = Kept(folder.clone(), DAY);
        let old = |name: &str, hours: u64| {
            let file = fs::File::options().write(true).open(kept.file(name)).unwrap();
            file.set_modified(SystemTime::now() - Duration::from_secs(hours * 3600)).unwrap();
        };
        assert_eq!(kept.find("a"), None);
        for name in ["a", "b", "c"] {
            kept.keep(name, name.repeat(10).as_bytes());
        }
        old("a", 25);
        old("b", 23);
        assert_eq!((kept.find("a"), kept.find("b")), (None, Some(b"bbbbbbbbbb".to_vec())));
        let one = fs::metadata(kept.file("b")).unwrap().len();
        let plain = folder.join("0123456789abcdef");
        fs::write(&plain, "c").unwrap();
        kept.tidy(3 * one);
        assert!(!plain.exists());
        assert!(!kept.file("a").exists() && kept.file("b").exists());
        // only the newest has room
        kept.tidy(one + one / 2);
        assert!(!kept.file("b").exists() && kept.file("c").exists());
        // one that comes once more is new again
        old("c", 25);
        kept.keep("c", b"new");
        assert_eq!(kept.find("c"), Some(b"new".to_vec()));
        // its name says nothing to anyone else
        fs::remove_file(folder.join(NAMES)).unwrap();
        assert_eq!(kept.find("c"), None);
        let _ = fs::remove_dir_all(folder);
    }
}
