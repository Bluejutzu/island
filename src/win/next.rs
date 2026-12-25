//! Finds out which song comes next, and connects Spotify, which knows.

use std::collections::VecDeque;
use std::fs;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;
use std::time::{Duration, Instant};

use island::next::*;
use island::song::{Colour, Cover, Song, shades};
use windows::Win32::Foundation::{HLOCAL, HWND, LPARAM, LocalFree, WPARAM};
use windows::Win32::Security::Cryptography::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::PCWSTR;

use super::others;
use super::stats::read;
use super::update::{ask, get, sha256};
use super::window::NEXT_MESSAGE;

/// More than any answer or cover needs.
const MOST: usize = 4 << 20;
/// How long whoever says it's too much is left alone.
const REST: Duration = Duration::from_secs(60);
/// Spotify takes a moment to notice that another song plays.
const AGAIN: Duration = Duration::from_millis(1300);
const TRIES: u32 = 4;
/// How long someone has to say yes in the browser.
const PATIENCE: Duration = Duration::from_secs(5 * 60);

/// Whether Spotify tells what's next.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Link {
    #[default]
    Off,
    /// For someone to say yes in the browser.
    Waits,
    On,
    /// Not any more, or not at all, and why.
    No(&'static str),
}

/// A song that's about to come.
#[derive(Clone, Debug, PartialEq)]
pub struct Coming {
    pub title: String,
    pub artist: String,
    pub cover: Option<Arc<Cover>>,
    pub palette: [Colour; 4],
}

enum Ask {
    /// What comes after this one, and whether its album may be a guess.
    After(Box<Song>, bool),
    /// Someone said yes.
    Code {
        client: String,
        code: String,
        secret: String,
    },
    Unlink,
}

pub enum News {
    /// After the song with this title and artist.
    Next(String, String, Option<Coming>),
    Link(Link),
}

pub struct Scout {
    ask: Sender<Ask>,
    tell: Sender<News>,
    pub news: Receiver<News>,
    pub link: Link,
    /// Stops waiting for the browser.
    stop: Arc<AtomicBool>,
    window: isize,
}

/// `N` numbers nobody can guess.
fn random<const N: usize>() -> Option<[u8; N]> {
    let mut out = [0; N];
    let how = BCRYPT_USE_SYSTEM_PREFERRED_RNG;
    unsafe { BCryptGenRandom(None, &mut out, how) }.is_ok().then_some(out)
}

/// Only this account on this PC can read it again.
fn lock(what: &[u8], open: bool) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: what.len() as u32, pbData: what.as_ptr() as *mut _ };
    let mut to = CRYPT_INTEGER_BLOB::default();
    let quiet = CRYPTPROTECT_UI_FORBIDDEN;
    unsafe {
        if open {
            CryptUnprotectData(&from, None, None, None, None, quiet, &mut to).ok()?;
        } else {
            CryptProtectData(&from, PCWSTR::null(), None, None, None, quiet, &mut to).ok()?;
        }
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(to.pbData.cast())));
        Some(out)
    }
}

fn wake(window: isize) {
    let window = HWND(window as *mut _);
    let _ = unsafe { PostMessageW(Some(window), NEXT_MESSAGE, WPARAM(0), LPARAM(0)) };
}

impl Scout {
    /// The window gets a `NEXT_MESSAGE` with each answer. `file` holds the key to Spotify.
    pub fn new(window: HWND, file: PathBuf) -> Self {
        let (ask, asked) = channel();
        let (tell, news) = channel();
        let window = window.0 as isize;
        let link = if file.exists() { Link::On } else { Link::Off };
        let to = tell.clone();
        thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let mut desk = Desk { file, access: None, rests: None, last: None };
            let mut waiting = VecDeque::new();
            while let Some(what) = waiting.pop_front().or_else(|| asked.recv().ok()) {
                waiting.extend(asked.try_iter());
                // whoever skips through songs only needs the last one
                let newer = waiting.iter().any(|a| matches!(a, Ask::After(..)));
                let news = match what {
                    Ask::After(..) if newer => continue,
                    Ask::After(song, album) => {
                        let mut skipped = || {
                            waiting.extend(asked.recv_timeout(AGAIN));
                            !waiting.is_empty()
                        };
                        let (next, link) = desk.after(&song, album, &mut skipped);
                        if let Some(link) = link {
                            let _ = to.send(News::Link(link));
                        }
                        News::Next(song.title, song.artist, next)
                    }
                    Ask::Code { client, code, secret } => {
                        News::Link(desk.exchange(&client, &with_code(&client, &code, &secret)))
                    }
                    Ask::Unlink => {
                        desk.access = None;
                        let _ = fs::remove_file(&desk.file);
                        News::Link(Link::Off)
                    }
                };
                if to.send(news).is_err() {
                    return;
                }
                wake(window);
            }
        });
        Self { ask, tell, news, link, stop: Arc::default(), window }
    }

    pub fn after(&self, song: &Song, album: bool) {
        let _ = self.ask.send(Ask::After(Box::new(song.clone()), album));
    }

    pub fn unlink(&mut self) {
        self.stop.store(true, Relaxed);
        self.link = Link::Off;
        let _ = self.ask.send(Ask::Unlink);
    }

    /// Asks in the browser whether the island may see what's next.
    pub fn link(&mut self, client: &str) {
        self.stop.store(true, Relaxed);
        let (Some(secret), Some(state)) = (random::<48>(), random::<16>()) else { return };
        let (secret, state) = (base64(&secret), base64(&state));
        let Some(hash) = sha256(secret.as_bytes()) else { return };
        // the one before may take a moment to let go of it
        let door = (0..5).find_map(|i| {
            thread::sleep(Duration::from_millis(60 * i));
            TcpListener::bind((Ipv4Addr::LOCALHOST, PORT)).ok()
        });
        let Some(door) = door.filter(|d| d.set_nonblocking(true).is_ok()) else {
            self.link = Link::No("Something else on this PC is in the way. Try again later");
            return;
        };
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = stop.clone();
        self.link = Link::Waits;
        let client = client.to_owned();
        others::open(&asks(&client, &base64(&hash), &state));
        let (ask, tell, window) = (self.ask.clone(), self.tell.clone(), self.window);
        thread::spawn(move || {
            let until = Instant::now() + PATIENCE;
            while Instant::now() < until && !stop.load(Relaxed) {
                let Some(said) = door.accept().ok().and_then(|(s, _)| answer(s, &state)) else {
                    thread::sleep(Duration::from_millis(50));
                    continue;
                };
                match said {
                    Ok(code) => {
                        let _ = ask.send(Ask::Code { client, code, secret });
                    }
                    Err(()) => {
                        let _ = tell.send(News::Link(Link::No("You said no in the browser")));
                        wake(window);
                    }
                }
                return;
            }
            if !stop.load(Relaxed) {
                let _ = tell.send(News::Link(Link::No("Nobody said yes in the browser")));
                wake(window);
            }
        });
    }
}

/// Hears what the browser brings, and tells whoever looks at it.
fn answer(mut s: TcpStream, state: &str) -> Option<Result<String, ()>> {
    s.set_nonblocking(false).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut said = Vec::new();
    let mut part = [0; 2048];
    while said.len() < 16 << 10 && !said.windows(4).any(|w| w == b"\r\n\r\n") {
        match s.read(&mut part) {
            Ok(n) if n > 0 => said.extend(&part[..n]),
            _ => break,
        }
    }
    let brought = brought(&String::from_utf8_lossy(&said), state);
    let (number, words) = match &brought {
        Some(Ok(_)) => ("200 OK", "The island knows what’s next now. You can close this page."),
        Some(Err(())) => ("200 OK", "Alright, nothing was connected. You can close this page."),
        None => ("404 Not Found", "There’s nothing here."),
    };
    let page = format!(
        "<!doctype html><meta charset=utf-8><title>Island</title>\
         <body style=\"margin:0;height:100vh;display:grid;place-items:center;background:#0b0b0c;\
         color:#fff;font:600 20px Segoe UI,sans-serif\"><p>{words}</p>"
    );
    let _ = write!(
        s,
        "HTTP/1.1 {number}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    brought
}

struct Desk {
    file: PathBuf,
    /// What opens Spotify, and until when.
    access: Option<(String, Instant)>,
    /// Spotify wants to be left alone since then.
    rests: Option<Instant>,
    /// The last cover and where it was.
    last: Option<(String, Arc<Cover>)>,
}

impl Desk {
    /// Whose app it is and what gets the next key.
    fn kept(&self) -> Option<(String, String)> {
        let all = String::from_utf8(lock(&fs::read(&self.file).ok()?, true)?).ok()?;
        let (client, refresh) = all.split_once('\n')?;
        is_client(client).then(|| (client.to_owned(), refresh.to_owned()))
    }

    fn exchange(&mut self, client: &str, form: &str) -> Link {
        let kind = "Content-Type: application/x-www-form-urlencoded";
        let (said, page) = match ask(TOKENS, kind, Some(form), MOST, |_| {}) {
            Ok(a) => a,
            // that's only for now
            Err(_) if self.file.exists() => return Link::On,
            Err(_) => return Link::No("There’s no way to Spotify right now"),
        };
        let Some(k) = keys(&page).filter(|_| said == 200) else {
            if said >= 500 || said == 429 {
                self.rests = Some(Instant::now());
                return if self.file.exists() { Link::On } else { Link::No("Spotify is busy") };
            }
            self.access = None;
            let _ = fs::remove_file(&self.file);
            return Link::No("Spotify doesn’t know the island any more. Connect it again");
        };
        // a minute early, so it's never too late
        let until = Instant::now() + Duration::from_secs(k.seconds.saturating_sub(60));
        self.access = Some((k.access, until));
        if let Some(refresh) = k.refresh {
            let _ = self.file.parent().map(fs::create_dir_all);
            let kept = lock(format!("{client}\n{refresh}").as_bytes(), false)
                .is_some_and(|all| fs::write(&self.file, all).is_ok());
            if !kept {
                return Link::No("The key couldn’t be saved");
            }
        }
        Link::On
    }

    /// Something that opens Spotify right now.
    fn open(&mut self) -> Result<String, Option<Link>> {
        if let Some((key, _)) = self.access.as_ref().filter(|(_, until)| Instant::now() < *until) {
            return Ok(key.clone());
        }
        let (client, refresh) = self.kept().ok_or(None)?;
        match self.exchange(&client, &with_token(&client, &refresh)) {
            Link::On => self.access.as_ref().map(|(key, _)| key.clone()).ok_or(None),
            other => Err(Some(other)),
        }
    }

    /// What comes after `song`, and whether something about Spotify changed. `skipped`
    /// waits a moment and says if there's something newer to do.
    fn after(
        &mut self,
        song: &Song,
        album: bool,
        skipped: &mut dyn FnMut() -> bool,
    ) -> (Option<Coming>, Option<Link>) {
        let mut link = None;
        let rests = self.rests.is_some_and(|since| since.elapsed() < REST);
        if song.app.to_lowercase().contains("spotify") && self.file.exists() && !rests {
            match self.queue(song, skipped) {
                Ok(next) => return (next.map(|t| self.coming(t, song)), None),
                Err(l) => link = l,
            }
        }
        let next = album.then(|| after(song, &mut |_, address| get(address, MOST).ok())).flatten();
        (next.map(|t| self.coming(t, song)), link)
    }

    fn queue(
        &mut self,
        song: &Song,
        skipped: &mut dyn FnMut() -> bool,
    ) -> Result<Option<Track>, Option<Link>> {
        for i in 0..TRIES {
            if i > 0 && skipped() {
                return Ok(None);
            }
            let header = format!("Authorization: Bearer {}", self.open()?);
            let (said, page) = ask(QUEUE, &header, None, MOST, |_| {}).map_err(|_| None)?;
            match said {
                200 => {}
                // an old key, so get another
                401 => {
                    self.access = None;
                    continue;
                }
                403 => {
                    let ours = self.kept().is_some_and(|(client, _)| client == CLIENT);
                    let why = match ours {
                        true => "Spotify only lets a few people in so far. Use your own app below",
                        false => {
                            "Spotify only answers with Premium, and whom you added to your app"
                        }
                    };
                    return Err(Some(Link::No(why)));
                }
                429 => {
                    self.rests = Some(Instant::now());
                    return Err(None);
                }
                _ => return Err(None),
            }
            match queue(&page) {
                Some((now, next)) if same(&now, &song.title) => return Ok(next),
                _ => {}
            }
        }
        Ok(None)
    }

    fn coming(&mut self, t: Track, song: &Song) -> Coming {
        let cover = if t.picture.is_empty() { song.cover.clone() } else { self.cover(&t.picture) };
        let palette = cover.as_ref().map_or_else(|| shades(song.accent), |c| c.palette());
        Coming { title: t.title, artist: t.artist, cover, palette }
    }

    /// Only from Spotify's own pictures.
    fn cover(&mut self, address: &str) -> Option<Arc<Cover>> {
        if let Some((_, c)) = self.last.as_ref().filter(|(a, _)| a == address) {
            return Some(c.clone());
        }
        let host = address.strip_prefix("https://")?.split('/').next()?;
        if host != "scdn.co" && !host.ends_with(".scdn.co") {
            return None;
        }
        let p = read(&get(address, MOST).ok()?).ok()?;
        let cover = Cover::new(p.width as usize, p.height as usize, &p.pixels, false)?;
        let cover = Arc::new(cover);
        self.last = Some((address.to_owned(), cover.clone()));
        Some(cover)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_this_account_can_read_the_key() {
        let secret = b"0123456789abcdef0123456789abcdef\nrefresh";
        let locked = lock(secret, false).unwrap();
        assert!(!locked.windows(7).any(|w| w == b"refresh"));
        assert_eq!(lock(&locked, true).unwrap(), secret);
        assert_eq!(lock(b"something else", true), None);
        assert_ne!(random::<16>().unwrap(), random::<16>().unwrap());
    }

    /// The browser asks for its own icon first, then brings the code.
    #[test]
    fn hears_the_browser() {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = door.local_addr().unwrap();
        let browser = thread::spawn(move || {
            ["/favicon.ico", "/island?code=abc&state=other", "/island?code=abc&state=word"].map(
                |p| {
                    let mut s = TcpStream::connect(at).unwrap();
                    write!(s, "GET {p} HTTP/1.1\r\nHost: {at}\r\n\r\n").unwrap();
                    let mut page = String::new();
                    s.read_to_string(&mut page).unwrap();
                    page
                },
            )
        });
        let heard: Vec<_> = (0..3).map(|_| answer(door.accept().unwrap().0, "word")).collect();
        assert_eq!(heard, [None, None, Some(Ok("abc".into()))]);
        let pages = browser.join().unwrap();
        assert!(pages[0].starts_with("HTTP/1.1 404") && pages[1].starts_with("HTTP/1.1 404"));
        assert!(pages[2].starts_with("HTTP/1.1 200") && pages[2].contains("close this page"));
        assert!(!pages[2].contains("abc"));
    }
}
