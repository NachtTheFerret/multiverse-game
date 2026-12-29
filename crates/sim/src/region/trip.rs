//! Trips: what has left a place is nowhere until it arrives. Whatever is aboard comes along,
//! as it stays where it is inside the traveller.

use serde::{Deserialize, Serialize};

use super::motion::{Motion, Phases};
use super::path::{Leg, Met, distance};
use super::{EntityError, Position, Region, Within};
use crate::catalog::Catalog;
use crate::id::Id;
use crate::region::entity::Entity;
use crate::time::GameTime;

// No trip is aimed past this many seconds, some thirty million years.
pub(super) const LONGEST: u64 = 1 << 50;

/// A trip under way. It is forgotten on arrival. One whose date has passed waits at a door
/// that was shut on the way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trip {
    /// The place it left, if it was in one; after turning back, the door it turned from.
    pub from_id: Option<Id<Entity>>,
    /// Whether it flies through space, and so through the zones: a way of its own length or
    /// time does not.
    pub space: bool,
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
    /// The points it goes through where zones curve or slow its way; a straight line without.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub legs: Vec<Leg>,
    /// How it pushes and brakes, when it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phases: Option<Phases>,
}

impl Trip {
    // Along its legs when it has them, at a steady pace between two points.
    pub(super) fn position(&self, at: GameTime) -> Position {
        let mut gone = at.seconds().saturating_sub(self.departs.seconds());
        let mut whole_way = self.arrives.seconds() - self.departs.seconds();
        // The legs are written at full speed: what pushes and brakes is behind that.
        // Counted in thousandths of a second, so that it does not move by leaps.
        let mut scale = 1;
        if let Some(phases) = self.phases {
            scale = 1_000;
            gone = phases.at_full_speed(gone);
            whole_way = phases.cruise().saturating_mul(scale);
        }
        let mut last = Leg {
            after: 0,
            at: self.from,
        };
        let end = Leg {
            after: whole_way / scale,
            at: self.toward,
        };
        let next = self.legs.iter().copied().find(|leg| {
            let ahead = leg.after.saturating_mul(scale) > gone;
            if !ahead {
                last = *leg;
            }
            ahead
        });
        let next = next.unwrap_or(end);
        let after = |leg: Leg| leg.after.saturating_mul(scale);
        let (next_after, last_after) = (after(next), after(last));
        let whole = i128::from(next_after.saturating_sub(last_after));
        let part = i128::from(gone.saturating_sub(last_after)).min(whole);
        let along = |from: i64, to: i64| {
            let gap = i128::from(to) - i128::from(from);
            let done = (gap * part).checked_div(whole).unwrap_or(gap);
            i64::try_from(i128::from(from) + done).expect("between two positions")
        };
        Position {
            x: along(last.at.x, next.at.x),
            y: along(last.at.y, next.at.y),
        }
    }
}

impl Region {
    /// The trip an entity is on, if it is on one.
    pub fn trip(&self, id: Id<Entity>) -> Option<&Trip> {
        self.trips.get(&id)
    }

    /// Sends an entity to a place, from `now`, at its own speed. It goes round the zones whose
    /// risk is past what is accepted. Returns when it arrives.
    pub fn set_out(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        to: Id<Entity>,
        now: GameTime,
    ) -> Result<GameTime, EntityError> {
        self.depart(catalog, id, to, now, false)
    }

    /// The same, ordered to cross whatever can be crossed, at its own risk.
    pub fn set_out_across(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        to: Id<Entity>,
        now: GameTime,
    ) -> Result<GameTime, EntityError> {
        self.depart(catalog, id, to, now, true)
    }

    fn depart(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        to: Id<Entity>,
        now: GameTime,
        cross: bool,
    ) -> Result<GameTime, EntityError> {
        let entity = self.entity(id)?;
        if entity.ended_at.is_some() {
            return Err(EntityError::Ended(id));
        }
        let located = entity.located_in_id;
        let trip = self.trips.get(&id).cloned();
        if trip.as_ref().is_some_and(|trip| now < trip.arrives) {
            return Err(EntityError::Travelling(id));
        }
        // What waits at a shut door only turns back, by the way it came. Turning round a second
        // time is setting out again: the way is asked.
        let (from_id, back) = match &trip {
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
        let space = way.seconds.is_none() && way.metres.is_none();
        let mut legs = Vec::new();
        let mut phases = None;
        let lasting = match way.seconds {
            Some(seconds) => seconds,
            None => {
                let motion = self.motion(catalog, id)?;
                match way.metres {
                    Some(metres) => {
                        let (seconds, under) = motion.plan(metres);
                        phases = under;
                        seconds
                    }
                    None => {
                        let met = self.met(catalog, id, cross)?;
                        let seconds = self.lasting(&met, from, to, motion, now)?;
                        let toward = self.position(to, now.after(seconds))?;
                        if met.is_empty() {
                            phases = motion.plan(distance(from, toward)).1;
                        } else {
                            let path = self.path(&met, [from, toward], motion.speed, now)?;
                            let path = path.ok_or(EntityError::NoWay(id))?;
                            phases = motion.plan_over(path.seconds).1;
                            legs = path.legs;
                        }
                        seconds
                    }
                }
            }
        };
        let arrives = now.after(lasting.min(LONGEST));
        let trip = Trip {
            from_id,
            space,
            back,
            to_id: to,
            departs: now,
            arrives,
            from,
            toward: self.position(to, arrives)?,
            legs,
            phases,
        };
        self.orbits.remove(&id);
        self.entity_mut(id)?.located_in_id = None;
        self.trips.insert(id, trip);
        self.saved = false;
        Ok(arrives)
    }

    // In kilometres an hour, so its thousandths are metres an hour.
    pub(crate) fn speed(&self, catalog: &Catalog, id: Id<Entity>) -> Result<u64, EntityError> {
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
        met: &[Met],
        from: Position,
        to: Id<Entity>,
        motion: Motion,
        now: GameTime,
    ) -> Result<u64, EntityError> {
        let speed = motion.speed;
        let reached = |seconds: u64| {
            let toward = self.position(to, now.after(seconds))?;
            let straight = distance(from, toward);
            if met.is_empty() {
                return Ok(motion.plan(straight).0 <= seconds);
            }
            let Some(path) = self.path(met, [from, toward], speed, now)? else {
                return Ok(false);
            };
            // There early, it waits for its destination: no zone may come over it meanwhile.
            // Pushing and braking come on top of the way round, as they do of a straight one.
            let there = motion.plan_over(path.seconds).0;
            let wait = [now.after(there.min(seconds)), now.after(seconds)];
            Ok::<_, EntityError>(there <= seconds && self.rests(met, toward, wait)?)
        };
        // Already there, as between two places of one planet: however it moves since.
        if reached(0)? {
            return Ok(0);
        }
        // Doubled from the straight line of the day, and no farther than sixty-four times it:
        // past that, nothing gets through, and looking longer costs too much.
        let straight = motion
            .plan(distance(from, self.position(to, now)?))
            .0
            .max(1);
        let limit = straight.saturating_mul(1 << 6).min(LONGEST);
        let mut high = straight.min(limit);
        let mut found = reached(high)?;
        while !found && high < limit {
            high = high.saturating_mul(2).min(limit);
            found = reached(high)?;
        }
        if !found {
            return Err(EntityError::NoWay(to));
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
        let Some(trip) = self.trips.get(&id).cloned() else {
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
pub(crate) fn duration(metres: u64, speed: u64) -> u64 {
    let seconds = (u128::from(metres) * 3_600).div_ceil(u128::from(speed));
    u64::try_from(seconds).unwrap_or(u64::MAX)
}
