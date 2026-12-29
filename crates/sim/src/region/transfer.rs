//! What leaves a system, with all that is aboard, and what a system takes in. A region never
//! reads another one: the world carries the load from one to the other.

use std::collections::{BTreeMap, BTreeSet};

use super::{Access, EntityError, Region};
use crate::catalog::Catalog;
use crate::id::Id;
use crate::region::entity::Entity;
use crate::time::GameTime;

impl Region {
    // What a traveller takes along: itself, and all that is in it or turns around it.
    fn aboard(&self, traveller: Id<Entity>) -> BTreeSet<Id<Entity>> {
        let mut aboard = BTreeSet::from([traveller]);
        loop {
            let found: Vec<_> = self
                .entities
                .values()
                .filter(|entity| !aboard.contains(&entity.id))
                .filter(|entity| match self.trips.get(&entity.id) {
                    // Walking from one part of it to another.
                    Some(trip) => {
                        aboard.contains(&trip.to_id)
                            && trip.from_id.is_some_and(|from| aboard.contains(&from))
                    }
                    None => self.anchor(entity).is_some_and(|at| aboard.contains(&at)),
                })
                .map(|entity| entity.id)
                .collect();
            if found.is_empty() {
                return aboard;
            }
            aboard.extend(found);
        }
    }

    // Takes out a traveller at `gate`, to be put in another region. What was flying to it, or
    // from it, now flies to the gate, or from it.
    pub(crate) fn take(
        &mut self,
        catalog: &Catalog,
        traveller: Id<Entity>,
        gate: Id<Entity>,
        now: GameTime,
    ) -> Result<Region, EntityError> {
        let aboard = self.aboard(traveller);
        self.remember_homes(catalog, &aboard)?;
        let gone = |id: &Id<Entity>| aboard.contains(id);
        let mut load = Region::new(self.id, now);
        load.entities = split(&mut self.entities, |id| gone(id));
        load.profiles = split(&mut self.profiles, |key| gone(&key.0));
        load.tags = split(&mut self.tags, |key| gone(&key.0));
        load.values = split(&mut self.values, |key| gone(&key.0));
        load.remembered = split(&mut self.remembered, |key| gone(&key.0));
        load.groups = split(&mut self.groups, |id| gone(id));
        load.parts = split(&mut self.parts, |key| gone(&key.0));
        load.turnouts = split(&mut self.turnouts, |key| gone(&key.1));
        load.effects = split(&mut self.effects, |key| gone(&key.0));
        load.waits = split(&mut self.waits, |key| gone(&key.1));
        load.causes = split(&mut self.causes, |key| gone(&key.0));
        load.movers = split(&mut self.movers, |key| gone(&key.0));
        load.swings = split(&mut self.swings, |key| gone(&key.0));
        load.habits = split(&mut self.habits, |key| gone(&key.0));
        load.act_habits = split(&mut self.act_habits, |key| gone(&key.0));
        load.orbits = split(&mut self.orbits, |id| gone(id));
        load.orbits.remove(&traveller);
        load.trips = split(&mut self.trips, |id| gone(id));
        load.access = split(&mut self.access, |id| gone(id));
        load.zones = split(&mut self.zones, |id| gone(id));
        // A way to what has left leads nowhere any more.
        load.ways = split(&mut self.ways, |key| gone(&key.0) && gone(&key.1));
        self.ways.retain(|key, _| !gone(&key.0) && !gone(&key.1));
        let (left, pending) = std::mem::take(&mut self.pending)
            .into_iter()
            .partition(|pending| gone(&pending.1));
        (load.pending, self.pending) = (left, pending);
        for trip in self.trips.values_mut() {
            if gone(&trip.to_id) {
                trip.to_id = gate;
            }
            if trip.from_id.is_some_and(|from| gone(&from)) {
                trip.from_id = Some(gate);
            }
        }
        // A part of a group that leaves without the rest is a group of its own.
        for (id, group) in load.groups.iter_mut() {
            debug_assert!(gone(id));
            group.parent_id = group.parent_id.filter(|parent| gone(parent));
        }
        for group in self.groups.values_mut() {
            group.parent_id = group.parent_id.filter(|parent| !gone(parent));
        }
        self.saved = false;
        Ok(load)
    }

    // Puts in what another region let go, its traveller at `gate`.
    pub(crate) fn put_in(
        &mut self,
        load: Region,
        traveller: Id<Entity>,
        gate: Id<Entity>,
    ) -> Result<(), EntityError> {
        // Every field is named, so that a new one is not forgotten on the way.
        let Region {
            id: _,
            detail: _,
            created: _,
            facts: _,
            totals: _,
            saved: _,
            entities,
            profiles,
            tags,
            values,
            remembered,
            groups,
            parts,
            turnouts,
            effects,
            pending,
            waits,
            causes,
            movers,
            swings,
            habits,
            act_habits,
            orbits,
            trips,
            access,
            ways,
            zones,
        } = load;
        self.entities.extend(entities);
        self.profiles.extend(profiles);
        self.tags.extend(tags);
        self.values.extend(values);
        self.remembered.extend(remembered);
        self.groups.extend(groups);
        self.parts.extend(parts);
        self.turnouts.extend(turnouts);
        self.effects.extend(effects);
        self.pending.extend(pending);
        self.waits.extend(waits);
        self.causes.extend(causes);
        self.movers.extend(movers);
        self.swings.extend(swings);
        self.habits.extend(habits);
        self.act_habits.extend(act_habits);
        self.orbits.extend(orbits);
        self.trips.extend(trips);
        self.access.extend(access);
        self.ways.extend(ways);
        self.zones.extend(zones);
        self.entity_mut(traveller)?.located_in_id = Some(gate);
        self.saved = false;
        Ok(())
    }

    // Whoever is about to be parted from where it lives keeps what that home gives it.
    fn remember_homes(
        &mut self,
        catalog: &Catalog,
        aboard: &BTreeSet<Id<Entity>>,
    ) -> Result<(), EntityError> {
        let mut kept = Vec::new();
        for entity in self.entities.values() {
            let side = aboard.contains(&entity.id);
            let mut next = entity.lives_in_id;
            let parted = std::iter::from_fn(|| {
                let home = next?;
                next = self.entities.get(&home).and_then(|home| home.lives_in_id);
                Some(home)
            })
            .any(|home| aboard.contains(&home) != side);
            if !parted {
                continue;
            }
            for property in catalog.properties() {
                if self.model(catalog, entity, property.id).is_none() {
                    continue;
                }
                let resolved = self.resolve(catalog, entity.id, property.id)?;
                if let Some(value) = resolved.home_value() {
                    kept.push(((entity.id, property.id), value));
                }
            }
        }
        self.remembered.extend(kept);
        Ok(())
    }

    // The first place around `place`, itself included, that will not let in what has `tags`.
    pub(crate) fn shut_to(
        &self,
        place: Id<Entity>,
        passes: impl Fn(&Access) -> bool,
    ) -> Result<Option<Id<Entity>>, EntityError> {
        let around = self.around(Some(place))?;
        Ok(around
            .into_iter()
            .find(|place| self.access.get(place).is_some_and(|access| !passes(access))))
    }

    // The closed place one cannot get out of, from `place`.
    pub(crate) fn closed_around(
        &self,
        place: Id<Entity>,
    ) -> Result<Option<Id<Entity>>, EntityError> {
        self.shut_to(place, |access| !matches!(access, Access::Closed))
    }
}

// Takes out of a table the rows that `gone` names.
fn split<K: Ord, V>(table: &mut BTreeMap<K, V>, gone: impl Fn(&K) -> bool) -> BTreeMap<K, V> {
    let (taken, kept) = std::mem::take(table)
        .into_iter()
        .partition(|(key, _)| gone(key));
    *table = kept;
    taken
}
