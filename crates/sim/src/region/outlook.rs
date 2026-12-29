//! Where a value is heading and why, for whoever watches it. The beat finds the same target.

use super::entity::Entity;
use super::reading::Reading;
use super::{EntityError, Push, Region, Resolution, beat};
use crate::catalog::Catalog;
use crate::catalog::records::Property;
use crate::id::Id;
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
        Ok(Outlook {
            target: beat::aim(found.rest, amounts, found.reach),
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
