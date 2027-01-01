//! Keeps the line to apps that tell the island something by themselves. Each has a thread of
//! its own, which sleeps until news comes, and an app that isn't connected has none.

use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;
use std::{env, fs, thread};

use island::feeds::{Feed, Word};
use island::gitlab::{self, Token};
use island::home::{self, Talk};
use island::next::{base64, keys};
use island::ntfy::{self, Topic};
use island::obs::{self, Door};
use island::song::Colour;
use island::talk::clean;
use island::welcome::App;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::lock::{lock, random};
use super::next::{Link, SAID_NO, hear_browser};
use super::socket::{Closed, Socket};
use super::update::{ask, sha256};
use super::window::FEED_MESSAGE;
use super::{crash, others};

/// More than any answer needs.
const MOST: usize = 4 << 20;
/// How often GitLab is asked, as it doesn't say anything by itself.
const EVERY: Duration = Duration::from_secs(2 * 60);
/// Until the next try, from the first one to the longest.
const SOON: Duration = Duration::from_secs(5);
const LATE: Duration = Duration::from_secs(2 * 60);
/// OBS is on this PC, so looking for it costs next to nothing.
const LOOKS: Duration = Duration::from_secs(10);
const KNOCKS: Duration = Duration::from_millis(300);

const UNSAVED: &str = "The key couldn’t be saved";

pub enum News {
    Link(Link),
    Words(Vec<Word>),
}

/// Why there's nothing to hear.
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

    /// The same after this long, or right away if not.
    fn rest(&self, long: Duration) -> bool {
        let held = self.socket.lock().unwrap_or_else(PoisonError::into_inner);
        drop(self.bell.wait_timeout_while(held, long, |_| !self.is_cut()));
        !self.is_cut()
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
        let name = kept(&file).map(|k| named(feed, &k)).unwrap_or_default();
        Self { feed, link, name, news: channel().1, file, window: window.0 as isize, rope: None }
    }

    pub fn is_open(&self) -> bool {
        self.rope.is_some()
    }

    /// Listens with the key that's there.
    pub fn listen(&mut self) {
        let Some(key) = kept(&self.file) else {
            self.link = Link::No("The key can’t be read. Connect it again");
            return;
        };
        let desk = self.desk(key, false);
        thread::spawn(move || desk.run());
    }

    /// Tries a new key, which is only kept once it works.
    pub fn link(&mut self, key: String) {
        self.link = Link::Waits;
        self.name = named(self.feed, &key);
        let desk = self.desk(key, true);
        thread::spawn(move || desk.run());
    }

    /// Signs in to Home Assistant in the browser, at the first of these where there's one.
    pub fn sign_in(&mut self, sites: Vec<String>, tint: Colour) {
        self.link = Link::Waits;
        let mut desk = self.desk(String::new(), true);
        thread::spawn(move || match desk.enter(&sites, tint, &others::open) {
            Ok(()) => desk.run(),
            Err(why) if !desk.rope.is_cut() => desk.say(News::Link(Link::No(why))),
            Err(_) => {}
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
            && let Some(key) = kept(&self.file)
        {
            thread::spawn(move || revoke(&key));
        }
        let _ = fs::remove_file(&self.file);
        (self.link, self.name) = (Link::Off, String::new());
    }

    fn desk(&mut self, key: String, new: bool) -> Desk {
        self.hang_up();
        let (tell, news) = channel();
        let rope = Arc::new(Rope::default());
        (self.news, self.rope) = (news, Some(rope.clone()));
        let (feed, file, window) = (self.feed, self.file.clone(), self.window);
        Desk { feed, file, key, new, opened: false, rope, tell, window, last: None, seen: None }
    }
}

fn kept(file: &Path) -> Option<String> {
    String::from_utf8(lock(&fs::read(file).ok()?, true)?).ok()
}

/// What someone would call the place it's connected to.
fn named(feed: Feed, key: &str) -> String {
    let bare = |site: &str| site.split("://").nth(1).unwrap_or_default().to_owned();
    let name = match feed {
        Feed::Obs => String::new(),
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
        let form = format!("token={}", island::lyrics::encoded(token));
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

    fn run(mut self) {
        let mut waits = SOON;
        loop {
            self.opened = false;
            let end = match self.feed {
                Feed::Obs => self.obs(),
                Feed::Ntfy => self.ntfy(),
                Feed::Home => self.home(),
                Feed::GitLab => self.gitlab(),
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
            let _ = self.file.parent().map(fs::create_dir_all);
            if !self.keep() {
                return Err(End::Lost(UNSAVED));
            }
            self.say(News::Link(Link::On));
        }
        Ok(())
    }

    fn keep(&self) -> bool {
        lock(self.key.as_bytes(), false).is_some_and(|all| fs::write(&self.file, all).is_ok())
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
        const ODD: &str = "Something went wrong. Try again";
        let there = |site: &&String| {
            let page = ask(&format!("{site}/auth/providers"), "", None, MOST, |_| {});
            page.is_ok_and(|(said, page)| said == 200 && page.windows(6).any(|w| w == b"\"type\""))
        };
        let site = sites.iter().find(there);
        let site = site.ok_or("There’s no Home Assistant. Copy its address, then connect")?;
        let (verifier, state) = random::<48>().zip(random::<16>()).ok_or(ODD)?;
        let (verifier, state) = (base64(&verifier), base64(&state));
        let hash = sha256(verifier.as_bytes()).ok_or(ODD)?;
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|_| ODD)?;
        door.set_nonblocking(true).map_err(|_| ODD)?;
        let client = format!("http://{}/", door.local_addr().map_err(|_| ODD)?);
        if self.rope.is_cut() {
            return Err(ODD);
        }
        open(&home::asks(site, &client, &format!("{client}island"), &base64(&hash), &state));
        let (code, visitor) = match hear_browser(&door, &state, &self.rope.over, tint) {
            Some(Ok(all)) => all,
            Some(Err(())) => return Err(SAID_NO),
            None => return Err("Nobody said yes in the browser"),
        };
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
        assert_eq!(kept(&line.file), Some(format!("http://{at}/door")));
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
        desk.enter(&sites, island::song::PEACH, &browser).unwrap();
        thread::spawn(move || desk.run());
        assert_eq!(link(&line), Link::On);
        let card = words(&line);
        assert!(matches!(&card[..], [Word::Card(l, _)] if l[0].name == "Front door"), "{card:?}");
        line.unlink();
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

    /// What it costs to have lines open that are silent, and that silence isn't the end:
    /// cargo test --profile checks costs_nothing -- --ignored --nocapture
    #[test]
    #[ignore]
    fn costs_nothing_while_it_is_quiet() {
        use windows::Win32::Foundation::FILETIME;
        use windows::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
        let busy = || {
            let mut t = [FILETIME::default(); 4];
            let [a, b, c, d] = &mut t;
            unsafe { GetProcessTimes(GetCurrentProcess(), a, b, c, d) }.unwrap();
            let ms =
                |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) / 10_000;
            ms(t[2]) + ms(t[3])
        };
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
