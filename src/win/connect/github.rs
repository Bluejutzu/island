//! Asks GitHub about the repositories someone chose, and signs in there.

use std::cell::RefCell;
use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{fs, thread};

use island::connect::change::{Act, Asks, Found, Goal};
use island::connect::github::{Answer, Door, Key, Opened, answer, opened, question, rest};
use island::music::song::{Colour, Cover};
use windows::Win32::Foundation::{E_FAIL, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Threading::{
    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST, THREAD_PRIORITY_NORMAL,
};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{Error, Result};

use super::badge;
use crate::win::desk::carry::Picture;
use crate::win::draw::images;
use crate::win::draw::window::HUB_MESSAGE;
use crate::win::music::next::Link;
use crate::win::music::stats::sized;
use crate::win::pc::others;
use crate::win::program::store::{keep_key, take_key};
use crate::win::program::update::ask;

/// The island's own app on GitHub, whose sign-in is in the browser. Its ID is no secret.
const CLIENT: &str = "Iv23liLneC7dRD4A1bDM";
/// Where someone chooses which repositories the app may see.
pub const CHOOSE: &str =
    "https://github.com/apps/island-dynamic-island-for-windows/installations/new";
/// What's in the file with the key when that's from the command line.
const BORROWED: &str = "gh";

const SITE: &str = "https://api.github.com/graphql";
const PAGES: &str = "https://api.github.com/";
/// How it sends something, and a file just as it is.
const PLAIN: &str = "application/vnd.github+json";
pub const RAW: &str = "application/vnd.github.raw+json";
const DOOR: &str = "https://github.com/login/device/code";
const KEYS: &str = "https://github.com/login/oauth/access_token";
/// Where someone types what's shown on the island.
const TYPED: &str = "https://github.com/login/device";

/// More than any answer or picture needs.
const MOST: usize = 8 << 20;
/// How large the pictures of people and repositories are kept.
const SIDE: u32 = 112;
/// Until the next try without an answer, and once GitHub says it's too much.
const LATER: Duration = Duration::from_secs(2 * 60);
const PATIENCE: Duration = Duration::from_secs(15 * 60);
const LOST: &str = "GitHub doesn’t know the island any more. Connect it again";

enum Ask {
    /// In the browser, or with what the command line has.
    Link,
    Borrow,
    /// Leaves the sign-in in the browser as it was before.
    Back,
    Unlink,
    /// About these from now on, or nothing at all, and whether to look for their icons.
    Look(Option<Vec<String>>, bool),
    /// Something someone wants to see more of.
    Show(Goal),
    /// Something someone clicked on, which changes something there.
    Act(Act),
}

pub enum Said {
    Link(Link),
    /// Whether it's signed in with the island's own app.
    Own(bool),
    /// To type on GitHub's page.
    Code(String),
    Answer(Box<Answer>),
    /// By its address, with the colours in it.
    Picture(String, Arc<Picture>, Option<[Colour; 4]>),
    /// What there was to see, if anything.
    Shown(Goal, Option<Arc<Found>>),
    /// Whether that worked.
    Done(Act, bool),
}

pub struct Keeper {
    ask: Sender<Ask>,
    pub said: Receiver<Said>,
}

impl Keeper {
    /// The window gets a `HUB_MESSAGE` with each answer. `file` holds the key.
    pub fn new(window: HWND, file: PathBuf) -> Self {
        let (ask, asked) = channel();
        let (tell, said) = channel();
        let window = window.0 as isize;
        thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let (names, known) = (None, HashSet::new());
            let (key, door, badges) = (None, None, false);
            let shows = None;
            let mut desk = Desk { file, key, door, names, badges, known, tell, window, shows };
            let mut due: Option<Instant> = None;
            loop {
                let what = match due {
                    None => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
                    Some(at) => asked.recv_timeout(at.saturating_duration_since(Instant::now())),
                };
                let rest = match what {
                    Ok(Ask::Link) => desk.knock(),
                    Ok(Ask::Borrow) => match borrow() {
                        Ok(key) => desk.enter(key, BORROWED),
                        Err(why) => desk.no(why),
                    },
                    Ok(Ask::Back) => desk.back(),
                    Ok(Ask::Unlink) => desk.leave(),
                    Ok(Ask::Look(names, badges)) => {
                        (desk.names, desk.badges) = (names, badges);
                        if desk.door.is_some() {
                            continue;
                        }
                        desk.look()
                    }
                    // the next look is when it would have been anyway
                    Ok(Ask::Show(goal)) => {
                        desk.show(goal);
                        continue;
                    }
                    Ok(Ask::Act(act)) => {
                        desk.act(act);
                        continue;
                    }
                    Err(RecvTimeoutError::Timeout) if desk.door.is_some() => desk.wait(),
                    Err(RecvTimeoutError::Timeout) => desk.look(),
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                due = rest.map(|r| Instant::now() + r);
            }
        });
        Self { ask, said }
    }

    pub fn link(&self) {
        let _ = self.ask.send(Ask::Link);
    }

    pub fn borrow(&self) {
        let _ = self.ask.send(Ask::Borrow);
    }

    pub fn back(&self) {
        let _ = self.ask.send(Ask::Back);
    }

    pub fn unlink(&self) {
        let _ = self.ask.send(Ask::Unlink);
    }

    pub fn look(&self, names: Option<Vec<String>>, badges: bool) {
        let _ = self.ask.send(Ask::Look(names, badges));
    }

    pub fn act(&self, act: Act) {
        let _ = self.ask.send(Ask::Act(act));
    }

    pub fn show(&self, goal: Goal) {
        let _ = self.ask.send(Ask::Show(goal));
    }
}

/// The key GitHub's command line has, if someone signed in with it.
fn borrow() -> std::result::Result<Key, &'static str> {
    const NO_WINDOW: u32 = 0x0800_0000;
    let out = Command::new("gh")
        .args(["auth", "token", "--hostname", "github.com"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .output()
        .map_err(|_| "Install GitHub’s command line, gh, and sign in there first")?;
    let key = Key::lasting(String::from_utf8_lossy(&out.stdout).trim());
    key.ok_or("Sign in with gh auth login first, then come back")
}

/// Something GitHub has at this address, for whoever the key belongs to.
pub fn page(at: &str, key: &str, kind: &str) -> Result<Vec<u8>> {
    let headers = format!("Authorization: bearer {key}\r\nAccept: {kind}");
    match ask(&format!("{PAGES}{at}"), &headers, None, MOST, |_| {})? {
        (200, page) => Ok(page),
        _ => Err(Error::from_hresult(E_FAIL)),
    }
}

/// The same for a question of several parts, with the number GitHub answers with.
fn put(question: &str, key: &str) -> Result<(u32, Vec<u8>)> {
    let body = serde_json::json!({ "query": question }).to_string();
    let headers = format!("Authorization: bearer {key}\r\nContent-Type: application/json");
    ask(SITE, &headers, Some(&body), MOST, |_| {})
}

/// Changes something there. Only whoever clicked on that gets here.
fn change(act: &Act, key: &str) -> Result<(u32, Vec<u8>)> {
    match act.asks() {
        Asks::Question(q) => put(&q, key),
        Asks::Page(at) => {
            let headers = format!("Authorization: bearer {key}\r\nAccept: {PLAIN}");
            ask(&format!("{PAGES}{at}"), &headers, Some("{}"), MOST, |_| {})
        }
    }
}

/// All there is about something. What GitHub doesn't say is empty.
fn pages(goal: &Goal, key: &str) -> Vec<Vec<u8>> {
    let mut all = Vec::new();
    for asks in goal.asks() {
        let page = match asks {
            Asks::Page(at) => page(&at, key, PLAIN).unwrap_or_default(),
            Asks::Question(q) => put(&q, key).map(|(_, page)| page).unwrap_or_default(),
        };
        // the others only add to the first, unless each is about another repository
        let is_over = page.is_empty() && !matches!(goal, Goal::Runs(_));
        all.push(page);
        if is_over {
            break;
        }
    }
    all
}

fn say(tell: &Sender<Said>, window: isize, what: Said) {
    let _ = tell.send(what);
    let to = Some(HWND(window as *mut _));
    let _ = unsafe { PostMessageW(to, HUB_MESSAGE, WPARAM(0), LPARAM(0)) };
}

fn pictured(address: &str, p: Picture) -> Said {
    let cover = Cover::new(p.width as usize, p.height as usize, &p.pixels, false);
    let colours = cover.map(|c| c.palette());
    Said::Picture(address.into(), Arc::new(p), colours)
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

struct Desk {
    file: PathBuf,
    key: Option<Key>,
    /// While someone signs in: until when, and how long between two tries.
    door: Option<(Door, Instant, Duration)>,
    /// Without any list nothing is asked, as it's switched off.
    names: Option<Vec<String>>,
    badges: bool,
    /// Pictures that were asked for.
    known: HashSet<String>,
    tell: Sender<Said>,
    window: isize,
    shows: Option<Sender<Wish>>,
}

impl Desk {
    fn say(&self, what: Said) {
        say(&self.tell, self.window, what);
    }

    fn no(&mut self, why: &'static str) -> Option<Duration> {
        (self.key, self.door) = (None, None);
        self.say(Said::Link(Link::No(why)));
        None
    }

    fn leave(&mut self) -> Option<Duration> {
        (self.key, self.door) = (None, None);
        let _ = fs::remove_file(&self.file);
        self.say(Said::Link(Link::Off));
        None
    }

    fn back(&mut self) -> Option<Duration> {
        if !self.file.exists() {
            return self.leave();
        }
        self.door = None;
        self.say(Said::Link(Link::On));
        Some(Duration::ZERO)
    }

    /// GitHub doesn't take the key any more.
    fn lost(&mut self) -> Option<Duration> {
        let _ = fs::remove_file(&self.file);
        self.no(LOST)
    }

    fn keep(&self, kept: &str) -> bool {
        keep_key(&self.file, kept.as_bytes())
    }

    /// Keeps it for the next time, and looks right away.
    fn enter(&mut self, key: Key, kept: &str) -> Option<Duration> {
        if !self.keep(kept) {
            return self.no("The key couldn’t be saved");
        }
        (self.key, self.door) = (Some(key), None);
        self.say(Said::Own(kept != BORROWED));
        self.say(Said::Link(Link::On));
        Some(Duration::ZERO)
    }

    /// Begins to sign in with the browser.
    fn knock(&mut self) -> Option<Duration> {
        self.say(Said::Link(Link::Waits));
        let form = format!("client_id={CLIENT}");
        let door = ask(DOOR, FORM, Some(&form), MOST, |_| {}).ok();
        let Some(door) = door.and_then(|(_, page)| Door::read(&page)) else {
            return self.no("There’s no way to GitHub right now");
        };
        let every = Duration::from_secs(door.every);
        let until = Instant::now() + Duration::from_secs(door.lasts);
        self.say(Said::Code(door.code.clone()));
        others::open(TYPED);
        self.door = Some((door, until, every));
        Some(every)
    }

    /// Looks whether someone said yes meanwhile.
    fn wait(&mut self) -> Option<Duration> {
        let (door, until, every) = self.door.as_mut()?;
        if Instant::now() > *until {
            return self.no("Nobody said yes in the browser");
        }
        let form = door.form(CLIENT);
        match ask(KEYS, FORM, Some(&form), MOST, |_| {}).map(|(_, page)| opened(&page, now())) {
            Ok(Opened::Key(key)) => {
                let kept = key.kept();
                self.enter(key, &kept)
            }
            Ok(Opened::No) => self.no("You said no in the browser"),
            Ok(Opened::Slower) => {
                *every += Duration::from_secs(5);
                Some(*every)
            }
            // no internet for a moment is no reason to give up
            Ok(Opened::Waits) | Err(_) => Some(*every),
        }
    }

    /// Gets the key out of its file. If that didn't work, how long to wait.
    fn open(&mut self) -> std::result::Result<Key, Option<Duration>> {
        let kept = match take_key(&self.file) {
            Err(_) => return Err(Some(LATER)),
            Ok(None) if !self.file.exists() => return Err(None),
            Ok(kept) => kept.and_then(|k| String::from_utf8(k).ok()).unwrap_or_default(),
        };
        self.say(Said::Own(kept != BORROWED));
        let key = match kept.as_str() {
            BORROWED => borrow(),
            k => Key::open(k).ok_or("The key can’t be read. Connect it again"),
        };
        key.map_err(|why| self.no(why))
    }

    /// Gets the next key before this one is over. If that didn't work, how long to wait.
    fn renew(&mut self) -> std::result::Result<(), Option<Duration>> {
        let form = self.key.as_ref().and_then(|k| k.renews(CLIENT, now()));
        let Some(form) = form else { return Ok(()) };
        match ask(KEYS, FORM, Some(&form), MOST, |_| {}).map(|(_, page)| opened(&page, now())) {
            Ok(Opened::Key(key)) => {
                // the last one is of no use now, so this one counts even if it can't be saved
                self.keep(&key.kept());
                self.key = Some(key);
                Ok(())
            }
            Ok(Opened::No) => Err(self.lost()),
            _ => Err(Some(LATER)),
        }
    }

    fn look(&mut self) -> Option<Duration> {
        if self.key.is_none() {
            match self.open() {
                Ok(key) => self.key = Some(key),
                Err(wait) => return wait,
            }
        }
        let names = self.names.clone()?;
        if let Err(wait) = self.renew() {
            return wait;
        }
        let key = &self.key.as_ref()?.key;
        let list: Vec<_> = names.iter().map(String::as_str).collect();
        match put(&question(&list), key) {
            Ok((200, page)) => {
                let Some(a) = answer(&page) else { return Some(LATER) };
                let next = Duration::from_secs(rest(&a.repos, a.left));
                self.say(Said::Answer(Box::new(a.clone())));
                self.pictures(&a);
                self.badges(&a);
                // only to choose from, and that's enough once
                (!names.is_empty()).then_some(next)
            }
            Ok((401, _)) => self.lost(),
            Ok((403 | 429, _)) => Some(PATIENCE),
            _ => Some(LATER),
        }
    }

    fn pictures(&mut self, a: &Answer) {
        // those of the repositories first, as the colours are from them
        for address in a.pictures() {
            if self.known.contains(address) {
                continue;
            }
            let Ok(p) = images::load(address, |data| sized(data, SIDE)) else { continue };
            self.known.insert(address.into());
            self.say(pictured(address, p));
        }
    }

    /// The repositories' own icons, by their address. It's looked for them once.
    fn badges(&mut self, a: &Answer) {
        let Some(key) = self.key.as_ref().filter(|_| self.badges) else { return };
        let key = key.key.clone();
        let mut new = a.repos.clone();
        new.retain(|r| self.known.insert(r.address.clone()));
        let (tell, window) = (self.tell.clone(), self.window);
        thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            for r in new {
                if let Some(p) = badge::own(&r.name, &key, SIDE) {
                    say(&tell, window, pictured(&r.address, p));
                }
            }
        });
    }

    /// The key that works right now, if there is one.
    fn ready(&mut self) -> Option<String> {
        if self.key.is_none() {
            self.key = self.open().ok();
        }
        let renewed = self.renew().is_ok();
        self.key.as_ref().filter(|_| renewed).map(|k| k.key.clone())
    }

    fn act(&mut self, act: Act) {
        let Some(key) = self.ready() else { return self.say(Said::Done(act, false)) };
        let (tell, window) = (self.tell.clone(), self.window);
        thread::spawn(move || {
            let went = change(&act, &key).is_ok_and(|(status, page)| act.went(status, &page));
            say(&tell, window, Said::Done(act, went));
        });
    }

    /// Has one thing looked at more closely, without anything else waiting for it.
    fn show(&mut self, goal: Goal) {
        let Some(key) = self.ready() else { return self.say(Said::Shown(goal, None)) };
        let wish = Wish { goal, key, known: self.known.clone() };
        let (tell, window) = (self.tell.clone(), self.window);
        let shows = self.shows.get_or_insert_with(|| {
            let (ask, asked) = channel();
            thread::spawn(move || fetch(&asked, &tell, window));
            ask
        });
        let _ = shows.send(wish);
    }
}

/// Something to look at more closely, and the pictures that are there already.
struct Wish {
    goal: Goal,
    key: String,
    known: HashSet<String>,
}

/// Gets one after the other. Whoever clicks on wants the last one, so those in between
/// are left out and there's never more than one on its way.
fn fetch(asked: &Receiver<Wish>, tell: &Sender<Said>, window: isize) {
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let mut next = None;
    while let Some(first) = next.take().or_else(|| asked.recv().ok()) {
        let Wish { goal, key, known } = asked.try_iter().last().unwrap_or(first);
        let found = goal.read(&pages(&goal, &key)).map(Arc::new);
        let pictures = found.iter().flat_map(|f| f.pictures()).map(str::to_owned);
        let pictures: Vec<_> = pictures.filter(|p| !known.contains(p)).collect();
        say(tell, window, Said::Shown(goal, found.clone()));
        for address in pictures {
            next = asked.try_recv().ok();
            if next.is_some() {
                break;
            }
            if let Ok(p) = images::load(&address, |data| sized(data, SIDE)) {
                say(tell, window, pictured(&address, p));
            }
        }
        let Some(found) = found.filter(|_| next.is_none()) else { continue };
        // nobody waits for this, so everything else comes first
        let hurry = |how| _ = unsafe { SetThreadPriority(GetCurrentThread(), how) };
        hurry(THREAD_PRIORITY_LOWEST);
        let last = RefCell::new(None);
        found.prepare(|| {
            *last.borrow_mut() = asked.try_recv().ok();
            last.borrow().is_none()
        });
        next = last.into_inner();
        hurry(THREAD_PRIORITY_NORMAL);
    }
}
const FORM: &str = "Content-Type: application/x-www-form-urlencoded\r\nAccept: application/json";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_nothing_while_it_is_off() {
        let (tell, said) = channel();
        let key = Key::lasting("ghu_0123456789abcdefghij");
        assert!(key.is_some());
        let (file, known) = (PathBuf::new(), HashSet::new());
        let (door, names, window) = (None, None, 0);
        let (badges, shows) = (true, None);
        let mut desk = Desk { file, key, door, names, badges, known, tell, window, shows };
        assert!(desk.look().is_none() && said.try_recv().is_err());
    }

    /// What GitHub says of a public repository, with the sign-in of the command line:
    /// cargo test --profile checks github_answers -- --ignored --nocapture
    #[test]
    #[ignore]
    fn github_answers() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let (tell, said) = channel();
        let (names, known) = (Some(vec!["Bluejutzu/island".into()]), HashSet::new());
        let file = PathBuf::new();
        let Ok(key) = borrow() else { return println!("nobody is signed in to gh here") };
        let key = Some(key);
        let (door, window) = (None, 0);
        let (badges, shows) = (true, None);
        let mut desk = Desk { file, key, door, names, badges, known, tell, window, shows };
        println!("again in {:?}", desk.look());
        let repo = || "Bluejutzu/island".to_owned();
        for goal in [
            Goal::Branch { repo: repo(), name: "main".into() },
            Goal::Commit { repo: repo(), id: "a4b6703".into() },
            Goal::Pull { repo: repo(), number: 53 },
            Goal::Files { repo: repo(), number: 53 },
            Goal::Runs(vec![repo()]),
            Goal::Checks { repo: repo(), id: "a4b6703".into() },
            Goal::Person("octocat".into()),
        ] {
            desk.show(goal);
            thread::sleep(Duration::from_secs(4));
        }
        drop(desk);
        for what in said.iter() {
            match what {
                Said::Answer(a) => {
                    let r = &a.repos[0];
                    println!("{} {:?} {:?}, {} left", r.name, r.open, r.release, a.left);
                }
                Said::Picture(at, p, _) => println!("{at}: {} x {}", p.width, p.height),
                Said::Shown(goal, found) => match found.as_deref() {
                    Some(Found::Commits(all)) => println!("{} commits", all.len()),
                    Some(Found::Change(c)) => {
                        println!("{}, {} files, {:?}", c.title, c.files.len(), c.checks);
                    }
                    Some(Found::Pull(t)) => println!("{} {:?}, {} said", t.title, t.stand, t.said),
                    Some(Found::Runs(all)) => println!("{} runs", all.len()),
                    Some(Found::Run(run, jobs)) => println!("{}, {} jobs", run.name, jobs.len()),
                    Some(Found::Person(p)) => println!("{} since {}", p.name, p.since),
                    None => println!("nothing for {goal:?}"),
                },
                Said::Link(l) => println!("{l:?}"),
                Said::Own(_) | Said::Code(_) | Said::Done(..) => {}
            }
        }
    }
}
