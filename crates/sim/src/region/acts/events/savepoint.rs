//! What an act can write on an entity, set aside before it does, so that an effect which fails
//! halfway leaves nothing. Only the entities acted on are copied: a copy of the whole region
//! costs more the larger the world grows.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use crate::catalog::records::{Effect, Profile, Property, Tag};
use crate::id::Id;
use crate::region::Region;
use crate::region::aim::Mover;
use crate::region::entity::{AddedProfile, Entity, EntityEffect, Fact, OwnTag, OwnValue};
use crate::region::group::{Part, Segment};
use crate::region::habit::{ActHabit, Kept};

// What one table holds for an entity.
type Found<K, V> = Vec<(K, V)>;
// The key of what an entity has of something.
type Of<T> = (Id<Entity>, Id<T>);

// Everything an act writes is told by the entity it writes it on. A table an act starts to write
// must be added here.
struct Rows {
    values: Found<Of<Property>, OwnValue>,
    parts: Found<Segment, Part>,
    causes: Found<Of<Property>, Id<Fact>>,
    tags: Found<Of<Tag>, OwnTag>,
    effects: Found<Of<Effect>, EntityEffect>,
    profiles: Found<Of<Profile>, AddedProfile>,
    movers: Found<Of<Property>, Mover>,
    act_habits: Found<Kept, ActHabit>,
}

/// The region as one effect found it, for the entities it has acted on so far.
pub(in crate::region) struct Savepoint {
    created: u64,
    saved: bool,
    kept: BTreeMap<Id<Entity>, Rows>,
}

impl Savepoint {
    pub(in crate::region) fn new(region: &Region) -> Self {
        Self {
            created: region.created,
            saved: region.saved,
            kept: BTreeMap::new(),
        }
    }

    // Before the first write on an entity: later calls keep what was found then.
    pub(in crate::region) fn keep(&mut self, region: &Region, id: Id<Entity>) {
        self.kept.entry(id).or_insert_with(|| Rows {
            values: copy(&region.values, pairs(id)),
            parts: copy(&region.parts, segments(id)),
            causes: copy(&region.causes, pairs(id)),
            tags: copy(&region.tags, pairs(id)),
            effects: copy(&region.effects, pairs(id)),
            profiles: copy(&region.profiles, pairs(id)),
            movers: copy(&region.movers, pairs(id)),
            act_habits: copy(&region.act_habits, habits(id)),
        });
    }

    pub(in crate::region) fn restore(self, region: &mut Region) {
        region.created = self.created;
        region.saved = self.saved;
        for (id, rows) in self.kept {
            put_back(&mut region.values, pairs(id), rows.values);
            put_back(&mut region.parts, segments(id), rows.parts);
            put_back(&mut region.causes, pairs(id), rows.causes);
            put_back(&mut region.tags, pairs(id), rows.tags);
            put_back(&mut region.effects, pairs(id), rows.effects);
            put_back(&mut region.profiles, pairs(id), rows.profiles);
            put_back(&mut region.movers, pairs(id), rows.movers);
            put_back(&mut region.act_habits, habits(id), rows.act_habits);
        }
    }
}

// The lowest and the highest identifier there can be.
fn ends<T>() -> (Id<T>, Id<T>) {
    (Id::from_bits(0), Id::from_bits(u64::MAX))
}

fn pairs<T>(id: Id<Entity>) -> RangeInclusive<Of<T>> {
    let (low, high) = ends();
    (id, low)..=(id, high)
}

fn segments(id: Id<Entity>) -> RangeInclusive<Segment> {
    let (low, high) = ends();
    (id, low, i8::MIN)..=(id, high, i8::MAX)
}

fn habits(id: Id<Entity>) -> RangeInclusive<Kept> {
    let (low_act, high_act) = ends();
    let (low, high) = ends();
    (id, low_act, low)..=(id, high_act, high)
}

fn copy<K: Ord + Clone, V: Clone>(table: &BTreeMap<K, V>, range: RangeInclusive<K>) -> Found<K, V> {
    let rows = table.range(range);
    rows.map(|(key, row)| (key.clone(), row.clone())).collect()
}

fn put_back<K: Ord + Clone, V>(
    table: &mut BTreeMap<K, V>,
    range: RangeInclusive<K>,
    rows: Found<K, V>,
) {
    let now: Vec<_> = table.range(range).map(|(key, _)| key.clone()).collect();
    for key in now {
        table.remove(&key);
    }
    table.extend(rows);
}

#[cfg(test)]
mod tests;
