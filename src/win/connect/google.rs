//! Connects Google Calendar, gets what's in it, and changes it there.

use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};
use std::{fs, io, thread};

use island::connect::google::*;
use island::connect::welcome::App;
use island::day::remind::Plan;
use island::music::next::{base64, keys};
use island::music::song::Colour;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{PCWSTR, w};

use crate::win::day::calendars::{AHEAD, BACK, now, offset};
use crate::win::draw::window::CALENDAR_MESSAGE;
use crate::win::music::next::{Link, SAID_NO, Visitor, hear_browser};
use crate::win::pc::others;
use crate::win::program::lock::random;
use crate::win::program::store::{keep_key, take_key};
use crate::win::program::update::{ask, ask_to, sha256};

const MOST: usize = 24 << 20;
const EVERY: Duration = Duration::from_secs(5 * 60);
/// Until something new is sent once more.
const AGAIN: Duration = Duration::from_secs(3);
/// Nobody has more pages of events than this.
const PAGES: usize = 4;
/// What's long over hardly ever changes, so it's only asked for now and then.
const LONG_AGO: i64 = 3 * 365 * 86_400;
const DAILY: Duration = Duration::from_secs(24 * 3600);

const AWAY: &str = "There’s no way to Google right now";
const REFUSED: &str = "Google turned that down";
const UNTICKED: &str = "Tick the box for your calendar on Google’s page";
const EXPIRED: &str = "Google wants you to sign in again";
const GONE: &str = "It isn’t in your calendar any more";

enum Ask {
    Look,
    Code {
        code: String,
        verifier: String,
        back: String,
        visitor: Visitor,
    },
    Add(Plan),
    /// Which one, how it was and how it is now.
    Change(String, Box<[Plan; 2]>),
    Delete(String),
    /// With the key there was, as its file may be gone by then.
    Unlink(Option<String>),
}

pub enum News {
    Link(Link),
    Listed(Listed),
    /// Something new couldn't be added there, and why.
    Lost(Plan, &'static str),
    /// Something couldn't be changed.
    Not(&'static str),
}

pub struct Google {
    ask: Sender<Ask>,
    tell: Sender<News>,
    pub news: Receiver<News>,
    pub link: Link,
    /// What's in the calendar, as of the last time.
    pub listed: Listed,
    stop: Arc<AtomicBool>,
    window: isize,
    file: PathBuf,
}

/// The key, if there's one Windows can open.
fn kept(file: &Path) -> io::Result<Option<String>> {
    Ok(take_key(file)?.and_then(|k| String::from_utf8(k).ok()))
}

fn wake(window: isize) {
    let window = HWND(window as *mut _);
    let _ = unsafe { PostMessageW(Some(window), CALENDAR_MESSAGE, WPARAM(0), LPARAM(0)) };
}

impl Google {
    /// The window gets a `CALENDAR_MESSAGE` with each answer. `file` holds the key.
    pub fn new(window: HWND, file: PathBuf) -> Self {
        let (ask, asked) = channel();
        let (tell, news) = channel();
        let window = window.0 as isize;
        let link = if file.exists() { Link::On } else { Link::Off };
        let (to, own) = (tell.clone(), file.clone());
        thread::spawn(move || {
            let mut desk = Desk { file, ..Desk::default() };
            loop {
                let what = match desk.file.exists() {
                    false => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
                    true => asked.recv_timeout(EVERY),
                };
                // it may have been something from back then
                if matches!(what, Ok(Ask::Add(_) | Ask::Change(..) | Ask::Delete(_))) {
                    desk.past = None;
                }
                let mut all = match what {
                    Ok(Ask::Code { code, verifier, back, visitor }) => {
                        let link = desk.sign_in(&code, &verifier, &back);
                        match link {
                            Link::No(why) => visitor.no(why),
                            _ => visitor.yes(App::Google),
                        }
                        vec![News::Link(link)]
                    }
                    Ok(Ask::Unlink(kept)) => {
                        desk.sign_out(kept);
                        vec![News::Link(Link::Off)]
                    }
                    Ok(Ask::Add(p)) => match desk.add(&p) {
                        Ok(_) => vec![],
                        Err(why) => vec![News::Lost(p, why)],
                    },
                    Ok(Ask::Change(id, both)) => {
                        desk.change(&id, &both).err().map(News::Not).into_iter().collect()
                    }
                    Ok(Ask::Delete(id)) => {
                        let gone = desk.call(w!("DELETE"), &one(&id), None);
                        gone.err().map(News::Not).into_iter().collect()
                    }
                    Ok(Ask::Look) | Err(RecvTimeoutError::Timeout) => vec![],
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                // what's there now, also after something changed
                all.extend(desk.list().ok().map(News::Listed));
                all.extend(desk.lost.take().map(|why| News::Link(Link::No(why))));
                if all.into_iter().any(|n| to.send(n).is_err()) {
                    return;
                }
                wake(window);
            }
        });
        let (listed, stop) = (Listed::default(), Arc::default());
        let new = Self { ask, tell, news, link, listed, stop, window, file: own };
        if link == Link::On {
            new.send(Ask::Look);
        }
        new
    }

    fn send(&self, what: Ask) {
        let _ = self.ask.send(what);
    }

    pub fn event(&self, id: &str) -> Option<&Event> {
        self.listed.events.iter().find(|e| e.meeting.id == id)
    }

    pub fn add(&self, p: Plan) {
        self.send(Ask::Add(p));
    }

    pub fn change(&self, id: String, was: Plan, now: Plan) {
        self.send(Ask::Change(id, Box::new([was, now])));
    }

    pub fn delete(&self, id: String) {
        self.send(Ask::Delete(id));
    }

    pub fn unlink(&mut self) {
        self.stop.store(true, Relaxed);
        (self.link, self.listed) = (Link::Off, Listed::default());
        self.send(Ask::Unlink(kept(&self.file).ok().flatten()));
    }

    /// Asks in the browser whether the island may see the calendar. `tint` is for the page
    /// that says how it went.
    pub fn link(&mut self, tint: Colour) {
        self.stop.store(true, Relaxed);
        let (Some(verifier), Some(state)) = (random::<48>(), random::<16>()) else { return };
        let (verifier, state) = (base64(&verifier), base64(&state));
        let Some(hash) = sha256(verifier.as_bytes()) else { return };
        let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok();
        let door = door.filter(|d| d.set_nonblocking(true).is_ok());
        let Some((door, at)) = door.and_then(|d| d.local_addr().ok().map(|a| (d, a))) else {
            self.link = Link::No("Something else on this PC is in the way. Try again later");
            return;
        };
        let back = format!("http://{at}/island");
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = stop.clone();
        self.link = Link::Waits;
        others::open(&asks(&base64(&hash), &state, &back));
        let (ask, tell, window) = (self.ask.clone(), self.tell.clone(), self.window);
        thread::spawn(move || {
            let why = match hear_browser(&door, &state, &stop, tint) {
                Some(Ok((code, visitor))) => {
                    let _ = ask.send(Ask::Code { code, verifier, back, visitor });
                    return;
                }
                Some(Err(())) => SAID_NO,
                None if stop.load(Relaxed) => return,
                None => "Nobody said yes in the browser",
            };
            let _ = tell.send(News::Link(Link::No(why)));
            wake(window);
        });
    }
}

/// Everything that was over when it was asked for.
#[derive(Default)]
pub(in crate::win) struct Past {
    at: Option<Instant>,
    /// What came after that is asked for each time.
    until: i64,
    calendars: Vec<String>,
    events: Vec<Event>,
}

impl Past {
    /// Gets it with `look` if it's old or from other calendars, and says where it ends.
    pub(in crate::win) fn renew<E>(
        &mut self,
        calendars: &[String],
        look: impl FnOnce(i64, i64) -> Result<Vec<Event>, E>,
    ) -> Result<i64, E> {
        if self.at.is_none_or(|at| at.elapsed() > DAILY) || self.calendars != calendars {
            let until = now() - BACK;
            let events = look(now() - LONG_AGO, until)?;
            *self = Self { at: Some(Instant::now()), until, calendars: calendars.into(), events };
        }
        Ok(self.until)
    }

    /// The same with what came after it.
    pub(in crate::win) fn and(&self, events: Vec<Event>) -> Vec<Event> {
        self.events.iter().cloned().chain(events).collect()
    }
}

#[derive(Default)]
struct Desk {
    file: PathBuf,
    /// What opens the calendar, and until when.
    access: Option<(String, Instant)>,
    zone: String,
    /// Why there's no way to it any more.
    lost: Option<&'static str>,
    /// The key is good for the other calendars as well.
    others: bool,
    past: Option<Past>,
}

impl Desk {
    /// The keys for that form, as Google sent them.
    fn exchange(&mut self, form: &str) -> Result<Vec<u8>, &'static str> {
        let kind = "Content-Type: application/x-www-form-urlencoded";
        let (said, page) = ask(TOKENS, kind, Some(form), MOST, |_| {}).map_err(|_| AWAY)?;
        match said {
            200 => {}
            400 | 401 => return Err(EXPIRED),
            _ => return Err(AWAY),
        }
        let k = keys(&page).ok_or(REFUSED)?;
        // a minute early, so it's never too late
        let until = Instant::now() + Duration::from_secs(k.seconds.saturating_sub(60));
        self.access = Some((k.access, until));
        self.others = sees_others(&page);
        Ok(page)
    }

    fn sign_in(&mut self, code: &str, verifier: &str, back: &str) -> Link {
        let Some(secret) = SECRET else { return Link::No(REFUSED) };
        let page = match self.exchange(&with_code(code, verifier, back, secret)) {
            Ok(page) => page,
            Err(EXPIRED) => return Link::No(REFUSED),
            Err(why) => return Link::No(why),
        };
        if !may(&page) {
            self.access = None;
            return Link::No(UNTICKED);
        }
        let Some(refresh) = keys(&page).and_then(|k| k.refresh) else { return Link::No(REFUSED) };
        let kept = keep_key(&self.file, refresh.as_bytes());
        if kept { Link::On } else { Link::No("The key couldn’t be saved") }
    }

    /// Google forgets the key as well.
    fn sign_out(&mut self, before: Option<String>) {
        // it may also have signed in since
        let kept = kept(&self.file).ok().flatten().or(before);
        let _ = fs::remove_file(&self.file);
        (self.access, self.lost, self.past) = (None, None, None);
        if let Some(refresh) = kept {
            let kind = "Content-Type: application/x-www-form-urlencoded";
            let form = format!("token={}", island::music::lyrics::encoded(&refresh));
            let _ = ask(REVOKE, kind, Some(&form), MOST, |_| {});
        }
    }

    fn open(&mut self) -> Result<String, &'static str> {
        if let Some((key, _)) = self.access.as_ref().filter(|(_, until)| Instant::now() < *until) {
            return Ok(key.clone());
        }
        let Some(refresh) = kept(&self.file).map_err(|_| AWAY)? else {
            // without a file it was only disconnected meanwhile
            return Err(if self.file.exists() { self.lose() } else { EXPIRED });
        };
        // a build without it can't do anything about that, so the key stays for one that can
        let secret = SECRET.ok_or(AWAY)?;
        if let Err(why) = self.exchange(&with_token(&refresh, secret)) {
            return Err(if why == EXPIRED { self.lose() } else { why });
        }
        self.access.as_ref().map(|(key, _)| key.clone()).ok_or(REFUSED)
    }

    /// The key is no good any more.
    fn lose(&mut self) -> &'static str {
        let _ = fs::remove_file(&self.file);
        (self.access, self.lost) = (None, Some(EXPIRED));
        EXPIRED
    }

    fn call(
        &mut self,
        how: PCWSTR,
        address: &str,
        body: Option<&str>,
    ) -> Result<Vec<u8>, &'static str> {
        for _ in 0..2 {
            let key = self.open()?;
            let kind = if body.is_some() { "\r\nContent-Type: application/json" } else { "" };
            let header = format!("Authorization: Bearer {key}{kind}");
            let (said, page) =
                ask_to(how, address, &header, body, MOST, |_| {}).map_err(|_| AWAY)?;
            match said {
                200..=299 => return Ok(page),
                // only something new says its own id, and it's there already
                409 if address == EVENTS => return Ok(page),
                // somebody else took it off already
                404 | 410 => return Err(GONE),
                401 => self.access = None,
                429 | 500.. => return Err("Google is busy"),
                _ => return Err(REFUSED),
            }
        }
        Err(REFUSED)
    }

    fn list(&mut self) -> Result<Listed, &'static str> {
        if !self.file.exists() {
            return Err(EXPIRED);
        }
        self.open()?;
        let others = match self.others {
            true => ticked(&self.call(w!("GET"), CALENDARS, None)?).ok_or(REFUSED)?,
            false => Vec::new(),
        };
        let mut past = self.past.take().unwrap_or_default();
        let look = |from, to| self.events(&others, from, to).map(|l| l.events);
        let from = past.renew(&others, look)?;
        let mut all = self.events(&others, from, now() + AHEAD)?;
        all.events = past.and(all.events);
        all.only_main = !self.others;
        self.past = Some(past);
        self.zone.clone_from(&all.zone);
        Ok(all)
    }

    /// The main calendar with its name, and what's in the others.
    fn events(&mut self, others: &[String], from: i64, to: i64) -> Result<Listed, &'static str> {
        let mut all = self.pages(MAIN, from, to)?;
        for id in others {
            match self.pages(id, from, to) {
                // a change there could be for others, so that's up to Google
                Ok(l) => {
                    all.events.extend(l.events.into_iter().map(|e| Event { mine: false, ..e }))
                }
                // one that can't be read doesn't hide the rest
                Err(REFUSED | GONE) => {}
                Err(why) => return Err(why),
            }
        }
        Ok(all)
    }

    fn pages(&mut self, calendar: &str, from: i64, to: i64) -> Result<Listed, &'static str> {
        let mut all = Listed::default();
        for _ in 0..PAGES {
            let address = list(calendar, from, to, all.more.as_deref());
            let page = self.call(w!("GET"), &address, None)?;
            let mut next = read(&page, &offset).ok_or(REFUSED)?;
            let whose = std::mem::take(&mut all.whose);
            next.whose = if whose.is_empty() { next.whose } else { whose };
            next.events.splice(..0, all.events);
            all = next;
            if all.more.is_none() {
                break;
            }
        }
        Ok(all)
    }

    fn add(&mut self, p: &Plan) -> Result<Vec<u8>, &'static str> {
        // what comes back needs to know where it is
        if p.every.is_some() && self.zone.is_empty() {
            self.list()?;
        }
        let id: String =
            random::<16>().ok_or(REFUSED)?.iter().map(|b| format!("{b:02x}")).collect();
        let body = new(p, &id, &self.zone, &offset);
        let said = self.call(w!("POST"), EVENTS, Some(&body));
        if said != Err(AWAY) {
            return said;
        }
        // only the answer may have got lost, and with the same id it's never there twice
        thread::sleep(AGAIN);
        self.call(w!("POST"), EVENTS, Some(&body))
    }

    fn change(&mut self, id: &str, [was, now]: &[Plan; 2]) -> Result<(), &'static str> {
        let Some(body) = changed(was, now, &self.zone, &offset) else { return Ok(()) };
        self.call(w!("PATCH"), &one(id), Some(&body)).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use std::os::windows::fs::OpenOptionsExt;

    use super::*;

    #[test]
    fn keeps_the_key_where_only_you_can_read_it() {
        let file = std::env::temp_dir().join(format!("island-google-{}.key", std::process::id()));
        assert!(keep_key(&file, b"1//refresh"));
        assert!(!String::from_utf8_lossy(&fs::read(&file).unwrap()).contains("refresh"));
        let mut desk = Desk { file: file.clone(), ..Desk::default() };
        assert_eq!(kept(&file).unwrap().as_deref(), Some("1//refresh"));
        let soon = Instant::now() + Duration::from_secs(60);
        desk.access = Some(("open".into(), soon));
        assert_eq!(desk.open(), Ok("open".into()));
        let _ = fs::remove_file(&file);
        assert_eq!(desk.list(), Err(EXPIRED));
        assert_eq!(Google::new(HWND::default(), file).link, Link::Off);
    }

    #[test]
    fn asks_for_the_past_once_a_day() {
        let of = |ids: &[&str]| ids.iter().map(|i| i.to_string()).collect::<Vec<_>>();
        let event = |id: &str| {
            let page = format!(
                r#"{{"items":[{{"id":"{id}","start":{{"date":"2026-01-02"}},"end":{{"date":"2026-01-03"}}}}]}}"#
            );
            read(page.as_bytes(), &|_| 0).unwrap().events
        };
        let mut past = Past::default();
        assert_eq!(past.renew(&of(&["a"]), |_, _| Err("away")), Err("away"));
        let until = past.renew(&of(&["a"]), |from, to| {
            assert!(to - from > 2 * 365 * 86_400 && to < now());
            Ok::<_, ()>(event("old"))
        });
        // the rest goes on right where it ends
        let again = past.renew(&of(&["a"]), |_, _| -> Result<_, ()> { panic!("asked again") });
        assert_eq!(until, again);
        let ids = |all: Vec<Event>| all.into_iter().map(|e| e.meeting.id).collect::<Vec<_>>();
        assert_eq!(ids(past.and(event("new"))), ["old", "new"]);
        // another calendar has a past of its own
        past.renew(&of(&["a", "b"]), |_, _| Ok::<_, ()>(event("other"))).unwrap();
        assert_eq!(ids(past.and(Vec::new())), ["other"]);
    }

    #[test]
    fn says_when_the_key_is_no_good() {
        let file = std::env::temp_dir().join(format!("island-broken-{}.key", std::process::id()));
        let desk = || Desk { file: file.clone(), ..Desk::default() };
        fs::write(&file, "from another PC").unwrap();
        let mut broken = desk();
        assert_eq!((broken.list(), broken.lost), (Err(EXPIRED), Some(EXPIRED)));
        assert!(!file.exists());
        // it's only held by another program, so nothing is lost
        assert!(keep_key(&file, b"1//refresh"));
        let held = fs::File::options().read(true).share_mode(0).open(&file).unwrap();
        let mut waits = desk();
        assert_eq!((waits.list(), waits.lost), (Err(AWAY), None));
        drop(held);
        assert!(file.exists());
        let _ = fs::remove_file(&file);
    }
}
