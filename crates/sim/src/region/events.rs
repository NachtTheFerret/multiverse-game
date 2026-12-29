//! Thresholds and what follows: triggers are watched at the end of a beat, the act happens at
//! the next one, and waits before it can happen again.

use sha2::{Digest, Sha256};

use super::entity::{Entity, Fact, OwnValue, TagChange};
use super::{EntityError, Region};
use crate::catalog::Catalog;
use crate::catalog::records::{
    Action, Condition, Deed, Profile, PropertyKind, Target, Test, Trigger, Visibility,
};
use crate::id::Id;
use crate::time::{GameTime, SECONDS_PER_DAY};
use crate::value::Value;

const CERTAIN: u16 = 10_000;

impl Region {
    // Notes which acts happen next: every condition holds, the wait is over, chance agrees.
    pub(super) fn watch(
        &mut self,
        catalog: &Catalog,
        now: GameTime,
        seed: u64,
    ) -> Result<(), EntityError> {
        let mut held = Vec::new();
        for act in catalog.profiles() {
            let trigger = act.trigger_id.and_then(|id| catalog.trigger(id));
            let Some(trigger) = trigger else {
                continue;
            };
            for actor in self.entities.values() {
                let waits = self.waits.get(&(act.id, actor.id));
                if waits.is_some_and(|&until| now < until) {
                    continue;
                }
                if self.holds(catalog, actor, &trigger.conditions)?
                    && draws(trigger, seed, act.id, actor.id, now)
                {
                    held.push((act.id, actor.id, now.after(trigger.cooldown)));
                }
            }
        }
        for (act, actor, until) in held {
            self.waits.insert((act, actor), until);
            self.pending.push((act, actor));
            self.saved = false;
        }
        Ok(())
    }

    fn holds(
        &self,
        catalog: &Catalog,
        actor: &Entity,
        conditions: &[Condition],
    ) -> Result<bool, EntityError> {
        for condition in conditions {
            let subject = match condition.on {
                Target::Place => actor.located_in_id,
                Target::Actor | Target::Present => Some(actor.id),
            };
            let Some(subject) = subject else {
                return Ok(false);
            };
            let holds = match condition.test {
                Test::AtLeast { property, value } => self
                    .read(catalog, subject, property)?
                    .is_some_and(|read| read >= value),
                Test::AtMost { property, value } => self
                    .read(catalog, subject, property)?
                    .is_some_and(|read| read <= value),
                Test::Has { tag } => self.tags(catalog, subject)?.iter().any(|t| t.tag == tag),
                Test::Lacks { tag } => !self.tags(catalog, subject)?.iter().any(|t| t.tag == tag),
            };
            if !holds {
                return Ok(false);
            }
        }
        Ok(true)
    }

    // What is read, or nothing for an entity that does not have the property.
    fn read(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        property: Id<crate::catalog::records::Property>,
    ) -> Result<Option<Value>, EntityError> {
        if !catalog.concerns(self.entity(id)?.birth_profile_id, property) {
            return Ok(None);
        }
        Ok(Some(self.resolve(catalog, id, property)?.value))
    }

    // Does the acts noted at the last beat, and keeps a fact of each.
    pub(super) fn happen(&mut self, catalog: &Catalog, now: GameTime) -> Result<(), EntityError> {
        for (act, actor) in std::mem::take(&mut self.pending) {
            self.saved = false;
            let cause = self.cause(catalog, act, actor);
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
            let effects = catalog.profile(act).map(|act| act.effects.clone());
            for effect in effects.unwrap_or_default() {
                let Some(row) = catalog.effect(effect) else {
                    continue;
                };
                // All of an effect or none of it: it is tried on a copy first.
                let mut draft = self.clone();
                let lasts = !row.modifiers.is_empty();
                let done = if lasts {
                    draft.add_effect(catalog, actor, effect, now)
                } else {
                    Ok(())
                };
                let done = done.and_then(|()| {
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

    // The latest fact behind the values the conditions of this act look at.
    fn cause(&self, catalog: &Catalog, act: Id<Profile>, actor: Id<Entity>) -> Option<Id<Fact>> {
        let trigger = catalog.profile(act)?.trigger_id?;
        let conditions = &catalog.trigger(trigger)?.conditions;
        conditions
            .iter()
            .filter_map(|condition| match condition.test {
                Test::AtLeast { property, .. } | Test::AtMost { property, .. } => {
                    self.causes.get(&(actor, property)).copied()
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
            if let Some(tag) = action.with_tag
                && !self.tags(catalog, target)?.iter().any(|t| t.tag == tag)
            {
                continue;
            }
            self.deed(catalog, fact.id, target, action.deed, now)?;
        }
        Ok(())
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
            }
            Deed::RemoveTag { tag } => {
                self.set_tag(
                    catalog,
                    target,
                    tag,
                    TagChange::Removes,
                    Visibility::Visible,
                )?;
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
                self.add_profile_at(catalog, target, profile, degree, now)?;
            }
            Deed::RemoveProfile { profile } => {
                if let Some(added) = self.profiles.get_mut(&(target, profile)) {
                    added.until = Some(now);
                }
            }
        }
        Ok(())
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
