//! Two groups that are almost alike make one again, checked when groups are split.

use std::collections::BTreeMap;

use crate::catalog::Catalog;
use crate::catalog::records::{Property, PropertyKind, Rules};
use crate::id::Id;
use crate::region::entity::{Entity, EntityEffect, OwnValue};
use crate::region::group::{Part, average};
use crate::region::packet::{joined, told_by};
use crate::region::push::level;
use crate::region::split::checked_today;
use crate::region::{EntityError, Region};
use crate::time::GameTime;
use crate::value::Value;

// Those who can be one group: born alike, at the same home and place, inside the same group.
type Kin = [u64; 4];

// The members of two groups on one bar, as they were before they become one.
struct Bar {
    property: Id<Property>,
    // Whether either was spread over it.
    parted: bool,
    stays: Vec<(i8, Part)>,
    goes: Vec<(i8, Part)>,
}

impl Region {
    // Makes one of the groups that are almost alike, on the days the world checks them.
    pub(in crate::region) fn merge_groups(
        &mut self,
        catalog: &Catalog,
        now: GameTime,
    ) -> Result<(), EntityError> {
        let Some(rules) = checked_today(catalog, now) else {
            return Ok(());
        };
        let mut kin: BTreeMap<Kin, Vec<Id<Entity>>> = BTreeMap::new();
        for (&id, group) in &self.groups {
            // On the way, or waiting to leave, a group makes one with nothing.
            if self.trips.contains_key(&id) || self.queued.contains_key(&id) {
                continue;
            }
            // A place that is shut, or a way's end, stays itself.
            let ends = |(one, other): &(Id<Entity>, Id<Entity>)| *one == id || *other == id;
            let kept = self.access.contains_key(&id) || self.zones.contains_key(&id);
            if kept || self.ways.keys().any(ends) {
                continue;
            }
            let entity = self.entity(id)?;
            let bits = |other: Option<Id<Entity>>| other.map_or(u64::MAX, Id::bits);
            let key = [
                entity.birth_profile_id.bits(),
                bits(entity.lives_in_id),
                bits(entity.located_in_id),
                bits(group.parent_id),
            ];
            kin.entry(key).or_default().push(id);
        }
        for groups in kin.into_values() {
            let mut kept: Vec<Id<Entity>> = Vec::new();
            for id in groups {
                let mut alike = None;
                for (at, &other) in kept.iter().enumerate() {
                    if self.alike(catalog, rules, (other, id), now)? {
                        alike = Some(at);
                        break;
                    }
                }
                let Some(at) = alike else {
                    kept.push(id);
                    continue;
                };
                // The larger one stays, the older of two as large. Who leads a voyage always
                // does: the voyage is known by them.
                let other = kept[at];
                let larger = self.members(id) > self.members(other) && self.leads != Some(other)
                    || self.leads == Some(id);
                let (stays, goes) = if larger { (id, other) } else { (other, id) };
                self.merge(catalog, stays, goes, now)?;
                kept[at] = stays;
            }
        }
        Ok(())
    }

    // Whether two groups of the same kin differ too little to be two.
    fn alike(
        &self,
        catalog: &Catalog,
        rules: &Rules,
        (one, other): (Id<Entity>, Id<Entity>),
        now: GameTime,
    ) -> Result<bool, EntityError> {
        let added = |id| {
            let profiles = self.added_profiles(id);
            profiles
                .filter(|(_, added)| added.until.is_none_or(|until| until > now))
                .map(|(profile, added)| (profile, added.degree, added.until))
                .collect::<Vec<_>>()
        };
        let tags = |id: Id<Entity>| {
            let own = self.tags.iter().filter(move |((of, _), _)| *of == id);
            own.map(|(&(_, tag), own)| (tag, own.change, own.visibility))
                .collect::<Vec<_>>()
        };
        // What shocks have struck stays apart: its wear and where it stopped are its own.
        if self.damaged.contains_key(&one) || self.damaged.contains_key(&other) {
            return Ok(false);
        }
        if added(one) != added(other) || tags(one) != tags(other) {
            return Ok(false);
        }
        let (size, other_size) = (self.members(one), self.members(other));
        for property in catalog.properties() {
            let left = |id| self.remembered.get(&(id, property.id));
            if left(one) != left(other) {
                return Ok(false);
            }
            let own = |id| self.values.get(&(id, property.id));
            if own(one).and_then(|own| own.base) != own(other).and_then(|own| own.base) {
                return Ok(false);
            }
            if property.kind == PropertyKind::Number {
                if own(one).map(|own| own.value) != own(other).map(|own| own.value) {
                    return Ok(false);
                }
                continue;
            }
            if self
                .model(catalog, self.entity(one)?, property.id)
                .is_none()
            {
                continue;
            }
            // Members of each in each segment, one against the other as shares.
            let mut apart: BTreeMap<i64, i128> = BTreeMap::new();
            for (id, weight) in [(one, i128::from(other_size)), (other, -i128::from(size))] {
                for (_, part) in self.all_parts(catalog, id, property.id)? {
                    let at = level(rules, part.value);
                    *apart.entry(at).or_default() += i128::from(part.count) * weight;
                }
            }
            let most = i128::from(rules.merge_gap) * i128::from(size) * i128::from(other_size);
            if apart.values().any(|gap| gap.abs() * 100 > most) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    // The parts of a group on a bar, all of it as one when its members are alike.
    fn all_parts(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        property: Id<Property>,
    ) -> Result<Vec<(i8, Part)>, EntityError> {
        let mut parts: Vec<_> = self.parts(id, property).collect();
        if parts.is_empty() {
            let value = self.resolve(catalog, id, property)?.moment;
            let count = self.members(id);
            parts.push((0, Part { count, value }));
        }
        Ok(parts)
    }

    // Puts the members of a group into another, then ends it.
    fn merge(
        &mut self,
        catalog: &Catalog,
        stays: Id<Entity>,
        goes: Id<Entity>,
        now: GameTime,
    ) -> Result<(), EntityError> {
        let sizes = [self.members(stays), self.members(goes)];
        // Read before anything moves.
        let mut bars = Vec::new();
        for property in catalog.properties() {
            let entity = self.entity(stays)?;
            if property.kind == PropertyKind::Number
                || self.model(catalog, entity, property.id).is_none()
            {
                continue;
            }
            let parted = |id| self.parts(id, property.id).next().is_some();
            let parted = parted(stays) || parted(goes);
            let of_stays = self.all_parts(catalog, stays, property.id)?;
            let of_goes = self.all_parts(catalog, goes, property.id)?;
            bars.push(Bar {
                property: property.id,
                parted,
                stays: of_stays,
                goes: of_goes,
            });
        }
        self.merge_effects(catalog, stays, goes, sizes, &bars)?;
        for bar in bars {
            let (property, parted) = (bar.property, bar.parted);
            let mut segments: BTreeMap<i8, Vec<Part>> = BTreeMap::new();
            for (segment, part) in bar.stays.into_iter().chain(bar.goes) {
                segments.entry(segment).or_default().push(part);
            }
            for (segment, both) in segments {
                let amounts = both.iter().map(|p| (p.value.thousandths(), p.count));
                let value = average(amounts).expect("a part counts its members");
                let value = Value::from_thousandths(value);
                if parted {
                    let count = both.iter().map(|part| part.count).sum();
                    let part = Part { count, value };
                    self.parts.insert((stays, property, segment), part);
                } else {
                    let key = (stays, property);
                    let base = self.values.get(&key).and_then(|own| own.base);
                    if both.len() == 2 && both[0].value != both[1].value {
                        self.values.insert(key, OwnValue { base, value });
                    }
                }
            }
        }
        self.merge_habits(stays, goes, sizes);
        self.rename(goes, stays);
        for group in self.groups.values_mut() {
            if group.parent_id == Some(goes) {
                group.parent_id = Some(stays);
            }
        }
        for trip in self.trips.values_mut() {
            if trip.to_id == goes {
                trip.to_id = stays;
            }
            if trip.from_id == Some(goes) {
                trip.from_id = Some(stays);
            }
        }
        for entity in self.entities.values_mut() {
            for within in [&mut entity.lives_in_id, &mut entity.located_in_id] {
                if *within == Some(goes) {
                    *within = Some(stays);
                }
            }
        }
        if let Some(group) = self.groups.get_mut(&stays) {
            group.headcount = sizes[0] + sizes[1];
        }
        self.end_group(goes, now);
        Ok(())
    }

    // An effect of one of them is held by those who had it.
    fn merge_effects(
        &mut self,
        catalog: &Catalog,
        stays: Id<Entity>,
        goes: Id<Entity>,
        sizes: [u32; 2],
        bars: &[Bar],
    ) -> Result<(), EntityError> {
        let of = |id| {
            let all = (id, Id::from_bits(0))..=(id, Id::from_bits(u64::MAX));
            self.effects.range(all).map(|(&(_, effect), _)| effect)
        };
        let mut effects: Vec<_> = of(stays).chain(of(goes)).collect();
        effects.sort_unstable();
        effects.dedup();
        for effect in effects {
            let kept = self.effects.remove(&(stays, effect));
            let gone = self.effects.remove(&(goes, effect));
            let row = catalog
                .effect(effect)
                .ok_or(EntityError::UnknownEffect(effect))?;
            let since = [&kept, &gone].into_iter().flatten().map(|put| put.since);
            let since = since.max().expect("one of them has it");
            let by_id = [&kept, &gone]
                .into_iter()
                .flatten()
                .find_map(|put| put.by_id);
            let whole =
                |put: &Option<EntityEffect>| put.as_ref().is_some_and(|put| put.packets.is_empty());
            let until = |put: &Option<EntityEffect>| put.as_ref().and_then(|put| put.until);
            // Held by all as one only when it ends for all of them together.
            let put = if whole(&kept) && whole(&gone) && until(&kept) == until(&gone) {
                EntityEffect {
                    since,
                    until: until(&kept),
                    by_id,
                    packets: Vec::new(),
                }
            } else {
                let told = [&kept, &gone].into_iter().flatten();
                let told = told.flat_map(|put| &put.packets).find_map(|p| p.of);
                let mut both = Vec::new();
                for (at, put) in [kept, gone].into_iter().enumerate() {
                    let Some(put) = put else { continue };
                    let bar = told.and_then(|of| bars.iter().find(|bar| bar.property == of));
                    let parts = bar.map(|bar| if at == 0 { &bar.stays } else { &bar.goes });
                    let segments = parts.map(|parts| {
                        let held = parts.iter().map(|&(at, part)| (at, part.count));
                        held.collect::<BTreeMap<_, _>>()
                    });
                    let mut packets = self.packets_of(catalog, row, put, sizes[at]);
                    if let Some((of, segments)) = told.zip(segments) {
                        told_by(&mut packets, of, &segments);
                    }
                    both.extend(packets);
                }
                let packets = joined(catalog, row, both);
                EntityEffect {
                    since,
                    until: packets.iter().map(|packet| packet.until).max().flatten(),
                    by_id,
                    packets,
                }
            };
            self.effects.insert((stays, effect), put);
        }
        Ok(())
    }

    // What the members got used to: the average over those of both.
    fn merge_habits(&mut self, stays: Id<Entity>, goes: Id<Entity>, sizes: [u32; 2]) {
        let weighed = |one: i128, other: i128| {
            let (size, other_size) = (i128::from(sizes[0]), i128::from(sizes[1]));
            (one * size + other * other_size) / (size + other_size)
        };
        let keys: Vec<_> = self.habits.keys().copied().collect();
        let links = keys.iter().filter(|key| key.0 == stays || key.0 == goes);
        let links: std::collections::BTreeSet<_> = links.map(|key| key.1).collect();
        for link in links {
            let held = |id| i128::from(self.habits.get(&(id, link)).copied().unwrap_or(0));
            let habit = weighed(held(stays), held(goes));
            let habit = i64::try_from(habit).expect("between the two");
            self.habits.insert((stays, link), habit);
        }
        let keys: Vec<_> = self.act_habits.keys().copied().collect();
        let acts = keys.iter().filter(|key| key.0 == stays || key.0 == goes);
        let acts: std::collections::BTreeSet<_> = acts.map(|key| (key.1, key.2)).collect();
        for (act, property) in acts {
            let held = |id| self.act_habits.get(&(id, act, property)).copied();
            let (one, other) = (held(stays), held(goes));
            let times = weighed(
                i128::from(one.map_or(0, |habit| habit.times)),
                i128::from(other.map_or(0, |habit| habit.times)),
            );
            let last = one.into_iter().chain(other).map(|habit| habit.last).max();
            if let (Some(mut habit), Some(last)) = (one.or(other), last) {
                habit.times = u64::try_from(times).expect("between the two");
                habit.last = last;
                self.act_habits.insert((stays, act, property), habit);
            }
        }
        for key in self.swings.keys().copied().collect::<Vec<_>>() {
            if key.0 == goes
                && let Some(swing) = self.swings.get(&key).copied()
            {
                self.swings.entry((stays, key.1)).or_insert(swing);
            }
        }
        for key in self.causes.keys().copied().collect::<Vec<_>>() {
            if key.0 == goes
                && let Some(cause) = self.causes.get(&key).copied()
            {
                self.causes.entry((stays, key.1)).or_insert(cause);
            }
        }
    }

    // What names the group that ends as the doer of something still to come names the other.
    fn rename(&mut self, goes: Id<Entity>, stays: Id<Entity>) {
        let renamed = |by: &mut Option<Id<Entity>>| {
            if *by == Some(goes) {
                *by = Some(stays);
            }
        };
        for mover in self.movers.values_mut() {
            if mover.actor_id == goes {
                mover.actor_id = stays;
            }
        }
        for put in self.effects.values_mut() {
            renamed(&mut put.by_id);
        }
        for own in self.tags.values_mut() {
            renamed(&mut own.cause_id);
        }
        for added in self.profiles.values_mut() {
            renamed(&mut added.origin_id);
        }
    }

    // A group with nobody left stays in the region as an ended entity: facts name it.
    fn end_group(&mut self, id: Id<Entity>, now: GameTime) {
        self.groups.remove(&id);
        self.values.retain(|key, _| key.0 != id);
        self.remembered.retain(|key, _| key.0 != id);
        self.parts.retain(|key, _| key.0 != id);
        self.profiles.retain(|key, _| key.0 != id);
        self.tags.retain(|key, _| key.0 != id);
        self.habits.retain(|key, _| key.0 != id);
        self.act_habits.retain(|key, _| key.0 != id);
        self.waits.retain(|key, _| key.1 != id);
        self.causes.retain(|key, _| key.0 != id);
        self.swings.retain(|key, _| key.0 != id);
        self.turnouts.retain(|key, _| key.1 != id);
        if let Some(entity) = self.entities.get_mut(&id) {
            entity.ended_at = Some(now);
        }
        self.departed.insert(id);
        self.saved = false;
    }
}

#[cfg(test)]
mod tests;
