//! How something moves: it pushes up to its speed, coasts, and brakes, turning round first
//! when its main thrust stops it sooner than what it has in front.

use serde::{Deserialize, Serialize};

use crate::catalog::Catalog;
use crate::catalog::records::{Handling, Property};
use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::trip::duration;
use crate::region::{EntityError, Region};

/// What a traveller moves with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Motion {
    /// Its cruising speed, in metres an hour.
    pub speed: u64,
    // In millimetres a second each second; at full speed at once without it.
    push: Option<u64>,
    // What its front thrusters stop it with, if it has any.
    front: Option<u64>,
    // The seconds it takes to turn round.
    turn: u64,
}

/// The parts of a way gone under thrust, in seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Phases {
    /// Pushing, from a standstill.
    pub up: u64,
    /// Turning round before braking, without thrust.
    pub turn: u64,
    /// Braking, to a standstill.
    pub down: u64,
    /// From departure to the last stop.
    pub moving: u64,
    // The same way at full speed throughout.
    cruise: u64,
}

impl Motion {
    /// The seconds over that distance, and how they are spent when there is thrust to speak of.
    pub(crate) fn plan(&self, metres: u64) -> (u64, Option<Phases>) {
        self.shape(metres, duration(metres, self.speed))
    }

    /// The same for a way that takes that long at full speed, as one bent and slowed by zones.
    pub(crate) fn plan_over(&self, cruise: u64) -> (u64, Option<Phases>) {
        let metres = u128::from(cruise) * u128::from(self.speed) / 3_600;
        self.shape(u64::try_from(metres).unwrap_or(u64::MAX), cruise)
    }

    fn shape(&self, metres: u64, cruise: u64) -> (u64, Option<Phases>) {
        // Already there: nothing to push for, nor to turn round from.
        let Some(push) = self.push.filter(|_| cruise > 0) else {
            return (cruise, None);
        };
        let turned = self.braking([metres, cruise], push, push, self.turn);
        let best = match self.front {
            Some(front) => {
                let straight = self.braking([metres, cruise], push, front, 0);
                if straight.moving <= turned.moving {
                    straight
                } else {
                    turned
                }
            }
            None => turned,
        };
        (best.moving, Some(best))
    }

    // Braking at `stop`, after `turn` seconds spent turning round as it coasts: they cost
    // nothing on a way long enough to coast that long.
    fn braking(&self, [metres, cruise]: [u64; 2], push: u64, stop: u64, turn: u64) -> Phases {
        let ramp = |speed: u64, thrust: u64| {
            let seconds = (u128::from(speed) * 1_000).div_ceil(u128::from(thrust) * 3_600);
            u64::try_from(seconds).unwrap_or(u64::MAX)
        };
        let (mut up, mut down) = (ramp(self.speed, push), ramp(self.speed, stop));
        let ramps = up.saturating_add(down) / 2;
        let mut moving = cruise.saturating_add(ramps);
        // Too short to push, turn round and brake: it stops pushing sooner, and coasts as long
        // as the turn takes.
        if cruise < ramps.saturating_add(turn) {
            let (push, stop) = (u128::from(push), u128::from(stop));
            let (both, apart) = (push + stop, push * stop);
            // Twice the way, in millimetres, is the peak speed times the seconds under way
            // plus the turn: a second-degree equation in the seconds under thrust.
            let way = (u128::from(metres) * 2_000)
                .saturating_mul(both)
                .div_ceil(apart);
            let turns = u128::from(turn);
            let square = turns.saturating_mul(turns).saturating_add(way);
            let thrusting = square.isqrt().saturating_sub(turns);
            let thrusting = u64::try_from(thrusting).unwrap_or(u64::MAX);
            let share = u128::from(thrusting) * stop / both;
            up = u64::try_from(share).expect("a share of the whole");
            down = thrusting - up;
            moving = thrusting.saturating_add(turn);
        }
        Phases {
            up,
            turn,
            down,
            moving,
            cruise,
        }
    }
}

impl Phases {
    /// How far along it is after that many seconds, as the thousandths of a second full speed
    /// would have taken.
    pub(crate) fn at_full_speed(&self, gone: u64) -> u64 {
        // In thousandths of a second, so that the ramps lose nothing to whole numbers.
        let fine = |seconds: u64| u128::from(seconds) * 1_000;
        let (up, down) = (fine(self.up), fine(self.down));
        let moving = fine(self.moving);
        let gone = fine(gone).min(moving);
        // Twice the way, so that the halves of the ramps stay whole.
        let whole = (2 * moving).saturating_sub(up + down);
        let done = if gone < up {
            gone.saturating_mul(gone) / up
        } else if gone + down <= moving {
            2 * gone - up
        } else {
            let left = moving - gone;
            whole.saturating_sub(left.saturating_mul(left) / down.max(1))
        };
        let full = u128::from(self.cruise) * 1_000;
        let along = done.min(whole).saturating_mul(full).checked_div(whole);
        let along = u64::try_from(along.unwrap_or(full));
        along.unwrap_or(u64::MAX)
    }

    // When it is as far as full speed would take it in that many seconds.
    pub(crate) fn seconds_at(&self, cruise: u64) -> u64 {
        let target = cruise.saturating_mul(1_000);
        let (mut low, mut high) = (0, self.moving);
        while low < high {
            let middle = low + (high - low) / 2;
            if self.at_full_speed(middle) < target {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        low
    }

    /// The seconds the same way would take at full speed.
    pub(crate) fn cruise(&self) -> u64 {
        self.cruise
    }
}

impl Region {
    pub(crate) fn motion(&self, catalog: &Catalog, id: Id<Entity>) -> Result<Motion, EntityError> {
        let rules = catalog.rules();
        let speed = rules.and_then(|rules| rules.speed_property_id);
        let handling = rules.map(|rules| rules.handling).unwrap_or_default();
        let motion = match speed {
            Some(speed) => self.motion_of(catalog, id, speed, handling)?,
            None => None,
        };
        motion.ok_or(EntityError::CannotTravel(id))
    }

    // None for who has no speed in that mode.
    pub(crate) fn motion_of(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        speed: Id<Property>,
        handling: Handling,
    ) -> Result<Option<Motion>, EntityError> {
        // In kilometres an hour, so its thousandths are metres an hour.
        let speed = self.thousandths(catalog, id, Some(speed))?;
        if speed == 0 {
            return Ok(None);
        }
        let number = |property| self.thousandths(catalog, id, property);
        let some = |value: u64| Some(value).filter(|&value| value > 0);
        Ok(Some(Motion {
            speed,
            push: some(number(handling.acceleration)?),
            front: some(number(handling.front_braking)?),
            turn: number(handling.turn)? / 1_000,
        }))
    }

    // What a number of an entity amounts to, in thousandths; zero for who does not carry it.
    pub(crate) fn thousandths(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        property: Option<Id<Property>>,
    ) -> Result<u64, EntityError> {
        match property.map(|property| self.resolve(catalog, id, property)) {
            Some(Ok(read)) => Ok(u64::try_from(read.value.thousandths()).unwrap_or(0)),
            Some(Err(EntityError::NotItsProperty(_))) | None => Ok(0),
            Some(Err(error)) => Err(error),
        }
    }

    /// How long that many metres of open space take in the quickest mode it has.
    pub(crate) fn quickest(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        metres: u64,
    ) -> Result<u64, EntityError> {
        let mut seconds = self.motion(catalog, id)?.plan(metres).0;
        for mode in catalog.rules().map_or(&[][..], |rules| &rules.modes) {
            if let Some(motion) = self.motion_of(catalog, id, mode.speed, mode.handling)? {
                seconds = seconds.min(motion.plan(metres).0);
            }
        }
        Ok(seconds)
    }
}

#[cfg(test)]
mod tests;
