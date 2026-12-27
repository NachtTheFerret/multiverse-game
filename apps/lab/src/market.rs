//! The proof of the markets: two identical worlds, and in one the ore mine is cut in half.
//! Metal must get dearer, then others must react.

use std::path::Path;

use content::ContentError;
use sim::economy::setup::EconomyError;
use sim::ledger::Quantity;
use sim::matter::crew::Machine;
use sim::matter::setup::{Setup, good};
use sim::matter::{MatterError, PlaceId};
use sim::time::{GameTime, SECONDS_PER_DAY};
use sim::world::World;
use sim::world::changes::ChangeError;
use thiserror::Error;

// Set before the first run, and not to be moved to make it pass.
const BEFORE_THE_CUT: u64 = 182;
const MEASURED: u64 = 90;
// Metal at least 20% dearer.
const METAL_PERCENT: u64 = 120;
// Then parts at least 10% dearer, or 10% fewer parts made.
const PARTS_DEARER_PERCENT: u64 = 110;
const PARTS_FEWER_PERCENT: u64 = 90;

/// Why the proof failed.
#[derive(Debug, Error)]
pub enum MarketError {
    /// The content files were refused.
    #[error(transparent)]
    Content(#[from] ContentError),
    /// The world refused the content.
    #[error(transparent)]
    Economy(#[from] EconomyError),
    /// The mine could not be cut.
    #[error(transparent)]
    Change(#[from] ChangeError),
    /// A total is wrong.
    #[error("FAILED: {0}")]
    Wrong(#[from] MatterError),
    /// The content lacks what the proof looks at.
    #[error("the content has no {0}")]
    Missing(&'static str),
    /// The markets did not answer as they should.
    #[error("{0}FAILED")]
    Unmet(String),
}

// What the proof looks at.
struct Watched {
    mine: Machine,
    mine_yield: u64,
    metal: usize,
    parts: usize,
    // Where metal and parts are made.
    metal_at: PlaceId,
    parts_at: PlaceId,
}

// The sums over the measured days.
#[derive(Default)]
struct Measure {
    metal_price: u64,
    parts_price: u64,
    parts_made: u64,
}

/// Runs both worlds and compares them.
pub fn run(seed: u64, content: &Path) -> Result<String, MarketError> {
    let (setup, _) = content::load_inhabited(content)?;
    let watched = watched(&setup)?;
    let whole = measure(seed, content, &watched, false)?;
    let cut = measure(seed, content, &watched, true)?;
    let price = |sum: u64| sum / MEASURED;
    let report = format!(
        "seed {seed}, mine cut on day {BEFORE_THE_CUT}, then {MEASURED} days\n\
         metal price: {} whole, {} cut\n\
         parts price: {} whole, {} cut\n\
         parts made: {} whole, {} cut\n",
        price(whole.metal_price),
        price(cut.metal_price),
        price(whole.parts_price),
        price(cut.parts_price),
        whole.parts_made,
        cut.parts_made,
    );
    if passes(&whole, &cut) {
        Ok(report + "PASSED: metal got dearer, then others reacted")
    } else {
        Err(MarketError::Unmet(report))
    }
}

// Against nothing, nothing is dearer nor fewer: a proof needs something to compare with.
fn passes(whole: &Measure, cut: &Measure) -> bool {
    let dearer = |cut: u64, whole: u64, percent: u64| whole > 0 && cut * 100 >= whole * percent;
    let metal = dearer(cut.metal_price, whole.metal_price, METAL_PERCENT);
    let fewer =
        whole.parts_made > 0 && cut.parts_made * 100 <= whole.parts_made * PARTS_FEWER_PERCENT;
    let parts_dearer = dearer(cut.parts_price, whole.parts_price, PARTS_DEARER_PERCENT);
    metal && (parts_dearer || fewer)
}

fn watched(setup: &Setup) -> Result<Watched, MarketError> {
    let rank = |name: &'static str| {
        let found = setup.goods.iter().position(|good| good == name);
        found.ok_or(MarketError::Missing(name))
    };
    let (ore, metal, parts) = (rank("ore")?, rank("metal")?, rank("parts")?);
    let made_at = |wanted: usize, name| {
        let mut factories = setup.factories.iter();
        let factory = factories.find(|f| setup.recipes[f.recipe].output.0 == good(wanted));
        factory.map(|f| f.place).ok_or(MarketError::Missing(name))
    };
    let mut extractors = setup.extractors.iter().enumerate();
    let (mine, extractor) = extractors
        .find(|(_, e)| setup.deposits[e.deposit].good == good(ore))
        .ok_or(MarketError::Missing("ore mine"))?;
    Ok(Watched {
        mine: Machine::Extractor(mine),
        mine_yield: extractor.per_cycle.units(),
        metal,
        parts,
        metal_at: made_at(metal, "metal factory")?,
        parts_at: made_at(parts, "parts factory")?,
    })
}

fn measure(
    seed: u64,
    content: &Path,
    watched: &Watched,
    cut: bool,
) -> Result<Measure, MarketError> {
    let (setup, population) = content::load_inhabited(content)?;
    let money = content::load_economy(content)?;
    let mut world = World::with_economy(seed, setup, population, money)?;
    let mut measure = Measure::default();
    let mut made_before = 0;
    for day in 1..=BEFORE_THE_CUT + MEASURED {
        world.run_until(GameTime::from_seconds(day * SECONDS_PER_DAY));
        world.matter().check()?;
        let made = world.matter().produced(good(watched.parts)).units();
        if day == BEFORE_THE_CUT {
            made_before = made;
            if cut {
                world.change_yield(watched.mine, Quantity::new(watched.mine_yield / 2))?;
            }
        } else if day > BEFORE_THE_CUT {
            let economy = world.economy().expect("born with one");
            let price = |place, rank| economy.going_price(place, good(rank)).units();
            measure.metal_price += price(watched.metal_at, watched.metal);
            measure.parts_price += price(watched.parts_at, watched.parts);
            measure.parts_made = made - made_before;
        }
    }
    Ok(measure)
}

#[cfg(test)]
mod tests;
