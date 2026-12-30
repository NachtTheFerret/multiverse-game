//! The world: its clock, the events to come and the state of chance.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::catalog::Catalog;
use crate::id::{Id, RegionId};

use crate::queue::EventQueue;
use crate::random::{Randomness, Stream};
use crate::region::entity::Entity;
use crate::region::{EntityError, Position, Region};
use crate::time::{GameTime, SECONDS_PER_DAY};

mod eject;
mod ends;
mod fit;
mod home;
mod means;
mod passage;
mod queue;

pub use ends::End;
pub use means::{LIGHT_YEAR, Means};
pub use passage::{Accepted, Gate, Hazard, Passage, Schedule, Voyage};
pub use queue::{Flow, Offer, Sizes, Transit};

const PULSES: u32 = 16;
const LONGEST_WAIT: u32 = 86_400;
const _: () = assert!(LONGEST_WAIT as u64 == SECONDS_PER_DAY);

// TestPulse is a placeholder which gives an empty world something to do. It is not game
// content, and is due to be removed (issue 16).
#[derive(Debug, Clone, Serialize, Deserialize)]
enum Event {
    TestPulse { pulse: u32 },
}

/// Everything that exists. Two worlds built from the same seed and run to the same date are equal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct World {
    now: GameTime,
    queue: EventQueue<Event>,
    randomness: Randomness,
    events_applied: u64,
    last_order: u64,
    // The pass it was last saved or loaded as; 0 if never. Not part of the world.
    #[serde(skip)]
    saved_pass: u64,
    // The ways between systems, and who is between two of them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    passages: BTreeMap<(Gate, Gate), Passage>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    voyages: BTreeMap<Id<Entity>, Voyage>,
    // Where the systems are, and the means of crossing that need no passage.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    stars: BTreeMap<RegionId, Position>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    means: BTreeMap<String, Means>,
    // Who waits at the entrance of each passage, and what crossings read on a traveller.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    queues: BTreeMap<(Gate, Gate), crate::line::Line>,
    #[serde(default)]
    transit: Transit,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    ends: BTreeMap<Gate, End>,
    // Each region has a photo of its own.
    #[serde(skip)]
    regions: BTreeMap<RegionId, Region>,
}

impl World {
    /// A new world. The seed decides all its chance.
    pub fn new(seed: u64) -> Self {
        let mut world = Self {
            now: GameTime::START,
            queue: EventQueue::default(),
            randomness: Randomness::new(seed),
            events_applied: 0,
            last_order: 0,
            saved_pass: 0,
            passages: BTreeMap::new(),
            voyages: BTreeMap::new(),
            stars: BTreeMap::new(),
            means: BTreeMap::new(),
            queues: BTreeMap::new(),
            transit: Transit::default(),
            ends: BTreeMap::new(),
            regions: BTreeMap::new(),
        };
        for pulse in 0..PULSES {
            world.schedule_pulse(pulse);
        }
        world
    }

    /// The date the world has reached.
    pub fn now(&self) -> GameTime {
        self.now
    }

    /// How many events happened since the birth of the world.
    pub fn events_applied(&self) -> u64 {
        self.events_applied
    }

    /// The rank of the last order the world took into account. Zero until orders exist.
    pub fn last_order(&self) -> u64 {
        self.last_order
    }

    /// The save this world was last written to or read from, 0 if none.
    pub fn saved_pass(&self) -> u64 {
        self.saved_pass
    }

    /// Records that every region is saved as it is, in that pass.
    pub fn mark_saved(&mut self, pass: u64) {
        self.saved_pass = pass;
        self.regions.values_mut().for_each(Region::mark_saved);
    }

    pub(crate) fn restore_region(&mut self, mut region: Region) {
        region.mark_saved();
        self.regions.insert(region.id(), region);
    }

    /// The regions, by number.
    pub fn regions(&self) -> impl Iterator<Item = &Region> {
        self.regions.values()
    }

    /// The region with that number.
    pub fn region(&self, id: RegionId) -> Option<&Region> {
        self.regions.get(&id)
    }

    /// The region with that number, created empty if the world did not have it.
    pub fn region_mut(&mut self, id: RegionId) -> &mut Region {
        let (now, transit) = (self.now, self.transit);
        self.regions.entry(id).or_insert_with(|| {
            let mut region = Region::new(id, now);
            region.set_transit(transit);
            region
        })
    }

    /// Applies every event up to `until` included, then sets the clock there.
    /// A date already passed changes nothing: the clock never goes back.
    pub fn run_until(&mut self, until: GameTime) {
        while let Some((date, event)) = self.queue.pop_due(until) {
            self.now = date;
            self.apply(event);
        }
        self.now = self.now.max(until);
    }

    /// Lets one day go by: the events due, then the beat of every region.
    pub fn pass_day(&mut self, catalog: &Catalog) -> Result<(), EntityError> {
        let next = self.now.after(SECONDS_PER_DAY);
        self.run_until(next);
        self.serve(catalog, next)?;
        self.sweep(catalog, next);
        self.collapse(catalog, next);
        self.deliver(catalog, next)?;
        let seed = self.randomness.seed();
        for region in self.regions.values_mut() {
            region.beat(catalog, next, seed)?;
        }
        self.live_aboard(catalog, next, seed)?;
        Ok(())
    }

    fn apply(&mut self, event: Event) {
        match event {
            Event::TestPulse { pulse } => self.schedule_pulse(pulse),
        }
        self.events_applied += 1;
    }

    fn schedule_pulse(&mut self, pulse: u32) {
        let wait = self.randomness.below(Stream::TestPulse, LONGEST_WAIT) + 1;
        let date = self.now.after(u64::from(wait));
        self.queue.schedule(date, Event::TestPulse { pulse });
    }
}

#[cfg(test)]
mod tests;
