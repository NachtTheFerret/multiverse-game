//! How fast a bar moves: its speed, changed by what the one who lives with it is, then a
//! share of the way left to go each day.

use crate::catalog::records::{More, Property, PropertyKind, Rules};
use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::reading::Reading;
use crate::region::{EntityError, Region};
use crate::value::Value;

// A speed of 100 points is the whole of the way left: a bar never covers more in a day.
const WHOLE: i64 = 100_000;

impl Region {
    // The speed of a property for this entity, going from a value towards a target.
    pub(in crate::region) fn paced(
        &self,
        reading: &mut Reading<'_>,
        entity: &Entity,
        property: &Property,
        speed: Value,
        (from, target): (Value, Value),
    ) -> Result<Value, EntityError> {
        let catalog = reading.catalog;
        let of = if rises(from, target) {
            property.pacing.rise
        } else {
            property.pacing.fall
        };
        let (Some(of), Some(rules)) = (of, catalog.rules()) else {
            return Ok(speed);
        };
        let Some(percent) = self.share(reading, rules, entity, of.property_id)? else {
            return Ok(speed);
        };
        Ok(changed(rules, speed, percent, of.more))
    }

    // How much of a property an entity has, in percent of the usual, or nothing when the
    // entity does not have it at all.
    pub(in crate::region) fn share(
        &self,
        reading: &mut Reading<'_>,
        rules: &Rules,
        entity: &Entity,
        property: Id<Property>,
    ) -> Result<Option<i128>, EntityError> {
        let catalog = reading.catalog;
        if self.model(catalog, entity, property).is_none() {
            return Ok(None);
        }
        let row = catalog
            .property(property)
            .ok_or(EntityError::UnknownProperty(property))?;
        let value = reading.found(entity.id, property)?.value;
        Ok(Some(match row.kind {
            PropertyKind::Number => {
                i128::from(value.thousandths()) * 100 / i128::from(row.reference.thousandths())
            }
            PropertyKind::Bar | PropertyKind::SlowBar => i128::from(bar_factor(rules, value)),
        }))
    }
}

// Whether going towards the target takes a bar away from zero.
pub(in crate::region) fn rises(from: Value, target: Value) -> bool {
    let now = from.thousandths();
    now == 0 || now.signum() == target.minus(from).thousandths().signum()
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

// A speed made faster or slower by a share held within the bounds of the world.
fn changed(rules: &Rules, speed: Value, percent: i128, more: More) -> Value {
    let [least, most] = rules.speed_ratio.map(i128::from);
    let percent = percent.clamp(least, most);
    let speed = i128::from(speed.thousandths());
    let found = match more {
        More::Faster => speed * percent / 100,
        More::Slower => speed * 100 / percent,
    };
    Value::from_thousandths(i64::try_from(found.min(i128::from(WHOLE))).expect("held under it"))
}

// The most points a bar moves in a day: its speed, for a bar that reaches 100 either way, and in
// proportion to the furthest bound for another. Never nothing for a bar that can move.
pub(in crate::region) fn most(rules: &Rules, speed: i64) -> i64 {
    let [low, high] = rules.bar.map(|bound| bound.thousandths().unsigned_abs());
    let most = i128::from(speed) * i128::from(low.max(high)) / i128::from(WHOLE);
    let most = i64::try_from(most).unwrap_or(i64::MAX);
    most.max(speed.min(1))
}

// The most a bar moves today: `speed` percent of the way left, never more than `most` points,
// and never rounded to nothing, so that it arrives.
pub(in crate::region) fn of_the_way(gap: i64, speed: i64, most: i64) -> i64 {
    if speed == 0 {
        return 0;
    }
    let share = i128::from(gap.unsigned_abs()) * i128::from(speed.min(WHOLE)) / i128::from(WHOLE);
    let share = i64::try_from(share).unwrap_or(most);
    share.clamp(1, most)
}

#[cfg(test)]
mod tests;
