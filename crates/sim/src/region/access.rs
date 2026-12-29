//! Who may pass: every place and every way is open, closed or reserved to a tag. A closed
//! place lets no one in nor out.

use serde::{Deserialize, Serialize};

use super::{EntityError, Region};
use crate::catalog::Catalog;
use crate::catalog::records::Tag;
use crate::id::Id;
use crate::region::entity::Entity;

/// What shuts a place or a way. What is open has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Access {
    /// No one passes.
    Closed,
    /// Only who has that tag passes.
    Reserved(Id<Tag>),
}

/// A way between two places, the same in both directions. Where there is none, a trip goes in
/// a straight line.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Way {
    /// How long it is, in metres, when not the straight line.
    pub metres: Option<u64>,
    /// How long it takes whatever the speed, in seconds: a portal.
    pub seconds: Option<u64>,
    /// What shuts it.
    pub access: Option<Access>,
}

impl Region {
    /// Shuts a place, or opens it.
    pub fn set_access(
        &mut self,
        place: Id<Entity>,
        access: Option<Access>,
    ) -> Result<(), EntityError> {
        self.entity(place)?;
        match access {
            Some(access) => self.access.insert(place, access),
            None => self.access.remove(&place),
        };
        self.saved = false;
        Ok(())
    }

    /// The way between two places, if there is one.
    pub fn way(&self, one: Id<Entity>, other: Id<Entity>) -> Option<&Way> {
        self.ways.get(&both(one, other))
    }

    /// Opens a way between two places, changes it, or takes it away.
    pub fn set_way(
        &mut self,
        one: Id<Entity>,
        other: Id<Entity>,
        way: Option<Way>,
    ) -> Result<(), EntityError> {
        self.entity(one)?;
        self.entity(other)?;
        if one == other {
            return Err(EntityError::InsideItself(one));
        }
        match way {
            Some(way) => self.ways.insert(both(one, other), way),
            None => self.ways.remove(&both(one, other)),
        };
        self.saved = false;
        Ok(())
    }

    // The first place that will not let the traveller through: those it goes into, and, when it
    // is leaving, the closed ones it goes out of: a reserved place only checks who comes in. A
    // shut way answers with where it leads.
    pub(super) fn barred(
        &self,
        catalog: &Catalog,
        traveller: Id<Entity>,
        from: Option<Id<Entity>>,
        to: Id<Entity>,
        leaving: bool,
    ) -> Result<Option<Id<Entity>>, EntityError> {
        let tags = self.tags(catalog, traveller)?;
        let passes = |access: &Access| match access {
            Access::Closed => false,
            Access::Reserved(tag) => tags.iter().any(|found| found.tag == *tag),
        };
        let way = from.and_then(|from| self.way(from, to));
        if way.and_then(|way| way.access).is_some_and(|a| !passes(&a)) {
            return Ok(Some(to));
        }
        let (left, entered) = (self.around(from)?, self.around(Some(to))?);
        let closed = |place: &&Id<Entity>| {
            leaving && !entered.contains(place) && self.access.get(place) == Some(&Access::Closed)
        };
        let shut = |place: &&Id<Entity>| {
            !left.contains(place) && self.access.get(place).is_some_and(|a| !passes(a))
        };
        let found = left
            .iter()
            .find(closed)
            .or_else(|| entered.iter().find(shut));
        Ok(found.copied())
    }

    // The smallest place that holds both, if one does: where a door between them stands.
    pub(super) fn common(
        &self,
        one: Option<Id<Entity>>,
        other: Id<Entity>,
    ) -> Result<Option<Id<Entity>>, EntityError> {
        let others = self.around(Some(other))?;
        let ones = self.around(one)?;
        Ok(ones.into_iter().find(|place| others.contains(place)))
    }

    // A place and all those it is in, the smallest first.
    fn around(&self, place: Option<Id<Entity>>) -> Result<Vec<Id<Entity>>, EntityError> {
        let mut found = Vec::new();
        let mut next = place;
        while let Some(current) = next {
            found.push(current);
            next = self.entity(current)?.located_in_id;
        }
        Ok(found)
    }
}

fn both(one: Id<Entity>, other: Id<Entity>) -> (Id<Entity>, Id<Entity>) {
    (one.min(other), one.max(other))
}
