//! Who a crisis is aimed at: the source of the strongest push, from outside the actor, towards
//! what set it off.

use std::cmp::Reverse;

use super::entity::{Aim, Entity};
use super::reading::Reading;
use super::{EntityError, Region};
use crate::catalog::records::{Condition, Link, Scope, Target, Test};
use crate::id::Id;

// The strongest push so far: its strength and link, then whom it names.
type Named = ((i64, Reverse<Id<Link>>), Id<Entity>, Id<Link>);

impl Region {
    // Looked at the day the trigger draws: what is worn out counts for what it still pushes.
    // Nobody, if nothing outside pushes that way.
    pub(super) fn aim(
        &self,
        reading: &mut Reading<'_>,
        actor: &Entity,
        conditions: &[Condition],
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
                    .filter(|source| source.id != actor.id && source.id != subject)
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
                    best = Some((rank, source.id, push.link));
                }
            }
        }
        let Some((_, mut target, link_id)) = best else {
            return Ok(None);
        };
        // A place that pushes because of what someone did to it: that one is aimed at.
        if let Some(link) = catalog.links().find(|link| link.id == link_id)
            && link.scope == Scope::Contents
        {
            let author = self
                .causes
                .get(&(target, link.intensity_property_id))
                .and_then(|fact| self.facts.get(fact))
                .map(|fact| fact.actor_id);
            if let Some(author) = author.filter(|&author| author != actor.id) {
                target = author;
            }
        }
        Ok(Some(Aim {
            entity_id: target,
            link_id,
        }))
    }
}
