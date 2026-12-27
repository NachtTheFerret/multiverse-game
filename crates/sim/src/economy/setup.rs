//! The money a world is born with, checked before anything uses it.

use thiserror::Error;

use crate::ledger::Amount;
use crate::people::setup::PopulationError;

// Far from the largest total the accounts can count, even shared between everyone.
const LARGEST: u64 = 1_000_000_000;

/// The share of money of each holder at birth. No more is ever made.
#[derive(Debug, Clone, Copy)]
pub struct Money {
    /// What each inhabitant holds.
    pub per_inhabitant: Amount,
    /// What each company holds.
    pub per_firm: Amount,
    /// What the public treasury holds.
    pub treasury: Amount,
}

/// Why an economy was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum EconomyError {
    /// The inhabitants or the matter were refused.
    #[error(transparent)]
    Population(#[from] PopulationError),
    /// A sum is too large.
    #[error("{0} has a sum of money out of bounds")]
    OutOfBounds(&'static str),
}

impl Money {
    /// Refuses sums too large to be counted once added up.
    pub fn check(&self) -> Result<(), EconomyError> {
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
