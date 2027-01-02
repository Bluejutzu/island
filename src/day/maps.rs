//! Maps of where something is: which pieces of one are needed, where a pin goes on
//! it, and the links that open a place somewhere else.

use std::f64::consts::PI;

use crate::day::weather::At;

/// Where the pieces come from, and what has to be said about that.
pub const TILES: &str = "https://tile.openstreetmap.org";
pub const RIGHTS: &str = "https://www.openstreetmap.org/copyright";
/// How many pixels a piece has to each side.
pub const SIDE: usize = 256;
/// How large one of its pixels is on the island, so the names can still be read.
pub const FINE: f32 = 0.75;
/// How close it gets for a house, and for a town.
const HOUSE: u32 = 15;
const TOWN: u32 = 11;
/// Room for a pin between it and the edge.
const EDGE: f64 = 56.0;

/// Who opens a place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Maps {
    #[default]
    Google,
    Apple,
    Bing,
    OpenStreetMap,
}

/// Somewhere someone goes: how it's written, and where that is if it's known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stop<'a> {
    pub words: &'a str,
    pub at: Option<At>,
}

impl Stop<'_> {
    /// The words say more than the numbers, as they find the entrance and its hours.
    fn written(&self) -> String {
        match self.at {
            Some(a) if self.words.is_empty() => format!("{},{}", a.lat, a.lon),
            _ => escaped(self.words),
        }
    }
}

/// What a link may have in it.
fn escaped(words: &str) -> String {
    let mut out = String::new();
    for b in words.bytes() {
        match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

impl Maps {
    pub const ALL: &[Self] = &[Self::Google, Self::Apple, Self::Bing, Self::OpenStreetMap];
    pub const NAMES: &[&str] = &["Google Maps", "Apple Maps", "Bing Maps", "OpenStreetMap"];

    pub fn read(word: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|o| o.word() == word)
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Apple => "apple",
            Self::Bing => "bing",
            Self::OpenStreetMap => "openstreetmap",
        }
    }

    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }

    /// Opens one place, or the way from the first of them to the last.
    pub fn link(self, stops: &[Stop]) -> Option<String> {
        let last = stops.last()?;
        let all: Vec<String> = stops.iter().map(Stop::written).collect();
        let (first, there) = (&all[0], &all[all.len() - 1]);
        let between = &all[..all.len() - 1];
        Some(match (self, stops.len()) {
            (Self::Google, 1) => {
                format!("https://www.google.com/maps/search/?api=1&query={there}")
            }
            (Self::Google, _) => {
                let on = between[1..].join("%7C");
                let on = if on.is_empty() { on } else { format!("&waypoints={on}") };
                format!(
                    "https://www.google.com/maps/dir/?api=1&origin={first}&destination={there}{on}"
                )
            }
            (Self::Apple, 1) => match last.at {
                Some(a) => format!("https://maps.apple.com/?q={there}&sll={},{}", a.lat, a.lon),
                None => format!("https://maps.apple.com/?q={there}"),
            },
            (Self::Apple, _) => {
                format!("https://maps.apple.com/?saddr={first}&daddr={}", all[1..].join("+to:"))
            }
            (Self::Bing, 1) => format!("https://www.bing.com/maps?where1={there}"),
            (Self::Bing, _) => {
                let on: Vec<String> = all.iter().map(|s| format!("adr.{s}")).collect();
                format!("https://www.bing.com/maps?rtp={}", on.join("~"))
            }
            // it only knows ways between numbers, so it's the first place
            (Self::OpenStreetMap, _) => {
                format!("https://www.openstreetmap.org/search?query={first}")
            }
        })
    }
}

/// Something with a pin on a map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub at: At,
    /// It's this house, and not only somewhere in that town.
    pub exact: bool,
}

/// The part of the world a map shows. All of it is so many pixels wide, and this is
/// where the upper left corner is on that.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub zoom: u32,
    left: f64,
    top: f64,
    /// In pixels.
    pub wide: usize,
    pub high: usize,
}

/// A piece of the map, and where its corner goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub zoom: u32,
    pub x: u32,
    pub y: u32,
    pub left: i64,
    pub top: i64,
}

impl Piece {
    pub fn address(&self) -> String {
        format!("{TILES}/{}/{}/{}.png", self.zoom, self.x, self.y)
    }
}

/// How far to the right and down it is on a map of the world, from 0 to 1.
fn along(at: At) -> (f64, f64) {
    // the poles aren't on it
    let lat = (at.lat as f64).clamp(-85.0, 85.0).to_radians();
    ((at.lon as f64 + 180.0) / 360.0, (1.0 - lat.tan().asinh() / PI) / 2.0)
}

fn world(zoom: u32) -> f64 {
    SIDE as f64 * (1u64 << zoom) as f64
}

impl Frame {
    /// As close as it can be with all of them on it. `wide` and `high` are as on the island.
    pub fn of(spots: &[Spot], wide: f32, high: f32) -> Option<Self> {
        let [wide, high] = [wide, high].map(|v| (v / FINE).round().max(1.0));
        let all: Vec<_> = spots.iter().map(|s| along(s.at)).collect();
        let (mut low, mut top) = (*all.first()?, *all.first()?);
        for (x, y) in &all {
            (low.0, low.1) = (low.0.min(*x), low.1.min(*y));
            (top.0, top.1) = (top.0.max(*x), top.1.max(*y));
        }
        let closest = if spots.iter().all(|s| s.exact) { HOUSE } else { TOWN };
        let fits = |z: &u32| {
            (top.0 - low.0) * world(*z) <= (wide as f64 - 2.0 * EDGE).max(1.0)
                && (top.1 - low.1) * world(*z) <= (high as f64 - 2.0 * EDGE).max(1.0)
        };
        let zoom = (1..=closest).rev().find(fits).unwrap_or(1);
        let middle = |a: f64, b: f64| (a + b) / 2.0 * world(zoom);
        Some(Self {
            zoom,
            left: (middle(low.0, top.0) - wide as f64 / 2.0).round(),
            top: (middle(low.1, top.1) - high as f64 / 2.0).round(),
            wide: wide as usize,
            high: high as usize,
        })
    }

    /// Where that is on it, as on the island.
    pub fn place(&self, at: At) -> (f32, f32) {
        let (x, y) = along(at);
        let on = |v: f64, from: f64| (v * world(self.zoom) - from) as f32 * FINE;
        (on(x, self.left), on(y, self.top))
    }

    pub fn pieces(&self) -> Vec<Piece> {
        let (side, count) = (SIDE as i64, 1i64 << self.zoom);
        let (left, top) = (self.left as i64, self.top as i64);
        let (right, bottom) = (left + self.wide as i64 - 1, top + self.high as i64 - 1);
        let mut all = Vec::new();
        for y in top.div_euclid(side)..=bottom.div_euclid(side) {
            for x in left.div_euclid(side)..=right.div_euclid(side) {
                // there's nothing above the top, but it goes around
                if (0..count).contains(&y) {
                    all.push(Piece {
                        zoom: self.zoom,
                        x: x.rem_euclid(count) as u32,
                        y: y as u32,
                        left: x * side - left,
                        top: y * side - top,
                    });
                }
            }
        }
        all
    }
}

/// The same colour at night: what was light is dark, and water stays blue.
pub fn night([b, g, r, a]: [u8; 4]) -> [u8; 4] {
    let [r, g, b] = [r, g, b].map(|v| 1.0 - v as f32 / 255.0);
    let turned = [
        -0.574 * r + 1.43 * g + 0.144 * b,
        0.426 * r + 0.43 * g + 0.144 * b,
        0.426 * r + 1.43 * g - 0.856 * b,
    ];
    // a little lighter than the island, or it would have no edge
    let [r, g, b] = turned.map(|v| ((0.085 + 0.86 * v.clamp(0.0, 1.0)) * 255.0) as u8);
    [b, g, r, a]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(lat: f32, lon: f32) -> At {
        At { lat, lon }
    }

    #[test]
    fn opens_where_someone_wants() {
        let one = [Stop { words: "Café 1, Porto", at: None }];
        for m in Maps::ALL {
            let link = m.link(&one).unwrap();
            assert!(link.starts_with("https://") && link.contains("Caf%C3%A9%201%2C%20Porto"));
            assert!(!link.contains(' ') && m.link(&[]).is_none());
            assert_eq!(Maps::read(m.word()), Some(*m));
        }
        let three = ["A", "B&c", "D"].map(|words| Stop { words, at: None });
        let link = Maps::Google.link(&three).unwrap();
        assert!(link.ends_with("origin=A&destination=D&waypoints=B%26c"), "{link}");
        assert!(Maps::Bing.link(&three).unwrap().ends_with("adr.A~adr.B%26c~adr.D"));
        let bare = [Stop { words: "", at: Some(at(48.5, 11.25)) }];
        assert!(Maps::Google.link(&bare).unwrap().ends_with("query=48.5,11.25"));
    }

    #[test]
    fn everything_is_on_the_map() {
        let exact = |lat, lon| Spot { at: at(lat, lon), exact: true };
        let one = Frame::of(&[exact(41.14, -8.61)], 408.0, 104.0).unwrap();
        let (x, y) = one.place(at(41.14, -8.61));
        assert!((x - 204.0).abs() < 1.0 && (y - 52.0).abs() < 1.0, "{x} {y}");
        assert_eq!(one.zoom, HOUSE);
        let town = Spot { exact: false, ..exact(41.14, -8.61) };
        assert_eq!(Frame::of(&[town], 408.0, 104.0).unwrap().zoom, TOWN);
        let all = [exact(41.14, -8.61), exact(38.72, -9.14), exact(48.14, 11.58)];
        let f = Frame::of(&all, 488.0, 336.0).unwrap();
        for s in all {
            let (x, y) = f.place(s.at);
            assert!((30.0..458.0).contains(&x) && (30.0..306.0).contains(&y), "{x} {y}");
        }
        assert!(Frame::of(&[], 10.0, 10.0).is_none());
    }

    #[test]
    fn the_pieces_cover_all_of_it() {
        let spot = Spot { at: at(48.14, 11.58), exact: true };
        let f = Frame::of(&[spot], 488.0, 336.0).unwrap();
        let all = f.pieces();
        assert!(all.len() <= 20, "{}", all.len());
        let side = SIDE as i64;
        let holds = |x: i64, y: i64| {
            all.iter()
                .any(|p| (p.left..p.left + side).contains(&x) && (p.top..p.top + side).contains(&y))
        };
        let (right, bottom) = (f.wide as i64 - 1, f.high as i64 - 1);
        assert!(holds(0, 0) && holds(right, 0) && holds(0, bottom) && holds(right, bottom));
        // the well-known one of the middle of Munich
        assert_eq!(all[0].zoom, 15);
        assert!(all[0].address().starts_with("https://tile.openstreetmap.org/15/174"));
        // around the edge of the world, and at its end
        for (lat, lon) in [(0.0, 180.0), (0.0, -180.0), (90.0, 0.0), (-90.0, 0.0)] {
            let spots = [Spot { at: at(lat, lon), exact: true }];
            let f = Frame::of(&spots, 488.0, 336.0).unwrap();
            assert!(f.pieces().iter().all(|p| p.x < 1 << p.zoom && p.y < 1 << p.zoom));
        }
    }

    #[test]
    fn nights_are_dark() {
        let light = |c: [u8; 4]| c[0] as u32 + c[1] as u32 + c[2] as u32;
        let (land, words) = (night([233, 239, 242, 255]), night([40, 40, 40, 255]));
        assert!(light(land) < 200 && light(words) > 500, "{land:?} {words:?}");
        let water = night([223, 211, 170, 255]);
        assert!(water[0] > water[2], "{water:?}");
    }
}
