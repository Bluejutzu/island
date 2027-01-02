//! Makes backups and opens them, on a thread of its own, as someone may have to look for
//! their phone meanwhile.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::{fs, thread};

use island::program::backup::{self, Key, Passkey};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::cloud::{self, Cloud, Ours};
use super::lock::{random, seal_with, unseal_with};
use super::{passkey, store};
use crate::win::draw::window::PICKED_MESSAGE;

/// What the key locks: everything there is, and with a passkey's secret, the key itself.
const ALL: &str = "island backup";
const KEY: &str = "island backup key";
const DOOR: &str = "island cloud door";
/// What the secrets for the cloud are made for. Others here would lose what's there.
const BACKUPS: &str = "island finds its backup with it";
const KEYS: &str = "island finds its key with it";

/// What opens the backups made here.
#[derive(Clone, Debug, PartialEq)]
pub struct Own {
    pub key: Key,
    pub passkey: Option<Passkey>,
    /// Someone has copied the key at least once.
    pub copied: bool,
    /// What's in the cloud as far as this PC knows, and when it was the same here, in seconds
    /// since 1970.
    pub cloud: Option<(String, u64)>,
    /// Where passkeys that were taken off still have to be deleted in the cloud.
    pub gone: Vec<String>,
}

impl Own {
    fn parse(text: &str) -> Option<Self> {
        let key = backup::read_key(text.lines().next()?)?;
        let passkey = text.lines().find_map(Passkey::read);
        let cloud = text.lines().find_map(|l| {
            let (version, at) = l.strip_prefix("cloud ")?.split_once(' ')?;
            Some((version.to_owned(), at.parse().ok()?))
        });
        let gone = text.lines().filter_map(|l| l.strip_prefix("gone ")).map(String::from).collect();
        Some(Self { key, passkey, copied: text.lines().any(|l| l == "copied"), cloud, gone })
    }

    fn new(key: Key) -> Self {
        Self { key, passkey: None, copied: false, cloud: None, gone: Vec::new() }
    }

    /// Where the cloud has the key for its passkey.
    fn door(&self) -> Option<String> {
        let door = unseal_with(DOOR, &self.key, &self.passkey.as_ref()?.door)?;
        String::from_utf8(door).ok()
    }

    /// The passkey doesn't open what's saved from now on.
    pub fn take_off(&mut self) {
        self.gone.extend(self.door());
        self.passkey = None;
    }

    fn write(&self) -> String {
        let passkey = self.passkey.as_ref().map(Passkey::write).unwrap_or_default();
        let copied = if self.copied { "copied" } else { "" };
        let cloud = self.cloud.as_ref().map(|(v, at)| format!("cloud {v} {at}"));
        let gone = self.gone.iter().map(|d| format!("gone {d}\n")).collect::<String>();
        let all = [&backup::write_key(&self.key), &passkey, copied, &cloud.unwrap_or_default()];
        all.map(|l| format!("{l}\n")).concat() + &gone
    }

    /// `None` if there's none yet. It's an error if it can't be read right now.
    pub fn find(folder: &Path) -> Result<Option<Self>, Why> {
        let all = store::take_key(&folder.join(store::BACKUP)).map_err(|_| HELD)?;
        Ok(all.and_then(|all| Self::parse(&String::from_utf8(all).ok()?)))
    }

    /// The same, or a new one.
    pub fn of(folder: &Path) -> Result<Self, Why> {
        if let Some(own) = Self::find(folder)? {
            return Ok(own);
        }
        let own = Self::new(random().ok_or(ODD)?);
        own.keep(folder)?;
        Ok(own)
    }

    pub fn keep(&self, folder: &Path) -> Result<(), Why> {
        let path = folder.join(store::BACKUP);
        store::keep_key(&path, self.write().as_bytes()).then_some(()).ok_or(HELD)
    }
}

/// Why it didn't work, for the line next to the button.
pub type Why = &'static str;

const ODD: Why = "That didn’t work. Try it again";
const HELD: Why = "Something couldn’t be read right now. Try it again";
const NO_ROOM: Why = "It couldn’t be saved there. Try another place";
const NO_BACKUP: Why = "That file isn’t a backup of the island";
const NO_KEY: Why = "Copy the recovery key of this backup first";
const NO_PASSKEY: Why = "Your passkey didn’t open it. You can copy the recovery key instead";
const NOT_MADE: Why = "No passkey was added";
const TOO_MUCH: Why = "It’s too much for the cloud. Save it as a file instead";
const TOO_OFTEN: Why = "That was often. Try it again in a minute";
const NOTHING: Why = "Nothing found. Copy your recovery key, or use your passkey";
/// The cloud or the internet isn't there right now.
pub const AWAY: Why = "The cloud can’t be reached right now. Try it again later";
/// Another PC with the same key saved meanwhile.
pub const TAKEN: Why = "Another PC saved there since. Restore that, or replace it";
const NO_SECRET: Why = "That one can’t open a backup. Update your phone, or try another";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Save,
    Add,
    Restore,
    /// The same with the cloud.
    Cloud,
    Fetch,
    Wipe,
}

pub struct Worker {
    tell: Sender<(Deed, Result<(), Why>)>,
    pub done: Receiver<(Deed, Result<(), Why>)>,
    window: isize,
    folder: PathBuf,
}

impl Worker {
    /// The window gets a `PICKED_MESSAGE` when something is done.
    pub fn new(window: HWND, folder: PathBuf) -> Self {
        let (tell, done) = channel();
        Self { tell, done, window: window.0 as isize, folder }
    }

    fn start(&self, what: Deed, work: impl FnOnce(&Path) -> Result<(), Why> + Send + 'static) {
        let (tell, window, folder) = (self.tell.clone(), self.window, self.folder.clone());
        thread::spawn(move || {
            if tell.send((what, work(&folder))).is_ok() {
                let window = HWND(window as *mut _);
                let _ = unsafe { PostMessageW(Some(window), PICKED_MESSAGE, WPARAM(0), LPARAM(0)) };
            }
        });
    }

    pub fn save(&self, to: PathBuf) {
        self.start(Deed::Save, move |folder| save(folder, &to));
    }

    /// Windows asks for the passkey over this window.
    pub fn add(&self, over: HWND) {
        let over = over.0 as isize;
        self.start(Deed::Add, move |folder| {
            let over = HWND(over as *mut _);
            let id = passkey::make(over).ok_or(NOT_MADE)?;
            // it isn't worth much before it opened something once
            let secret = passkey::secret(over, Some(&id)).ok_or(NO_SECRET)?;
            let own = Own::of(folder)?;
            let passkey = lock_with(id, &secret, &own.key).ok_or(ODD)?;
            Own { passkey: Some(passkey), ..own }.keep(folder)
        });
    }

    /// `copied` is what may be the key.
    pub fn restore(&self, from: PathBuf, copied: Option<String>, over: HWND) {
        let over = over.0 as isize;
        self.start(Deed::Restore, move |folder| {
            let secret = |id: &[u8]| passkey::secret(HWND(over as *mut _), Some(id));
            restore(folder, &from, copied.as_deref(), secret)
        });
    }

    /// `anyway` also replaces what another PC saved.
    pub fn cloud(&self, anyway: bool, now: u64) {
        self.start(Deed::Cloud, move |folder| save_there(&Ours, folder, anyway, now));
    }

    pub fn fetch(&self, copied: Option<String>, over: HWND, now: u64) {
        let over = over.0 as isize;
        self.start(Deed::Fetch, move |folder| {
            let secret = || passkey::secret(HWND(over as *mut _), None);
            fetch(&Ours, folder, copied.as_deref(), secret, now)
        });
    }

    pub fn wipe(&self) {
        self.start(Deed::Wipe, |folder| wipe(&Ours, folder));
    }
}

/// The key for this passkey, and where the cloud has it.
fn lock_with(id: Vec<u8>, secret: &[u8], key: &Key) -> Option<Passkey> {
    let door = seal_with(DOOR, key, cloud::door(KEYS, secret)?.as_bytes())?;
    Some(Passkey { id, key: seal_with(KEY, secret, key)?, door })
}

fn unlock_with(p: &Passkey, secret: &[u8]) -> Option<Key> {
    unseal_with(KEY, secret, &p.key)?.try_into().ok()
}

fn save(folder: &Path, to: &Path) -> Result<(), Why> {
    let all = pack(&Own::of(folder)?, folder)?;
    store::replace(to, &all).map_err(|_| NO_ROOM)
}

fn pack(own: &Own, folder: &Path) -> Result<Vec<u8>, Why> {
    let files = store::collect(folder).map_err(|_| HELD)?;
    let packed = backup::pack(&files).ok_or(ODD)?;
    let locked = seal_with(ALL, &own.key, &packed).ok_or(ODD)?;
    Ok(backup::wrap(own.passkey.as_ref(), &locked))
}

/// What the cloud said, or `None` if there's nothing there.
fn hear(said: cloud::Said) -> Result<Option<Vec<u8>>, Why> {
    match said.ok_or(AWAY)? {
        (200, all) => Ok(Some(all)),
        (404, _) => Ok(None),
        (412, _) => Err(TAKEN),
        (413, _) => Err(TOO_MUCH),
        (429, _) => Err(TOO_OFTEN),
        _ => Err(AWAY),
    }
}

/// It goes into a header again, so it can't be just anything.
fn version(said: Vec<u8>) -> Result<String, Why> {
    let text = String::from_utf8(said).ok();
    let good = |t: &String| !t.is_empty() && t.bytes().all(|b| b.is_ascii_alphanumeric());
    text.filter(good).ok_or(AWAY)
}

fn save_there(cloud: &impl Cloud, folder: &Path, anyway: bool, now: u64) -> Result<(), Why> {
    let mut own = Own::of(folder)?;
    let all = pack(&own, folder)?;
    if all.len() > cloud::MOST {
        return Err(TOO_MUCH);
    }
    let only = match &own.cloud {
        _ if anyway => String::new(),
        Some((version, _)) => format!("If-Match: \"{version}\"\r\n"),
        None => "If-None-Match: *\r\n".into(),
    };
    let door = cloud::door(BACKUPS, &own.key).ok_or(ODD)?;
    let said = hear(cloud.ask("PUT", "backup", &door, &only, &all))?.ok_or(AWAY)?;
    own.cloud = Some((version(said)?, now));
    own.keep(folder)?;
    // without these the key still opens it, so they come last
    if let (Some(p), Some(door)) = (&own.passkey, own.door()) {
        hear(cloud.ask("PUT", "backup", &door, "", &p.alone()))?;
    }
    for door in &own.gone {
        hear(cloud.ask("DELETE", "backup", door, "", b""))?;
    }
    own.gone.clear();
    own.keep(folder)
}

/// What the cloud has for this key, and which version that is.
fn get(cloud: &impl Cloud, key: &Key) -> Result<Option<(String, Vec<u8>)>, Why> {
    let door = cloud::door(BACKUPS, key).ok_or(ODD)?;
    // if someone saves between these two, the next save from here notices
    let Some(said) = hear(cloud.ask("GET", "version", &door, "", b""))? else { return Ok(None) };
    let all = hear(cloud.ask("GET", "backup", &door, "", b""))?;
    all.map(|all| Ok((version(said)?, all))).transpose()
}

/// Looks with the key that was copied and the one of this PC, and asks for a passkey only
/// if neither has anything there.
fn fetch(
    cloud: &impl Cloud,
    folder: &Path,
    copied: Option<&str>,
    secret: impl FnOnce() -> Option<Vec<u8>>,
    now: u64,
) -> Result<(), Why> {
    let own = Own::find(folder)?;
    let copied = copied.and_then(backup::read_key);
    let mut found = None;
    for key in [copied, own.as_ref().map(|o| o.key)].into_iter().flatten() {
        found = get(cloud, &key)?.map(|f| (key, f));
        if found.is_some() {
            break;
        }
    }
    if found.is_none() {
        let secret = secret().ok_or(NOTHING)?;
        let door = cloud::door(KEYS, &secret).ok_or(ODD)?;
        let passkey = hear(cloud.ask("GET", "backup", &door, "", b""))?.ok_or(NOTHING)?;
        let passkey = Passkey::read_alone(&passkey).ok_or(ODD)?;
        let key = unlock_with(&passkey, &secret).ok_or(NO_PASSKEY)?;
        found = get(cloud, &key)?.map(|f| (key, f));
    }
    let (key, (version, file)) = found.ok_or(NOTHING)?;
    let (passkey, locked) = backup::unwrap(&file).ok_or(ODD)?;
    let packed = unseal_with(ALL, &key, locked).ok_or(ODD)?;
    let new = || Own { passkey, copied: copied == Some(key), ..Own::new(key) };
    let mut own = own.unwrap_or_else(new);
    if own.key == key {
        own.cloud = Some((version, now));
    }
    own.keep(folder)?;
    store::restore(folder, &packed).then_some(()).ok_or(ODD)
}

fn wipe(cloud: &impl Cloud, folder: &Path) -> Result<(), Why> {
    let Some(mut own) = Own::find(folder)? else { return Ok(()) };
    let door = cloud::door(BACKUPS, &own.key).ok_or(ODD)?;
    for door in [door].iter().chain(&own.door()).chain(&own.gone) {
        hear(cloud.ask("DELETE", "backup", door, "", b""))?;
    }
    (own.cloud, own.gone) = (None, Vec::new());
    own.keep(folder)
}

/// Opens it with the key of this PC or the one that was copied, and asks for the passkey
/// only if neither fits.
fn restore(
    folder: &Path,
    from: &Path,
    copied: Option<&str>,
    secret: impl FnOnce(&[u8]) -> Option<Vec<u8>>,
) -> Result<(), Why> {
    let file = fs::read(from).map_err(|_| HELD)?;
    let (passkey, locked) = backup::unwrap(&file).ok_or(NO_BACKUP)?;
    let open = |key: &Key| unseal_with(ALL, key, locked);
    let own = Own::find(folder)?;
    let copied = copied.and_then(backup::read_key);
    let keys = [own.as_ref().map(|o| o.key), copied];
    let found = keys.into_iter().flatten().find_map(|k| Some((k, open(&k)?)));
    let (key, packed) = match (found, &passkey) {
        (Some(found), _) => found,
        (None, Some(p)) => {
            let secret = secret(&p.id).ok_or(NO_PASSKEY)?;
            let key = unlock_with(p, &secret).ok_or(NO_PASSKEY)?;
            (key, open(&key).ok_or(NO_PASSKEY)?)
        }
        (None, None) => return Err(NO_KEY),
    };
    // the next backup opens with the same key. One made here already stays
    if own.is_none() {
        Own { passkey, copied: copied == Some(key), ..Own::new(key) }.keep(folder)?;
    }
    store::restore(folder, &packed).then_some(()).ok_or(ODD)
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::collections::BTreeMap;

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("island-backup-{name}"));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn another_pc_opens_it_with_the_key_or_the_passkey() {
        let (old, new) = (folder("old"), folder("new"));
        let file = old.join("My island.islandbackup");
        assert!(store::keep_bytes(&old.join("notes.locked"), b"buy milk\n"));
        let never = |_: &[u8]| -> Option<Vec<u8>> { panic!("nobody has to look for a phone") };
        save(&old, &file).unwrap();
        let own = Own::find(&old).unwrap().unwrap();
        assert!(!fs::read(&file).unwrap().windows(4).any(|w| w == b"milk" || w == b"note"));
        // the PC it's from needs nothing more
        assert_eq!(restore(&old, &file, None, never), Ok(()));
        for copied in [None, Some("hello"), Some(&*backup::write_key(&[7; 20]))] {
            assert_eq!(restore(&new, &file, copied, never), Err(NO_KEY));
        }
        assert_eq!(restore(&new, &file, Some(&backup::write_key(&own.key)), never), Ok(()));
        assert_eq!(Own::find(&new).unwrap(), Some(Own { copied: true, ..own.clone() }));

        let new = folder("new");
        let phone = [5; 32];
        let passkey = lock_with(vec![1, 2], &phone, &own.key).unwrap();
        let own = Own { passkey: Some(passkey), ..own };
        own.keep(&old).unwrap();
        save(&old, &file).unwrap();
        assert_eq!(restore(&new, &file, None, |_| None), Err(NO_PASSKEY));
        assert_eq!(restore(&new, &file, None, |_| Some(vec![6; 32])), Err(NO_PASSKEY));
        assert_eq!(Own::find(&new).unwrap(), None);
        let asked = |id: &[u8]| (id == [1, 2]).then(|| phone.to_vec());
        assert_eq!(restore(&new, &file, None, asked), Ok(()));
        assert_eq!(Own::find(&new).unwrap(), Some(own));

        // changed on the way
        let mut all = fs::read(&file).unwrap();
        *all.last_mut().unwrap() ^= 1;
        fs::write(&file, all).unwrap();
        assert!(restore(&old, &file, None, |_| None).is_err());
        fs::write(&file, "island-look look=edge").unwrap();
        assert_eq!(restore(&old, &file, None, never), Err(NO_BACKUP));
        for folder in [old, new] {
            let _ = fs::remove_dir_all(folder);
        }
    }

    /// Does what cloud/src/index.ts does.
    #[derive(Default)]
    struct Fake {
        kept: RefCell<BTreeMap<String, (String, Vec<u8>)>>,
        count: Cell<u32>,
        away: Cell<bool>,
    }

    impl Cloud for Fake {
        fn ask(&self, how: &str, page: &str, door: &str, only: &str, what: &[u8]) -> cloud::Said {
            if self.away.get() {
                return None;
            }
            let mut kept = self.kept.borrow_mut();
            let there = kept.get(door).cloned();
            let fits = match (only.trim_end(), &there) {
                ("", _) | ("If-None-Match: *", None) => true,
                (only, Some((version, _))) => only == format!("If-Match: \"{version}\""),
                _ => false,
            };
            Some(match (how, there) {
                ("PUT", _) if !fits => (412, Vec::new()),
                ("PUT", _) => {
                    self.count.set(self.count.get() + 1);
                    let version = format!("v{}", self.count.get());
                    kept.insert(door.into(), (version.clone(), what.to_vec()));
                    (200, version.into_bytes())
                }
                ("DELETE", _) => {
                    kept.remove(door);
                    (200, Vec::new())
                }
                (_, None) => (404, Vec::new()),
                (_, Some((version, all))) => {
                    (200, if page == "version" { version.into_bytes() } else { all })
                }
            })
        }
    }

    #[test]
    fn the_cloud_gives_it_to_the_key_or_the_passkey_only() {
        let (old, new) = (folder("cloud-old"), folder("cloud-new"));
        let cloud = Fake::default();
        let never = || -> Option<Vec<u8>> { panic!("nobody has to look for a phone") };
        assert!(store::keep_bytes(&old.join("notes.locked"), b"buy milk\n"));
        assert_eq!(fetch(&cloud, &new, None, || None, 1), Err(NOTHING));
        assert_eq!(save_there(&cloud, &old, false, 5), Ok(()));
        let own = Own::find(&old).unwrap().unwrap();
        assert_eq!(own.cloud, Some(("v1".into(), 5)));
        // it has neither the key nor what's locked with it
        let key = backup::write_key(&own.key);
        for (door, (_, all)) in cloud.kept.borrow().iter() {
            assert!(!all.windows(4).any(|w| w == b"milk" || w == &own.key[..4]));
            assert!(!door.contains(&key));
        }
        assert_eq!(fetch(&cloud, &new, Some(&key), never, 6), Ok(()));
        let there = Own::find(&new).unwrap().unwrap();
        assert_eq!((there.key, there.copied, there.cloud), (own.key, true, Some(("v1".into(), 6))));

        // the other one was quicker, so this one asks first
        assert_eq!(save_there(&cloud, &new, false, 7), Ok(()));
        assert_eq!(save_there(&cloud, &old, false, 8), Err(TAKEN));
        assert_eq!(save_there(&cloud, &old, true, 9), Ok(()));
        assert_eq!(save_there(&cloud, &old, false, 10), Ok(()));
        cloud.away.set(true);
        assert_eq!(save_there(&cloud, &old, false, 11), Err(AWAY));
        cloud.away.set(false);

        // a PC that knows nothing finds it with the passkey
        let (new, phone) = (folder("cloud-new"), vec![5; 32]);
        let mut own = Own::find(&old).unwrap().unwrap();
        own.passkey = lock_with(vec![1, 2], &phone, &own.key);
        own.keep(&old).unwrap();
        assert_eq!(fetch(&cloud, &new, None, || Some(phone.clone()), 1), Err(NOTHING));
        assert_eq!(save_there(&cloud, &old, false, 12), Ok(()));
        assert_eq!(fetch(&cloud, &new, None, || Some(vec![6; 32]), 1), Err(NOTHING));
        assert_eq!(Own::find(&new).unwrap(), None);
        assert_eq!(fetch(&cloud, &new, None, || Some(phone.clone()), 13), Ok(()));
        let there = Own::find(&new).unwrap().unwrap();
        assert_eq!((there.key, &there.passkey), (own.key, &own.passkey));
        // the next PC saves it for the passkey as well
        assert_eq!(cloud.kept.borrow().len(), 2);
        cloud.kept.borrow_mut().remove(&there.door().unwrap());
        assert_eq!(save_there(&cloud, &new, false, 14), Ok(()));
        assert_eq!(cloud.kept.borrow().len(), 2);

        let mut there = Own::find(&new).unwrap().unwrap();
        there.take_off();
        there.keep(&new).unwrap();
        assert_eq!(Own::find(&new).unwrap(), Some(there));
        assert_eq!(save_there(&cloud, &new, false, 15), Ok(()));
        assert_eq!(cloud.kept.borrow().len(), 1);
        assert_eq!(wipe(&cloud, &new), Ok(()));
        assert!(cloud.kept.borrow().is_empty());
        assert_eq!(Own::find(&new).unwrap().unwrap().cloud, None);
        for folder in [old, new] {
            let _ = fs::remove_dir_all(folder);
        }
    }

    #[test]
    fn only_a_plain_version_goes_into_a_header() {
        assert_eq!(version(b"9f8a".to_vec()).as_deref(), Ok("9f8a"));
        for bad in [&b""[..], b"a\r\nHost: b", b"a b", b"\xff"] {
            assert_eq!(version(bad.to_vec()), Err(AWAY));
        }
    }

    /// `cargo test --profile checks --bin island -- --ignored --nocapture a_real_passkey`
    #[test]
    #[ignore = "asks for a phone or a security key"]
    fn a_real_passkey_makes_the_same_secret() {
        use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
        // GitHub runs these as well, and nobody there has a phone
        if std::env::var_os("CI").is_some() {
            return;
        }
        let window = unsafe { GetForegroundWindow() };
        let id = passkey::make(window).expect("no passkey was made");
        let first = passkey::secret(window, Some(&id)).expect("it makes no secret");
        // the cloud asks without knowing which one it is
        assert!(Some(first) == passkey::secret(window, None), "it's another one each time");
    }
}
