//! An entity that stands for many: how many there are, and how they are spread by temperament
//! on each bar. A part is the members of one segment: they rest the middle of that segment away
//! from where the group rests, and no member is ever rounded away or made up.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::effects::{self, ActiveEffect};
use super::entity::Entity;
use super::push::level;
use super::{EntityError, Region};
use crate::catalog::records::{Property, PropertyKind, Rules};
use crate::catalog::{Catalog, Limits};
use crate::id::Id;
use crate::value::Value;

/// What makes an entity a group. Its members are born from the profile of the entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    /// The members who are in none of its subgroups.
    pub headcount: u32,
    /// The group it is part of.
    pub parent_id: Option<Id<Entity>>,
}

/// The members of one segment of temperament, on one bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    /// How many they are.
    pub count: u32,
    /// Where their bar is now, before effects.
    pub value: Value,
}

// The group, the bar, and the segment of temperament: below zero for those resting below it.
pub(super) type Segment = (Id<Entity>, Id<Property>, i8);

impl Region {
    // How many an entity stands for: one, unless it is a group.
    pub(super) fn members(&self, id: Id<Entity>) -> u32 {
        self.group(id).map_or(1, |group| group.headcount)
    }

    // Where the bar of a group is, taken over its members, when they are not all alike.
    pub(super) fn mean(&self, id: Id<Entity>, property: Id<Property>) -> Option<Value> {
        let of_parts = self.parts(id, property);
        average(of_parts.map(|(_, part)| (part.value.thousandths(), part.count)))
            .map(Value::from_thousandths)
    }

    /// The group an entity is, if it stands for many.
    pub fn group(&self, id: Id<Entity>) -> Option<&Group> {
        self.groups.get(&id)
    }

    /// Makes an entity stand for that many members, none of them spread yet.
    pub fn make_group(&mut self, id: Id<Entity>, headcount: u32) -> Result<(), EntityError> {
        self.entity(id)?;
        if headcount == 0 {
            return Err(EntityError::EmptyGroup);
        }
        let parent_id = self.group(id).and_then(|group| group.parent_id);
        let group = Group {
            headcount,
            parent_id,
        };
        self.groups.insert(id, group);
        // Parts counted on the old number would no longer add up.
        self.parts.retain(|&(of, ..), _| of != id);
        self.saved = false;
        Ok(())
    }

    /// Puts a group inside another one, or takes it out.
    pub fn set_parent_group(
        &mut self,
        id: Id<Entity>,
        parent: Option<Id<Entity>>,
    ) -> Result<(), EntityError> {
        if !self.groups.contains_key(&id) {
            return Err(EntityError::NotAGroup(id));
        }
        let mut next = parent;
        while let Some(above) = next {
            if above == id {
                return Err(EntityError::InsideItself(id));
            }
            let group = self.group(above).ok_or(EntityError::NotAGroup(above))?;
            next = group.parent_id;
        }
        self.groups
            .get_mut(&id)
            .expect("it was found above")
            .parent_id = parent;
        self.saved = false;
        Ok(())
    }

    /// The members of a group and of all its subgroups.
    pub fn total_headcount(&self, id: Id<Entity>) -> Result<u64, EntityError> {
        let group = self.group(id).ok_or(EntityError::NotAGroup(id))?;
        let below = self
            .groups
            .iter()
            .filter(|(_, below)| below.parent_id == Some(id))
            .map(|(&below, _)| self.total_headcount(below))
            .sum::<Result<u64, _>>()?;
        Ok(u64::from(group.headcount) + below)
    }

    /// Spreads the members of a group over the segments of a bar, each segment counted from
    /// the middle one. Those not written rest where the group does.
    pub fn spread(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        property: Id<Property>,
        segments: &BTreeMap<i8, u32>,
    ) -> Result<(), EntityError> {
        let headcount = self.group(id).ok_or(EntityError::NotAGroup(id))?.headcount;
        let rules = catalog.rules().ok_or(EntityError::NoSegments)?;
        let row = catalog
            .property(property)
            .ok_or(EntityError::UnknownProperty(property))?;
        if row.kind == PropertyKind::Number {
            return Err(EntityError::NotABar(property));
        }
        let found = self.resolve(catalog, id, property)?;
        let mut placed = 0;
        for (&segment, &count) in segments {
            let steps = usize::from(segment.unsigned_abs());
            if segment == 0 || steps > rules.levels.len() {
                return Err(EntityError::Segment(segment));
            }
            placed += u64::from(count);
        }
        let left = u64::from(headcount)
            .checked_sub(placed)
            .ok_or(EntityError::TooManyPlaced { placed, headcount })?;
        let left = u32::try_from(left).expect("no more than the headcount");

        self.parts
            .retain(|&(of, on, _), _| (of, on) != (id, property));
        // Everyone alike needs no row.
        if placed > 0 {
            let all = segments.iter().map(|(&segment, &count)| (segment, count));
            for (segment, count) in all.chain([(0, left)]) {
                if count == 0 {
                    continue;
                }
                let away = middle(rules, segment);
                let value = found.rest.plus(away).clamp(found.reach.0, found.reach.1);
                let part = Part { count, value };
                self.parts.insert((id, property, segment), part);
            }
        }
        self.saved = false;
        Ok(())
    }

    /// The parts of a group on one bar, from the lowest temperament to the highest. None when
    /// all its members are alike.
    pub fn parts(
        &self,
        id: Id<Entity>,
        property: Id<Property>,
    ) -> impl Iterator<Item = (i8, Part)> {
        self.parts
            .range((id, property, i8::MIN)..=(id, property, i8::MAX))
            .map(|(&(.., segment), &part)| (segment, part))
    }

    /// How many members are read in each segment of a bar, from the lowest to the highest.
    pub fn distribution(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        property: Id<Property>,
    ) -> Result<Vec<u64>, EntityError> {
        let group = self.group(id).ok_or(EntityError::NotAGroup(id))?;
        let rules = catalog.rules().ok_or(EntityError::NoSegments)?;
        let row = catalog
            .property(property)
            .ok_or(EntityError::UnknownProperty(property))?;
        if row.kind == PropertyKind::Number {
            return Err(EntityError::NotABar(property));
        }
        let found = self.resolve(catalog, id, property)?;
        let on_entity = self.effects_of(catalog, self.entity(id)?)?;
        let sides = rules.levels.len();
        let mut counts = vec![0; 2 * sides + 1];
        let mut count_at = |value: Value, members: u32| {
            let at = level(rules, value) + i64::try_from(sides).expect("a few levels");
            counts[usize::try_from(at).expect("a segment of the bar")] += u64::from(members);
        };
        let mut alike = true;
        for (_, part) in self.parts(id, property) {
            alike = false;
            let read = read_of(catalog, &on_entity, row, found.limits, part.value);
            count_at(read, part.count);
        }
        if alike {
            count_at(found.value, group.headcount);
        }
        Ok(counts)
    }
}

// The average of amounts in thousandths, each counted as many times as said; nothing of nothing.
pub(super) fn average(amounts: impl Iterator<Item = (i64, u32)>) -> Option<i64> {
    let (mut sum, mut count) = (0_i128, 0_i128);
    for (amount, times) in amounts {
        sum += i128::from(amount) * i128::from(times);
        count += i128::from(times);
    }
    let average = sum.checked_div(count)?;
    Some(i64::try_from(average).expect("within the amounts averaged"))
}

// What is read of the bar of a part: with the effects on the group, within its limits.
pub(super) fn read_of(
    catalog: &Catalog,
    on_entity: &[ActiveEffect],
    row: &Property,
    limits: Limits,
    value: Value,
) -> Value {
    let (value, _) = effects::modify(catalog, on_entity, row, value);
    value.clamp(limits.min, limits.max)
}

// The middle of a segment of temperament. One past the last level the rules hold counts as the
// last.
pub(super) fn middle(rules: &Rules, segment: i8) -> Value {
    let Some(last) = rules.levels.len().checked_sub(1) else {
        return Value::ZERO;
    };
    let Some(steps) = usize::from(segment.unsigned_abs()).checked_sub(1) else {
        return Value::ZERO;
    };
    let steps = steps.min(last);
    let start = rules.levels[steps].thousandths();
    let [low, high] = rules.bar;
    let side = if segment < 0 { low } else { high };
    let end = side.thousandths().abs();
    // A segment stops one point short of the next, the last one at the end of the bar.
    let stop = rules
        .levels
        .get(steps + 1)
        .map_or(end, |next| next.thousandths() - 1_000);
    let size = i64::midpoint(start, stop.min(end));
    Value::from_thousandths(size * i64::from(segment.signum()))
}

#[cfg(test)]
mod tests;
