//! A year of the world with money, to look at prices, wages and who goes without.

use std::fmt::Write;
use std::path::Path;

use content::ContentError;
use sim::economy::setup::EconomyError;
use sim::matter::{MatterError, PlaceId};
use sim::people::profile::NeedId;
use sim::time::{GameTime, SECONDS_PER_DAY};
use sim::world::World;
use thiserror::Error;

/// Why the run failed.
#[derive(Debug, Error)]
pub enum EconomyRunError {
    /// The content files were refused.
    #[error(transparent)]
    Content(#[from] ContentError),
    /// The world refused the content.
    #[error(transparent)]
    Economy(#[from] EconomyError),
    /// A total is wrong.
    #[error("FAILED: {0}")]
    Wrong(#[from] MatterError),
}

/// Runs the world of the content with its money and tells how it went.
pub fn run(seed: u64, days: u64, content: &Path) -> Result<String, EconomyRunError> {
    let (setup, population) = content::load_inhabited(content)?;
    let goods = setup.goods.clone();
    let money = content::load_economy(content)?;
    let mut world = World::with_economy(seed, setup, population, money)?;
    let mut report = format!("seed {seed}, {days} days\n");
    for day in 1..=days {
        world.run_until(GameTime::from_seconds(day * SECONDS_PER_DAY));
        world.matter().check()?;
        if day % 28 == 0 {
            report.push_str(&line(&world, day, &goods));
        }
    }
    report.push_str("PASSED: every total was exact every day");
    Ok(report)
}

// One month in a line: posts, money and the last prices.
fn line(world: &World, day: u64, goods: &[String]) -> String {
    let (matter, people) = (world.matter(), world.people());
    let economy = world.economy().expect("born with one");
    let now = world.now();
    let posts = people
        .ids()
        .filter(|&id| people.person(id).job().is_some())
        .count();
    // Who has been waiting more than two days for something.
    let without = people
        .ids()
        .filter(|&id| {
            (0..people.need_kinds().len())
                .any(|need| people.waiting_for(id, NeedId::new(need), now) > 2 * SECONDS_PER_DAY)
        })
        .count();
    let purses: u64 = people
        .ids()
        .map(|id| economy.purse(matter, id).units())
        .sum();
    let mut line = format!(
        "day {day}: posts {posts}, went without {without}, purses {purses}, treasury {}",
        economy.treasury(matter).units()
    );
    for (number, name) in goods.iter().enumerate() {
        let good = sim::matter::setup::good(number);
        let paid: Vec<String> = (0..matter.places().count())
            .filter_map(|place| economy.last_price(PlaceId::new(place), good))
            .map(|price| price.amount.units().to_string())
            .collect();
        if !paid.is_empty() {
            write!(line, ", {name} {}", paid.join("/")).expect("writing to a text cannot fail");
        }
    }
    line.push('\n');
    line
}
