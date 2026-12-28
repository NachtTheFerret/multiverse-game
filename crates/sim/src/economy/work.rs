//! Work and money: wages, what owners take, help for those without a post, and how each company
//! sets its wage and its teams.

use std::collections::BTreeMap;

use super::market::HIGHEST;
use super::{CURRENCY, Economy, Property, RESERVE, draw_below};
use crate::ledger::{AccountId, Amount, GoodId, Movement};
use crate::matter::crew::Machine;
use crate::matter::{Matter, PlaceId};
use crate::people::setup::SHIFTS;
use crate::people::{Offer, People, PersonId};
use crate::random::Randomness;

// A company losing money keeps this many days of wages at hand, or lets a team go.
pub(super) const CUSHION: u64 = 2;
// The part of what a company holds above its starting money that its owner takes each day.
const DIVIDEND: u64 = 10;
// A wage moves by one part in this many, each day.
const STEP: u64 = 50;

impl Economy {
    // What each company offers for each workplace, by rank of workplace.
    pub(crate) fn offers(&self, people: &People) -> Vec<Offer> {
        let workplaces = people.workplaces().iter();
        workplaces
            .map(|work| {
                let firm = self.firm_of(work.machine);
                Offer {
                    // Without a company, nobody is wanted.
                    shifts: firm.map_or(0, |at| self.firms[at].shifts),
                    wage: firm.map_or(0, |at| self.firms[at].wage.units()),
                }
            })
            .collect()
    }

    // The morning of a day: wages, what owners take, the tax on savings, then help while the
    // treasury has money.
    pub(crate) fn pay(
        &mut self,
        matter: &mut Matter,
        people: &People,
        randomness: &mut Randomness,
    ) {
        let holders = holders(people);
        for (rank, work) in people.workplaces().iter().enumerate() {
            let (Some(firm), Some(held)) = (self.firm_of(work.machine), holders.get(&rank)) else {
                continue;
            };
            let firm = &self.firms[firm];
            let (account, wage) = (firm.account, firm.wage.units());
            // Short of money, it shares what it has.
            let count = u64::try_from(held.len()).expect("a team fits a number");
            let each = wage.min(matter.money(account).units() / count);
            for &(person, _) in held {
                matter.transfer(&[money(account, self.purses[person.index()], each)]);
            }
        }
        for at in 0..self.firms.len() {
            let firm = &self.firms[at];
            let (Some(owner), false) = (firm.owner, firm.closed) else {
                continue;
            };
            let spare = matter
                .money(firm.account)
                .units()
                .saturating_sub(self.working);
            let purse = self.purses[owner.index()];
            matter.transfer(&[money(firm.account, purse, spare / DIVIDEND)]);
        }
        self.tax(matter, people);
        self.help(matter, people, randomness);
    }

    fn tax(&self, matter: &mut Matter, people: &People) {
        for person in people.ids() {
            let purse = self.purses[person.index()];
            let above = matter.money(purse).units().saturating_sub(self.untaxed);
            let sum = above * self.tax_percent / 100;
            matter.transfer(&[money(purse, self.treasury, sum)]);
        }
    }

    // Those without a post are given what they miss to buy their reserve, in an order drawn,
    // as long as the treasury has money. Nothing else saves anyone.
    fn help(&self, matter: &mut Matter, people: &People, randomness: &mut Randomness) {
        let mut jobless: Vec<PersonId> = people
            .ids()
            .filter(|&id| people.person(id).job().is_none())
            .collect();
        for last in (1..jobless.len()).rev() {
            jobless.swap(last, draw_below(randomness, last + 1));
        }
        for person in jobless {
            let place = people.place_of(person);
            let purse = self.purses[person.index()];
            // What they keep at home already needs no help.
            let cost: u64 = people
                .goods_taken(person)
                .into_iter()
                .map(|good| {
                    let wants = RESERVE.saturating_sub(matter.held(purse, good));
                    // Nothing on sale needs no money.
                    wants * self.on_sale(matter, place, good).unwrap_or(0)
                })
                .sum();
            let missing = cost.saturating_sub(matter.money(purse).units());
            let sum = missing.min(matter.money(self.treasury).units());
            matter.transfer(&[money(self.treasury, purse, sum)]);
        }
    }

    // The owner of a company with no team, whose goods are missed, puts savings back into it, if
    // they can pay a team for a few days.
    fn invest(&self, matter: &mut Matter, people: &People) {
        for work in people.workplaces() {
            let Some(firm) = self.firm_of(work.machine).map(|at| &self.firms[at]) else {
                continue;
            };
            let Some(owner) = firm.owner else {
                continue;
            };
            if firm.shifts > 0 || !matter.is_short(work.machine) {
                continue;
            }
            // A few days of wages, and for a factory a day of inputs.
            let batches = matter
                .recipe_of(work.machine)
                .map_or(0, |(_, batches)| batches);
            let inputs = self.inputs(matter, work.machine, batches);
            let wages = firm.wage.units() * u64::from(work.crew) * CUSHION;
            let needed = wages.saturating_add(inputs);
            let missing = needed.saturating_sub(matter.money(firm.account).units());
            let purse = self.purses[owner.index()];
            if matter.money(purse).units() >= missing {
                matter.transfer(&[money(purse, firm.account, missing)]);
            }
        }
    }

    // Each morning, each company with posts looks at its stock and its money: it raises or
    // lowers its wage and the teams it wants. Returns the teams to dismiss.
    pub(crate) fn review(&mut self, matter: &mut Matter, people: &People) -> Vec<(usize, u32)> {
        self.invest(matter, people);
        self.fail(matter, people);
        self.take_over(matter, people);
        let mut dismissed = Vec::new();
        let holders = holders(people);
        for (rank, work) in people.workplaces().iter().enumerate() {
            let Some(at) = self.firm_of(work.machine) else {
                continue;
            };
            let held = holders.get(&rank).map_or(0, |held| held.len() as u64);
            let team = u64::from(work.crew);
            let short = matter.is_short(work.machine);
            let full = matter.is_full(work.machine);
            let starved = matter.is_starved(work.machine);
            let firm = &mut self.firms[at];
            let wage = firm.wage.units();
            let step = (wage / STEP).max(1);
            let cash = matter.money(firm.account).units();
            let losing = cash < firm.held_before && cash < self.working;
            firm.held_before = cash;
            // Short of today's wages, or soon to be.
            let broke = cash < wage.saturating_mul(held)
                || (losing && cash < wage.saturating_mul(held * CUSHION));
            if losing {
                firm.wage = Amount::new(wage.saturating_sub(step).max(self.lowest_wage));
            } else if held < team * u64::from(firm.shifts) {
                firm.wage = Amount::new((wage + step).min(HIGHEST));
            }
            if (full || broke || starved) && firm.shifts > 0 {
                firm.shifts -= 1;
                dismissed.push((rank, firm.shifts));
            } else if short
                && !starved
                && !losing
                && firm.shifts < SHIFTS
                && held >= team * u64::from(firm.shifts)
                && cash >= wage.saturating_mul(held + team)
            {
                firm.shifts += 1;
            } else if short
                && !starved
                && firm.shifts == 0
                && held == 0
                && cash >= team.saturating_mul(self.lowest_wage)
            {
                // Idle and short of money, it starts again with what it can pay.
                firm.wage = Amount::new((cash / team).min(wage));
                firm.shifts = 1;
            }
        }
        self.reckon(matter, people);
        dismissed
    }

    // What one unit costs each company to make: wages, and inputs at the price of its place.
    pub(super) fn reckon(&mut self, matter: &Matter, people: &People) {
        for work in people.workplaces() {
            let Some(at) = self.firm_of(work.machine) else {
                continue;
            };
            let (daily, batches, inputs) = match matter.recipe_of(work.machine) {
                Some((recipe, batches)) => {
                    let place = matter.place_of(work.machine);
                    let inputs: u64 = recipe
                        .inputs
                        .iter()
                        .map(|&(good, q)| q.units() * self.cost_of(matter, place, good))
                        .sum();
                    (matter.daily_output(work.machine), batches, inputs)
                }
                None => (matter.daily_output(work.machine), 0, 0),
            };
            let firm = &self.firms[at];
            // One team is enough to keep a slow cycle going; more let a factory work longer.
            let teams = u64::from(firm.shifts.max(1));
            let wages = firm.wage.units() * u64::from(work.crew) * teams;
            let floor = if batches == 0 {
                wages.div_ceil(daily.max(1))
            } else {
                // A factory works only while its teams are there: keep the parts of a day whole.
                let spent = (wages.saturating_mul(u64::from(SHIFTS)))
                    .saturating_add(inputs.saturating_mul(batches * teams));
                spent.div_ceil((daily * teams).max(1))
            };
            let firm = &mut self.firms[at];
            firm.floors.insert(firm.main, floor.clamp(1, HIGHEST));
        }
    }

    pub(super) fn firm_of(&self, machine: Machine) -> Option<usize> {
        let mut firms = self.firms.iter();
        firms.position(|firm| !firm.closed && firm.property == Property::Machine(machine))
    }

    // What an input costs: on sale, else as last paid, else as at the start. A price asked for
    // what nobody sells is not a cost.
    pub(super) fn cost_of(&self, matter: &Matter, place: PlaceId, good: GoodId) -> u64 {
        let paid = || {
            self.last
                .get(&(place, good))
                .map(|price| price.amount.units())
        };
        let first = || self.prices[good.index()].units();
        let on_sale = self.on_sale(matter, place, good);
        on_sale.or_else(paid).unwrap_or_else(first)
    }

    pub(super) fn on_sale(&self, matter: &Matter, place: PlaceId, good: GoodId) -> Option<u64> {
        let stalls = self.firms.iter().filter(|firm| {
            let store = firm.stores.get(&place);
            store.is_some_and(|&store| matter.held(store, good) > 0)
                && firm.asks.contains_key(&(place, good))
        });
        stalls.map(|firm| firm.asks[&(place, good)]).min()
    }
}

fn money(from: AccountId, to: AccountId, sum: u64) -> Movement {
    Movement::Pay {
        from,
        to,
        currency: CURRENCY,
        amount: Amount::new(sum),
    }
}

// Who holds a post, by workplace, with their shift.
pub(super) fn holders(people: &People) -> BTreeMap<usize, Vec<(PersonId, u32)>> {
    let mut holders: BTreeMap<usize, Vec<(PersonId, u32)>> = BTreeMap::new();
    for id in people.ids() {
        if let Some(job) = people.person(id).job() {
            let held = holders.entry(job.workplace).or_default();
            held.push((id, job.shift));
        }
    }
    holders
}

#[cfg(test)]
mod tests;
