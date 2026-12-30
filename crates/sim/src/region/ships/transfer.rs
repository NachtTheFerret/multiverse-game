//! What leaves a system, with all that is aboard, and what a system takes in. A region never
//! reads another one: the world carries the load from one to the other.

use std::collections::{BTreeMap, BTreeSet};

use crate::catalog::Catalog;
use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::{Access, EntityError, Region};
use crate::time::GameTime;

impl Region {
    // What a traveller takes along: itself, and all that is in it or turns around it.
    pub(in crate::region) fn aboard(&self, traveller: Id<Entity>) -> BTreeSet<Id<Entity>> {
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
                    None => {
                        let centre = self.orbits.get(&entity.id).map(|orbit| orbit.centre_id);
                        [entity.located_in_id, centre]
                            .into_iter()
                            .flatten()
                            .any(|at| aboard.contains(&at))
                    }
                })
                .map(|entity| entity.id)
                .collect();
            if found.is_empty() {
                return aboard;
            }
            aboard.extend(found);
        }
    }

    // How many a traveller takes with it, itself left aside.
    pub(crate) fn carried(&self, traveller: Id<Entity>) -> u64 {
        let aboard = self.aboard(traveller).into_iter();
        // What has ended takes no room.
        let there = aboard.filter(|id| {
            let found = self.entities.get(id);
            found.is_some_and(|entity| entity.ended_at.is_none())
        });
        let all: u64 = there.map(|id| u64::from(self.members(id))).sum();
        all.saturating_sub(u64::from(self.members(traveller)))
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
        self.check_leaves_behind(&aboard, gate)?;
        self.finish_walks(catalog, &aboard)?;
        self.remember_homes(catalog, &aboard)?;
        // Who waits goes on waiting only if it and both ends of the way all leave, or all stay.
        let parted = self.queued.iter().filter(|(id, order)| {
            let gone = [**id, order.from, order.to].map(|one| aboard.contains(&one));
            gone != [true; 3] && gone != [false; 3]
        });
        let leaving: Vec<_> = parted.map(|(&id, _)| id).collect();
        for id in leaving {
            self.give_up(id);
        }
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
        // The facts stay, so what they caused goes on without its cause.
        self.causes.retain(|key, _| !gone(&key.0));
        load.movers = split(&mut self.movers, |key| gone(&key.0));
        load.swings = split(&mut self.swings, |key| gone(&key.0));
        load.habits = split(&mut self.habits, |key| gone(&key.0));
        load.act_habits = split(&mut self.act_habits, |key| gone(&key.0));
        load.orbits = split(&mut self.orbits, |id| gone(id));
        load.orbits.remove(&traveller);
        load.trips = split(&mut self.trips, |id| gone(id));
        load.access = split(&mut self.access, |id| gone(id));
        load.zones = split(&mut self.zones, |id| gone(id));
        load.damaged = split(&mut self.damaged, |id| gone(id));
        // A way to what has left leads nowhere any more.
        load.ways = split(&mut self.ways, |key| gone(&key.0) && gone(&key.1));
        self.ways.retain(|key, _| !gone(&key.0) && !gone(&key.1));
        // The lines of the ways that leave go with them.
        load.transit = self.transit;
        self.departed.extend(aboard.iter().copied());
        load.lines = split(&mut self.lines, |key| gone(&key.0) && gone(&key.1));
        self.lines.retain(|key, _| !gone(&key.0) && !gone(&key.1));
        load.queued = split(&mut self.queued, |id| gone(id));
        let (left, pending) = std::mem::take(&mut self.pending)
            .into_iter()
            .partition(|pending| gone(&pending.1));
        (load.pending, self.pending) = (left, pending);
        for pending in &mut load.pending {
            pending.2 = None;
        }
        // One thing aboard may turn around, or be inside, what stays: it keeps only the other.
        // The traveller is nowhere until it gets there.
        for entity in load.entities.values_mut() {
            let inside = entity.located_in_id.filter(|place| gone(place));
            entity.located_in_id = inside.filter(|_| entity.id != traveller);
        }
        load.orbits.retain(|_, orbit| gone(&orbit.centre_id));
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

    // What is away takes its identifiers from the count of the system it left, so that none is
    // ever used twice: lent before anything happens aboard, taken back after.
    pub(crate) fn lend_count(&self, load: &mut Region) {
        load.created = self.created;
    }

    pub(crate) fn take_back_count(&mut self, load: &Region) {
        if load.created != self.created {
            self.created = load.created;
            self.saved = false;
        }
    }

    // The day of what is aboard a voyage, led by its traveller.
    pub(crate) fn beat_aboard(
        &mut self,
        catalog: &Catalog,
        traveller: Id<Entity>,
        now: GameTime,
        seed: u64,
    ) -> Result<(), EntityError> {
        self.leads = Some(traveller);
        let done = self.beat(catalog, now, seed);
        self.leads = None;
        done
    }

    // Puts in what another region let go, its traveller at `gate`.
    pub(crate) fn put_in(
        &mut self,
        catalog: &Catalog,
        load: Region,
        traveller: Id<Entity>,
        gate: Id<Entity>,
    ) -> Result<(), EntityError> {
        // Every field is named, so that a new one is not forgotten on the way.
        let Region {
            id: _,
            detail: _,
            // Given back to the system it was lent by.
            created: _,
            // What happened aboard, on the way.
            facts,
            totals,
            saved: _,
            leads: _,
            causes,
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
            movers,
            swings,
            habits,
            act_habits,
            orbits,
            trips,
            lines,
            queued,
            departed: _,
            transit: _,
            access,
            ways,
            zones,
            damaged,
        } = load;
        // Nowhere and turning around nothing: the traveller, and what split from it on the way.
        let adrift: Vec<_> = entities
            .values()
            .filter(|entity| entity.located_in_id.is_none() && entity.ended_at.is_none())
            .map(|entity| entity.id)
            .filter(|id| !orbits.contains_key(id) && !trips.contains_key(id))
            // Broken down in open space, it is somewhere already.
            .filter(|id| damaged.get(id).is_none_or(|damage| damage.adrift.is_none()))
            .collect();
        self.entities.extend(entities);
        self.facts.extend(facts);
        self.causes.extend(causes);
        for (of, count) in totals {
            *self.totals.entry(of).or_default() += count;
        }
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
        self.movers.extend(movers);
        self.swings.extend(swings);
        self.habits.extend(habits);
        self.act_habits.extend(act_habits);
        self.orbits.extend(orbits);
        self.trips.extend(trips);
        self.lines.extend(lines);
        self.queued.extend(queued);
        self.access.extend(access);
        self.ways.extend(ways);
        self.zones.extend(zones);
        self.damaged.extend(damaged);
        // A gate that is a ship takes who arrives into its first room. With none, it takes it in
        // all the same: it has crossed, and is nowhere else.
        let at = self.room(catalog, traveller, gate).unwrap_or(gate);
        for id in adrift {
            self.entity_mut(id)?.located_in_id = Some(at);
        }
        self.break_home_loops();
        self.saved = false;
        Ok(())
    }

    // The gate stays, and what was flying to the traveller will be counted from it: neither
    // may make a position counted from itself.
    fn check_leaves_behind(
        &self,
        aboard: &BTreeSet<Id<Entity>>,
        gate: Id<Entity>,
    ) -> Result<(), EntityError> {
        if aboard.contains(&gate) {
            return Err(EntityError::InsideItself(gate));
        }
        let mut next = Some(gate);
        while let Some(current) = next {
            let flying = self.trips.get(&current);
            if flying.is_some_and(|trip| aboard.contains(&trip.to_id)) {
                return Err(EntityError::InsideItself(gate));
            }
            next = self.anchor(self.entity(current)?);
        }
        Ok(())
    }

    // Who walks from one part of the traveller to another has got there; held at a shut door,
    // it is back where it came from. Its way was counted in a system it leaves.
    fn finish_walks(
        &mut self,
        catalog: &Catalog,
        aboard: &BTreeSet<Id<Entity>>,
    ) -> Result<(), EntityError> {
        let mut over = Vec::new();
        for (&id, trip) in self.trips.iter().filter(|(id, _)| aboard.contains(id)) {
            let by_way = !trip.back;
            let shut = self.barred(catalog, id, trip.from_id, trip.to_id, false, by_way)?;
            let at = match shut {
                Some(_) => trip.from_id,
                None => Some(trip.to_id),
            };
            over.push((id, at));
        }
        for (id, at) in over {
            self.trips.remove(&id);
            self.entity_mut(id)?.located_in_id = at;
        }
        Ok(())
    }

    // A home set while its own home was away may close a loop once they meet again.
    fn break_home_loops(&mut self) {
        let homes: Vec<_> = self.entities.keys().copied().collect();
        for id in homes {
            let mut seen = BTreeSet::new();
            let mut next = Some(id);
            while let Some(current) = next {
                let Some(entity) = self.entities.get(&current) else {
                    break;
                };
                if !seen.insert(current) {
                    if let Some(entity) = self.entities.get_mut(&current) {
                        entity.lives_in_id = None;
                    }
                    break;
                }
                next = entity.lives_in_id;
            }
        }
    }

    // Whoever is about to be parted from where it lives keeps what that home gives it.
    fn remember_homes(
        &mut self,
        catalog: &Catalog,
        aboard: &BTreeSet<Id<Entity>>,
    ) -> Result<(), EntityError> {
        let (mut kept, mut left) = (Vec::new(), BTreeSet::new());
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
            left.insert(entity.id);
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
        // What an earlier home gave goes: only what is given now is kept.
        self.remembered.retain(|key, _| !left.contains(&key.0));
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
