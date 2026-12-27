//! Ships. Without an owner, each goes back and forth with one good; with one, it goes where it
//! is sent.

use serde::{Deserialize, Serialize};

use super::setup::ShipSetup;
use super::trip::{self, Trip};
use super::{Matter, MatterEvent, PlaceId, Plan, ShipId};
use crate::ledger::{AccountId, GoodId, Movement, Quantity, Sink};
use crate::time::GameTime;

/// Where a ship is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum State {
    /// Waiting at a place.
    Docked(PlaceId),
    /// On its way.
    Travelling(Trip),
    /// Left the world.
    Gone {
        /// Where it was last.
        from: PlaceId,
        /// When.
        since: GameTime,
    },
}

/// A ship of the world.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Ship {
    setup: ShipSetup,
    hold: AccountId,
    state: State,
    // What it put in its hold to carry to the end of its trip.
    carrying: (GoodId, Quantity),
}

impl Ship {
    pub(super) fn new(setup: ShipSetup, hold: AccountId) -> Self {
        let state = State::Docked(setup.load_at);
        let carrying = (setup.good, Quantity::default());
        Self {
            setup,
            hold,
            state,
            carrying,
        }
    }

    /// Its name.
    pub fn name(&self) -> &str {
        &self.setup.name
    }

    /// Where it is.
    pub fn state(&self) -> State {
        self.state
    }

    pub(super) fn setup(&self) -> &ShipSetup {
        &self.setup
    }

    pub(super) fn leave(&mut self, from: PlaceId, since: GameTime) {
        self.state = State::Gone { from, since };
    }

    pub(super) fn hold(&self) -> AccountId {
        self.hold
    }
}

impl Matter {
    // Cargo and fuel are taken together: without both, the ship stays and nothing moves. A ship
    // with an owner only leaves when sent.
    pub(super) fn try_to_leave(&mut self, ship: ShipId, plan: &mut Plan) {
        if self.is_owned(ship) {
            return;
        }
        let Ship {
            setup, hold, state, ..
        } = &self.ships[ship.index()];
        let State::Docked(from) = *state else {
            return;
        };
        let loading = from == setup.load_at;
        let to = if loading {
            setup.unload_at
        } else {
            setup.load_at
        };
        let (good, capacity) = (setup.good, setup.capacity);
        let stock = self.places[from.index()].stock;
        let mut movements = vec![self.fuel_for(ship, stock, from, to)];
        let quantity = if loading {
            capacity
        } else {
            Quantity::default()
        };
        movements.push(Movement::Deliver {
            from: stock,
            to: *hold,
            good,
            quantity,
        });
        if self.ledger.apply(&movements).is_ok() {
            self.depart(ship, to, (good, quantity), 1, plan);
        }
    }

    // Sends an owned ship, with what it already holds of a good. It burns fuel of its hold, and
    // stays if it has too little.
    pub(crate) fn sail(
        &mut self,
        ship: ShipId,
        to: PlaceId,
        carrying: (GoodId, Quantity),
        plan: &mut Plan,
    ) -> bool {
        let State::Docked(from) = self.ships[ship.index()].state else {
            return false;
        };
        let hold = self.ships[ship.index()].hold;
        let needed = self.burns(ship, from, to);
        let fuel = self.ships[ship.index()].setup.fuel;
        // The cargo is not burnt, even when it is also the fuel.
        let kept = if carrying.0 == fuel {
            carrying.1.units()
        } else {
            0
        };
        if self.held(hold, fuel) < needed.saturating_add(kept) {
            return false;
        }
        let slow = self.maintain_ship(ship);
        let movement = self.fuel_for(ship, hold, from, to);
        self.transfer(&[movement]);
        self.count_trip(ship);
        self.depart(ship, to, carrying, slow, plan);
        true
    }

    fn fuel_for(&self, ship: ShipId, from: AccountId, here: PlaceId, to: PlaceId) -> Movement {
        Movement::Destroy {
            from,
            good: self.ships[ship.index()].setup.fuel,
            quantity: Quantity::new(self.burns(ship, here, to)),
            sink: Sink::Travel,
        }
    }

    fn depart(
        &mut self,
        ship: ShipId,
        to: PlaceId,
        carrying: (GoodId, Quantity),
        slow: u64,
        plan: &mut Plan,
    ) {
        let State::Docked(from) = self.ships[ship.index()].state else {
            unreachable!("only a docked ship departs");
        };
        let way = self.place_position(from).distance(self.place_position(to));
        let duration = trip::duration(way, self.ships[ship.index()].setup.speed) * slow;
        self.places[from.index()].docked.remove(&ship);
        self.ships[ship.index()].carrying = carrying;
        self.ships[ship.index()].state = State::Travelling(Trip {
            from,
            to,
            departed: plan.now,
            arrives: plan.now.after(duration),
        });
        plan.after(duration, MatterEvent::Arrived(ship));
    }

    pub(super) fn arrive(&mut self, ship: ShipId, plan: &mut Plan) {
        let Ship {
            hold,
            state,
            carrying,
            ..
        } = &self.ships[ship.index()];
        let State::Travelling(trip) = *state else {
            unreachable!("only a ship on its way arrives");
        };
        let (hold, (good, carried)) = (*hold, *carrying);
        // A part used up on the way out may have been part of the cargo.
        let quantity = carried.min(self.ledger.goods(hold, good));
        let to = self.ship_store(ship, trip.to);
        self.add(&[Movement::Deliver {
            from: hold,
            to,
            good,
            quantity,
        }]);
        if self.retiring.remove(&ship) {
            self.unload(ship, trip.to);
            self.ships[ship.index()].leave(trip.to, plan.now);
        } else {
            self.ships[ship.index()].state = State::Docked(trip.to);
            self.places[trip.to.index()].docked.insert(ship);
        }
        self.wake(trip.to, plan);
    }
}
