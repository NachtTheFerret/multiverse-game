//! Proof that a world takes arrivals and departures during its life, run by hand.

use std::path::Path;

use content::ContentError;
use sim::matter::crew::Machine;
use sim::matter::setup::{Factory, ShipSetup};
use sim::matter::trip::Point;
use sim::matter::{PlaceId, ShipId};
use sim::people::PersonId;
use sim::photo::{self, PhotoError};
use sim::time::{GameTime, SECONDS_PER_DAY};
use sim::world::World;
use sim::world::changes::{ChangeError, Team};
use thiserror::Error;

use crate::people::{self, PeopleProofError};

// The days of the changes. A shorter run stops before the later ones.
const DEPARTURES: u64 = 30;
const ARRIVALS: u64 = 60;
const BUILDING: u64 = 90;
const NEW_SHIP: u64 = 120;
const DEMOLITION: u64 = 200;
const SCRAPPING: u64 = 250;
const LEAVING: usize = 50;
const ARRIVING: usize = 30;

/// Why the proof did not pass.
#[derive(Debug, Error)]
pub enum ChangesProofError {
    /// The run ends before the last change.
    #[error("FAILED: the run ends before the last change")]
    TooShort,
    /// The content files were refused.
    #[error(transparent)]
    Content(#[from] ContentError),
    /// Somebody is stuck or a total is wrong.
    #[error(transparent)]
    People(#[from] PeopleProofError),
    /// The world refused a change the content allows.
    #[error("FAILED: {0}")]
    Refused(#[from] ChangeError),
    /// The world could not be reloaded.
    #[error(transparent)]
    Photo(#[from] PhotoError),
    /// The content lacks something the proof copies.
    #[error("FAILED: the content has no {0} to copy")]
    Missing(&'static str),
    /// Two runs of the same history differ.
    #[error("FAILED: stopped and resumed, the world ends differently")]
    Differs,
}

// What the proof copies from the content to build new things.
struct Models {
    factory: Factory,
    ship: ShipSetup,
}

fn change(world: &mut World, day: u64, models: &Models) -> Result<(), ChangeError> {
    match day {
        DEPARTURES => {
            let leaving: Vec<PersonId> = world.people().ids().take(LEAVING).collect();
            for person in leaving {
                world.remove_inhabitant(person)?;
            }
        }
        ARRIVALS => {
            // Homes are only on some places: newcomers go where the first inhabitants live.
            let mut places: Vec<PlaceId> = world
                .people()
                .ids()
                .map(|id| world.people().place_of(id))
                .collect();
            places.sort_unstable();
            places.dedup();
            for place in places.iter().cycle().take(ARRIVING) {
                world.add_inhabitant(*place)?;
            }
        }
        BUILDING => {
            let team = Team {
                at: Point::default(),
                crew: 5,
            };
            world.add_factory(models.factory.clone(), Some(team))?;
        }
        NEW_SHIP => {
            world.add_ship(models.ship.clone())?;
        }
        DEMOLITION => world.remove_machine(Machine::Factory(0))?,
        SCRAPPING => world.remove_ship(ShipId::new(0))?,
        _ => {}
    }
    Ok(())
}

// Runs the history once; `reload` stops the world every day and loads it from its photo.
fn live(seed: u64, days: u64, content: &Path, reload: bool) -> Result<Lived, ChangesProofError> {
    let (setup, population) = content::load_inhabited(content)?;
    let models = Models {
        factory: setup
            .factories
            .first()
            .cloned()
            .ok_or(ChangesProofError::Missing("factory"))?,
        ship: setup
            .ships
            .first()
            .cloned()
            .ok_or(ChangesProofError::Missing("ship"))?,
    };
    let mut world =
        World::with_inhabitants(seed, setup, population).map_err(PeopleProofError::from)?;
    let mut worst = vec![0; world.people().need_kinds().len()];
    for day in 1..=days {
        world.run_until(GameTime::from_seconds(day * SECONDS_PER_DAY));
        people::check_day(&world, day, &mut worst)?;
        change(&mut world, day, &models)?;
        if reload {
            world = photo::load(&photo::take(&world))?;
        }
    }
    Ok(Lived { world, worst })
}

struct Lived {
    world: World,
    worst: Vec<u64>,
}

/// Runs the content with arrivals and departures, twice, and returns the report.
pub fn run(seed: u64, days: u64, content: &Path) -> Result<String, ChangesProofError> {
    if days <= SCRAPPING {
        return Err(ChangesProofError::TooShort);
    }
    let straight = live(seed, days, content, false)?;
    let resumed = live(seed, days, content, true)?;
    if photo::fingerprint(&straight.world) != photo::fingerprint(&resumed.world) {
        return Err(ChangesProofError::Differs);
    }
    Ok(format!(
        "day {DEPARTURES}: {LEAVING} inhabitants leave; day {ARRIVALS}: {ARRIVING} arrive\n\
         day {BUILDING}: a factory is built; day {NEW_SHIP}: a ship is added\n\
         day {DEMOLITION}: a factory is pulled down; day {SCRAPPING}: a ship leaves\n\
         {}\n\
         stopped and resumed every day, the world ends the same",
        people::report(seed, days, &straight.world, &straight.worst)
    ))
}

#[cfg(test)]
mod tests;
