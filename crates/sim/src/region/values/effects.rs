//! The effects an entity has, which of them count, and what they do to a value.

use crate::region::FULL_DEGREE;
use std::collections::{BTreeMap, BTreeSet};

use crate::catalog::records::{
    Effect, Modifier, Profile, Property, PropertyKind, Reach, Tag, TagMode,
};
use crate::catalog::{Catalog, Limits};
use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::gained::brought;
use crate::region::{EntityError, Region};
use crate::time::GameTime;
use crate::value::Value;

// Ten thousandths: 100 %.
const WHOLE: i64 = 10_000;
/// The share that is all the members of an entity, in millionths.
pub const ALL_MEMBERS: u32 = 1_000_000;
// The most effects held by a part that are combined one by one: each one doubles the cases.
const MOST_MIXED: usize = 8;

/// Where an effect on an entity comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectSource {
    /// A profile of the entity.
    Profile(Id<Profile>),
    /// Put on the entity itself.
    Own,
    /// Given by a place the entity is in, or lives in.
    From(Id<Entity>),
}

/// Whether an effect counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectStatus {
    /// It does.
    Counted,
    /// Another effect cancels it.
    Cut,
    /// A stronger effect of its family takes its place.
    Weaker,
    /// The entity lacks the tags it needs.
    TagsMissing,
    /// It reaches others than the one that has it.
    Elsewhere,
}

impl EffectStatus {
    // Whether the other effects may still decide on it: not one that is not for this entity.
    fn may_count(self) -> bool {
        !matches!(self, Self::TagsMissing | Self::Elsewhere)
    }
}

/// An effect an entity has. The same effect from two sources counts once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveEffect {
    /// The effect.
    pub effect: Id<Effect>,
    /// Everyone who gives it, the one that sets its degree first.
    pub sources: Vec<EffectSource>,
    /// How strongly it applies, from 0 to 100.
    pub degree: u8,
    /// Since when.
    pub since: GameTime,
    /// Whether it counts.
    pub status: EffectStatus,
    /// The effects that cancelled it.
    pub cut_by: Vec<Id<Effect>>,
    /// The share of the members who have it, in millionths: all of them, but for an effect a
    /// group holds in part.
    pub held: u32,
    /// The share what it does is counted on: those for whom it counts, or else those who have
    /// it.
    pub share: u32,
}

/// What one effect does to one property, at its degree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Applied {
    /// The effect.
    pub effect: Id<Effect>,
    /// Everyone who gives it, the one that sets its degree first.
    pub sources: Vec<EffectSource>,
    /// The points it adds.
    pub add: Value,
    /// The percentage it adds, in ten-thousandths.
    pub percent: i64,
    /// The points it moves the lowest value by.
    pub min: Value,
    /// The points it moves the highest value by.
    pub max: Value,
    /// The points it adds to the daily pace.
    pub speed: Value,
    /// Whether it counts.
    pub status: EffectStatus,
    /// The effects that cancelled it, or cut the property under it.
    pub cut_by: Vec<Id<Effect>>,
}

impl Region {
    /// The effects of an entity, by effect identifier.
    pub fn effects(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
    ) -> Result<Vec<ActiveEffect>, EntityError> {
        self.effects_of(catalog, self.entity(id)?)
    }

    pub(in crate::region) fn effects_of(
        &self,
        catalog: &Catalog,
        entity: &Entity,
    ) -> Result<Vec<ActiveEffect>, EntityError> {
        let mut found = BTreeMap::new();
        let mut gain = |effect, source, degree, since, held: u32| {
            let had = found.entry(effect).or_insert_with(|| ActiveEffect {
                effect,
                sources: Vec::new(),
                degree,
                since,
                status: EffectStatus::Counted,
                cut_by: Vec::new(),
                held,
                share: held,
            });
            if held < had.held && !had.sources.contains(&source) {
                // All of them have it already: a part of them may only have it more strongly.
                let more = u64::from(degree.saturating_sub(had.degree)) * u64::from(held);
                let more = more / u64::from(ALL_MEMBERS);
                had.degree += u8::try_from(more).expect("no more than the degree");
                had.sources.push(source);
            } else if degree > had.degree {
                had.degree = degree;
                had.since = since;
                had.sources.insert(0, source);
            } else if !had.sources.contains(&source) {
                // A parent profile can be reached twice.
                had.sources.push(source);
            }
        };
        let reach_of = |effect| catalog.effect(effect).map(|row| row.reach);
        // What it has for others is set aside: it must not mix with what reaches it from above.
        let mut for_others = Vec::new();
        self.borne(catalog, entity, |effect, source, degree, since, held| {
            if reach_of(effect).is_some_and(|reach| reach != Reach::Itself) {
                for_others.push((effect, source, degree, since, held));
            } else {
                gain(effect, source, degree, since, held);
            }
        });
        let mut reached = BTreeSet::new();
        if catalog.reaches_others() {
            for (holder, reach) in self.reaching_from(catalog, entity) {
                let from = EffectSource::From(holder.id);
                self.borne(catalog, holder, |effect, _, degree, since, held| {
                    // What only a part of a group has stays with that part.
                    if reach_of(effect) == Some(reach) && held == ALL_MEMBERS {
                        reached.insert(effect);
                        gain(effect, from, degree, since, held);
                    }
                });
            }
        }
        for (effect, source, degree, since, held) in for_others {
            if !reached.contains(&effect) {
                gain(effect, source, degree, since, held);
            }
        }
        if found.is_empty() {
            return Ok(Vec::new());
        }
        let mut found: Vec<_> = found.into_values().collect();
        let tags = self.tags(catalog, entity.id)?;
        let tags: BTreeSet<_> = tags.iter().map(|tag| tag.tag).collect();
        settle(catalog, &tags, &mut found);
        Ok(found)
    }

    // What an entity has of its own, from its profiles or put on it.
    fn borne(
        &self,
        catalog: &Catalog,
        entity: &Entity,
        mut gain: impl FnMut(Id<Effect>, EffectSource, u8, GameTime, u32),
    ) {
        for profile in catalog.lineage(entity.birth_profile_id) {
            for &effect in &profile.effects {
                let source = EffectSource::Profile(profile.id);
                gain(effect, source, FULL_DEGREE, entity.born_at, ALL_MEMBERS);
            }
        }
        // As for tags, an added profile brings its parents.
        for (added, row) in self.added_profiles(entity.id) {
            if row.until.is_some() {
                continue;
            }
            for profile in brought(catalog, entity.birth_profile_id, added) {
                for &effect in &profile.effects {
                    let source = EffectSource::Profile(profile.id);
                    gain(effect, source, row.degree, row.since, ALL_MEMBERS);
                }
            }
        }
        let own = (entity.id, Id::from_bits(0))..=(entity.id, Id::from_bits(u64::MAX));
        for (&(_, effect), put) in self.effects.range(own) {
            let held = self.held_share(entity.id, put, None);
            gain(effect, EffectSource::Own, FULL_DEGREE, put.since, held);
        }
    }

    // Everything an entity is in or lives in, with what reaches it from there.
    fn reaching_from(&self, catalog: &Catalog, entity: &Entity) -> Vec<(&Entity, Reach)> {
        let speed = catalog.rules().and_then(|rules| rules.speed_property_id);
        // Living in a group or in what travels is not living wherever it happens to be.
        let moves = |holder: &Entity| {
            self.groups.contains_key(&holder.id)
                || speed.is_some_and(|speed| self.model(catalog, holder, speed).is_some())
        };
        let above = |id: Option<Id<Entity>>| id.and_then(|id| self.entities.get(&id));
        let mut found = Vec::new();
        let mut place = above(entity.located_in_id);
        while let Some(holder) = place {
            found.push((holder, Reach::Present));
            place = above(holder.located_in_id);
        }
        // One lives in a home, in what it lives in, and in every place around them.
        let mut homes = BTreeSet::new();
        let mut home = above(entity.lives_in_id);
        while let Some(holder) = home {
            let mut place = Some(holder);
            while let Some(at) = place {
                if homes.insert(at.id) {
                    found.push((at, Reach::Residents));
                }
                place = above(at.located_in_id).filter(|_| !moves(at));
            }
            home = above(holder.lives_in_id);
        }
        found
    }
}

// Missing tags first, then cuts, which win over everything, then families.
fn settle(catalog: &Catalog, tags: &BTreeSet<Id<Tag>>, found: &mut [ActiveEffect]) {
    let row = |active: &ActiveEffect| catalog.effect(active.effect);
    for active in found.iter_mut() {
        // What it has for others does nothing to it. The same reaching it from above has no
        // source of its own.
        let from_above = active
            .sources
            .iter()
            .any(|source| matches!(source, EffectSource::From(_)));
        if !from_above && row(active).is_some_and(|effect| effect.reach != Reach::Itself) {
            active.status = EffectStatus::Elsewhere;
            continue;
        }
        let fits = row(active).is_some_and(|effect| {
            let mut needed = effect.tags.iter();
            match effect.tag_mode {
                TagMode::All => needed.all(|tag| tags.contains(tag)),
                TagMode::Any => effect.tags.is_empty() || needed.any(|tag| tags.contains(tag)),
            }
        });
        if !fits {
            active.status = EffectStatus::TagsMissing;
        }
    }
    let Some(mixes) = mixes(catalog, found) else {
        rank_all(catalog, found);
        return;
    };
    // Some effects are held by a part only: what counts is found for each mix of them, and
    // each effect counts on the share of the members it counts for.
    for active in found.iter_mut() {
        if !active.status.may_count() {
            continue;
        }
        let in_mixes = || {
            mixes.iter().filter_map(|(share, mix)| {
                let same = |one: &&ActiveEffect| one.effect == active.effect;
                Some((*share, mix.iter().find(same)?))
            })
        };
        let counted: u32 = in_mixes()
            .filter(|(_, one)| one.status == EffectStatus::Counted)
            .map(|(share, _)| share)
            .sum();
        if counted > 0 {
            active.share = counted;
        } else if let Some((_, one)) = in_mixes().next() {
            active.status = one.status;
            active.cut_by.clone_from(&one.cut_by);
        }
    }
}

// Every mix of the effects held by a part that some members have, with the share of the members
// who have that mix. Who has one says nothing about who has another. None when each effect is
// held by all.
pub(in crate::region) fn mixes(
    catalog: &Catalog,
    found: &[ActiveEffect],
) -> Option<Vec<(u32, Vec<ActiveEffect>)>> {
    let mut partial: Vec<_> = found
        .iter()
        .filter(|active| active.held < ALL_MEMBERS && active.status.may_count())
        .map(|active| (active.held, active.effect))
        .collect();
    if partial.is_empty() {
        return None;
    }
    // Past the most mixed, the smallest stay counted on their share in every mix.
    partial.sort_by(|a, b| b.cmp(a));
    partial.truncate(MOST_MIXED);
    let mut shares = vec![(ALL_MEMBERS, BTreeSet::new())];
    for &(held, effect) in &partial {
        let mut split = Vec::with_capacity(2 * shares.len());
        for (share, without) in shares {
            let with = u64::from(share) * u64::from(held) / u64::from(ALL_MEMBERS);
            let with = u32::try_from(with).expect("a part of the share");
            let mut lacking = without.clone();
            lacking.insert(effect);
            split.push((with, without));
            // What the division left goes to those without it: the shares still make all.
            split.push((share - with, lacking));
        }
        shares = split;
    }
    let mixed = |effect| partial.iter().any(|&(_, one)| one == effect);
    let mix = |(share, without): (u32, BTreeSet<Id<Effect>>)| {
        let kept = found
            .iter()
            .filter(|active| !without.contains(&active.effect));
        let mut kept: Vec<_> = kept.cloned().collect();
        for active in &mut kept {
            if mixed(active.effect) {
                active.share = ALL_MEMBERS;
                active.held = ALL_MEMBERS;
            }
            // What was counted for the group as a whole is counted again for this mix.
            active.share = active.held;
            if active.status.may_count() {
                active.status = EffectStatus::Counted;
                active.cut_by.clear();
            }
        }
        rank_all(catalog, &mut kept);
        (share, kept)
    };
    let held = shares.into_iter().filter(|&(share, _)| share > 0);
    Some(held.map(mix).collect())
}

// The effects some members have, each counted on the share of them that holds it.
pub(in crate::region) fn rank_as_held(catalog: &Catalog, found: &mut [ActiveEffect]) {
    for active in found.iter_mut() {
        active.share = active.held;
        if active.status.may_count() {
            active.status = EffectStatus::Counted;
            active.cut_by.clear();
        }
    }
    rank_all(catalog, found);
}

// Cuts, then families, among effects that are all held together.
fn rank_all(catalog: &Catalog, found: &mut [ActiveEffect]) {
    // A weaker effect of a family cancels nothing. Which one is weaker is only known after the
    // cuts, so they are made again without those found weaker the first time.
    let fitting = found.to_vec();
    cut_and_rank(catalog, found, &BTreeSet::new());
    let weaker: BTreeSet<_> = found
        .iter()
        .filter(|active| active.status == EffectStatus::Weaker)
        .map(|active| active.effect)
        .collect();
    if !weaker.is_empty() {
        found.clone_from_slice(&fitting);
        cut_and_rank(catalog, found, &weaker);
    }
}

fn cut_and_rank(catalog: &Catalog, found: &mut [ActiveEffect], silent: &BTreeSet<Id<Effect>>) {
    let row = |active: &ActiveEffect| catalog.effect(active.effect);
    let cuts = |active: &ActiveEffect| {
        let modifiers = row(active).map(|effect| &effect.modifiers);
        let modifiers = modifiers.into_iter().flatten();
        modifiers.filter_map(|modifier| match *modifier {
            Modifier::CutEffect { effect } => Some(effect),
            _ => None,
        })
    };
    let speaks = |active: &&ActiveEffect| {
        active.status == EffectStatus::Counted && !silent.contains(&active.effect)
    };
    // Those nobody cancels speak first, and what they cancel no longer speaks: this goes down
    // a chain of any length. What is left is circles and whatever hangs below them: it speaks together.
    let mut left: Vec<_> = found.iter().filter(speaks).collect();
    // What is cancelled, and by whom.
    let mut cancelled = BTreeMap::<_, Vec<_>>::new();
    while !left.is_empty() {
        let named: BTreeSet<_> = left.iter().flat_map(|active| cuts(active)).collect();
        let (mut now, rest): (Vec<_>, Vec<_>) = left
            .into_iter()
            .partition(|active| !named.contains(&active.effect));
        left = rest;
        if now.is_empty() {
            now = std::mem::take(&mut left);
        }
        for one in now {
            for cut in cuts(one) {
                cancelled.entry(cut).or_default().push(one.effect);
            }
        }
        left.retain(|active| !cancelled.contains_key(&active.effect));
    }
    for active in found.iter_mut() {
        if active.status != EffectStatus::Counted {
            continue;
        }
        if let Some(by) = cancelled.get(&active.effect) {
            active.status = EffectStatus::Cut;
            active.cut_by.clone_from(by);
        }
    }
    // The strongest of each family; at equal strength the latest, then the highest identifier.
    let rank = |active: &ActiveEffect| {
        let effect = row(active)?;
        let family = effect.exclusive_family.as_deref()?;
        Some((family, (effect.strength, active.since, active.effect)))
    };
    let mut best = BTreeMap::new();
    for active in found.iter().filter(|a| a.status == EffectStatus::Counted) {
        if let Some((family, order)) = rank(active) {
            let kept = best.entry(family).or_insert(order);
            *kept = order.max(*kept);
        }
    }
    for active in found.iter_mut() {
        let weaker = rank(active)
            .is_some_and(|(family, order)| best.get(family).is_some_and(|&kept| kept != order));
        if active.status == EffectStatus::Counted && weaker {
            active.status = EffectStatus::Weaker;
        }
    }
}

// The limits with what counted effects move. A bar never leaves the bounds of bars, a number never
// goes below zero, and the maximum never passes under the minimum.
pub(in crate::region) fn limits(
    catalog: &Catalog,
    effects: &[ActiveEffect],
    property: &Property,
    own: Limits,
) -> Limits {
    let mut moved = own;
    let counted = || {
        effects
            .iter()
            .filter(|active| active.status == EffectStatus::Counted)
            .filter_map(|active| Some((active, catalog.effect(active.effect)?)))
    };
    // These limits are those of every member: an effect held by a few cannot cut them for all.
    let cut = counted().any(|(active, effect)| {
        let cuts = |m: &Modifier| matches!(m, Modifier::CutProperty { property: of } if *of == property.id);
        active.held == ALL_MEMBERS && effect.modifiers.iter().any(cuts)
    });
    if cut {
        return moved;
    }
    for (active, effect) in counted() {
        for modifier in &effect.modifiers {
            let (limit, of, amount) = match *modifier {
                Modifier::AddMin { property, amount } => (&mut moved.min, property, amount),
                Modifier::AddMax { property, amount } => (&mut moved.max, property, amount),
                Modifier::AddSpeed { property, amount } => (&mut moved.speed, property, amount),
                _ => continue,
            };
            if of == property.id {
                *limit = limit.plus(scaled(amount, active));
            }
        }
    }
    let (lowest, highest) = match property.kind {
        PropertyKind::Number => (Value::ZERO, Value::from_thousandths(i64::MAX)),
        PropertyKind::Bar | PropertyKind::SlowBar => catalog.bar_bounds(),
    };
    moved.min = moved.min.clamp(lowest, highest);
    moved.max = moved.max.clamp(moved.min, highest);
    moved.speed = moved.speed.max(Value::ZERO);
    moved
}

// An amount at the degree of an effect, on the share of the members it is counted on.
fn scaled(amount: Value, active: &ActiveEffect) -> Value {
    let scaled = part_of(i128::from(amount.thousandths()), active);
    Value::from_thousandths(scaled)
}

fn part_of(amount: i128, active: &ActiveEffect) -> i64 {
    let scaled = amount
        .checked_mul(i128::from(active.degree) * i128::from(active.share))
        .expect("a modifier past its largest number is a bug");
    let whole = i128::from(FULL_DEGREE) * i128::from(ALL_MEMBERS);
    i64::try_from(scaled / whole).expect("no more than the amount")
}

// The value with its effects, before limits: additions first, then the sum of percentages.
pub(in crate::region) fn modify(
    catalog: &Catalog,
    effects: &[ActiveEffect],
    property: &Property,
    moment: Value,
) -> (Value, Vec<Applied>) {
    let mut applied = Vec::new();
    // Those that cut the property itself.
    let mut property_cut = Vec::new();
    for active in effects {
        let Some(effect) = catalog.effect(active.effect) else {
            continue;
        };
        let (mut add, mut percent, mut touches) = (Value::ZERO, 0, false);
        let [mut min, mut max, mut speed] = [Value::ZERO; 3];
        for modifier in &effect.modifiers {
            match *modifier {
                Modifier::Add {
                    property: of,
                    amount,
                } if of == property.id => {
                    add = add.plus(scaled(amount, active));
                }
                Modifier::Percent {
                    property: of,
                    ratio,
                } if of == property.id => {
                    percent += part_of(i128::from(ratio), active);
                }
                Modifier::AddMin {
                    property: of,
                    amount,
                } if of == property.id => {
                    min = min.plus(scaled(amount, active));
                }
                Modifier::AddMax {
                    property: of,
                    amount,
                } if of == property.id => {
                    max = max.plus(scaled(amount, active));
                }
                Modifier::AddSpeed {
                    property: of,
                    amount,
                } if of == property.id => {
                    speed = speed.plus(scaled(amount, active));
                }
                Modifier::CutProperty { property: of } if of == property.id => {
                    if active.status == EffectStatus::Counted && active.held == ALL_MEMBERS {
                        property_cut.push(active.effect);
                    }
                }
                _ => continue,
            }
            touches = true;
        }
        if touches {
            applied.push(Applied {
                effect: active.effect,
                sources: active.sources.clone(),
                add,
                percent,
                min,
                max,
                speed,
                status: active.status,
                cut_by: active.cut_by.clone(),
            });
        }
    }
    if !property_cut.is_empty() {
        for one in &mut applied {
            let changes =
                [one.add, one.min, one.max, one.speed] != [Value::ZERO; 4] || one.percent != 0;
            if changes && one.status == EffectStatus::Counted {
                one.status = EffectStatus::Cut;
                one.cut_by.clone_from(&property_cut);
            }
        }
    }
    let counted = || applied.iter().filter(|a| a.status == EffectStatus::Counted);
    let added = counted().fold(moment, |sum, one| sum.plus(one.add));
    if property.kind != PropertyKind::Number {
        return (added, applied);
    }
    let factor = (WHOLE + counted().map(|one| one.percent).sum::<i64>()).max(0);
    // Wider than a value, so that the product cannot overflow before the division.
    let scaled = i128::from(added.thousandths()) * i128::from(factor) / i128::from(WHOLE);
    let scaled = i64::try_from(scaled).expect("a value past its largest number is a bug");
    (Value::from_thousandths(scaled), applied)
}

#[cfg(test)]
mod tests;
