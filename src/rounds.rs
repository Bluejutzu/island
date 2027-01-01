//! Whether the main loop still goes round, and what it's doing. Another thread asks for
//! that while the loop may be stuck, so it never waits for it.

use std::fmt::Display;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// A round that takes longer is stuck.
pub const LONG: Duration = Duration::from_secs(5);

struct Round {
    since: Option<Instant>,
    does: String,
    told: bool,
}

pub struct Rounds(Mutex<Round>);

impl Default for Rounds {
    fn default() -> Self {
        Self::new()
    }
}

impl Rounds {
    pub const fn new() -> Self {
        Self(Mutex::new(Round { since: None, does: String::new(), told: false }))
    }

    fn round(&self) -> MutexGuard<'_, Round> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn begin(&self, now: Instant) {
        self.round().since = Some(now);
    }

    pub fn does(&self, what: impl Display) {
        let what = what.to_string();
        self.round().does = what;
    }

    pub fn is_on(&self) -> bool {
        self.round().since.is_some()
    }

    /// The round is over. Says so if it was stuck.
    pub fn end(&self, now: Instant) -> Option<String> {
        let mut round = self.round();
        let since = round.since.take()?;
        let told = std::mem::take(&mut round.told);
        told.then(|| format!("goes on after {:.1} s", (now - since).as_secs_f32()))
    }

    /// What to say about a round that takes too long, once. For the other thread.
    pub fn stuck(&self, now: Instant) -> Option<String> {
        // whoever holds it is just doing something, and so isn't stuck
        let mut round = self.0.try_lock().ok()?;
        let long = now.saturating_duration_since(round.since?);
        if long < LONG || round.told {
            return None;
        }
        round.told = true;
        Some(format!("stuck for {} s: {}", long.as_secs(), round.does))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(start: Instant, seconds: f32) -> Instant {
        start + Duration::from_secs_f32(seconds)
    }

    #[test]
    fn says_once_that_it_is_stuck_and_when_it_goes_on() {
        let (rounds, start) = (Rounds::new(), Instant::now());
        rounds.begin(start);
        rounds.does("looks around");
        rounds.does(format_args!("handles message {:#06x}", 0x201));
        assert_eq!(rounds.stuck(after(start, 4.9)), None);
        let line = rounds.stuck(after(start, 5.1));
        assert_eq!(line.as_deref(), Some("stuck for 5 s: handles message 0x0201"));
        assert_eq!(rounds.stuck(after(start, 9.0)), None);
        let line = rounds.end(after(start, 7.25));
        assert_eq!(line.as_deref(), Some("goes on after 7.2 s"));
        assert_eq!(rounds.end(after(start, 8.0)), None);
    }

    #[test]
    fn rests_and_short_rounds_are_nothing_to_speak_of() {
        let (rounds, start) = (Rounds::new(), Instant::now());
        assert_eq!(rounds.stuck(after(start, 60.0)), None);
        rounds.begin(start);
        assert!(rounds.is_on());
        assert_eq!(rounds.end(after(start, 0.1)), None);
        assert!(!rounds.is_on());
        assert_eq!(rounds.stuck(after(start, 60.0)), None);
        // the alarm of the last round may come when the next one just began
        rounds.begin(after(start, 60.0));
        assert_eq!(rounds.stuck(after(start, 60.1)), None);
        assert_eq!(rounds.end(after(start, 60.2)), None);
    }

    #[test]
    fn never_waits_for_the_loop() {
        let (rounds, start) = (Rounds::new(), Instant::now());
        rounds.begin(start);
        let held = rounds.round();
        assert_eq!(rounds.stuck(after(start, 6.0)), None);
        drop(held);
        assert!(rounds.stuck(after(start, 6.0)).is_some());
    }
}
