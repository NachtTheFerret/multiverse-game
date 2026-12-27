//! Profiles: what an inhabitant needs, and how often, from every source that acts on them.
//!
//! A source is anything that shapes a life: the world does not know what it stands for. It may
//! give needs, remove some, or change their rhythm. Removing wins over giving, and changes of
//! one rhythm add up, so the order of the sources never matters.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::ledger::GoodId;

// However many sources push a rhythm, it stays between a quarter and four times its base.
const LOWEST_PERCENT: i64 = 25;
const HIGHEST_PERCENT: i64 = 400;

/// A need of the world, by its rank in the list of needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct NeedId(usize);

impl NeedId {
    /// The need of that rank.
    pub const fn new(rank: usize) -> Self {
        Self(rank)
    }

    /// Its rank.
    pub const fn index(self) -> usize {
        self.0
    }
}

/// A source of the world, by its rank in the list of sources.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct SourceId(usize);

impl SourceId {
    /// The source of that rank.
    pub const fn new(rank: usize) -> Self {
        Self(rank)
    }

    /// Its rank.
    pub const fn index(self) -> usize {
        self.0
    }
}

/// How a need is satisfied. A new way is a new rule; a new need of a known way is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Satisfaction {
    /// One unit of a good is taken from the stock of the place, at once.
    Take(GoodId),
    /// Time is spent at home.
    Rest {
        /// How long, in seconds, before any source changes it.
        lasts: u64,
    },
}

/// Something an inhabitant may be unable to do without.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NeedKind {
    /// Its name.
    pub name: String,
    /// How it is satisfied.
    pub by: Satisfaction,
    /// Seconds after which it is wanted again, before any source changes it.
    pub every: u64,
}

/// What a source does to the rhythm of a need, in percent of its base.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Rhythm {
    /// The need.
    pub need: NeedId,
    /// Added to the time before it is wanted again: positive means less often.
    pub every: i32,
    /// Added to the time a rest lasts.
    pub lasts: i32,
}

/// Something that acts on the needs of an inhabitant.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Source {
    /// Its name.
    pub name: String,
    /// Needs it gives.
    pub gives: Vec<NeedId>,
    /// Needs it takes away, whoever gives them.
    pub removes: Vec<NeedId>,
    /// Rhythms it changes, for whoever has the need.
    pub rhythms: Vec<Rhythm>,
}

/// One need of one inhabitant, at their own rhythm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Demand {
    /// The need.
    pub need: NeedId,
    /// Seconds after which it is wanted again.
    pub every: u64,
    /// Seconds a rest lasts; 0 for what is taken at once.
    pub lasts: u64,
}

fn scaled(base: u64, added: i64) -> u64 {
    let percent = (100 + added).clamp(LOWEST_PERCENT, HIGHEST_PERCENT);
    base * percent.unsigned_abs() / 100
}

// The demands that come out of the sources acting together, by rank of need.
pub(super) fn combine(
    kinds: &[NeedKind],
    sources: &[Source],
    acting: &BTreeSet<SourceId>,
) -> Vec<Demand> {
    let acting = || acting.iter().map(|id| &sources[id.0]);
    let removed: BTreeSet<NeedId> = acting().flat_map(|source| source.removes.clone()).collect();
    let given: BTreeSet<NeedId> = acting().flat_map(|source| source.gives.clone()).collect();
    let mut changes: BTreeMap<NeedId, (i64, i64)> = BTreeMap::new();
    for rhythm in acting().flat_map(|source| &source.rhythms) {
        let change = changes.entry(rhythm.need).or_default();
        change.0 += i64::from(rhythm.every);
        change.1 += i64::from(rhythm.lasts);
    }
    given
        .difference(&removed)
        .map(|&need| {
            let kind = &kinds[need.0];
            let (every, lasts) = changes.get(&need).copied().unwrap_or_default();
            let base = match kind.by {
                Satisfaction::Take(_) => 0,
                Satisfaction::Rest { lasts } => lasts,
            };
            Demand {
                need,
                every: scaled(kind.every, every),
                lasts: scaled(base, lasts),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
