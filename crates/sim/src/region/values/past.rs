//! What is kept of the past: every fact for some years, then only how often each act was done
//! at each place each year.

use std::collections::BTreeSet;

use crate::catalog::Catalog;
use crate::catalog::records::Profile;
use crate::id::Id;
use crate::region::Region;
use crate::region::entity::Entity;
use crate::time::{GameTime, SECONDS_PER_DAY};

/// What facts are added up by: where, which act and in which year.
pub(in crate::region) type Summed = (Option<Id<Entity>>, Id<Profile>, u64);

/// How often an act was done at a place in a year whose facts are no longer kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Total {
    /// Where.
    pub place_id: Option<Id<Entity>>,
    /// What was done.
    pub act_profile_id: Id<Profile>,
    /// The year, counted from 1.
    pub year: u64,
    /// How many times, each member of a group who did it counted.
    pub times: u64,
}

impl Region {
    /// The acts that are only counted now, by place, act and year.
    pub fn totals(&self) -> impl Iterator<Item = Total> {
        self.totals
            .iter()
            .map(|(&(place_id, act_profile_id, year), &times)| Total {
                place_id,
                act_profile_id,
                year,
                times,
            })
    }

    // On the first day of a year, counts the facts older than the years kept and drops them.
    // Those of an act that is kept, and those still the last cause of a value, stay whole.
    pub(in crate::region) fn forget(&mut self, catalog: &Catalog, now: GameTime) {
        let Some(rules) = catalog.rules() else {
            return;
        };
        if now.day_of_year(rules.days_per_year) != 1 {
            return;
        }
        let year = u64::from(rules.days_per_year) * SECONDS_PER_DAY;
        let kept = year.saturating_mul(u64::from(rules.fact_years));
        let Some(oldest) = now.seconds().checked_sub(kept) else {
            return;
        };
        let cited: BTreeSet<_> = self
            .causes
            .values()
            .copied()
            .chain(self.pending.iter().filter_map(|&(_, _, cause, _)| cause))
            .collect();
        let totals = &mut self.totals;
        let held = self.facts.len();
        self.facts.retain(|id, fact| {
            let remembered = catalog
                .profile(fact.act_profile_id)
                .is_some_and(|act| act.kept);
            if fact.at.seconds() >= oldest || remembered || cited.contains(id) {
                return true;
            }
            let at = fact.at.year(rules.days_per_year);
            *totals
                .entry((fact.place_id, fact.act_profile_id, at))
                .or_default() += u64::from(fact.members.unwrap_or(1));
            false
        });
        self.saved &= held == self.facts.len();
    }
}

#[cfg(test)]
mod tests;
