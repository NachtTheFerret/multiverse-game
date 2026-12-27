//! Proof that the accounts add up after a great many operations, run by hand.

use sim::ledger::{
    AccountId, Amount, CurrencyId, GoodId, Imbalance, Ledger, LedgerError, Movement, Quantity,
    Sink, Source,
};
use sim::random::{Randomness, Stream};
use thiserror::Error;

const ACCOUNTS: u32 = 20;
// Test goods, known by their number only: none of them is game content.
const GOODS: u16 = 10;
const CURRENCY: CurrencyId = CurrencyId::new(0);
const SHARE: u64 = 1_000;

/// Why the proof did not pass.
#[derive(Debug, Error)]
pub enum AccountsError {
    /// The accounts could not be opened.
    #[error(transparent)]
    Ledger(#[from] LedgerError),
    /// The totals are wrong after an operation.
    #[error("FAILED: after operation {operation}, {imbalance}")]
    Wrong {
        /// Number of the operation, from 1.
        operation: u64,
        /// What does not add up.
        imbalance: Imbalance,
    },
    /// A refused operation left something behind.
    #[error("FAILED: operation {0} was refused but changed the accounts")]
    Changed(u64),
}

/// Applies random operations, checks the totals after each and returns the report.
pub fn run(seed: u64, operations: u64) -> Result<String, AccountsError> {
    let shares = [(CURRENCY, Amount::new(SHARE)); ACCOUNTS as usize];
    let mut ledger = Ledger::new(&shares)?;
    let accounts: Vec<AccountId> = ledger.accounts().collect();
    let mut chance = Randomness::new(seed);
    let mut refused: u64 = 0;

    for operation in 1..=operations {
        let movements = draw_operation(&mut chance, &accounts);
        let before = ledger.clone();
        if ledger.apply(&movements).is_err() {
            refused += 1;
            if ledger != before {
                return Err(AccountsError::Changed(operation));
            }
        }
        ledger
            .check_totals()
            .map_err(|imbalance| AccountsError::Wrong {
                operation,
                imbalance,
            })?;
    }

    let money: u64 = accounts
        .iter()
        .map(|&account| ledger.money(account, CURRENCY).units())
        .sum();
    Ok(format!(
        "seed {seed}, {operations} operations: {applied} applied, {refused} refused\n\
         money at birth: {birth}, money now: {money}\n\
         PASSED: every total was exact after every operation",
        applied = operations - refused,
        birth = SHARE * u64::from(ACCOUNTS),
    ))
}

// One to three movements, often asking for more than an account holds.
fn draw_operation(chance: &mut Randomness, accounts: &[AccountId]) -> Vec<Movement> {
    let count = draw(chance, 3) + 1;
    (0..count)
        .map(|_| draw_movement(chance, accounts))
        .collect()
}

fn draw_movement(chance: &mut Randomness, accounts: &[AccountId]) -> Movement {
    let kind = draw(chance, 4);
    let from = accounts[draw(chance, ACCOUNTS) as usize];
    let to = accounts[draw(chance, ACCOUNTS) as usize];
    let good = GoodId::new(draw_good(chance));
    let quantity = Quantity::new(u64::from(draw(chance, 100)));
    match kind {
        0 => Movement::Pay {
            from,
            to,
            currency: CURRENCY,
            amount: Amount::new(u64::from(draw(chance, 1_000))),
        },
        1 => Movement::Deliver {
            from,
            to,
            good,
            quantity,
        },
        2 => Movement::Create {
            to,
            good,
            quantity,
            source: Source::Test,
        },
        _ => Movement::Destroy {
            from,
            good,
            quantity,
            sink: Sink::Test,
        },
    }
}

fn draw_good(chance: &mut Randomness) -> u16 {
    let number = draw(chance, u32::from(GOODS));
    u16::try_from(number).expect("a draw below a number of goods is one too")
}

// The lab has its own chance, apart from any world: the placeholder stream will do.
fn draw(chance: &mut Randomness, bound: u32) -> u32 {
    chance.below(Stream::TestPulse, bound)
}

#[cfg(test)]
mod tests;
