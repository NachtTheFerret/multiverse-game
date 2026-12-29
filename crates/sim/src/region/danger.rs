//! What a day spent in a dangerous zone does to a ship under way. The same seed, ship, zone and
//! day always draw the same.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use super::path::{eased, touches};
use super::{EntityError, Region};
use crate::catalog::Catalog;
use crate::catalog::records::Effect;
use crate::id::Id;
use crate::region::entity::Entity;
use crate::time::{GameTime, SECONDS_PER_DAY};

// The day gone by is looked at hour by hour.
const HOURS: u64 = 24;
const HOUR: u64 = SECONDS_PER_DAY / HOURS;

impl Region {
    // Draws for every ship that spent part of the day gone by in a dangerous zone: the chance
    // of a day, for the hours it spent there.
    pub(super) fn endanger(
        &mut self,
        catalog: &Catalog,
        now: GameTime,
        seed: u64,
    ) -> Result<(), EntityError> {
        if self.zones.is_empty() {
            return Ok(());
        }
        // The middle of each hour of the day gone by.
        let hours: Vec<_> = (0..HOURS)
            .filter_map(|hour| {
                let back = SECONDS_PER_DAY - hour * HOUR - HOUR / 2;
                now.seconds().checked_sub(back).map(GameTime::from_seconds)
            })
            .collect();
        // Where each dangerous zone was at those hours, when it was there: the same for all.
        let mut zones = Vec::new();
        for (&centre, around) in &self.zones {
            for (rank, zone) in around.iter().enumerate() {
                let Some(effect) = zone.effect_id.filter(|_| zone.danger > 0) else {
                    continue;
                };
                let mut middles = Vec::with_capacity(hours.len());
                for &at in &hours {
                    let there = zone.is_there(at).then(|| self.position(centre, at));
                    middles.push(there.transpose()?);
                }
                if middles.iter().any(Option::is_some) {
                    zones.push((centre, rank, *zone, effect, middles));
                }
            }
        }
        let mut harmed: BTreeMap<Id<Entity>, Vec<Id<Effect>>> = BTreeMap::new();
        for (&ship, trip) in &self.trips {
            if !trip.space || zones.is_empty() {
                continue;
            }
            let mut flown = Vec::with_capacity(hours.len());
            for &at in &hours {
                let under_way = at >= trip.departs && at < trip.arrives;
                flown.push(under_way.then(|| self.position(ship, at)).transpose()?);
            }
            for (centre, rank, zone, effect, middles) in &zones {
                let both = flown.iter().zip(middles);
                let inside = both.filter(|(there, middle)| {
                    there
                        .zip(**middle)
                        .is_some_and(|(there, middle)| touches([there, there], middle, zone))
                });
                let inside = inside.count() as u64;
                if inside == 0 {
                    continue;
                }
                // The chance of a day, for the hours spent inside.
                let chance = eased(zone.danger, self.ease(catalog, ship, zone)?);
                let odds = u64::from(chance) * inside / HOURS;
                let name = [
                    seed,
                    ship.bits(),
                    centre.bits(),
                    *rank as u64,
                    now.seconds(),
                ];
                if draw(name) % 10_000 < odds {
                    harmed.entry(ship).or_default().push(*effect);
                }
            }
        }
        if harmed.is_empty() {
            return Ok(());
        }
        // The ship and all that is in it, however deep, read in one pass.
        let mut struck = Vec::new();
        for entity in self.entities() {
            for place in self.around(Some(entity.id))? {
                let effects = harmed.get(&place).into_iter().flatten();
                struck.extend(effects.map(|&effect| (entity.id, effect)));
            }
        }
        for (id, effect) in struck {
            self.add_effect(catalog, id, effect, now)?;
        }
        Ok(())
    }
}

pub(crate) fn draw(name: [u64; 5]) -> u64 {
    let mut digest = Sha256::new();
    for part in name {
        digest.update(part.to_le_bytes());
    }
    let digest = digest.finalize();
    let mut first = [0; 8];
    first.copy_from_slice(&digest[..8]);
    u64::from_le_bytes(first)
}
