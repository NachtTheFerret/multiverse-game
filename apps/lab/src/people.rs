//! Proof that inhabitants live a year without anyone getting stuck, run by hand.

use std::fmt::Write;
use std::path::Path;

use content::ContentError;
use sim::people::needs::Need;
use sim::people::setup::{PopulationError, SHIFTS};
use sim::time::{GameTime, SECONDS_PER_DAY};
use sim::world::World;
use thiserror::Error;

// Set before any run, never after: the longest anyone may go without water, food or sleep.
const LONGEST: u64 = 2 * SECONDS_PER_DAY;
const SECONDS_PER_HOUR: u64 = SECONDS_PER_DAY / 24;

/// Why the proof did not pass.
#[derive(Debug, Error)]
pub enum PeopleProofError {
    /// The content files were refused.
    #[error(transparent)]
    Content(#[from] ContentError),
    /// The world refused the content.
    #[error(transparent)]
    Population(#[from] PopulationError),
    /// The totals are wrong on a day.
    #[error("FAILED: on day {day}, {error}")]
    Wrong {
        /// Day of the world, from 1.
        day: u64,
        /// What does not add up.
        error: sim::matter::MatterError,
    },
    /// An inhabitant has nothing left to do.
    #[error("FAILED: on day {day}, inhabitant {person} has nothing planned")]
    NothingPlanned {
        /// Day of the world, from 1.
        day: u64,
        /// Who.
        person: usize,
    },
    /// An inhabitant went too long without something.
    #[error("FAILED: on day {day}, inhabitant {person} has gone {hours} hours without {what}")]
    Without {
        /// Day of the world, from 1.
        day: u64,
        /// Who.
        person: usize,
        /// Water, food or sleep.
        what: &'static str,
        /// For how long.
        hours: u64,
    },
}

fn name(need: Need) -> &'static str {
    match need {
        Need::Water => "water",
        Need::Food => "food",
        Need::Rest => "sleep",
    }
}

/// Runs the inhabited world of the content day by day, checks everyone and returns the report.
pub fn run(seed: u64, days: u64, content: &Path) -> Result<String, PeopleProofError> {
    let (setup, population) = content::load_inhabited(content)?;
    let mut world = World::with_inhabitants(seed, setup, population)?;
    // The longest wait of anyone, for water, food and sleep.
    let mut worst = [0; 3];

    for day in 1..=days {
        world.run_until(GameTime::from_seconds(day * SECONDS_PER_DAY));
        let now = world.now();
        world
            .matter()
            .check()
            .map_err(|error| PeopleProofError::Wrong { day, error })?;
        let people = world.people();
        for id in people.ids() {
            let person = id.index();
            if people.person(id).until() < now {
                return Err(PeopleProofError::NothingPlanned { day, person });
            }
            for (need, worst) in Need::ALL.into_iter().zip(&mut worst) {
                let without = people.longest_without(id, need, now);
                if without > LONGEST {
                    return Err(PeopleProofError::Without {
                        day,
                        person,
                        what: name(need),
                        hours: without / SECONDS_PER_HOUR,
                    });
                }
                *worst = without.max(*worst);
            }
        }
    }
    Ok(report(seed, days, &world, worst))
}

fn report(seed: u64, days: u64, world: &World, worst: [u64; 3]) -> String {
    let (matter, people) = (world.matter(), world.people());
    let everyone = people.ids().count();
    let places: Vec<&str> = matter.places().collect();
    let posts: Vec<usize> = people
        .ids()
        .filter_map(|id| people.person(id).job())
        .map(|job| job.workplace)
        .collect();
    let mut report = format!(
        "seed {seed}, {days} days\n\
         inhabitants: {everyone}, with a post: {with}\n",
        with = posts.len(),
    );
    for (rank, work) in people.workplaces().iter().enumerate() {
        let good = matter.output_of(work.machine);
        writeln!(
            report,
            "{} at {}: {} of {} posts held",
            matter.good_name(good).unwrap_or("?"),
            places[matter.place_of(work.machine).index()],
            posts.iter().filter(|&&held| held == rank).count(),
            work.crew * SHIFTS,
        )
        .expect("writing to a text cannot fail");
    }
    if let Some((water, food)) = people.consumed_goods() {
        writeln!(
            report,
            "water drunk: {}, food eaten: {}",
            matter.consumed(water).units(),
            matter.consumed(food).units(),
        )
        .expect("writing to a text cannot fail");
    }
    let [water, food, sleep] = worst.map(|seconds| seconds / SECONDS_PER_HOUR);
    writeln!(
        report,
        "longest anyone went without: water {water} h, food {food} h, sleep {sleep} h"
    )
    .expect("writing to a text cannot fail");
    report.push_str("PASSED: nobody was stuck and every total was exact every day");
    report
}

#[cfg(test)]
mod tests;
