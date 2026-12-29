//! Between two star systems a traveller goes as a message: the region it leaves lets it go,
//! the world carries it, the region it reaches takes it in. It is never in two, never in none.

use serde::{Deserialize, Serialize};

use super::World;
use super::means::passes_through;
use crate::catalog::Catalog;
use crate::catalog::records::Effect;
use crate::id::{Id, RegionId};
use crate::region::danger::draw;
use crate::region::entity::Entity;
use crate::region::zone::recurring;
use crate::region::{Access, EntityError, Region};
use crate::time::GameTime;

// The longest a crossing may take, some thirty million years: a date past it has no sense.
const LONGEST: u64 = 1 << 50;

/// A place of a system from which, or to which, one crosses to another system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Gate {
    /// The system.
    pub region: RegionId,
    /// The place in it.
    pub place: Id<Entity>,
}

/// When a passage that comes and goes is there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedule {
    /// When it first is there.
    pub starts: GameTime,
    /// How long it stays each time, in seconds; for good without it.
    pub lasts: Option<u64>,
    /// How often it comes back, in seconds from one start to the next.
    pub every: Option<u64>,
}

/// What a crossing risks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hazard {
    /// The chance in percent, for one crossing, that harm is done.
    pub chance: u8,
    /// The effect then put on the traveller and all aboard.
    pub effect_id: Id<Effect>,
}

/// A way between two gates of two systems, the same in both directions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passage {
    /// How long it takes, in seconds.
    pub seconds: u64,
    /// What shuts it.
    pub access: Option<Access>,
    /// When it is there, for one that comes and goes.
    pub open: Option<Schedule>,
    /// What crossing it risks.
    pub hazard: Option<Hazard>,
}

/// A traveller between two systems, with all that is aboard.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Voyage {
    /// The gate it left by.
    pub from: Gate,
    /// The gate it is going to.
    pub to: Gate,
    /// When it left.
    pub departs: GameTime,
    /// When it gets there.
    pub arrives: GameTime,
    /// Whether it is going back the way it came, which then lets it through whatever it says.
    pub back: bool,
    /// The means it crosses by, when not a passage.
    pub means: Option<String>,
    // What the crossing risked when it was entered.
    hazard: Option<Hazard>,
    load: Region,
}

impl Voyage {
    /// What travels: the traveller and all that is aboard, out of any system.
    pub fn load(&self) -> &Region {
        &self.load
    }
}

impl World {
    /// Opens a passage between two systems, changes it, or takes it away.
    pub fn set_passage(
        &mut self,
        one: Gate,
        other: Gate,
        passage: Option<Passage>,
    ) -> Result<(), EntityError> {
        // One whose gate has gone can still be taken away.
        if passage.is_some() {
            self.check_gate(one)?;
            self.check_gate(other)?;
        }
        // Within one system, it is a way of its region.
        // Nor does a passage take for ever.
        let endless = passage.is_some_and(|passage| passage.seconds > LONGEST);
        if one.region == other.region || endless {
            return Err(EntityError::NoWay(other.place));
        }
        match passage {
            Some(passage) => self.passages.insert(both(one, other), passage),
            None => self.passages.remove(&both(one, other)),
        };
        Ok(())
    }

    /// The passage between two gates, if there is one.
    pub fn passage(&self, one: Gate, other: Gate) -> Option<&Passage> {
        self.passages.get(&both(one, other))
    }

    /// The voyage of a traveller between two systems, if it is on one.
    pub fn voyage(&self, traveller: Id<Entity>) -> Option<&Voyage> {
        self.voyages.get(&traveller)
    }

    /// Sends what is at a gate through the passage to another system. Returns when it arrives.
    pub fn send(
        &mut self,
        catalog: &Catalog,
        region: RegionId,
        traveller: Id<Entity>,
        to: Gate,
    ) -> Result<GameTime, EntityError> {
        let now = self.now;
        let (here, place) = self.ready(region, traveller)?;
        let from = Gate { region, place };
        let passage = *self.passage(from, to).ok_or(EntityError::NoWay(to.place))?;
        self.check_gate(to)?;
        let tags = here.tags(catalog, traveller)?;
        let passes = passage.access.is_none_or(|access| match access {
            Access::Closed => false,
            Access::Reserved(tag) => tags.iter().any(|found| found.tag == tag),
        });
        if !passes {
            return Err(EntityError::Shut(to.place));
        }
        if let Some(shut) = here.closed_around(place)? {
            return Err(EntityError::Shut(shut));
        }
        let there = passage
            .open
            .is_none_or(|open| recurring(open.starts, open.lasts, open.every, now));
        if !there {
            return Err(EntityError::Shut(to.place));
        }
        let risk = (None, passage.hazard);
        self.depart(catalog, (from, to), traveller, passage.seconds, risk)
    }

    // The region and place of a traveller that may set out.
    pub(super) fn ready(
        &self,
        region: RegionId,
        traveller: Id<Entity>,
    ) -> Result<(&Region, Id<Entity>), EntityError> {
        let here = self
            .regions
            .get(&region)
            .ok_or(EntityError::UnknownEntity(traveller))?;
        let entity = here.entity(traveller)?;
        if entity.ended_at.is_some() {
            return Err(EntityError::Ended(traveller));
        }
        if here.trip(traveller).is_some() {
            return Err(EntityError::Travelling(traveller));
        }
        let place = entity
            .located_in_id
            .ok_or(EntityError::CannotTravel(traveller))?;
        // What it leaves from is a gate to come back to.
        self.check_gate(Gate { region, place })?;
        Ok((here, place))
    }

    // Takes the traveller out of its system, to arrive that many seconds from now.
    pub(super) fn depart(
        &mut self,
        catalog: &Catalog,
        (from, to): (Gate, Gate),
        traveller: Id<Entity>,
        lasting: u64,
        (means, hazard): (Option<String>, Option<Hazard>),
    ) -> Result<GameTime, EntityError> {
        let now = self.now;
        let load = self
            .region_mut(from.region)
            .take(catalog, traveller, from.place, now)?;
        let arrives = now.after(lasting.min(LONGEST));
        let voyage = Voyage {
            from,
            to,
            departs: now,
            arrives,
            back: false,
            means,
            hazard,
            load,
        };
        self.voyages.insert(traveller, voyage);
        Ok(arrives)
    }

    /// Sends a traveller held at a shut door back the way it came.
    pub fn turn_back(&mut self, traveller: Id<Entity>) -> Result<GameTime, EntityError> {
        let now = self.now;
        let voyage = self
            .voyages
            .get_mut(&traveller)
            .ok_or(EntityError::UnknownEntity(traveller))?;
        if now < voyage.arrives {
            return Err(EntityError::Travelling(traveller));
        }
        let lasting = voyage.arrives.seconds() - voyage.departs.seconds();
        std::mem::swap(&mut voyage.from, &mut voyage.to);
        voyage.departs = now;
        voyage.arrives = now.after(lasting);
        voyage.back = !voyage.back;
        Ok(voyage.arrives)
    }

    // Hands the voyages due by that date to their systems, the first to arrive first. Shut to
    // it, a door keeps the traveller waiting: the next day tries again.
    pub(super) fn deliver(&mut self, catalog: &Catalog, now: GameTime) -> Result<(), EntityError> {
        let seed = self.randomness.seed();
        let due = self
            .voyages
            .iter()
            .filter(|(_, voyage)| voyage.arrives <= now);
        let mut due: Vec<_> = due.map(|(&id, voyage)| (voyage.arrives, id)).collect();
        due.sort_unstable();
        for (_, id) in due {
            if !self.admitted(catalog, id)? {
                continue;
            }
            let Some(voyage) = self.voyages.remove(&id) else {
                continue;
            };
            let harm = Self::harm(catalog, &voyage, id, seed);
            let aboard: Vec<_> = voyage.load.entities().map(|entity| entity.id).collect();
            let region = self.region_mut(voyage.to.region);
            region.put_in(voyage.load, id, voyage.to.place)?;
            if let Some(effect) = harm {
                for entity in aboard {
                    region.add_effect(catalog, entity, effect, now)?;
                }
            }
        }
        Ok(())
    }

    // The effect the crossing did, drawn once for it: the same seed, traveller and departure
    // always draw the same. An effect the catalogue no longer has does nothing.
    fn harm(
        catalog: &Catalog,
        voyage: &Voyage,
        traveller: Id<Entity>,
        seed: u64,
    ) -> Option<Id<Effect>> {
        let hazard = voyage.hazard?;
        catalog.effect(hazard.effect_id)?;
        let name = [seed, traveller.bits(), 0, 0, voyage.departs.seconds()];
        (draw(name) % 100 < u64::from(hazard.chance)).then_some(hazard.effect_id)
    }

    fn admitted(&self, catalog: &Catalog, traveller: Id<Entity>) -> Result<bool, EntityError> {
        let Some(voyage) = self.voyages.get(&traveller) else {
            return Ok(false);
        };
        let Some(there) = self.regions.get(&voyage.to.region) else {
            return Ok(false);
        };
        // Its gate may have ended, or gone to another system: the traveller waits.
        let gate = there.entity(voyage.to.place);
        if gate.map_or(true, |gate| gate.ended_at.is_some()) {
            return Ok(false);
        }
        if let Some(name) = &voyage.means {
            let through = self.means.get(name).and_then(|means| means.through);
            if passes_through(&voyage.load, catalog, traveller, through)? {
                return Ok(true);
            }
        }
        let tags = voyage.load.tags(catalog, traveller)?;
        let passes = |access: &Access| match access {
            Access::Closed => false,
            Access::Reserved(tag) => tags.iter().any(|found| found.tag == *tag),
        };
        // A passage taken away since does not stop who was already in it.
        let through = self
            .passage(voyage.from, voyage.to)
            .filter(|_| voyage.means.is_none());
        let held = through.and_then(|passage| passage.access);
        if !voyage.back && held.is_some_and(|access| !passes(&access)) {
            return Ok(false);
        }
        Ok(there.shut_to(voyage.to.place, passes)?.is_none())
    }

    pub(super) fn check_gate(&self, gate: Gate) -> Result<(), EntityError> {
        let unknown = EntityError::UnknownEntity(gate.place);
        let entity = self
            .regions
            .get(&gate.region)
            .ok_or(unknown)?
            .entity(gate.place)?;
        if entity.ended_at.is_some() {
            return Err(EntityError::Ended(gate.place));
        }
        // A group may merge into another and end: it makes no gate.
        if self.regions[&gate.region].group(gate.place).is_some() {
            return Err(EntityError::NoWay(gate.place));
        }
        Ok(())
    }
}

fn both(one: Gate, other: Gate) -> (Gate, Gate) {
    (one.min(other), one.max(other))
}

#[cfg(test)]
mod tests;
