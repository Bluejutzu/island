//! Gets new versions of the island.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use std::{env, thread};

use island::music::lyrics::introduction;
use island::program::log;
use island::program::update::{self, Able, KEY, Newest, SETUP, Status, Version, read, unhex};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Networking::WinHttp::*;
use windows::Win32::Security::Cryptography::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{HRESULT, HSTRING, PCWSTR, Result, w};

use super::{crash, package};
use crate::win::draw::window::UPDATE_MESSAGE;
use crate::win::pc::others::Web;

const AFTER_START: Duration = Duration::from_secs(15);
const DAY: Duration = Duration::from_secs(24 * 60 * 60);
/// When it didn't work out the last time.
const SOONER: Duration = Duration::from_secs(60 * 60);
const FILE_SHARE_READ: u32 = 1;

enum News {
    Newest(Option<Newest>),
    /// The installer, held on to so nobody can change it any more.
    Ready(Option<(PathBuf, File)>),
}

pub struct Updater {
    pub status: Status,
    pub able: Able,
    newest: Option<Newest>,
    ready: Option<(PathBuf, File)>,
    /// How many percent of it are here.
    part: Arc<AtomicU8>,
    next: Instant,
    /// Said so, or tried to install it, already.
    pub told: Option<Version>,
    window: isize,
    send: Sender<News>,
    news: Receiver<News>,
}

/// Whether this copy was put here by the installer.
pub fn is_installed() -> bool {
    env::current_exe().is_ok_and(|p| p.with_file_name("unins000.exe").exists())
}

fn folder() -> PathBuf {
    super::store::aside().join("update")
}

impl Updater {
    pub fn new(window: HWND) -> Self {
        let able = match KEY {
            _ if package::family().is_some() => Able::Store,
            None => Able::Source,
            Some(_) if is_installed() => Able::Installed,
            Some(_) => Able::Loose,
        };
        if able == Able::Installed {
            let _ = fs::remove_dir_all(folder());
        }
        let (send, news) = channel();
        Self {
            status: Status::default(),
            able,
            newest: None,
            ready: None,
            part: Arc::default(),
            next: Instant::now() + AFTER_START,
            told: None,
            window: window.0 as isize,
            send,
            news,
        }
    }

    /// Whether it's time to look by itself.
    pub fn is_due(&self) -> bool {
        let busy = matches!(self.status, Status::Looking | Status::Loading(..) | Status::Ready(_));
        !matches!(self.able, Able::Source | Able::Store) && !busy && Instant::now() >= self.next
    }

    fn spawn(&self, work: impl FnOnce() -> News + Send + 'static) {
        let (send, window) = (self.send.clone(), self.window);
        thread::spawn(move || {
            let _ = send.send(work());
            let window = HWND(window as *mut _);
            let _ = unsafe { PostMessageW(Some(window), UPDATE_MESSAGE, WPARAM(0), LPARAM(0)) };
        });
    }

    pub fn look(&mut self) {
        self.status = Status::Looking;
        self.next = Instant::now() + DAY;
        self.spawn(|| News::Newest(look().ok().flatten()));
    }

    /// Downloads the one that was found.
    pub fn load(&mut self) {
        let Some(n) = self.newest.clone() else { return };
        self.part.store(0, Relaxed);
        self.status = Status::Loading(n.version, 0);
        let (part, window) = (self.part.clone(), self.window);
        self.spawn(move || {
            News::Ready(load(&n, |bytes| {
                let now = (bytes * 100 / n.size.max(1)).min(100) as u8;
                if part.swap(now, Relaxed) != now {
                    let window = HWND(window as *mut _);
                    let none = (WPARAM(0), LPARAM(0));
                    let _ = unsafe { PostMessageW(Some(window), UPDATE_MESSAGE, none.0, none.1) };
                }
            }))
        });
    }

    /// True once, when the installer is there.
    pub fn hear(&mut self) -> bool {
        let was = std::mem::discriminant(&self.status);
        let ready = self.hear_all();
        if std::mem::discriminant(&self.status) != was {
            crash::detail(|| format!("update: {}", log::bare(&format!("{:?}", self.status))));
        }
        ready
    }

    fn hear_all(&mut self) -> bool {
        if let Status::Loading(_, part) = &mut self.status {
            *part = self.part.load(Relaxed);
        }
        let before = self.ready.is_some();
        for news in self.news.try_iter() {
            match news {
                News::Newest(None) => {
                    self.status = Status::Failed;
                    self.next = Instant::now() + SOONER;
                }
                News::Newest(Some(n)) if n.version > Version::this() => {
                    self.status = Status::Found(n.version);
                    self.newest = Some(n);
                }
                News::Newest(Some(_)) => self.status = Status::Newest,
                News::Ready(None) => {
                    self.status = Status::Failed;
                    self.next = Instant::now() + SOONER;
                }
                News::Ready(setup) => {
                    self.ready = setup;
                    self.status =
                        self.newest.as_ref().map_or(Status::Failed, |n| Status::Ready(n.version));
                }
            }
        }
        self.ready.is_some() && !before
    }

    /// Hands over to the installer, which asks this copy to quit when it's ready
    /// and starts the new one.
    pub fn install(&mut self) -> io::Result<()> {
        let Some((setup, _)) = &self.ready else { return Ok(()) };
        let started =
            Command::new(setup).args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART"]).spawn();
        if started.is_err() {
            // it's downloaded again, as this one may be the reason
            (self.status, self.next) = (Status::Failed, Instant::now() + SOONER);
        }
        self.ready = None;
        started.map(|_| ())
    }
}

/// `None` if what's there isn't from us.
fn look() -> Result<Option<Newest>> {
    let text = get(&update::address(), 4096)?;
    Ok(read(&String::from_utf8_lossy(&text), |what, signature| {
        KEY.and_then(unhex).is_some_and(|key| is_genuine(&key, what, signature))
    }))
}

fn load(n: &Newest, tell: impl FnMut(usize)) -> Option<(PathBuf, File)> {
    let bytes = get_and_tell(&n.address(), n.size, tell).ok()?;
    let path = folder().join(SETUP);
    fs::create_dir_all(folder()).ok()?;
    fs::write(&path, bytes).ok()?;
    // what's checked is what's on the disk, and stays that way
    let mut file = OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(&path).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    let same = bytes.len() == n.size && sha256(&bytes) == Some(n.sha256);
    same.then_some((path, file))
}

pub fn sha256(bytes: &[u8]) -> Option<[u8; 32]> {
    let mut out = [0; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut out) }.is_ok().then_some(out)
}

/// Whether `signature` was made for `what` with the other half of `key`.
fn is_genuine(key: &[u8; 64], what: &[u8], signature: &[u8; 64]) -> bool {
    let Some(hash) = sha256(what) else { return false };
    let mut blob = Vec::from(BCRYPT_ECDSA_PUBLIC_P256_MAGIC.to_le_bytes());
    blob.extend(32u32.to_le_bytes());
    blob.extend(key);
    unsafe {
        let mut handle = BCRYPT_KEY_HANDLE::default();
        let kind = BCRYPT_ECCPUBLIC_BLOB;
        let algorithm = BCRYPT_ECDSA_P256_ALG_HANDLE;
        if BCryptImportKeyPair(algorithm, None, kind, &mut handle, &blob, 0).is_err() {
            return false;
        }
        let good = BCryptVerifySignature(handle, None, &hash, signature, Default::default());
        let _ = BCryptDestroyKey(handle);
        good.is_ok()
    }
}

/// Whoever was asked wants to be left alone for a while.
pub const TOO_MANY: HRESULT = HRESULT(0x8019_01AD_u32 as i32);

/// Downloads something no larger than `most`.
pub fn get(address: &str, most: usize) -> Result<Vec<u8>> {
    get_and_tell(address, most, |_| {})
}

/// The same, and says how many bytes are there after each part.
fn get_and_tell(address: &str, most: usize, tell: impl FnMut(usize)) -> Result<Vec<u8>> {
    match ask(address, "", None, most, tell)? {
        (200, page) => Ok(page),
        (429, _) => Err(windows::core::Error::from_hresult(TOO_MANY)),
        _ => Err(windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL)),
    }
}

/// Asks for a page with more headers, and sends a form if there is one. Also gives the
/// number the site answers with, and nothing of the page if that's 429.
pub fn ask(
    address: &str,
    headers: &str,
    form: Option<&str>,
    most: usize,
    tell: impl FnMut(usize),
) -> Result<(u32, Vec<u8>)> {
    let how = if form.is_some() { w!("POST") } else { w!("GET") };
    ask_to(how, address, headers, form, most, tell)
}

/// The same for sites that also want to hear `PUT` or `DELETE`.
pub fn ask_to(
    how: PCWSTR,
    address: &str,
    headers: &str,
    form: Option<&str>,
    most: usize,
    tell: impl FnMut(usize),
) -> Result<(u32, Vec<u8>)> {
    send(how, address, headers, form.unwrap_or_default().as_bytes(), most, tell)
}

/// And for what isn't text.
pub fn send(
    how: PCWSTR,
    address: &str,
    headers: &str,
    what: &[u8],
    most: usize,
    tell: impl FnMut(usize),
) -> Result<(u32, Vec<u8>)> {
    let since = Instant::now();
    let answer = ask_quietly(how, address, headers, what, most, tell);
    crash::detail(|| {
        let host = address.split("://").nth(1).unwrap_or_default();
        let host = log::site(host.split(['/', ':']).next().unwrap_or_default());
        let said = match &answer {
            Ok((number, page)) => format!("answered {number} with {} bytes", page.len()),
            Err(e) => format!("didn't answer ({})", e.code()),
        };
        format!("internet: {host} {said} after {} ms", since.elapsed().as_millis())
    });
    answer
}

fn ask_quietly(
    how: PCWSTR,
    address: &str,
    headers: &str,
    what: &[u8],
    most: usize,
    mut tell: impl FnMut(usize),
) -> Result<(u32, Vec<u8>)> {
    let failed = || windows::core::Error::from_hresult(windows::Win32::Foundation::E_FAIL);
    let (kind, rest) = address.split_once("://").ok_or_else(failed)?;
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let secure = kind == "https";
    let (host, port) = match host.split_once(':') {
        Some((host, port)) => (host, port.parse().map_err(|_| failed())?),
        None => (host, if secure { 443 } else { 80 }),
    };
    unsafe {
        let proxy = WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY;
        let name = introduction(address);
        let all = Web::new(WinHttpOpen(&HSTRING::from(name), proxy, None, None, 0))?;
        // a lot takes longer, also where the internet is slow
        let sends = 10_000 + what.len() as i32 / 50;
        WinHttpSetTimeouts(all.0, 10_000, 10_000, sends, 30_000)?;
        let site = Web::new(WinHttpConnect(all.0, &HSTRING::from(host), port, 0))?;
        let flags = if secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let (path, none) = (HSTRING::from(path), std::ptr::null());
        let page = Web::new(WinHttpOpenRequest(site.0, how, &path, None, None, none, flags))?;
        if !headers.is_empty() {
            let wide: Vec<u16> = headers.encode_utf16().collect();
            WinHttpAddRequestHeaders(page.0, &wide, WINHTTP_ADDREQ_FLAG_ADD)?;
        }
        let body = (!what.is_empty()).then(|| what.as_ptr().cast());
        let long = what.len() as u32;
        WinHttpSendRequest(page.0, None, body, long, long, 0)?;
        WinHttpReceiveResponse(page.0, std::ptr::null_mut())?;
        let said = page.status()?;
        if said == 429 {
            return Ok((said, Vec::new()));
        }
        let mut out = Vec::new();
        loop {
            let mut part = [0u8; 16 << 10];
            let mut n = 0;
            WinHttpReadData(page.0, part.as_mut_ptr().cast(), part.len() as u32, &mut n)?;
            if n == 0 {
                return Ok((said, out));
            }
            out.extend(&part[..n as usize]);
            if out.len() > most {
                return Err(failed());
            }
            tell(out.len());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setup_that_doesnt_start_is_got_again() {
        let mut u = Updater::new(HWND::default());
        u.status = Status::Ready(Version::this());
        let here = env::current_exe().unwrap();
        u.ready = Some((here.with_file_name("no such setup.exe"), File::open(here).unwrap()));
        assert!(u.install().is_err() && u.ready.is_none());
        assert!(u.status == Status::Failed && !u.is_due());
    }

    #[test]
    fn hashes() {
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert_eq!(sha256(b""), unhex(empty));
    }

    /// Made with OpenSSL, so it isn't only right in its own eyes.
    #[test]
    fn knows_our_signature() {
        let key =
            unhex(include_str!("../../../tools/test-key.txt").lines().next().unwrap()).unwrap();
        let signature =
            unhex(include_str!("../../../tools/test-key.txt").lines().nth(1).unwrap()).unwrap();
        let what = b"version = 1.2.3\n";
        assert!(is_genuine(&key, what, &signature));
        assert!(!is_genuine(&key, b"version = 1.2.4\n", &signature));
        let mut other = signature;
        other[40] ^= 1;
        assert!(!is_genuine(&key, what, &other));
        assert!(!is_genuine(&[7; 64], what, &signature) && !is_genuine(&key, what, &[0; 64]));
    }
}
