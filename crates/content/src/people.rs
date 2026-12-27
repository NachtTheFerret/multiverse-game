//! The inhabitants of the content: `people.toml`, which names things of the other files.

use std::path::Path;

use serde::Deserialize;
use sim::matter::PlaceId;
use sim::matter::crew::Machine;
use sim::matter::setup::Setup;
use sim::matter::trip::Point;
use sim::people::profile::SourceId;
use sim::people::setup::{Home, Population, Workplace};

use super::needs::load_needs;
use super::{ContentError, Goods, Names, Recipes, System, build, read};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct People {
    inhabitants: u32,
    everyone: Vec<String>,
    #[serde(default)]
    place_source: Vec<PlaceSourceFile>,
    home: Vec<HomeFile>,
    workplace: Vec<WorkplaceFile>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PlaceSourceFile {
    place: String,
    source: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HomeFile {
    place: String,
    x: i64,
    y: i64,
    beds: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkplaceFile {
    place: String,
    good: Option<String>,
    recipe: Option<String>,
    x: i64,
    y: i64,
    crew: u32,
}

/// Reads the content of a folder into a world and the inhabitants born in it.
pub fn load_inhabited(folder: &Path) -> Result<(Setup, Population), ContentError> {
    let goods: Goods = read(folder, "goods.toml")?;
    let recipes: Recipes = read(folder, "recipes.toml")?;
    let system: System = read(folder, "system.toml")?;
    let people: People = read(folder, "people.toml")?;

    let good_names = Names::new("good", goods.goods.iter())?;
    let recipe_names = Names::new("recipe", recipes.recipe.iter().map(|recipe| &recipe.name))?;
    let place_names = Names::new("place", system.place.iter().map(|place| &place.name))?;
    let place = |name: &str| place_names.rank(name).map(PlaceId::new);

    let mut homes = Vec::new();
    for home in &people.home {
        homes.push(Home {
            place: place(&home.place)?,
            at: Point {
                x: home.x,
                y: home.y,
            },
            beds: home.beds,
        });
    }
    let mut workplaces = Vec::new();
    for work in &people.workplace {
        place(&work.place)?;
        let refused = |rule| ContentError::Workplace {
            place: work.place.clone(),
            rule,
        };
        let here = |name: &String| *name == work.place;
        let (found, name): (Vec<Machine>, _) = match (&work.good, &work.recipe) {
            (Some(good), None) => {
                good_names.rank(good)?;
                let found = system.deposit.iter().enumerate();
                let found = found
                    .filter(|(_, deposit)| here(&deposit.place) && deposit.good == *good)
                    .map(|(rank, _)| Machine::Extractor(rank));
                (found.collect(), good)
            }
            (None, Some(recipe)) => {
                recipe_names.rank(recipe)?;
                let found = system.factory.iter().enumerate();
                let found = found
                    .filter(|(_, factory)| here(&factory.place) && factory.recipe == *recipe)
                    .map(|(rank, _)| Machine::Factory(rank));
                (found.collect(), recipe)
            }
            _ => return Err(refused("name a good or a recipe, not both")),
        };
        let machine = match found[..] {
            [machine] => machine,
            [] => {
                return Err(ContentError::Unknown {
                    kind: "machine",
                    name: format!("{name} at {}", work.place),
                });
            }
            _ => return Err(refused("match a single machine")),
        };
        workplaces.push(Workplace {
            machine,
            at: Point {
                x: work.x,
                y: work.y,
            },
            crew: work.crew,
        });
    }
    let loaded = load_needs(folder, &good_names)?;
    let source_names = Names::new("source", loaded.sources.iter().map(|source| &source.name))?;
    let source = |name: &String| source_names.rank(name).map(SourceId::new);
    let everyone = people.everyone.iter().map(source);
    let of_places = people
        .place_source
        .iter()
        .map(|entry| Ok((place(&entry.place)?, source(&entry.source)?)));
    let population = Population {
        inhabitants: people.inhabitants,
        everyone: everyone.collect::<Result<_, _>>()?,
        of_places: of_places.collect::<Result<_, ContentError>>()?,
        needs: loaded.needs,
        sources: loaded.sources,
        homes,
        workplaces,
    };

    let setup = build(goods, recipes, system)?;
    population.check(&setup)?;
    Ok((setup, population))
}

#[cfg(test)]
mod tests;
