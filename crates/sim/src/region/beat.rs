//! The beat of a region, once a day: links are read on the values of the day before, effects
//! that are over end, then every value takes one step towards its target.

use std::collections::BTreeMap;

use super::entity::OwnValue;
use super::group::{Part, average, middle};
use super::pace;
use super::reading::Reading;
use super::swing;
use super::{EntityError, Region};
use crate::catalog::Catalog;
use crate::catalog::records::PropertyKind;
use crate::time::GameTime;
use crate::value::Value;

impl Region {
    /// Computes one day, at `now`. The seed of the world decides the chances of the triggers.
    pub fn beat(&mut self, catalog: &Catalog, now: GameTime, seed: u64) -> Result<(), EntityError> {
        // Whoever's turn came at a way has left, on that date.
        self.let_in(catalog, now)?;
        // What the day gone by did to those under way, before those due leave the zones.
        self.endanger(catalog, now, seed)?;
        // Whoever is due has arrived: they meet those there from this day on.
        self.arrive_until(catalog, now, seed)?;
        // Effects end first: one that is over weighs nothing on this day.
        self.end_effects(now);
        self.forget(catalog, now);
        self.happen(catalog, now)?;
        let mut moves = Vec::new();
        let mut moved_parts = Vec::new();
        // Every target is found before any value moves, so the order of the entities says nothing
        // and a reaction comes one day later at the earliest.
        let mut reading = Reading::new(self, catalog);
        let mut pushes = Vec::new();
        // What each entity has got used to by today; all that is left out is forgotten.
        let mut habits = BTreeMap::new();
        let arrived = catalog
            .rules()
            .map_or(0, |rules| i64::from(rules.arrived) * 1_000);
        for entity in self.entities() {
            for property in catalog.properties() {
                if self.model(catalog, entity, property.id).is_none() {
                    continue;
                }
                let key = (entity.id, property.id);
                reading.amounts(entity, property.id, &mut pushes)?;
                let worn = self.wear(&mut reading, entity, property.id, &pushes, &mut habits)?;
                // A group spread over a bar moves part by part.
                let parts: Vec<_> = self.parts(entity.id, property.id).collect();
                if pushes.is_empty() && !self.values.contains_key(&key) && parts.is_empty() {
                    continue;
                }
                let found = reading.found(entity.id, property.id)?;
                let felt = pushes.iter().enumerate().map(|(at, &(_, amount))| {
                    amount.plus(worn.get(at).copied().unwrap_or(Value::ZERO))
                });
                let pushed = felt.fold(Value::ZERO, Value::plus);
                // Each part rests its own way from the group, and feels the same pushes.
                let rules = catalog.rules().filter(|_| !parts.is_empty());
                let ways: Vec<_> = rules.map_or_else(Vec::new, |rules| {
                    let way = |&(segment, part): &(i8, Part)| {
                        let rest = found.rest.plus(middle(rules, segment));
                        let rest = rest.clamp(found.reach.0, found.reach.1);
                        let target = aim(rest, [pushed].into_iter(), found.reach);
                        (segment, part, target)
                    };
                    parts.iter().map(way).collect()
                });
                // Turning back is noted once for the whole group, on where its members head
                // on average.
                let targets = ways.iter();
                let targets = targets.map(|&(_, part, to)| (to.thousandths(), part.count));
                let target = average(targets).map_or_else(
                    || aim(found.rest, [pushed].into_iter(), found.reach),
                    Value::from_thousandths,
                );
                let swing = self.swings.get(&key).copied();
                // The end of the way is walked in steps too small to see: it counts as arrived,
                // so that the calm days can start.
                let gap = target.minus(found.moment).thousandths();
                let way = if gap.abs() < arrived { 0 } else { gap.signum() };
                let swing = swing::turn(catalog, swing, way, target, now);
                let mut one_step = |path| {
                    let speed = found.limits.speed;
                    let speed = self.paced(&mut reading, entity, property, speed, path)?;
                    // What turning back took away lowers the speed, and with it both the share
                    // of the way covered and the most moved in a day.
                    let speed = swing.map_or(speed, |swing| swing.slowed(speed));
                    Ok::<_, EntityError>(step(catalog, property.kind, path, speed))
                };
                if ways.is_empty() {
                    let next = one_step((found.moment, target))?;
                    moves.push((key, Some(next), found.rest, swing));
                } else {
                    for (segment, part, target) in ways {
                        let value = one_step((part.value, target))?;
                        let next = Part { value, ..part };
                        moved_parts.push(((entity.id, property.id, segment), next));
                    }
                    moves.push((key, None, found.rest, swing));
                }
            }
        }
        if self.habits != habits {
            self.habits = habits;
            self.saved = false;
        }
        for (key, next, rest, swing) in moves {
            if let Some(swing) = swing
                && self.swings.insert(key, swing) != Some(swing)
            {
                self.saved = false;
            }
            // The parts of a group are written apart.
            let Some(next) = next else { continue };
            let base = self.values.get(&key).and_then(|own| own.base);
            let before = self.values.get(&key).map(|own| own.value);
            // A value is only kept when it differs from the resting one.
            let kept = (base.is_some() || next != rest).then_some(next);
            if before == kept {
                continue;
            }
            match kept {
                Some(value) => self.values.insert(key, OwnValue { base, value }),
                None => self.values.remove(&key),
            };
            self.saved = false;
        }
        for (key, part) in moved_parts {
            if self.parts.insert(key, part) != Some(part) {
                self.saved = false;
            }
        }
        // Values the loop above no longer visits are forgotten here too.
        let held = self.swings.len();
        self.swings
            .retain(|_, swing| swing::is_kept(catalog, *swing, now));
        if self.swings.len() != held {
            self.saved = false;
        }
        // Before the triggers are watched: who does an act is counted on the groups as they are.
        self.split_groups(catalog, now);
        self.merge_groups(catalog, now)?;
        self.watch(catalog, now, seed)
    }
}

// Where pushes send a value. Not held by the limits of the moment: an effect that narrows them
// changes what is read, never what is stored.
pub(super) fn aim(
    rest: Value,
    pushes: impl Iterator<Item = Value>,
    reach: (Value, Value),
) -> Value {
    let sum = pushes.fold(rest, Value::plus);
    sum.clamp(reach.0, reach.1)
}

// One day towards the target. A number moves by its speed. A bar covers that percentage of what
// is left, so that a weak cause moves it slowly, and never more than its speed in points. A bar
// leaving zero slows down the further it is; a slow bar is slowed both ways.
fn step(
    catalog: &Catalog,
    kind: PropertyKind,
    (from, target): (Value, Value),
    speed: Value,
) -> Value {
    let gap = target.minus(from).thousandths();
    let now = from.thousandths();
    let slowed = match kind {
        PropertyKind::Number => false,
        PropertyKind::SlowBar => true,
        PropertyKind::Bar => pace::rises(from, target),
    };
    let mut speed = speed.thousandths();
    if let Some(rules) = catalog.rules().filter(|_| slowed) {
        let resistance = rules.resistance.thousandths();
        // Wider than a value, so that the product cannot overflow before the division.
        let kept = i128::from(speed) * i128::from(resistance - now.abs()) / i128::from(resistance);
        speed = i64::try_from(kept).expect("less than the speed");
    }
    if kind != PropertyKind::Number {
        let most = catalog
            .rules()
            .map_or(speed, |rules| pace::most(rules, speed));
        speed = pace::of_the_way(gap, speed, most);
    }
    from.plus(Value::from_thousandths(gap.clamp(-speed, speed)))
}

#[cfg(test)]
mod tests;
