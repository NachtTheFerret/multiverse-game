//! Who a crisis is aimed at: the source of the strongest push, from outside the actor, towards
//! what set it off.

use std::cmp::Reverse;

use serde::{Deserialize, Serialize};

use crate::catalog::Catalog;
use crate::catalog::records::{Condition, Link, Property, PropertyKind, Scope, Target, Test};
use crate::id::Id;
use crate::region::effects::{self, EffectSource, EffectStatus};
use crate::region::entity::{Aim, Entity};
use crate::region::reading::Reading;
use crate::region::{EntityError, Region};
use crate::time::{GameTime, SECONDS_PER_DAY};
use crate::value::Value;

/// The last to have moved a value of a place by much.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::region) struct Mover {
    pub(in crate::region) actor_id: Id<Entity>,
    pub(in crate::region) at: GameTime,
    pub(in crate::region) up: bool,
}

// The strongest push so far: its strength and link, then whom it names.
type Named = ((i64, Reverse<Id<Link>>), Id<Entity>, Id<Link>, i64);

impl Region {
    // Looked at the day the trigger draws: what is worn out counts for what it still pushes.
    // Nobody, if nothing outside pushes that way.
    pub(in crate::region) fn aim(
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
            && let Some(author) =
                self.author(catalog, target, link.intensity_property_id, way, now)?
            && author != actor.id
        {
            target = author;
        }
        Ok(Some(Aim {
            entity_id: target,
            link_id,
        }))
    }

    // Who is behind what a place now pushes: whoever put an effect that still holds on it, or
    // last moved it for good by much, lately. The later of the two, and only one that goes the
    // way it now pushes: calming a place makes nobody the cause of its anger.
    fn author(
        &self,
        catalog: &Catalog,
        place: Id<Entity>,
        property: Id<Property>,
        way: i64,
        now: GameTime,
    ) -> Result<Option<Id<Entity>>, EntityError> {
        let moved = self.movers.get(&(place, property)).filter(|mover| {
            let days = now.seconds().saturating_sub(mover.at.seconds()) / SECONDS_PER_DAY;
            let lately = catalog
                .rules()
                .is_some_and(|rules| days < u64::from(rules.author_days));
            lately && mover.up == (way > 0)
        });
        let mut latest = moved.map(|mover| (mover.at, mover.actor_id));
        let Some(row) = catalog.property(property) else {
            return Ok(None);
        };
        // What each effect really does to what is read, those cut left aside.
        let on_place = self.effects_of(catalog, self.entity(place)?)?;
        let (_, applied) = effects::modify(catalog, &on_place, row, Value::ZERO);
        for done in applied {
            let goes = [done.add.thousandths(), done.percent]
                .iter()
                .any(|amount| amount.signum() == way);
            if done.status != EffectStatus::Counted || !goes {
                continue;
            }
            // One that reaches the place from around it was put there, not here.
            let around = done.sources.iter().find_map(|source| match *source {
                EffectSource::From(holder) => Some(holder),
                EffectSource::Profile(_) | EffectSource::Own => None,
            });
            let put = self.effects.get(&(around.unwrap_or(place), done.effect));
            let put = put.and_then(|put| Some((put.since, put.by_id?)));
            if let Some((since, by)) = put
                && latest.is_none_or(|(at, _)| since >= at)
            {
                latest = Some((since, by));
            }
        }
        Ok(latest.map(|(_, author)| author))
    }

    // Notes who moved a value of a place for good by a level or more, counting what it really
    // moved. A smaller move leaves the last large one standing.
    pub(in crate::region) fn remember_mover(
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
