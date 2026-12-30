//! Whether what a region holds still stands under other settings of the world.

use std::collections::BTreeSet;

use crate::catalog::Catalog;
use crate::catalog::records::Profile;
use crate::id::Id;
use crate::region::Region;

impl Region {
    /// What the region uses and `after` no longer allows, one sentence each, named as `before`
    /// names it. Nothing is changed.
    pub fn unfit(&self, before: &Catalog, after: &Catalog) -> Vec<String> {
        let mut problems = BTreeSet::new();
        let profile_name = |id| before.profile(id).map_or("?", |row| row.name.as_str());
        let entity_name = |id| {
            let entity = self.entities.get(&id);
            entity
                .and_then(|entity| entity.name.as_deref())
                .unwrap_or("?")
        };
        // A profile that is carried or cited must stay, and stay of the same type.
        let mut used = |id: Id<Profile>, by: &str| {
            let of = |catalog: &Catalog| catalog.profile(id).map(|row| row.type_id);
            if of(after).is_none() {
                problems.insert(format!(
                    "profile {} is still used by {by}",
                    profile_name(id)
                ));
            } else if of(after) != of(before) {
                problems.insert(format!(
                    "profile {} changes its type while {by} uses it",
                    profile_name(id)
                ));
            }
        };
        for entity in self.entities.values() {
            used(entity.birth_profile_id, entity_name(entity.id));
        }
        for &(entity, profile) in self.profiles.keys() {
            used(profile, entity_name(entity));
        }
        for fact in self.facts.values() {
            used(fact.act_profile_id, entity_name(fact.actor_id));
        }
        for &(_, act, _) in self.totals.keys() {
            used(act, "what was done long ago");
        }
        for &(act, actor, ..) in &self.pending {
            used(act, entity_name(actor));
        }
        for &(act, actor) in self.waits.keys() {
            used(act, entity_name(actor));
        }
        for &(entity, effect) in self.effects.keys() {
            if after.effect(effect).is_none() {
                let name = before.effect(effect).map_or("?", |row| row.name.as_str());
                problems.insert(format!("effect {name} is still on {}", entity_name(entity)));
            }
        }
        // What a way or a trip on it risks is put later: it must stay too.
        let ways = self.ways.iter().filter_map(|(ends, way)| {
            let hazard = way.hazard?;
            Some((hazard.effect_id, entity_name(ends.0)))
        });
        let trips = self.trips.iter().filter_map(|(&id, trip)| {
            let hazard = trip.hazard?;
            Some((hazard.effect_id, entity_name(id)))
        });
        for (effect, by) in ways.chain(trips) {
            if after.effect(effect).is_none() {
                let name = before.effect(effect).map_or("?", |row| row.name.as_str());
                problems.insert(format!("effect {name} is still risked from {by}"));
            }
        }
        for &(entity, tag) in self.tags.keys() {
            if after.tag(tag).is_none() {
                let name = before.tag(tag).map_or("?", |row| row.name.as_str());
                problems.insert(format!("tag {name} is still on {}", entity_name(entity)));
            }
        }
        let parts = self.parts.keys().map(|&(id, property, _)| (id, property));
        for (id, property) in self.values.keys().copied().chain(parts) {
            let entity = self.entities.get(&id);
            // A profile already refused above says enough.
            let known = entity.is_some_and(|it| after.profile(it.birth_profile_id).is_some());
            // A value left by a property the entity no longer has holds nothing back.
            let taken = entity.is_some_and(|it| {
                self.model(before, it, property).is_some()
                    && self.model(after, it, property).is_none()
            });
            if known && taken {
                let name = before
                    .property(property)
                    .map_or("?", |row| row.name.as_str());
                problems.insert(format!(
                    "property {name} still has a value on {}",
                    entity_name(id)
                ));
            }
        }
        problems.into_iter().collect()
    }
}

#[cfg(test)]
mod tests;
