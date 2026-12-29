//! Thresholds and what follows: triggers are watched at the end of a beat, the act happens at
//! the next one, and waits before it can happen again.

use std::collections::BTreeSet;

use sha2::{Digest, Sha256};

use super::entity::{Entity, Fact, OwnValue, TagChange};
use super::reading::Reading;
use super::{EntityError, Region};
use crate::catalog::Catalog;
use crate::catalog::records::{
    Action, Condition, Deed, Profile, PropertyKind, Tag, Target, Test, Trigger, Visibility,
};
use crate::id::Id;
use crate::time::{GameTime, SECONDS_PER_DAY};
use crate::value::Value;

const CERTAIN: u16 = 10_000;

impl Reading<'_> {
    // Whether every condition of a trigger is true of an actor.
    fn holds(&mut self, actor: &Entity, conditions: &[Condition]) -> Result<bool, EntityError> {
        for condition in conditions {
            let Some(subject) = subject(actor, condition.on) else {
                return Ok(false);
            };
            let holds = match condition.test {
                Test::AtLeast { property, value } => self
                    .read(subject, property)?
                    .is_some_and(|read| read >= value),
                Test::AtMost { property, value } => self
                    .read(subject, property)?
                    .is_some_and(|read| read <= value),
                Test::Has { tag } => self.tagged(subject, tag)?,
                Test::Lacks { tag } => !self.tagged(subject, tag)?,
            };
            if !holds {
                return Ok(false);
            }
        }
        Ok(true)
    }

    // What is read, or nothing for an entity that does not have the property.
    fn read(
        &mut self,
        id: Id<Entity>,
        property: Id<crate::catalog::records::Property>,
    ) -> Result<Option<Value>, EntityError> {
        let entity = self.region.entity(id)?;
        if self.region.model(self.catalog, entity, property).is_none() {
            return Ok(None);
        }
        Ok(Some(self.found(id, property)?.value))
    }

    fn tagged(&self, id: Id<Entity>, tag: Id<Tag>) -> Result<bool, EntityError> {
        let tags = self.region.tags(self.catalog, id)?;
        Ok(tags.iter().any(|found| found.tag == tag))
    }
}

impl Region {
    // Notes which acts happen next: every condition holds, the wait is over, chance agrees.
    pub(super) fn watch(
        &mut self,
        catalog: &Catalog,
        now: GameTime,
        seed: u64,
    ) -> Result<(), EntityError> {
        let acts: Vec<_> = catalog
            .profiles()
            .filter_map(|act| Some((act.id, catalog.trigger(act.trigger_id?)?)))
            .collect();
        let mut held = Vec::new();
        let mut reading = Reading::new(self, catalog);
        // Actor by actor: what one is like is read for all the triggers at once.
        for actor in self.entities.values() {
            for &(act, trigger) in &acts {
                let waits = self.waits.get(&(act, actor.id));
                if waits.is_some_and(|&until| now < until) {
                    continue;
                }
                if reading.holds(actor, &trigger.conditions)?
                    && draws(trigger, seed, act, actor.id, now)
                {
                    // Found now: what happens later the same day cannot have caused it.
                    let cause = self.cause(actor, &trigger.conditions);
                    held.push((act, actor.id, cause, now.after(trigger.cooldown)));
                }
            }
        }
        // They happen act by act, then actor by actor.
        held.sort_by_key(|&(act, actor, ..)| (act, actor));
        for (act, actor, cause, until) in held {
            self.waits.insert((act, actor), until);
            self.pending.push((act, actor, cause));
            self.saved = false;
        }
        Ok(())
    }

    // Does the acts noted at the last beat, and keeps a fact of each.
    pub(super) fn happen(&mut self, catalog: &Catalog, now: GameTime) -> Result<(), EntityError> {
        for (act, actor, cause) in std::mem::take(&mut self.pending) {
            self.saved = false;
            self.created += 1;
            let id = Id::new(self.id, self.created);
            let fact = Fact {
                id,
                act_profile_id: act,
                actor_id: actor,
                place_id: self.entity(actor)?.located_in_id,
                at: now,
                cause_id: cause,
            };
            self.facts.insert(id, fact);
            // An act brings the effects of its parents, as any profile does.
            let effects: BTreeSet<_> = catalog
                .lineage(act)
                .filter(|row| row.id == act || row.parent_id.is_some())
                .flat_map(|row| row.effects.iter().copied())
                .collect();
            for effect in effects {
                let Some(row) = catalog.effect(effect) else {
                    continue;
                };
                let lasts = !row.modifiers.is_empty();
                if row.actions.is_empty() {
                    if lasts {
                        self.add_effect(catalog, actor, effect, now)?;
                    }
                    continue;
                }
                // All of an effect or none of it: it is tried on a copy first.
                let mut draft = self.clone();
                let put = if lasts {
                    draft.add_effect(catalog, actor, effect, now)
                } else {
                    Ok(())
                };
                let done = put.and_then(|()| {
                    row.actions
                        .iter()
                        .try_for_each(|action| draft.act(catalog, fact, action, now))
                });
                if done.is_ok() {
                    *self = draft;
                }
            }
        }
        Ok(())
    }

    // The latest fact that moved one of the values the conditions look at.
    fn cause(&self, actor: &Entity, conditions: &[Condition]) -> Option<Id<Fact>> {
        conditions
            .iter()
            .filter_map(|condition| match condition.test {
                Test::AtLeast { property, .. } | Test::AtMost { property, .. } => {
                    let subject = subject(actor, condition.on)?;
                    self.causes.get(&(subject, property)).copied()
                }
                Test::Has { .. } | Test::Lacks { .. } => None,
            })
            .max()
    }

    fn act(
        &mut self,
        catalog: &Catalog,
        fact: Fact,
        action: &Action,
        now: GameTime,
    ) -> Result<(), EntityError> {
        let actor = self.entity(fact.actor_id)?;
        let targets: Vec<_> = match action.on {
            Target::Actor => vec![actor.id],
            Target::Place => actor.located_in_id.into_iter().collect(),
            Target::Present => {
                let place = actor.located_in_id;
                self.entities
                    .values()
                    .filter(|other| place.is_some() && other.located_in_id == place)
                    .map(|other| other.id)
                    .collect()
            }
        };
        for target in targets {
            // Among those present, what does not concern one is not done to it.
            if action.on == Target::Present && !self.concerns(catalog, target, action.deed)? {
                continue;
            }
            if let Some(tag) = action.with_tag
                && !self.tags(catalog, target)?.iter().any(|t| t.tag == tag)
            {
                continue;
            }
            self.deed(catalog, fact.id, target, action.deed, now)?;
        }
        Ok(())
    }

    // Whether an entity can be given what a deed does.
    fn concerns(&self, catalog: &Catalog, id: Id<Entity>, deed: Deed) -> Result<bool, EntityError> {
        let entity = self.entity(id)?;
        Ok(match deed {
            Deed::Change { property, .. } => self.model(catalog, entity, property).is_some(),
            _ => true,
        })
    }

    // Notes on a tag who wrote it.
    fn blame(&mut self, target: Id<Entity>, tag: Id<Tag>, fact: Id<Fact>) {
        let cause = self.facts.get(&fact).map(|fact| fact.actor_id);
        if let Some(written) = self.tags.get_mut(&(target, tag)) {
            written.cause_id = cause;
        }
    }

    fn deed(
        &mut self,
        catalog: &Catalog,
        fact: Id<Fact>,
        target: Id<Entity>,
        deed: Deed,
        now: GameTime,
    ) -> Result<(), EntityError> {
        match deed {
            Deed::Change {
                property,
                amount,
                lasting,
            } => {
                let found = self.resolve(catalog, target, property)?;
                let row = catalog
                    .property(property)
                    .ok_or(EntityError::UnknownProperty(property))?;
                let (low, high) = found.reach;
                // Stored within today's reach: a later action may widen it.
                let value = found.moment.plus(amount).clamp(low, high);
                // A number that is changed stays changed; a bar comes back unless told not to.
                let stays = lasting || row.kind == PropertyKind::Number;
                let own = self
                    .values
                    .get(&(target, property))
                    .and_then(|own| own.base);
                let base = if stays {
                    Some(found.rest.plus(amount).clamp(low, high))
                } else {
                    own
                };
                self.values
                    .insert((target, property), OwnValue { base, value });
                self.causes.insert((target, property), fact);
            }
            Deed::AddTag { tag } => {
                self.set_tag(catalog, target, tag, TagChange::Adds, Visibility::Visible)?;
                self.blame(target, tag, fact);
            }
            Deed::RemoveTag { tag } => {
                self.set_tag(
                    catalog,
                    target,
                    tag,
                    TagChange::Removes,
                    Visibility::Visible,
                )?;
                self.blame(target, tag, fact);
            }
            Deed::PutEffect { effect } => {
                self.add_effect(catalog, target, effect, now)?;
                let modifiers = catalog.effect(effect).map(|row| &row.modifiers);
                for modifier in modifiers.into_iter().flatten() {
                    if let Some(property) = modifier.property() {
                        self.causes.insert((target, property), fact);
                    }
                }
            }
            Deed::RemoveEffect { effect } => {
                self.effects.remove(&(target, effect));
            }
            Deed::AddProfile { profile, degree } => {
                // Who gave it is who gave it first: one already there keeps what it had.
                let had = self.profiles.get(&(target, profile));
                let held = had.is_some_and(|had| had.until.is_none());
                self.add_profile_at(catalog, target, profile, degree, now)?;
                let origin = self.facts.get(&fact).map(|fact| fact.actor_id);
                if let Some(added) = self.profiles.get_mut(&(target, profile))
                    && !held
                {
                    added.origin_id = origin;
                }
            }
            Deed::RemoveProfile { profile } => {
                let added = self.profiles.get_mut(&(target, profile));
                if let Some(added) = added.filter(|added| added.until.is_none()) {
                    added.until = Some(now);
                }
            }
        }
        Ok(())
    }
}

// Whom a condition is about.
fn subject(actor: &Entity, on: Target) -> Option<Id<Entity>> {
    match on {
        Target::Place => actor.located_in_id,
        Target::Actor | Target::Present => Some(actor.id),
    }
}

// The same seed, act, actor and day always draw the same, whatever else happens.
fn draws(trigger: &Trigger, seed: u64, act: Id<Profile>, actor: Id<Entity>, now: GameTime) -> bool {
    if trigger.chance >= CERTAIN {
        return true;
    }
    let mut digest = Sha256::new();
    for part in [
        seed,
        act.bits(),
        actor.bits(),
        now.seconds() / SECONDS_PER_DAY,
    ] {
        digest.update(part.to_le_bytes());
    }
    let digest = digest.finalize();
    let mut first = [0; 8];
    first.copy_from_slice(&digest[..8]);
    u64::from_le_bytes(first) % u64::from(CERTAIN) < u64::from(trigger.chance)
}

#[cfg(test)]
mod tests;
