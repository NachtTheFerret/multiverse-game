//! The daily market: in each place, for each good, buyers take from the cheapest sellers while
//! they can pay. Each seller then raises or lowers what it asks.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::haulage::{self, Report};
use super::{CURRENCY, Economy, Property, RESERVE, SPARES, draw_below};
use crate::ledger::{AccountId, Amount, GoodId, Movement, Quantity};
use crate::matter::ship::State;
use crate::matter::{Matter, PlaceId};
use crate::people::People;
use crate::random::Randomness;
use crate::time::GameTime;

// No price goes beyond: a century of scarcity must not overflow a sum.
pub(super) const HIGHEST: u64 = 1_000_000_000;
// A price moves by one part in this many at each market.
const STEP: u64 = 20;
// A company pays for a part at most this fraction of what it can.
const PART_SHARE: u64 = 4;

/// What was paid on average for one unit, and when.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Price {
    /// For one unit.
    pub amount: Amount,
    /// The date of that market.
    pub date: GameTime,
}

struct Buyer {
    money: AccountId,
    goods: AccountId,
    wants: u64,
    // The most it pays for one unit.
    limit: u64,
    // The carrier whose cargo this is, to count what it pays.
    carrier: Option<usize>,
}

struct Seller {
    firm: usize,
    store: AccountId,
    offered: u64,
    left: u64,
}

// What happened at one market.
#[derive(Default)]
struct Outcome {
    units: u64,
    paid: u64,
    // Someone able to pay found nothing left.
    unmet: bool,
}

#[derive(Default)]
struct Stall {
    sellers: Vec<Seller>,
    buyers: Vec<Buyer>,
}

type Stalls = BTreeMap<(PlaceId, GoodId), Stall>;

impl Economy {
    /// The last price paid for a good in a place, if any was ever sold there.
    pub fn last_price(&self, place: PlaceId, good: GoodId) -> Option<Price> {
        self.last.get(&(place, good)).copied()
    }

    // Every market of the day, one after the other. What they say becomes the news of the day.
    pub(crate) fn trade(
        &mut self,
        matter: &mut Matter,
        people: &People,
        randomness: &mut Randomness,
        now: GameTime,
    ) {
        let mut stalls = Stalls::new();
        self.sellers(matter, &mut stalls);
        self.company_buyers(matter, &mut stalls);
        self.household_buyers(matter, people, &mut stalls);
        let mut left = BTreeMap::new();
        for (key, mut stall) in stalls {
            // Who comes first is drawn, so that nobody is always last when goods are short.
            for last in (1..stall.buyers.len()).rev() {
                stall.buyers.swap(last, draw_below(randomness, last + 1));
            }
            let asked = |seller: &Seller| (self.ask(seller.firm, key), seller.firm);
            stall.sellers.sort_by_key(asked);
            let outcome = self.meet(matter, key, &mut stall);
            if let Some(amount) = outcome.paid.checked_div(outcome.units) {
                let amount = Amount::new(amount);
                self.last.insert(key, Price { amount, date: now });
            }
            self.requote(key, &stall.sellers, &outcome);
            for seller in &stall.sellers {
                self.reprice(seller, key, outcome.unmet);
            }
            left.insert(key, stall.sellers.iter().map(|seller| seller.left).sum());
        }
        let today = self
            .quotes
            .iter()
            .map(|(&key, &price)| {
                let stock = left.get(&key).copied().unwrap_or(0);
                (key, Report { price, stock })
            })
            .collect();
        haulage::publish(&mut self.news, today);
    }

    fn ask(&self, firm: usize, key: (PlaceId, GoodId)) -> u64 {
        let asked = self.firms[firm].asks.get(&key).copied();
        asked.unwrap_or_else(|| self.quote(key))
    }

    fn meet(&mut self, matter: &mut Matter, key: (PlaceId, GoodId), stall: &mut Stall) -> Outcome {
        let mut outcome = Outcome::default();
        let quote = self.quote(key);
        for buyer in &stall.buyers {
            let mut wants = buyer.wants;
            for at in 0..stall.sellers.len() {
                let firm = stall.sellers[at].firm;
                let price = self.ask(firm, key);
                if price > buyer.limit {
                    break;
                }
                let affordable = matter.money(buyer.money).units() / price;
                let quantity = wants.min(stall.sellers[at].left).min(affordable);
                if quantity == 0 {
                    continue;
                }
                let sum = price * quantity;
                matter.transfer(&[
                    Movement::Pay {
                        from: buyer.money,
                        to: self.takings(firm),
                        currency: CURRENCY,
                        amount: Amount::new(sum),
                    },
                    Movement::Deliver {
                        from: stall.sellers[at].store,
                        to: buyer.goods,
                        good: key.1,
                        quantity: Quantity::new(quantity),
                    },
                ]);
                if let Some(carrier) = buyer.carrier {
                    self.firms[carrier].spent = self.firms[carrier].spent.saturating_add(sum);
                }
                stall.sellers[at].left -= quantity;
                wants -= quantity;
                outcome.units += quantity;
                outcome.paid += sum;
            }
            let price = stall
                .sellers
                .iter()
                .map(|seller| self.ask(seller.firm, key))
                .min()
                .unwrap_or(quote);
            let can_pay = price <= buyer.limit && matter.money(buyer.money).units() >= price;
            let emptied = stall.sellers.iter().all(|seller| seller.left == 0);
            outcome.unmet |= wants > 0 && can_pay && emptied;
        }
        outcome
    }

    // The going price follows what was paid, rises where goods are missed and falls where they
    // stay.
    fn requote(&mut self, key: (PlaceId, GoodId), sellers: &[Seller], outcome: &Outcome) {
        let average = outcome.paid.checked_div(outcome.units);
        let price = average.unwrap_or_else(|| self.quote(key));
        let step = (price / STEP).max(1);
        let offered: u64 = sellers.iter().map(|seller| seller.offered).sum();
        let left: u64 = sellers.iter().map(|seller| seller.left).sum();
        let price = if outcome.unmet {
            price.saturating_add(step).min(HIGHEST)
        } else if left.saturating_mul(2) > offered {
            price.saturating_sub(step).max(1)
        } else {
            price
        };
        self.quotes.insert(key, price);
    }

    // A closed company sells what it has left, for its owner or else the treasury.
    fn takings(&self, firm: usize) -> AccountId {
        let firm = &self.firms[firm];
        if !firm.closed {
            return firm.account;
        }
        let owner = firm.owner.map(|owner| self.purses[owner.index()]);
        owner.unwrap_or(self.treasury)
    }

    // Dearer when everything went or someone was turned away, cheaper when most stayed.
    fn reprice(&mut self, seller: &Seller, key: (PlaceId, GoodId), unmet: bool) {
        let sold = seller.offered - seller.left;
        let mut price = self.ask(seller.firm, key);
        let step = (price / STEP).max(1);
        if unmet || (seller.offered > 0 && seller.left == 0) {
            price = price.saturating_add(step).min(HIGHEST);
        } else if sold * 2 < seller.offered {
            price = price.saturating_sub(step).max(1);
        }
        // Nothing is sold at a loss.
        let firm = &mut self.firms[seller.firm];
        let floor = firm.floors.get(&key).copied().unwrap_or(1);
        firm.asks.insert(key, price.max(floor));
    }

    // A machine sells its output; a ship, what it has put ashore; a closed company, all it has
    // left. A working machine with nothing still has a stall, to learn of those turned away.
    fn sellers(&self, matter: &Matter, stalls: &mut Stalls) {
        for (rank, firm) in self.firms.iter().enumerate() {
            for (&place, &store) in &firm.stores {
                for good in matter.goods() {
                    let main =
                        firm.main == (place, good) && matches!(firm.property, Property::Machine(_));
                    let sells = match firm.property {
                        Property::Machine(_) if !firm.closed => main,
                        _ => true,
                    };
                    let offered = matter.held(store, good);
                    if !sells || (offered == 0 && !(main && !firm.closed)) {
                        continue;
                    }
                    let stall = stalls.entry((place, good)).or_default();
                    stall.sellers.push(Seller {
                        firm: rank,
                        store,
                        offered,
                        left: offered,
                    });
                }
            }
        }
    }

    // A factory buys a day of its inputs, if a batch is worth it at its own price, and keeps
    // spare parts. A ship buys fuel for the longest ways, a part when worn, and its cargo.
    fn company_buyers(&self, matter: &Matter, stalls: &mut Stalls) {
        for (rank, firm) in self.firms.iter().enumerate() {
            if firm.closed {
                continue;
            }
            // `covered` units of the target are already asked for by an earlier want.
            let mut want = |place: PlaceId,
                            goods: AccountId,
                            good: GoodId,
                            (covered, target): (u64, u64),
                            limit: u64,
                            carrier: Option<usize>| {
                let wants = target.saturating_sub(matter.held(goods, good).max(covered));
                if wants > 0 {
                    stalls.entry((place, good)).or_default().buyers.push(Buyer {
                        money: firm.account,
                        goods,
                        wants,
                        limit,
                        carrier,
                    });
                }
            };
            let part = matter.upkeep().map(|upkeep| upkeep.part);
            match firm.property {
                Property::Machine(machine) => {
                    let place = matter.place_of(machine);
                    let store = firm.stores[&place];
                    if let Some(upkeep) = matter.upkeep() {
                        // At most a part of what it earns while the part lasts.
                        let earns = self
                            .ask(rank, firm.main)
                            .saturating_mul(matter.daily_output(machine))
                            .saturating_mul(upkeep.machine_days);
                        let limit = (earns / PART_SHARE).max(1);
                        want(place, store, upkeep.part, (0, SPARES), limit, None);
                    }
                    let Some((recipe, batches)) = matter.recipe_of(machine) else {
                        continue;
                    };
                    let price = self.ask(rank, firm.main);
                    let revenue = price.saturating_mul(recipe.output.1.units());
                    let used: u64 = recipe.inputs.iter().map(|(_, q)| q.units()).sum();
                    let limit = (revenue / used.max(1)).max(1);
                    for &(good, quantity) in &recipe.inputs {
                        let day = quantity.units() * batches;
                        want(place, store, good, (0, day), limit, None);
                    }
                }
                Property::Ship(ship) => {
                    let State::Docked(here) = matter.ships()[ship.index()].state() else {
                        continue;
                    };
                    let hold = matter.hold(ship);
                    let fuel = matter.fuel(ship);
                    let longest = firm.stores.keys().map(|&to| matter.burns(ship, here, to));
                    let tank = longest.max().unwrap_or(0).saturating_mul(2);
                    want(here, hold, fuel, (0, tank), HIGHEST, None);
                    if let Some(part) = part.filter(|_| matter.is_worn(ship)) {
                        let limit = matter.money(firm.account).units() / PART_SHARE;
                        want(here, hold, part, (0, 1), limit.max(1), None);
                    }
                    if let Some(course) = firm.course.filter(|course| course.source == here) {
                        // Where the cargo is also the fuel, it is loaded on top of the tank.
                        // Spare parts aboard are not cargo either.
                        let under = match course.good {
                            good if good == fuel => tank,
                            good if Some(good) == part => SPARES,
                            _ => 0,
                        };
                        let target = matter.capacity(ship).saturating_add(under);
                        let carrier = Some(rank);
                        want(
                            here,
                            hold,
                            course.good,
                            (under, target),
                            course.limit,
                            carrier,
                        );
                    }
                }
            }
        }
    }

    // Each inhabitant buys what is missing from their reserve.
    fn household_buyers(&self, matter: &Matter, people: &People, stalls: &mut Stalls) {
        for person in people.ids() {
            let purse = self.purses[person.index()];
            let place = people.place_of(person);
            for good in people.goods_taken(person) {
                let wants = RESERVE.saturating_sub(matter.held(purse, good));
                if wants > 0 {
                    stalls.entry((place, good)).or_default().buyers.push(Buyer {
                        money: purse,
                        goods: purse,
                        wants,
                        limit: HIGHEST,
                        carrier: None,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
