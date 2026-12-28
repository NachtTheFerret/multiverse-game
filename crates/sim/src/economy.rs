//! The economy: who holds money, who owns machines and ships.
//!
//! A world has one only if it is born with it; without it, matter belongs to nobody. All the
//! money is shared out at birth and only moves afterwards.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ledger::{AccountId, Amount, CurrencyId, GoodId, Ledger, Movement, Quantity};
use crate::matter::crew::Machine;
use crate::matter::{Matter, PlaceId, ShipId};
use crate::people::setup::SHIFTS;
use crate::people::{People, PersonId};
use crate::random::{Randomness, Stream};
use haulage::{Course, News, Report};
use market::Price;
use setup::EconomySetup;

mod bankruptcy;
mod haulage;
pub mod market;
pub mod setup;
mod work;

// What an inhabitant keeps at home of each thing they eat or drink.
const RESERVE: u64 = 3;
// The parts a machine or ship keeps at hand.
const SPARES: u64 = 2;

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
    // Bankrupt, or its property left the world. The entry stays, as its trace, and sells what is left.
    closed: bool,
    // Where it mainly sells, and what.
    main: (PlaceId, GoodId),
    // What it asks for one unit, for each thing it sells somewhere.
    asks: BTreeMap<(PlaceId, GoodId), u64>,
    // It asks no less than what one unit cost it to make or to buy.
    floors: BTreeMap<(PlaceId, GoodId), u64>,
    // Where its goods are.
    stores: BTreeMap<PlaceId, AccountId>,
    // What it pays each worker a day, and how many teams it wants.
    wage: Amount,
    shifts: u32,
    // What it held at the last review, to know whether it loses money.
    held_before: u64,
    // The trip a ship has in mind, and what it paid for the cargo it is loading.
    course: Option<Course>,
    spent: u64,
    // Days in a row without a team nor the money for one.
    days_broke: u32,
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

    /// What it pays each of its workers a day.
    pub fn wage(&self) -> Amount {
        self.wage
    }

    /// How many of the three teams of a day it wants.
    pub fn shifts(&self) -> u32 {
        self.shifts
    }

    /// What it asks for one unit of what it mainly sells.
    pub fn price(&self) -> Amount {
        Amount::new(self.asks.get(&self.main).copied().unwrap_or(0))
    }

    /// Whether it closed, gone bankrupt or its machine or ship being gone.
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
    // The price of each good at the birth of the world.
    prices: Vec<Amount>,
    // The last price paid for each good in each place.
    last: BTreeMap<(PlaceId, GoodId), Price>,
    // The going price of each good in each place, sold there or not.
    quotes: BTreeMap<(PlaceId, GoodId), u64>,
    news: News,
    // What a company keeps to work with: its owner only takes from what is above.
    working: u64,
    first_wage: Amount,
    // The lowest wage a company may pay: at least one.
    lowest_wage: u64,
    untaxed: u64,
    tax_percent: u64,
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
    pub(crate) fn new(money: &EconomySetup, inhabitants: usize, firms: usize) -> Self {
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
    // Nobody owns two before everyone owns one. Each inhabitant starts with a few days of what
    // they eat and drink.
    pub(crate) fn born(
        birth: &[AccountId],
        setup: EconomySetup,
        properties: &[Property],
        people: &People,
        matter: &mut Matter,
        randomness: &mut Randomness,
    ) -> Self {
        let inhabitants: Vec<PersonId> = people.ids().collect();
        let (purses, accounts) = birth[1..].split_at(inhabitants.len());
        if let Some(upkeep) = setup.upkeep {
            matter.wear_out(upkeep);
        }
        // Everyone starts from the same prices.
        let mut today = BTreeMap::new();
        let mut quotes = BTreeMap::new();
        for place in (0..matter.places().count()).map(PlaceId::new) {
            for good in matter.goods() {
                let price = setup.prices[good.index()].units();
                quotes.insert((place, good), price);
                today.insert((place, good), Report { price, stock: 0 });
            }
        }
        let mut economy = Self {
            treasury: birth[0],
            purses: purses.to_vec(),
            firms: Vec::new(),
            prices: setup.prices,
            last: BTreeMap::new(),
            quotes,
            news: News::from([today]),
            working: setup.per_firm.units(),
            first_wage: setup.wage.max(setup.minimum_wage),
            lowest_wage: setup.minimum_wage.units().max(1),
            untaxed: setup.untaxed.units(),
            tax_percent: u64::from(setup.tax_percent),
        };
        for (&person, &purse) in inhabitants.iter().zip(purses) {
            matter.own_pantry(person.index(), people.place_of(person), purse);
            for good in people.goods_taken(person) {
                matter.endow(purse, good, Quantity::new(RESERVE));
            }
        }
        let mut candidates = Vec::new();
        for (&property, &account) in properties.iter().zip(accounts) {
            if candidates.is_empty() {
                candidates.clone_from(&inhabitants);
            }
            let owner = draw(randomness, &candidates).map(|at| candidates.swap_remove(at));
            economy.open(property, owner, account, matter);
            economy.spare_parts(matter, property);
        }
        economy
    }

    fn open(
        &mut self,
        property: Property,
        owner: Option<PersonId>,
        account: AccountId,
        matter: &mut Matter,
    ) {
        let (stores, main) = match property {
            Property::Machine(machine) => {
                let store = matter.own_machine(machine);
                let place = matter.place_of(machine);
                let main = (place, matter.output_of(machine));
                (BTreeMap::from([(place, store)]), main)
            }
            Property::Ship(ship) => {
                let stores = matter.own_ship(ship);
                (stores, matter.cargo_of(ship))
            }
        };
        let asks = BTreeMap::from([(main, self.quote(main))]);
        self.firms.push(Firm {
            property,
            owner,
            account,
            closed: false,
            main,
            asks,
            floors: BTreeMap::new(),
            stores,
            wage: self.first_wage,
            shifts: SHIFTS,
            held_before: matter.money(account).units(),
            course: None,
            spent: 0,
            days_broke: 0,
        });
    }

    // A new machine or ship starts with a couple of parts. One taken over does not.
    fn spare_parts(&self, matter: &mut Matter, property: Property) {
        let account = match property {
            Property::Machine(machine) => matter.store_of(machine),
            Property::Ship(ship) => matter.hold(ship),
        };
        if let Some(upkeep) = matter.upkeep() {
            matter.endow(account, upkeep.part, Quantity::new(SPARES));
        }
    }

    // The going price of a good in a place.
    fn quote(&self, key: (PlaceId, GoodId)) -> u64 {
        let first = || self.prices[key.1.index()].units();
        self.quotes.get(&key).copied().unwrap_or_else(first)
    }

    /// Every company, by rank.
    pub fn firms(&self) -> &[Firm] {
        &self.firms
    }

    /// What a good is worth in a place today, sold there or not.
    pub fn going_price(&self, place: PlaceId, good: GoodId) -> Amount {
        Amount::new(self.quote((place, good)))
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
    pub(crate) fn welcome(&mut self, person: PersonId, place: PlaceId, matter: &mut Matter) {
        let purse = matter.open_account();
        matter.own_pantry(person.index(), place, purse);
        self.purses.push(purse);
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
        let account = matter.open_account();
        self.open(property, owner, account, matter);
        self.spare_parts(matter, property);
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
        matter.empty_pantry(person.index());
        for firm in &mut self.firms {
            if firm.owner == Some(person) {
                // What a closed company has left is sold for the treasury.
                let heir = (!firm.closed).then(|| draw(randomness, heirs)).flatten();
                firm.owner = heir.map(|at| heirs[at]);
            }
        }
    }
}

// The rank of one of them, drawn, or none if there is nobody.
fn draw(randomness: &mut Randomness, among: &[PersonId]) -> Option<usize> {
    (!among.is_empty()).then(|| draw_below(randomness, among.len()))
}

// A draw from 0 to `bound - 1`.
fn draw_below(randomness: &mut Randomness, bound: usize) -> usize {
    let bound = u32::try_from(bound).expect("there are never that many of anything drawn");
    let drawn = randomness.below(Stream::Economy, bound);
    usize::try_from(drawn).expect("a draw fits an index")
}

#[cfg(test)]
mod tests;
