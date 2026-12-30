//! What a group does: of its members, those the conditions are true of each have their chance,
//! as a person has. A few of them do it each day, as many as would in the long run of people
//! alone, who do it and then wait.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::catalog::Catalog;
use crate::catalog::records::{Condition, Property, PropertyKind, Test, Trigger};
use crate::id::Id;
use crate::region::effects::ALL_MEMBERS;
use crate::region::entity::{Entity, OwnValue};
use crate::region::events::{CERTAIN, Drawn, risk, subject};
use crate::region::group::{self, Part};
use crate::region::reading::Reading;
use crate::region::{EntityError, Region};
use crate::time::SECONDS_PER_DAY;
use crate::value::Value;

// Chances and shares are counted here in thousand millionths.
const ONE: u128 = 1_000_000_000;

/// Who among a group does the act noted for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::region) struct Turnout {
    members: u32,
    // The bar whose parts did it unevenly, and the share of each that did.
    of: Option<Id<Property>>,
    parts: BTreeMap<i8, u32>,
    // The share of the whole group.
    all: u32,
}

impl Turnout {
    pub(in crate::region) fn members(&self) -> u32 {
        self.members
    }

    // The bar whose parts did it unevenly, and the share of each that did.
    pub(in crate::region) fn uneven(&self) -> Option<(Id<Property>, &BTreeMap<i8, u32>)> {
        self.of.map(|of| (of, &self.parts))
    }

    // The share of an amount that falls on a part of a bar, or on all of it.
    fn of(&self, property: Id<Property>, segment: i8, amount: Value) -> Value {
        let part = self
            .parts
            .get(&segment)
            .filter(|_| self.of == Some(property));
        let share = i128::from(part.copied().unwrap_or(self.all));
        let one = i128::try_from(ONE).expect("a thousand million");
        let shared = i128::from(amount.thousandths()) * share / one;
        Value::from_thousandths(i64::try_from(shared).expect("less than the amount"))
    }
}

// Members of one segment of a bar, or all of a group alike on it, and what is read of them, with
// the share of them that reads each.
type Row = (i8, u32, Vec<(u32, Value)>);

impl Reading<'_> {
    // Who of a group does an act today, or nobody.
    pub(in crate::region) fn turnout(
        &mut self,
        actor: &Entity,
        trigger: &Trigger,
        drawn: Drawn,
    ) -> Result<Option<Turnout>, EntityError> {
        let headcount = self.region.members(actor.id);
        // What is true of the group as a whole, its place and its tags, is read as for anyone.
        let (values, whole): (Vec<&Condition>, Vec<&Condition>) =
            trigger.conditions.iter().partition(|condition| {
                subject(actor, condition.on) == Some(actor.id) && property_of(condition).is_some()
            });
        let of_whole = Trigger {
            conditions: whole.into_iter().copied().collect(),
            ..trigger.clone()
        };
        let mut chance = ONE * u128::from(self.odds(actor, &of_whole)?) / u128::from(CERTAIN);
        // The bar of the first condition counts the members; the others thin them out.
        let first = values.first().and_then(|condition| property_of(condition));
        let mut counted: Vec<(i8, u32, u128)> = vec![(0, headcount, ONE)];
        // The share of the members that the other values leave: those they are not true of
        // never do it, however long one waits.
        let mut pool = ONE;
        let mut seen = Vec::new();
        for property in values.iter().filter_map(|condition| property_of(condition)) {
            if seen.contains(&property) {
                continue;
            }
            seen.push(property);
            let Some(rows) = self.members_on(actor.id, property)? else {
                return Ok(None);
            };
            let mut held: Vec<_> = rows
                .iter()
                .map(|&(at, count, _)| (at, count, ONE))
                .collect();
            for condition in values.iter().filter(|c| property_of(c) == Some(property)) {
                // Members of whom the condition can be true, counted in millionths.
                let mut reached = 0;
                for ((_, count, readings), held) in rows.iter().zip(&mut held) {
                    let mut holds = 0;
                    for &(share, value) in readings {
                        let one = self.holds(actor.id, condition.test, value)?;
                        holds += u128::from(share) * one;
                        reached += u128::from(*count) * u128::from(share) * u128::from(one > 0);
                    }
                    held.2 = held.2 * (holds / u128::from(ALL_MEMBERS)) / ONE;
                }
                let least = u128::from(condition.share.unwrap_or(0));
                if reached * 100 < least * u128::from(headcount) * u128::from(ALL_MEMBERS) {
                    return Ok(None);
                }
            }
            if Some(property) == first {
                counted = held;
            } else {
                let (mut may, mut chances) = (0, 0);
                for &(_, count, held) in &held {
                    may += u128::from(count) * u128::from(held > 0);
                    chances += u128::from(count) * held;
                }
                if may == 0 {
                    return Ok(None);
                }
                pool = pool * may / u128::from(headcount);
                chance = chance * (chances / may) / ONE;
            }
        }
        let wait = u128::from((trigger.cooldown / SECONDS_PER_DAY).max(1));
        // A person with a daily chance who waits after doing it does it, in the long run, once
        // in that many days: the same number of members do it each day, with no one's wait to
        // hold.
        let (mut today, mut shares) = (0, Vec::new());
        for (segment, count, held) in counted {
            let daily = chance * held / ONE;
            let often = daily * ONE / (daily * (wait - 1) + ONE);
            today += u128::from(count) * often * pool / ONE;
            shares.push((segment, often));
        }
        // The part of a member left over is one, on the days chance has it.
        let number = u128::from(drawn.number()) % ONE;
        let members = today / ONE + u128::from(number < today % ONE);
        if members == 0 {
            return Ok(None);
        }
        let share = |part: u128| u32::try_from(part.min(ONE)).expect("at most the whole");
        let parts = shares.into_iter().map(|(segment, part)| {
            // Each part is drawn towards the whole number of those who act.
            let fitted = (part * pool / ONE * members * ONE)
                .checked_div(today)
                .unwrap_or(part);
            (segment, share(fitted))
        });
        Ok(Some(Turnout {
            members: u32::try_from(members).expect("at most the headcount"),
            of: first,
            parts: parts.collect(),
            all: share(members * ONE / u128::from(headcount)),
        }))
    }

    // What is read of each part of a group on a bar, or nothing when it lacks the property.
    fn members_on(
        &mut self,
        id: Id<Entity>,
        property: Id<Property>,
    ) -> Result<Option<Vec<Row>>, EntityError> {
        if self.read(id, property)?.is_none() {
            return Ok(None);
        }
        let found = self.found(id, property)?;
        let region = self.region;
        let Some(row) = self.catalog.property(property) else {
            return Err(EntityError::UnknownProperty(property));
        };
        let on_entity = region.effects_of(self.catalog, region.entity(id)?)?;
        let parts = region.parts(id, property).map(|(segment, part)| {
            let on = region.on_part(self.catalog, &on_entity, id, property, segment);
            let read = group::readings(self.catalog, &on, row, found.limits, part.value);
            (segment, part.count, read)
        });
        let mut rows: Vec<_> = parts.collect();
        if rows.is_empty() {
            let read = group::readings(self.catalog, &on_entity, row, found.limits, found.moment);
            rows.push((0, region.members(id), read));
        }
        Ok(Some(rows))
    }

    // The chance a value condition gives a member whose bar is there.
    fn holds(&mut self, actor: Id<Entity>, test: Test, read: Value) -> Result<u128, EntityError> {
        Ok(match test {
            Test::AtLeast { value, .. } => ONE * u128::from(read >= value),
            Test::AtMost { value, .. } => ONE * u128::from(read <= value),
            Test::Risk {
                from,
                to,
                most,
                curve,
                with,
                ..
            } => {
                let risk = risk(read, [from, to], most, curve);
                let risk = self.swayed(actor, risk, with)?;
                ONE * u128::from(risk) / u128::from(CERTAIN)
            }
            Test::Has { .. } | Test::Lacks { .. } => ONE,
        })
    }
}

fn property_of(condition: &Condition) -> Option<Id<Property>> {
    match condition.test {
        Test::AtLeast { property, .. }
        | Test::AtMost { property, .. }
        | Test::Risk { property, .. } => Some(property),
        Test::Has { .. } | Test::Lacks { .. } => None,
    }
}

impl Region {
    // Writes a change on a group: on each part of the bar, as much as its members did it, or
    // the whole amount when the act is another's.
    pub(in crate::region) fn change_group(
        &mut self,
        catalog: &Catalog,
        fact: Id<crate::region::entity::Fact>,
        group: Id<Entity>,
        (property, amount, lasting): (Id<Property>, Value, bool),
        turnout: Option<&Turnout>,
    ) -> Result<(), EntityError> {
        let falls = |segment| turnout.map_or(amount, |t| t.of(property, segment, amount));
        let found = self.resolve(catalog, group, property)?;
        let (low, high) = found.reach;
        let parts: Vec<_> = self.parts(group, property).collect();
        // Where the group rests moves by what falls on all of it, and every part with it.
        let all = turnout.map_or(amount, |t| t.of(property, i8::MIN, amount));
        let own = self.values.get(&(group, property));
        let own = own.and_then(|own| own.base);
        // A number that is changed stays changed, as for one.
        let number = catalog
            .property(property)
            .is_some_and(|row| row.kind == PropertyKind::Number);
        let base = if lasting || number {
            Some(found.rest.plus(all).clamp(low, high))
        } else {
            own
        };
        if parts.is_empty() {
            let value = found.moment.plus(all).clamp(low, high);
            self.values
                .insert((group, property), OwnValue { base, value });
        } else {
            for (segment, part) in parts {
                let value = part.value.plus(falls(segment)).clamp(low, high);
                let part = Part { value, ..part };
                self.parts.insert((group, property, segment), part);
            }
            if let Some(value) = base {
                self.values
                    .insert((group, property), OwnValue { base, value });
            }
        }
        self.causes.insert((group, property), fact);
        self.saved = false;
        Ok(())
    }
}
