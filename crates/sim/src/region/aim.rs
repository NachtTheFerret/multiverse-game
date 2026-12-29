//! Who a crisis is aimed at: the source of the strongest push, from outside the actor, towards
//! what set it off.

use std::cmp::Reverse;

use serde::{Deserialize, Serialize};

use super::entity::{Aim, Entity};
use super::reading::Reading;
use super::{EntityError, Region};
use crate::catalog::Catalog;
use crate::catalog::records::{Condition, Link, Property, PropertyKind, Scope, Target, Test};
use crate::id::Id;
use crate::time::{GameTime, SECONDS_PER_DAY};
use crate::value::Value;

/// The last to have moved a value of a place by much.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Mover {
    actor_id: Id<Entity>,
    at: GameTime,
    up: bool,
}

// The strongest push so far: its strength and link, then whom it names.
type Named = ((i64, Reverse<Id<Link>>), Id<Entity>, Id<Link>, i64);

impl Region {
    // Looked at the day the trigger draws: what is worn out counts for what it still pushes.
    // Nobody, if nothing outside pushes that way.
    pub(super) fn aim(
        &self,
        reading: &mut Reading<'_>,
        actor: &Entity,
        conditions: &[Condition],
        now: GameTime,
    ) -> Result<Option<Aim>, EntityError> {
        let catalog = reading.catalog;
        let mut best: Option<Named> = None;
        for condition in conditions {
            let (property, way) = match condition.test {
                Test::AtLeast { property, .. } => (property, 1),
                Test::AtMost { property, .. } => (property, -1),
                Test::Risk {
                    property, from, to, ..
                } => (property, if to > from { 1 } else { -1 }),
                Test::Has { .. } | Test::Lacks { .. } => continue,
            };
            let subject = match condition.on {
                Target::Place => actor.located_in_id,
                Target::Actor | Target::Present => Some(actor.id),
            };
            let Some(subject) = subject else {
                continue;
            };
            for push in self.pushes_read(reading, subject, property)? {
                let strength = way * push.amount.plus(push.worn).thousandths();
                // Among neighbours taken on average, the one who pushes the most that way.
                let source = push
                    .sources
                    .iter()
                    .filter(|source| source.id != actor.id)
                    .max_by_key(|source| {
                        let along = source.intensity * push.intensity.signum();
                        (along, Reverse(source.id))
                    });
                let Some(source) = source.filter(|_| strength > 0) else {
                    continue;
                };
                // At the same strength, the first link.
                let rank = (strength, Reverse(push.link));
                if best.is_none_or(|(held, ..)| rank > held) {
                    let way = push.intensity.signum();
                    best = Some((rank, source.id, push.link, way));
                }
            }
        }
        let Some((_, mut target, link_id, way)) = best else {
            return Ok(None);
        };
        // A place that pushes because of what someone did to it: that one is aimed at.
        if let Some(link) = catalog.links().find(|link| link.id == link_id)
            && link.scope == Scope::Contents
            && let Some(author) = self.author(catalog, target, link.intensity_property_id, way, now)
            && author != actor.id
        {
            target = author;
        }
        Ok(Some(Aim {
            entity_id: target,
            link_id,
        }))
    }

    // Who last moved a value of a place by much, lately and the way it now pushes: calming a
    // place makes nobody the cause of its anger.
    fn author(
        &self,
        catalog: &Catalog,
        place: Id<Entity>,
        property: Id<Property>,
        way: i64,
        now: GameTime,
    ) -> Option<Id<Entity>> {
        let mover = self.movers.get(&(place, property))?;
        let rules = catalog.rules()?;
        let days = now.seconds().saturating_sub(mover.at.seconds()) / SECONDS_PER_DAY;
        let lately = days < u64::from(rules.author_days);
        (lately && mover.up == (way > 0)).then_some(mover.actor_id)
    }

    // Notes who moved a value of a place for good by a level or more, counting what it really
    // moved. A smaller move leaves the last large one standing.
    pub(super) fn remember_mover(
        &mut self,
        catalog: &Catalog,
        (place, property): (Id<Entity>, Id<Property>),
        moved: Value,
        actor_id: Id<Entity>,
        now: GameTime,
    ) {
        let Some((rules, row)) = catalog.rules().zip(catalog.property(property)) else {
            return;
        };
        // A level of a bar, or one reference of a number.
        let enough = match row.kind {
            PropertyKind::Number => Some(row.reference),
            PropertyKind::Bar | PropertyKind::SlowBar => rules.levels.first().copied(),
        };
        let moved = moved.thousandths();
        let large = enough.is_some_and(|enough| {
            moved != 0 && moved.unsigned_abs() >= enough.thousandths().unsigned_abs()
        });
        if large {
            let mover = Mover {
                actor_id,
                at: now,
                up: moved > 0,
            };
            self.movers.insert((place, property), mover);
        }
    }
}

#[cfg(test)]
mod tests;
