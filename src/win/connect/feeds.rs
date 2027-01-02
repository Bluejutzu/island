//! Keeps the line to apps that tell the island something by themselves. Each has a thread of
//! its own, which sleeps until news comes, and an app that isn't connected has none.

use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};
use std::{env, fs, io, mem, thread};

use island::connect::feeds::{Feed, Note, Word};
use island::connect::gitlab::{self, Token};
use island::connect::google::Event;
use island::connect::home::{self, Talk};
use island::connect::microsoft;
use island::connect::ntfy::{self, Topic};
use island::connect::obs::{self, Door};
use island::connect::twitch;
use island::connect::welcome::App;
use island::music::next::{base64, keys};
use island::music::song::Colour;
use island::program::talk::clean;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{PCWSTR, w};

use super::google::Past;
use super::socket::{Closed, Socket};
use crate::win::day::calendars::{AHEAD, now, offset};
use crate::win::draw::window::FEED_MESSAGE;
use crate::win::music::next::{Link, SAID_NO, Visitor, hear_browser};
use crate::win::pc::others;
use crate::win::program::crash;
use crate::win::program::lock::random;
use crate::win::program::store::{keep_key, take_key};
use crate::win::program::update::{ask, ask_to, sha256};

/// More than any answer needs.
const MOST: usize = 4 << 20;
/// How often GitLab and Twitch are asked, as they don't say anything by themselves.
const EVERY: Duration = Duration::from_secs(2 * 60);
/// A calendar changes less often.
const LOOKS_AGAIN: Duration = Duration::from_secs(5 * 60);
/// Nobody has more pages of events, tasks or people who are live than this.
const PAGES: usize = 8;
/// Twitch wants to be asked whose key it is once an hour, and the others need a new one by then.
const HOUR: u64 = 60 * 60;
/// Until the next try, from the first one to the longest.
const SOON: Duration = Duration::from_secs(5);
const LATE: Duration = Duration::from_secs(2 * 60);
/// OBS is on this PC, so looking for it costs next to nothing.
const LOOKS: Duration = Duration::from_secs(10);
const KNOCKS: Duration = Duration::from_millis(300);

const UNSAVED: &str = "The key couldn’t be saved";
const ODD: &str = "Something went wrong. Try again";

pub enum News {
    Link(Link),
    Words(Vec<Word>),
}

/// Why there's nothing to hear.
#[derive(Debug)]
enum End {
    /// For now, so it tries again.
    Away(&'static str),
    /// It doesn't take the key any more.
    Lost(&'static str),
}

/// What both ends hold on to. Whoever wants the other one to stop cuts it.
#[derive(Default)]
struct Rope {
    over: AtomicBool,
    socket: Mutex<Option<Arc<Socket>>>,
    /// Which tasks were ticked off, or weren't after all.
    ticks: Mutex<Vec<(String, bool)>>,
    bell: Condvar,
}

impl Rope {
    fn cut(&self) {
        let socket = self.socket.lock().unwrap_or_else(PoisonError::into_inner);
        self.over.store(true, Relaxed);
        if let Some(s) = socket.as_ref() {
            s.leave();
        }
        self.bell.notify_all();
    }

    fn is_cut(&self) -> bool {
        self.over.load(Relaxed)
    }

    /// Whether it's still wanted.
    fn hold(&self, new: Option<Arc<Socket>>) -> bool {
        *self.socket.lock().unwrap_or_else(PoisonError::into_inner) = new;
        !self.is_cut()
    }

    /// The same after this long, or right away if not. It's sooner if there's something to do.
    fn rest(&self, long: Duration) -> bool {
        let held = self.socket.lock().unwrap_or_else(PoisonError::into_inner);
        drop(self.bell.wait_timeout_while(held, long, |_| {
            !self.is_cut() && self.ticks.lock().unwrap_or_else(PoisonError::into_inner).is_empty()
        }));
        !self.is_cut()
    }

    fn tick(&self, id: String, done: bool) {
        let _held = self.socket.lock().unwrap_or_else(PoisonError::into_inner);
        self.ticks.lock().unwrap_or_else(PoisonError::into_inner).push((id, done));
        self.bell.notify_all();
    }

    fn ticked(&self) -> Vec<(String, bool)> {
        mem::take(&mut *self.ticks.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

pub struct Line {
    pub feed: Feed,
    pub link: Link,
    /// What it's connected to, for those that can be somewhere else.
    pub name: String,
    pub news: Receiver<News>,
    file: PathBuf,
    window: isize,
    rope: Option<Arc<Rope>>,
}

impl Line {
    /// The window gets a `FEED_MESSAGE` with each answer. `file` holds the key.
    pub fn new(feed: Feed, window: HWND, file: PathBuf) -> Self {
        let link = if file.exists() { Link::On } else { Link::Off };
        let name = kept(&file).ok().flatten().map(|k| named(feed, &k)).unwrap_or_default();
        Self { feed, link, name, news: channel().1, file, window: window.0 as isize, rope: None }
    }

    pub fn is_open(&self) -> bool {
        self.rope.is_some()
    }

    /// Listens with the key that's there.
    pub fn listen(&mut self) {
        let mut desk = self.desk(String::new(), false);
        thread::spawn(move || {
            if desk.find() {
                desk.run();
            }
        });
    }

    /// Tries a new key, which is only kept once it works.
    pub fn link(&mut self, key: String) {
        self.link = Link::Waits;
        self.name = named(self.feed, &key);
        let desk = self.desk(key, true);
        thread::spawn(move || desk.run());
    }

    /// Signs in in the browser. Home Assistant is at the first of these where there's one.
    pub fn sign_in(&mut self, sites: Vec<String>, tint: Colour) {
        self.link = Link::Waits;
        let mut desk = self.desk(String::new(), true);
        thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            match desk.enter(&sites, tint, &others::open) {
                Ok(()) => desk.run(),
                Err(why) => desk.say(News::Link(Link::No(why))),
            }
        });
    }

    /// Hangs up, and keeps the key.
    pub fn hang_up(&mut self) {
        if let Some(rope) = self.rope.take() {
            rope.cut();
        }
        // what's still on its way is of no use any more
        self.news = channel().1;
    }

    pub fn unlink(&mut self) {
        self.hang_up();
        if self.feed == Feed::Home
            && let Ok(Some(key)) = kept(&self.file)
        {
            thread::spawn(move || revoke(&key));
        }
        let _ = fs::remove_file(&self.file);
        (self.link, self.name) = (Link::Off, String::new());
    }

    /// A task was ticked off, or wasn't after all.
    pub fn tick(&self, id: String, done: bool) {
        if let Some(rope) = &self.rope {
            rope.tick(id, done);
        }
    }

    fn desk(&mut self, key: String, new: bool) -> Desk {
        self.hang_up();
        let (tell, news) = channel();
        let rope = Arc::new(Rope::default());
        (self.news, self.rope) = (news, Some(rope.clone()));
        let (feed, file, window) = (self.feed, self.file.clone(), self.window);
        let at = match feed {
            Feed::Twitch => [twitch::LOGIN, twitch::API],
            _ => [microsoft::LOGIN, microsoft::GRAPH],
        };
        Desk {
            feed,
            file,
            key,
            new,
            opened: false,
            rope,
            tell,
            window,
            last: None,
            seen: None,
            at: at.map(String::from),
            access: None,
            past: Past::default(),
            who: String::new(),
            lately: twitch::Seen::default(),
        }
    }
}

/// The key, if there's one Windows can open.
fn kept(file: &Path) -> io::Result<Option<String>> {
    Ok(take_key(file)?.and_then(|k| String::from_utf8(k).ok()))
}

/// What someone would call the place it's connected to.
fn named(feed: Feed, key: &str) -> String {
    let bare = |site: &str| site.split("://").nth(1).unwrap_or_default().to_owned();
    let name = match feed {
        Feed::Obs | Feed::Microsoft | Feed::Twitch => String::new(),
        Feed::Ntfy => Topic::read(key).map(|t| t.name()).unwrap_or_default(),
        Feed::Home => bare(key.lines().next().unwrap_or_default()),
        Feed::GitLab => Token::read(key).map(|t| bare(&t.site)).unwrap_or_default(),
    };
    clean(&name, 40)
}

const FORM: &str = "Content-Type: application/x-www-form-urlencoded";

/// Home Assistant forgets the key as well.
fn revoke(key: &str) {
    let mut lines = key.lines();
    if let (Some(site), _, Some(token)) = (lines.next(), lines.next(), lines.next()) {
        let form = format!("token={}", island::music::lyrics::encoded(token));
        let _ = ask(&format!("{site}/auth/revoke"), FORM, Some(&form), MOST, |_| {});
    }
}

struct Desk {
    feed: Feed,
    file: PathBuf,
    key: String,
    /// The key hasn't worked yet.
    new: bool,
    /// It got through since the last try.
    opened: bool,
    rope: Arc<Rope>,
    tell: Sender<News>,
    window: isize,
    /// The last message of ntfy, and the newest line of GitLab's list.
    last: Option<String>,
    seen: Option<u64>,
    /// Where Microsoft or Twitch lets someone in, and where their things are.
    at: [String; 2],
    /// What opens them, and until when.
    access: Option<(String, Instant)>,
    past: Past,
    /// Who that is at Twitch, and who was live there lately.
    who: String,
    lately: twitch::Seen,
}

impl Desk {
    fn say(&self, what: News) {
        if !self.rope.is_cut() && self.tell.send(what).is_ok() {
            let to = Some(HWND(self.window as *mut _));
            let _ = unsafe { PostMessageW(to, FEED_MESSAGE, WPARAM(0), LPARAM(0)) };
        }
    }

    fn says(&self, words: Vec<Word>) {
        if !words.is_empty() {
            self.say(News::Words(words));
        }
    }

    /// Gets the key out of its file, which another program may hold on to for a moment.
    fn find(&mut self) -> bool {
        loop {
            match kept(&self.file) {
                Ok(Some(key)) => {
                    self.key = key;
                    return true;
                }
                Ok(None) => {
                    self.say(News::Link(Link::No("The key can’t be read. Connect it again")));
                    return false;
                }
                Err(_) if !self.rope.rest(SOON) => return false,
                Err(_) => {}
            }
        }
    }

    fn run(mut self) {
        let mut waits = SOON;
        loop {
            self.opened = false;
            let end = match self.feed {
                Feed::Obs => self.obs(),
                Feed::Ntfy => self.ntfy(),
                Feed::Home => self.home(),
                Feed::GitLab => self.gitlab(),
                Feed::Microsoft => self.microsoft(),
                Feed::Twitch => self.twitch(),
            };
            if !self.rope.hold(None) {
                return;
            }
            if self.opened && self.feed == Feed::Obs {
                self.says(obs::gone());
            }
            match end {
                End::Lost(why) => {
                    let _ = fs::remove_file(&self.file);
                    return self.say(News::Link(Link::No(why)));
                }
                End::Away(why) if self.new => return self.say(News::Link(Link::No(why))),
                End::Away(_) => {}
            }
            waits = match self.feed {
                Feed::Obs => LOOKS,
                _ if self.opened => SOON,
                _ => (waits * 2).min(LATE),
            };
            if !self.rope.rest(waits) {
                return;
            }
        }
    }

    /// It got through, so a new key is worth keeping.
    fn open(&mut self) -> Result<(), End> {
        self.opened = true;
        let feed = self.feed;
        crash::detail(|| format!("{} is there", feed.name()));
        if std::mem::take(&mut self.new) {
            if !self.keep() {
                return Err(End::Lost(UNSAVED));
            }
            self.say(News::Link(Link::On));
        }
        Ok(())
    }

    fn keep(&self) -> bool {
        // whoever lets go of it cuts the rope first, and then no key may come back
        let _held = self.rope.socket.lock().unwrap_or_else(PoisonError::into_inner);
        !self.rope.is_cut() && keep_key(&self.file, self.key.as_bytes())
    }

    /// The line to this address, which can be cut from the other end.
    fn socket(&self, address: &str) -> Result<Arc<Socket>, u32> {
        let socket = Socket::open(address).map_err(|e| e.code().0 as u32)?;
        let wanted = self.rope.hold(Some(socket.clone()));
        if wanted { Ok(socket) } else { Err(0) }
    }

    fn obs(&mut self) -> End {
        let file = env::var_os("APPDATA").map(|a| PathBuf::from(a).join(obs::CONFIG));
        let Some(config) = file.and_then(|f| fs::read(f).ok()) else {
            return End::Away("There’s no OBS here, or it’s too old. It needs version 28");
        };
        let Some(door) = Door::read(&config) else {
            return End::Away("Switch on the WebSocket server in OBS, under Tools");
        };
        self.obs_at(&door)
    }

    fn obs_at(&mut self, door: &Door) -> End {
        const CLOSED: &str = "Open OBS first";
        let at = SocketAddr::from((Ipv4Addr::LOCALHOST, door.port));
        // much less work than a whole request, as it's closed most of the time
        if TcpStream::connect_timeout(&at, KNOCKS).is_err() {
            return End::Away(CLOSED);
        }
        let Ok(socket) = self.socket(&format!("ws://{at}/")) else { return End::Away(CLOSED) };
        loop {
            let text = match socket.hear() {
                Ok(text) => text,
                Err(Closed::By(obs::WRONG)) => return End::Away("OBS didn’t take its password"),
                Err(_) => return End::Away(CLOSED),
            };
            let heard = obs::hear(&text, door, &sha256);
            if heard.open
                && let Err(end) = self.open()
            {
                return end;
            }
            heard.answers.iter().for_each(|a| _ = socket.send(a));
            self.says(heard.words);
        }
    }

    fn ntfy(&mut self) -> End {
        const AWAY: &str = "There’s no way to that topic right now";
        let Some(topic) = Topic::read(&self.key) else { return End::Lost(AWAY) };
        let socket = match self.socket(&topic.socket(self.last.as_deref())) {
            Ok(s) => s,
            Err(401 | 403) => {
                return End::Away("That topic isn’t for everyone. Use a link with its key");
            }
            Err(400..500) => return End::Away("That isn’t a topic of ntfy"),
            Err(_) => return End::Away(AWAY),
        };
        if let Err(end) = self.open() {
            return end;
        }
        while let Ok(text) = socket.hear() {
            if let Some((id, word)) = ntfy::hear(&text)
                && self.last.as_ref() != Some(&id)
            {
                self.last = Some(id);
                self.says(word.into_iter().collect());
            }
        }
        End::Away(AWAY)
    }

    /// Asks in the browser whether the island may come in.
    fn enter(
        &mut self,
        sites: &[String],
        tint: Colour,
        open: &dyn Fn(&str),
    ) -> Result<(), &'static str> {
        match self.feed {
            Feed::Microsoft => return self.enter_microsoft(tint, open),
            Feed::Twitch => return self.enter_twitch(open),
            _ => {}
        }
        let there = |site: &&String| {
            let page = ask(&format!("{site}/auth/providers"), "", None, MOST, |_| {});
            page.is_ok_and(|(said, page)| said == 200 && page.windows(6).any(|w| w == b"\"type\""))
        };
        let site = sites.iter().find(there);
        let site = site.ok_or("No Home Assistant found. Start it, or copy its address first")?;
        let client = |port: u16| format!("http://{}:{port}/", Ipv4Addr::LOCALHOST);
        let (port, code, verifier, visitor) = self.browse(tint, &|port, hash, state| {
            let client = client(port);
            open(&home::asks(site, &client, &format!("{client}island"), hash, state));
        })?;
        let client = client(port);
        let form = home::with_code(&client, &code, &verifier);
        let page = ask(&format!("{site}/auth/token"), FORM, Some(&form), MOST, |_| {});
        let refresh = page.ok().and_then(|(_, page)| keys(&page)?.refresh);
        let Some(refresh) = refresh else {
            const NO: &str = "Home Assistant turned that down";
            visitor.no(NO);
            return Err(NO);
        };
        visitor.yes(App::Home);
        self.key = format!("{site}\n{client}\n{refresh}");
        Ok(())
    }

    /// Sends someone to a page with a port to come back to, and waits for the code.
    fn browse(
        &self,
        tint: Colour,
        open: &dyn Fn(u16, &str, &str),
    ) -> Result<(u16, String, String, Visitor), &'static str> {
        let (verifier, state) = random::<48>().zip(random::<16>()).ok_or(ODD)?;
        let (verifier, state) = (base64(&verifier), base64(&state));
        let hash = sha256(verifier.as_bytes()).ok_or(ODD)?;
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|_| ODD)?;
        door.set_nonblocking(true).map_err(|_| ODD)?;
        let port = door.local_addr().map_err(|_| ODD)?.port();
        if self.rope.is_cut() {
            return Err(ODD);
        }
        open(port, &base64(&hash), &state);
        match hear_browser(&door, &state, &self.rope.over, tint) {
            Some(Ok((code, visitor))) => Ok((port, code, verifier, visitor)),
            Some(Err(())) => Err(SAID_NO),
            None => Err("Nobody said yes in the browser"),
        }
    }

    fn enter_microsoft(&mut self, tint: Colour, open: &dyn Fn(&str)) -> Result<(), &'static str> {
        // the only address Microsoft lets programs have, with any port
        let back = |port: u16| format!("http://localhost:{port}");
        let (port, code, verifier, visitor) = self.browse(tint, &|port, hash, state| {
            open(&microsoft::asks(hash, state, &back(port)));
        })?;
        match self.exchange(&microsoft::with_code(&code, &verifier, &back(port))) {
            Ok(()) if !self.key.is_empty() => {
                visitor.yes(App::Microsoft);
                Ok(())
            }
            _ => {
                const NO: &str = "Microsoft turned that down";
                visitor.no(NO);
                Err(NO)
            }
        }
    }

    /// Twitch has a page that knows the code already, so nobody comes back from there.
    fn enter_twitch(&mut self, open: &dyn Fn(&str)) -> Result<(), &'static str> {
        const NO: &str = "Twitch turned that down";
        let device = format!("{}/device", self.at[0]);
        let door = match ask(&device, FORM, Some(&twitch::asks()), MOST, |_| {}) {
            Ok((200, page)) => twitch::Door::read(&page).ok_or(NO)?,
            Ok(_) => return Err(NO),
            Err(_) => return Err(self.away()),
        };
        if self.rope.is_cut() {
            return Err(ODD);
        }
        open(&door.page);
        let (since, token) = (Instant::now(), format!("{}/token", self.at[0]));
        while since.elapsed() < Duration::from_secs(door.lasts) {
            if !self.rope.rest(Duration::from_secs(door.every)) {
                return Err(ODD);
            }
            match ask(&token, FORM, Some(&door.form()), MOST, |_| {}) {
                Ok((200, page)) => return self.take(&page).map_err(|_| NO),
                Ok((400, page)) if twitch::Door::waits(&page) => {}
                Ok((400..=428, _)) => return Err(SAID_NO),
                // it may only be gone for a moment
                _ => {}
            }
        }
        Err("Nobody said yes in the browser")
    }

    /// There's nothing to say to them for now.
    fn away(&self) -> &'static str {
        match self.feed {
            Feed::Twitch => "There’s no way to Twitch right now",
            _ => "There’s no way to Microsoft right now",
        }
    }

    /// Gets what opens everything there for an hour, and the next key with it.
    fn exchange(&mut self, form: &str) -> Result<(), End> {
        let lost = match self.feed {
            Feed::Twitch => "Twitch wants you to sign in again",
            _ => "Microsoft wants you to sign in again",
        };
        let gone = |page: &[u8]| {
            let page = String::from_utf8_lossy(page);
            page.contains("invalid_grant") || page.contains("Invalid refresh token")
        };
        match ask(&format!("{}/token", self.at[0]), FORM, Some(form), MOST, |_| {}) {
            Ok((200, page)) => self.take(&page),
            Ok((400 | 401, page)) if gone(&page) => Err(End::Lost(lost)),
            _ => Err(End::Away(self.away())),
        }
    }

    fn take(&mut self, page: &[u8]) -> Result<(), End> {
        let k = keys(page).ok_or(End::Away(self.away()))?;
        // the old one is no good any more, so that comes first
        if let Some(refresh) = k.refresh
            && refresh != self.key
        {
            self.key = refresh;
            if !self.new {
                self.keep();
            }
        }
        if self.feed == Feed::Twitch {
            let header = format!("Authorization: OAuth {}", k.access);
            let page = ask(&format!("{}/validate", self.at[0]), &header, None, MOST, |_| {});
            let who = page.ok().filter(|(said, _)| *said == 200).and_then(|(_, p)| twitch::who(&p));
            self.who = who.ok_or(End::Away(self.away()))?;
        }
        // a minute early, so it's never too late
        let until = Duration::from_secs(k.seconds.min(HOUR).saturating_sub(60));
        self.access = Some((k.access, Instant::now() + until));
        Ok(())
    }

    /// What opens everything, which is a new one if the last is over.
    fn opener(&mut self) -> Result<String, End> {
        if self.access.as_ref().is_none_or(|(_, until)| Instant::now() >= *until) {
            let form = match self.feed {
                Feed::Twitch => twitch::with_token(&self.key),
                _ => microsoft::with_token(&self.key),
            };
            self.exchange(&form)?;
        }
        self.access.as_ref().map(|(key, _)| key.clone()).ok_or(End::Away(self.away()))
    }

    /// Something of theirs, or `None` if it isn't there or can't be seen.
    fn theirs(
        &mut self,
        how: PCWSTR,
        to: &str,
        body: Option<&str>,
    ) -> Result<Option<Vec<u8>>, End> {
        for _ in 0..2 {
            let mut header = format!("Authorization: Bearer {}", self.opener()?);
            if self.feed == Feed::Twitch {
                header += &format!("\r\nClient-Id: {}", twitch::CLIENT);
            }
            if body.is_some() {
                header += "\r\nContent-Type: application/json";
            }
            match ask_to(how, to, &header, body, MOST, |_| {}) {
                Ok((200..=299, page)) => return Ok(Some(page)),
                Ok((401, _)) => self.access = None,
                Ok((400..=428, _)) => return Ok(None),
                _ => break,
            }
        }
        Err(End::Away(self.away()))
    }

    /// Everything on all pages of a list there, read with `read`.
    fn pages<T>(
        &mut self,
        to: &str,
        read: impl Fn(&[u8]) -> Option<Vec<T>>,
    ) -> Result<Vec<T>, End> {
        let (mut all, mut next) = (Vec::new(), Some(format!("{}{to}", self.at[1])));
        for _ in 0..PAGES {
            let Some(to) = next else { break };
            let Some(page) = self.theirs(w!("GET"), &to, None)? else { break };
            all.extend(read(&page).into_iter().flatten());
            next = microsoft::more(&page, &self.at[1]);
        }
        Ok(all)
    }

    fn events(&mut self, calendars: &[String], from: i64, to: i64) -> Result<Vec<Event>, End> {
        let mut all = Vec::new();
        for id in calendars {
            let view = microsoft::view(id, from, to);
            all.extend(self.pages(&view, |p| microsoft::events(p, &offset))?);
        }
        Ok(all)
    }

    fn look(&mut self) -> Result<Vec<Word>, End> {
        let calendars = self.pages(microsoft::CALENDARS, microsoft::ids)?;
        let mut past = mem::take(&mut self.past);
        let from = past.renew(&calendars, |from, to| self.events(&calendars, from, to))?;
        let days = past.and(self.events(&calendars, from, now() + AHEAD)?);
        self.past = past;
        let mut tasks = Vec::new();
        for id in self.pages(microsoft::LISTS, microsoft::ids)? {
            let list = |p: &[u8]| microsoft::open(p, &id, &offset);
            tasks.extend(self.pages(&microsoft::tasks(&id), list)?);
        }
        Ok(vec![Word::Days(days), Word::Tasks(tasks)])
    }

    fn microsoft(&mut self) -> End {
        loop {
            for (id, done) in self.rope.ticked() {
                let to = format!("{}{id}", self.at[1]);
                let said = self.theirs(w!("PATCH"), &to, Some(&microsoft::ticked(done)));
                if !matches!(said, Ok(Some(_))) {
                    let own = "That couldn’t be changed at Microsoft";
                    self.says(vec![Word::Note(Note { own, ..Note::default() })]);
                }
            }
            let words = match self.look() {
                Ok(words) => words,
                Err(end) => return end,
            };
            if !self.opened
                && let Err(end) = self.open()
            {
                return end;
            }
            self.says(words);
            if !self.rope.rest(LOOKS_AGAIN) {
                return End::Away(self.away());
            }
        }
    }

    fn live(&mut self) -> Result<Vec<twitch::Live>, End> {
        let (mut all, mut after) = (Vec::new(), String::new());
        for _ in 0..PAGES {
            // that also says who it is
            self.opener()?;
            let to = format!("{}{}", self.at[1], twitch::follows(&self.who, &after));
            let page = self.theirs(w!("GET"), &to, None)?;
            let page = page.and_then(|p| twitch::read(&p));
            let (some, more) = page.ok_or(End::Away(self.away()))?;
            all.extend(some);
            after = more;
            if after.is_empty() {
                break;
            }
        }
        Ok(all)
    }

    fn twitch(&mut self) -> End {
        loop {
            let all = match self.live() {
                Ok(all) => all,
                Err(end) => return end,
            };
            if !self.opened
                && let Err(end) = self.open()
            {
                return end;
            }
            let mut words = self.lately.news(&all, now());
            words.push(twitch::card(&all));
            self.says(words);
            if !self.rope.rest(EVERY) {
                return End::Away(self.away());
            }
        }
    }

    fn home(&mut self) -> End {
        const AWAY: &str = "There’s no way to Home Assistant right now";
        const LOST: &str = "Home Assistant doesn’t know the island any more. Connect it again";
        let lines: Vec<_> = self.key.lines().map(String::from).collect();
        let [site, client, token] = &lines[..] else { return End::Lost(LOST) };
        let form = home::with_token(client, token);
        let access = match ask(&format!("{site}/auth/token"), FORM, Some(&form), MOST, |_| {}) {
            Ok((200, page)) => keys(&page).map(|k| k.access),
            Ok((400, page)) if page.windows(13).any(|w| w == b"invalid_grant") => {
                return End::Lost(LOST);
            }
            _ => None,
        };
        let Some(access) = access else { return End::Away(AWAY) };
        let socket = format!("{}/api/websocket", site.replacen("http", "ws", 1));
        let Ok(socket) = self.socket(&socket) else { return End::Away(AWAY) };
        let mut talk = Talk::new(site, &access);
        while let Ok(text) = socket.hear() {
            let heard = talk.hear(&text);
            if heard.refused {
                break;
            }
            if heard.open
                && let Err(end) = self.open()
            {
                return end;
            }
            heard.answers.iter().for_each(|a| _ = socket.send(a));
            self.says(heard.words);
        }
        End::Away(AWAY)
    }

    fn gitlab(&mut self) -> End {
        const AWAY: &str = "There’s no way to GitLab right now";
        const LOST: &str = "GitLab doesn’t take that token. Make another one";
        let Some(token) = Token::read(&self.key) else { return End::Lost(LOST) };
        loop {
            let all = match ask(&token.page(), &token.header(), None, MOST, |_| {}) {
                Ok((200, page)) => gitlab::read(&page),
                Ok((401, _)) => return End::Lost(LOST),
                // later on that may only be for a while
                Ok((403, _)) if self.new => return End::Lost(LOST),
                _ => None,
            };
            let Some(all) = all else { return End::Away(AWAY) };
            if !self.opened
                && let Err(end) = self.open()
            {
                return end;
            }
            let words = gitlab::news(all, &mut self.seen);
            self.says(words);
            if !self.rope.rest(EVERY) {
                return End::Away(AWAY);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::os::windows::fs::OpenOptionsExt;
    use std::time::Instant;

    use super::*;

    /// A server with as much of the protocol as one visitor needs.
    struct Other(TcpStream);

    impl Other {
        fn greet(door: &TcpListener) -> (Self, String) {
            use windows::Win32::Security::Cryptography::{BCRYPT_SHA1_ALG_HANDLE, BCryptHash};
            let (mut s, _) = door.accept().unwrap();
            let mut said = Vec::new();
            while !said.ends_with(b"\r\n\r\n") {
                let mut b = [0];
                // whoever only knocks leaves again
                if s.read(&mut b).unwrap_or(0) == 0 {
                    return Self::greet(door);
                }
                said.push(b[0]);
            }
            let said = String::from_utf8(said).unwrap();
            let key = said.lines().find_map(|l| l.strip_prefix("Sec-WebSocket-Key: ")).unwrap();
            let all = format!("{}258EAFA5-E914-47DA-95CA-C5AB0DC85B11", key.trim());
            let mut hash = [0; 20];
            unsafe { BCryptHash(BCRYPT_SHA1_ALG_HANDLE, None, all.as_bytes(), &mut hash) }.unwrap();
            let sign = base64(&hash).replace('-', "+").replace('_', "/");
            write!(s, "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {sign}=\r\n\r\n").unwrap();
            (Self(s), said)
        }

        fn say(&mut self, text: &str) {
            let n = text.len();
            let mut head = vec![0x81];
            match n {
                0..126 => head.push(n as u8),
                126..65_536 => {
                    head.push(126);
                    head.extend((n as u16).to_be_bytes());
                }
                _ => {
                    head.push(127);
                    head.extend((n as u64).to_be_bytes());
                }
            }
            self.0.write_all(&[&head, text.as_bytes()].concat()).unwrap();
        }

        /// The next message, or `None` once the island says goodbye.
        fn hear(&mut self) -> Option<String> {
            loop {
                let mut head = [0; 2];
                self.0.read_exact(&mut head).ok()?;
                let mut n = u64::from(head[1] & 127);
                if n == 126 {
                    let mut more = [0; 2];
                    self.0.read_exact(&mut more).ok()?;
                    n = u16::from_be_bytes(more).into();
                }
                let mut mask = [0; 4];
                self.0.read_exact(&mut mask).ok()?;
                let mut all = vec![0; n as usize];
                self.0.read_exact(&mut all).ok()?;
                all.iter_mut().enumerate().for_each(|(i, b)| *b ^= mask[i % 4]);
                match head[0] & 15 {
                    1 => return String::from_utf8(all).ok(),
                    8 => {
                        let _ = self.0.write_all(&[0x88, 0]);
                        return None;
                    }
                    _ => {}
                }
            }
        }
    }

    fn line(feed: Feed, name: &str) -> Line {
        let file = env::temp_dir().join(format!("island-{name}-{}.key", std::process::id()));
        let _ = fs::remove_file(&file);
        Line::new(feed, HWND::default(), file)
    }

    fn words(line: &Line) -> Vec<Word> {
        match line.news.recv_timeout(Duration::from_secs(10)).unwrap() {
            News::Words(w) => w,
            News::Link(l) => panic!("{l:?}"),
        }
    }

    fn link(line: &Line) -> Link {
        match line.news.recv_timeout(Duration::from_secs(20)).unwrap() {
            News::Link(l) => l,
            News::Words(w) => panic!("{w:?}"),
        }
    }

    #[test]
    fn listens_to_a_topic_and_comes_back() {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = door.local_addr().unwrap();
        let message = |id: &str, text: &str| {
            format!(r#"{{"id":"{id}","event":"message","topic":"door","message":"{text}"}}"#)
        };
        // longer than what's read at once
        let long = "x".repeat(70_000);
        let (first, second, third) =
            (message("a1", "Rang"), message("a2", &long), message("a3", "Left"));
        let other = thread::spawn(move || {
            let (mut o, asked) = Other::greet(&door);
            assert!(asked.starts_with("GET /door/ws HTTP"), "{asked}");
            [r#"{"event":"open"}"#, &first, &second].iter().for_each(|t| o.say(t));
            // it's gone without a word
            drop(o);
            let (mut o, asked) = Other::greet(&door);
            assert!(asked.starts_with("GET /door/ws?since=a2 HTTP"), "{asked}");
            o.say(&third);
            assert_eq!(o.hear(), None);
        });
        let mut line = line(Feed::Ntfy, "ntfy");
        line.link(format!("http://{at}/door"));
        assert_eq!(link(&line), Link::On);
        let note = |w: Vec<Word>| match &w[..] {
            [Word::Note(n)] => n.words.clone(),
            _ => panic!("{w:?}"),
        };
        assert_eq!(note(words(&line)), "door · Rang");
        assert!(note(words(&line)).ends_with("x…"));
        assert_eq!(note(words(&line)), "door · Left");
        // only this account can read the key
        let locked = fs::read(&line.file).unwrap();
        assert!(!String::from_utf8_lossy(&locked).contains("door"));
        assert_eq!(kept(&line.file).unwrap(), Some(format!("http://{at}/door")));
        line.unlink();
        other.join().unwrap();
        assert!(!line.file.exists() && line.link == Link::Off);
    }

    #[test]
    fn talks_to_obs() {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = door.local_addr().unwrap().port();
        let other = thread::spawn(move || {
            let (mut o, _) = Other::greet(&door);
            o.say(r#"{"op":0,"d":{"rpcVersion":1,"authentication":{"challenge":"c","salt":"s"}}}"#);
            let proof = |w: &str| {
                base64(&sha256(w.as_bytes()).unwrap()).replace('-', "+").replace('_', "/") + "="
            };
            let proof = proof(&(proof("secrets") + "c"));
            assert!(o.hear().unwrap().contains(&proof));
            o.say(r#"{"op":2,"d":{"negotiatedRpcVersion":1}}"#);
            assert!(o.hear().unwrap().contains("GetRecordStatus"));
            assert!(o.hear().unwrap().contains("GetStreamStatus"));
            o.say(r#"{"op":7,"d":{"requestType":"GetRecordStatus","requestStatus":{"result":true},"responseData":{"outputActive":true,"outputPaused":false,"outputDuration":5000}}}"#);
        });
        let config =
            format!(r#"{{"server_enabled":true,"server_port":{port},"server_password":"secret"}}"#);
        let mut line = line(Feed::Obs, "obs");
        let mut desk = line.desk(String::new(), true);
        let desk = thread::spawn(move || {
            let end = desk.obs_at(&Door::read(config.as_bytes()).unwrap());
            assert!(matches!(end, End::Away(_)) && desk.opened);
        });
        assert_eq!(link(&line), Link::On);
        assert!(matches!(words(&line)[..], [Word::Goes { ago, .. }] if ago == 5.0));
        other.join().unwrap();
        desk.join().unwrap();
        line.unlink();
    }

    /// Reads a request with all that's in it, and answers.
    fn serve(door: &TcpListener, number: &str, page: &str) -> String {
        let (mut s, _) = door.accept().unwrap();
        let (mut said, mut b) = (Vec::new(), [0]);
        let long = loop {
            s.read_exact(&mut b).unwrap();
            said.push(b[0]);
            if said.ends_with(b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&said).to_lowercase();
                let long = head.lines().find_map(|l| l.strip_prefix("content-length: "));
                break long.map_or(0, |l| l.trim().parse().unwrap());
            }
        };
        let mut form = vec![0; long];
        s.read_exact(&mut form).unwrap();
        said.extend(form);
        let n = page.len();
        write!(s, "HTTP/1.1 {number}\r\nContent-Length: {n}\r\nConnection: close\r\n\r\n{page}")
            .unwrap();
        String::from_utf8(said).unwrap()
    }

    #[test]
    fn signs_in_at_home_and_listens() {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = door.local_addr().unwrap();
        let other = thread::spawn(move || {
            let asked = serve(&door, "200 OK", r#"{"providers":[{"type":"homeassistant"}]}"#);
            assert!(asked.starts_with("GET /auth/providers "), "{asked}");
            let keys = r#"{"access_token":"short","refresh_token":"long","expires_in":1800}"#;
            let asked = serve(&door, "200 OK", keys);
            assert!(asked.contains("grant_type=authorization_code&code=abc&client_id=http%3A"));
            let asked = serve(&door, "200 OK", keys);
            assert!(
                asked.contains("grant_type=refresh_token&refresh_token=long&client_id=http%3A")
            );
            let (mut o, asked) = Other::greet(&door);
            assert!(asked.starts_with("GET /api/websocket "), "{asked}");
            o.say(r#"{"type":"auth_required"}"#);
            assert!(o.hear().unwrap().contains(r#""access_token":"short""#));
            o.say(r#"{"type":"auth_ok"}"#);
            let asks: Vec<_> = (0..3).map(|_| o.hear().unwrap()).collect();
            assert!(asks[0].contains("persistent_notification/subscribe"), "{asks:?}");
            o.say(r#"{"id":3,"type":"result","success":true,"result":[{"entity_id":"lock.a","labels":["island"],"disabled_by":null}]}"#);
            assert!(o.hear().unwrap().contains(r#""entity_ids":["lock.a"]"#));
            o.say(r#"{"id":4,"type":"event","event":{"a":{"lock.a":{"s":"locked","a":{"friendly_name":"Front door"}}}}}"#);
            assert_eq!(o.hear(), None);
            // whoever lets go of it takes the key back there as well
            let asked = serve(&door, "200 OK", "");
            assert!(asked.starts_with("POST /auth/revoke ") && asked.ends_with("token=long"));
        });
        let mut line = line(Feed::Home, "home");
        let mut desk = line.desk(String::new(), true);
        // someone who says yes in the browser
        let browser = |page: &str| {
            let of = |name: &str| {
                let all = page.split('?').nth(1).unwrap().split('&');
                all.into_iter().find_map(|p| p.strip_prefix(name)).unwrap().to_owned()
            };
            let back = of("redirect_uri=").replace("%3A", ":").replace("%2F", "/");
            let state = of("state=");
            thread::spawn(move || {
                ask(&format!("{back}?code=abc&state={state}"), "", None, MOST, |_| {})
            });
        };
        let none = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap().local_addr().unwrap();
        let sites = [format!("http://{none}"), format!("http://{at}")];
        desk.enter(&sites, island::music::song::PEACH, &browser).unwrap();
        thread::spawn(move || desk.run());
        assert_eq!(link(&line), Link::On);
        let card = words(&line);
        assert!(matches!(&card[..], [Word::Card(l, _)] if l[0].name == "Front door"), "{card:?}");
        line.unlink();
        other.join().unwrap();
        assert!(!line.file.exists());
    }

    #[test]
    fn shows_outlook_and_ticks_off_tasks() {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = format!("http://{}", door.local_addr().unwrap());
        let (site, done) = (at.clone(), Arc::new(AtomicBool::new(false)));
        let ticked = done.clone();
        let other = thread::spawn(move || {
            let keys = |n: u8| {
                format!(r#"{{"access_token":"short","refresh_token":"long{n}","expires_in":3600}}"#)
            };
            let day = |id: &str, day: &str| {
                format!(
                    r#"{{"id":"{id}","subject":"{id}","isAllDay":true,"start":{{"dateTime":"{day}T00:00:00"}},"end":{{"dateTime":"{day}T00:00:00"}}}}"#
                )
            };
            let asked = serve(&door, "200 OK", &keys(1));
            assert!(asked.starts_with("POST /token ") && asked.contains("&code=M.C5_a%21b&"));
            let look = |first: bool| {
                let asked = serve(&door, "200 OK", r#"{"value":[{"id":"c="}]}"#);
                assert!(asked.starts_with("GET /calendars?"), "{asked}");
                assert!(asked.contains("Authorization: Bearer short\r\n"), "{asked}");
                // what's over is only asked for once, and has two pages here
                if first {
                    let next = format!(
                        r#"{{"value":[{}],"@odata.nextLink":"{site}/second"}}"#,
                        day("Old", "2025-03-01")
                    );
                    let asked = serve(&door, "200 OK", &next);
                    assert!(asked.starts_with("GET /calendars/c%3D/calendarView?start"), "{asked}");
                    let page = format!(r#"{{"value":[{}]}}"#, day("Older", "2025-02-01"));
                    assert!(serve(&door, "200 OK", &page).starts_with("GET /second "));
                }
                let page = format!(r#"{{"value":[{}]}}"#, day("Lunch", "2027-01-03"));
                serve(&door, "200 OK", &page);
                serve(&door, "200 OK", r#"{"value":[{"id":"l"}]}"#);
                let task = r#"{"id":"t","title":"Buy milk","status":"notStarted"}"#;
                let task = if first { task } else { "" };
                let asked = serve(&door, "200 OK", &format!(r#"{{"value":[{task}]}}"#));
                assert!(asked.starts_with("GET /todo/lists/l/tasks?"), "{asked}");
            };
            look(true);
            let asked = serve(&door, "200 OK", "{}");
            assert!(asked.starts_with("PATCH /todo/lists/l/tasks/t "), "{asked}");
            assert!(asked.ends_with(r#"{"status":"completed"}"#), "{asked}");
            ticked.store(true, Relaxed);
            look(false);
        });
        let mut line = line(Feed::Microsoft, "microsoft");
        let mut desk = line.desk(String::new(), true);
        desk.at = [at.clone(), at];
        let browser = |page: &str| {
            let of = |name: &str| {
                let all = page.split('?').nth(1).unwrap().split('&');
                all.into_iter().find_map(|p| p.strip_prefix(name)).unwrap().to_owned()
            };
            let back = of("redirect_uri=").replace("%3A", ":").replace("%2F", "/");
            let state = of("state=");
            thread::spawn(move || {
                ask(&format!("{back}/?code=M.C5_a!b&state={state}"), "", None, MOST, |_| {})
            });
        };
        desk.enter(&[], island::music::song::PEACH, &browser).unwrap();
        thread::spawn(move || desk.run());
        assert_eq!(link(&line), Link::On);
        assert_eq!(kept(&line.file).unwrap().as_deref(), Some("long1"));
        let heard = words(&line);
        let [Word::Days(days), Word::Tasks(tasks)] = &heard[..] else { panic!("{heard:?}") };
        let titles: Vec<_> = days.iter().map(|d| d.meeting.title.as_str()).collect();
        assert_eq!((titles, tasks.len()), (vec!["Old", "Older", "Lunch"], 1));
        // it's told right away, and not in five minutes
        line.tick(tasks[0].there.id.clone(), true);
        let heard = words(&line);
        let [Word::Days(days), Word::Tasks(tasks)] = &heard[..] else { panic!("{heard:?}") };
        assert!(done.load(Relaxed) && days.len() == 3 && tasks.is_empty());
        line.unlink();
        other.join().unwrap();
        assert!(!line.file.exists());
    }

    #[test]
    fn swaps_the_key_and_forgets_one_that_is_no_good() {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = format!("http://{}", door.local_addr().unwrap());
        let other = thread::spawn(move || {
            let keys = r#"{"access_token":"short","refresh_token":"next","expires_in":3600}"#;
            assert!(serve(&door, "200 OK", keys).contains("refresh_token=first&"));
            // it was let go of over there
            serve(&door, "401 Unauthorized", "{}");
            let gone = r#"{"error":"invalid_grant"}"#;
            assert!(serve(&door, "400 Bad Request", gone).contains("refresh_token=next&"));
        });
        let mut line = line(Feed::Microsoft, "swaps");
        assert!(keep_key(&line.file, b"first"));
        let mut desk = line.desk("first".into(), false);
        desk.at = [at.clone(), at];
        thread::spawn(move || desk.run());
        assert!(matches!(link(&line), Link::No(_)));
        other.join().unwrap();
        assert!(!line.file.exists());
        // nothing comes back once someone let go of it
        let desk = line.desk("late".into(), false);
        line.unlink();
        assert!(!desk.keep() && !line.file.exists());
    }

    #[test]
    fn knows_who_is_live_at_twitch() {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = format!("http://{}", door.local_addr().unwrap());
        let (opened, page) = channel();
        let other = thread::spawn(move || {
            let code = r#"{"device_code":"secret","user_code":"ABCDEFGH","interval":1,"expires_in":60,"verification_uri":"https://www.twitch.tv/activate?device-code=ABCDEFGH"}"#;
            assert!(serve(&door, "200 OK", code).starts_with("POST /device "));
            let waits = r#"{"status":400,"message":"authorization_pending"}"#;
            serve(&door, "400 Bad Request", waits);
            let keys = |n: u8| {
                format!(
                    r#"{{"access_token":"short{n}","refresh_token":"long{n}","expires_in":14000,"scope":["user:read:follows"]}}"#
                )
            };
            let asked = serve(&door, "200 OK", &keys(1));
            assert!(asked.contains("&device_code=secret&"), "{asked}");
            let whose = |n: u8| {
                let asked = serve(&door, "200 OK", r#"{"user_id":"4711","expires_in":14000}"#);
                assert!(asked.starts_with("GET /validate "), "{asked}");
                assert!(asked.contains(&format!("Authorization: OAuth short{n}\r\n")), "{asked}");
            };
            whose(1);
            // the key was no good any more, so it gets the next one
            serve(&door, "401 Unauthorized", "{}");
            let asked = serve(&door, "200 OK", &keys(2));
            assert!(asked.contains("grant_type=refresh_token&refresh_token=long1&"), "{asked}");
            whose(2);
            let one = |login: &str, more: &str| {
                format!(
                    r#"{{"data":[{{"user_login":"{login}","user_name":"{login}","game_name":"Chess","started_at":"2027-01-01T10:00:00Z"}}],"pagination":{{{more}}}}}"#
                )
            };
            let asked = serve(&door, "200 OK", &one("harbour", r#""cursor":"next""#));
            assert!(asked.starts_with("GET /streams/followed?user_id=4711&"), "{asked}");
            assert!(asked.contains(&format!("Client-Id: {}\r\n", twitch::CLIENT)), "{asked}");
            assert!(serve(&door, "200 OK", &one("quay", "")).contains("&after=next "));
            // let go of at Twitch
            serve(&door, "400 Bad Request", r#"{"status":400,"message":"Invalid refresh token"}"#);
        });
        let mut line = line(Feed::Twitch, "twitch");
        let mut desk = line.desk(String::new(), true);
        desk.at = [at.clone(), at.clone()];
        desk.enter(&[], island::music::song::PEACH, &|p| opened.send(p.to_owned()).unwrap())
            .unwrap();
        assert!(page.recv().unwrap().starts_with("https://www.twitch.tv/activate?"));
        thread::spawn(move || desk.run());
        assert_eq!(link(&line), Link::On);
        assert_eq!(kept(&line.file).unwrap().as_deref(), Some("long2"));
        let heard = words(&line);
        // nobody is new at the first look
        let [Word::Card(lines, _)] = &heard[..] else { panic!("{heard:?}") };
        let names: Vec<_> = lines.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, ["harbour", "quay"]);
        let mut desk = line.desk("long2".into(), false);
        desk.at = [at.clone(), at];
        thread::spawn(move || desk.run());
        assert!(matches!(link(&line), Link::No("Twitch wants you to sign in again")));
        other.join().unwrap();
        assert!(!line.file.exists());
    }

    #[test]
    fn asks_gitlab_until_it_says_no() {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = door.local_addr().unwrap();
        let other = thread::spawn(move || {
            let asked = serve(&door, "200 OK", "[]");
            assert!(asked.starts_with("GET /api/v4/todos?state=pending"), "{asked}");
            assert!(asked.contains("PRIVATE-TOKEN: glpat-example-example\r\n"), "{asked}");
            serve(&door, "401 Unauthorized", "{}");
        });
        let mut line = line(Feed::GitLab, "gitlab");
        let token = format!("http://{at} glpat-example-example");
        line.link(token);
        assert_eq!(link(&line), Link::On);
        assert!(line.file.exists());
        line.hang_up();
        // the next time it isn't good any more
        line.listen();
        assert!(matches!(link(&line), Link::No(_)));
        assert!(!line.file.exists());
        other.join().unwrap();
    }

    #[test]
    fn says_why_it_did_not_work() {
        // nobody listens there
        let port =
            TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap().local_addr().unwrap().port();
        let mut line = line(Feed::Ntfy, "none");
        line.link(format!("http://127.0.0.1:{port}/door"));
        assert!(matches!(link(&line), Link::No(_)));
        assert!(!line.file.exists());
    }

    /// Needs the internet: cargo test --profile checks reaches_ntfy -- --ignored
    #[test]
    #[ignore]
    fn reaches_ntfy() {
        let mut line = line(Feed::Ntfy, "real");
        line.link(format!("ntfy.sh/{}", base64(&random::<16>().unwrap())));
        assert_eq!(link(&line), Link::On);
        line.unlink();
    }

    #[test]
    fn keeps_a_key_that_is_only_held() {
        let mut line = line(Feed::Ntfy, "held");
        assert!(keep_key(&line.file, b"http://127.0.0.1:1/door"));
        let held = fs::File::options().read(true).share_mode(0).open(&line.file).unwrap();
        line.listen();
        assert!(line.news.recv_timeout(Duration::from_millis(600)).is_err());
        line.hang_up();
        drop(held);
        assert!(line.file.exists());
        // one from another PC is no good
        fs::write(&line.file, "something else").unwrap();
        line.listen();
        assert!(matches!(link(&line), Link::No(_)));
        line.unlink();
    }

    #[test]
    fn stops_right_away() {
        let rope = Arc::new(Rope::default());
        let other = rope.clone();
        let since = Instant::now();
        let waits = thread::spawn(move || other.rest(Duration::from_secs(60)));
        thread::sleep(Duration::from_millis(50));
        rope.cut();
        assert!(!waits.join().unwrap() && since.elapsed() < Duration::from_secs(5));
        assert!(!rope.rest(Duration::from_secs(60)));
    }

    /// How long the processor was busy with this so far, in milliseconds.
    fn busy() -> u64 {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
        let mut t = [FILETIME::default(); 4];
        let [a, b, c, d] = &mut t;
        unsafe { GetProcessTimes(GetCurrentProcess(), a, b, c, d) }.unwrap();
        let ms = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) / 10_000;
        ms(t[2]) + ms(t[3])
    }

    /// What a look at a full calendar costs, which it has every five minutes:
    /// cargo test --profile checks looks_cost -- --ignored --nocapture
    #[test]
    #[ignore]
    fn looks_cost_little() {
        const MANY: u64 = 200;
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = format!("http://{}", door.local_addr().unwrap());
        let of = |n: usize, one: &str| format!(r#"{{"value":[{}]}}"#, vec![one; n].join(","));
        let day = r#"{"id":"e","subject":"Lunch with everyone","isAllDay":false,"bodyPreview":"Bring something","start":{"dateTime":"2027-01-03T12:00:00.0000000"},"end":{"dateTime":"2027-01-03T13:00:00.0000000"}}"#;
        let task = r#"{"id":"t","title":"Buy milk","status":"notStarted"}"#;
        let (ids, days, tasks) = (of(1, r#"{"id":"c"}"#), of(500, day), of(100, task));
        let other = thread::spawn(move || {
            serve(&door, "200 OK", &ids);
            serve(&door, "200 OK", &days);
            for i in 0..=MANY {
                if i > 0 {
                    serve(&door, "200 OK", &ids);
                }
                for page in [&days, &ids, &tasks] {
                    serve(&door, "200 OK", page);
                }
            }
        });
        let mut line = line(Feed::Microsoft, "costs");
        let mut desk = line.desk(String::new(), false);
        desk.at = [at.clone(), at];
        desk.access = Some(("short".into(), Instant::now() + Duration::from_secs(600)));
        desk.look().ok().unwrap();
        let from = busy();
        for _ in 0..MANY {
            let Ok(words) = desk.look() else { panic!("no answer") };
            assert!(
                matches!(&words[..], [Word::Days(d), Word::Tasks(t)] if d.len() == 1000 && t.len() == 100)
            );
        }
        println!("{} ms of the processor for {MANY} looks", busy() - from);
        line.unlink();
        other.join().unwrap();
    }

    /// What it costs to have lines open that are silent, and that silence isn't the end:
    /// cargo test --profile checks costs_nothing -- --ignored --nocapture
    #[test]
    #[ignore]
    fn costs_nothing_while_it_is_quiet() {
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let at = door.local_addr().unwrap();
        let other = thread::spawn(move || {
            let mut all: Vec<_> = (0..3).map(|_| Other::greet(&door).0).collect();
            thread::sleep(Duration::from_secs(50));
            all.iter_mut().for_each(|o| o.say(r#"{"id":"a1","event":"message","message":"Rang"}"#));
            thread::sleep(Duration::from_secs(2));
        });
        let mut lines: Vec<_> = (0..3).map(|i| line(Feed::Ntfy, &format!("quiet{i}"))).collect();
        for l in &mut lines {
            l.link(format!("http://{at}/door"));
            assert_eq!(link(l), Link::On);
        }
        // one that looks for an OBS that isn't open
        let mut obs = line(Feed::Obs, "quiet-obs");
        let mut desk = obs.desk(String::new(), false);
        let none =
            TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap().local_addr().unwrap().port();
        let config = format!(r#"{{"server_enabled":true,"server_port":{none}}}"#);
        let rope = desk.rope.clone();
        let looks = thread::spawn(move || {
            let door = Door::read(config.as_bytes()).unwrap();
            while rope.rest(LOOKS) {
                desk.obs_at(&door);
            }
        });
        let (from, since) = (busy(), Instant::now());
        thread::sleep(Duration::from_secs(45));
        println!("{} ms of the processor in {:?}", busy() - from, since.elapsed());
        for l in &mut lines {
            assert!(matches!(l.news.recv_timeout(Duration::from_secs(10)), Ok(News::Words(_))));
            l.unlink();
        }
        obs.unlink();
        looks.join().unwrap();
        other.join().unwrap();
    }
}
