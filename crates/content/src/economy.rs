//! The money of the content: `economy.toml`.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use sim::economy::setup::EconomySetup;
use sim::ledger::Amount;

use super::{ContentError, Goods, Names, read};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Economy {
    per_inhabitant: u64,
    per_firm: u64,
    treasury: u64,
    wage: u64,
    untaxed: u64,
    tax_percent: u32,
    price: BTreeMap<String, u64>,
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
        untaxed: Amount::new(economy.untaxed),
        tax_percent: economy.tax_percent,
        prices: prices.collect::<Result<_, ContentError>>()?,
    };
    setup.check(goods.goods.len())?;
    Ok(setup)
}

#[cfg(test)]
mod tests;
