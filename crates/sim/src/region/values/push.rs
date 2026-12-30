//! What a link pushes on an entity: coefficient × intensity of the source × sensitivity of the
//! one pushed × what their place lets through.

use crate::catalog::Catalog;
use crate::catalog::records::{Link, Property, PropertyKind, Response, Rules, Scope};
use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::reading::{Crowd, Reading};
use crate::region::wear;
use crate::region::{EntityError, Region};
use crate::value::Value;

// Intensities and factors are counted in thousandths, like values.
const ONE: i64 = 1_000;
const LARGEST_PUSH: i128 = 1_000_000_000_000_000;

/// One entity a link reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Source {
    /// The entity.
    pub id: Id<Entity>,
    /// What it weighs in the average, in thousandths.
    pub intensity: i64,
}

/// One link pushing one property of one entity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Push {
    /// The link.
    pub link: Id<Link>,
    /// The entities read as sources, the heaviest first.
    pub sources: Vec<Source>,
    /// Their average intensity, in thousandths.
    pub intensity: i64,
    /// How strongly the pushed entity reacts, in thousandths.
    pub sensitivity: i64,
    /// How much of it the place they are at lets through, in thousandths.
    pub place: i64,
    /// The points pushed.
    pub amount: Value,
    /// What getting used to it adds to those points, or takes away.
    pub worn: Value,
}

impl Region {
    /// What every link pushes on a property of an entity, from the values as they are now.
    pub fn pushes(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        property: Id<Property>,
    ) -> Result<Vec<Push>, EntityError> {
        self.pushes_read(&mut Reading::new(self, catalog), id, property)
    }

    // The same, with what was already read.
    pub(in crate::region) fn pushes_read(
        &self,
        reading: &mut Reading<'_>,
        id: Id<Entity>,
        property: Id<Property>,
    ) -> Result<Vec<Push>, EntityError> {
        let entity = self.entity(id)?;
        let catalog = reading.catalog;
        let mut pushes = Vec::new();
        let Some(rules) = catalog.rules() else {
            return Ok(pushes);
        };
        for link in catalog.links_changing(property) {
            let mut sources = Vec::new();
            let (mut total, mut count) = (0, 0);
            let mut read = reading.sources(entity, link)?;
            // The members of a group are around each other.
            let own = link.intensity_property_id;
            if link.scope == Scope::Contacts
                && entity.located_in_id.is_some()
                && self.members(id) > 1
                && reading.has(id, own)?
            {
                read.push(id);
            }
            for source in read {
                let intensity = reading.weight(rules, source, own, link.response)?;
                // A member is not their own neighbour.
                let members =
                    self.members(source) - u32::from(source == id && link.scope == Scope::Contacts);
                total += intensity * i64::from(members);
                count += i64::from(members);
                sources.push(Source {
                    id: source,
                    intensity,
                });
            }
            sources.sort_by_key(|source| (-source.intensity.abs(), source.id));
            // No source, no push.
            let Some(intensity) = total.checked_div(count) else {
                continue;
            };
            let sensitivity = reading.sensitivity(rules, entity, link)?;
            let place = reading.place(rules, entity, link)?;
            let amount = amount(link.coefficient, intensity, sensitivity, place);
            pushes.push(Push {
                link: link.id,
                sources,
                intensity,
                sensitivity,
                place,
                amount,
                worn: Value::ZERO,
            });
        }
        let raw: Vec<_> = pushes
            .iter()
            .filter_map(|push| {
                let link = catalog
                    .links_changing(property)
                    .find(|l| l.id == push.link)?;
                Some((link, push.amount))
            })
            .collect();
        let habits = self.habits_of(id, &raw);
        for (push, worn) in pushes.iter_mut().zip(wear::worn(rules, &raw, &habits)) {
            push.worn = worn;
        }
        Ok(pushes)
    }
}

impl<'a> Reading<'a> {
    /// The points of every push on a property, as `pushes` finds them, without naming the
    /// sources: a crowd is added up once for all those it pushes.
    pub(in crate::region) fn amounts(
        &mut self,
        entity: &Entity,
        property: Id<Property>,
        amounts: &mut Vec<(&'a Link, Value)>,
    ) -> Result<(), EntityError> {
        amounts.clear();
        let catalog: &'a Catalog = self.catalog;
        let Some(rules) = catalog.rules() else {
            return Ok(());
        };
        for link in catalog.links_changing(property) {
            let (total, count) = match link.scope {
                Scope::Contacts => self.around(rules, entity, link)?,
                Scope::Container => self.within(rules, entity.id, link)?,
                Scope::Itself | Scope::Contents => {
                    let mut crowd = (0, 0);
                    for id in self.sources(entity, link)? {
                        let of = link.intensity_property_id;
                        let weight = self.weight(rules, id, of, link.response)?;
                        self.count(&mut crowd, id, weight);
                    }
                    crowd
                }
            };
            let Some(intensity) = total.checked_div(count) else {
                continue;
            };
            let sensitivity = self.sensitivity(rules, entity, link)?;
            let place = self.place(rules, entity, link)?;
            let pushed = amount(link.coefficient, intensity, sensitivity, place);
            amounts.push((link, pushed));
        }
        Ok(())
    }

    // Adds an entity to a crowd, as many times as it has members.
    fn count(&self, crowd: &mut Crowd, id: Id<Entity>, weight: i64) {
        let members = i64::from(self.region.members(id));
        crowd.0 += weight * members;
        crowd.1 += members;
    }

    fn has(&self, id: Id<Entity>, property: Id<Property>) -> Result<bool, EntityError> {
        let entity = self.region.entity(id)?;
        Ok(self.region.model(self.catalog, entity, property).is_some())
    }

    fn crowd(
        &mut self,
        rules: &Rules,
        ids: &[Id<Entity>],
        property: Id<Property>,
        response: Response,
    ) -> Result<Crowd, EntityError> {
        let mut crowd = (0, 0);
        for &id in ids {
            if self.has(id, property)? {
                let weight = self.weight(rules, id, property, response)?;
                self.count(&mut crowd, id, weight);
            }
        }
        Ok(crowd)
    }

    // Everyone at the same place, the pushed one taken back out: one member of it, for a group.
    fn around(
        &mut self,
        rules: &Rules,
        entity: &Entity,
        link: &Link,
    ) -> Result<Crowd, EntityError> {
        let (property, response) = (link.intensity_property_id, link.response);
        let Some(place) = entity.located_in_id else {
            return Ok((0, 0));
        };
        let mut crowd = match self.places.get(&(place, property, response)) {
            Some(&crowd) => crowd,
            None => {
                let there = self.at.get(&place).cloned().unwrap_or_default();
                let crowd = self.crowd(rules, &there, property, response)?;
                self.places.insert((place, property, response), crowd);
                crowd
            }
        };
        if self.has(entity.id, property)? {
            crowd.0 -= self.weight(rules, entity.id, property, response)?;
            crowd.1 -= 1;
        }
        Ok(crowd)
    }

    fn within(
        &mut self,
        rules: &Rules,
        container: Id<Entity>,
        link: &Link,
    ) -> Result<Crowd, EntityError> {
        let (property, response) = (link.intensity_property_id, link.response);
        if let Some(&crowd) = self.guests.get(&(container, property, response)) {
            return Ok(crowd);
        }
        let there = self.inside.get(&container).cloned().unwrap_or_default();
        let crowd = self.crowd(rules, &there, property, response)?;
        self.guests.insert((container, property, response), crowd);
        Ok(crowd)
    }

    // The entities a link reads for the one it pushes, among those that have the property.
    fn sources(&self, entity: &Entity, link: &Link) -> Result<Vec<Id<Entity>>, EntityError> {
        let has = |other: &Entity| {
            let property = link.intensity_property_id;
            self.region.model(self.catalog, other, property).is_some()
        };
        let those = |ids: Option<&Vec<Id<Entity>>>| {
            let mut found = Vec::new();
            for &id in ids.into_iter().flatten() {
                if id != entity.id && self.has(id, link.intensity_property_id)? {
                    found.push(id);
                }
            }
            Ok(found)
        };
        match link.scope {
            Scope::Itself => Ok(has(entity).then_some(entity.id).into_iter().collect()),
            Scope::Contents => {
                let mut nearest = None;
                // The groups it is part of hold it, before its home and its place do.
                let mut above = self
                    .region
                    .group(entity.id)
                    .and_then(|group| group.parent_id);
                while let (None, Some(id)) = (nearest, above) {
                    nearest = has(self.region.entity(id)?).then_some(id);
                    above = self.region.group(id).and_then(|group| group.parent_id);
                }
                // A link may look at where it is only, and leave its home out.
                let home = entity.lives_in_id.filter(|_| !link.here);
                for first in [home, entity.located_in_id] {
                    let mut next = first;
                    while let (None, Some(id)) = (nearest, next) {
                        // A home in another system is out of reach.
                        let Ok(container) = self.region.entity(id) else {
                            break;
                        };
                        nearest = has(container).then_some(id);
                        // The same way up as the first step: homes, or places.
                        next = if first == home {
                            container.lives_in_id
                        } else {
                            container.located_in_id
                        };
                    }
                }
                Ok(nearest.into_iter().collect())
            }
            Scope::Contacts => those(entity.located_in_id.and_then(|place| self.at.get(&place))),
            Scope::Container => those(self.inside.get(&entity.id)),
        }
    }

    // A bar weighs its level, whole or in part, a number how many times the reference it is; capped either way.
    fn weight(
        &mut self,
        rules: &Rules,
        id: Id<Entity>,
        property: Id<Property>,
        response: Response,
    ) -> Result<i64, EntityError> {
        let row = self
            .catalog
            .property(property)
            .ok_or(EntityError::UnknownProperty(property))?;
        let most = i64::from(rules.max_intensity) * ONE;
        self.averaged(id, property, |value| {
            let weight = match row.kind {
                PropertyKind::Number => times(value, row.reference),
                PropertyKind::Bar | PropertyKind::SlowBar => match response {
                    Response::Steps => level(rules, value) * ONE,
                    Response::Gradual => gradual_level(rules, value),
                },
            };
            weight.clamp(-most, most)
        })
    }

    // What the place of the pushed entity lets through of a push between contacts: in full
    // where the link names nothing or the place does not have it.
    fn place(&mut self, rules: &Rules, entity: &Entity, link: &Link) -> Result<i64, EntityError> {
        let (Some(property), Some(place)) = (link.place_property_id, entity.located_in_id) else {
            return Ok(ONE);
        };
        if !self.has(place, property)? || self.unwritten(place, property)? {
            return Ok(ONE);
        }
        // A number, so its weight is how many times its reference it is.
        let weight = self.weight(rules, place, property, link.response)?;
        Ok(weight.max(0))
    }

    fn sensitivity(
        &mut self,
        rules: &Rules,
        entity: &Entity,
        link: &Link,
    ) -> Result<i64, EntityError> {
        let property = link
            .sensitivity_property_id
            .filter(|&property| self.region.model(self.catalog, entity, property).is_some());
        let Some(property) = property else {
            return Ok(ONE);
        };
        let row = self
            .catalog
            .property(property)
            .ok_or(EntityError::UnknownProperty(property))?;
        self.averaged(entity.id, property, |value| match row.kind {
            PropertyKind::Number => {
                times(value, row.reference).min(i64::from(rules.max_sensitivity) * ONE)
            }
            PropertyKind::Bar | PropertyKind::SlowBar => reaction(rules, value),
        })
    }
}

// Coefficient × intensity × sensitivity × place. Absurd settings give a huge push, not a
// stopped world.
fn amount(coefficient: Value, intensity: i64, sensitivity: i64, place: i64) -> Value {
    let product = i128::from(coefficient.thousandths())
        .saturating_mul(i128::from(intensity))
        .saturating_mul(i128::from(sensitivity))
        .saturating_mul(i128::from(place))
        / i128::from(ONE * ONE * ONE);
    let bounded = product.clamp(-LARGEST_PUSH, LARGEST_PUSH);
    Value::from_thousandths(i64::try_from(bounded).expect("within the bound"))
}

// The level of a bar value, below zero for a value below it.
pub(in crate::region) fn level(rules: &Rules, value: Value) -> i64 {
    let size = value.thousandths().abs();
    let passed = rules
        .levels
        .iter()
        .take_while(|start| size >= start.thousandths())
        .count();
    let passed = i64::try_from(passed).expect("a few levels");
    passed * value.thousandths().signum()
}

// The level of a bar value in thousandths, when it rises little by little: nothing at zero,
// one in the middle of the first segment, two in the middle of the second, and so on.
fn gradual_level(rules: &Rules, value: Value) -> i64 {
    let size = value.thousandths().abs();
    let [low, high] = rules.bar;
    let side = if value < Value::ZERO { low } else { high };
    let end = side.thousandths().abs();
    // A segment runs from its level to the next one, the last to the end of the bar.
    let ends = rules.levels.iter().skip(1).map(|level| level.thousandths());
    // A level past the end of the bar is never reached; the segment the bar cuts short has its
    // middle within the bar.
    let middles = rules
        .levels
        .iter()
        .map(|level| level.thousandths())
        .take_while(|&start| start <= end)
        .zip(ends.chain([end]))
        .map(|(start, next)| i64::midpoint(start, next.min(end)));
    let mut below = (0, 0);
    for (level, middle) in (1..).zip(middles) {
        if size < middle {
            let part = (size - below.1) * ONE / (middle - below.1);
            return (below.0 * ONE + part) * value.thousandths().signum();
        }
        below = (level, middle);
    }
    below.0 * ONE * value.thousandths().signum()
}

// The reaction written for the segment a bar value is in.
fn reaction(rules: &Rules, value: Value) -> i64 {
    let middle = rules.reactions.len() / 2;
    let steps = usize::try_from(level(rules, value).unsigned_abs()).expect("a few levels");
    if value < Value::ZERO {
        rules.reactions[middle - steps]
    } else {
        rules.reactions[middle + steps]
    }
}

fn times(value: Value, reference: Value) -> i64 {
    let scaled = value.thousandths().checked_mul(ONE);
    scaled.expect("a number past its largest is a bug") / reference.thousandths()
}

#[cfg(test)]
mod tests;
