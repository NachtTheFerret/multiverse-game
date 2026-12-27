//! Who goods belong to: the account each machine, ship and inhabitant draws from and fills.
//! Without an owner, everything uses the stock of the place.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::crew::Machine;
use super::setup::{self, Recipe};
use super::ship::State;
use super::{Matter, PlaceId, ShipId};
use crate::ledger::{AccountId, GoodId, Movement, Quantity, Sink, Source};
use crate::time::SECONDS_PER_DAY;

// An owned machine stops once it holds that many days of its own output unsold.
const DAYS_UNSOLD: u64 = 2;

// The accounts of a machine or ship that has an owner.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct Owned {
    machines: BTreeMap<Machine, AccountId>,
    ships: BTreeMap<ShipId, BTreeMap<PlaceId, AccountId>>,
    pub(super) pantries: BTreeMap<usize, AccountId>,
}

/// What a ship needs to work: where it goes, with what, and what it burns.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Route {
    pub(crate) load_at: PlaceId,
    pub(crate) unload_at: PlaceId,
    pub(crate) good: GoodId,
    pub(crate) capacity: u64,
    pub(crate) fuel: GoodId,
    /// Fuel burnt by one way.
    pub(crate) burns: u64,
    /// Whether it left the world.
    pub(crate) gone: bool,
}

impl Matter {
    pub(super) fn store_of(&self, machine: Machine) -> AccountId {
        let own = self.owned.machines.get(&machine).copied();
        own.unwrap_or_else(|| self.places[self.place_of(machine).index()].stock)
    }

    pub(super) fn ship_store(&self, ship: ShipId, place: PlaceId) -> AccountId {
        let own = self.owned.ships.get(&ship).and_then(|at| at.get(&place));
        own.copied()
            .unwrap_or_else(|| self.places[place.index()].stock)
    }

    // Only goods with an owner have to be sold: the others never pile up too high.
    pub(crate) fn is_full(&self, machine: Machine) -> bool {
        self.owned.machines.get(&machine).is_some_and(|&store| {
            let held = self.ledger.goods(store, self.output_of(machine)).units();
            held >= self.daily_output(machine).saturating_mul(DAYS_UNSOLD)
        })
    }

    // Whether less than a day of output is left to sell.
    pub(crate) fn is_short(&self, machine: Machine) -> bool {
        let store = self.store_of(machine);
        self.held(store, self.output_of(machine)) < self.daily_output(machine)
    }

    pub(crate) fn daily_output(&self, machine: Machine) -> u64 {
        let (quantity, duration) = match machine {
            Machine::Extractor(rank) => {
                let extractor = &self.extractors[rank];
                (extractor.per_cycle, extractor.cycle)
            }
            Machine::Factory(rank) => {
                let recipe = &self.recipes[self.factories[rank].recipe];
                (recipe.output.1, recipe.duration)
            }
        };
        quantity.units() * (SECONDS_PER_DAY / duration).max(1)
    }

    /// The recipe of a factory, and how many batches it can start in a day.
    pub(crate) fn recipe_of(&self, machine: Machine) -> Option<(&Recipe, u64)> {
        let Machine::Factory(rank) = machine else {
            return None;
        };
        let recipe = &self.recipes[self.factories[rank].recipe];
        Some((recipe, (SECONDS_PER_DAY / recipe.duration).max(1)))
    }

    pub(crate) fn route(&self, ship: ShipId) -> Route {
        let ship = &self.ships[ship.index()];
        let setup = ship.setup();
        let from = self.place_position(setup.load_at);
        let distance = from.distance(self.place_position(setup.unload_at));
        Route {
            load_at: setup.load_at,
            unload_at: setup.unload_at,
            good: setup.good,
            capacity: setup.capacity.units(),
            fuel: setup.fuel,
            burns: distance.div_ceil(setup.range),
            gone: matches!(ship.state(), State::Gone { .. }),
        }
    }

    fn open_store(&mut self, place: PlaceId) -> AccountId {
        let account = self.ledger.open_account();
        self.places[place.index()].accounts.push(account);
        account
    }

    // From now on the machine draws from and fills an account of its owner.
    pub(crate) fn own_machine(&mut self, machine: Machine) -> AccountId {
        let store = self.open_store(self.place_of(machine));
        self.owned.machines.insert(machine, store);
        store
    }

    // A ship has an account at each end of its way.
    pub(crate) fn own_ship(&mut self, ship: ShipId) -> BTreeMap<PlaceId, AccountId> {
        let route = self.route(ship);
        let stores: BTreeMap<PlaceId, AccountId> = [route.load_at, route.unload_at]
            .into_iter()
            .map(|place| (place, self.open_store(place)))
            .collect();
        self.owned.ships.insert(ship, stores.clone());
        stores
    }

    // The account of an inhabitant also holds what they will eat and drink.
    pub(crate) fn own_pantry(&mut self, person: usize, place: PlaceId, account: AccountId) {
        self.places[place.index()].accounts.push(account);
        self.owned.pantries.insert(person, account);
    }

    // Who leaves the world takes what they kept at home with them.
    pub(crate) fn empty_pantry(&mut self, person: usize) {
        let Some(pantry) = self.owned.pantries.remove(&person) else {
            return;
        };
        for number in 0..self.goods.len() {
            let good = setup::good(number);
            let quantity = self.ledger.goods(pantry, good);
            self.add(&[Movement::Destroy {
                from: pantry,
                good,
                quantity,
                sink: Sink::Departure,
            }]);
        }
        for place in &mut self.places {
            place.accounts.retain(|&account| account != pantry);
        }
    }

    // What an inhabitant holds at birth.
    pub(crate) fn endow(&mut self, account: AccountId, good: GoodId, quantity: Quantity) {
        self.add(&[Movement::Create {
            to: account,
            good,
            quantity,
            source: Source::Birth,
        }]);
    }

    /// The units of a good an account holds.
    pub(crate) fn held(&self, account: AccountId, good: GoodId) -> u64 {
        self.ledger.goods(account, good).units()
    }
}
