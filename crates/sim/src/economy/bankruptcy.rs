//! Bankruptcies and takeovers: a company that stays unable to pay a team closes and its goods
//! are sold. An inhabitant with savings may then put them into its idle machine.

use super::work::{CUSHION, holders};
use super::{CURRENCY, Economy, Property};
use crate::ledger::{Amount, GoodId, Movement, Quantity};
use crate::matter::Matter;
use crate::matter::crew::Machine;
use crate::people::setup::{SHIFTS, Workplace};
use crate::people::{People, PersonId};

// Days a company may stay without a team and without the money for one.
const GRACE: u32 = 28;

impl Economy {
    pub(super) fn fail(&mut self, matter: &mut Matter, people: &People) {
        let holders = holders(people);
        for (rank, work) in people.workplaces().iter().enumerate() {
            let Some(at) = self.firm_of(work.machine) else {
                continue;
            };
            // One day of one team at the lowest wage, and one batch.
            let needed = u64::from(work.crew) + self.inputs(matter, work.machine, 1);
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
    }

    // Each machine without a company goes to the richest inhabitant who can pay a team and a
    // day of inputs, if what it makes would sell for more than it costs.
    pub(super) fn take_over(&mut self, matter: &mut Matter, people: &People) {
        for work in people.workplaces() {
            if self.firm_of(work.machine).is_some() {
                continue;
            }
            let Some((person, sum, wage)) = self.taker(matter, people, work) else {
                continue;
            };
            let account = matter.open_account();
            matter.transfer(&[Movement::Pay {
                from: self.purses[person.index()],
                to: account,
                currency: CURRENCY,
                amount: Amount::new(sum),
            }]);
            self.open(
                Property::Machine(work.machine),
                Some(person),
                account,
                matter,
            );
            let firm = self.firms.last_mut().expect("just opened");
            firm.wage = Amount::new(wage);
            firm.shifts = 1;
        }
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
        let (person, savings) = people
            .ids()
            .map(|id| (id, self.purse(matter, id).units()))
            .max_by_key(|&(id, savings)| (savings, std::cmp::Reverse(id.index())))?;
        let team = u64::from(work.crew) * CUSHION;
        let inputs = self.inputs(matter, work.machine, self.batches(matter, work.machine));
        let wage = (savings.checked_sub(inputs)? / team).min(self.first_wage.units());
        if wage == 0 {
            return None;
        }
        let place = matter.place_of(work.machine);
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
