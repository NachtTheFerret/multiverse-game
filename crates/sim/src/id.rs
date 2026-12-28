//! Identifiers: 24 bits for the region that created the thing, 40 bits for a counter of that
//! region. An identifier is never used twice and never changes, even when its thing travels.

use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use thiserror::Error;

const COUNTER_BITS: u32 = 40;
const COUNTER_MAX: u64 = (1 << COUNTER_BITS) - 1;

/// A number that cannot be a region.
#[derive(Debug, Error, PartialEq, Eq)]
#[error("region {0} does not fit in 24 bits")]
pub struct RegionOutOfRange(pub u32);

/// A part of the world computed on its own: one star system.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct RegionId(u32);

impl RegionId {
    /// The highest region that fits in an identifier.
    pub const MAX: u32 = (1 << 24) - 1;

    /// The region with that number.
    pub const fn new(number: u32) -> Result<Self, RegionOutOfRange> {
        if number > Self::MAX {
            return Err(RegionOutOfRange(number));
        }
        Ok(Self(number))
    }

    /// The number of the region.
    pub const fn number(self) -> u32 {
        self.0
    }
}

impl TryFrom<u32> for RegionId {
    type Error = RegionOutOfRange;

    fn try_from(number: u32) -> Result<Self, Self::Error> {
        Self::new(number)
    }
}

impl From<RegionId> for u32 {
    fn from(region: RegionId) -> Self {
        region.0
    }
}

/// The identifier of a `T`. The type keeps an identifier of a tag from naming a profile.
pub struct Id<T> {
    bits: u64,
    of: PhantomData<fn() -> T>,
}

impl<T> Id<T> {
    /// The identifier a region gives to its `counter`-th thing.
    pub fn new(region: RegionId, counter: u64) -> Self {
        // 40 bits hold a thousand billion things per region: going past them is a bug.
        assert!(
            counter <= COUNTER_MAX,
            "an identifier counter past 40 bits is a bug"
        );
        Self::from_bits(u64::from(region.number()) << COUNTER_BITS | counter)
    }

    /// The identifier written as one number.
    pub const fn from_bits(bits: u64) -> Self {
        Self {
            bits,
            of: PhantomData,
        }
    }

    /// The identifier as one number.
    pub const fn bits(self) -> u64 {
        self.bits
    }

    /// The region that created the thing.
    pub fn region(self) -> RegionId {
        // The 24 highest bits of a u64 always fit.
        RegionId(u32::try_from(self.bits >> COUNTER_BITS).expect("24 bits fit in a u32"))
    }

    /// The number of the thing within its region.
    pub const fn counter(self) -> u64 {
        self.bits & COUNTER_MAX
    }
}

// Written by hand: deriving them would ask `T` to have them too.
impl<T> Clone for Id<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Id<T> {}
impl<T> PartialEq for Id<T> {
    fn eq(&self, other: &Self) -> bool {
        self.bits == other.bits
    }
}
impl<T> Eq for Id<T> {}
impl<T> PartialOrd for Id<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl<T> Ord for Id<T> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.bits.cmp(&other.bits)
    }
}
impl<T> Hash for Id<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.bits.hash(state);
    }
}
impl<T> fmt::Debug for Id<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.region().number(), self.counter())
    }
}
impl<T> Serialize for Id<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u64(self.bits)
    }
}
impl<'de, T> Deserialize<'de> for Id<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        u64::deserialize(deserializer).map(Self::from_bits)
    }
}

#[cfg(test)]
mod tests;
