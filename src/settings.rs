//! Settings, kept as `name = value` lines so they're easy to edit by hand.
//! Anything missing or unreadable falls back to its default.

use crate::motion::Feel;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Look {
    #[default]
    Edge,
    Floating,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Settings {
    pub look: Look,
    pub feel: Feel,
    /// Windows' name for the screen to use, or `None` for the main one.
    pub screen: Option<String>,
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
        let screen = self.screen.as_deref().unwrap_or("");
        format!(
            "# look: edge or floating\nlook = {look}\n\n\
             # bounce: 0 for none, up to 0.6\nbounce = {:.2}\n\n\
             # length: seconds, bigger is slower\nlength = {:.2}\n\n\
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
    }
}
