//! Matter: the places of the world, what they hold, and what turns or moves it.
//!
//! Goods are held by accounts: one for the stock of each place, one for the hold of each ship.
//! Nothing is retried in a loop: an idle machine or ship is woken when goods reach its place.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::economy::CURRENCY;
use crate::ledger::{
    AccountId, Amount, GoodId, Imbalance, Ledger, Movement, Quantity, Sink, Source,
};
use crate::time::GameTime;
use crew::{Crew, Machine};
use setup::{Deposit, Extractor, Factory, Recipe, Setup, SetupError};
use ship::Ship;
use trip::Point;

pub mod changes;
pub mod crew;
pub mod machine;
pub mod setup;
pub mod ship;
pub mod stores;
pub mod trip;
pub mod upkeep;

/// A place, known by its rank in the setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PlaceId(usize);

impl PlaceId {
    /// The place of that rank.
    pub const fn new(rank: usize) -> Self {
        Self(rank)
    }

    /// Its rank, to look it up in the list of places.
    pub const fn index(self) -> usize {
        self.0
    }
}

/// A ship, known by its rank in the setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ShipId(usize);

impl ShipId {
    /// The ship of that rank.
    pub const fn new(rank: usize) -> Self {
        Self(rank)
    }

    /// Its rank, to look it up in the list of ships.
    pub const fn index(self) -> usize {
        self.0
    }
}

/// What matter does at a date.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MatterEvent {
    /// An extractor ends a cycle.
    Extracted(usize),
    /// A factory ends a batch.
    Produced(usize),
    /// A ship reaches the end of its trip.
    Arrived(ShipId),
}

// The events a rule wants, handed to the world which owns the queue.
pub(crate) struct Plan {
    now: GameTime,
    pub(crate) events: Vec<(GameTime, MatterEvent)>,
    // Places goods reached, so that whoever waits there for them is served.
    pub(crate) restocked: Vec<PlaceId>,
}

impl Plan {
    pub(crate) fn new(now: GameTime) -> Self {
        Self {
            now,
            events: Vec::new(),
            restocked: Vec::new(),
        }
    }

    pub(crate) fn now(&self) -> GameTime {
        self.now
    }

    fn after(&mut self, seconds: u64, event: MatterEvent) {
        self.events.push((self.now.after(seconds), event));
    }
}

/// The matter no longer adds up: it can only be a bug.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MatterError {
    /// The accounts are wrong.
    #[error(transparent)]
    Accounts(#[from] Imbalance),
    /// The deposits did not lose what was extracted.
    #[error("the deposits of {0:?} do not add up")]
    Deposits(GoodId),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Place {
    name: String,
    system: String,
    at: Point,
    stock: AccountId,
    factories: Vec<usize>,
    // Every account of goods at this place: its stock, then those of owners.
    accounts: Vec<AccountId>,
    // Ships waiting here, woken in the order of their numbers.
    docked: BTreeSet<ShipId>,
}

/// Every place, deposit, machine and ship of the world, with the accounts of their goods.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Matter {
    ledger: Ledger,
    goods: Vec<String>,
    places: Vec<Place>,
    deposits: Vec<Deposit>,
    extracted: Vec<Quantity>,
    extractors: Vec<Extractor>,
    factories: Vec<Factory>,
    recipes: Vec<Recipe>,
    busy: BTreeSet<usize>,
    ships: Vec<Ship>,
    // Extractors in the middle of a cycle.
    digging: BTreeSet<usize>,
    // The machines which need a team; the others run by themselves.
    crews: BTreeMap<Machine, Crew>,
    // Machines that left, and when. Their entries stay, as a trace.
    closed: BTreeMap<Machine, GameTime>,
    // Ships that leave once they arrive.
    retiring: BTreeSet<ShipId>,
    // Empty in a world without an economy: goods then belong to the place they are in.
    owned: stores::Owned,
}

impl Matter {
    // The ledger holds the money of the world, if it has any.
    pub(crate) fn start(
        mut ledger: Ledger,
        setup: Setup,
        teams: &[(Machine, u32)],
        plan: &mut Plan,
    ) -> Result<Self, SetupError> {
        setup.check()?;
        let mut places: Vec<Place> = setup
            .places
            .into_iter()
            .map(|place| {
                let stock = ledger.open_account();
                Place {
                    name: place.name,
                    system: place.system,
                    at: place.at,
                    stock,
                    factories: Vec::new(),
                    accounts: vec![stock],
                    docked: BTreeSet::new(),
                }
            })
            .collect();
        for (number, factory) in setup.factories.iter().enumerate() {
            places[factory.place.index()].factories.push(number);
        }
        let ships: Vec<Ship> = setup
            .ships
            .into_iter()
            .map(|ship| Ship::new(ship, ledger.open_account()))
            .collect();
        for (number, ship) in ships.iter().enumerate() {
            let quay = ship.setup().load_at.index();
            places[quay].docked.insert(ShipId::new(number));
        }
        let mut matter = Self {
            ledger,
            goods: setup.goods,
            extracted: vec![Quantity::default(); setup.deposits.len()],
            deposits: setup.deposits,
            extractors: setup.extractors,
            factories: setup.factories,
            recipes: setup.recipes,
            busy: BTreeSet::new(),
            places,
            ships,
            digging: BTreeSet::new(),
            crews: teams
                .iter()
                .map(|&(machine, needed)| (machine, Crew::new(needed)))
                .collect(),
            closed: BTreeMap::new(),
            retiring: BTreeSet::new(),
            owned: stores::Owned::default(),
        };
        for extractor in 0..matter.extractors.len() {
            matter.plan_extraction(extractor, plan);
        }
        for place in 0..matter.places.len() {
            matter.wake(PlaceId::new(place), plan);
        }
        Ok(matter)
    }

    pub(crate) fn open_account(&mut self) -> AccountId {
        self.ledger.open_account()
    }

    pub(crate) fn money(&self, account: AccountId) -> Amount {
        self.ledger.money(account, CURRENCY)
    }

    // For movements whose sums were just read from the accounts they leave.
    pub(crate) fn transfer(&mut self, movements: &[Movement]) {
        self.ledger
            .apply(movements)
            .expect("an account holds what was just read from it");
    }

    /// Every machine, by rank, those gone included.
    pub(crate) fn machines(&self) -> impl Iterator<Item = Machine> + '_ {
        let extractors = (0..self.extractors.len()).map(Machine::Extractor);
        extractors.chain((0..self.factories.len()).map(Machine::Factory))
    }

    pub(crate) fn apply(&mut self, event: MatterEvent, plan: &mut Plan) {
        match event {
            MatterEvent::Extracted(extractor) => self.extract(extractor, plan),
            MatterEvent::Produced(factory) => self.produce(factory, plan),
            MatterEvent::Arrived(ship) => self.arrive(ship, plan),
        }
    }

    // Goods reached or left a place: whatever waited there for them, or for room, may start.
    pub(crate) fn wake(&mut self, place: PlaceId, plan: &mut Plan) {
        plan.restocked.push(place);
        for extractor in 0..self.extractors.len() {
            if self.place_of(Machine::Extractor(extractor)) == place {
                self.plan_extraction(extractor, plan);
            }
        }
        for factory in self.places[place.index()].factories.clone() {
            self.start_batch(factory, plan);
        }
        for ship in self.places[place.index()].docked.clone() {
            self.try_to_leave(ship, plan);
        }
    }

    // For movements that add goods: they can only be refused by a total too large to count.
    fn add(&mut self, movements: &[Movement]) {
        self.ledger
            .apply(movements)
            .expect("goods of a sound setup never overflow a count");
    }

    // Uses up one unit of a good from the pantry of an inhabitant, or from the stock of their
    // place in a world where goods have no owner.
    pub(crate) fn consume(&mut self, person: usize, place: PlaceId, good: GoodId) -> bool {
        let pantry = self.owned.pantries.get(&person).copied();
        let one = Movement::Destroy {
            from: pantry.unwrap_or(self.places[place.index()].stock),
            good,
            quantity: Quantity::new(1),
            sink: Sink::Living,
        };
        self.ledger.apply(&[one]).is_ok()
    }

    /// What inhabitants have eaten or drunk of a good since the birth of the world.
    pub fn consumed(&self, good: GoodId) -> Quantity {
        self.ledger.destroyed(good, Sink::Living)
    }

    /// The names of the places, by number.
    pub fn places(&self) -> impl Iterator<Item = &str> {
        self.places.iter().map(|place| place.name.as_str())
    }

    /// The system a place belongs to.
    pub fn system(&self, place: PlaceId) -> &str {
        &self.places[place.index()].system
    }

    /// The good of that name.
    pub fn good_named(&self, name: &str) -> Option<GoodId> {
        let number = self.goods.iter().position(|good| good == name)?;
        Some(setup::good(number))
    }

    /// The name of a good.
    pub fn good_name(&self, good: GoodId) -> Option<&str> {
        self.goods.get(good.index()).map(String::as_str)
    }

    /// What a place holds of a good, whoever owns it.
    pub fn stock(&self, place: PlaceId, good: GoodId) -> Quantity {
        let accounts = self.places[place.index()].accounts.iter();
        Quantity::new(
            accounts
                .map(|&account| self.ledger.goods(account, good).units())
                .sum(),
        )
    }

    /// Every ship, by number.
    pub fn ships(&self) -> &[Ship] {
        &self.ships
    }

    /// What a ship carries of a good.
    pub fn cargo(&self, ship: ShipId, good: GoodId) -> Quantity {
        self.ledger.goods(self.ships[ship.index()].hold(), good)
    }

    /// Where a place is.
    pub fn place_position(&self, place: PlaceId) -> Point {
        self.places[place.index()].at
    }

    /// Where a ship is at a date of its present state: at its quay, or between the two ends of
    /// its trip. It knows nothing of earlier or later trips.
    pub fn position(&self, ship: ShipId, at: GameTime) -> Point {
        match self.ships[ship.index()].state() {
            ship::State::Docked(place) | ship::State::Gone { from: place, .. } => {
                self.place_position(place)
            }
            ship::State::Travelling(trip) => {
                let (from, to) = (trip.from, trip.to);
                trip.position(self.place_position(from), self.place_position(to), at)
            }
        }
    }

    /// What has been taken out of deposits since the birth of the world.
    pub fn extracted(&self, good: GoodId) -> Quantity {
        self.ledger.created(good, Source::Deposit)
    }

    /// What factories have made of a good since the birth of the world.
    pub fn produced(&self, good: GoodId) -> Quantity {
        self.ledger.created(good, Source::Production)
    }

    /// Checks the accounts, and that the deposits lost exactly what was extracted.
    pub fn check(&self) -> Result<(), MatterError> {
        self.ledger.check_totals()?;
        for number in 0..self.goods.len() {
            let good = setup::good(number);
            let taken: u64 = self
                .deposits
                .iter()
                .zip(&self.extracted)
                .filter(|(deposit, _)| deposit.good == good)
                .map(|(_, extracted)| extracted.units())
                .sum();
            if taken != self.ledger.created(good, Source::Deposit).units() {
                return Err(MatterError::Deposits(good));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests;
