//! Finds what Claude's app calls a chat and what it asks below an answer, and presses the
//! button you chose there.
//! Windows offers its buttons to programs that read the screen to people, and so to this one.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant, SystemTime};

use island::chats::offer::{About, Offer, branch, is_of};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

use crate::win::draw::window::OFFER_MESSAGE;

/// The app writes it down a moment after the answer.
const WAITS: Duration = Duration::from_secs(20);
const AGAIN: Duration = Duration::from_millis(400);
/// The button goes once it's pressed.
const GOES: Duration = Duration::from_secs(2);
/// Which chat it is stands at the start of a file.
const START: u64 = 4096;

pub enum Want {
    /// This chat in this window is done, so it may ask something soon.
    Soon(String, isize),
    /// Whether its buttons can be pressed there.
    Look(String, isize, Offer),
    Press(String, isize, Offer, usize),
    /// What the chat is called and what it works on. Its folder comes with news of it.
    Know(String, Option<String>),
}

pub enum Told {
    Asks(String, Offer),
    There(String, bool),
    /// You have to do it there.
    Failed(String, Offer),
    Known(String, About),
}

pub struct Offers {
    ask: Sender<Want>,
    pub told: Receiver<Told>,
}

impl Offers {
    /// The window gets an `OFFER_MESSAGE` for everything that's told.
    pub fn new(window: HWND) -> Self {
        let (ask, asked) = channel();
        let (tell, told) = channel();
        let window = window.0 as isize;
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            run(&asked, |t| {
                let _ = tell.send(t);
                let window = HWND(window as *mut _);
                let _ = unsafe { PostMessageW(Some(window), OFFER_MESSAGE, WPARAM(0), LPARAM(0)) };
            });
        });
        Self { ask, told }
    }

    pub fn ask(&self, want: Want) {
        let _ = self.ask.send(want);
    }
}

struct Wait {
    chat: String,
    window: isize,
    /// What it asked before. The file keeps that until there's something new.
    old: Option<Offer>,
    until: Instant,
    /// When the file was last written, as of the last look.
    seen: Option<SystemTime>,
}

fn run(asked: &Receiver<Want>, tell: impl Fn(Told)) {
    let mut files: HashMap<String, PathBuf> = HashMap::new();
    let mut known: HashMap<String, (String, About)> = HashMap::new();
    let mut waits: Vec<Wait> = Vec::new();
    let mut asks = None;
    loop {
        let want = match waits.is_empty() {
            true => asked.recv().map_err(|_| RecvTimeoutError::Disconnected),
            false => asked.recv_timeout(AGAIN),
        };
        match want {
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {}
            Ok(Want::Know(chat, runs_in)) => {
                let news = runs_in.is_some();
                if news {
                    look_up(&mut files, &chat);
                }
                let (runs_in, before) = match (runs_in, known.remove(&chat)) {
                    (Some(f), old) => (f, old.map(|(_, a)| a)),
                    (None, Some((f, a))) => (f, Some(a)),
                    (None, None) => continue,
                };
                let file = files.get(&chat).and_then(|f| fs::read_to_string(f).ok());
                let read = file.and_then(|f| About::read(&f));
                // it may be written right now
                let about = read.or(before.clone()).unwrap_or_default();
                let on = branch_of(Path::new(&runs_in)).unwrap_or_default();
                let about = About { branch: on, ..about };
                if news || before.as_ref() != Some(&about) {
                    tell(Told::Known(chat.clone(), about.clone()));
                }
                known.insert(chat, (runs_in, about));
            }
            Ok(Want::Soon(chat, window)) => {
                look_up(&mut files, &chat);
                waits.retain(|w| w.chat != chat);
                // a chat in a terminal has none
                if let Some(f) = files.get(&chat) {
                    let old = read(f);
                    let until = Instant::now() + WAITS;
                    waits.push(Wait { chat, window, old, until, seen: None });
                }
            }
            Ok(Want::Look(chat, window, offer)) => {
                let there = find(&mut asks, window, &offer).is_some();
                tell(Told::There(chat, there));
            }
            Ok(Want::Press(chat, window, offer, i)) => {
                let now = files.get(&chat).and_then(|f| read(f));
                // whoever answered there meanwhile is asked something else by now
                let same =
                    now.is_some_and(|n| n.after == offer.after && n.answers == offer.answers);
                if !same || !press(&mut asks, window, &offer, i) {
                    tell(Told::Failed(chat, offer));
                }
            }
        }
        waits.retain_mut(|w| {
            let Some(file) = files.get(&w.chat) else { return false };
            let written = fs::metadata(file).and_then(|m| m.modified()).ok();
            if written != w.seen {
                w.seen = written;
                let new = read(file).filter(|o| w.old.as_ref().is_none_or(|w| w.after != o.after));
                if let Some(mut offer) = new {
                    offer.there = find(&mut asks, w.window, &offer).is_some();
                    tell(Told::Asks(w.chat.clone(), offer));
                    return false;
                }
            }
            Instant::now() < w.until
        });
    }
}

fn look_up(files: &mut HashMap<String, PathBuf>, chat: &str) {
    if !files.contains_key(chat)
        && let Some(f) = folder().and_then(|f| file_of(&f, chat))
    {
        files.insert(chat.into(), f);
    }
}

/// The branch the repository around this folder is on. A second folder of one only has a
/// file that says where the rest is.
fn branch_of(folder: &Path) -> Option<String> {
    let git = folder.ancestors().map(|f| f.join(".git")).find(|g| g.exists())?;
    let git = match fs::read_to_string(&git) {
        Ok(text) => git.parent()?.join(text.trim().strip_prefix("gitdir: ")?),
        Err(_) => git,
    };
    branch(&fs::read_to_string(git.join("HEAD")).ok()?)
}

fn read(file: &Path) -> Option<Offer> {
    Offer::read(&fs::read_to_string(file).ok()?)
}

fn folder() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join("Claude").join("claude-code-sessions"))
}

/// The file of a chat, two folders down. The one written last comes first, as it's
/// most likely the one.
fn file_of(folder: &Path, chat: &str) -> Option<PathBuf> {
    let session = chat.strip_prefix("claude-")?;
    let inside = |f: PathBuf| fs::read_dir(f).into_iter().flatten().flatten();
    let mut all: Vec<_> = inside(folder.into())
        .flat_map(|f| inside(f.path()))
        .flat_map(|f| inside(f.path()))
        .filter(|f| f.file_name().to_string_lossy().ends_with(".json"))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
        .collect();
    all.sort_by(|a, b| b.cmp(a));
    all.into_iter().map(|(_, f)| f).find(|f| {
        let mut start = Vec::new();
        let read = File::open(f).and_then(|f| f.take(START).read_to_end(&mut start));
        read.is_ok() && is_of(&String::from_utf8_lossy(&start), session)
    })
}

/// Its buttons, if all of them are on show right now.
fn find(
    asks: &mut Option<IUIAutomation>,
    window: isize,
    offer: &Offer,
) -> Option<Vec<IUIAutomationElement>> {
    let window = HWND(window as *mut _);
    let mut title = [0; 512];
    let n = unsafe { GetWindowTextW(window, &mut title) } as usize;
    let open = offer.is_open_in(&String::from_utf16_lossy(&title[..n]));
    if !open || offer.answers.is_empty() || unsafe { IsIconic(window) }.as_bool() {
        return None;
    }
    if asks.is_none() {
        *asks = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL) }.ok();
    }
    look(asks.as_ref()?, window, offer).ok().flatten()
}

fn look(
    asks: &IUIAutomation,
    window: HWND,
    offer: &Offer,
) -> Result<Option<Vec<IUIAutomationElement>>> {
    unsafe {
        let kind = VARIANT::from(UIA_ButtonControlTypeId.0);
        let is = asks.CreatePropertyCondition(UIA_ControlTypePropertyId, &kind)?;
        // all the names at once, as asking for each takes long
        let with = asks.CreateCacheRequest()?;
        with.AddProperty(UIA_NamePropertyId)?;
        let window = asks.ElementFromHandle(window)?;
        let all = window.FindAllBuildCache(TreeScope_Descendants, &is, &with)?;
        let all = (0..all.Length()?).map(|i| all.GetElement(i)).collect::<Result<Vec<_>>>()?;
        let name = |b: &IUIAutomationElement| Ok(String::from_utf16_lossy(&b.CachedName()?));
        let names = all.iter().map(name).collect::<Result<Vec<_>>>()?;
        let Some(first) = offer.place(&names) else { return Ok(None) };
        let found = all[first..first + offer.answers.len()].to_vec();
        for b in &found {
            if !b.CurrentIsEnabled()?.as_bool() {
                return Ok(None);
            }
        }
        Ok(Some(found))
    }
}

/// Whether that worked, which is when the buttons are gone.
fn press(asks: &mut Option<IUIAutomation>, window: isize, offer: &Offer, i: usize) -> bool {
    let Some(button) =
        find(asks, window, offer).and_then(|mut all| (i < all.len()).then(|| all.swap_remove(i)))
    else {
        return false;
    };
    let done = unsafe {
        button
            .GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
            .and_then(|b| b.Invoke())
    };
    if done.is_err() {
        return false;
    }
    let until = Instant::now() + GOES;
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(100));
        if find(asks, window, offer).is_none() {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_of_a_chat_is_found() {
        let base = std::env::temp_dir().join(format!("island-offers-{}", std::process::id()));
        let inside = base.join("a").join("b");
        fs::create_dir_all(&inside).unwrap();
        for n in ["1", "2"] {
            let file = format!(r#"{{"recordKind":"ccd","cliSessionId":"chat-{n}"}}"#);
            fs::write(inside.join(format!("local_{n}.json")), file).unwrap();
        }
        assert_eq!(file_of(&base, "claude-chat-2"), Some(inside.join("local_2.json")));
        assert_eq!(file_of(&base, "claude-chat-3"), None);
        assert_eq!(file_of(&base, "codex-chat-2"), None);
        fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn a_folder_is_on_a_branch() {
        let base = std::env::temp_dir().join(format!("island-branch-{}", std::process::id()));
        let (inside, second) = (base.join("shop").join("src"), base.join("second"));
        let own = base.join("shop").join(".git").join("worktrees").join("second");
        for f in [&inside, &second, &own] {
            fs::create_dir_all(f).unwrap();
        }
        fs::write(base.join("shop").join(".git").join("HEAD"), "ref: refs/heads/main\n").unwrap();
        fs::write(own.join("HEAD"), "ref: refs/heads/fix/cart\n").unwrap();
        fs::write(second.join(".git"), "gitdir: ../shop/.git/worktrees/second\n").unwrap();
        assert_eq!(branch_of(&inside).as_deref(), Some("main"));
        assert_eq!(branch_of(&second).as_deref(), Some("fix/cart"));
        fs::write(own.join("HEAD"), "10fb97b\n").unwrap();
        assert_eq!(branch_of(&second), None);
        fs::remove_dir_all(&base).unwrap();
    }

    /// Waits until the chat `CHAT` asks something new, and says whether its buttons are found in
    /// the window `WINDOW`. It presses none of them.
    #[test]
    #[ignore]
    fn claude_says() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let (Ok(chat), Ok(window)) = (std::env::var("CHAT"), std::env::var("WINDOW")) else {
            return println!("no chat to look at");
        };
        let window: isize = window.parse().unwrap();
        let file = file_of(&folder().unwrap(), &chat).expect("no file of that chat");
        let until = Instant::now() + Duration::from_secs(900);
        let old = read(&file).map(|o| o.after);
        let offer = loop {
            if let Some(o) = read(&file).filter(|o| Some(&o.after) != old.as_ref()) {
                break o;
            }
            assert!(Instant::now() < until, "it asked nothing");
            std::thread::sleep(AGAIN);
        };
        std::thread::sleep(Duration::from_secs(2));
        println!("asks: {}, answers: {:?}", offer.asks, offer.answers);
        let mut asks = None;
        for _ in 0..3 {
            let since = Instant::now();
            let found = find(&mut asks, window, &offer).map(|all| all.len());
            println!("found {found:?} in {:?}", since.elapsed());
        }
        let window = HWND(window as *mut _);
        let mut title = [0; 512];
        let n = unsafe { GetWindowTextW(window, &mut title) } as usize;
        println!("open: {}", offer.is_open_in(&String::from_utf16_lossy(&title[..n])));
        let asks = asks.unwrap_or_else(|| unsafe {
            CoCreateInstance(&CUIAutomation, None, CLSCTX_ALL).unwrap()
        });
        unsafe {
            let all = asks.ElementFromHandle(window).unwrap();
            let every = asks.CreateTrueCondition().unwrap();
            let list = all.FindAll(TreeScope_Descendants, &every).unwrap();
            // only what's about the question, as the rest is nobody's business
            for i in 0..list.Length().unwrap() {
                let e = list.GetElement(i).unwrap();
                let name = String::from_utf16_lossy(&e.CurrentName().unwrap_or_default());
                let about = |w: &String| name.contains(w.as_str());
                if about(&offer.asks) || offer.answers.iter().any(about) {
                    let kind = e.CurrentControlType().unwrap_or_default().0;
                    let on = e.CurrentIsEnabled().unwrap_or_default().as_bool();
                    let short: String = name.chars().take(90).collect();
                    println!("{i}: kind {kind}, enabled {on}, {} long: {short}", name.len());
                }
            }
        }
    }
}
