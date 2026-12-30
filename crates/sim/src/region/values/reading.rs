//! What a region says at one moment, each thing worked out once: who is where, and what was
//! already read. Nothing in the region changes while it lives.

use std::collections::BTreeMap;

use crate::catalog::records::{Property, Response};
use crate::catalog::{Catalog, Limits};
use crate::id::Id;
use crate::region::effects::ActiveEffect;
use crate::region::entity::Entity;
use crate::region::group;
use crate::region::{EntityError, Region};
use crate::value::Value;

/// The intensities of a crowd: their total, in thousandths, and how many there are.
pub(in crate::region) type Crowd = (i64, i64);

/// What a day needs of a resolved value.
#[derive(Debug, Clone, Copy)]
pub(in crate::region) struct Found {
    pub(in crate::region) value: Value,
    pub(in crate::region) moment: Value,
    pub(in crate::region) rest: Value,
    pub(in crate::region) limits: Limits,
    pub(in crate::region) reach: (Value, Value),
    // Whether nothing wrote it, so that what is read is a mere zero.
    unwritten: bool,
}

pub(in crate::region) struct Reading<'a> {
    pub(in crate::region) region: &'a Region,
    pub(in crate::region) catalog: &'a Catalog,
    // Who is at each place.
    pub(in crate::region) at: BTreeMap<Id<Entity>, Vec<Id<Entity>>>,
    // Who lives in or is at each entity: nothing is inside itself.
    pub(in crate::region) inside: BTreeMap<Id<Entity>, Vec<Id<Entity>>>,

    rows: BTreeMap<Id<Entity>, usize>,
    // The row asked for last: the same entity is often asked again.
    last: Option<(Id<Entity>, usize)>,
    columns: BTreeMap<Id<Property>, usize>,
    found: Vec<Vec<Option<Found>>>,
    // The effects on each entity, by the same rows.
    on: Vec<Vec<ActiveEffect>>,
    /// The crowd of a place, for one property.
    pub(in crate::region) places: BTreeMap<(Id<Entity>, Id<Property>, Response), Crowd>,
    /// The crowd inside an entity, for one property.
    pub(in crate::region) guests: BTreeMap<(Id<Entity>, Id<Property>, Response), Crowd>,
}

impl<'a> Reading<'a> {
    pub(in crate::region) fn new(region: &'a Region, catalog: &'a Catalog) -> Self {
        let mut at: BTreeMap<_, Vec<_>> = BTreeMap::new();
        let mut inside: BTreeMap<_, Vec<_>> = BTreeMap::new();
        for entity in region.entities() {
            if let Some(place) = entity.located_in_id {
                at.entry(place).or_default().push(entity.id);
            }
            let home = entity.lives_in_id;
            let place = entity.located_in_id.filter(|&place| Some(place) != home);
            for container in [home, place].into_iter().flatten() {
                inside.entry(container).or_default().push(entity.id);
            }
        }
        Self {
            region,
            catalog,
            at,
            inside,
            rows: BTreeMap::new(),
            last: None,
            columns: catalog.properties().map(|p| p.id).zip(0..).collect(),
            found: Vec::new(),
            on: Vec::new(),
            places: BTreeMap::new(),
            guests: BTreeMap::new(),
        }
    }

    fn row(&mut self, id: Id<Entity>) -> Result<usize, EntityError> {
        if let Some((last, row)) = self.last
            && last == id
        {
            return Ok(row);
        }
        let row = match self.rows.get(&id) {
            Some(&row) => row,
            None => {
                let entity = self.region.entity(id)?;
                self.on.push(self.region.effects_of(self.catalog, entity)?);
                self.found.push(vec![None; self.columns.len()]);
                self.rows.insert(id, self.found.len() - 1);
                self.found.len() - 1
            }
        };
        self.last = Some((id, row));
        Ok(row)
    }

    /// A value as `resolve` gives it, without its reasons.
    // Whether nothing wrote the value of a property the entity has.
    pub(in crate::region) fn unwritten(
        &mut self,
        id: Id<Entity>,
        property: Id<Property>,
    ) -> Result<bool, EntityError> {
        Ok(self.found(id, property)?.unwritten)
    }

    pub(in crate::region) fn found(
        &mut self,
        id: Id<Entity>,
        property: Id<Property>,
    ) -> Result<Found, EntityError> {
        let row = self.row(id)?;
        let column = self.columns.get(&property).copied();
        let column = column.ok_or(EntityError::UnknownProperty(property))?;
        if let Some(found) = self.found[row][column] {
            return Ok(found);
        }
        let read = self
            .region
            .resolve_with(self.catalog, id, property, &self.on[row])?;
        let found = Found {
            value: read.value,
            moment: read.moment,
            rest: read.rest,
            limits: read.limits,
            reach: read.reach,
            unwritten: read.unwritten(),
        };
        self.found[row][column] = Some(found);
        Ok(found)
    }

    // What an amount read on a bar comes to for an entity: for a group spread over that bar,
    // the average over its members, so that those at the far ends still count.
    pub(in crate::region) fn averaged(
        &mut self,
        id: Id<Entity>,
        property: Id<Property>,
        of: impl Fn(Value) -> i64,
    ) -> Result<i64, EntityError> {
        let found = self.found(id, property)?;
        let region = self.region;
        let Some(row) = self.catalog.property(property) else {
            return Err(EntityError::UnknownProperty(property));
        };
        let at = self.row(id)?;
        let on = &self.on[at];
        // Over the members who have each mix of the effects, then over the parts.
        let amount = |on: &[ActiveEffect], value| {
            let readings = group::readings(self.catalog, on, row, found.limits, value);
            let amounts = readings.iter().map(|&(share, read)| (of(read), share));
            group::average(amounts).expect("someone reads it")
        };
        let parts = region.parts(id, property).map(|(segment, part)| {
            let on = region.on_part(self.catalog, on, id, property, segment);
            (amount(&on, part.value), part.count)
        });
        Ok(group::average(parts).unwrap_or_else(|| amount(on, found.moment)))
    }
}

#[cfg(test)]
mod tests;
