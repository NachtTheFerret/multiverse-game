//! What a day spent in a dangerous zone does to a ship under way. The same seed, ship, zone and
//! day always draw the same.

use sha2::{Digest, Sha256};

use super::path::{eased, touches};
use super::{EntityError, Region};
use crate::catalog::Catalog;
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
        let mut harmed = Vec::new();
        for (&ship, trip) in &self.trips {
            for (&centre, zones) in &self.zones {
                for (rank, zone) in zones.iter().enumerate() {
                    let Some(effect) = zone.effect_id.filter(|_| zone.danger > 0) else {
                        continue;
                    };
                    let mut inside = 0;
                    for hour in 0..HOURS {
                        // The middle of each hour of the day, while the trip lasts.
                        let back = SECONDS_PER_DAY - hour * HOUR - HOUR / 2;
                        let Some(at) = now.seconds().checked_sub(back) else {
                            continue;
                        };
                        let at = GameTime::from_seconds(at);
                        if at < trip.departs || at >= trip.arrives || !zone.is_there(at) {
                            continue;
                        }
                        let there = self.position(ship, at)?;
                        let middle = self.position(centre, at)?;
                        inside += u64::from(touches([there, there], middle, zone));
                    }
                    let chance = eased(zone.danger, self.ease(catalog, ship, zone)?);
                    // In ten-thousandths: the percent of a day, for the hours inside.
                    let odds = u64::from(chance) * 100 * inside / HOURS;
                    let name = [seed, ship.bits(), centre.bits(), rank as u64, now.seconds()];
                    if draw(name) % 10_000 < odds {
                        harmed.push((ship, effect));
                    }
                }
            }
        }
        for (ship, effect) in harmed {
            for id in self.aboard(ship)? {
                self.add_effect(catalog, id, effect, now)?;
            }
        }
        Ok(())
    }

    // The ship and all that is in it, however deep.
    fn aboard(&self, ship: Id<Entity>) -> Result<Vec<Id<Entity>>, EntityError> {
        let mut aboard = Vec::new();
        for entity in self.entities() {
            if self.around(Some(entity.id))?.contains(&ship) {
                aboard.push(entity.id);
            }
        }
        Ok(aboard)
    }
}

fn draw(name: [u64; 5]) -> u64 {
    let mut digest = Sha256::new();
    for part in name {
        digest.update(part.to_le_bytes());
    }
    let digest = digest.finalize();
    let mut first = [0; 8];
    first.copy_from_slice(&digest[..8]);
    u64::from_le_bytes(first)
}
