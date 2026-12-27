//! Ships. Until characters decide for them, each goes back and forth with one good.

use serde::{Deserialize, Serialize};

use super::setup::ShipSetup;
use super::trip::{self, Trip};
use super::{Matter, MatterEvent, PlaceId, Plan, ShipId};
use crate::ledger::{AccountId, Movement, Quantity, Sink};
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
}

impl Ship {
    pub(super) fn new(setup: ShipSetup, hold: AccountId) -> Self {
        let state = State::Docked(setup.load_at);
        Self { setup, hold, state }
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

    pub(super) fn load_at(&self) -> PlaceId {
        self.setup.load_at
    }

    pub(super) fn hold(&self) -> AccountId {
        self.hold
    }
}

impl Matter {
    // Cargo and fuel are taken together: without both, the ship stays and nothing moves.
    pub(super) fn try_to_leave(&mut self, ship: ShipId, plan: &mut Plan) {
        let stock_of = |place| self.ship_store(ship, place);
        let Ship { setup, hold, state } = &self.ships[ship.index()];
        let State::Docked(from) = *state else {
            return;
        };
        let loading = from == setup.load_at;
        let to = if loading {
            setup.unload_at
        } else {
            setup.load_at
        };
        let distance = self.place_position(from).distance(self.place_position(to));
        let stock = stock_of(from);
        let mut movements = vec![Movement::Destroy {
            from: stock,
            good: setup.fuel,
            quantity: Quantity::new(distance.div_ceil(setup.range)),
            sink: Sink::Travel,
        }];
        if loading {
            movements.push(Movement::Deliver {
                from: stock,
                to: *hold,
                good: setup.good,
                quantity: setup.capacity,
            });
        }
        let duration = trip::duration(distance, setup.speed);
        if self.ledger.apply(&movements).is_err() {
            return;
        }
        self.places[from.index()].docked.remove(&ship);
        self.ships[ship.index()].state = State::Travelling(Trip {
            from,
            to,
            departed: plan.now,
            arrives: plan.now.after(duration),
        });
        plan.after(duration, MatterEvent::Arrived(ship));
    }

    pub(super) fn arrive(&mut self, ship: ShipId, plan: &mut Plan) {
        let Ship { setup, hold, state } = &self.ships[ship.index()];
        let State::Travelling(trip) = *state else {
            unreachable!("only a ship on its way arrives");
        };
        let (hold, good) = (*hold, setup.good);
        let quantity = self.ledger.goods(hold, good);
        let to = self.ship_store(ship, trip.to);
        self.add(&[Movement::Deliver {
            from: hold,
            to,
            good,
            quantity,
        }]);
        if self.retiring.remove(&ship) {
            self.ships[ship.index()].leave(trip.to, plan.now);
        } else {
            self.ships[ship.index()].state = State::Docked(trip.to);
            self.places[trip.to.index()].docked.insert(ship);
        }
        self.wake(trip.to, plan);
    }
}
