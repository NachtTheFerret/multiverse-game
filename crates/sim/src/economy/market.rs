//! The daily market: in each place, for each good, buyers take from the cheapest sellers while
//! they can pay. Each seller then raises or lowers what it asks.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{CURRENCY, Economy, Firm, Property, RESERVE, draw_below};
use crate::ledger::{AccountId, Amount, GoodId, Movement, Quantity};
use crate::matter::{Matter, PlaceId};
use crate::people::People;
use crate::random::Randomness;
use crate::time::GameTime;

// No price goes beyond: a century of scarcity must not overflow a sum.
pub(super) const HIGHEST: u64 = 1_000_000_000;
// A price moves by one part in this many at each market.
const STEP: u64 = 20;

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
}

struct Seller {
    firm: usize,
    store: AccountId,
    offered: u64,
    left: u64,
}

type Stalls<T> = BTreeMap<(PlaceId, GoodId), Vec<T>>;

impl Economy {
    /// The last price paid for a good in a place, if any was ever sold there.
    pub fn last_price(&self, place: PlaceId, good: GoodId) -> Option<Price> {
        self.last.get(&(place, good)).copied()
    }

    // Every market of the day, one after the other.
    pub(crate) fn trade(
        &mut self,
        matter: &mut Matter,
        people: &People,
        randomness: &mut Randomness,
        now: GameTime,
    ) {
        let sellers = self.sellers(matter);
        let mut buyers = self.company_buyers(matter);
        self.household_buyers(matter, people, &mut buyers);
        for (key, mut sellers) in sellers {
            let mut buyers = buyers.remove(&key).unwrap_or_default();
            // Who comes first is drawn, so that nobody is always last when goods are short.
            for last in (1..buyers.len()).rev() {
                buyers.swap(last, draw_below(randomness, last + 1));
            }
            sellers.sort_by_key(|seller| (self.firms[seller.firm].price, seller.firm));
            let (units, paid, unmet) = self.meet(matter, key.1, &mut sellers, &buyers);
            if let Some(amount) = paid.checked_div(units) {
                let amount = Amount::new(amount);
                self.last.insert(key, Price { amount, date: now });
            }
            for seller in &sellers {
                self.reprice(seller, unmet);
            }
        }
    }

    // What was sold, for how much, and whether someone able to pay found nothing left.
    fn meet(
        &self,
        matter: &mut Matter,
        good: GoodId,
        sellers: &mut [Seller],
        buyers: &[Buyer],
    ) -> (u64, u64, bool) {
        let (mut units, mut paid, mut unmet) = (0, 0, false);
        for buyer in buyers {
            let mut wants = buyer.wants;
            for seller in sellers.iter_mut() {
                let price = self.firms[seller.firm].price.units();
                if price > buyer.limit {
                    break;
                }
                let affordable = matter.money(buyer.money).units() / price;
                let quantity = wants.min(seller.left).min(affordable);
                if quantity == 0 {
                    continue;
                }
                let sum = price * quantity;
                matter.transfer(&[
                    Movement::Pay {
                        from: buyer.money,
                        to: self.takings(seller.firm),
                        currency: CURRENCY,
                        amount: Amount::new(sum),
                    },
                    Movement::Deliver {
                        from: seller.store,
                        to: buyer.goods,
                        good,
                        quantity: Quantity::new(quantity),
                    },
                ]);
                seller.left -= quantity;
                wants -= quantity;
                units += quantity;
                paid += sum;
            }
            let can_pay = sellers.iter().any(|seller| {
                let price = self.firms[seller.firm].price.units();
                price <= buyer.limit && matter.money(buyer.money).units() >= price
            });
            unmet |= wants > 0 && can_pay && sellers.iter().all(|seller| seller.left == 0);
        }
        (units, paid, unmet)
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
    fn reprice(&mut self, seller: &Seller, unmet: bool) {
        let sold = seller.offered - seller.left;
        let floor = self.firms[seller.firm].floor;
        let price = &mut self.firms[seller.firm].price;
        let step = (price.units() / STEP).max(1);
        if unmet || (seller.offered > 0 && seller.left == 0) {
            *price = Amount::new((price.units() + step).min(HIGHEST));
        } else if sold * 2 < seller.offered {
            *price = Amount::new(price.units().saturating_sub(step).max(1));
        }
        // Nothing is sold at a loss.
        *price = Amount::new(price.units().max(floor));
    }

    // Where a company sells, and what.
    pub(super) fn sells(&self, matter: &Matter, firm: &Firm) -> (PlaceId, GoodId) {
        match firm.property {
            Property::Machine(machine) => (matter.place_of(machine), matter.output_of(machine)),
            Property::Ship(ship) => {
                let route = matter.route(ship);
                (route.unload_at, route.good)
            }
        }
    }

    // A company sells the output of its machine where it stands, or the cargo of its ship where
    // it unloads. One with nothing still has a stall, so that it learns of those turned away.
    fn sellers(&self, matter: &Matter) -> Stalls<Seller> {
        let mut stalls = Stalls::new();
        for (rank, firm) in self.firms.iter().enumerate() {
            let (place, good) = self.sells(matter, firm);
            let store = firm.stores[&place];
            let offered = matter.held(store, good);
            if offered == 0 && firm.closed {
                continue;
            }
            stalls
                .entry((place, good))
                .or_insert_with(Vec::new)
                .push(Seller {
                    firm: rank,
                    store,
                    offered,
                    left: offered,
                });
        }
        stalls
    }

    // A factory buys a day of its inputs, if a batch is worth it at its own price. A ship buys a
    // full hold if it can sell it no cheaper, and fuel for a way there and back.
    fn company_buyers(&self, matter: &Matter) -> Stalls<Buyer> {
        let mut stalls = Stalls::new();
        for firm in self.firms.iter().filter(|firm| !firm.closed) {
            // `covered` units of the target are already asked for by an earlier want.
            let mut want = |place: PlaceId, good: GoodId, covered: u64, target: u64, limit: u64| {
                let goods = firm.stores[&place];
                let wants = target.saturating_sub(matter.held(goods, good).max(covered));
                if wants > 0 {
                    stalls
                        .entry((place, good))
                        .or_insert_with(Vec::new)
                        .push(Buyer {
                            money: firm.account,
                            goods,
                            wants,
                            limit,
                        });
                }
            };
            match firm.property {
                Property::Machine(machine) => {
                    let Some((recipe, batches)) = matter.recipe_of(machine) else {
                        continue;
                    };
                    let revenue = firm.price.units().saturating_mul(recipe.output.1.units());
                    let used: u64 = recipe.inputs.iter().map(|(_, q)| q.units()).sum();
                    let limit = (revenue / used.max(1)).max(1);
                    let place = matter.place_of(machine);
                    for &(good, quantity) in &recipe.inputs {
                        want(place, good, 0, quantity.units() * batches, limit);
                    }
                }
                Property::Ship(ship) => {
                    let route = matter.route(ship);
                    if route.gone {
                        continue;
                    }
                    // Fuel first: without it the cargo stays where it is.
                    let fuel = route.burns * 2;
                    for place in [route.load_at, route.unload_at] {
                        want(place, route.fuel, 0, fuel, HIGHEST);
                    }
                    // Where the cargo is also the fuel, the hold is filled on top of the tank.
                    let tank = if route.good == route.fuel { fuel } else { 0 };
                    let price = firm.price.units();
                    want(
                        route.load_at,
                        route.good,
                        tank,
                        route.capacity + tank,
                        price,
                    );
                }
            }
        }
        stalls
    }

    // Each inhabitant buys what is missing from their reserve.
    fn household_buyers(&self, matter: &Matter, people: &People, stalls: &mut Stalls<Buyer>) {
        for person in people.ids() {
            let purse = self.purses[person.index()];
            let place = people.place_of(person);
            for good in people.goods_taken(person) {
                let wants = RESERVE.saturating_sub(matter.held(purse, good));
                if wants > 0 {
                    stalls.entry((place, good)).or_default().push(Buyer {
                        money: purse,
                        goods: purse,
                        wants,
                        limit: HIGHEST,
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
