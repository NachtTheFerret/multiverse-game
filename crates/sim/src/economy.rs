//! The economy: who holds money, who owns machines and ships.
//!
//! A world has one only if it is born with it; without it, matter belongs to nobody. All the
//! money is shared out at birth and only moves afterwards.

use serde::{Deserialize, Serialize};

use crate::ledger::{AccountId, Amount, CurrencyId, Ledger, Movement};
use crate::matter::crew::Machine;
use crate::matter::{Matter, ShipId};
use crate::people::PersonId;
use crate::random::{Randomness, Stream};
use setup::Money;

pub mod setup;

/// The only currency so far.
pub const CURRENCY: CurrencyId = CurrencyId::new(0);

/// A company, by its rank. Ranks are never reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FirmId(usize);

impl FirmId {
    /// The company of that rank.
    pub const fn new(rank: usize) -> Self {
        Self(rank)
    }

    /// Its rank.
    pub const fn index(self) -> usize {
        self.0
    }
}

/// What a company owns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Property {
    /// A machine.
    Machine(Machine),
    /// A ship.
    Ship(ShipId),
}

/// A company: what it owns, who runs it and the account of its money.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Firm {
    property: Property,
    // Nobody, in a world where everyone left.
    owner: Option<PersonId>,
    account: AccountId,
    // Its property left the world. The entry stays, as its trace.
    closed: bool,
}

impl Firm {
    /// What it owns.
    pub fn property(&self) -> Property {
        self.property
    }

    /// The inhabitant who owns it.
    pub fn owner(&self) -> Option<PersonId> {
        self.owner
    }

    /// Whether it closed, its machine or ship being gone.
    pub fn is_closed(&self) -> bool {
        self.closed
    }
}

/// Every account of money of the world, and who it belongs to.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Economy {
    treasury: AccountId,
    // By rank of inhabitant.
    purses: Vec<AccountId>,
    firms: Vec<Firm>,
}

// The ledger a world is born with, and the accounts its money was shared between.
pub(crate) struct Birth {
    pub(crate) ledger: Ledger,
    accounts: Vec<AccountId>,
}

impl Birth {
    pub(crate) fn accounts(&self) -> &[AccountId] {
        &self.accounts
    }

    // The shares are, in order: the treasury, each inhabitant, each company.
    pub(crate) fn new(money: Money, inhabitants: usize, firms: usize) -> Self {
        let shares: Vec<(CurrencyId, Amount)> = std::iter::once(money.treasury)
            .chain(std::iter::repeat_n(money.per_inhabitant, inhabitants))
            .chain(std::iter::repeat_n(money.per_firm, firms))
            .map(|amount| (CURRENCY, amount))
            .collect();
        let ledger = Ledger::new(&shares).expect("checked sums of money can be counted");
        let accounts = ledger.accounts().collect();
        Self { ledger, accounts }
    }
}

impl Economy {
    // One company for each machine and ship, each with an owner drawn among the inhabitants.
    // Nobody owns two before everyone owns one.
    pub(crate) fn born(
        birth: &[AccountId],
        properties: &[Property],
        inhabitants: &[PersonId],
        randomness: &mut Randomness,
    ) -> Self {
        let (purses, accounts) = birth[1..].split_at(inhabitants.len());
        let mut candidates = Vec::new();
        let firms = properties
            .iter()
            .zip(accounts)
            .map(|(&property, &account)| {
                if candidates.is_empty() {
                    candidates.extend_from_slice(inhabitants);
                }
                let owner = draw(randomness, &candidates).map(|at| candidates.swap_remove(at));
                Firm {
                    property,
                    owner,
                    account,
                    closed: false,
                }
            })
            .collect();
        Self {
            treasury: birth[0],
            purses: purses.to_vec(),
            firms,
        }
    }

    /// Every company, by rank.
    pub fn firms(&self) -> &[Firm] {
        &self.firms
    }

    /// The money of an inhabitant.
    pub fn purse(&self, matter: &Matter, person: PersonId) -> Amount {
        matter.money(self.purses[person.index()])
    }

    /// The money of a company.
    pub fn cash(&self, matter: &Matter, firm: FirmId) -> Amount {
        matter.money(self.firms[firm.index()].account)
    }

    /// The money of the public treasury.
    pub fn treasury(&self, matter: &Matter) -> Amount {
        matter.money(self.treasury)
    }

    // A newcomer has no money yet. A company left without owner becomes theirs.
    pub(crate) fn welcome(&mut self, person: PersonId, matter: &mut Matter) {
        self.purses.push(matter.open_account());
        for firm in &mut self.firms {
            if !firm.closed && firm.owner.is_none() {
                firm.owner = Some(person);
            }
        }
    }

    // A new machine or ship comes with its company, which has no money yet. Its owner is drawn
    // among those who own the fewest.
    pub(crate) fn found(
        &mut self,
        property: Property,
        matter: &mut Matter,
        inhabitants: &[PersonId],
        randomness: &mut Randomness,
    ) {
        let owned = |person: &PersonId| {
            let firms = self.firms.iter().filter(|firm| !firm.closed);
            firms.filter(|firm| firm.owner == Some(*person)).count()
        };
        let fewest = inhabitants.iter().map(owned).min();
        let candidates: Vec<PersonId> = inhabitants
            .iter()
            .copied()
            .filter(|person| Some(owned(person)) == fewest)
            .collect();
        let owner = draw(randomness, &candidates).map(|at| candidates[at]);
        self.firms.push(Firm {
            property,
            owner,
            account: matter.open_account(),
            closed: false,
        });
    }

    // Its money goes to its owner, or to the treasury without one.
    pub(crate) fn close(&mut self, property: Property, matter: &mut Matter) {
        let mut closing = self.firms.iter_mut();
        let Some(firm) = closing.find(|firm| !firm.closed && firm.property == property) else {
            return;
        };
        firm.closed = true;
        let heir = firm.owner.map(|owner| self.purses[owner.index()]);
        matter.transfer(&[Movement::Pay {
            from: firm.account,
            to: heir.unwrap_or(self.treasury),
            currency: CURRENCY,
            amount: matter.money(firm.account),
        }]);
    }

    // Who leaves gives their money to the treasury, and their companies pass to someone else.
    pub(crate) fn farewell(
        &mut self,
        person: PersonId,
        matter: &mut Matter,
        heirs: &[PersonId],
        randomness: &mut Randomness,
    ) {
        let purse = self.purses[person.index()];
        matter.transfer(&[Movement::Pay {
            from: purse,
            to: self.treasury,
            currency: CURRENCY,
            amount: matter.money(purse),
        }]);
        for firm in &mut self.firms {
            if !firm.closed && firm.owner == Some(person) {
                firm.owner = draw(randomness, heirs).map(|at| heirs[at]);
            }
        }
    }
}

// The rank of one of them, drawn, or none if there is nobody.
fn draw(randomness: &mut Randomness, among: &[PersonId]) -> Option<usize> {
    let bound = u32::try_from(among.len()).expect("there are never that many inhabitants");
    (bound > 0).then(|| {
        let drawn = randomness.below(Stream::Economy, bound);
        usize::try_from(drawn).expect("a draw fits an index")
    })
}

#[cfg(test)]
mod tests;
