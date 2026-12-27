//! Wear: an owned machine or ship uses up a part from time to time, and slows down without one.

use serde::{Deserialize, Serialize};

use super::crew::Machine;
use super::{Matter, ShipId};
use crate::ledger::{AccountId, GoodId, Movement, Quantity, Sink};
use crate::time::SECONDS_PER_DAY;

// How many times longer everything takes without the part that is due.
const WORN: u64 = 2;

/// What wears out in a world with an economy, and how fast.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Upkeep {
    /// The good used up.
    pub part: GoodId,
    /// Days of work of a machine for one part.
    pub machine_days: u64,
    /// Trips of a ship for one part.
    pub ship_trips: u64,
}

impl Matter {
    pub(crate) fn wear_out(&mut self, upkeep: Upkeep) {
        self.owned.upkeep = Some(upkeep);
    }

    pub(crate) fn upkeep(&self) -> Option<Upkeep> {
        self.owned.upkeep
    }

    // How many times longer a run takes: a worn machine first uses up a part of its store, and
    // without one it goes half as fast.
    pub(super) fn maintain_machine(&mut self, machine: Machine) -> u64 {
        let Some(upkeep) = self.owned.upkeep else {
            return 1;
        };
        if !self.owned.machines.contains_key(&machine) {
            return 1;
        }
        let due = self
            .runs_per_day(machine)
            .saturating_mul(upkeep.machine_days);
        if self.owned.runs.get(&machine).copied().unwrap_or(0) >= due {
            if !self.use_part(self.store_of(machine), upkeep.part) {
                return WORN;
            }
            self.owned.runs.remove(&machine);
        }
        1
    }

    // The same for a ship, from its hold.
    pub(super) fn maintain_ship(&mut self, ship: ShipId) -> u64 {
        let Some(upkeep) = self.owned.upkeep else {
            return 1;
        };
        if self.is_worn(ship) {
            if !self.use_part(self.ships[ship.index()].hold(), upkeep.part) {
                return WORN;
            }
            self.owned.trips.remove(&ship);
        }
        1
    }

    // Whether a machine stands still for lack of an input, or of anything left to dig: nothing
    // is worth a wage then.
    pub(crate) fn is_starved(&self, machine: Machine) -> bool {
        let rank = match machine {
            Machine::Factory(rank) => rank,
            Machine::Extractor(rank) => {
                let deposit = self.extractors[rank].deposit;
                return self.deposits[deposit].left.units() == 0;
            }
        };
        let store = self.store_of(machine);
        let recipe = &self.recipes[self.factories[rank].recipe];
        let mut inputs = recipe.inputs.iter();
        !self.busy.contains(&rank)
            && inputs.any(|&(good, q)| self.ledger.goods(store, good).units() < q.units())
    }

    pub(super) fn count_run(&mut self, machine: Machine) {
        if self.owned.upkeep.is_some() {
            *self.owned.runs.entry(machine).or_default() += 1;
        }
    }

    pub(crate) fn is_worn(&self, ship: ShipId) -> bool {
        let done = self.owned.trips.get(&ship).copied().unwrap_or(0);
        self.owned
            .upkeep
            .is_some_and(|upkeep| done >= upkeep.ship_trips)
    }

    pub(super) fn count_trip(&mut self, ship: ShipId) {
        if self.owned.upkeep.is_some() {
            *self.owned.trips.entry(ship).or_default() += 1;
        }
    }

    fn runs_per_day(&self, machine: Machine) -> u64 {
        let duration = match machine {
            Machine::Extractor(rank) => self.extractors[rank].cycle,
            Machine::Factory(rank) => self.recipes[self.factories[rank].recipe].duration,
        };
        (SECONDS_PER_DAY / duration).max(1)
    }

    fn use_part(&mut self, account: AccountId, part: GoodId) -> bool {
        let one = Movement::Destroy {
            from: account,
            good: part,
            quantity: Quantity::new(1),
            sink: Sink::Upkeep,
        };
        self.ledger.apply(&[one]).is_ok()
    }
}

#[cfg(test)]
mod tests;
