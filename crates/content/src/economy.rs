//! The money of the content: `economy.toml`.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use sim::economy::setup::EconomySetup;
use sim::ledger::Amount;
use sim::matter::setup::good;
use sim::matter::upkeep::Upkeep;

use super::{ContentError, Goods, Names, read};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Economy {
    per_inhabitant: u64,
    per_firm: u64,
    treasury: u64,
    wage: u64,
    // Left out, a world has no minimum wage.
    #[serde(default)]
    minimum_wage: u64,
    untaxed: u64,
    tax_percent: u32,
    upkeep: UpkeepFile,
    price: BTreeMap<String, u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpkeepFile {
    part: String,
    machine_days: u64,
    ship_trips: u64,
}

/// Reads the money and first prices of the content. Every good needs a price.
pub fn load_economy(folder: &Path) -> Result<EconomySetup, ContentError> {
    let goods: Goods = read(folder, "goods.toml")?;
    let economy: Economy = read(folder, "economy.toml")?;
    let names = Names::new("good", goods.goods.iter())?;
    for name in economy.price.keys() {
        names.rank(name)?;
    }
    let prices = goods.goods.iter().map(|good| {
        let price = economy.price.get(good);
        let price = price.ok_or_else(|| ContentError::Unknown {
            kind: "price",
            name: good.clone(),
        })?;
        Ok(Amount::new(*price))
    });
    let setup = EconomySetup {
        per_inhabitant: Amount::new(economy.per_inhabitant),
        per_firm: Amount::new(economy.per_firm),
        treasury: Amount::new(economy.treasury),
        wage: Amount::new(economy.wage),
        minimum_wage: Amount::new(economy.minimum_wage),
        untaxed: Amount::new(economy.untaxed),
        tax_percent: economy.tax_percent,
        upkeep: Some(Upkeep {
            part: good(names.rank(&economy.upkeep.part)?),
            machine_days: economy.upkeep.machine_days,
            ship_trips: economy.upkeep.ship_trips,
        }),
        prices: prices.collect::<Result<_, ContentError>>()?,
    };
    setup.check(goods.goods.len())?;
    Ok(setup)
}

#[cfg(test)]
mod tests;
