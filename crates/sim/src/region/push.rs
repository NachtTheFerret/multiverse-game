//! What a link pushes on an entity: coefficient × intensity of the source × sensitivity of the
//! one pushed.

use super::entity::Entity;
use super::{EntityError, Region};
use crate::catalog::Catalog;
use crate::catalog::records::{Link, Property, PropertyKind, Rules, Scope};
use crate::id::Id;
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
    /// The points pushed.
    pub amount: Value,
}

impl Region {
    /// What every link pushes on a property of an entity, from the values as they are now.
    pub fn pushes(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        property: Id<Property>,
    ) -> Result<Vec<Push>, EntityError> {
        let entity = self.entity(id)?;
        let mut pushes = Vec::new();
        let Some(rules) = catalog.rules() else {
            return Ok(pushes);
        };
        let links = catalog.links();
        for link in links.filter(|link| link.changed_property_id == property) {
            let mut sources = Vec::new();
            let mut total = 0;
            for id in self.sources(catalog, entity, link)? {
                let intensity = self.weight(catalog, rules, id, link.intensity_property_id)?;
                total += intensity;
                sources.push(Source { id, intensity });
            }
            sources.sort_by_key(|source| (-source.intensity.abs(), source.id));
            let count = i64::try_from(sources.len()).expect("a region holds far fewer entities");
            // No source, no push.
            let Some(intensity) = total.checked_div(count) else {
                continue;
            };
            let sensitivity = self.sensitivity(catalog, rules, entity, link)?;
            let amount = amount(link.coefficient, intensity, sensitivity);
            pushes.push(Push {
                link: link.id,
                sources,
                intensity,
                sensitivity,
                amount,
            });
        }
        Ok(pushes)
    }

    // The entities a link reads for the one it pushes, among those that have the property.
    fn sources(
        &self,
        catalog: &Catalog,
        entity: &Entity,
        link: &Link,
    ) -> Result<Vec<Id<Entity>>, EntityError> {
        let has = |other: &Entity| {
            self.model(catalog, other, link.intensity_property_id)
                .is_some()
        };
        let others = || self.entities().filter(|other| other.id != entity.id);
        Ok(match link.scope {
            Scope::Itself => has(entity).then_some(entity.id).into_iter().collect(),
            Scope::Contents => {
                let mut nearest = None;
                for first in [entity.lives_in_id, entity.located_in_id] {
                    let mut next = first;
                    while let (None, Some(id)) = (nearest, next) {
                        let container = self.entity(id)?;
                        nearest = has(container).then_some(id);
                        // The same way up as the first step: homes, or places.
                        next = if first == entity.lives_in_id {
                            container.lives_in_id
                        } else {
                            container.located_in_id
                        };
                    }
                }
                nearest.into_iter().collect()
            }
            Scope::Contacts => others()
                .filter(|other| {
                    entity.located_in_id.is_some() && other.located_in_id == entity.located_in_id
                })
                .filter(|other| has(other))
                .map(|other| other.id)
                .collect(),
            Scope::Container => others()
                .filter(|other| {
                    other.lives_in_id == Some(entity.id) || other.located_in_id == Some(entity.id)
                })
                .filter(|other| has(other))
                .map(|other| other.id)
                .collect(),
        })
    }

    // A bar weighs its level, a number how many times the reference it is; capped either way.
    fn weight(
        &self,
        catalog: &Catalog,
        rules: &Rules,
        id: Id<Entity>,
        property: Id<Property>,
    ) -> Result<i64, EntityError> {
        let row = catalog
            .property(property)
            .ok_or(EntityError::UnknownProperty(property))?;
        let value = self.resolve(catalog, id, property)?.value;
        let weight = match row.kind {
            PropertyKind::Number => times(value, row.reference),
            PropertyKind::Bar | PropertyKind::SlowBar => level(rules, value) * ONE,
        };
        let most = i64::from(rules.max_intensity) * ONE;
        Ok(weight.clamp(-most, most))
    }

    fn sensitivity(
        &self,
        catalog: &Catalog,
        rules: &Rules,
        entity: &Entity,
        link: &Link,
    ) -> Result<i64, EntityError> {
        let property = link
            .sensitivity_property_id
            .filter(|&property| self.model(catalog, entity, property).is_some());
        let Some(property) = property else {
            return Ok(ONE);
        };
        let row = catalog
            .property(property)
            .ok_or(EntityError::UnknownProperty(property))?;
        let value = self.resolve(catalog, entity.id, property)?.value;
        Ok(match row.kind {
            PropertyKind::Number => {
                times(value, row.reference).min(i64::from(rules.max_sensitivity) * ONE)
            }
            PropertyKind::Bar | PropertyKind::SlowBar => reaction(rules, value),
        })
    }
}

// Coefficient × intensity × sensitivity. Absurd settings give a huge push, not a stopped world.
fn amount(coefficient: Value, intensity: i64, sensitivity: i64) -> Value {
    let product = i128::from(coefficient.thousandths())
        .saturating_mul(i128::from(intensity))
        .saturating_mul(i128::from(sensitivity))
        / i128::from(ONE * ONE);
    let bounded = product.clamp(-LARGEST_PUSH, LARGEST_PUSH);
    Value::from_thousandths(i64::try_from(bounded).expect("within the bound"))
}

// The segment of a bar value, from -4 to 4.
fn level(rules: &Rules, value: Value) -> i64 {
    let size = value.thousandths().abs();
    let passed = rules
        .levels
        .iter()
        .take_while(|start| size >= start.thousandths())
        .count();
    let passed = i64::try_from(passed).expect("at most four levels");
    passed * value.thousandths().signum()
}

// The reaction written for the segment a bar value is in.
fn reaction(rules: &Rules, value: Value) -> i64 {
    let middle = rules.reactions.len() / 2;
    let steps = usize::try_from(level(rules, value).unsigned_abs()).expect("at most four levels");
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
