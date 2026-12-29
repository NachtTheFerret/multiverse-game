//! What a region says at one moment, each thing worked out once: who is where, and what was
//! already read. Nothing in the region changes while it lives.

#![expect(
    clippy::disallowed_types,
    reason = "a map looked up and never walked: its order says nothing, and a day needs it fast"
)]

use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasherDefault, Hasher};

use super::effects::ActiveEffect;
use super::entity::Entity;
use super::{EntityError, Region};
use crate::catalog::records::Property;
use crate::catalog::{Catalog, Limits};
use crate::id::Id;
use crate::value::Value;

/// The intensities of a crowd: their total, in thousandths, and how many there are.
pub(super) type Crowd = (i64, i64);

// Identifiers are counters: spreading their bits is enough, and far cheaper than the default.
#[derive(Default)]
pub(super) struct Spread(u64);

impl Hasher for Spread {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u64(u64::from(byte));
        }
    }

    fn write_u64(&mut self, number: u64) {
        self.0 = (self.0.rotate_left(5) ^ number).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

/// What a day needs of a resolved value.
#[derive(Debug, Clone, Copy)]
pub(super) struct Found {
    pub(super) value: Value,
    pub(super) moment: Value,
    pub(super) rest: Value,
    pub(super) limits: Limits,
    pub(super) reach: (Value, Value),
}

pub(super) struct Reading<'a> {
    pub(super) region: &'a Region,
    pub(super) catalog: &'a Catalog,
    // Who is at each place.
    pub(super) at: BTreeMap<Id<Entity>, Vec<Id<Entity>>>,
    // Who lives in or is at each entity: nothing is inside itself.
    pub(super) inside: BTreeMap<Id<Entity>, Vec<Id<Entity>>>,

    rows: HashMap<Id<Entity>, usize, BuildHasherDefault<Spread>>,
    // The row asked for last: the same entity is often asked again.
    last: Option<(Id<Entity>, usize)>,
    columns: BTreeMap<Id<Property>, usize>,
    found: Vec<Vec<Option<Found>>>,
    // The effects on each entity, by the same rows.
    on: Vec<Vec<ActiveEffect>>,
    /// The crowd of a place, for one property.
    pub(super) places: BTreeMap<(Id<Entity>, Id<Property>), Crowd>,
    /// The crowd inside an entity, for one property.
    pub(super) guests: BTreeMap<(Id<Entity>, Id<Property>), Crowd>,
}

impl<'a> Reading<'a> {
    pub(super) fn new(region: &'a Region, catalog: &'a Catalog) -> Self {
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
            rows: HashMap::default(),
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
    pub(super) fn found(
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
        };
        self.found[row][column] = Some(found);
        Ok(found)
    }
}

#[cfg(test)]
mod tests;
