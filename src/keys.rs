//! The keys that open the island from anywhere, and getting around on it with the
//! arrows.

use crate::places::{Area, Hit};

/// Windows' numbers for keys that aren't letters or digits.
const NAMED: [(&str, u16); 14] = [
    ("Space", 0x20),
    ("Page up", 0x21),
    ("Page down", 0x22),
    ("End", 0x23),
    ("Home", 0x24),
    ("Left", 0x25),
    ("Up", 0x26),
    ("Right", 0x27),
    ("Down", 0x28),
    ("Insert", 0x2D),
    ("Plus", 0xBB),
    ("Comma", 0xBC),
    ("Minus", 0xBD),
    ("Period", 0xBE),
];
const F1: u16 = 0x70;

/// Some keys held, and one pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub win: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// Windows' number for it.
    pub key: u16,
}

impl Shortcut {
    /// Nobody else uses these, and they type nothing on any keyboard.
    pub const USUAL: Self = Self { win: true, ctrl: false, alt: true, shift: false, key: 0x49 };

    fn name(self) -> Option<String> {
        match self.key {
            0x30..=0x39 | 0x41..=0x5A => char::from_u32(self.key as u32).map(String::from),
            F1..=0x87 => Some(format!("F{}", self.key - F1 + 1)),
            k => NAMED.iter().find(|(_, key)| *key == k).map(|(n, _)| n.to_string()),
        }
    }

    /// Whether it can be one. It would take a letter away from everyone if it
    /// came without another key.
    pub fn fits(self) -> bool {
        let held = self.win || self.ctrl || self.alt;
        self.name().is_some() && (held || (F1..=0x87).contains(&self.key))
    }

    /// `win + alt + i`, however that's written.
    pub fn parse(text: &str) -> Option<Self> {
        let mut s = Self { win: false, ctrl: false, alt: false, shift: false, key: 0 };
        for word in text.split('+').map(str::trim) {
            match word.to_lowercase().as_str() {
                "win" | "windows" => s.win = true,
                "ctrl" | "control" | "strg" => s.ctrl = true,
                "alt" => s.alt = true,
                "shift" => s.shift = true,
                w if s.key == 0 => s.key = Self::key(w)?,
                _ => return None,
            }
        }
        s.fits().then_some(s)
    }

    fn key(word: &str) -> Option<u16> {
        if let Some((_, k)) = NAMED.iter().find(|(n, _)| n.eq_ignore_ascii_case(word)) {
            return Some(*k);
        }
        let mut letters = word.chars();
        match (letters.next()?.to_ascii_uppercase(), letters.as_str()) {
            (c, "") if c.is_ascii_alphanumeric() => Some(c as u16),
            ('F', n) => n.parse().ok().filter(|n| (1..=24).contains(n)).map(|n: u16| F1 + n - 1),
            _ => None,
        }
    }

    /// As it's shown and saved.
    pub fn write(self) -> String {
        let held =
            [(self.win, "Win"), (self.ctrl, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")];
        let mut all: Vec<_> =
            held.iter().filter(|(on, _)| *on).map(|(_, n)| n.to_string()).collect();
        all.extend(self.name());
        all.join(" + ")
    }
}

/// Where an arrow goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Left,
    Up,
    Right,
    Down,
}

/// The next one that way from `from`, or `None` at the end of the page.
pub fn towards(all: &[(Hit, Area)], from: Area, way: Way) -> Option<Hit> {
    let (x, y) = from.middle();
    let far = |a: &Area| {
        // how far along, and how far off to the side
        let (dx, dy) = (a.middle().0 - x, a.middle().1 - y);
        // what lies above or below is close however wide it is
        let beside = (a.left - x).max(x - a.right).max(0.0);
        let (along, off) = match way {
            Way::Left => (-dx, dy.abs()),
            Way::Right => (dx, dy.abs()),
            Way::Up => (-dy, beside),
            Way::Down => (dy, beside),
        };
        // something on the next row isn't to the right of this
        let same = matches!(way, Way::Up | Way::Down) || off < 20.0;
        (along > 4.0 && same).then_some(along + 2.0 * off)
    };
    all.iter()
        .filter_map(|(h, a)| far(a).map(|d| (h, d)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(h, _)| *h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brain::View;
    use crate::places::{Button, Layout, Page, Slider, stops};
    use crate::settings::Extras;

    #[test]
    fn a_shortcut_reads_what_it_writes() {
        let usual = Shortcut::USUAL;
        assert_eq!(usual.write(), "Win + Alt + I");
        assert_eq!(Shortcut::parse("alt+WIN+i"), Some(usual));
        for text in ["Ctrl + Shift + F12", "F9", "Win + Ctrl + Alt + Shift + 7", "Ctrl + Page up"] {
            assert_eq!(Shortcut::parse(text).unwrap().write(), text);
        }
        for text in
            ["", "i", "Shift + I", "Alt", "Ctrl + ", "Ctrl + I + J", "Ctrl + F25", "Ctrl + ß"]
        {
            assert_eq!(Shortcut::parse(text), None, "{text}");
        }
    }

    #[test]
    fn arrows_go_where_they_point() {
        let page = Page::Player(Layout::new(Some(200.0), true, Extras::default()));
        let all = stops(View::Open(page));
        let from = |b: Button| all.iter().find(|(h, _)| *h == Hit::Button(b)).unwrap().1;
        let go = |b, way| towards(&all, from(b), way);
        assert_eq!(go(Button::Toggle, Way::Right), Some(Hit::Button(Button::Next)));
        assert_eq!(go(Button::Toggle, Way::Left), Some(Hit::Button(Button::Previous)));
        assert_eq!(go(Button::Toggle, Way::Up), Some(Hit::Bar(Slider::Progress, 0.0)));
        assert_eq!(go(Button::Toggle, Way::Down), None);
        assert_eq!(go(Button::Genius, Way::Right), None);
    }

    /// From anywhere to anywhere, or something could only be clicked.
    #[test]
    fn arrows_reach_everything() {
        let player = |e| Page::Player(Layout::new(Some(200.0), true, e));
        let controls =
            Page::Controls { volume: true, light: true, apps: 4, microphone: true, gadgets: true };
        let pages = [player(Extras::default()), player(Extras::NONE), controls, Page::Clock(4)];
        let more = [Page::Shelf(5), Page::Going(4), Page::Running { stopwatch: true }];
        for page in pages.into_iter().chain(more) {
            let all = stops(View::Open(page));
            for (start, _) in &all {
                let mut seen = vec![*start];
                let mut at = 0;
                while let Some(h) = seen.get(at).copied() {
                    let from = all.iter().find(|(o, _)| *o == h).unwrap().1;
                    for way in [Way::Left, Way::Up, Way::Right, Way::Down] {
                        if let Some(next) = towards(&all, from, way)
                            && !seen.contains(&next)
                        {
                            seen.push(next);
                        }
                    }
                    at += 1;
                }
                let missing: Vec<_> = all.iter().filter(|(h, _)| !seen.contains(h)).collect();
                assert!(missing.is_empty(), "{page:?} from {start:?}: {missing:?}");
            }
        }
    }
}
