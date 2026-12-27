//! The accounts: who holds how much money and goods.
//!
//! Money is shared out once, when the ledger is born: no method creates or destroys it
//! afterwards. Goods appear only through a named source and disappear only through a named
//! sink. Everything else moves from one account to another.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// An account. Numbers are never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct AccountId(u64);

/// A currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CurrencyId(u16);

impl CurrencyId {
    /// The currency of that number.
    pub const fn new(number: u16) -> Self {
        Self(number)
    }
}

/// A kind of good.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct GoodId(u16);

impl GoodId {
    /// The good of that number.
    pub const fn new(number: u16) -> Self {
        Self(number)
    }

    /// Its number, to look it up in a list of goods.
    pub fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// A sum of money, in the smallest unit of its currency.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Amount(u64);

impl Amount {
    /// That many units of money.
    pub const fn new(units: u64) -> Self {
        Self(units)
    }

    /// The number of units.
    pub const fn units(self) -> u64 {
        self.0
    }
}

/// A count of goods, in whole units.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Quantity(u64);

impl Quantity {
    /// That many units of a good.
    pub const fn new(units: u64) -> Self {
        Self(units)
    }

    /// The number of units.
    pub const fn units(self) -> u64 {
        self.0
    }
}

/// Where new goods come from. Each rule that creates goods adds its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Source {
    /// The placeholder used until real rules exist.
    Test,
    /// Taken out of a deposit.
    Deposit,
    /// Made by a factory.
    Production,
    /// Held by an inhabitant from their birth, in a world where goods have owners.
    Birth,
}

/// Where goods go when they disappear. Each rule that destroys goods adds its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Sink {
    /// The placeholder used until real rules exist.
    Test,
    /// Burnt by a ship on its way.
    Travel,
    /// Used up by a factory.
    Production,
    /// Eaten or drunk by an inhabitant.
    Living,
    /// Taken away by an inhabitant who left the world.
    Departure,
    /// Used up to keep a machine or ship working.
    Upkeep,
}

/// One movement of an operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Movement {
    /// Money goes from one account to another.
    Pay {
        /// Who pays.
        from: AccountId,
        /// Who is paid.
        to: AccountId,
        /// The currency paid.
        currency: CurrencyId,
        /// The sum paid.
        amount: Amount,
    },
    /// Goods go from one account to another.
    Deliver {
        /// Who gives.
        from: AccountId,
        /// Who receives.
        to: AccountId,
        /// The good given.
        good: GoodId,
        /// How much of it.
        quantity: Quantity,
    },
    /// Goods appear in an account.
    Create {
        /// Who receives.
        to: AccountId,
        /// The good created.
        good: GoodId,
        /// How much of it.
        quantity: Quantity,
        /// Where it comes from.
        source: Source,
    },
    /// Goods of an account disappear.
    Destroy {
        /// Who loses them.
        from: AccountId,
        /// The good destroyed.
        good: GoodId,
        /// How much of it.
        quantity: Quantity,
        /// Where it goes.
        sink: Sink,
    },
}

/// Why an operation was refused. A refused operation changes nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum LedgerError {
    /// The account was never opened.
    #[error("unknown account {0:?}")]
    UnknownAccount(AccountId),
    /// The account does not hold the money it should pay.
    #[error("not enough money in {0:?}")]
    NotEnoughMoney(AccountId),
    /// The account does not hold the goods it should give or lose.
    #[error("not enough goods in {0:?}")]
    NotEnoughGoods(AccountId),
    /// A total would no longer fit in a number.
    #[error("a total would be too large to be counted")]
    TooLarge,
}

/// The accounts no longer add up: it can only be a bug.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum Imbalance {
    /// The accounts do not hold the money shared out at birth.
    #[error("the money of {0:?} does not add up")]
    Money(CurrencyId),
    /// The accounts do not hold what was created minus what was destroyed.
    #[error("the total of {0:?} does not add up")]
    Goods(GoodId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
enum Asset {
    Money(CurrencyId),
    Good(GoodId),
}

// What an operation would change, kept aside until all its movements are accepted.
#[derive(Default)]
struct Draft {
    balances: BTreeMap<(AccountId, Asset), u64>,
    created: BTreeMap<(GoodId, Source), u64>,
    destroyed: BTreeMap<(GoodId, Sink), u64>,
}

/// Every account of the world and the totals they must add up to.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    opened: u64,
    // An empty balance is not stored, so that equal ledgers are equal in memory.
    balances: BTreeMap<(AccountId, Asset), u64>,
    money_at_birth: BTreeMap<CurrencyId, u64>,
    created: BTreeMap<(GoodId, Source), u64>,
    destroyed: BTreeMap<(GoodId, Sink), u64>,
}

impl Ledger {
    /// Opens one account for each share of the money of the world, in the order given.
    /// This is the only moment money appears.
    pub fn new(shares: &[(CurrencyId, Amount)]) -> Result<Self, LedgerError> {
        let mut ledger = Self::default();
        for &(currency, amount) in shares {
            let account = ledger.open_account();
            let total = ledger.money_at_birth.entry(currency).or_default();
            *total = total.checked_add(amount.0).ok_or(LedgerError::TooLarge)?;
            ledger.set(account, Asset::Money(currency), amount.0);
        }
        Ok(ledger)
    }

    /// Opens an empty account.
    pub fn open_account(&mut self) -> AccountId {
        let account = AccountId(self.opened);
        self.opened += 1;
        account
    }

    /// Every account, oldest first.
    pub fn accounts(&self) -> impl Iterator<Item = AccountId> + use<> {
        (0..self.opened).map(AccountId)
    }

    /// The money an account holds in a currency.
    pub fn money(&self, account: AccountId, currency: CurrencyId) -> Amount {
        Amount(self.balance(account, Asset::Money(currency)))
    }

    /// The units of a good an account holds.
    pub fn goods(&self, account: AccountId, good: GoodId) -> Quantity {
        Quantity(self.balance(account, Asset::Good(good)))
    }

    /// What a source has created of a good since the birth of the ledger.
    pub fn created(&self, good: GoodId, source: Source) -> Quantity {
        Quantity(self.created.get(&(good, source)).copied().unwrap_or(0))
    }

    /// What a sink has destroyed of a good since the birth of the ledger.
    pub fn destroyed(&self, good: GoodId, sink: Sink) -> Quantity {
        Quantity(self.destroyed.get(&(good, sink)).copied().unwrap_or(0))
    }

    /// Applies all the movements of an operation, in order, or none of them.
    pub fn apply(&mut self, movements: &[Movement]) -> Result<(), LedgerError> {
        let mut draft = Draft::default();
        for &movement in movements {
            self.prepare(&mut draft, movement)?;
        }
        for ((account, asset), units) in draft.balances {
            self.set(account, asset, units);
        }
        self.created.extend(draft.created);
        self.destroyed.extend(draft.destroyed);
        Ok(())
    }

    /// Adds up every account and compares with what should exist.
    pub fn check_totals(&self) -> Result<(), Imbalance> {
        // Wider numbers: a wrong ledger must be reported, not overflow while being added up.
        let mut gaps: BTreeMap<Asset, i128> = BTreeMap::new();
        for (&(_, asset), &units) in &self.balances {
            *gaps.entry(asset).or_default() += i128::from(units);
        }
        for (&currency, &units) in &self.money_at_birth {
            *gaps.entry(Asset::Money(currency)).or_default() -= i128::from(units);
        }
        for (&(good, _), &units) in &self.created {
            *gaps.entry(Asset::Good(good)).or_default() -= i128::from(units);
        }
        for (&(good, _), &units) in &self.destroyed {
            *gaps.entry(Asset::Good(good)).or_default() += i128::from(units);
        }
        match gaps.into_iter().find(|&(_, gap)| gap != 0) {
            None => Ok(()),
            Some((Asset::Money(currency), _)) => Err(Imbalance::Money(currency)),
            Some((Asset::Good(good), _)) => Err(Imbalance::Goods(good)),
        }
    }

    fn prepare(&self, draft: &mut Draft, movement: Movement) -> Result<(), LedgerError> {
        match movement {
            Movement::Pay {
                from,
                to,
                currency,
                amount,
            } => {
                let asset = Asset::Money(currency);
                self.take(draft, from, asset, amount.0)?;
                self.give(draft, to, asset, amount.0)
            }
            Movement::Deliver {
                from,
                to,
                good,
                quantity,
            } => {
                let asset = Asset::Good(good);
                self.take(draft, from, asset, quantity.0)?;
                self.give(draft, to, asset, quantity.0)
            }
            Movement::Create {
                to,
                good,
                quantity,
                source,
            } => {
                self.give(draft, to, Asset::Good(good), quantity.0)?;
                count(&mut draft.created, &self.created, (good, source), quantity)
            }
            Movement::Destroy {
                from,
                good,
                quantity,
                sink,
            } => {
                self.take(draft, from, Asset::Good(good), quantity.0)?;
                count(
                    &mut draft.destroyed,
                    &self.destroyed,
                    (good, sink),
                    quantity,
                )
            }
        }
    }

    fn take(
        &self,
        draft: &mut Draft,
        account: AccountId,
        asset: Asset,
        units: u64,
    ) -> Result<(), LedgerError> {
        let held = self.drafted(draft, account, asset)?;
        let left = held.checked_sub(units).ok_or(match asset {
            Asset::Money(_) => LedgerError::NotEnoughMoney(account),
            Asset::Good(_) => LedgerError::NotEnoughGoods(account),
        })?;
        draft.balances.insert((account, asset), left);
        Ok(())
    }

    fn give(
        &self,
        draft: &mut Draft,
        account: AccountId,
        asset: Asset,
        units: u64,
    ) -> Result<(), LedgerError> {
        let held = self.drafted(draft, account, asset)?;
        let total = held.checked_add(units).ok_or(LedgerError::TooLarge)?;
        draft.balances.insert((account, asset), total);
        Ok(())
    }

    // The balance as the movements already accepted leave it.
    fn drafted(&self, draft: &Draft, account: AccountId, asset: Asset) -> Result<u64, LedgerError> {
        if account.0 >= self.opened {
            return Err(LedgerError::UnknownAccount(account));
        }
        let drafted = draft.balances.get(&(account, asset)).copied();
        Ok(drafted.unwrap_or_else(|| self.balance(account, asset)))
    }

    fn balance(&self, account: AccountId, asset: Asset) -> u64 {
        self.balances.get(&(account, asset)).copied().unwrap_or(0)
    }

    fn set(&mut self, account: AccountId, asset: Asset, units: u64) {
        if units == 0 {
            self.balances.remove(&(account, asset));
        } else {
            self.balances.insert((account, asset), units);
        }
    }
}

// Adds to the running total of a source or a sink.
fn count<K: Copy + Ord>(
    draft: &mut BTreeMap<K, u64>,
    totals: &BTreeMap<K, u64>,
    key: K,
    quantity: Quantity,
) -> Result<(), LedgerError> {
    // Nothing created leaves no trace, like an empty balance.
    if quantity.0 == 0 {
        return Ok(());
    }
    let before = draft.get(&key).or_else(|| totals.get(&key)).copied();
    let total = before.unwrap_or(0).checked_add(quantity.0);
    draft.insert(key, total.ok_or(LedgerError::TooLarge)?);
    Ok(())
}

#[cfg(test)]
mod tests;
