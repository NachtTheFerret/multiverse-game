//! What can arrive in a world, or leave it, after its birth. A refused change changes nothing.

use thiserror::Error;

use super::{Event, World};
use crate::economy::Property;
use crate::ledger::Quantity;
use crate::matter::crew::Machine;
use crate::matter::setup::{Extractor, Factory, SetupError, ShipSetup};
use crate::matter::trip::Point;
use crate::matter::{PlaceId, Plan, ShipId};
use crate::people::PersonId;
use crate::people::setup::{Workplace, check_team};

/// Why an arrival or a departure was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum ChangeError {
    /// No place has that rank.
    #[error("there is no such place")]
    UnknownPlace,
    /// Nobody of that rank is there.
    #[error("there is no such inhabitant")]
    UnknownPerson,
    /// No machine of that rank is there.
    #[error("there is no such machine")]
    UnknownMachine,
    /// No ship of that rank is there.
    #[error("there is no such ship")]
    UnknownShip,
    /// Every bed of the place is taken.
    #[error("there is no free bed in this place")]
    NoBed,
    /// The machine or ship itself is refused.
    #[error(transparent)]
    Refused(#[from] SetupError),
}

/// The posts a new machine comes with.
#[derive(Debug, Clone, Copy)]
pub struct Team {
    /// Where the machine stands inside its place.
    pub at: Point,
    /// Workers it needs at once.
    pub crew: u32,
}

impl World {
    /// Someone new moves into a place and decides at once what to do.
    pub fn add_inhabitant(&mut self, place: PlaceId) -> Result<PersonId, ChangeError> {
        if place.index() >= self.matter.places().count() {
            return Err(ChangeError::UnknownPlace);
        }
        let id = self
            .people
            .arrive(place, &mut self.randomness, self.now)
            .ok_or(ChangeError::NoBed)?;
        if let Some(economy) = &mut self.economy {
            economy.welcome(id, place, &mut self.matter);
        }
        self.queue.schedule(self.now, Event::Person(id));
        Ok(id)
    }

    /// Someone leaves: their bed and post are free again.
    pub fn remove_inhabitant(&mut self, person: PersonId) -> Result<(), ChangeError> {
        if !self.people.leave(person, &mut self.matter, self.now) {
            return Err(ChangeError::UnknownPerson);
        }
        if let Some(economy) = &mut self.economy {
            let heirs: Vec<PersonId> = self.people.ids().collect();
            economy.farewell(person, &mut self.matter, &heirs, &mut self.randomness);
        }
        Ok(())
    }

    /// Builds an extractor. With a team, it only runs once the team is hired.
    pub fn add_extractor(
        &mut self,
        extractor: Extractor,
        team: Option<Team>,
    ) -> Result<Machine, ChangeError> {
        let crew = checked(team)?;
        let mut plan = Plan::new(self.now);
        let machine = self.matter.add_extractor(extractor, crew, &mut plan)?;
        self.open(machine, team);
        self.found(Property::Machine(machine));
        self.settle(plan);
        Ok(machine)
    }

    /// Builds a factory. With a team, it only runs once the team is hired.
    pub fn add_factory(
        &mut self,
        factory: Factory,
        team: Option<Team>,
    ) -> Result<Machine, ChangeError> {
        let crew = checked(team)?;
        let mut plan = Plan::new(self.now);
        let machine = self.matter.add_factory(factory, crew, &mut plan)?;
        self.open(machine, team);
        self.found(Property::Machine(machine));
        self.settle(plan);
        Ok(machine)
    }

    // In a world with an economy, what is built belongs to a new company.
    fn found(&mut self, property: Property) {
        if let Some(economy) = &mut self.economy {
            let everyone: Vec<PersonId> = self.people.ids().collect();
            economy.found(property, &mut self.matter, &everyone, &mut self.randomness);
        }
    }

    fn close_firm(&mut self, property: Property) {
        if let Some(economy) = &mut self.economy {
            economy.close(property, &mut self.matter);
        }
    }

    fn open(&mut self, machine: Machine, team: Option<Team>) {
        if let Some(Team { at, crew }) = team {
            self.people.open_posts(Workplace { machine, at, crew });
        }
    }

    /// Makes an extractor take more or less each cycle: a mine that floods, or a new seam.
    pub fn change_yield(
        &mut self,
        machine: Machine,
        per_cycle: Quantity,
    ) -> Result<(), ChangeError> {
        let found = self.matter.set_yield(machine, per_cycle);
        found.then_some(()).ok_or(ChangeError::UnknownMachine)
    }

    /// Takes a machine away. What it has started still ends.
    pub fn remove_machine(&mut self, machine: Machine) -> Result<(), ChangeError> {
        if !self.matter.has_machine(machine) {
            return Err(ChangeError::UnknownMachine);
        }
        self.people.close_posts(machine, &mut self.matter);
        self.matter.close(machine, self.now);
        self.close_firm(Property::Machine(machine));
        Ok(())
    }

    /// Puts a new ship at the quay where it loads.
    pub fn add_ship(&mut self, ship: ShipSetup) -> Result<ShipId, ChangeError> {
        let mut plan = Plan::new(self.now);
        let id = self.matter.add_ship(ship, &mut plan)?;
        self.found(Property::Ship(id));
        self.settle(plan);
        Ok(id)
    }

    /// Takes a ship away, at once if it is at a quay, else once it has delivered.
    pub fn remove_ship(&mut self, ship: ShipId) -> Result<(), ChangeError> {
        if !self.matter.remove_ship(ship, self.now) {
            return Err(ChangeError::UnknownShip);
        }
        self.close_firm(Property::Ship(ship));
        Ok(())
    }
}

// The size of the team, 0 without one.
fn checked(team: Option<Team>) -> Result<u32, ChangeError> {
    match team {
        Some(team) => {
            check_team(team.at, team.crew)?;
            Ok(team.crew)
        }
        None => Ok(0),
    }
}

#[cfg(test)]
mod tests;
