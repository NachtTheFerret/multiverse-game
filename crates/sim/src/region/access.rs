//! Who may pass: every place and every way is open, closed or reserved to a tag. A closed
//! place lets no one in nor out.

use serde::{Deserialize, Serialize};

use super::{EffectiveTag, EntityError, Region};
use crate::catalog::Catalog;
use crate::catalog::records::Tag;
use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::trip::LONGEST;
use crate::time::GameTime;
use crate::world::{Flow, Hazard};

/// What shuts a place or a way. What is open has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Access {
    /// No one passes.
    Closed,
    /// Only who has that tag passes.
    Reserved(Id<Tag>),
}

impl Access {
    // The one answer to who may pass, for places, ways and passages alike.
    pub(crate) fn lets_through(self, tags: &[EffectiveTag]) -> bool {
        match self {
            Self::Closed => false,
            Self::Reserved(tag) => tags.iter().any(|found| found.tag == tag),
        }
    }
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
    /// How many it lets in at a time, both directions together; all who come without it.
    #[serde(default)]
    pub flow: Option<Flow>,
    /// What taking it risks.
    #[serde(default)]
    pub hazard: Option<Hazard>,
    /// The last time it let in that anyone was given, and how many had it. The region keeps it.
    #[serde(default)]
    pub taken: Option<(GameTime, u32)>,
}

impl Way {
    // When one setting out at `now` enters it, those before it counted, and what it then counts.
    pub(crate) fn turn(&self, now: GameTime) -> (GameTime, Option<(GameTime, u32)>) {
        let Some(flow) = self.flow else {
            return (now, None);
        };
        let (since, used) = match self.taken {
            Some((since, used)) if now < since.after(flow.every) && used < flow.at_once => {
                (since, used + 1)
            }
            Some((since, _)) if now < since.after(flow.every) => (since.after(flow.every), 1),
            _ => (now, 1),
        };
        (since.max(now), Some((since, used)))
    }
}

impl Region {
    /// What shuts a place itself, if anything.
    pub(crate) fn access(&self, place: Id<Entity>) -> Option<Access> {
        self.access.get(&place).copied()
    }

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

    pub(super) fn way_mut(&mut self, one: Id<Entity>, other: Id<Entity>) -> Option<&mut Way> {
        self.saved = false;
        self.ways.get_mut(&both(one, other))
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
        // One that lets no one in, or all at once without end, makes no line.
        let stuck = way
            .and_then(|way| way.flow)
            .is_some_and(|flow| flow.at_once == 0 || flow.every == 0 || flow.every > LONGEST);
        if stuck {
            return Err(EntityError::NoWay(other));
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
        by_way: bool,
    ) -> Result<Option<Id<Entity>>, EntityError> {
        let tags = self.tags(catalog, traveller)?;
        let passes = |access: &Access| access.lets_through(&tags);
        let way = from.filter(|_| by_way).and_then(|from| self.way(from, to));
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

    // A place and all those it is in, the smallest first.
    pub(super) fn around(&self, place: Option<Id<Entity>>) -> Result<Vec<Id<Entity>>, EntityError> {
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
