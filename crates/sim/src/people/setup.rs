//! What the inhabitants of a new world start with, checked before anything uses it.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ledger::GoodId;
use crate::matter::PlaceId;
use crate::matter::crew::Machine;
use crate::matter::setup::{Setup, SetupError};
use crate::matter::trip::Point;

/// Teams a machine hires, one after the other, to run all day.
pub const SHIFTS: u32 = 3;

// Buildings stay close enough to the centre of their place for a walk to fit between two shifts.
const FARTHEST: i64 = 10_000;
const MOST_PEOPLE: u32 = 1_000_000;

/// A building where inhabitants sleep.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Home {
    /// The place where it stands.
    pub place: PlaceId,
    /// Where it stands inside that place.
    pub at: Point,
    /// How many inhabitants it can house.
    pub beds: u32,
}

/// The posts of a machine.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Workplace {
    /// The machine worked at.
    pub machine: Machine,
    /// Where it stands inside its place.
    pub at: Point,
    /// Workers it needs at once. It hires that many for each shift.
    pub crew: u32,
}

/// The inhabitants of a new world.
#[derive(Debug, Clone)]
pub struct Population {
    /// How many are born.
    pub inhabitants: u32,
    /// What they drink.
    pub water: GoodId,
    /// What they eat.
    pub food: GoodId,
    /// Where they sleep.
    pub homes: Vec<Home>,
    /// Where they work.
    pub workplaces: Vec<Workplace>,
}

/// Why a population was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PopulationError {
    /// The matter of the world was refused.
    #[error(transparent)]
    Matter(#[from] SetupError),
    /// Something points to a good, place or machine that is not there.
    #[error("{0} points to something that does not exist")]
    Unknown(&'static str),
    /// A number is zero or too large.
    #[error("{0} has a number out of bounds")]
    OutOfBounds(&'static str),
    /// Somebody would have nowhere to sleep.
    #[error("there are fewer beds than inhabitants")]
    NotEnoughBeds,
    /// A machine was given two teams.
    #[error("a machine is given posts twice")]
    TwoTeams,
}

impl Population {
    /// Refuses a population that does not fit the world it is born in.
    pub fn check(&self, setup: &Setup) -> Result<(), PopulationError> {
        setup.check()?;
        if self.inhabitants > MOST_PEOPLE {
            return Err(PopulationError::OutOfBounds("the number of inhabitants"));
        }
        let goods = setup.goods.len();
        if self.water.index() >= goods || self.food.index() >= goods {
            return Err(PopulationError::Unknown("what inhabitants consume"));
        }
        let near = |at: Point| {
            let close = |value: i64| (-FARTHEST..=FARTHEST).contains(&value);
            close(at.x) && close(at.y)
        };
        let mut beds: u64 = 0;
        for home in &self.homes {
            if home.place.index() >= setup.places.len() {
                return Err(PopulationError::Unknown("a home"));
            }
            if !near(home.at) || home.beds > MOST_PEOPLE {
                return Err(PopulationError::OutOfBounds("a home"));
            }
            beds += u64::from(home.beds);
        }
        if beds > u64::from(MOST_PEOPLE) {
            return Err(PopulationError::OutOfBounds("the number of beds"));
        }
        if beds < u64::from(self.inhabitants) {
            return Err(PopulationError::NotEnoughBeds);
        }
        for (number, workplace) in self.workplaces.iter().enumerate() {
            let found = match workplace.machine {
                Machine::Extractor(rank) => rank < setup.extractors.len(),
                Machine::Factory(rank) => rank < setup.factories.len(),
            };
            if !found {
                return Err(PopulationError::Unknown("a workplace"));
            }
            if !near(workplace.at) || !(1..=MOST_PEOPLE).contains(&workplace.crew) {
                return Err(PopulationError::OutOfBounds("a workplace"));
            }
            let mut before = self.workplaces[..number].iter();
            if before.any(|other| other.machine == workplace.machine) {
                return Err(PopulationError::TwoTeams);
            }
        }
        Ok(())
    }

    pub(crate) fn teams(&self) -> Vec<(Machine, u32)> {
        self.workplaces
            .iter()
            .map(|workplace| (workplace.machine, workplace.crew))
            .collect()
    }
}

#[cfg(test)]
mod tests;
