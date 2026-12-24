//! Where everything that can be clicked sits, and what a click lands on.
//! Measured from the top left corner of the island.

use crate::brain::View;

pub const WIDTH: f32 = 400.0;
/// What the row with the progress bar takes up, when there is one.
const ROW: f32 = 34.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Previous,
    Toggle,
    Next,
    AddMinute,
    StopTimer,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hit {
    Button(Button),
    /// How far along the progress or volume bar, from 0 to 1.
    Bar(f32),
}

/// `length` of the song in seconds, or `None` when the player doesn't say.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub length: Option<f32>,
}

impl Layout {
    pub fn height(self) -> f32 {
        if self.length.is_some() { 184.0 } else { 184.0 - ROW }
    }

    /// Middle and radius.
    pub fn button(self, b: Button) -> (f32, f32, f32) {
        let y = self.height() - 32.0;
        match b {
            Button::Previous => (140.0, y, 22.0),
            Button::Toggle => (200.0, y, 24.0),
            _ => (260.0, y, 22.0),
        }
    }

    /// Left, right and middle height of the progress bar. The rest of its row
    /// is for the times, which need more room from an hour on.
    pub fn bar(self) -> Option<(f32, f32, f32)> {
        let inset = if self.length? >= 3600.0 { 76.0 } else { 60.0 };
        Some((inset, WIDTH - inset, 112.0))
    }

    /// Where along the bar a point is, also when it's past either end.
    pub fn along(self, x: f32) -> Option<f32> {
        let (left, right, _) = self.bar()?;
        Some(((x - left) / (right - left)).clamp(0.0, 1.0))
    }

    pub fn hit(self, x: f32, y: f32) -> Option<Hit> {
        if let Some((left, right, middle)) = self.bar()
            && (left - 6.0..=right + 6.0).contains(&x)
            && (y - middle).abs() <= 12.0
        {
            return self.along(x).map(Hit::Bar);
        }
        [Button::Previous, Button::Toggle, Button::Next].into_iter().map(Hit::Button).find(|h| {
            let Hit::Button(b) = *h else { return false };
            let (bx, by, r) = self.button(b);
            (x - bx).abs() <= r + 6.0 && (y - by).abs() <= r + 4.0
        })
    }
}

/// Left and right end of the volume bar, and its middle height.
pub const VOLUME_BAR: (f32, f32, f32) = (50.0, 246.0, 23.0);

/// Left and right end of the open timer's buttons. Both run from 24 to 68.
pub fn timer_button(b: Button) -> (f32, f32) {
    if b == Button::AddMinute { (164.0, 250.0) } else { (260.0, 330.0) }
}

/// Where along the bar of this view a point is, also when it's past either end.
pub fn along(view: View, x: f32) -> Option<f32> {
    match view {
        View::Player(layout) => layout.along(x),
        View::Volume => {
            let (left, right, _) = VOLUME_BAR;
            Some(((x - left) / (right - left)).clamp(0.0, 1.0))
        }
        _ => None,
    }
}

pub fn hit(view: View, x: f32, y: f32) -> Option<Hit> {
    match view {
        View::Player(layout) => layout.hit(x, y),
        View::Volume => {
            let (left, right, middle) = VOLUME_BAR;
            let on = (left - 6.0..=right + 6.0).contains(&x) && (y - middle).abs() <= 14.0;
            along(view, x).filter(|_| on).map(Hit::Bar)
        }
        View::TimerOpen => [Button::AddMinute, Button::StopTimer]
            .into_iter()
            .find(|b| {
                let (left, right) = timer_button(*b);
                (left - 4.0..=right + 4.0).contains(&x) && (20.0..=72.0).contains(&y)
            })
            .map(Hit::Button),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clicks_land_where_things_are() {
        for length in [None, Some(200.0), Some(9000.0)] {
            let l = Layout { length };
            for b in [Button::Previous, Button::Toggle, Button::Next] {
                let (x, y, r) = l.button(b);
                assert!(y + r < l.height());
                for (dx, dy) in [(0.0, 0.0), (r - 1.0, 0.0), (0.0, 1.0 - r)] {
                    assert_eq!(l.hit(x + dx, y + dy), Some(Hit::Button(b)));
                }
            }
            assert_eq!(l.hit(40.0, 40.0), None);
        }
    }

    #[test]
    fn the_bar_runs_from_end_to_end() {
        let l = Layout { length: Some(200.0) };
        assert_eq!(l.hit(60.0, 112.0), Some(Hit::Bar(0.0)));
        assert_eq!(l.hit(200.0, 105.0), Some(Hit::Bar(0.5)));
        assert_eq!(l.hit(344.0, 112.0), Some(Hit::Bar(1.0)));
        assert_eq!(l.hit(200.0, 95.0), None);
        assert_eq!(l.along(-500.0), Some(0.0));
        assert_eq!(Layout { length: None }.along(200.0), None);
    }

    #[test]
    fn other_views_have_their_own() {
        assert_eq!(hit(View::Volume, 148.0, 23.0), Some(Hit::Bar(0.5)));
        assert_eq!(hit(View::Volume, 20.0, 23.0), None);
        assert_eq!(hit(View::TimerOpen, 200.0, 46.0), Some(Hit::Button(Button::AddMinute)));
        assert_eq!(hit(View::TimerOpen, 300.0, 46.0), Some(Hit::Button(Button::StopTimer)));
        assert_eq!(hit(View::TimerOpen, 60.0, 46.0), None);
        assert_eq!(hit(View::Rest, 50.0, 6.0), None);
    }
}
