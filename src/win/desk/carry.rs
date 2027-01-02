//! Files on their way in and out: dropped on the island, dragged off it again,
//! and the small pictures of them in between.

use std::cell::Cell;
use std::fs::{self, File};
use std::io::Read;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};

use island::desk::{loads, shelf};
use island::pc::badge::{self, trimmed};
use windows::Win32::Foundation::{HWND, LPARAM, POINTL, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{Error, HSTRING, Ref, Result, implement};

use crate::win::draw::window::{Event, PICTURE_MESSAGE, note};
use crate::win::program::rounds;

thread_local! {
    /// What's being dragged came from the island itself.
    static OURS: Cell<bool> = const { Cell::new(false) };
}

const FILES: FORMATETC = FORMATETC {
    cfFormat: CF_HDROP.0,
    ptd: std::ptr::null_mut(),
    dwAspect: DVASPECT_CONTENT.0,
    lindex: -1,
    tymed: TYMED_HGLOBAL.0 as u32,
};

#[implement(IDropTarget)]
struct Target {
    welcome: AtomicBool,
}

impl Target {
    /// Never "move": then the other side might delete what it only lent us.
    fn answer(&self, effect: *mut DROPEFFECT) {
        unsafe {
            let offered = *effect;
            *effect = if !self.welcome.load(Relaxed) {
                DROPEFFECT_NONE
            } else if offered.contains(DROPEFFECT_LINK) {
                DROPEFFECT_LINK
            } else {
                DROPEFFECT(offered.0 & DROPEFFECT_COPY.0)
            };
        }
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        data: Ref<IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        let files = unsafe { data.ok()?.QueryGetData(&FILES) }.is_ok();
        self.welcome.store(files && !OURS.get(), Relaxed);
        if self.welcome.load(Relaxed) {
            note(Event::DragOver(true));
        }
        self.answer(effect);
        Ok(())
    }

    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, effect: *mut DROPEFFECT) -> Result<()> {
        self.answer(effect);
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        note(Event::DragOver(false));
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        _: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        self.answer(effect);
        note(Event::DragOver(false));
        if self.welcome.load(Relaxed) {
            let files = files(data.ok()?)?;
            if !files.is_empty() {
                note(Event::Dropped(files));
            }
        }
        Ok(())
    }
}

fn files(data: &IDataObject) -> Result<Vec<PathBuf>> {
    unsafe {
        let mut medium = data.GetData(&FILES)?;
        let drop = HDROP(medium.u.hGlobal.0);
        let count = DragQueryFileW(drop, u32::MAX, None);
        let list = (0..count)
            .map(|i| {
                let mut name = vec![0u16; DragQueryFileW(drop, i, None) as usize + 1];
                let len = DragQueryFileW(drop, i, Some(&mut name)) as usize;
                PathBuf::from(std::ffi::OsString::from_wide(&name[..len]))
            })
            .collect();
        ReleaseStgMedium(&mut medium);
        Ok(list)
    }
}

pub fn welcome(window: HWND) -> Result<()> {
    let target: IDropTarget = Target { welcome: AtomicBool::new(false) }.into();
    unsafe { RegisterDragDrop(window, &target) }
}

/// The same thing Explorer hands around for these files.
fn package(paths: &[PathBuf]) -> Result<IDataObject> {
    unsafe {
        let ids: Vec<_> = paths
            .iter()
            .map(|p| ILCreateFromPathW(&HSTRING::from(p.as_path())).cast_const())
            .filter(|id| !id.is_null())
            .collect();
        let data = SHCreateShellItemArrayFromIDLists(&ids)
            .and_then(|a| a.BindToHandler(None, &BHID_DataObject));
        ids.iter().for_each(|id| ILFree(Some(*id)));
        data
    }
}

pub fn copy(paths: &[PathBuf]) {
    if let Ok(data) = package(paths) {
        let _ = unsafe { OleSetClipboard(&data).and_then(|()| OleFlushClipboard()) };
    }
}

/// Hands files over to wherever they're dropped. Returns once they are, and
/// whether someone took them.
pub fn give(window: HWND, paths: &[PathBuf]) -> bool {
    let give = || -> Result<bool> {
        unsafe {
            let data = package(paths)?;
            let _ = ReleaseCapture();
            OURS.set(true);
            let all = DROPEFFECT(DROPEFFECT_COPY.0 | DROPEFFECT_MOVE.0 | DROPEFFECT_LINK.0);
            let taken = rounds::apart(|| SHDoDragDrop(Some(window), &data, None, all));
            OURS.set(false);
            Ok(taken? != DROPEFFECT_NONE)
        }
    };
    give().unwrap_or(false)
}

/// Any small picture; each pixel is blue, green, red, opacity.
#[derive(Debug)]
pub struct Picture {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<[u8; 4]>,
}

impl Picture {
    /// The same, but it fades away towards both sides.
    pub fn faded(&self) -> Self {
        let wide = self.width.max(1) as usize;
        let seen: Vec<u32> = (0..wide)
            .map(|x| {
                let near = (x.min(wide - 1 - x) as f32 / (wide as f32 * 0.16)).min(1.0);
                (near * near * (3.0 - 2.0 * near) * 256.0) as u32
            })
            .collect();
        let part = |(i, p): (usize, &[u8; 4])| p.map(|c| ((c as u32 * seen[i % wide]) >> 8) as u8);
        let pixels = self.pixels.iter().enumerate().map(part).collect();
        Self { path: PathBuf::new(), pixels, ..*self }
    }

    /// The same small and blurred, to be shown as large as the other.
    pub fn soft(&self) -> Self {
        let (wide, high) = (self.width as usize, self.height as usize);
        let width = wide.clamp(1, 88);
        let height = (high * width / wide.max(1)).max(1);
        let mut now = vec![[0.0f32; 4]; width * height];
        for (i, to) in now.iter_mut().enumerate() {
            let span = |i: usize, small: usize, large: usize| {
                let from = i * large / small;
                from..((i + 1) * large / small).clamp(from + 1, large.max(from + 1))
            };
            let mut count = 0.0;
            for y in span(i / width, height, high) {
                for x in span(i % width, width, wide) {
                    let Some(p) = self.pixels.get(y * wide + x) else { continue };
                    (0..4).for_each(|c| to[c] += p[c] as f32);
                    count += 1.0;
                }
            }
            to.iter_mut().for_each(|c| *c /= f32::max(count, 1.0));
        }
        // three plain ones are close to a real one
        const FAR: isize = 3;
        for (step, long) in [(1, width), (width, height)].repeat(3) {
            let before = now.clone();
            for (i, to) in now.iter_mut().enumerate() {
                let at = (i / step % long) as isize;
                let near = (-FAR..=FAR).map(|d| (at + d).clamp(0, long as isize - 1) - at);
                let all = near.map(|d| before[(i as isize + d * step as isize) as usize]);
                let sum = all.fold([0.0; 4], |a, p| std::array::from_fn(|c| a[c] + p[c]));
                *to = sum.map(|c| c / (2 * FAR + 1) as f32);
            }
        }
        let pixels = now.into_iter().map(|p| p.map(|c| c.round() as u8)).collect();
        Self { path: PathBuf::new(), width: width as u32, height: height as u32, pixels }
    }
}

/// What to make a picture of, and how large.
enum Wish {
    File(PathBuf, i32),
    App(String, i32),
}

/// Making them can take a while for a large film or a slow disk, so that
/// happens on a thread of its own.
pub struct Pictures {
    asks: Sender<Wish>,
    ready: Receiver<Arc<Picture>>,
}

impl Pictures {
    /// The window gets a `PICTURE_MESSAGE` for each one that's ready.
    pub fn start(window: HWND) -> Self {
        let (asks, asked) = channel::<Wish>();
        let (tell, ready) = channel();
        let window = window.0 as isize;
        std::thread::spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
            while let Ok(wish) = asked.recv() {
                let picture = match wish {
                    Wish::File(path, side) => picture(path, side, SIIGBF_RESIZETOFIT),
                    Wish::App(app, side) => icon(app, side),
                };
                let Ok(picture) = picture else { continue };
                let _ = tell.send(Arc::new(picture));
                let window = HWND(window as *mut _);
                let _ =
                    unsafe { PostMessageW(Some(window), PICTURE_MESSAGE, WPARAM(0), LPARAM(0)) };
            }
        });
        Self { asks, ready }
    }

    pub fn ask(&self, path: PathBuf, side: i32) {
        let _ = self.asks.send(Wish::File(path, side));
    }

    /// The icon of an app, by the name the media controls have for it or its file.
    /// That name is the picture's path.
    pub fn ask_app(&self, app: String, side: i32) {
        let _ = self.asks.send(Wish::App(app, side));
    }

    pub fn ready(&self) -> impl Iterator<Item = Arc<Picture>> {
        self.ready.try_iter()
    }
}

/// What there is to see of a file up close.
#[derive(Clone, Debug)]
pub enum Shows {
    Waits,
    Picture(Arc<Picture>),
    Text(Arc<Vec<String>>),
    /// Nothing of what's in it, only its icon.
    Icon(Arc<Picture>),
    Nothing,
}

impl Shows {
    pub fn picture(&self) -> Option<&Arc<Picture>> {
        if let Self::Picture(p) | Self::Icon(p) = self { Some(p) } else { None }
    }
}

impl PartialEq for Shows {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Picture(a), Self::Picture(b)) | (Self::Icon(a), Self::Icon(b)) => {
                Arc::ptr_eq(a, b)
            }
            (Self::Text(a), Self::Text(b)) => a == b,
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

pub struct Seen {
    pub file: PathBuf,
    /// How large and how old it is.
    pub about: String,
    pub shows: Shows,
}

/// Looks at one file, on a thread of its own so none has to wait for the one before. The
/// window gets a `PICTURE_MESSAGE` as well.
pub fn look(file: PathBuf, side: i32, tell: Sender<Seen>, window: HWND) {
    let window = window.0 as isize;
    std::thread::spawn(move || {
        let com = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let (about, shows) = (about(&file), shows(&file, side));
        let _ = tell.send(Seen { file, about, shows });
        if com.is_ok() {
            unsafe { CoUninitialize() };
        }
        let window = HWND(window as *mut _);
        let _ = unsafe { PostMessageW(Some(window), PICTURE_MESSAGE, WPARAM(0), LPARAM(0)) };
    });
}

fn about(file: &Path) -> String {
    let Ok(m) = fs::metadata(file) else { return String::new() };
    if m.is_dir() {
        return "Folder".into();
    }
    let gone = m.modified().ok().and_then(|t| t.elapsed().ok()).map_or(0, |d| d.as_secs());
    format!("{} · {}", loads::sized(m.len()), loads::ago(gone))
}

fn shows(file: &Path, side: i32) -> Shows {
    if shelf::is_text(file)
        && let Some(lines) = starts(file)
    {
        return Shows::Text(Arc::new(lines));
    }
    // of a folder it would only be a larger icon
    if !file.is_dir()
        && let Ok(p) = picture(file.into(), side, SIIGBF_THUMBNAILONLY)
    {
        return Shows::Picture(Arc::new(p));
    }
    let icon = picture(file.into(), side / 4, SIIGBF_ICONONLY);
    icon.map_or(Shows::Nothing, |p| Shows::Icon(Arc::new(p)))
}

fn starts(file: &Path) -> Option<Vec<String>> {
    let mut start = Vec::new();
    File::open(file).ok()?.take(16 * 1024).read_to_end(&mut start).ok()?;
    shelf::lines(&start)
}

fn icon(app: String, side: i32) -> Result<Picture> {
    // sound goes by the program's file, which is all it takes
    let running = if app.contains('\\') && !app.contains('!') {
        Some(PathBuf::from(&app))
    } else {
        crate::win::pc::others::program(&app)
    };
    let places = running.into_iter().chain(badge::places(&app).into_iter().map(PathBuf::from));
    let mut found = Err(Error::empty());
    for place in places {
        // more than needed, for icons with a wide empty border
        found = picture(place, side * 2, SIIGBF_ICONONLY);
        if found.is_ok() {
            break;
        }
    }
    let p = found?;
    let pixels = trimmed(p.width as usize, p.height as usize, &p.pixels, side as usize);
    if pixels.is_empty() {
        return Err(Error::empty());
    }
    Ok(Picture { path: app.into(), width: side as u32, height: side as u32, pixels })
}

/// What Explorer would show, or the icon of its kind.
fn picture(path: PathBuf, side: i32, how: SIIGBF) -> Result<Picture> {
    unsafe {
        let item: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(path.as_path()), None)?;
        let bitmap = item.GetImage(SIZE { cx: side, cy: side }, how)?;
        let mut about = BITMAP::default();
        let size = size_of::<BITMAP>() as i32;
        GetObjectW(bitmap.into(), size, Some(&raw mut about as *mut _));
        let (width, height) = (about.bmWidth.max(1), about.bmHeight.abs().max(1));
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height, // top row first
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![[0u8; 4]; (width * height) as usize];
        let dc = GetDC(None);
        let out = Some(pixels.as_mut_ptr().cast());
        GetDIBits(dc, bitmap, 0, height as u32, out, &mut info, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        let _ = DeleteObject(bitmap.into());
        // some kinds leave the opacity empty
        let empty = pixels.iter().all(|p| p[3] == 0);
        for p in &mut pixels {
            if empty {
                p[3] = 255;
            }
            // colours must never be more than their opacity
            for i in 0..3 {
                p[i] = p[i].min(p[3]);
            }
        }
        Ok(Picture { path, width: width as u32, height: height as u32, pixels })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_into_texts_and_at_the_rest() {
        let folder = std::env::temp_dir().join(format!("island-peek-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let (text, other) = (folder.join("a.txt"), folder.join("a.bin"));
        fs::write(&text, "one\ntwo").unwrap();
        fs::write(&other, "one\ntwo").unwrap();
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let lines = Arc::new(vec!["one".into(), "two".into()]);
        assert_eq!(shows(&text, 400), Shows::Text(lines));
        assert!(!matches!(shows(&other, 400), Shows::Text(_) | Shows::Waits));
        assert_eq!((about(&text).as_str(), about(&folder).as_str()), ("7 B · just now", "Folder"));
        let _ = fs::remove_dir_all(folder);
    }
}
