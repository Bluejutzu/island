//! The covers and artists in a look back, once someone opens one.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use island::music::song::{Colour, Cover};
use island::music::stats::{Likeness, Source};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use super::stats::sized;
use crate::win::desk::carry::Picture;
use crate::win::draw::images;
use crate::win::draw::window::STATS_MESSAGE;
use crate::win::program::update::{TOO_MANY, get};

/// More than any answer needs.
const MOST: usize = 8 << 20;
/// The small ones are drawn no larger than this.
const SMALL: u32 = 112;
const LARGE: u32 = 640;
/// So many answers are kept, as a song and whoever sings it are in the same one.
const KEPT: usize = 24;

#[derive(Clone, Debug)]
pub struct Face {
    pub small: Arc<Picture>,
    /// A large cover, or an artist that fades to both sides and the same one blurred.
    pub large: Option<Arc<Picture>>,
    pub soft: Option<Arc<Picture>>,
    /// What flows behind it, as it would behind a song with that cover.
    pub palette: Option<[Colour; 4]>,
}

impl Face {
    pub fn all(&self) -> impl Iterator<Item = &Arc<Picture>> {
        [Some(&self.small), self.large.as_ref(), self.soft.as_ref()].into_iter().flatten()
    }
}

pub struct Faces {
    ask: Sender<Vec<Likeness>>,
    pub found: Receiver<(Likeness, Face)>,
}

impl Faces {
    /// The window gets a `STATS_MESSAGE` for each one that's there.
    pub fn new(window: HWND) -> Self {
        let (ask, asked) = channel::<Vec<Likeness>>();
        let (tell, found) = channel();
        let window = window.0 as isize;
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let mut kept: Vec<(String, Vec<u8>)> = Vec::new();
            let mut next = None;
            while let Some(all) = next.take().or_else(|| asked.recv().ok()) {
                let mut enough = false;
                for one in all {
                    // whoever went on to the other one doesn't need the rest
                    if let Ok(newer) = asked.try_recv() {
                        next = Some(newer);
                        break;
                    }
                    let mut look = |_: Source, address: &str| {
                        if let Some((_, page)) = kept.iter().find(|(a, _)| a == address) {
                            return Some(page.clone());
                        }
                        let page = get(address, MOST);
                        enough |= page.as_ref().is_err_and(|e| e.code() == TOO_MANY);
                        let page = page.ok()?;
                        if kept.len() == KEPT {
                            kept.remove(0);
                        }
                        kept.push((address.into(), page.clone()));
                        Some(page)
                    };
                    let at = one.find(&mut look);
                    if enough {
                        break;
                    }
                    let Some(face) = at.and_then(|at| face(&at, &one)) else { continue };
                    if tell.send((one, face)).is_err() {
                        return;
                    }
                    let window = HWND(window as *mut _);
                    let _ =
                        unsafe { PostMessageW(Some(window), STATS_MESSAGE, WPARAM(0), LPARAM(0)) };
                }
            }
        });
        Self { ask, found }
    }

    pub fn ask(&self, all: Vec<Likeness>) {
        let _ = self.ask.send(all);
    }
}

fn face(address: &str, of: &Likeness) -> Option<Face> {
    let both = |data: &[u8]| {
        let large = if of.large { Some(sized(data, LARGE)?) } else { None };
        Ok((sized(data, SMALL)?, large))
    };
    let (small, large) = images::load(address, both).ok()?;
    let [wide, high] = [small.width, small.height].map(|v| v as usize);
    let palette = Cover::new(wide, high, &small.pixels, false).map(|c| c.palette());
    let soft = large.as_ref().filter(|_| of.singer).map(|p| Arc::new(p.soft()));
    let large = large.map(|p| Arc::new(if of.singer { p.faded() } else { p }));
    Some(Face { small: Arc::new(small), large, soft, palette })
}
