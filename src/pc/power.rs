//! When the battery is worth a mention.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Power {
    pub percent: u8,
    pub plugged: bool,
}

impl Power {
    const LOW: [u8; 2] = [20, 10];

    pub fn low(&self) -> bool {
        !self.plugged && self.percent <= Self::LOW[0]
    }

    /// Plugged in or out, or just now down to 20 or 10 percent.
    pub fn is_news(&self, before: &Power) -> bool {
        let fell = |to: u8| before.percent > to && self.percent <= to;
        self.plugged != before.plugged || (!self.plugged && Self::LOW.into_iter().any(fell))
    }

    pub fn words(&self) -> String {
        let what = if self.plugged {
            "Plugged in"
        } else if self.low() {
            "Battery low"
        } else {
            "On battery"
        };
        format!("{what}, {}%", self.percent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaks_up_only_when_it_matters() {
        let on = |percent, plugged| Power { percent, plugged };
        assert!(on(50, true).is_news(&on(50, false)));
        assert!(!on(49, false).is_news(&on(50, false)));
        assert!(on(20, false).is_news(&on(21, false)));
        assert!(!on(19, false).is_news(&on(20, false)));
        assert!(on(8, false).is_news(&on(12, false)));
        assert!(!on(20, true).is_news(&on(21, true)));
        assert_eq!(on(20, false).words(), "Battery low, 20%");
        assert_eq!(on(20, true).words(), "Plugged in, 20%");
    }
}
