//! Trips: what has left a place is nowhere until it arrives. Whatever is aboard comes along,
//! as it stays where it is inside the traveller.

use serde::{Deserialize, Serialize};

use super::{EntityError, Position, Region, Within};
use crate::catalog::Catalog;
use crate::id::Id;
use crate::region::entity::Entity;
use crate::time::GameTime;

// No trip is aimed past this many seconds, some thirty million years.
const LONGEST: u64 = 1 << 50;

/// A trip under way. It is forgotten on arrival. One whose date has passed waits at a door
/// that was shut on the way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trip {
    /// The place it left, if it was in one; after turning back, the door it turned from.
    pub from_id: Option<Id<Entity>>,
    /// Whether it is going back the way it came, which then lets it through whatever it says.
    pub back: bool,
    /// Where the traveller is going.
    pub to_id: Id<Entity>,
    /// When it left.
    pub departs: GameTime,
    /// When it gets there.
    pub arrives: GameTime,
    /// Where it left from.
    pub from: Position,
    /// Where the destination will be when it arrives.
    pub toward: Position,
}

impl Trip {
    // In a straight line at a steady speed.
    pub(super) fn position(&self, at: GameTime) -> Position {
        let whole = i128::from(self.arrives.seconds() - self.departs.seconds());
        let gone = i128::from(at.seconds().saturating_sub(self.departs.seconds())).min(whole);
        let along = |from: i64, to: i64| {
            let gap = i128::from(to) - i128::from(from);
            let part = (gap * gone).checked_div(whole).unwrap_or(gap);
            i64::try_from(i128::from(from) + part).expect("between two positions")
        };
        Position {
            x: along(self.from.x, self.toward.x),
            y: along(self.from.y, self.toward.y),
        }
    }
}

impl Region {
    /// The trip an entity is on, if it is on one.
    pub fn trip(&self, id: Id<Entity>) -> Option<&Trip> {
        self.trips.get(&id)
    }

    /// Sends an entity to a place, from `now`, at its own speed. Returns when it arrives.
    pub fn set_out(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        to: Id<Entity>,
        now: GameTime,
    ) -> Result<GameTime, EntityError> {
        let entity = self.entity(id)?;
        if entity.ended_at.is_some() {
            return Err(EntityError::Ended(id));
        }
        let located = entity.located_in_id;
        let trip = self.trips.get(&id).copied();
        if trip.is_some_and(|trip| now < trip.arrives) {
            return Err(EntityError::Travelling(id));
        }
        // What waits at a shut door only turns back, by the way it came. Turning round a second
        // time is setting out again: the way is asked.
        let (from_id, back) = match trip {
            Some(trip) if trip.from_id != Some(to) => return Err(EntityError::Travelling(id)),
            Some(trip) => (Some(trip.to_id), !trip.back),
            None if located == Some(to) => return Err(EntityError::AlreadyThere(id)),
            None => (located, false),
        };
        let way = from_id.and_then(|from| self.way(from, to)).copied();
        self.check_within(Within::Location, id, Some(to))?;
        self.check_anchor(id, to)?;
        // The door it waits at lets it out: it was never inside.
        if let Some(shut) = self.barred(catalog, id, from_id, to, trip.is_none(), !back)? {
            return Err(EntityError::Shut(shut));
        }
        let from = self.position(id, now)?;
        let way = way.unwrap_or_default();
        let lasting = match way.seconds {
            Some(seconds) => seconds,
            None => {
                let speed = self.speed(catalog, id)?;
                match way.metres {
                    Some(metres) => duration(metres, speed),
                    None => self.lasting(from, to, speed, now)?,
                }
            }
        };
        let arrives = now.after(lasting.min(LONGEST));
        let trip = Trip {
            from_id,
            back,
            to_id: to,
            departs: now,
            arrives,
            from,
            toward: self.position(to, arrives)?,
        };
        self.orbits.remove(&id);
        self.entity_mut(id)?.located_in_id = None;
        self.trips.insert(id, trip);
        self.saved = false;
        Ok(arrives)
    }

    // In kilometres an hour, so its thousandths are metres an hour.
    fn speed(&self, catalog: &Catalog, id: Id<Entity>) -> Result<u64, EntityError> {
        let speed = catalog.rules().and_then(|rules| rules.speed_property_id);
        let speed = match speed.map(|speed| self.resolve(catalog, id, speed)) {
            Some(Ok(read)) => u64::try_from(read.value.thousandths()).unwrap_or(0),
            Some(Err(EntityError::NotItsProperty(_))) | None => 0,
            Some(Err(error)) => return Err(error),
        };
        if speed == 0 {
            return Err(EntityError::CannotTravel(id));
        }
        Ok(speed)
    }

    // The destination moves on while one is on the way: the first second by which a straight
    // line at that speed reaches where it then is (the first one, for a slower destination), found
    // by doubling, then halving.
    fn lasting(
        &self,
        from: Position,
        to: Id<Entity>,
        speed: u64,
        now: GameTime,
    ) -> Result<u64, EntityError> {
        let reached = |seconds: u64| {
            let metres = distance(from, self.position(to, now.after(seconds))?);
            Ok::<_, EntityError>(duration(metres, speed) <= seconds)
        };
        let mut high = 1;
        while high < LONGEST && !reached(high)? {
            high *= 2;
        }
        let mut low = 0;
        while low < high {
            let middle = low + (high - low) / 2;
            if reached(middle)? {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        Ok(high)
    }

    // Ends the trips due by that date, the first to arrive first.
    pub(super) fn arrive_until(
        &mut self,
        catalog: &Catalog,
        now: GameTime,
    ) -> Result<(), EntityError> {
        let due = self.trips.iter().filter(|(_, trip)| trip.arrives <= now);
        let mut due: Vec<_> = due.map(|(&id, trip)| (trip.arrives, id)).collect();
        due.sort_unstable();
        for (_, id) in due {
            self.arrive(catalog, id)?;
        }
        Ok(())
    }

    // Shut since it left, the door keeps it waiting: the next beat tries again.
    fn arrive(&mut self, catalog: &Catalog, id: Id<Entity>) -> Result<(), EntityError> {
        let Some(&trip) = self.trips.get(&id) else {
            return Ok(());
        };
        if self
            .barred(catalog, id, trip.from_id, trip.to_id, false, !trip.back)?
            .is_some()
        {
            return Ok(());
        }
        self.trips.remove(&id);
        self.entity_mut(id)?.located_in_id = Some(trip.to_id);
        self.saved = false;
        Ok(())
    }

    // What is under way can neither be moved by hand nor set out again.
    pub(super) fn check_still(&self, id: Id<Entity>) -> Result<(), EntityError> {
        if self.trips.contains_key(&id) {
            return Err(EntityError::Travelling(id));
        }
        Ok(())
    }
}

// In whole seconds, the started one counted.
fn duration(metres: u64, speed: u64) -> u64 {
    let seconds = (u128::from(metres) * 3_600).div_ceil(u128::from(speed));
    u64::try_from(seconds).unwrap_or(u64::MAX)
}

// In a straight line, in whole metres.
fn distance(from: Position, to: Position) -> u64 {
    let square = |from: i64, to: i64| u128::from(from.abs_diff(to)).pow(2);
    let sum = square(from.x, to.x).saturating_add(square(from.y, to.y));
    u64::try_from(sum.isqrt()).unwrap_or(u64::MAX)
}
