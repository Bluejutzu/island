//! Asks Windows where the PC is, and Open-Meteo for the weather there, only for
//! those who want that on the island.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use island::day::weather::{At, Forecast, Near, Place, Quality, address, address_of_air};
use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator};
use windows::Foundation::TimeSpan;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Globalization::{GetLocaleInfoEx, LOCALE_IMEASURE, LOCALE_RETURN_NUMBER};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{PCWSTR, Result};

use crate::win::draw::window::WEATHER_MESSAGE;
use crate::win::program::update::{TOO_MANY, get};

/// More than any answer needs.
const MOST: usize = 1 << 20;
/// How long whoever says it's too much is left alone.
const REST: Duration = Duration::from_secs(15 * 60);
/// Where the PC was so many seconds ago is good enough, and finding it may take
/// this long.
const OLD: i64 = 10 * 60;
const WAIT: i64 = 20;

#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    /// With what it's called there, if that's known.
    Weather(Forecast, String),
    /// Windows doesn't say where the PC is.
    Nowhere,
    /// No internet, or no answer.
    Nothing,
}

/// The last one is whether the air there is wanted as well.
pub type Asked = (Place, Near, bool);

pub struct Lookout {
    ask: Sender<(Asked, At, String)>,
    tell: Sender<(Asked, Told)>,
    pub found: Receiver<(Asked, Told)>,
    window: isize,
}

fn wake(window: isize) {
    let window = HWND(window as *mut _);
    let _ = unsafe { PostMessageW(Some(window), WEATHER_MESSAGE, WPARAM(0), LPARAM(0)) };
}

impl Lookout {
    /// The window gets a `WEATHER_MESSAGE` with each answer.
    pub fn new(window: HWND) -> Self {
        let (ask, asked) = channel::<(Asked, At, String)>();
        let (tell, found) = channel();
        let window = window.0 as isize;
        let answers = tell.clone();
        std::thread::spawn(move || {
            let mut rests: Option<Instant> = None;
            while let Ok((what, at, name)) = asked.recv() {
                let may = rests.is_none_or(|since| since.elapsed() > REST);
                let answer = if may { get(&address(at), MOST).map(Some) } else { Ok(None) };
                if answer.as_ref().is_err_and(|e| e.code() == TOO_MANY) {
                    rests = Some(Instant::now());
                }
                let mut forecast = answer.ok().flatten().and_then(|a| Forecast::read(&a));
                if let Some(f) = forecast.as_mut().filter(|_| what.2) {
                    f.air = get(&address_of_air(at), MOST).ok().and_then(|a| Quality::read(&a));
                }
                let told = forecast.map_or(Told::Nothing, |f| Told::Weather(f, name));
                if answers.send((what, told)).is_err() {
                    return;
                }
                wake(window);
            }
        });
        Self { ask, tell, found, window }
    }

    pub fn ask(&self, place: Place, near: Near, air: bool) {
        let what = (place, near, air);
        match what.0.clone() {
            Place::Set { at, name } => _ = self.ask.send((what, at, name)),
            Place::Here => {
                // Windows may ask first, and that can take as long as it likes
                let (ask, tell, window) = (self.ask.clone(), self.tell.clone(), self.window);
                std::thread::spawn(move || match here() {
                    Ok(Some(at)) => {
                        // no more than this leaves the thread
                        let (at, name) = near.told(at);
                        let _ = ask.send((what, at, name));
                    }
                    _ => {
                        let _ = tell.send((what, Told::Nowhere));
                        wake(window);
                    }
                });
            }
        }
    }
}

/// Where the PC is, or `None` if nobody may know.
fn here() -> Result<Option<At>> {
    if Geolocator::RequestAccessAsync()?.join()? != GeolocationAccessStatus::Allowed {
        return Ok(None);
    }
    let seconds = |s: i64| TimeSpan { duration: s * 10_000_000 };
    let found =
        Geolocator::new()?.GetGeopositionAsyncWithAgeAndTimeout(seconds(OLD), seconds(WAIT))?;
    let at = found.join()?.Coordinate()?.Point()?.Position()?;
    Ok(At::new(at.Latitude as f32, at.Longitude as f32))
}

/// Windows is set to miles and degrees Fahrenheit.
pub fn is_american() -> bool {
    let mut out = [0u16; 2];
    let what = LOCALE_IMEASURE | LOCALE_RETURN_NUMBER;
    unsafe { GetLocaleInfoEx(PCWSTR::null(), what, Some(&mut out)) };
    out[0] == 1
}
