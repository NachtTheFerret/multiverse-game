//! A trip from a place to another. Whatever moves, the same trip describes it, and its position
//! follows from its two dates: nothing is computed while it is on its way.

use serde::{Deserialize, Serialize};

use super::PlaceId;
use crate::time::{GameTime, SECONDS_PER_DAY};

const SECONDS_PER_HOUR: u64 = SECONDS_PER_DAY / 24;

/// A point of the system, seen from above.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    /// Eastwards.
    pub x: i64,
    /// Northwards.
    pub y: i64,
}

impl Point {
    /// Distance to another point, in whole units, rounded down.
    pub fn distance(self, other: Self) -> u64 {
        let x = u128::from(self.x.abs_diff(other.x));
        let y = u128::from(self.y.abs_diff(other.y));
        u64::try_from((x * x + y * y).isqrt()).expect("points of a checked setup are close")
    }
}

/// How long it takes to cover a distance at a speed given per hour: at least one second.
pub fn duration(distance: u64, per_hour: u64) -> u64 {
    (distance * SECONDS_PER_HOUR).div_ceil(per_hour).max(1)
}

/// A journey: where from, where to, and when.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trip<End = PlaceId> {
    /// What is left.
    pub from: End,
    /// What is aimed at.
    pub to: End,
    /// Date of departure.
    pub departed: GameTime,
    /// Date of arrival.
    pub arrives: GameTime,
}

impl<End> Trip<End> {
    /// Where the traveller is at a date, on the straight line between the two ends.
    pub fn position(&self, from: Point, to: Point, at: GameTime) -> Point {
        let whole = self.arrives.seconds() - self.departed.seconds();
        let done = at.seconds().saturating_sub(self.departed.seconds());
        let done = i128::from(done.min(whole));
        let between = |start: i64, end: i64| {
            let covered = i128::from(end - start) * done / i128::from(whole.max(1));
            start + i64::try_from(covered).expect("a part of a way is no longer than the way")
        };
        Point {
            x: between(from.x, to.x),
            y: between(from.y, to.y),
        }
    }
}

#[cfg(test)]
mod tests;
