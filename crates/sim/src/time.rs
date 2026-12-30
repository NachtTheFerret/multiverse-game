//! Game time: whole seconds since the world was born.

use serde::{Deserialize, Serialize};

/// Seconds in one day of game time.
pub const SECONDS_PER_DAY: u64 = 86_400;
/// Seconds in a year of the length a world has unless its rules say otherwise, for tools
/// that run a number of years.
pub const SECONDS_PER_YEAR: u64 = SECONDS_PER_DAY * 364;

// No trip, crossing or wait is dated further than this many seconds away, some thirty million
// years: a date past it has no sense.
pub(crate) const LONGEST: u64 = 1 << 50;

/// A date of the world, in seconds since its birth.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GameTime(u64);

impl GameTime {
    /// The birth of the world.
    pub const START: Self = Self(0);

    /// The date that many seconds after the birth of the world.
    pub const fn from_seconds(seconds: u64) -> Self {
        Self(seconds)
    }

    /// Seconds since the birth of the world.
    pub const fn seconds(self) -> u64 {
        self.0
    }

    /// The date `seconds` later.
    pub fn after(self, seconds: u64) -> Self {
        let later = self.0.checked_add(seconds);
        // Overflow would take billions of centuries: it can only be a bug.
        Self(later.expect("a date past the end of game time is a bug"))
    }

    /// Year of this date, counted from 1, in a world with years of that many days.
    pub fn year(self, days_per_year: u16) -> u64 {
        self.0 / (SECONDS_PER_DAY * u64::from(days_per_year)) + 1
    }

    /// Day within the year of this date, counted from 1.
    pub fn day_of_year(self, days_per_year: u16) -> u64 {
        self.0 % (SECONDS_PER_DAY * u64::from(days_per_year)) / SECONDS_PER_DAY + 1
    }
}

#[cfg(test)]
mod tests;
