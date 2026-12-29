//! A push that goes on wears out, or gets worse: each entity remembers, for each such link, one
//! number: how much of the push it has got used to.

use std::collections::BTreeMap;

use super::entity::Entity;
use super::reading::Reading;
use super::{EntityError, Region};
use crate::catalog::records::{Link, Property, PropertyKind, Rules, Stretch, Wear};
use crate::id::Id;
use crate::value::Value;

// A habit is counted a million times finer than a value: over centuries, a day of it is far less
// than the smallest value, and rounding it up would wear a push out long before its time.
const FINE: i64 = 1_000_000;

/// What the habits of an entity are kept under, each in millionths of a thousandth.
pub(super) type Habits = BTreeMap<(Id<Entity>, Id<Link>), i64>;

impl Region {
    // The habit of each of these pushes, none yet counting as nothing.
    pub(super) fn habits_of(&self, entity: Id<Entity>, pushes: &[(&Link, Value)]) -> Vec<i64> {
        let kept = |link: &Link| self.habits.get(&(entity, link.id)).copied();
        pushes
            .iter()
            .map(|&(link, _)| kept(link).unwrap_or(0))
            .collect()
    }

    // Gets an entity one day more used to what pushes a property: writes the habits of today in
    // `habits` and returns what they add to each push, or nothing when none of them wears.
    pub(super) fn wear(
        &self,
        reading: &mut Reading<'_>,
        entity: &Entity,
        property: Id<Property>,
        pushes: &[(&Link, Value)],
        habits: &mut Habits,
    ) -> Result<Vec<Value>, EntityError> {
        let catalog = reading.catalog;
        let wears = catalog.links_changing(property).any(|l| l.wear.is_some());
        let Some(rules) = catalog.rules().filter(|_| wears) else {
            return Ok(Vec::new());
        };
        let mut today = self.habits_of(entity.id, pushes);
        for link in catalog.links_changing(property) {
            let Some(wear) = &link.wear else { continue };
            let at = pushes.iter().position(|(pushing, _)| pushing.id == link.id);
            let had = self.habits.get(&(entity.id, link.id)).copied();
            let had = had.unwrap_or(0);
            // A push that stopped is one of nothing: it is forgotten day after day.
            let amount = at.map_or(Value::ZERO, |at| pushes[at].1);
            if had == 0 && amount == Value::ZERO {
                continue;
            }
            let days = self.days(reading, rules, entity, wear)?;
            let habit = next_habit(had, amount, days, wear.recover_days);
            if habit != 0 {
                habits.insert((entity.id, link.id), habit);
            }
            if let Some(at) = at {
                today[at] = habit;
            }
        }
        Ok(worn(rules, pushes, &today))
    }

    // The days this entity takes to get used to a push.
    fn days(
        &self,
        reading: &mut Reading<'_>,
        rules: &Rules,
        entity: &Entity,
        wear: &Wear,
    ) -> Result<u32, EntityError> {
        let catalog = reading.catalog;
        let Some((property, stretch)) = wear.days_property_id else {
            return Ok(wear.days);
        };
        if self.model(catalog, entity, property).is_none() {
            return Ok(wear.days);
        }
        let row = catalog
            .property(property)
            .ok_or(EntityError::UnknownProperty(property))?;
        let value = reading.found(entity.id, property)?.value;
        let percent = match row.kind {
            PropertyKind::Number => {
                i128::from(value.thousandths()) * 100 / i128::from(row.reference.thousandths())
            }
            PropertyKind::Bar | PropertyKind::SlowBar => i128::from(bar_factor(rules, value)),
        };
        Ok(days_for(rules, wear.days, percent, stretch))
    }
}

// The factor written for the segment a bar value is in.
fn bar_factor(rules: &Rules, value: Value) -> u16 {
    let size = value.thousandths().abs();
    let passed = rules
        .levels
        .iter()
        .take_while(|start| size >= start.thousandths())
        .count();
    let middle = rules.day_factors.len() / 2;
    if value < Value::ZERO {
        rules.day_factors[middle - passed]
    } else {
        rules.day_factors[middle + passed]
    }
}

// A number of days, shortened or stretched by a share held within the bounds of the world.
fn days_for(rules: &Rules, days: u32, percent: i128, stretch: Stretch) -> u32 {
    let [least, most] = rules.days_ratio.map(i128::from);
    let percent = percent.clamp(least, most);
    let days = i128::from(days);
    let found = match stretch {
        Stretch::Shorter => days * 100 / percent,
        Stretch::Longer => days * percent / 100,
    };
    u32::try_from(found.max(1)).unwrap_or(u32::MAX)
}

// A push in the unit of a habit. One past nine thousand million points is held there.
fn fine(amount: Value) -> i64 {
    let most = i64::MAX / FINE;
    amount.thousandths().clamp(-most, most) * FINE
}

// One day of the habit towards the push: getting used to a stronger one takes `days`, forgetting
// takes `recover`. A step is never rounded to nothing, so that it arrives.
fn next_habit(habit: i64, amount: Value, days: u32, recover: u32) -> i64 {
    let pushed = fine(amount);
    let gap = pushed.saturating_sub(habit);
    let stronger = habit == 0 || (habit.signum() == pushed.signum() && pushed.abs() > habit.abs());
    let span = u64::from(if stronger { days } else { recover });
    let step = gap.unsigned_abs().div_ceil(span);
    let step = i64::try_from(step).expect("no more than the gap");
    habit + step * gap.signum()
}

/// What getting used to them adds to each push, or takes away, from the habits of the day.
pub(super) fn worn(rules: &Rules, pushes: &[(&Link, Value)], habits: &[i64]) -> Vec<Value> {
    // In the direction of its push: how much of it is old, and how that changes it.
    let old: Vec<i128> = pushes
        .iter()
        .zip(habits)
        .map(|(&(link, amount), &habit)| {
            // Read to the nearest thousandth, so that a habit all but arrived counts as whole.
            let nearest = habit.saturating_add(FINE / 2 * habit.signum()) / FINE;
            let (pushed, habit) = (amount.thousandths(), nearest);
            if link.wear.is_none() || pushed.signum() != habit.signum() {
                return 0;
            }
            i128::from(pushed.unsigned_abs().min(habit.unsigned_abs()))
        })
        .collect();
    let new: Vec<i128> = pushes
        .iter()
        .zip(&old)
        .map(|(&(_, amount), old)| i128::from(amount.thousandths().unsigned_abs()) - old)
        .collect();
    pushes
        .iter()
        .enumerate()
        .map(|(at, &(link, amount))| {
            let Some(wear) = &link.wear else {
                return Value::ZERO;
            };
            let change = (i128::from(wear.lasting) - 100) * old[at] / 100;
            // Only what was worn can be woken, by what is new in the other pushes of its theme.
            let others: i128 = pushes
                .iter()
                .enumerate()
                .filter(|&(other, (link, pushing))| {
                    let theme = link.wear.as_ref().and_then(|it| it.theme.as_ref());
                    // One that pushes the other way soothes: it wakes nothing.
                    let along = pushing.thousandths().signum() == amount.thousandths().signum();
                    other != at && along && wear.theme.is_some() && theme == wear.theme.as_ref()
                })
                .map(|(other, _)| new[other])
                .sum();
            let woken = (-change)
                .max(0)
                .min(others * i128::from(rules.revive) / 100);
            let added = (change + woken) * i128::from(amount.thousandths().signum());
            Value::from_thousandths(i64::try_from(added).expect("a few times the push"))
        })
        .collect()
}

#[cfg(test)]
mod tests;
