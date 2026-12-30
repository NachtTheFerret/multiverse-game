//! Between two star systems a traveller goes as a message: the region it leaves lets it go,
//! the world carries it, the region it reaches takes it in. It is never in two, never in none.

use serde::{Deserialize, Serialize};

use super::eject::{drifting, shuts};
use super::means::passes_through;
use super::{Flow, Sizes, World};
use crate::catalog::Catalog;
use crate::catalog::records::{Effect, Property, Tag};
use crate::id::{Id, RegionId};
use crate::region::EffectiveTag;
use crate::region::Position;
use crate::region::danger::draw;
use crate::region::entity::Entity;
use crate::region::path::distance;
use crate::region::zone::recurring;
use crate::region::{Access, EntityError, Region};
use crate::time::GameTime;
use crate::value::Value;

// The longest a crossing may take, some thirty million years: a date past it has no sense.
pub(super) const LONGEST: u64 = 1 << 50;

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

impl Schedule {
    pub(super) fn is_there(&self, at: GameTime) -> bool {
        recurring(self.starts, self.lasts, self.every, at)
    }

    // When the time it is there at that date ends, if it ever does.
    pub(super) fn ends_after(&self, at: GameTime) -> Option<GameTime> {
        let lasts = self.lasts.filter(|_| at >= self.starts)?;
        let since = at.seconds() - self.starts.seconds();
        let since = match self.every {
            // Never gone between two times.
            Some(every) if every > 0 && lasts >= every => return None,
            Some(every) => since.checked_rem(every).unwrap_or(since),
            None => since,
        };
        (since < lasts).then(|| at.after((lasts - since).min(LONGEST)))
    }
}

/// What a crossing risks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hazard {
    /// The chance in percent, for one crossing, that harm is done.
    pub chance: u8,
    /// The effect then put on the traveller and all aboard.
    pub effect_id: Id<Effect>,
}

/// One thing a passage accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Accepted {
    /// A number of the traveller at that much or more; at zero, any of it.
    Number {
        /// The number, as the level of an engine.
        property: Id<Property>,
        /// The least that passes.
        at_least: Value,
    },
    /// A tag the traveller carries.
    Tag(Id<Tag>),
}

/// A way between two gates of two systems, the same in both directions.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passage {
    /// How long it takes, in seconds.
    pub seconds: u64,
    /// What shuts it.
    pub access: Option<Access>,
    /// When it is there, for one that comes and goes.
    pub open: Option<Schedule>,
    /// What crossing it risks.
    pub hazard: Option<Hazard>,
    /// How many it lets in at a time; all who come without it.
    pub flow: Option<Flow>,
    /// The sizes it takes.
    pub sizes: Sizes,
    /// What lets a traveller take it, one of them being enough, as an engine or a gift. Who
    /// has nothing of the list is refused; without a list, all pass.
    #[serde(default)]
    pub accepts: Vec<Accepted>,
    /// For one that throws out who is inside when it shuts: how far off the way, at most, in
    /// metres.
    pub collapses: Option<u64>,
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
    /// Where it was thrown out of a passage or off its way, from where it goes on through the
    /// void.
    pub adrift: Option<Position>,
    // How far the passage it is in throws, if it does, and when that passage shuts on it.
    pub(super) collapses: Option<u64>,
    pub(super) shut: Option<GameTime>,
    // What the crossing risked when it was entered.
    hazard: Option<Hazard>,
    pub(super) load: Region,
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
        let endless = passage
            .as_ref()
            .is_some_and(|passage| passage.seconds > LONGEST);
        // Nor does one that lets no one in, or all at once without end, make a line.
        let stuck = passage
            .as_ref()
            .and_then(|passage| passage.flow)
            .is_some_and(|flow| flow.at_once == 0 || flow.every == 0 || flow.every > LONGEST);
        // Nor does one open later than any date the world reaches.
        let never = passage
            .as_ref()
            .and_then(|passage| passage.open)
            .is_some_and(|open| {
                open.starts.seconds() > LONGEST || open.every.is_some_and(|every| every > LONGEST)
            });
        if one.region == other.region || endless || stuck || never {
            return Err(EntityError::NoWay(other.place));
        }
        match passage {
            Some(passage) => self.passages.insert(both(one, other), passage),
            None => self.passages.remove(&both(one, other)),
        };
        self.change_lines(one, other);
        self.shut_on_crossing(one, other);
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

    /// Sends what is at a gate through the passage to another system, or into the line at its
    /// entrance. Returns when it arrives, or is due to.
    pub fn send(
        &mut self,
        catalog: &Catalog,
        region: RegionId,
        traveller: Id<Entity>,
        to: Gate,
    ) -> Result<GameTime, EntityError> {
        let now = self.now;
        self.serve(catalog, now)?;
        let (passage, turn) = self.quote(catalog, region, traveller, to)?;
        let (_, place) = self.ready(region, traveller)?;
        let from = Gate { region, place };
        let held = self.waiting(from, to).any(|id| id == traveller);
        if held {
            return Ok(turn.after(passage.seconds));
        }
        self.leave_queue(traveller);
        if turn > now {
            let (here, _) = self.ready(region, traveller)?;
            let first = self.goes_first(catalog, here, traveller, from)?;
            self.line_up(from, to, traveller, first);
            return Ok(turn.after(passage.seconds));
        }
        if let Some(flow) = passage.flow {
            self.enter(from, to, flow, now);
        }
        let risk = (None, passage.hazard);
        self.depart(catalog, (from, to), traveller, (now, passage.seconds), risk)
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
        here.check_sound(traveller)?;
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
        (departs, lasting): (GameTime, u64),
        (means, hazard): (Option<String>, Option<Hazard>),
    ) -> Result<GameTime, EntityError> {
        let load = self
            .region_mut(from.region)
            .take(catalog, traveller, from.place, departs)?;
        let arrives = departs.after(lasting.min(LONGEST));
        // Only a passage throws out: nothing else is inside of anything.
        let passage = self.passage(from, to).filter(|_| means.is_none());
        let collapses = passage.and_then(|passage| passage.collapses);
        let voyage = Voyage {
            from,
            to,
            departs,
            arrives,
            back: false,
            adrift: None,
            collapses,
            shut: None,
            means,
            hazard,
            load,
        };
        self.voyages.insert(traveller, voyage);
        Ok(arrives)
    }

    /// Sends a traveller held at a shut door back the way it came; or, when the gate it left by
    /// has gone, to another one of that system, and without one through the void.
    pub fn turn_back(
        &mut self,
        catalog: &Catalog,
        traveller: Id<Entity>,
    ) -> Result<GameTime, EntityError> {
        let now = self.now;
        let voyage = self
            .voyages
            .get(&traveller)
            .ok_or(EntityError::UnknownEntity(traveller))?;
        if now < voyage.arrives {
            return Err(EntityError::Travelling(traveller));
        }
        if self.check_gate(voyage.from).is_err() {
            return self.go_elsewhere(catalog, traveller);
        }
        let voyage = self
            .voyages
            .get_mut(&traveller)
            .ok_or(EntityError::UnknownEntity(traveller))?;
        let mut lasting = voyage.arrives.seconds() - voyage.departs.seconds();
        // What was thrown out goes back the whole way through the void.
        if voyage.adrift.take().is_some() {
            let ways = (self.stars.get(&voyage.from.region)).zip(self.stars.get(&voyage.to.region));
            if let Some((&one, &other)) = ways {
                lasting = drifting(&voyage.load, catalog, traveller, distance(one, other));
            }
        }
        // One that would shut on it on the way back is not entered: it waits where it is.
        let passage = voyage
            .collapses
            .and(self.passages.get(&both(voyage.from, voyage.to)));
        let shut = passage.and_then(|passage| shuts(Some(passage), now));
        if shut.is_some_and(|shut| shut < now.after(lasting.min(LONGEST))) {
            return Err(EntityError::Shut(voyage.from.place));
        }
        std::mem::swap(&mut voyage.from, &mut voyage.to);
        voyage.departs = now;
        voyage.shut = None;
        voyage.arrives = now.after(lasting);
        voyage.back = !voyage.back;
        let (from, to, arrives) = (voyage.from, voyage.to, voyage.arrives);
        // What throws out does so on the way back too.
        self.shut_on_crossing(from, to);
        Ok(arrives)
    }

    // Lets something happen aboard a traveller between two systems.
    pub(super) fn aboard_of<T>(
        &mut self,
        traveller: Id<Entity>,
        live: impl FnOnce(&mut Region) -> Result<T, EntityError>,
    ) -> Result<T, EntityError> {
        let voyage = self.voyages.get_mut(&traveller);
        let voyage = voyage.ok_or(EntityError::UnknownEntity(traveller))?;
        let home = voyage.load.id();
        self.regions
            .entry(home)
            .or_insert_with(|| Region::new(home, self.now))
            .lend_count(&mut voyage.load);
        let found = live(&mut voyage.load);
        if let Some(home) = self.regions.get_mut(&home) {
            home.take_back_count(&voyage.load);
        }
        found
    }

    // Those between two systems live their day as the others do, cut off from the rest.
    pub(super) fn live_aboard(
        &mut self,
        catalog: &Catalog,
        now: GameTime,
        seed: u64,
    ) -> Result<(), EntityError> {
        let under_way: Vec<_> = self.voyages.keys().copied().collect();
        for traveller in under_way {
            self.aboard_of(traveller, |load| {
                load.beat_aboard(catalog, traveller, now, seed)
            })?;
        }
        Ok(())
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
            region.put_in(catalog, voyage.load, id, voyage.to.place)?;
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
        let passes = |access: &Access| carries(&tags, access);
        // A passage taken away since does not stop who was already in it.
        let through = self
            .passage(voyage.from, voyage.to)
            .filter(|_| voyage.means.is_none() && voyage.adrift.is_none());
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

// Whether who carries these tags may use what that access holds.
pub(super) fn carries(tags: &[EffectiveTag], access: &Access) -> bool {
    match access {
        Access::Closed => false,
        Access::Reserved(tag) => tags.iter().any(|found| found.tag == *tag),
    }
}

fn both(one: Gate, other: Gate) -> (Gate, Gate) {
    (one.min(other), one.max(other))
}

#[cfg(test)]
mod tests;
