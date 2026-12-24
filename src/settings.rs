//! Settings, kept as `name = value` lines so they're easy to edit by hand.
//! Anything missing or unreadable falls back to its default.

use crate::motion::Feel;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Edge,
    Floating,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub look: Look,
    pub feel: Feel,
    /// Show the song without having to open the island.
    pub show_song: bool,
    /// Minutes to choose from in the menu.
    pub timers: Vec<u32>,
    /// Windows' name for the screen to use, or `None` for the main one.
    pub screen: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            look: Look::Edge,
            feel: Feel::default(),
            show_song: true,
            timers: vec![1, 5, 10, 25],
            screen: None,
        }
    }
}

impl Settings {
    pub fn parse(text: &str) -> Self {
        let mut s = Self::default();
        for line in text.trim_start_matches('\u{feff}').lines() {
            let Some((name, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            let number = |low: f32, high: f32| {
                value.parse::<f32>().ok().filter(|v| v.is_finite()).map(|v| v.clamp(low, high))
            };
            match name.trim() {
                "look" if value == "floating" => s.look = Look::Floating,
                "look" if value == "edge" => s.look = Look::Edge,
                "bounce" => s.feel.bounce = number(0.0, 0.6).unwrap_or(s.feel.bounce),
                "length" => s.feel.length = number(0.1, 3.0).unwrap_or(s.feel.length),
                "song" if value == "show" => s.show_song = true,
                "song" if value == "hide" => s.show_song = false,
                "timers" => {
                    let minutes = value.split(',').filter_map(|m| m.trim().parse().ok());
                    let some: Vec<u32> =
                        minutes.filter(|m| (1..=1440).contains(m)).take(12).collect();
                    if !some.is_empty() {
                        s.timers = some;
                    }
                }
                "screen" if !value.is_empty() => s.screen = Some(value.to_owned()),
                _ => {}
            }
        }
        s
    }

    pub fn write(&self) -> String {
        let look = match self.look {
            Look::Edge => "edge",
            Look::Floating => "floating",
        };
        let song = if self.show_song { "show" } else { "hide" };
        let timers = self.timers.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
        let screen = self.screen.as_deref().unwrap_or("");
        format!(
            "# look: edge or floating\nlook = {look}\n\n\
             # bounce: 0 for none, up to 0.6\nbounce = {:.2}\n\n\
             # length: seconds, bigger is slower\nlength = {:.2}\n\n\
             # song: show, or hide to keep the island small while music plays\nsong = {song}\n\n\
             # timers: minutes to choose from in the menu\ntimers = {timers}\n\n\
             # screen: empty for the main one\nscreen = {screen}\n",
            self.feel.bounce, self.feel.length
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comes_back_the_same() {
        let s = Settings {
            look: Look::Floating,
            feel: Feel { bounce: 0.45, length: 0.6 },
            show_song: false,
            timers: vec![3, 45],
            screen: Some(r"\\.\DISPLAY2".into()),
        };
        assert_eq!(Settings::parse(&s.write()), s);
        assert_eq!(Settings::parse(&s.write().replace('\n', "\r\n")), s);
    }

    #[test]
    fn nonsense_becomes_defaults() {
        let s = Settings::parse("look = sideways\nbounce = NaN\nlength =\nhello\n= 3\nscreen =");
        assert_eq!(s, Settings::default());
    }

    #[test]
    fn numbers_stay_in_a_sane_range() {
        let s = Settings::parse("bounce = 9\nlength = 0");
        assert_eq!((s.feel.bounce, s.feel.length), (0.6, 0.1));
        assert_eq!(Settings::parse("timers = 0, 4, x, 9999, 7").timers, [4, 7]);
        assert_eq!(Settings::parse("timers = none").timers, [1, 5, 10, 25]);
    }
}
