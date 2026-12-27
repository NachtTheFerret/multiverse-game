//! Machines and ships that arrive or leave during the life of the world. Their ranks are never
//! reused. What a machine or ship has started goes on to its end, so that no good is lost.

use super::crew::{Crew, Machine};
use super::setup::{self, Extractor, Factory, SetupError, ShipSetup};
use super::ship::{self, Ship};
use super::{Matter, PlaceId, Plan, ShipId};
use crate::ledger::Quantity;
use crate::time::GameTime;

impl Matter {
    /// Whether a machine exists and has not left.
    pub fn has_machine(&self, machine: Machine) -> bool {
        let known = match machine {
            Machine::Extractor(rank) => rank < self.extractors.len(),
            Machine::Factory(rank) => rank < self.factories.len(),
        };
        known && !self.closed.contains_key(&machine)
    }

    // From its next cycle on, an extractor takes that much, within what a new one may.
    pub(crate) fn set_yield(
        &mut self,
        machine: Machine,
        per_cycle: Quantity,
    ) -> Option<Result<(), SetupError>> {
        let Machine::Extractor(rank) = machine else {
            return None;
        };
        if !self.has_machine(machine) {
            return None;
        }
        let changed = Extractor {
            per_cycle,
            ..self.extractors[rank]
        };
        let checked = setup::check_extractor(&changed, self.deposits.len());
        if checked.is_ok() {
            self.extractors[rank] = changed;
        }
        Some(checked)
    }

    // A crew of 0 means the machine runs by itself.
    pub(crate) fn add_extractor(
        &mut self,
        extractor: Extractor,
        crew: u32,
        plan: &mut Plan,
    ) -> Result<Machine, SetupError> {
        setup::check_extractor(&extractor, self.deposits.len())?;
        let rank = self.extractors.len();
        self.extractors.push(extractor);
        let machine = Machine::Extractor(rank);
        self.give_crew(machine, crew);
        self.plan_extraction(rank, plan);
        Ok(machine)
    }

    pub(crate) fn add_factory(
        &mut self,
        factory: Factory,
        crew: u32,
        plan: &mut Plan,
    ) -> Result<Machine, SetupError> {
        setup::check_factory(&factory, self.places.len(), self.recipes.len())?;
        let rank = self.factories.len();
        self.places[factory.place.index()].factories.push(rank);
        self.factories.push(factory);
        let machine = Machine::Factory(rank);
        self.give_crew(machine, crew);
        self.start_batch(rank, plan);
        Ok(machine)
    }

    fn give_crew(&mut self, machine: Machine, crew: u32) {
        if crew > 0 {
            self.crews.insert(machine, Crew::new(crew));
        }
    }

    pub(crate) fn close(&mut self, machine: Machine, now: GameTime) {
        self.closed.insert(machine, now);
    }

    // A new ship starts at the quay where it loads.
    pub(crate) fn add_ship(
        &mut self,
        setup: ShipSetup,
        plan: &mut Plan,
    ) -> Result<ShipId, SetupError> {
        let systems: Vec<&str> = self.places.iter().map(|p| p.system.as_str()).collect();
        setup::check_ship(&setup, self.goods.len(), &systems)?;
        let id = ShipId::new(self.ships.len());
        let quay: PlaceId = setup.load_at;
        let hold = self.ledger.open_account();
        self.ships.push(Ship::new(setup, hold));
        self.places[quay.index()].docked.insert(id);
        self.try_to_leave(id, plan);
        Ok(id)
    }

    // A ship at a quay leaves at once; one on its way first delivers what it carries.
    // Returns false if there is no such ship, or it is already leaving.
    pub(crate) fn remove_ship(&mut self, id: ShipId, now: GameTime) -> bool {
        let Some(state) = self.ships.get(id.index()).map(Ship::state) else {
            return false;
        };
        match state {
            ship::State::Docked(place) => {
                self.places[place.index()].docked.remove(&id);
                if self.is_owned(id) {
                    self.unload(id, place);
                }
                self.ships[id.index()].leave(place, now);
                true
            }
            ship::State::Travelling(_) => self.retiring.insert(id),
            ship::State::Gone { .. } => false,
        }
    }
}
