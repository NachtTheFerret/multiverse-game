//! Thresholds and what follows: triggers are watched at the end of a beat, the act happens at
//! the next one, and waits before it can happen again.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest, Sha256};

use crate::catalog::Catalog;
use crate::catalog::records::{
    Action, Condition, Deed, Effect, Profile, PropertyKind, Sway, Tag, Target, Test, Trigger,
    Visibility,
};
use crate::id::Id;
use crate::region::crowd::Turnout;
use crate::region::entity::{Entity, Fact, OwnValue, TagChange};
use crate::region::reading::Reading;
use crate::region::{EntityError, Region};
use crate::time::{GameTime, SECONDS_PER_DAY};
use crate::value::Value;

mod savepoint;

use savepoint::Savepoint;

pub(in crate::region) const CERTAIN: u16 = 10_000;

// How many already count today in each action of an effect of an act, on each target.
type Counted = BTreeMap<(Id<Profile>, Id<Effect>, usize, Id<Entity>), u32>;

struct Tally<'a> {
    counted: &'a mut Counted,
    of: (Id<Profile>, Id<Effect>, usize),
}

impl Reading<'_> {
    // The chance today that a trigger fires for an actor, in ten-thousandths: nothing unless
    // every condition is true of it, and each risk takes its share.
    pub(in crate::region) fn odds(
        &mut self,
        actor: &Entity,
        trigger: &Trigger,
    ) -> Result<u16, EntityError> {
        let mut odds = trigger.chance.min(CERTAIN);
        for condition in &trigger.conditions {
            let Some(subject) = subject(actor, condition.on) else {
                return Ok(0);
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
                Test::Risk {
                    property,
                    from,
                    to,
                    most,
                    curve,
                    with,
                } => {
                    let Some(read) = self.read(subject, property)? else {
                        return Ok(0);
                    };
                    let risk = risk(read, [from, to], most, curve);
                    let risk = self.swayed(actor.id, risk, with)?;
                    odds = share(odds, risk);
                    odds > 0
                }
            };
            if !holds {
                return Ok(0);
            }
        }
        Ok(odds)
    }

    // A risk as the property of the actor moves it, within the bounds of the world.
    pub(in crate::region) fn swayed(
        &mut self,
        actor: Id<Entity>,
        risk: u16,
        with: Option<(Id<crate::catalog::records::Property>, Sway)>,
    ) -> Result<u16, EntityError> {
        let (Some((of, sway)), Some(rules)) = (with, self.catalog.rules()) else {
            return Ok(risk);
        };
        let [least, most] = rules.risk_ratio.map(i64::from);
        let (Some(value), Some(row)) = (self.read(actor, of)?, self.catalog.property(of)) else {
            return Ok(risk);
        };
        // The value against its reference, in thousandths.
        let ratio = value.thousandths().saturating_mul(1_000) / row.reference.thousandths();
        let ratio = ratio.clamp(least * 10, most * 10);
        let swayed = match sway {
            Sway::Less => i64::from(risk) * 1_000 / ratio,
            Sway::More => i64::from(risk) * ratio / 1_000,
        };
        Ok(u16::try_from(swayed.min(i64::from(CERTAIN))).expect("at most certain"))
    }

    // What is read, or nothing for an entity that does not have the property.
    pub(in crate::region) fn read(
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

    pub(in crate::region) fn tagged(
        &self,
        id: Id<Entity>,
        tag: Id<Tag>,
    ) -> Result<bool, EntityError> {
        let tags = self.region.tags(self.catalog, id)?;
        Ok(tags.iter().any(|found| found.tag == tag))
    }
}

impl Region {
    // Notes which acts happen next: every condition holds, the wait is over, chance agrees.
    pub(in crate::region) fn watch(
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
        for actor in self.entities() {
            for &(act, trigger) in &acts {
                let waits = self.waits.get(&(act, actor.id));
                if waits.is_some_and(|&until| now < until) {
                    continue;
                }
                // A person does it or not; of a group, some of its members do.
                let (does, turnout) = if self.groups.contains_key(&actor.id) {
                    let drawn = Drawn {
                        seed,
                        act,
                        actor: actor.id,
                        now,
                    };
                    let turnout = reading.turnout(actor, trigger, drawn)?;
                    (turnout.is_some(), turnout)
                } else {
                    let odds = reading.odds(actor, trigger)?;
                    (odds > 0 && draws(odds, seed, act, actor.id, now), None)
                };
                if does {
                    // Found now: what happens later the same day cannot have caused it.
                    let cause = self.cause(actor, &trigger.conditions);
                    let aimed = catalog.profile(act).is_some_and(|row| row.aims);
                    let aim = if aimed {
                        self.aim(&mut reading, actor, &trigger.conditions, now)?
                    } else {
                        None
                    };
                    let until = now.after(trigger.cooldown);
                    held.push((act, actor.id, cause, aim, until, turnout));
                }
            }
        }
        // They happen act by act, then actor by actor.
        held.sort_by_key(|&(act, actor, ..)| (act, actor));
        for (act, actor, cause, aim, until, turnout) in held {
            // A group does not wait: how often its members do it already counts their wait.
            if let Some(turnout) = turnout {
                self.turnouts.insert((act, actor), turnout);
            } else {
                self.waits.insert((act, actor), until);
            }
            self.pending.push((act, actor, cause, aim));
            self.saved = false;
        }
        Ok(())
    }

    // Does the acts noted at the last beat, and keeps a fact of each.
    pub(in crate::region) fn happen(
        &mut self,
        catalog: &Catalog,
        now: GameTime,
    ) -> Result<(), EntityError> {
        let mut counted = Counted::new();
        for (act, actor, cause, aim) in std::mem::take(&mut self.pending) {
            self.saved = false;
            let turnout = self.turnouts.remove(&(act, actor));
            let seen = Fact {
                id: Id::new(self.id, self.created + 1),
                act_profile_id: act,
                actor_id: actor,
                place_id: self.entity(actor)?.located_in_id,
                at: now,
                cause_id: cause,
                aim,
                members: turnout.as_ref().map(Turnout::members),
            };
            // A group has one fact for each stretch of days, which counts who did it.
            let fact = match self.tallied(catalog, &seen) {
                Some(told) => Fact {
                    members: told
                        .members
                        .zip(seen.members)
                        .map(|(a, b)| a.saturating_add(b)),
                    ..told
                },
                None => {
                    self.created += 1;
                    seen
                }
            };
            let id = fact.id;
            // What lasts is put on those who did it: all of a group, or a part.
            let who = turnout.as_ref();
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
                        self.put_effect_on(catalog, actor, effect, who, now)?;
                    }
                    continue;
                }
                // All of an effect or none of it: what it acts on is set aside first.
                let mut savepoint = Savepoint::new(self);
                let put = if lasts {
                    savepoint.keep(self, actor);
                    self.put_effect_on(catalog, actor, effect, who, now)
                } else {
                    Ok(())
                };
                let mut counting = counted.clone();
                let done = put.and_then(|()| {
                    row.actions.iter().enumerate().try_for_each(|(at, action)| {
                        let tally = Tally {
                            counted: &mut counting,
                            of: (act, effect, at),
                        };
                        let step = (action, tally, &mut savepoint);
                        self.act(catalog, fact, turnout.as_ref(), step, now)
                    })
                });
                if done.is_ok() {
                    counted = counting;
                } else {
                    savepoint.restore(self);
                }
            }
        }
        Ok(())
    }

    // The fact a group's act adds to: the same act, at the same place and against the same,
    // in the same stretch of days.
    pub(in crate::region) fn tallied(&self, catalog: &Catalog, seen: &Fact) -> Option<Fact> {
        seen.members?;
        let days = u64::from(catalog.rules()?.tally_days);
        let from = seen.at.seconds() / SECONDS_PER_DAY / days * days * SECONDS_PER_DAY;
        // Only those of this system, whose identifiers follow their dates: one that landed here
        // from another has its own.
        let ours = Id::new(self.id, 0)..=Id::new(self.id, self.created + 1);
        let recent = self.facts.range(ours).rev().map(|(_, fact)| fact);
        recent
            .take_while(|fact| fact.at.seconds() >= from)
            .find(|fact| {
                fact.members.is_some()
                    && (fact.act_profile_id, fact.actor_id) == (seen.act_profile_id, seen.actor_id)
                    && (fact.place_id, fact.aim) == (seen.place_id, seen.aim)
            })
            .copied()
    }

    // The latest fact that moved one of the values the conditions look at.
    fn cause(&self, actor: &Entity, conditions: &[Condition]) -> Option<Id<Fact>> {
        conditions
            .iter()
            .filter_map(|condition| match condition.test {
                Test::AtLeast { property, .. }
                | Test::AtMost { property, .. }
                | Test::Risk { property, .. } => {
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
        turnout: Option<&Turnout>,
        (action, tally, savepoint): (&Action, Tally<'_>, &mut Savepoint),
        now: GameTime,
    ) -> Result<(), EntityError> {
        let actor = self.entity(fact.actor_id)?;
        let targets: Vec<_> = match action.on {
            Target::Actor => vec![actor.id],
            Target::Place => actor.located_in_id.into_iter().collect(),
            Target::Present => {
                let place = actor.located_in_id;
                self.entities()
                    .filter(|other| place.is_some() && other.located_in_id == place)
                    .map(|other| other.id)
                    .collect()
            }
        };
        for target in targets {
            // What a group does to itself reaches those of its members who did it.
            let own = turnout.filter(|_| action.on == Target::Actor && target == fact.actor_id);
            // Among those present, what does not concern one is not done to it.
            if action.on == Target::Present && !self.concerns(catalog, target, action.deed)? {
                continue;
            }
            if let Some(tag) = action.with_tag
                && !self.tags(catalog, target)?.iter().any(|t| t.tag == tag)
            {
                continue;
            }
            let mut deed = action.deed;
            // What a change does to others is done once for each who did it. What a bar is
            // moved by stops at the most that count in a day, whether they are one group, two
            // halves of it or people; a quantity adds up, however many they are.
            let times = match &mut deed {
                Deed::Change {
                    property, amount, ..
                } if action.on != Target::Actor => {
                    let actors = turnout.map_or(1, Turnout::members);
                    let number = catalog
                        .property(*property)
                        .is_some_and(|row| row.kind == PropertyKind::Number);
                    if !number {
                        let most = catalog.rules().map_or(1, |rules| rules.most_acting.max(1));
                        let (act, effect, at) = tally.of;
                        let before = tally.counted.entry((act, effect, at, target)).or_default();
                        let times = actors.min(u32::from(most) - *before);
                        *before += times;
                        times
                    } else if action.wears.is_none() {
                        // All at once: a crowd is not gone through one by one.
                        let all = amount.thousandths().saturating_mul(i64::from(actors));
                        *amount = Value::from_thousandths(all);
                        1
                    } else {
                        actors
                    }
                }
                _ => 1,
            };
            if times == 0 {
                continue;
            }
            savepoint.keep(self, target);
            // What a place gets for good, to say later who it was.
            let watched = match deed {
                Deed::Change {
                    property, lasting, ..
                } if action.on == Target::Place => {
                    let number = catalog
                        .property(property)
                        .is_some_and(|row| row.kind == PropertyKind::Number);
                    let before = self.resolve(catalog, target, property)?.moment;
                    (lasting || number).then_some((property, before))
                }
                _ => None,
            };
            for _ in 0..times {
                // Getting used to it counts each of them too.
                let mut deed = deed;
                if let (
                    Some(wear),
                    Deed::Change {
                        property, amount, ..
                    },
                ) = (action.wears, &mut deed)
                {
                    let of = (fact.act_profile_id, *property);
                    *amount = self.get_used(catalog, target, of, wear, *amount, now)?;
                }
                if let (
                    true,
                    Deed::Change {
                        property,
                        amount,
                        lasting,
                    },
                ) = (self.groups.contains_key(&target), deed)
                {
                    let change = (property, amount, lasting);
                    self.change_group(catalog, fact.id, target, change, own)?;
                } else if let (Deed::PutEffect { effect }, Some(turnout)) = (deed, own) {
                    self.put_by_fact(catalog, fact.id, target, effect, Some(turnout), now)?;
                } else if own.is_none_or(|turnout| self.members(target) == turnout.members()) {
                    // Anything else is of the group as a whole: all of it did this, or none does.
                    self.deed(catalog, fact.id, target, deed, now)?;
                }
            }
            if let Some((property, before)) = watched
                && let Some(own) = self.values.get(&(target, property))
            {
                let moved = own
                    .value
                    .plus(Value::from_thousandths(-before.thousandths()));
                self.remember_mover(catalog, (target, property), moved, fact.actor_id, now);
            }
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

    // Puts an effect an act gives, on all of its target or on those of its members, and
    // notes who did it.
    fn put_by_fact(
        &mut self,
        catalog: &Catalog,
        fact: Id<Fact>,
        target: Id<Entity>,
        effect: Id<Effect>,
        who: Option<&Turnout>,
        now: GameTime,
    ) -> Result<(), EntityError> {
        self.put_effect_on(catalog, target, effect, who, now)?;
        let by_id = self.facts.get(&fact).map(|fact| fact.actor_id);
        if let Some(put) = self.effects.get_mut(&(target, effect)) {
            put.by_id = by_id;
        }
        let modifiers = catalog.effect(effect).map(|row| &row.modifiers);
        for modifier in modifiers.into_iter().flatten() {
            if let Some(property) = modifier.property() {
                self.causes.insert((target, property), fact);
            }
        }
        Ok(())
    }

    pub(in crate::region) fn deed(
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
                self.put_by_fact(catalog, fact, target, effect, None, now)?;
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
pub(in crate::region) fn subject(actor: &Entity, on: Target) -> Option<Id<Entity>> {
    match on {
        Target::Place => actor.located_in_id,
        Target::Actor | Target::Present => Some(actor.id),
    }
}

// The chance at a value: nothing up to where the risk starts, the most where it ends, and a
// curve in between.
pub(in crate::region) fn risk(value: Value, [from, to]: [Value; 2], most: u16, curve: u8) -> u16 {
    const WHOLE: i128 = 1_000_000;
    let span = i128::from(to.thousandths()) - i128::from(from.thousandths());
    let gone = i128::from(value.thousandths()) - i128::from(from.thousandths());
    // A span of nothing is refused by the catalogue.
    let Some(way) = (gone * WHOLE).checked_div(span) else {
        return 0;
    };
    let way = way.clamp(0, WHOLE);
    let curved = (1..curve).fold(way, |curved, _| curved * way / WHOLE);
    u16::try_from(i128::from(most) * curved / WHOLE).expect("at most the chance at the end")
}

// One chance out of another, both in ten-thousandths.
fn share(odds: u16, risk: u16) -> u16 {
    let both = u32::from(odds) * u32::from(risk) / u32::from(CERTAIN);
    u16::try_from(both).expect("less than either")
}

/// What names one draw: the same draws the same, whatever else happens.
#[derive(Debug, Clone, Copy)]
pub(in crate::region) struct Drawn {
    pub(in crate::region) seed: u64,
    pub(in crate::region) act: Id<Profile>,
    pub(in crate::region) actor: Id<Entity>,
    pub(in crate::region) now: GameTime,
}

impl Drawn {
    // A number that any of the draws of this name gives, evenly spread.
    pub(in crate::region) fn number(self) -> u64 {
        let mut digest = Sha256::new();
        for part in [
            self.seed,
            self.act.bits(),
            self.actor.bits(),
            self.now.seconds() / SECONDS_PER_DAY,
        ] {
            digest.update(part.to_le_bytes());
        }
        let digest = digest.finalize();
        let mut first = [0; 8];
        first.copy_from_slice(&digest[..8]);
        u64::from_le_bytes(first)
    }
}

// The same seed, act, actor and day always draw the same, whatever else happens.
fn draws(odds: u16, seed: u64, act: Id<Profile>, actor: Id<Entity>, now: GameTime) -> bool {
    if odds >= CERTAIN {
        return true;
    }
    let drawn = Drawn {
        seed,
        act,
        actor,
        now,
    };
    drawn.number() % u64::from(CERTAIN) < u64::from(odds)
}

#[cfg(test)]
mod tests;
