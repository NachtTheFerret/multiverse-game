//! Zones of space around an entity, which slow those who cross them or let no one through. A
//! zone goes where its entity goes, and may only be there at times.

use serde::{Deserialize, Serialize};

use crate::catalog::records::{Effect, Property};
use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::{EntityError, Region};
use crate::time::GameTime;

/// A disc around an entity, or a ring when it has an inner bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Zone {
    /// From how far of the entity it reaches, in metres.
    pub inner: u64,
    /// Up to how far, in metres.
    pub outer: u64,
    /// The share of its speed, in percent, a ship keeps in it. Zero lets no one through.
    pub pace: u8,
    /// The chance in percent, for a day spent in it, that harm is done.
    pub danger: u8,
    /// The effect put on the ship and those aboard when it is.
    pub effect_id: Option<Id<Effect>>,
    /// A number of the ship that takes that much percent off the slowing and the danger.
    pub eased_by: Option<Id<Property>>,
    /// The mean size of the rocks of a field, counted as the size of ships is. Zero for what
    /// is no field.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub rock: u32,
    /// The effect put instead when the rock struck is larger than the ship.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crush_id: Option<Id<Effect>>,
    /// The points a shock here takes from the shield and hull of a ship; by a rock of the mean
    /// size in a field. Zero wears nothing.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub damage: u32,
    /// When it first is there.
    pub starts: GameTime,
    /// How long it stays each time, in seconds; for good without it.
    pub lasts: Option<u64>,
    /// How often it comes back, in seconds from one start to the next.
    pub every: Option<u64>,
}

// What is left out of a save.
fn is_zero(rock: &u32) -> bool {
    *rock == 0
}

impl Zone {
    // How many times a day spent in it a ship of that size may be struck: once, and once more
    // for each time it is as large as the rocks of the field, up to the most.
    pub(in crate::region) fn strikes(&self, size: u64, most: u64) -> u64 {
        match u64::from(self.rock) {
            0 => 1,
            rock => (1 + size / rock).min(most.max(1)),
        }
    }

    // Whether it is there at any moment from one date to another, however short it stays.
    pub(in crate::region) fn is_there_during(&self, from: GameTime, to: GameTime) -> bool {
        if self.is_there(from) {
            return true;
        }
        // The first start from `from` on.
        let gone = from.seconds().saturating_sub(self.starts.seconds());
        let next = match self.every {
            _ if from < self.starts => Some(self.starts.seconds()),
            Some(every) if every > 0 => Some(from.seconds().saturating_add(every - gone % every)),
            _ => None,
        };
        next.is_some_and(|next| next <= to.seconds())
    }

    /// Whether it is there at that date.
    pub fn is_there(&self, at: GameTime) -> bool {
        recurring(self.starts, self.lasts, self.every, at)
    }
}

// Whether what starts on a date, lasts a while and comes back is there.
pub(crate) fn recurring(
    starts: GameTime,
    lasts: Option<u64>,
    every: Option<u64>,
    at: GameTime,
) -> bool {
    if at < starts {
        return false;
    }
    let since = at.seconds() - starts.seconds();
    let since = every
        .and_then(|every| since.checked_rem(every))
        .unwrap_or(since);
    lasts.is_none_or(|lasts| since < lasts)
}

impl Region {
    /// The zones around an entity.
    pub fn zones(&self, centre: Id<Entity>) -> &[Zone] {
        self.zones.get(&centre).map_or(&[], Vec::as_slice)
    }

    /// Lays the zones around an entity, in place of those it had.
    pub fn set_zones(&mut self, centre: Id<Entity>, zones: Vec<Zone>) -> Result<(), EntityError> {
        self.entity(centre)?;
        if zones.is_empty() {
            self.zones.remove(&centre);
        } else {
            self.zones.insert(centre, zones);
        }
        self.saved = false;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
