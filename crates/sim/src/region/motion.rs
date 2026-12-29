//! How something moves: it pushes up to its speed, coasts, and brakes, turning round first
//! when its main thrust stops it sooner than what it has in front.

use serde::{Deserialize, Serialize};

use super::trip::duration;
use super::{EntityError, Region};
use crate::catalog::Catalog;
use crate::catalog::records::Property;
use crate::id::Id;
use crate::region::entity::Entity;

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
    /// Turning round before braking.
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
        let Some(push) = self.push else {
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

    // Braking at `stop`, after `turn` seconds spent turning round.
    fn braking(&self, [metres, cruise]: [u64; 2], push: u64, stop: u64, turn: u64) -> Phases {
        let ramp = |thrust: u64| {
            let seconds = (u128::from(self.speed) * 1_000).div_ceil(u128::from(thrust) * 3_600);
            u64::try_from(seconds).unwrap_or(u64::MAX)
        };
        let (mut up, mut down) = (ramp(push), ramp(stop));
        let ramps = up.saturating_add(down) / 2;
        let mut under_thrust = cruise.saturating_add(ramps);
        // Too short to reach full speed: it brakes as soon as it has pushed enough.
        if cruise < ramps {
            let (push, stop) = (u128::from(push), u128::from(stop));
            let square = (u128::from(metres) * 2_000)
                .saturating_mul(push + stop)
                .div_ceil(push * stop);
            under_thrust = u64::try_from(square.isqrt()).unwrap_or(u64::MAX);
            let share = u128::from(under_thrust) * stop / (push + stop);
            up = u64::try_from(share).expect("a share of the whole");
            down = under_thrust - up;
        }
        Phases {
            up,
            turn,
            down,
            moving: under_thrust.saturating_add(turn),
            cruise,
        }
    }
}

impl Phases {
    /// How far along it is after that many seconds, as the seconds full speed would have taken.
    pub(crate) fn at_full_speed(&self, gone: u64) -> u64 {
        let (up, down) = (u128::from(self.up), u128::from(self.down));
        let (turn, moving) = (u128::from(self.turn), u128::from(self.moving));
        let gone = u128::from(gone).min(moving);
        // Twice the way, so that the halves of the ramps stay whole.
        let whole = (2 * (moving - turn)).saturating_sub(up + down);
        let done = if gone < up {
            gone * gone / up
        } else if gone + down + turn <= moving {
            2 * gone - up
        } else if gone + down <= moving {
            (2 * (moving - down - turn)).saturating_sub(up)
        } else {
            let left = moving - gone;
            whole.saturating_sub(left * left / down.max(1))
        };
        let along = done
            .min(whole)
            .saturating_mul(u128::from(self.cruise))
            .checked_div(whole);
        along
            .and_then(|along| u64::try_from(along).ok())
            .unwrap_or(self.cruise)
    }

    /// The seconds the same way would take at full speed.
    pub(crate) fn cruise(&self) -> u64 {
        self.cruise
    }
}

impl Region {
    pub(crate) fn motion(&self, catalog: &Catalog, id: Id<Entity>) -> Result<Motion, EntityError> {
        let speed = self.speed(catalog, id)?;
        let handling = catalog.rules().map(|rules| rules.handling);
        let handling = handling.unwrap_or_default();
        let number = |property: Option<Id<Property>>| match property
            .map(|property| self.resolve(catalog, id, property))
        {
            Some(Ok(read)) => Ok(u64::try_from(read.value.thousandths()).unwrap_or(0)),
            Some(Err(EntityError::NotItsProperty(_))) | None => Ok(0),
            Some(Err(error)) => Err(error),
        };
        let some = |value: u64| Some(value).filter(|&value| value > 0);
        Ok(Motion {
            speed,
            push: some(number(handling.acceleration)?),
            front: some(number(handling.front_braking)?),
            turn: number(handling.turn)? / 1_000,
        })
    }
}

#[cfg(test)]
mod tests;
