//! Machines: extractors take goods out of deposits, factories turn goods into others.

use super::crew::Machine;
use super::{Matter, MatterEvent, Plan};
use crate::ledger::{Movement, Quantity, Sink, Source};

impl Matter {
    pub(super) fn plan_extraction(&mut self, extractor: usize, plan: &mut Plan) {
        let machine = &self.extractors[extractor];
        // An empty deposit stops its extractor for good.
        let empty = self.deposits[machine.deposit].left.units() == 0;
        let cycle = machine.cycle;
        let gone = !self.has_machine(Machine::Extractor(extractor));
        let machine = Machine::Extractor(extractor);
        if empty || gone || !self.staffed(machine) || self.is_full(machine) {
            return;
        }
        if !self.digging.contains(&extractor) {
            let slow = self.maintain_machine(machine);
            self.digging.insert(extractor);
            self.count_run(machine);
            plan.after(cycle * slow, MatterEvent::Extracted(extractor));
        }
    }

    pub(super) fn extract(&mut self, extractor: usize, plan: &mut Plan) {
        self.digging.remove(&extractor);
        let machine = &self.extractors[extractor];
        let number = machine.deposit;
        let deposit = &mut self.deposits[number];
        let taken = machine.per_cycle.units().min(deposit.left.units());
        deposit.left = Quantity::new(deposit.left.units() - taken);
        self.extracted[number] = Quantity::new(self.extracted[number].units() + taken);
        let (place, good) = (deposit.place, deposit.good);
        self.add(&[Movement::Create {
            to: self.store_of(Machine::Extractor(extractor)),
            good,
            quantity: Quantity::new(taken),
            source: Source::Deposit,
        }]);
        self.plan_extraction(extractor, plan);
        self.wake(place, plan);
    }

    // The inputs go into the machine at the start of a batch: all of them, or none.
    pub(super) fn start_batch(&mut self, factory: usize, plan: &mut Plan) {
        let machine = Machine::Factory(factory);
        if self.busy.contains(&factory) || !self.has_machine(machine) || !self.staffed(machine) {
            return;
        }
        if self.is_full(machine) {
            return;
        }
        let from = self.store_of(machine);
        let machine = &self.factories[factory];
        let recipe = &self.recipes[machine.recipe];
        let inputs: Vec<Movement> = recipe
            .inputs
            .iter()
            .map(|&(good, quantity)| Movement::Destroy {
                from,
                good,
                quantity,
                sink: Sink::Production,
            })
            .collect();
        let duration = recipe.duration;
        if self.ledger.apply(&inputs).is_ok() {
            self.busy.insert(factory);
            let slow = self.maintain_machine(Machine::Factory(factory));
            self.count_run(Machine::Factory(factory));
            plan.after(duration * slow, MatterEvent::Produced(factory));
        }
    }

    pub(super) fn produce(&mut self, factory: usize, plan: &mut Plan) {
        let to = self.store_of(Machine::Factory(factory));
        let machine = &self.factories[factory];
        let place = machine.place;
        let (good, quantity) = self.recipes[machine.recipe].output;
        self.busy.remove(&factory);
        self.add(&[Movement::Create {
            to,
            good,
            quantity,
            source: Source::Production,
        }]);
        self.wake(place, plan);
    }
}
