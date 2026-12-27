//! Teams: some machines only run while enough workers are at their post.

use serde::{Deserialize, Serialize};

use super::{Matter, PlaceId, Plan};
use crate::ledger::GoodId;

/// A machine of the world, by its rank in the setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Machine {
    /// An extractor.
    Extractor(usize),
    /// A factory.
    Factory(usize),
}

// How many workers a machine needs to start, and how many are there.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(super) struct Crew {
    needed: u32,
    present: u32,
}

impl Crew {
    pub(super) fn new(needed: u32) -> Self {
        Self { needed, present: 0 }
    }
}

impl Matter {
    pub(super) fn staffed(&self, machine: Machine) -> bool {
        self.crews
            .get(&machine)
            .is_none_or(|crew| crew.present >= crew.needed)
    }

    /// The place a machine stands in.
    pub fn place_of(&self, machine: Machine) -> PlaceId {
        match machine {
            Machine::Extractor(rank) => self.deposits[self.extractors[rank].deposit].place,
            Machine::Factory(rank) => self.factories[rank].place,
        }
    }

    /// What a machine gives.
    pub fn output_of(&self, machine: Machine) -> GoodId {
        match machine {
            Machine::Extractor(rank) => self.deposits[self.extractors[rank].deposit].good,
            Machine::Factory(rank) => self.recipes[self.factories[rank].recipe].output.0,
        }
    }

    /// How many workers are at a machine right now.
    pub fn present(&self, machine: Machine) -> u32 {
        self.crews.get(&machine).map_or(0, |crew| crew.present)
    }

    // A worker reaches their post: an idle machine may start.
    pub(crate) fn clock_in(&mut self, machine: Machine, plan: &mut Plan) {
        self.crew_of(machine).present += 1;
        match machine {
            Machine::Extractor(number) => self.plan_extraction(number, plan),
            Machine::Factory(number) => self.start_batch(number, plan),
        }
    }

    // A worker leaves: what has started goes on to its end.
    pub(crate) fn clock_out(&mut self, machine: Machine) {
        self.crew_of(machine).present -= 1;
    }

    fn crew_of(&mut self, machine: Machine) -> &mut Crew {
        self.crews
            .get_mut(&machine)
            .expect("a job is always at a machine with a team")
    }
}
