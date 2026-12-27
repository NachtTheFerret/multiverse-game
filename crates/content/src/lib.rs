//! Loads the content files and checks them. Their format is in `content/README.md`.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

pub use economy::load_economy;
pub use people::load_inhabited;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use sim::economy::setup::EconomyError;
use sim::ledger::Quantity;
use sim::matter::PlaceId;
use sim::matter::setup::{
    Deposit, Extractor, Factory, PlaceSetup, Recipe, Setup, SetupError, ShipSetup, good,
};
use sim::matter::trip::Point;
use sim::people::setup::PopulationError;
use sim::time::SECONDS_PER_DAY;
use thiserror::Error;

mod economy;
mod needs;
mod people;

const SECONDS_PER_HOUR: u64 = SECONDS_PER_DAY / 24;

/// Why the content was refused.
#[derive(Debug, Error)]
pub enum ContentError {
    /// A file could not be read.
    #[error("cannot read {file}: {source}")]
    Read {
        /// The file.
        file: &'static str,
        /// What the system said.
        source: io::Error,
    },
    /// A file is not written as expected.
    #[error("{file} is not valid: {source}")]
    Parse {
        /// The file.
        file: &'static str,
        /// Where and why.
        source: Box<toml::de::Error>,
    },
    /// A name points to nothing.
    #[error("unknown {kind}: {name}")]
    Unknown {
        /// What was looked for.
        kind: &'static str,
        /// The name given.
        name: String,
    },
    /// Two things of one kind have the same name.
    #[error("two {kind}s are named {name}")]
    Twice {
        /// What is named.
        kind: &'static str,
        /// The name.
        name: String,
    },
    /// A workplace does not point to exactly one machine.
    #[error("the workplace at {place} must {rule}")]
    Workplace {
        /// Where it is.
        place: String,
        /// What it failed to do.
        rule: &'static str,
    },
    /// A need is not satisfied in exactly one way.
    #[error("the need {0} must take a good or rest, not both")]
    Need(String),
    /// The world refuses what the files describe.
    #[error(transparent)]
    Setup(#[from] SetupError),
    /// The world refuses the money.
    #[error(transparent)]
    Economy(#[from] EconomyError),
    /// The world refuses the inhabitants.
    #[error(transparent)]
    Population(#[from] PopulationError),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Goods {
    goods: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipes {
    recipe: Vec<RecipeFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecipeFile {
    name: String,
    inputs: BTreeMap<String, u64>,
    output: String,
    quantity: u64,
    hours: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct System {
    place: Vec<PlaceFile>,
    deposit: Vec<DepositFile>,
    factory: Vec<FactoryFile>,
    ship: Vec<ShipFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceFile {
    name: String,
    system: String,
    x: i64,
    y: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DepositFile {
    place: String,
    good: String,
    units: u64,
    per_day: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FactoryFile {
    place: String,
    recipe: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShipFile {
    name: String,
    load_at: String,
    unload_at: String,
    good: String,
    capacity: u64,
    speed: u64,
    fuel: String,
    range: u64,
}

// The rank of each name, to turn names into numbers.
struct Names<'a> {
    kind: &'static str,
    ranks: BTreeMap<&'a str, usize>,
}

impl<'a> Names<'a> {
    fn new(
        kind: &'static str,
        names: impl Iterator<Item = &'a String>,
    ) -> Result<Self, ContentError> {
        let mut ranks = BTreeMap::new();
        for (rank, name) in names.enumerate() {
            if ranks.insert(name.as_str(), rank).is_some() {
                let name = name.clone();
                return Err(ContentError::Twice { kind, name });
            }
        }
        Ok(Self { kind, ranks })
    }

    fn rank(&self, name: &str) -> Result<usize, ContentError> {
        self.ranks
            .get(name)
            .copied()
            .ok_or_else(|| ContentError::Unknown {
                kind: self.kind,
                name: name.to_owned(),
            })
    }
}

/// Reads the content of a folder into what a world is born with.
pub fn load(folder: &Path) -> Result<Setup, ContentError> {
    let goods: Goods = read(folder, "goods.toml")?;
    let recipes: Recipes = read(folder, "recipes.toml")?;
    let system: System = read(folder, "system.toml")?;
    build(goods, recipes, system)
}

fn read<T: DeserializeOwned>(folder: &Path, file: &'static str) -> Result<T, ContentError> {
    let text = fs::read_to_string(folder.join(file))
        .map_err(|source| ContentError::Read { file, source })?;
    parse(file, &text)
}

fn parse<T: DeserializeOwned>(file: &'static str, text: &str) -> Result<T, ContentError> {
    toml::from_str(text).map_err(|source| ContentError::Parse {
        file,
        source: Box::new(source),
    })
}

fn build(goods: Goods, recipes: Recipes, system: System) -> Result<Setup, ContentError> {
    let good_names = Names::new("good", goods.goods.iter())?;
    let recipe_names = Names::new("recipe", recipes.recipe.iter().map(|recipe| &recipe.name))?;
    let place_names = Names::new("place", system.place.iter().map(|place| &place.name))?;
    Names::new("ship", system.ship.iter().map(|ship| &ship.name))?;
    let kind = |name: &str| good_names.rank(name).map(good);
    let place = |name: &str| place_names.rank(name).map(PlaceId::new);

    let mut setup = Setup::default();
    for recipe in &recipes.recipe {
        let inputs = recipe
            .inputs
            .iter()
            .map(|(name, &units)| Ok((kind(name)?, Quantity::new(units))))
            .collect::<Result<_, ContentError>>()?;
        setup.recipes.push(Recipe {
            inputs,
            output: (kind(&recipe.output)?, Quantity::new(recipe.quantity)),
            // A duration too long to count is refused by the world as zero is.
            duration: recipe.hours.checked_mul(SECONDS_PER_HOUR).unwrap_or(0),
        });
    }
    for (rank, deposit) in system.deposit.iter().enumerate() {
        setup.deposits.push(Deposit {
            place: place(&deposit.place)?,
            good: kind(&deposit.good)?,
            left: Quantity::new(deposit.units),
        });
        setup.extractors.push(Extractor {
            deposit: rank,
            per_cycle: Quantity::new(deposit.per_day),
            cycle: SECONDS_PER_DAY,
        });
    }
    for factory in &system.factory {
        setup.factories.push(Factory {
            place: place(&factory.place)?,
            recipe: recipe_names.rank(&factory.recipe)?,
        });
    }
    for ship in &system.ship {
        setup.ships.push(ShipSetup {
            name: ship.name.clone(),
            load_at: place(&ship.load_at)?,
            unload_at: place(&ship.unload_at)?,
            good: kind(&ship.good)?,
            capacity: Quantity::new(ship.capacity),
            speed: ship.speed,
            fuel: kind(&ship.fuel)?,
            range: ship.range,
        });
    }
    setup.places = system
        .place
        .into_iter()
        .map(|place| PlaceSetup {
            name: place.name,
            system: place.system,
            at: Point {
                x: place.x,
                y: place.y,
            },
        })
        .collect();
    setup.goods = goods.goods;
    setup.check()?;
    Ok(setup)
}

#[cfg(test)]
mod tests;
