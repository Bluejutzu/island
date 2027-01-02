//! Finds out which song comes next, and connects Spotify, which knows. Also likes songs
//! there, and adds them to playlists.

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

use island::connect::welcome::{self, App};
use island::music::next::*;
use island::music::song::{Colour, Cover, Song, shades};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{PCWSTR, w};

use super::stats::read;
use crate::win::draw::images;
use crate::win::draw::window::NEXT_MESSAGE;
use crate::win::pc::others;
use crate::win::program::lock::random;
use crate::win::program::store::{keep_key, take_key};
use crate::win::program::update::{ask, ask_to, get, sha256};

/// More than any answer or cover needs.
const MOST: usize = 4 << 20;
/// How long whoever says it's too much is left alone.
const REST: Duration = Duration::from_secs(60);
/// Spotify takes a moment to notice that another song plays.
const AGAIN: Duration = Duration::from_millis(1300);
const TRIES: u32 = 4;
/// How long someone has to say yes in the browser.
const PATIENCE: Duration = Duration::from_secs(5 * 60);
/// Nobody looks through more pages of playlists than this.
const PAGES: usize = 10;

/// Why something about liking didn't work.
pub const NOT: &str = "That only works with songs on Spotify";
const UNLINKED: &str = "Connect Spotify in the settings first";
const TOO_OLD: &str = "Connect Spotify again in the settings first";
const AWAY: &str = "There’s no way to Spotify right now";
const BUSY: &str = "Spotify is busy";
const REFUSED: &str = "Spotify turned that down";
const GONE: &str = "Spotify doesn’t know the island any more. Connect it again";
const TAKEN: &str = "Something else on this PC is in the way. Try again later";
pub const SAID_NO: &str = "You said no in the browser";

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
    /// Whether this one is liked.
    Look(Box<Song>),
    /// Likes it or takes that back, or whichever it isn't yet.
    Like(Box<Song>, Option<bool>),
    /// The playlists this one could go to, and to add it to one of them.
    Lists(Box<Song>),
    Add(String, Playlist),
    /// Someone said yes.
    Code {
        client: String,
        code: String,
        secret: String,
        visitor: Visitor,
    },
    Unlink,
}

pub enum News {
    /// After the song with this title and artist.
    Next(String, String, Option<Coming>),
    Link(Link),
    /// It's connected as before, but not for more than that, and why.
    Stays(&'static str),
    /// Whether the key to Spotify is also good for liking songs.
    Likes(bool),
    /// Whether the song with this title and artist is liked. `None` if it can't be.
    Heart(String, String, Option<bool>),
    /// How that is after someone changed it, or why it couldn't be changed.
    Liked(String, String, Result<bool, &'static str>),
    /// What Spotify calls the song, and where it can go.
    Lists(Result<(String, Vec<Playlist>), &'static str>),
    /// The name of the playlist it's on now.
    Added(Result<String, &'static str>),
}

pub struct Scout {
    ask: Sender<Ask>,
    tell: Sender<News>,
    pub news: Receiver<News>,
    pub link: Link,
    /// Whether that's also good for liking songs, once Spotify said so.
    pub likes: Option<bool>,
    /// It was connected before, and still is if nobody says yes this time.
    again: bool,
    /// Stops waiting for the browser.
    stop: Arc<AtomicBool>,
    window: isize,
}

fn wake(window: isize) {
    let window = HWND(window as *mut _);
    let _ = unsafe { PostMessageW(Some(window), NEXT_MESSAGE, WPARAM(0), LPARAM(0)) };
}

/// Waits a moment, and says if something newer of that sort was asked meanwhile.
fn newer(asked: &Receiver<Ask>, waiting: &mut VecDeque<Ask>, of: fn(&Ask) -> bool) -> bool {
    let until = Instant::now() + AGAIN;
    while !waiting.iter().any(of) {
        match asked.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(a) => waiting.push_back(a),
            Err(_) => return false,
        }
    }
    true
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
            let mut desk = Desk { file, ..Desk::default() };
            let mut told = None;
            let mut waiting = VecDeque::new();
            while let Some(what) = waiting.pop_front().or_else(|| asked.recv().ok()) {
                waiting.extend(asked.try_iter());
                // whoever skips through songs only needs the last one
                let after = |a: &Ask| matches!(a, Ask::After(..) | Ask::Unlink);
                let look = |a: &Ask| matches!(a, Ask::Look(_) | Ask::Unlink);
                let news = match what {
                    Ask::After(..) if waiting.iter().any(after) => continue,
                    Ask::Look(_) if waiting.iter().any(look) => continue,
                    Ask::After(song, album) => {
                        let mut skipped = || newer(&asked, &mut waiting, after);
                        let (next, link) = desk.after(&song, album, &mut skipped);
                        if let Some(link) = link {
                            let _ = to.send(News::Link(link));
                        }
                        News::Next(song.title, song.artist, next)
                    }
                    Ask::Look(song) => {
                        let mut skipped = || newer(&asked, &mut waiting, look);
                        let on = desk.look(&song, &mut skipped).unwrap_or(None);
                        News::Heart(song.title, song.artist, on)
                    }
                    Ask::Like(song, on) => {
                        let mut wait = || newer(&asked, &mut waiting, |_| false);
                        let how = desk.like(&song, on, &mut wait);
                        News::Liked(song.title, song.artist, how)
                    }
                    Ask::Lists(song) => {
                        let mut wait = || newer(&asked, &mut waiting, |_| false);
                        News::Lists(desk.lists(&song, &mut wait))
                    }
                    Ask::Add(uri, list) => {
                        let (address, body) = adds(&list, &uri);
                        let done = desk.call(w!("POST"), &address, Some(&body));
                        News::Added(done.map(|_| list.name))
                    }
                    Ask::Code { client, code, secret, visitor } => {
                        (desk.likes, desk.me, desk.access) = (None, None, None);
                        let form = with_code(&client, &code, &secret);
                        let link = desk.exchange(&client, &form);
                        match link {
                            Link::No(why) => visitor.no(why),
                            // it's only still connected from before
                            _ if desk.access.is_none() => visitor.no(AWAY),
                            _ => visitor.yes(App::Spotify(desk.likes == Some(true))),
                        }
                        match link {
                            // that was about the code, and the key from before still works
                            Link::No(why) if desk.file.exists() => News::Stays(why),
                            _ => News::Link(link),
                        }
                    }
                    Ask::Unlink => {
                        let _ = fs::remove_file(&desk.file);
                        desk = Desk { file: desk.file, ..Desk::default() };
                        News::Link(Link::Off)
                    }
                };
                if let Some(likes) = desk.likes.filter(|l| told != Some(*l)) {
                    let _ = to.send(News::Likes(likes));
                }
                told = desk.likes;
                if let Some(why) = desk.lost.take() {
                    let _ = to.send(News::Link(Link::No(why)));
                }
                if to.send(news).is_err() {
                    return;
                }
                wake(window);
            }
        });
        let (likes, again) = (None, false);
        Self { ask, tell, news, link, likes, again, stop: Arc::default(), window }
    }

    pub fn after(&self, song: &Song, album: bool) {
        let _ = self.ask.send(Ask::After(Box::new(song.clone()), album));
    }

    pub fn look(&self, song: &Song) {
        let _ = self.ask.send(Ask::Look(Box::new(song.clone())));
    }

    pub fn like(&self, song: &Song, on: Option<bool>) {
        let _ = self.ask.send(Ask::Like(Box::new(song.clone()), on));
    }

    pub fn lists(&self, song: &Song) {
        let _ = self.ask.send(Ask::Lists(Box::new(song.clone())));
    }

    pub fn add(&self, uri: String, list: Playlist) {
        let _ = self.ask.send(Ask::Add(uri, list));
    }

    pub fn unlink(&mut self) {
        self.stop.store(true, Relaxed);
        if self.link == Link::Waits && self.again {
            self.link = Link::On;
            return;
        }
        (self.link, self.likes) = (Link::Off, None);
        let _ = self.ask.send(Ask::Unlink);
    }

    /// Asks in the browser whether the island may see what's next, and with `likes` also
    /// like songs. `tint` is for the page that says how it went.
    pub fn link(&mut self, client: &str, likes: bool, tint: Colour) {
        self.stop.store(true, Relaxed);
        self.again = self.link == Link::On;
        let (Some(secret), Some(state)) = (random::<48>(), random::<16>()) else { return };
        let (secret, state) = (base64(&secret), base64(&state));
        let Some(hash) = sha256(secret.as_bytes()) else { return };
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = stop.clone();
        self.link = Link::Waits;
        let client = client.to_owned();
        let page = asks(&client, &base64(&hash), &state, likes);
        let (ask, tell, window) = (self.ask.clone(), self.tell.clone(), self.window);
        let again = self.again;
        let no = move |why| if again { News::Stays(why) } else { News::Link(Link::No(why)) };
        thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let door = open_door();
            if stop.load(Relaxed) {
                return;
            }
            let heard = door.as_ref().map(|d| {
                others::open(&page);
                hear_browser(d, &state, &stop, tint)
            });
            let why = match heard {
                None => TAKEN,
                Some(Some(Ok((code, visitor)))) => {
                    let _ = ask.send(Ask::Code { client, code, secret, visitor });
                    return;
                }
                Some(Some(Err(()))) => SAID_NO,
                Some(None) if stop.load(Relaxed) => return,
                Some(None) => "Nobody said yes in the browser",
            };
            let _ = tell.send(no(why));
            wake(window);
        });
    }
}

/// Where the browser brings its answer. The one before may take a moment to let go of it.
fn open_door() -> Option<TcpListener> {
    let door = (0..5).find_map(|i| {
        thread::sleep(Duration::from_millis(60 * i));
        TcpListener::bind((Ipv4Addr::LOCALHOST, PORT)).ok()
    });
    door.filter(|d| d.set_nonblocking(true).is_ok())
}

/// Waits until someone said yes or no in the browser. `None` if that took too long, or
/// it's not wanted any more.
pub fn hear_browser(
    door: &TcpListener,
    state: &str,
    stop: &AtomicBool,
    tint: Colour,
) -> Option<Result<(String, Visitor), ()>> {
    let until = Instant::now() + PATIENCE;
    while Instant::now() < until && !stop.load(Relaxed) {
        let said = door.accept().ok().and_then(|(s, _)| answer(s, state, tint));
        if said.is_some() {
            return said;
        }
        thread::sleep(Duration::from_millis(50));
    }
    None
}

/// A browser that brought a code, and waits to hear whether it was good for anything.
pub struct Visitor {
    to: TcpStream,
    tint: Colour,
}

impl Visitor {
    pub fn yes(mut self, app: App) {
        send(&mut self.to, "200 OK", &welcome::connected(app, self.tint));
    }

    pub fn no(mut self, why: &str) {
        send(&mut self.to, "200 OK", &welcome::refused(why));
    }
}

fn send(to: &mut TcpStream, number: &str, page: &str) {
    let _ = write!(
        to,
        "HTTP/1.1 {number}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
}

/// Hears what the browser brings. With a code it has to wait a little longer.
fn answer(mut s: TcpStream, state: &str, tint: Colour) -> Option<Result<(String, Visitor), ()>> {
    s.set_nonblocking(false).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(2))).ok()?;
    s.set_write_timeout(Some(Duration::from_secs(2))).ok()?;
    let mut said = Vec::new();
    let mut part = [0; 2048];
    while said.len() < 16 << 10 && !said.windows(4).any(|w| w == b"\r\n\r\n") {
        match s.read(&mut part) {
            Ok(n) if n > 0 => said.extend(&part[..n]),
            _ => break,
        }
    }
    match brought(&String::from_utf8_lossy(&said), state) {
        Some(Ok(code)) => Some(Ok((code, Visitor { to: s, tint }))),
        Some(Err(())) => {
            send(&mut s, "200 OK", &welcome::refused(SAID_NO));
            Some(Err(()))
        }
        None => {
            let words = "There’s nothing here.";
            let page = format!("<!doctype html><meta charset=utf-8><title>Island</title>{words}");
            send(&mut s, "404 Not Found", &page);
            None
        }
    }
}

#[derive(Default)]
struct Desk {
    file: PathBuf,
    /// What opens Spotify, and until when.
    access: Option<(String, Instant)>,
    /// Spotify wants to be left alone since then.
    rests: Option<Instant>,
    /// The last cover and where it was.
    last: Option<(String, Arc<Cover>)>,
    /// What Spotify plays, and where on its album that is.
    now: Option<(Spot, Now)>,
    /// Whether the key is good for liking songs, if Spotify said so.
    likes: Option<bool>,
    /// Who is signed in.
    me: Option<String>,
    /// Why there's no way to Spotify any more.
    lost: Option<&'static str>,
}

impl Desk {
    /// Whose app it is and what gets the next key.
    fn kept(&self) -> Option<(String, String)> {
        let all = String::from_utf8(take_key(&self.file).ok()??).ok()?;
        let (client, refresh) = all.split_once('\n')?;
        is_client(client).then(|| (client.to_owned(), refresh.to_owned()))
    }

    fn exchange(&mut self, client: &str, form: &str) -> Link {
        let kind = "Content-Type: application/x-www-form-urlencoded";
        let (said, page) = match ask(TOKENS, kind, Some(form), MOST, |_| {}) {
            Ok(a) => a,
            // that's only for now
            Err(_) if self.file.exists() => return Link::On,
            Err(_) => return Link::No(AWAY),
        };
        let Some(k) = keys(&page).filter(|_| said == 200) else {
            if is_refused(said, &page) {
                self.access = None;
                return Link::No(GONE);
            }
            self.rests = Some(Instant::now());
            let why = if said >= 500 || said == 429 { BUSY } else { REFUSED };
            return if self.file.exists() { Link::On } else { Link::No(why) };
        };
        // a minute early, so it's never too late
        let until = Instant::now() + Duration::from_secs(k.seconds.saturating_sub(60));
        self.likes = k.likes.or(self.likes);
        self.access = Some((k.access, until));
        if let Some(refresh) = k.refresh
            && !keep_key(&self.file, format!("{client}\n{refresh}").as_bytes())
        {
            return Link::No("The key couldn’t be saved");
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
            other => {
                if other == Link::No(GONE) {
                    let _ = fs::remove_file(&self.file);
                }
                Err(Some(other))
            }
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
        if is_spotify(&song.app) && self.file.exists() && !self.rests() {
            match self.playing(song, skipped) {
                Ok(next) => return (next.map(|t| self.coming(t, song)), None),
                Err(l) => link = l,
            }
        }
        let next = album.then(|| after(song, &mut |_, address| get(address, MOST).ok())).flatten();
        (next.map(|t| self.coming(t, song)), link)
    }

    fn rests(&self) -> bool {
        self.rests.is_some_and(|since| since.elapsed() < REST)
    }

    /// Asks Spotify for something of whoever is signed in, or changes it there.
    fn call(
        &mut self,
        how: PCWSTR,
        address: &str,
        body: Option<&str>,
    ) -> Result<Vec<u8>, &'static str> {
        if !self.file.exists() {
            return Err(UNLINKED);
        }
        if self.rests() {
            return Err(BUSY);
        }
        for _ in 0..2 {
            let key = self.open().map_err(|link| self.lose(link))?;
            if self.likes == Some(false) {
                return Err(TOO_OLD);
            }
            let kind = if body.is_some() { "\r\nContent-Type: application/json" } else { "" };
            let header = format!("Authorization: Bearer {key}{kind}");
            let (said, page) =
                ask_to(how, address, &header, body, MOST, |_| {}).map_err(|_| AWAY)?;
            match said {
                200..=299 => return Ok(page),
                401 => self.access = None,
                403 if self.likes.is_none() => {
                    self.likes = Some(false);
                    return Err(TOO_OLD);
                }
                429 => {
                    self.rests = Some(Instant::now());
                    return Err(BUSY);
                }
                500.. => return Err(BUSY),
                _ => return Err(REFUSED),
            }
        }
        Err(REFUSED)
    }

    fn lose(&mut self, link: Option<Link>) -> &'static str {
        match link {
            Some(Link::No(why)) => {
                self.lost = Some(why);
                why
            }
            _ => AWAY,
        }
    }

    /// What Spotify calls a song that plays there, if it can be liked.
    fn uri(
        &mut self,
        song: &Song,
        skipped: &mut dyn FnMut() -> bool,
    ) -> Result<Option<String>, &'static str> {
        if !is_spotify(&song.app) {
            return Ok(None);
        }
        if !self.file.exists() {
            return Err(UNLINKED);
        }
        let here = |now: &Option<(Spot, Now)>| match now.as_ref().filter(|(at, _)| *at == song.spot)
        {
            Some((_, n)) if n.is(song) => Some(n.uri.clone()),
            _ => None,
        };
        if let Some(uri) = here(&self.now) {
            return Ok(uri);
        }
        if self.rests() {
            return Err(BUSY);
        }
        self.playing(song, skipped).map_err(|link| self.lose(link))?;
        Ok(here(&self.now).flatten())
    }

    fn liked(&mut self, uri: &str) -> Result<bool, &'static str> {
        liked(&self.call(w!("GET"), &asks_liked(uri), None)?).ok_or(REFUSED)
    }

    fn look(
        &mut self,
        song: &Song,
        skipped: &mut dyn FnMut() -> bool,
    ) -> Result<Option<bool>, &'static str> {
        self.uri(song, skipped)?.map(|uri| self.liked(&uri)).transpose()
    }

    /// Whether it's liked from now on.
    fn like(
        &mut self,
        song: &Song,
        on: Option<bool>,
        wait: &mut dyn FnMut() -> bool,
    ) -> Result<bool, &'static str> {
        let uri = self.uri(song, wait)?.ok_or(NOT)?;
        let on = match on {
            Some(on) => on,
            None => !self.liked(&uri)?,
        };
        self.call(if on { w!("PUT") } else { w!("DELETE") }, &likes(&uri), None)?;
        Ok(on)
    }

    fn lists(
        &mut self,
        song: &Song,
        wait: &mut dyn FnMut() -> bool,
    ) -> Result<(String, Vec<Playlist>), &'static str> {
        let uri = self.uri(song, wait)?.ok_or(NOT)?;
        let mine = match self.me.clone() {
            Some(m) => m,
            None => me(&self.call(w!("GET"), ME, None)?).ok_or(REFUSED)?,
        };
        self.me = Some(mine.clone());
        let mut all = Vec::new();
        for page in 0..PAGES {
            let address = format!("{PLAYLISTS}?limit={LISTED}&offset={}", page * LISTED);
            let said = self.call(w!("GET"), &address, None)?;
            let (some, more) = playlists(&said, &mine).ok_or(REFUSED)?;
            all.extend(some);
            if !more {
                break;
            }
        }
        Ok((uri, all))
    }

    /// What comes after a song, once Spotify noticed that it plays.
    fn playing(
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
                    return Err(Some(Link::No(refused(&page, ours))));
                }
                429 => {
                    self.rests = Some(Instant::now());
                    return Err(None);
                }
                _ => return Err(None),
            }
            match queue(&page) {
                Some((now, next)) if same(&now.title, &song.title) => {
                    self.now = Some((song.spot.clone(), now));
                    return Ok(next);
                }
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
        let p = images::load(address, read).ok()?;
        let cover = Cover::new(p.width as usize, p.height as usize, &p.pixels, false)?;
        let cover = Arc::new(cover);
        self.last = Some((address.to_owned(), cover.clone()));
        Some(cover)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The browser asks for its own icon first, then brings the code.
    #[test]
    fn hears_the_browser() {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = door.local_addr().unwrap();
        let browser = thread::spawn(move || {
            [
                "/favicon.ico",
                "/island?code=abc&state=other",
                "/island?error=access_denied&state=word",
                "/island?code=abc&state=word",
                "/island?code=abc&state=word",
            ]
            .map(|p| {
                let mut s = TcpStream::connect(at).unwrap();
                write!(s, "GET {p} HTTP/1.1\r\nHost: {at}\r\n\r\n").unwrap();
                let mut page = String::new();
                s.read_to_string(&mut page).unwrap();
                page
            })
        });
        let hear = || answer(door.accept().unwrap().0, "word", [1.0; 3]);
        assert!(hear().is_none() && hear().is_none());
        assert!(matches!(hear(), Some(Err(()))));
        // it only hears that it's connected once it is
        for works in [true, false] {
            let Some(Ok((code, visitor))) = hear() else { panic!("no code") };
            assert_eq!(code, "abc");
            if works { visitor.yes(App::Google) } else { visitor.no(REFUSED) }
        }
        let pages = browser.join().unwrap();
        assert!(pages[0].starts_with("HTTP/1.1 404") && pages[1].starts_with("HTTP/1.1 404"));
        assert!(pages[2].starts_with("HTTP/1.1 200") && pages[2].contains(SAID_NO));
        assert!(pages[3].starts_with("HTTP/1.1 200") && pages[3].contains("is connected"));
        assert!(pages[4].contains(REFUSED) && !pages[4].contains("is connected"));
        assert!(pages.iter().all(|p| !p.contains("abc")));
    }

    /// Spotify wants to know how long nothing is, too.
    #[test]
    fn puts_and_deletes() {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = door.local_addr().unwrap();
        let site = thread::spawn(move || {
            (0..3)
                .map(|_| {
                    let (mut s, _) = door.accept().unwrap();
                    let (mut said, mut part) = (String::new(), [0; 2048]);
                    while !said.contains("\r\n\r\n") {
                        let n = s.read(&mut part).unwrap();
                        said.push_str(&String::from_utf8_lossy(&part[..n]));
                    }
                    let page = "HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                    s.write_all(page.as_bytes()).unwrap();
                    said
                })
                .collect::<Vec<_>>()
        });
        let address = format!("http://{at}/me/library?uris=a%3Ab");
        for how in [w!("PUT"), w!("DELETE"), w!("GET")] {
            let said = ask_to(how, &address, "Authorization: Bearer key", None, MOST, |_| {});
            assert_eq!(said.unwrap(), (200, Vec::new()));
        }
        let heard = site.join().unwrap();
        assert!(heard[0].starts_with("PUT /me/library?uris=a%3Ab HTTP/1.1"), "{}", heard[0]);
        assert!(heard[0].contains("Content-Length: 0"), "{}", heard[0]);
        assert!(heard[1].starts_with("DELETE /me/library") && heard[2].starts_with("GET "));
        assert!(heard.iter().all(|h| h.contains("Authorization: Bearer key")));
    }
}
