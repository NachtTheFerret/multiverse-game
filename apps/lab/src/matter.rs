//! Proof that ore dug in the belt becomes metal on a planet, run by hand.

use std::fmt::Write;
use std::path::Path;

use content::ContentError;
use sim::matter::setup::SetupError;
use sim::matter::ship::State;
use sim::matter::{MatterError, ShipId};
use sim::time::{GameTime, SECONDS_PER_DAY};
use sim::world::World;
use thiserror::Error;

// Names of the test content this proof is about.
const ORE: &str = "ore";
const METAL: &str = "metal";

/// Why the proof did not pass.
#[derive(Debug, Error)]
pub enum MatterProofError {
    /// The content files were refused.
    #[error(transparent)]
    Content(#[from] ContentError),
    /// The world refused the content.
    #[error(transparent)]
    Setup(#[from] SetupError),
    /// The content lacks a good this proof follows.
    #[error("the content has no good named {0}")]
    NoGood(&'static str),
    /// The totals are wrong on a day.
    #[error("FAILED: on day {day}, {error}")]
    Wrong {
        /// Day of the world, from 1.
        day: u64,
        /// What does not add up.
        error: MatterError,
    },
    /// Nothing went all the way.
    #[error("FAILED: no metal was made from ore carried by ship")]
    NoMetal,
}

/// Runs the world of the content day by day, checks the totals and returns the report.
pub fn run(seed: u64, days: u64, content: &Path) -> Result<String, MatterProofError> {
    let mut world = World::with_matter(seed, content::load(content)?)?;
    let find = |name| world.matter().good_named(name);
    let ore = find(ORE).ok_or(MatterProofError::NoGood(ORE))?;
    let metal = find(METAL).ok_or(MatterProofError::NoGood(METAL))?;
    let ships: Vec<ShipId> = (0..world.matter().ships().len()).map(ShipId::new).collect();
    let mut most_on_the_way = 0;

    for day in 1..=days {
        world.run_until(GameTime::from_seconds(day * SECONDS_PER_DAY));
        let matter = world.matter();
        matter
            .check()
            .map_err(|error| MatterProofError::Wrong { day, error })?;
        let on_the_way = ships.iter().map(|&ship| matter.cargo(ship, ore).units());
        most_on_the_way = most_on_the_way.max(on_the_way.sum());
    }

    let matter = world.matter();
    let made = matter.produced(metal).units();
    if made == 0 || most_on_the_way == 0 {
        return Err(MatterProofError::NoMetal);
    }
    let names: Vec<&str> = matter.places().collect();
    let mut report = format!(
        "seed {seed}, {days} days\n\
         ore dug: {dug}, metal made: {made}, most ore on its way at once: {most_on_the_way}\n",
        dug = matter.extracted(ore).units(),
    );
    for &number in &ships {
        let ship = &matter.ships()[number.index()];
        let at = matter.position(number, world.now());
        let state = match ship.state() {
            State::Docked(place) => format!("waits at {}", names[place.index()]),
            State::Gone { from, .. } => format!("left from {}", names[from.index()]),
            State::Travelling(trip) => format!(
                "goes from {} to {}, arrives on day {}",
                names[trip.from.index()],
                names[trip.to.index()],
                trip.arrives.seconds() / SECONDS_PER_DAY + 1,
            ),
        };
        writeln!(
            report,
            "{}: {state}, now at ({}, {}), {} ore aboard",
            ship.name(),
            at.x,
            at.y,
            matter.cargo(number, ore).units(),
        )
        .expect("writing to a text cannot fail");
    }
    report.push_str("PASSED: every total was exact every day, cargo on its way included");
    Ok(report)
}

#[cfg(test)]
mod tests;
