//! Where each thing is in its system. A body turns around another, or stays beside it; anything
//! else is where what holds it is. Positions are worked out from the date and never stored.

use serde::{Deserialize, Serialize};

use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::{EntityError, Region};
use crate::time::GameTime;

mod sine;

/// How a body moves around another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Orbit {
    /// What it turns around.
    pub centre_id: Id<Entity>,
    /// How far from it, in metres.
    pub radius: u64,
    /// Seconds of game time for one turn. Zero stays where it is.
    pub period: u64,
    /// Where it was when the world was born, in 65 536ths of a turn.
    pub phase: u16,
}

/// A place in the plane of a system, in metres from what nothing holds.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Position {
    /// Towards the angle zero.
    pub x: i64,
    /// A quarter of a turn from it.
    pub y: i64,
}

// A turn is 2^32 of these, a quarter is split into 1 024 steps of 2^20.
const QUARTER_TURN: u32 = 1 << 30;
const STEP_BITS: u32 = 20;
const ONE: i128 = 1 << 30;

impl Region {
    /// The orbit of an entity, if it has one.
    pub fn orbit(&self, id: Id<Entity>) -> Option<&Orbit> {
        self.orbits.get(&id)
    }

    /// Puts an entity on an orbit, or takes it off.
    pub fn set_orbit(&mut self, id: Id<Entity>, orbit: Option<Orbit>) -> Result<(), EntityError> {
        self.entity(id)?;
        self.check_still(id)?;
        match orbit {
            Some(orbit) => {
                self.check_anchor(id, orbit.centre_id)?;
                self.orbits.insert(id, orbit);
            }
            None => {
                // Its position is counted from where it is again: that must not come back to it.
                if let Some(place) = self.entity(id)?.located_in_id {
                    self.check_anchor(id, place)?;
                }
                self.orbits.remove(&id);
            }
        }
        // Moved by hand, it is no longer where it stopped.
        if let Some(damage) = self.damaged.get_mut(&id) {
            damage.adrift = None;
        }
        self.saved = false;
        Ok(())
    }

    /// Where an entity is at a date.
    pub fn position(&self, id: Id<Entity>, at: GameTime) -> Result<Position, EntityError> {
        let mut position = Position::default();
        let mut next = Some(id);
        while let Some(current) = next {
            // Under way, its own trip says where it is; once due, it is where it was going.
            if let Some(trip) = self.trips.get(&current).filter(|trip| at < trip.arrives) {
                let at = trip.position(at);
                position.x = position.x.saturating_add(at.x);
                position.y = position.y.saturating_add(at.y);
                break;
            }
            // Broken down in open space, it stays there.
            if let Some(stopped) = self.damaged.get(&current).and_then(|damage| damage.adrift) {
                position.x = position.x.saturating_add(stopped.x);
                position.y = position.y.saturating_add(stopped.y);
                break;
            }
            if let Some(orbit) = self.orbits.get(&current) {
                let offset = offset(orbit, at);
                position.x = position.x.saturating_add(offset.x);
                position.y = position.y.saturating_add(offset.y);
            }
            next = self.anchor(self.entity(current)?);
        }
        Ok(position)
    }

    // What an entity's position is counted from, now or once it has arrived: where it is going,
    // what it turns around, else what holds it.
    pub(in crate::region) fn anchor(&self, entity: &Entity) -> Option<Id<Entity>> {
        if let Some(trip) = self.trips.get(&entity.id) {
            return Some(trip.to_id);
        }
        let orbit = self.orbits.get(&entity.id);
        orbit.map_or(entity.located_in_id, |orbit| Some(orbit.centre_id))
    }

    // Refuses an anchor that is unknown, or whose own position is counted from the entity.
    pub(in crate::region) fn check_anchor(
        &self,
        id: Id<Entity>,
        anchor: Id<Entity>,
    ) -> Result<(), EntityError> {
        if self.entity(anchor)?.ended_at.is_some() {
            return Err(EntityError::Ended(anchor));
        }
        let mut next = Some(anchor);
        while let Some(current) = next {
            if current == id {
                return Err(EntityError::InsideItself(id));
            }
            next = self.anchor(self.entity(current)?);
        }
        Ok(())
    }
}

pub(in crate::region) fn offset(orbit: &Orbit, at: GameTime) -> Position {
    let mut angle = u32::from(orbit.phase) << 16;
    if let Some(into) = at.seconds().checked_rem(orbit.period) {
        let turned = (u128::from(into) << 32) / u128::from(orbit.period);
        // Less than a whole turn, as `into` is less than the period.
        let turned = u32::try_from(turned).expect("less than a turn");
        angle = angle.wrapping_add(turned);
    }
    let along = |sine: i64| {
        let metres = i128::from(orbit.radius) * i128::from(sine) / ONE;
        i64::try_from(metres).unwrap_or(if sine < 0 { i64::MIN } else { i64::MAX })
    };
    Position {
        x: along(sine(angle.wrapping_add(QUARTER_TURN))),
        y: along(sine(angle)),
    }
}

// The sine of an angle, in 2^30ths, read on the straight line between two steps of the table:
// at most 0.3 millionth inside the circle, 44 km at 150 million.
pub(in crate::region) fn sine(angle: u32) -> i64 {
    let into = angle % QUARTER_TURN;
    // The second and fourth quarters read the table backwards.
    let into = match angle / QUARTER_TURN {
        1 | 3 => QUARTER_TURN - into,
        _ => into,
    };
    let step = usize::try_from(into >> STEP_BITS).expect("at most 1 024");
    let rest = i64::from(into % (1 << STEP_BITS));
    let low = sine::QUARTER[step];
    let high = sine::QUARTER.get(step + 1).copied().unwrap_or(low);
    let value = low + (((high - low) * rest) >> STEP_BITS);
    if angle / QUARTER_TURN < 2 {
        value
    } else {
        -value
    }
}

#[cfg(test)]
mod tests;
