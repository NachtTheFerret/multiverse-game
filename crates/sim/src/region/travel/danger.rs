//! What a day spent in a dangerous zone does to a ship, under way or at rest. The same seed, ship, zone and
//! day always draw the same.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use crate::catalog::Catalog;
use crate::catalog::records::Effect;
use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::path::{eased, most_strikes, touches};
use crate::region::{EntityError, Region};
use crate::time::{GameTime, SECONDS_PER_DAY};

// The day gone by is looked at hour by hour.
const HOURS: u64 = 24;
const HOUR: u64 = SECONDS_PER_DAY / HOURS;

// A shock drawn: what it does, what it takes from shield and hull, and whether a rock did it.
struct Shock {
    effect: Id<Effect>,
    amount: Option<u64>,
    up: bool,
    rock: bool,
}

impl Region {
    // Draws for every ship that spent part of the day gone by in a dangerous zone: the chance
    // of a day, for the hours it spent there. What stands still counts as what flies.
    pub(in crate::region) fn endanger(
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
        // Each ship struck, with what was put on it and how many times it was struck.
        let mut harmed: BTreeMap<Id<Entity>, Vec<Shock>> = BTreeMap::new();
        let under_way = self.trips.iter().filter(|(_, trip)| trip.space);
        let mut ships: Vec<_> = under_way.map(|(&ship, trip)| (ship, Some(trip))).collect();
        let resting = if zones.is_empty() {
            Vec::new()
        } else {
            self.ships_at_rest(catalog)?
        };
        ships.extend(resting.into_iter().map(|ship| (ship, None)));
        ships.sort_unstable_by_key(|&(ship, _)| ship);
        for (ship, trip) in ships {
            let mut flown = Vec::with_capacity(hours.len());
            for &at in &hours {
                // Before it left, it is not looked at: where it was is no longer known.
                let there = trip.is_none_or(|trip| at >= trip.departs);
                flown.push(there.then(|| self.position(ship, at)).transpose()?);
            }
            // Read only for a ship that meets a field.
            let mut size = None;
            for (centre, rank, zone, effect, middles) in &zones {
                let both = hours.iter().zip(flown.iter().zip(middles));
                // The hours spent inside, each counting for what its mode multiplies by.
                let inside: u64 = both
                    .filter(|(_, (there, middle))| {
                        there
                            .zip(**middle)
                            .is_some_and(|(there, middle)| touches([there, there], middle, zone))
                    })
                    .map(|(&at, _)| u64::from(trip.map_or(1, |trip| trip.danger(at))))
                    .sum();
                if inside == 0 {
                    continue;
                }
                // Of those hours, the seconds spent with the shield down, counted the same way.
                let lowered = trip.filter(|trip| trip.stages.iter().any(|stage| stage.lowered));
                let mut down = 0;
                if let Some(trip) = lowered.filter(|_| zone.damage > 0) {
                    let raise = self.raise_seconds(catalog, ship)?;
                    let both = hours.iter().zip(flown.iter().zip(middles));
                    for (&at, (there, middle)) in both {
                        let there = there.zip(*middle);
                        if there.is_some_and(|(at, centre)| touches([at, at], centre, zone)) {
                            let half = HOUR / 2;
                            let from = GameTime::from_seconds(at.seconds().saturating_sub(half));
                            let gone = trip.down_within([from, at.after(half)], raise);
                            down += gone * u64::from(trip.danger(at));
                        }
                    }
                }
                // The chance of a day, for the hours spent inside.
                let chance = eased(zone.danger, self.ease(catalog, ship, zone)?);
                let odds = u64::from(chance) * inside / HOURS;
                let size = match size {
                    _ if zone.rock == 0 => 0,
                    Some(size) => size,
                    None => *size.insert(self.size(catalog, ship)?),
                };
                for strike in 0..zone.strikes(size, most_strikes(catalog)) {
                    // Each strike of a day draws its own: the first as a zone that is no field.
                    let rank = *rank as u64 | strike << 32;
                    let name = [seed, ship.bits(), centre.bits(), rank, now.seconds()];
                    let drawn = draw(name);
                    if drawn % 10_000 >= odds {
                        continue;
                    }
                    // A rock of the field is up to twice the mean size.
                    let large = u64::from(zone.rock).saturating_mul(2) + 1;
                    let rock = (drawn >> 32) % large;
                    let put = zone.crush_id.filter(|_| rock > size).unwrap_or(*effect);
                    // What a rock takes grows with its size.
                    let thousandths = u64::from(zone.damage) * 1_000;
                    let amount = match u64::from(zone.rock) {
                        _ if zone.damage == 0 => None,
                        0 => Some(thousandths),
                        mean => Some(thousandths.saturating_mul(rock) / mean),
                    };
                    // When in those hours it struck decides whether the shield was up.
                    let up = down == 0 || {
                        let other = [
                            seed,
                            ship.bits(),
                            centre.bits(),
                            rank | 1 << 63,
                            now.seconds(),
                        ];
                        draw(other) % (inside * HOUR) >= down
                    };
                    harmed.entry(ship).or_default().push(Shock {
                        up,
                        effect: put,
                        amount,
                        rock: zone.rock > 0,
                    });
                }
            }
        }
        // What the shield takes whole harms nothing.
        let mut through: BTreeMap<Id<Entity>, (Vec<Id<Effect>>, u64)> = BTreeMap::new();
        for (ship, shocks) in harmed {
            for shock in shocks {
                if let Some(amount) = shock.amount
                    && !self.shock(catalog, ship, amount, shock.up, now)?
                {
                    continue;
                }
                let (effects, times) = through.entry(ship).or_default();
                effects.push(shock.effect);
                *times += u64::from(shock.rock);
            }
        }
        if through.is_empty() {
            return Ok(());
        }
        let harmed = through;
        let noted = catalog.rules().and_then(|rules| rules.trip_acts.harmed);
        // Noted once a day, and as many times as rocks struck: each collision counts.
        for (&ship, &(_, times)) in &harmed {
            for _ in 0..times.max(1) {
                self.note(noted, ship);
            }
        }
        // The ship and all that is in it, however deep, read in one pass.
        let mut struck = Vec::new();
        for entity in self.entities() {
            for place in self.around(Some(entity.id))? {
                let effects = harmed
                    .get(&place)
                    .into_iter()
                    .flat_map(|(effects, _)| effects);
                struck.extend(effects.map(|&effect| (entity.id, effect)));
            }
        }
        for (id, effect) in struck {
            self.add_effect(catalog, id, effect, now)?;
        }
        Ok(())
    }
}

impl Region {
    /// The ships that stand still: what has a speed, even of zero, is on no trip, and is held
    /// by nothing that has one, whose zones it would then meet with it.
    pub fn ships_at_rest(&self, catalog: &Catalog) -> Result<Vec<Id<Entity>>, EntityError> {
        let Some(speed) = catalog.rules().and_then(|rules| rules.speed_property_id) else {
            return Ok(Vec::new());
        };
        // One broken down, with no speed left, is a ship still.
        let moves = |id| -> Result<bool, EntityError> {
            Ok(self.model(catalog, self.entity(id)?, speed).is_some())
        };
        let mut found = Vec::new();
        for entity in self.entities() {
            if entity.ended_at.is_some()
                || self.trips.contains_key(&entity.id)
                || !moves(entity.id)?
            {
                continue;
            }
            let mut carried = false;
            for holder in self.around(entity.located_in_id)? {
                carried |= self.trips.contains_key(&holder) || moves(holder)?;
            }
            if !carried {
                found.push(entity.id);
            }
        }
        Ok(found)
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
