//! "Now", for the tools that show times relative to it: the real time in the app, a fixed time in
//! tests and scenes so their wording never changes.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub use swiss_core::when::DESIGN_NOW;

/// How often a page showing relative times redraws, so "9 minutes ago" stays true.
pub const REFRESH: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Clock {
    /// Windows' clock.
    System,
    /// Always this many Unix seconds.
    Fixed(i64),
}

impl Clock {
    /// The time the canvas assumes: 17 Dec 2026, 18:30 UTC.
    pub const DESIGN: Clock = Clock::Fixed(DESIGN_NOW);

    /// Unix seconds.
    pub fn now(self) -> i64 {
        match self {
            Clock::System => SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs() as i64),
            Clock::Fixed(at) => at,
        }
    }

    /// Unix milliseconds.
    pub fn now_ms(self) -> u64 {
        match self {
            Clock::System => SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64),
            Clock::Fixed(at) => at.max(0) as u64 * 1000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_is_fixed_and_system_is_recent() {
        assert_eq!(Clock::DESIGN.now(), 1_797_532_200);
        assert!(Clock::System.now() > 1_700_000_000);
    }

    #[test]
    fn tests_and_scenes_use_the_design_time() {
        assert_eq!(crate::State::default().clock, Clock::DESIGN);
    }
}
