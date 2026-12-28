//! The value of a property: a whole number of thousandths of a point. No rule uses decimals.

use std::fmt;

use serde::{Deserialize, Serialize};

const PER_POINT: i64 = 1_000;

/// A property value, in thousandths of a point. A bar goes from -100 to 100 points.
/// An overflow stops the program: it could only be a bug, and would corrupt the world.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Value(i64);

impl Value {
    /// No point at all.
    pub const ZERO: Self = Self(0);

    /// The value of that many whole points, or `None` if it is too large to hold.
    pub const fn from_points(points: i64) -> Option<Self> {
        match points.checked_mul(PER_POINT) {
            Some(thousandths) => Some(Self(thousandths)),
            None => None,
        }
    }

    /// The value of that many thousandths of a point.
    pub const fn from_thousandths(thousandths: i64) -> Self {
        Self(thousandths)
    }

    /// The value in thousandths of a point.
    pub const fn thousandths(self) -> i64 {
        self.0
    }

    /// The sum of two values.
    pub fn plus(self, other: Self) -> Self {
        let sum = self.0.checked_add(other.0);
        Self(sum.expect("a value past its largest number is a bug"))
    }

    /// The difference of two values.
    pub fn minus(self, other: Self) -> Self {
        let difference = self.0.checked_sub(other.0);
        Self(difference.expect("a value past its smallest number is a bug"))
    }
}

/// Points with only the decimals they need: `40`, `13.596`, `-0.5`.
impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let per_point = PER_POINT.unsigned_abs();
        let size = self.0.unsigned_abs();
        let sign = if self.0 < 0 { "-" } else { "" };
        write!(f, "{sign}{}", size / per_point)?;
        let thousandths = size % per_point;
        if thousandths != 0 {
            let decimals = format!("{thousandths:03}");
            write!(f, ".{}", decimals.trim_end_matches('0'))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
