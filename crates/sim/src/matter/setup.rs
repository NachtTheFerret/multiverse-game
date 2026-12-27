//! What matter is made of at the birth of a world, checked before anything uses it.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::PlaceId;
use super::trip::Point;
use crate::ledger::{GoodId, Quantity};

// Beyond these, distances and durations would no longer fit in a number.
const FARTHEST: i64 = 1_000_000_000;
const LARGEST: u64 = 1_000_000_000_000;
// What one cycle or batch can handle. Even one a second for a century stays far from the
// largest total the accounts can count.
const BATCH: u64 = 1_000_000;

/// The good of that rank in the list of goods.
pub fn good(number: usize) -> GoodId {
    GoodId::new(u16::try_from(number).expect("a checked setup has few goods"))
}

/// A place of the system.
#[derive(Debug, Clone)]
pub struct PlaceSetup {
    /// Its name.
    pub name: String,
    /// The system it belongs to, later the region that computes it.
    pub system: String,
    /// Where it is.
    pub at: Point,
}

/// A limited reserve of a good, in a place.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Deposit {
    /// The place that holds it.
    pub place: PlaceId,
    /// What it gives.
    pub good: GoodId,
    /// How much is left.
    pub left: Quantity,
}

/// A machine that takes a good out of a deposit, cycle after cycle.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Extractor {
    /// The deposit it empties, by rank.
    pub deposit: usize,
    /// How much it takes in one cycle.
    pub per_cycle: Quantity,
    /// Length of a cycle, in seconds.
    pub cycle: u64,
}

/// How goods become others.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recipe {
    /// What one batch uses up.
    pub inputs: Vec<(GoodId, Quantity)>,
    /// What one batch makes.
    pub output: (GoodId, Quantity),
    /// Length of a batch, in seconds.
    pub duration: u64,
}

/// A machine that follows a recipe, in a place.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Factory {
    /// The place where it stands.
    pub place: PlaceId,
    /// The recipe it follows, by rank.
    pub recipe: usize,
}

/// A ship that goes back and forth with one good.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShipSetup {
    /// Its name.
    pub name: String,
    /// Where it loads, and where it starts.
    pub load_at: PlaceId,
    /// Where it unloads.
    pub unload_at: PlaceId,
    /// What it carries.
    pub good: GoodId,
    /// A full hold: it leaves with no less.
    pub capacity: Quantity,
    /// Its power: distance covered in one hour.
    pub speed: u64,
    /// The good it burns.
    pub fuel: GoodId,
    /// Distance covered with one unit of fuel.
    pub range: u64,
}

/// All the matter of a new world.
#[derive(Debug, Clone, Default)]
pub struct Setup {
    /// The names of the goods; a good is known by its rank.
    pub goods: Vec<String>,
    /// The places.
    pub places: Vec<PlaceSetup>,
    /// The deposits.
    pub deposits: Vec<Deposit>,
    /// The extractors.
    pub extractors: Vec<Extractor>,
    /// The recipes.
    pub recipes: Vec<Recipe>,
    /// The factories.
    pub factories: Vec<Factory>,
    /// The ships.
    pub ships: Vec<ShipSetup>,
}

/// Why a setup was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SetupError {
    /// Something points to a good, place, deposit or recipe that is not there.
    #[error("{0} points to something that does not exist")]
    Unknown(&'static str),
    /// A ship would have to leave its system.
    #[error("a ship cannot go from one system to another")]
    BetweenSystems,
    /// A number is zero or too large.
    #[error("{0} has a number out of bounds")]
    OutOfBounds(&'static str),
}

impl Setup {
    /// Refuses a setup that could stop the world later.
    pub fn check(&self) -> Result<(), SetupError> {
        let goods = self.goods.len();
        let places = self.places.len();
        if goods > usize::from(u16::MAX) {
            return Err(SetupError::OutOfBounds("the list of goods"));
        }
        let known = |good: GoodId| good.index() < goods;
        for place in &self.places {
            let near = |value: i64| (-FARTHEST..=FARTHEST).contains(&value);
            bound(near(place.at.x) && near(place.at.y), "a place")?;
        }
        for deposit in &self.deposits {
            require(
                deposit.place.index() < places && known(deposit.good),
                "a deposit",
            )?;
            bound(deposit.left.units() <= LARGEST, "a deposit")?;
        }
        for extractor in &self.extractors {
            check_extractor(extractor, self.deposits.len())?;
        }
        for recipe in &self.recipes {
            let mut used = recipe.inputs.iter().chain([&recipe.output]);
            require(used.clone().all(|&(good, _)| known(good)), "a recipe")?;
            let fine = used.all(|(_, quantity)| (1..=BATCH).contains(&quantity.units()));
            // Without inputs, a batch would make goods out of nothing.
            bound(
                fine && sound(recipe.duration) && !recipe.inputs.is_empty(),
                "a recipe",
            )?;
        }
        for factory in &self.factories {
            check_factory(factory, places, self.recipes.len())?;
        }
        let systems: Vec<&str> = self.places.iter().map(|p| p.system.as_str()).collect();
        for ship in &self.ships {
            check_ship(ship, goods, &systems)?;
        }
        Ok(())
    }
}

fn require(found: bool, what: &'static str) -> Result<(), SetupError> {
    found.then_some(()).ok_or(SetupError::Unknown(what))
}

fn bound(fine: bool, what: &'static str) -> Result<(), SetupError> {
    fine.then_some(()).ok_or(SetupError::OutOfBounds(what))
}

fn sound(number: u64) -> bool {
    (1..=LARGEST).contains(&number)
}

// The checks of one machine or ship serve at birth and for those that arrive later.
pub(super) fn check_extractor(extractor: &Extractor, deposits: usize) -> Result<(), SetupError> {
    require(extractor.deposit < deposits, "an extractor")?;
    let per_cycle = (1..=BATCH).contains(&extractor.per_cycle.units());
    bound(sound(extractor.cycle) && per_cycle, "an extractor")
}

pub(super) fn check_factory(
    factory: &Factory,
    places: usize,
    recipes: usize,
) -> Result<(), SetupError> {
    let found = factory.place.index() < places && factory.recipe < recipes;
    require(found, "a factory")
}

// `systems` names the system of each place.
pub(super) fn check_ship(
    ship: &ShipSetup,
    goods: usize,
    systems: &[&str],
) -> Result<(), SetupError> {
    let ends = ship.load_at.index() < systems.len() && ship.unload_at.index() < systems.len();
    let known = ship.good.index() < goods && ship.fuel.index() < goods;
    require(ends && known, "a ship")?;
    let fine = sound(ship.capacity.units()) && sound(ship.speed) && sound(ship.range);
    bound(fine && ship.load_at != ship.unload_at, "a ship")?;
    if systems[ship.load_at.index()] != systems[ship.unload_at.index()] {
        return Err(SetupError::BetweenSystems);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
