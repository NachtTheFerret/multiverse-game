//! Bankruptcies and takeovers: a company that stays unable to pay, a team for a machine or
//! fuel for a ship, closes and its goods are sold. An inhabitant with savings may then put them
//! into the idle machine or ship.

use super::work::{CUSHION, holders};
use super::{CURRENCY, Economy, Property};
use crate::ledger::{Amount, GoodId, Movement, Quantity};
use crate::matter::crew::Machine;
use crate::matter::ship::State;
use crate::matter::{Matter, PlaceId, ShipId};
use crate::people::setup::{SHIFTS, Workplace};
use crate::people::{People, PersonId};

// Days a company may stay idle without the money to work again.
const GRACE: u32 = 28;

impl Economy {
    pub(super) fn fail(&mut self, matter: &mut Matter, people: &People) {
        let holders = holders(people);
        for (rank, work) in people.workplaces().iter().enumerate() {
            let Some(at) = self.firm_of(work.machine) else {
                continue;
            };
            // One day of one team at the lowest wage, and one batch.
            let wages = u64::from(work.crew).saturating_mul(self.lowest_wage);
            let needed = wages.saturating_add(self.inputs(matter, work.machine, 1));
            let firm = &mut self.firms[at];
            let idle = firm.shifts == 0 && !holders.contains_key(&rank);
            if !idle || matter.money(firm.account).units() >= needed {
                firm.days_broke = 0;
                continue;
            }
            firm.days_broke += 1;
            if firm.days_broke >= GRACE {
                // Its goods are sold at any price.
                firm.floors.clear();
                self.close(Property::Machine(work.machine), matter);
            }
        }
        self.fail_ships(matter);
    }

    // A ship fails at a quay, without the fuel of its longest way nor the money for it.
    fn fail_ships(&mut self, matter: &mut Matter) {
        for at in 0..self.firms.len() {
            let firm = &self.firms[at];
            let (Property::Ship(ship), false) = (firm.property, firm.closed) else {
                continue;
            };
            let State::Docked(here) = matter.ships()[ship.index()].state() else {
                continue;
            };
            let (tank, cost) = self.fuel_needed(matter, ship, here);
            let stuck = matter.held(matter.hold(ship), matter.fuel(ship)) < tank
                && matter.money(firm.account).units() < cost;
            let firm = &mut self.firms[at];
            if !stuck {
                firm.days_broke = 0;
                continue;
            }
            firm.days_broke += 1;
            if firm.days_broke >= GRACE {
                firm.floors.clear();
                // What it holds goes ashore, to be sold.
                matter.unload(ship, here);
                self.close(Property::Ship(ship), matter);
            }
        }
    }

    // The fuel of the longest way from a place, and what it costs there.
    fn fuel_needed(&self, matter: &Matter, ship: ShipId, here: PlaceId) -> (u64, u64) {
        let system = matter.system(here);
        let places = (0..matter.places().count()).map(PlaceId::new);
        let longest = places
            .filter(|&to| matter.system(to) == system)
            .map(|to| matter.burns(ship, here, to))
            .max();
        let tank = longest.unwrap_or(0);
        (
            tank,
            tank.saturating_mul(self.quote((here, matter.fuel(ship)))),
        )
    }

    // Each machine without a company goes to the richest inhabitant who can pay a team and a
    // day of inputs, if the inputs are on sale and what it makes would sell for more than it
    // costs. Each ship at a quay goes to the richest who can pay its fuel.
    pub(super) fn take_over(&mut self, matter: &mut Matter, people: &People) {
        for work in people.workplaces() {
            // A machine taken out of the world is nobody's to take.
            if !matter.has_machine(work.machine) || self.firm_of(work.machine).is_some() {
                continue;
            }
            let Some((person, sum, wage)) = self.taker(matter, people, work) else {
                continue;
            };
            self.buy(matter, Property::Machine(work.machine), person, sum);
            let firm = self.firms.last_mut().expect("just opened");
            firm.wage = Amount::new(wage);
            firm.shifts = 1;
        }
        self.take_ships(matter, people);
    }

    fn take_ships(&mut self, matter: &mut Matter, people: &People) {
        for ship in (0..matter.ships().len()).map(ShipId::new) {
            let State::Docked(here) = matter.ships()[ship.index()].state() else {
                continue;
            };
            let property = Property::Ship(ship);
            let mut firms = self.firms.iter();
            if firms.any(|firm| !firm.closed && firm.property == property) {
                continue;
            }
            let Some((person, savings)) = self.richest(matter, people) else {
                continue;
            };
            let (_, fuel) = self.fuel_needed(matter, ship, here);
            let cargo = self.quote(matter.cargo_of(ship));
            let wanted = fuel.saturating_add(cargo.saturating_mul(matter.capacity(ship)));
            if savings > 0 && savings >= fuel {
                self.buy(matter, property, person, savings.min(wanted));
            }
        }
    }

    // A new company, with the money its owner puts in. It gets nothing else.
    fn buy(&mut self, matter: &mut Matter, property: Property, owner: PersonId, sum: u64) {
        let account = matter.open_account();
        matter.transfer(&[Movement::Pay {
            from: self.purses[owner.index()],
            to: account,
            currency: CURRENCY,
            amount: Amount::new(sum),
        }]);
        self.open(property, Some(owner), account, matter);
    }

    fn richest(&self, matter: &Matter, people: &People) -> Option<(PersonId, u64)> {
        people
            .ids()
            .map(|id| (id, self.purse(matter, id).units()))
            .max_by_key(|&(id, savings)| (savings, std::cmp::Reverse(id.index())))
    }

    // Who takes a machine over, what they put in and the wage that money can pay.
    fn taker(
        &self,
        matter: &Matter,
        people: &People,
        work: &Workplace,
    ) -> Option<(PersonId, u64, u64)> {
        // Nothing is left to dig.
        let dug_out =
            matches!(work.machine, Machine::Extractor(_)) && matter.is_starved(work.machine);
        if dug_out {
            return None;
        }
        let place = matter.place_of(work.machine);
        let unfed = matter.recipe_of(work.machine).is_some_and(|(recipe, _)| {
            let mut inputs = recipe.inputs.iter();
            inputs.any(|&(good, _)| self.on_sale(matter, place, good).is_none())
        });
        if unfed {
            return None;
        }
        let (person, savings) = self.richest(matter, people)?;
        let team = u64::from(work.crew) * CUSHION;
        let inputs = self.inputs(matter, work.machine, self.batches(matter, work.machine));
        let wage = (savings.checked_sub(inputs)? / team).min(self.first_wage.units());
        if wage < self.lowest_wage {
            return None;
        }
        let daily = matter.daily_output(work.machine);
        let revenue = self
            .quote((place, matter.output_of(work.machine)))
            .saturating_mul(daily);
        let wages = wage * u64::from(work.crew) * u64::from(SHIFTS);
        let cost = wages.saturating_add(inputs);
        (revenue > cost).then(|| (person, wage * team + inputs, wage))
    }

    fn batches(&self, matter: &Matter, machine: Machine) -> u64 {
        matter.recipe_of(machine).map_or(0, |(_, batches)| batches)
    }

    // What the inputs of some batches cost where the machine is.
    pub(super) fn inputs(&self, matter: &Matter, machine: Machine, batches: u64) -> u64 {
        let place = matter.place_of(machine);
        let one: u64 = matter.recipe_of(machine).map_or(0, |(recipe, _)| {
            let cost =
                |&(good, q): &(GoodId, Quantity)| q.units() * self.cost_of(matter, place, good);
            recipe.inputs.iter().map(cost).sum()
        });
        one.saturating_mul(batches)
    }
}

#[cfg(test)]
mod tests;
