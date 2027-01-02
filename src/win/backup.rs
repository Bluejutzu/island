//! Makes backups and opens them, on a thread of its own, as someone may have to look for
//! their phone meanwhile.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::{fs, thread};

use island::backup::{self, Key, Passkey};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::lock::{random, seal_with, unseal_with};
use super::window::PICKED_MESSAGE;
use super::{passkey, store};

/// What the key locks: everything there is, and with a passkey's secret, the key itself.
const ALL: &str = "island backup";
const KEY: &str = "island backup key";

/// What opens the backups made here.
#[derive(Clone, Debug, PartialEq)]
pub struct Own {
    pub key: Key,
    pub passkey: Option<Passkey>,
    /// Someone has copied the key at least once.
    pub copied: bool,
}

impl Own {
    fn parse(text: &str) -> Option<Self> {
        let key = backup::read_key(text.lines().next()?)?;
        let passkey = text.lines().find_map(Passkey::read);
        Some(Self { key, passkey, copied: text.lines().any(|l| l == "copied") })
    }

    fn write(&self) -> String {
        let passkey = self.passkey.as_ref().map(Passkey::write).unwrap_or_default();
        let copied = if self.copied { "copied" } else { "" };
        [&backup::write_key(&self.key), &passkey, copied].map(|l| format!("{l}\n")).concat()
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
        let own = Self { key: random().ok_or(ODD)?, passkey: None, copied: false };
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
const NO_SECRET: Why = "That one can’t open a backup. Update your phone, or try another";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Save,
    Add,
    Restore,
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
            let secret = passkey::secret(over, &id).ok_or(NO_SECRET)?;
            let own = Own::of(folder)?;
            let key = seal_with(KEY, &secret, &own.key).ok_or(ODD)?;
            Own { passkey: Some(Passkey { id, key }), ..own }.keep(folder)
        });
    }

    /// `copied` is what may be the key.
    pub fn restore(&self, from: PathBuf, copied: Option<String>, over: HWND) {
        let over = over.0 as isize;
        self.start(Deed::Restore, move |folder| {
            let secret = |id: &[u8]| passkey::secret(HWND(over as *mut _), id);
            restore(folder, &from, copied.as_deref(), secret)
        });
    }
}

fn save(folder: &Path, to: &Path) -> Result<(), Why> {
    let own = Own::of(folder)?;
    let files = store::collect(folder).map_err(|_| HELD)?;
    let packed = backup::pack(&files).ok_or(ODD)?;
    let locked = seal_with(ALL, &own.key, &packed).ok_or(ODD)?;
    store::replace(to, &backup::wrap(own.passkey.as_ref(), &locked)).map_err(|_| NO_ROOM)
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
            let key = unseal_with(KEY, &secret, &p.key).and_then(|k| k.try_into().ok());
            let key = key.ok_or(NO_PASSKEY)?;
            (key, open(&key).ok_or(NO_PASSKEY)?)
        }
        (None, None) => return Err(NO_KEY),
    };
    // the next backup opens with the same key. One made here already stays
    if own.is_none() {
        Own { key, passkey, copied: copied == Some(key) }.keep(folder)?;
    }
    store::restore(folder, &packed).then_some(()).ok_or(ODD)
}

#[cfg(test)]
mod tests {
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
        let passkey = Passkey { id: vec![1, 2], key: seal_with(KEY, &phone, &own.key).unwrap() };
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

    /// `cargo test --profile checks --bin island -- --ignored --nocapture a_real_passkey`
    #[test]
    #[ignore = "asks for a phone or a security key"]
    fn a_real_passkey_makes_the_same_secret() {
        use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
        let window = unsafe { GetForegroundWindow() };
        let id = passkey::make(window).expect("no passkey was made");
        let first = passkey::secret(window, &id).expect("it makes no secret");
        assert!(Some(first) == passkey::secret(window, &id), "it's another one each time");
    }
}
