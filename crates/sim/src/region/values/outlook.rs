//! Where a value is heading and why, for whoever watches it. The beat finds the same target.

use crate::catalog::Catalog;
use crate::catalog::records::Property;
use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::pace;
use crate::region::reading::Reading;
use crate::region::{EntityError, Push, Region, Resolution, beat};
use crate::value::Value;

/// The value of one property of one entity, as it is read.
pub type ValueRead = (Id<Entity>, Id<Property>, Value);

/// A value, what pushes it and where that sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outlook {
    /// The value with its reasons.
    pub found: Resolution,
    /// What every link pushes on it, from the values as they are now.
    pub pushes: Vec<Push>,
    /// Where the next day takes it a step towards.
    pub target: Value,
    /// Its speed for this entity today, before what slows it far from zero or as it swings.
    pub speed: Value,
    /// For a bar, the most points that speed moves it in a day.
    pub most: Value,
}

impl Region {
    /// The value of a property for an entity, and where it is heading.
    pub fn outlook(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        property: Id<Property>,
    ) -> Result<Outlook, EntityError> {
        let found = self.resolve(catalog, id, property)?;
        let pushes = self.pushes(catalog, id, property)?;
        let amounts = pushes.iter().map(|push| push.amount.plus(push.worn));
        let target = beat::aim(found.rest, amounts, found.reach);
        let entity = self.entity(id)?;
        let row = catalog
            .property(property)
            .ok_or(EntityError::UnknownProperty(property))?;
        let mut reading = Reading::new(self, catalog);
        let way = (found.moment, target);
        let speed = self.paced(&mut reading, entity, row, found.limits.speed, way)?;
        let most = catalog.rules().map_or(speed, |rules| {
            Value::from_thousandths(pace::most(rules, speed.thousandths()))
        });
        Ok(Outlook {
            target,
            speed,
            most,
            found,
            pushes,
        })
    }

    /// The value of every property of every entity, as it is read now.
    pub fn values_read(&self, catalog: &Catalog) -> Result<Vec<ValueRead>, EntityError> {
        let mut reading = Reading::new(self, catalog);
        let mut values = Vec::new();
        for entity in self.entities() {
            for property in catalog.properties() {
                if self.model(catalog, entity, property.id).is_some() {
                    let found = reading.found(entity.id, property.id)?;
                    values.push((entity.id, property.id, found.value));
                }
            }
        }
        Ok(values)
    }
}

#[cfg(test)]
mod tests;
