//! The money and first prices a world is born with, checked before anything uses it.

use thiserror::Error;

use crate::ledger::Amount;
use crate::people::setup::PopulationError;

// Far from the largest total the accounts can count, even shared between everyone.
const LARGEST: u64 = 1_000_000_000;

/// The share of money of each holder at birth. No more is ever made.
#[derive(Debug, Clone)]
pub struct EconomySetup {
    /// What each inhabitant holds.
    pub per_inhabitant: Amount,
    /// What each company holds.
    pub per_firm: Amount,
    /// What the public treasury holds.
    pub treasury: Amount,
    /// What one unit of each good is first asked for, by rank of good.
    pub prices: Vec<Amount>,
}

/// Why an economy was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum EconomyError {
    /// The inhabitants or the matter were refused.
    #[error(transparent)]
    Population(#[from] PopulationError),
    /// A sum is too large, or a price is zero.
    #[error("{0} has a sum of money out of bounds")]
    OutOfBounds(&'static str),
    /// Not one price for each good.
    #[error("the prices do not match the goods")]
    Prices,
}

impl EconomySetup {
    /// Refuses sums too large to be counted once added up, and prices that do not fit the goods.
    pub fn check(&self, goods: usize) -> Result<(), EconomyError> {
        if self.prices.len() != goods {
            return Err(EconomyError::Prices);
        }
        let price = |sum: &Amount| (1..=LARGEST).contains(&sum.units());
        if !self.prices.iter().all(price) {
            return Err(EconomyError::OutOfBounds("a price"));
        }
        let sums = [
            ("an inhabitant", self.per_inhabitant),
            ("a company", self.per_firm),
            ("the treasury", self.treasury),
        ];
        match sums.iter().find(|(_, sum)| sum.units() > LARGEST) {
            Some(&(holder, _)) => Err(EconomyError::OutOfBounds(holder)),
            None => Ok(()),
        }
    }
}
