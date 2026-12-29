//! The effects an entity has, which of them count, and what they do to a value.

use std::collections::{BTreeMap, BTreeSet};

use super::entity::Entity;
use super::gained::brought;
use super::{EntityError, Region};
use crate::catalog::records::{Effect, Modifier, Profile, Property, PropertyKind, Tag, TagMode};
use crate::catalog::{Catalog, Limits};
use crate::id::Id;
use crate::time::GameTime;
use crate::value::Value;

const FULL_DEGREE: u8 = 100;
const BAR_MIN: Value = Value::from_thousandths(-100_000);
const BAR_MAX: Value = Value::from_thousandths(100_000);
// Ten thousandths: 100 %.
const WHOLE: i64 = 10_000;

/// Where an effect on an entity comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectSource {
    /// A profile of the entity.
    Profile(Id<Profile>),
    /// Put on the entity itself.
    Own,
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

    pub(super) fn effects_of(
        &self,
        catalog: &Catalog,
        entity: &Entity,
    ) -> Result<Vec<ActiveEffect>, EntityError> {
        let mut found = BTreeMap::new();
        let mut gain = |effect, source, degree, since| {
            let had = found.entry(effect).or_insert_with(|| ActiveEffect {
                effect,
                sources: Vec::new(),
                degree,
                since,
                status: EffectStatus::Counted,
                cut_by: Vec::new(),
            });
            if degree > had.degree {
                had.degree = degree;
                had.since = since;
                had.sources.insert(0, source);
            } else if !had.sources.contains(&source) {
                // A parent profile can be reached twice.
                had.sources.push(source);
            }
        };
        for profile in catalog.lineage(entity.birth_profile_id) {
            for &effect in &profile.effects {
                let source = EffectSource::Profile(profile.id);
                gain(effect, source, FULL_DEGREE, entity.born_at);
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
                    gain(effect, source, row.degree, row.since);
                }
            }
        }
        let own = (entity.id, Id::from_bits(0))..=(entity.id, Id::from_bits(u64::MAX));
        for (&(_, effect), put) in self.effects.range(own) {
            gain(effect, EffectSource::Own, FULL_DEGREE, put.since);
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
}

// Missing tags first, then cuts, which win over everything, then families.
fn settle(catalog: &Catalog, tags: &BTreeSet<Id<Tag>>, found: &mut [ActiveEffect]) {
    let row = |active: &ActiveEffect| catalog.effect(active.effect);
    for active in found.iter_mut() {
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

// The limits with what counted effects move. A bar never leaves -100 to 100, a number never
// goes below zero, and the maximum never passes under the minimum.
pub(super) fn limits(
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
            .filter_map(|active| Some((active.degree, catalog.effect(active.effect)?)))
    };
    let cut = counted().any(|(_, effect)| {
        let cuts = |m: &Modifier| matches!(m, Modifier::CutProperty { property: of } if *of == property.id);
        effect.modifiers.iter().any(cuts)
    });
    if cut {
        return moved;
    }
    for (degree, effect) in counted() {
        for modifier in &effect.modifiers {
            let (limit, of, amount) = match *modifier {
                Modifier::AddMin { property, amount } => (&mut moved.min, property, amount),
                Modifier::AddMax { property, amount } => (&mut moved.max, property, amount),
                Modifier::AddSpeed { property, amount } => (&mut moved.speed, property, amount),
                _ => continue,
            };
            if of == property.id {
                *limit = limit.plus(at_degree(amount, degree));
            }
        }
    }
    let (lowest, highest) = match property.kind {
        PropertyKind::Number => (Value::ZERO, Value::from_thousandths(i64::MAX)),
        PropertyKind::Bar | PropertyKind::SlowBar => (BAR_MIN, BAR_MAX),
    };
    moved.min = moved.min.clamp(lowest, highest);
    moved.max = moved.max.clamp(moved.min, highest);
    moved.speed = moved.speed.max(Value::ZERO);
    moved
}

fn at_degree(amount: Value, degree: u8) -> Value {
    let scaled = amount.thousandths().checked_mul(i64::from(degree));
    let scaled = scaled.expect("a modifier past its largest number is a bug");
    Value::from_thousandths(scaled / i64::from(FULL_DEGREE))
}

// The value with its effects, before limits: additions first, then the sum of percentages.
pub(super) fn modify(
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
        let degree = active.degree;
        let (mut add, mut percent, mut touches) = (Value::ZERO, 0, false);
        let [mut min, mut max, mut speed] = [Value::ZERO; 3];
        for modifier in &effect.modifiers {
            match *modifier {
                Modifier::Add {
                    property: of,
                    amount,
                } if of == property.id => {
                    add = add.plus(at_degree(amount, degree));
                }
                Modifier::Percent {
                    property: of,
                    ratio,
                } if of == property.id => {
                    percent += i64::from(ratio) * i64::from(degree) / i64::from(FULL_DEGREE);
                }
                Modifier::AddMin {
                    property: of,
                    amount,
                } if of == property.id => {
                    min = min.plus(at_degree(amount, degree));
                }
                Modifier::AddMax {
                    property: of,
                    amount,
                } if of == property.id => {
                    max = max.plus(at_degree(amount, degree));
                }
                Modifier::AddSpeed {
                    property: of,
                    amount,
                } if of == property.id => {
                    speed = speed.plus(at_degree(amount, degree));
                }
                Modifier::CutProperty { property: of } if of == property.id => {
                    if active.status == EffectStatus::Counted {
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
