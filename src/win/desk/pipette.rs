//! Picks a colour or text from anywhere on the screen. A still picture of it lies over
//! everything meanwhile, so that nothing moves and no click goes where it shouldn't.

use std::cell::RefCell;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use island::desk::lens::{self, CELLS, Rgb, WORDS};
use island::setup::settings::Code;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{Error, Result, w};

use super::reads::{Read, read};
use crate::win::draw::screens;
use crate::win::draw::window::COLOUR_MESSAGE;

/// Until the island is out of the picture.
const CLOSES: Duration = Duration::from_millis(380);

/// A box smaller than this was only a click.
const LEAST: i32 = 6;

/// What someone wants from the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wants {
    Colour(Code),
    Words,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Found {
    Colour(Rgb),
    Words(Read),
}

pub struct Pipette {
    tell: Sender<Option<Found>>,
    said: Receiver<Option<Found>>,
    /// The island, which gets a `COLOUR_MESSAGE` when it's over.
    window: isize,
    pub open: bool,
}

impl Pipette {
    pub fn new(window: HWND) -> Self {
        let (tell, said) = channel();
        Self { tell, said, window: window.0 as isize, open: false }
    }

    /// Shows it. Everything else goes on meanwhile.
    pub fn open(&mut self, wants: Wants) {
        if std::mem::replace(&mut self.open, true) {
            return;
        }
        let (tell, window) = (self.tell.clone(), self.window);
        std::thread::spawn(move || {
            std::thread::sleep(CLOSES);
            let _ = tell.send(pick(wants).ok().flatten());
            let window = HWND(window as *mut _);
            let _ = unsafe { PostMessageW(Some(window), COLOUR_MESSAGE, WPARAM(0), LPARAM(0)) };
        });
    }

    /// What was picked, once it's over.
    pub fn picked(&mut self) -> Option<Found> {
        let said = self.said.try_iter().last()?;
        self.open = false;
        said
    }
}

/// Pixels that can be drawn on and looked at.
struct Sheet {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
    pixels: *mut u32,
    wide: i32,
    high: i32,
}

impl Sheet {
    fn new(wide: i32, high: i32) -> Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: wide,
                // from the top down
                biHeight: -high,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = std::ptr::null_mut();
        unsafe {
            let dc = CreateCompatibleDC(None);
            let made = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut pixels, None, 0);
            let bitmap = match made {
                Ok(b) => b,
                Err(e) => {
                    let _ = DeleteDC(dc);
                    return Err(e);
                }
            };
            let before = SelectObject(dc, bitmap.into());
            Ok(Self { dc, bitmap, before, pixels: pixels.cast(), wide, high })
        }
    }

    /// What `from` has there.
    fn take(&self, from: HDC, x: i32, y: i32, how: ROP_CODE) -> Result<()> {
        unsafe {
            BitBlt(self.dc, 0, 0, self.wide, self.high, Some(from), x, y, how)?;
            // until then the pixels may still be on their way
            let _ = GdiFlush();
        }
        Ok(())
    }

    fn all(&mut self) -> &mut [u32] {
        // as many as were made, and there as long as the bitmap is
        unsafe { std::slice::from_raw_parts_mut(self.pixels, (self.wide * self.high) as usize) }
    }

    fn see(&self, x: i32, y: i32) -> Option<Rgb> {
        let there = (0..self.wide).contains(&x) && (0..self.high).contains(&y);
        there.then(|| rgb(unsafe { *self.pixels.add((y * self.wide + x) as usize) }))
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

fn rgb(v: u32) -> Rgb {
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

/// What's open right now.
struct Look {
    shot: Sheet,
    /// Where the picture begins, as there can be screens to the left of the first.
    from: (i32, i32),
    /// The pointer, in the picture.
    at: (i32, i32),
    zoom: usize,
    /// Where the lens was drawn last.
    drawn: RECT,
    code: Code,
    /// The same picture in the dark, if it's about text, and where the box around that starts.
    dark: Option<Sheet>,
    start: Option<(i32, i32)>,
    framed: Option<RECT>,
    /// It had the keyboard, so losing it means something else came up.
    active: bool,
    over: bool,
    picked: Option<Rgb>,
}

thread_local! {
    static LOOK: RefCell<Option<Look>> = const { RefCell::new(None) };
}

impl Look {
    /// Where the lens is now, and how large everything there is.
    fn lens(&self) -> (RECT, f32) {
        let (x, y) = (self.at.0 + self.from.0, self.at.1 + self.from.1);
        let found = screens::at(x, y);
        let all =
            [self.from.0, self.from.1, self.from.0 + self.shot.wide, self.from.1 + self.shot.high];
        let (area, scale) = found.map_or((all, 1.0), |s| (s.area, s.scale));
        let (left, top) = lens::place((x, y), area, scale);
        let (wide, high) = lens::size(scale);
        let (left, top) = (left - self.from.0, top - self.from.1);
        (RECT { left, top, right: left + wide, bottom: top + high }, scale)
    }

    fn draw_lens(&self, r: RECT, scale: f32) -> Result<Sheet> {
        let mut sheet = Sheet::new(r.right - r.left, r.bottom - r.top)?;
        sheet.take(self.shot.dc, r.left, r.top, SRCCOPY)?;
        let mut pixels: Vec<Rgb> = sheet.all().iter().map(|v| rgb(*v)).collect();
        let (x, y) = self.at;
        lens::draw(&mut pixels, scale, CELLS[self.zoom], |dx, dy| self.shot.see(x + dx, y + dy));
        for (to, [r, g, b]) in sheet.all().iter_mut().zip(pixels) {
            *to = u32::from_be_bytes([0, r, g, b]);
        }
        let words = self.code.write(self.shot.see(x, y).unwrap_or_default());
        let mut wide: Vec<u16> = words.encode_utf16().collect();
        let [left, top, right, bottom] = WORDS.map(|v| (v * scale).round() as i32);
        let mut at = RECT { left, top, right, bottom };
        // the longest ones are written a little smaller
        let letters = if words.len() > 16 { 13.0 } else { 15.0 };
        unsafe {
            let font = CreateFontW(
                -(letters * scale).round() as i32,
                0,
                0,
                0,
                FW_SEMIBOLD.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                ANTIALIASED_QUALITY,
                0,
                w!("Segoe UI"),
            );
            let before = SelectObject(sheet.dc, font.into());
            SetBkMode(sheet.dc, TRANSPARENT);
            SetTextColor(sheet.dc, COLORREF(0x00FF_FFFF));
            let how = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
            DrawTextW(sheet.dc, &mut wide, &mut at, how);
            SelectObject(sheet.dc, before);
            let _ = DeleteObject(font.into());
        }
        Ok(sheet)
    }

    fn paint(&mut self, to: HDC, dirty: RECT) -> Result<()> {
        let (wide, high) = (dirty.right - dirty.left, dirty.bottom - dirty.top);
        if wide <= 0 || high <= 0 {
            return Ok(());
        }
        // all at once, so nothing flickers
        let back = Sheet::new(wide, high)?;
        if let Some(dark) = &self.dark {
            back.take(dark.dc, dirty.left, dirty.top, SRCCOPY)?;
            self.draw_box(back.dc, dirty)?;
            unsafe { BitBlt(to, dirty.left, dirty.top, wide, high, Some(back.dc), 0, 0, SRCCOPY)? };
            self.drawn = self.around();
            return Ok(());
        }
        back.take(self.shot.dc, dirty.left, dirty.top, SRCCOPY)?;
        let (r, scale) = self.lens();
        let lens = self.draw_lens(r, scale)?;
        unsafe {
            let (x, y) = (r.left - dirty.left, r.top - dirty.top);
            BitBlt(back.dc, x, y, lens.wide, lens.high, Some(lens.dc), 0, 0, SRCCOPY)?;
            BitBlt(to, dirty.left, dirty.top, wide, high, Some(back.dc), 0, 0, SRCCOPY)?;
        }
        self.drawn = r;
        Ok(())
    }

    /// From where the button went down to the pointer.
    fn frame(&self) -> RECT {
        let ((a, b), (x, y)) = (self.start.unwrap_or(self.at), self.at);
        RECT { left: a.min(x), top: b.min(y), right: a.max(x), bottom: b.max(y) }
    }

    /// With its edge, which is what's drawn again.
    fn around(&self) -> RECT {
        let r = self.frame();
        RECT { left: r.left - 2, top: r.top - 2, right: r.right + 2, bottom: r.bottom + 2 }
    }

    /// What's in the box is as bright as it was.
    fn draw_box(&self, to: HDC, dirty: RECT) -> Result<()> {
        if self.start.is_none() {
            return Ok(());
        }
        let (r, edge) = (self.frame(), self.around());
        let (x, y) = (dirty.left, dirty.top);
        unsafe {
            let white = HBRUSH(GetStockObject(WHITE_BRUSH).0);
            let edge = RECT {
                left: edge.left - x,
                top: edge.top - y,
                right: edge.right - x,
                bottom: edge.bottom - y,
            };
            FillRect(to, &edge, white);
            let (wide, high) = (r.right - r.left, r.bottom - r.top);
            let from = Some(self.shot.dc);
            BitBlt(to, r.left - x, r.top - y, wide, high, from, r.left, r.top, SRCCOPY)
        }
    }

    /// The button went up, or the keys say that's all of it.
    fn close_box(&mut self, window: HWND) {
        let r = self.frame();
        if (r.right - r.left).min(r.bottom - r.top) < LEAST {
            self.moved(window);
            self.start = None;
            return;
        }
        (self.framed, self.over) = (Some(r), true);
    }

    /// What's in the box, row by row, and how wide it is.
    fn inside(&mut self, r: RECT) -> (Vec<u32>, usize) {
        let row = self.shot.wide as usize;
        let (left, right) = (r.left.max(0) as usize, r.right.clamp(0, self.shot.wide) as usize);
        let (top, bottom) = (r.top.max(0) as usize, r.bottom.clamp(0, self.shot.high) as usize);
        let rows = self.shot.all().chunks(row).skip(top).take(bottom - top);
        (rows.flat_map(|line| line[left..right].to_vec()).collect(), right - left)
    }

    /// The pointer or how close it looks changed.
    fn moved(&mut self, window: HWND) {
        let now = if self.dark.is_some() { self.around() } else { self.lens().0 };
        unsafe {
            let _ = InvalidateRect(Some(window), Some(&self.drawn), false);
            let _ = InvalidateRect(Some(window), Some(&now), false);
        }
    }

    fn pick(&mut self) {
        self.picked = self.shot.see(self.at.0, self.at.1);
        self.over = true;
    }

    /// Does what a message wants, or leaves it to Windows.
    fn hear(&mut self, window: HWND, message: u32, w: WPARAM, l: LPARAM) -> bool {
        let point = (l.0 as i16 as i32, (l.0 >> 16) as i16 as i32);
        match message {
            WM_MOUSEMOVE => {
                if point != self.at {
                    self.at = point;
                    self.moved(window);
                }
            }
            WM_LBUTTONDOWN if self.dark.is_some() => {
                (self.at, self.start) = (point, Some(point));
                self.moved(window);
            }
            // the button may be up from a click before this came
            WM_LBUTTONUP if self.dark.is_some() => {
                if self.start.is_some() {
                    self.at = point;
                    self.close_box(window);
                }
            }
            WM_LBUTTONUP => {
                self.at = point;
                self.pick();
            }
            WM_RBUTTONUP => self.over = true,
            WM_MOUSEWHEEL if self.dark.is_none() => {
                let nearer = (w.0 >> 16) as i16 > 0;
                let most = CELLS.len() - 1;
                self.zoom =
                    if nearer { self.zoom.saturating_sub(1) } else { (self.zoom + 1).min(most) };
                self.moved(window);
            }
            WM_KEYDOWN => {
                let far = if unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0 { 10 } else { 1 };
                let (dx, dy) = match VIRTUAL_KEY(w.0 as u16) {
                    VK_LEFT => (-far, 0),
                    VK_RIGHT => (far, 0),
                    VK_UP => (0, -far),
                    VK_DOWN => (0, far),
                    VK_RETURN | VK_SPACE if self.dark.is_some() => {
                        if self.start.is_some() {
                            self.close_box(window);
                        } else {
                            self.start = Some(self.at);
                        }
                        return true;
                    }
                    VK_RETURN | VK_SPACE => {
                        self.pick();
                        return true;
                    }
                    VK_ESCAPE => {
                        self.over = true;
                        return true;
                    }
                    _ => return false,
                };
                let x = (self.at.0 + dx).clamp(0, self.shot.wide - 1);
                let y = (self.at.1 + dy).clamp(0, self.shot.high - 1);
                self.at = (x, y);
                // the move that comes of it changes nothing any more
                let _ = unsafe { SetCursorPos(x + self.from.0, y + self.from.1) };
                self.moved(window);
            }
            WM_ACTIVATE => {
                let now = w.0 & 0xFFFF != 0;
                self.over |= self.active && !now;
                self.active |= now;
            }
            WM_CLOSE => self.over = true,
            _ => return false,
        }
        true
    }
}

extern "system" fn heard(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if message == WM_ERASEBKGND {
        return LRESULT(1);
    }
    let done = LOOK.with(|look| {
        // moving the pointer from in here can bring a message right away
        let Ok(mut look) = look.try_borrow_mut() else { return false };
        let Some(look) = look.as_mut() else { return false };
        if message == WM_PAINT {
            let mut p = PAINTSTRUCT::default();
            let dc = unsafe { BeginPaint(window, &mut p) };
            if look.paint(dc, p.rcPaint).is_err() {
                look.over = true;
            }
            let _ = unsafe { EndPaint(window, &p) };
            return true;
        }
        let done = look.hear(window, message, w, l);
        if look.over {
            unsafe { PostQuitMessage(0) };
        }
        done
    });
    if done { LRESULT(0) } else { unsafe { DefWindowProcW(window, message, w, l) } }
}

fn shoot() -> Result<(Sheet, (i32, i32))> {
    let [x, y, wide, high] =
        [SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN]
            .map(|what| unsafe { GetSystemMetrics(what) });
    let shot = Sheet::new(wide.max(1), high.max(1))?;
    unsafe {
        let screen = GetDC(None);
        // with those that are partly transparent
        let taken = shot.take(screen, x, y, SRCCOPY | CAPTUREBLT);
        ReleaseDC(None, screen);
        taken?;
    }
    Ok((shot, (x, y)))
}

/// A darker copy.
fn darker(shot: &mut Sheet) -> Result<Sheet> {
    let mut dark = Sheet::new(shot.wide, shot.high)?;
    for (to, from) in dark.all().iter_mut().zip(shot.all()) {
        *to = (*from >> 1) & 0x007F_7F7F;
    }
    Ok(dark)
}

/// Waits until someone picked one, or didn't want to.
fn pick(wants: Wants) -> Result<Option<Found>> {
    let (mut shot, from) = shoot()?;
    let (code, dark) = match wants {
        Wants::Colour(code) => (code, None),
        Wants::Words => (Code::default(), Some(darker(&mut shot)?)),
    };
    let (wide, high) = (shot.wide, shot.high);
    let at = screens::pointer().map_or((0, 0), |(x, y)| (x - from.0, y - from.1));
    let drawn = RECT::default();
    let look = Look {
        shot,
        from,
        at,
        zoom: 1,
        drawn,
        code,
        dark,
        start: None,
        framed: None,
        active: false,
        over: false,
        picked: None,
    };
    LOOK.set(Some(look));
    unsafe {
        let module = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(heard),
            hInstance: module.into(),
            hCursor: LoadCursorW(None, IDC_CROSS)?,
            lpszClassName: w!("IslandPipette"),
            ..Default::default()
        };
        // it's still there from last time
        RegisterClassW(&class);
        let before = GetForegroundWindow();
        let window = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            w!("IslandPipette"),
            w!("Pick a colour"),
            WS_POPUP,
            from.0,
            from.1,
            wide,
            high,
            None,
            None,
            Some(module.into()),
            None,
        )?;
        let _ = ShowWindow(window, SW_SHOW);
        let _ = SetForegroundWindow(window);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        let ours = GetForegroundWindow() == window;
        let look = LOOK.take();
        DestroyWindow(window)?;
        if ours && !before.is_invalid() {
            let _ = SetForegroundWindow(before);
        }
        let mut look = look.ok_or_else(Error::from_thread)?;
        let Some(r) = look.framed else { return Ok(look.picked.map(Found::Colour)) };
        let (pixels, wide) = look.inside(r);
        // the pictures of the screen go right away
        drop(look);
        Ok(Some(Found::Words(read(&pixels, wide).unwrap_or(Read::Nothing))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_picks_what_is_under_it() {
        let mut shot = Sheet::new(400, 300).unwrap();
        shot.all().fill(0x00FF_8A65);
        shot.all()[400 * 20 + 30] = 0x0000_80FF;
        let drawn = RECT::default();
        let mut look = Look {
            shot,
            from: (0, 0),
            at: (0, 0),
            zoom: 1,
            drawn,
            code: Code::Hsl,
            dark: None,
            start: None,
            framed: None,
            active: false,
            over: false,
            picked: None,
        };
        let none = HWND::default();
        let to = |x: isize, y: isize| LPARAM(y << 16 | x);
        let mut hear = |m, w, l| {
            look.hear(none, m, WPARAM(w), l);
            (look.at, look.over, look.picked)
        };
        assert_eq!(hear(WM_MOUSEMOVE, 0, to(100, 50)), ((100, 50), false, None));
        assert_eq!(hear(WM_KEYDOWN, VK_LEFT.0 as usize, to(0, 0)).0, (99, 50));
        assert_eq!(hear(WM_LBUTTONUP, 0, to(30, 20)), ((30, 20), true, Some([0, 128, 255])));
        let sheet = look.draw_lens(RECT { left: 40, top: 40, right: 208, bottom: 240 }, 1.0);
        assert_eq!(sheet.unwrap().see(84, 84), Some([0, 128, 255]));
        assert_eq!(look.shot.see(400, 0), None);
    }

    /// Writes something small, puts a box around it, and reads it.
    #[test]
    fn a_box_reads_what_is_in_it() {
        let mut shot = Sheet::new(700, 200).unwrap();
        shot.all().fill(0x00FF_FFFF);
        for (i, line) in ["The boat leaves at 15:30", "Bring your tickets"].iter().enumerate() {
            let mut words: Vec<u16> = line.encode_utf16().collect();
            let top = 60 + 24 * i as i32;
            let mut at = RECT { left: 100, top, right: 600, bottom: top + 24 };
            unsafe {
                let (weight, set) = (FW_NORMAL.0 as i32, DEFAULT_CHARSET);
                let (out, clip) = (OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS);
                let (how, face) = (CLEARTYPE_QUALITY, w!("Segoe UI"));
                let font = CreateFontW(-18, 0, 0, 0, weight, 0, 0, 0, set, out, clip, how, 0, face);
                let before = SelectObject(shot.dc, font.into());
                DrawTextW(shot.dc, &mut words, &mut at, DT_SINGLELINE | DT_NOPREFIX);
                SelectObject(shot.dc, before);
                let _ = DeleteObject(font.into());
                let _ = GdiFlush();
            }
        }
        let dark = Some(darker(&mut shot).unwrap());
        let mut look = Look {
            shot,
            from: (0, 0),
            at: (0, 0),
            zoom: 1,
            drawn: RECT::default(),
            code: Code::default(),
            dark,
            start: None,
            framed: None,
            active: false,
            over: false,
            picked: None,
        };
        let to = |x: isize, y: isize| LPARAM(y << 16 | x);
        let mut hear = |m, l| {
            look.hear(HWND::default(), m, WPARAM(0), l);
            (look.over, look.framed)
        };
        // only a click, which starts over
        hear(WM_LBUTTONDOWN, to(90, 50));
        assert_eq!(hear(WM_LBUTTONUP, to(92, 51)), (false, None));
        hear(WM_LBUTTONDOWN, to(400, 120));
        hear(WM_MOUSEMOVE, to(200, 70));
        let (over, framed) = hear(WM_LBUTTONUP, to(90, 50));
        let r = framed.unwrap();
        assert!(over && (r.left, r.top, r.right, r.bottom) == (90, 50, 400, 120));
        let back = Sheet::new(700, 200).unwrap();
        look.paint(back.dc, RECT { left: 0, top: 0, right: 700, bottom: 200 }).unwrap();
        assert_eq!((back.see(20, 20), back.see(300, 115)), (Some([127; 3]), Some([255; 3])));
        let (pixels, wide) = look.inside(r);
        assert_eq!((pixels.len(), wide), (310 * 70, 310));
        // not every Windows has a language it can read
        match read(&pixels, wide).unwrap() {
            Read::NoLanguage => {}
            other => {
                assert_eq!(
                    other,
                    Read::Words("The boat leaves at 15:30\nBring your tickets".into())
                )
            }
        }
        assert_ne!(read(&vec![0x00FF_FFFF; 90_000], 300).unwrap(), Read::Words(String::new()));
    }
}
