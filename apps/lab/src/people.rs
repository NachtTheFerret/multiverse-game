//! Proof that inhabitants live a year without anyone getting stuck, run by hand.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;

use content::ContentError;
use sim::ledger::GoodId;
use sim::people::profile::{NeedId, Satisfaction};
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
        /// The name of the need.
        what: String,
        /// For how long.
        hours: u64,
    },
}

/// Runs the inhabited world of the content day by day, checks everyone and returns the report.
pub fn run(seed: u64, days: u64, content: &Path) -> Result<String, PeopleProofError> {
    let (setup, population) = content::load_inhabited(content)?;
    let mut world = World::with_inhabitants(seed, setup, population)?;
    // The longest wait of anyone, for each need.
    let mut worst = vec![0; world.people().need_kinds().len()];

    for day in 1..=days {
        world.run_until(GameTime::from_seconds(day * SECONDS_PER_DAY));
        check_day(&world, day, &mut worst)?;
    }
    Ok(report(seed, days, &world, &worst))
}

/// Checks that the totals are exact and that nobody is stuck, and keeps the longest waits.
pub(crate) fn check_day(
    world: &World,
    day: u64,
    worst: &mut [u64],
) -> Result<(), PeopleProofError> {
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
        for (rank, worst) in worst.iter_mut().enumerate() {
            let need = NeedId::new(rank);
            let without = people.longest_without(id, need, now);
            if without > LONGEST {
                return Err(PeopleProofError::Without {
                    day,
                    person,
                    what: people.need_kinds()[rank].name.clone(),
                    hours: without / SECONDS_PER_HOUR,
                });
            }
            *worst = without.max(*worst);
        }
    }
    Ok(())
}

/// The report of a world that passed every day.
pub(crate) fn report(seed: u64, days: u64, world: &World, worst: &[u64]) -> String {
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
        if people.is_closed(rank) {
            continue;
        }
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
    let kinds = people.need_kinds();
    // Two needs may take the same good: it is counted once.
    let goods: BTreeSet<GoodId> = kinds
        .iter()
        .filter_map(|kind| match kind.by {
            Satisfaction::Take(good) => Some(good),
            Satisfaction::Rest { .. } => None,
        })
        .collect();
    let taken: Vec<String> = goods
        .into_iter()
        .map(|good| {
            let name = matter.good_name(good).unwrap_or("?");
            format!("{name}: {}", matter.consumed(good).units())
        })
        .collect();
    let waits: Vec<String> = kinds
        .iter()
        .zip(worst)
        .map(|(kind, seconds)| format!("{} {} h", kind.name, seconds / SECONDS_PER_HOUR))
        .collect();
    writeln!(report, "consumed: {}", taken.join(", ")).expect("writing to a text cannot fail");
    writeln!(report, "longest anyone went without: {}", waits.join(", "))
        .expect("writing to a text cannot fail");
    report.push_str("PASSED: nobody was stuck and every total was exact every day");
    report
}

#[cfg(test)]
mod tests;
