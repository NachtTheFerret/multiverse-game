//! The world: its clock, the events to come and the state of chance.

use serde::{Deserialize, Serialize};

use crate::matter::setup::{Setup, SetupError};
use crate::matter::{Matter, MatterEvent, Plan};
use crate::queue::EventQueue;
use crate::random::{Randomness, Stream};
use crate::time::{GameTime, SECONDS_PER_DAY};

const PULSES: u32 = 16;
const LONGEST_WAIT: u32 = 86_400;
const _: () = assert!(LONGEST_WAIT as u64 == SECONDS_PER_DAY);

// Placeholder until the inhabitants exist: it only gives the clock something to do.
// It is not game content.
#[derive(Debug, Clone, Serialize, Deserialize)]
enum Event {
    TestPulse { pulse: u32 },
    Matter(MatterEvent),
}

/// Everything that exists. Two worlds built from the same seed and run to the same date are equal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct World {
    now: GameTime,
    queue: EventQueue<Event>,
    randomness: Randomness,
    events_applied: u64,
    matter: Matter,
}

impl World {
    /// A new world. The seed decides all its chance.
    pub fn new(seed: u64) -> Self {
        let mut world = Self {
            now: GameTime::START,
            queue: EventQueue::default(),
            randomness: Randomness::new(seed),
            events_applied: 0,
            matter: Matter::default(),
        };
        for pulse in 0..PULSES {
            world.schedule_pulse(pulse);
        }
        world
    }

    /// A new world with places, deposits, machines and ships, which start working at once.
    pub fn with_matter(seed: u64, setup: Setup) -> Result<Self, SetupError> {
        let mut world = Self::new(seed);
        let mut plan = Plan::new(world.now);
        world.matter = Matter::start(setup, &mut plan)?;
        world.schedule_matter(plan);
        Ok(world)
    }

    /// The places of the world, what they hold and what moves between them.
    pub fn matter(&self) -> &Matter {
        &self.matter
    }

    /// The date the world has reached.
    pub fn now(&self) -> GameTime {
        self.now
    }

    /// How many events happened since the birth of the world.
    pub fn events_applied(&self) -> u64 {
        self.events_applied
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

    fn apply(&mut self, event: Event) {
        match event {
            Event::TestPulse { pulse } => self.schedule_pulse(pulse),
            Event::Matter(event) => {
                let mut plan = Plan::new(self.now);
                self.matter.apply(event, &mut plan);
                self.schedule_matter(plan);
            }
        }
        self.events_applied += 1;
    }

    fn schedule_matter(&mut self, plan: Plan) {
        for (date, event) in plan.events {
            self.queue.schedule(date, Event::Matter(event));
        }
    }

    fn schedule_pulse(&mut self, pulse: u32) {
        let wait = self.randomness.below(Stream::TestPulse, LONGEST_WAIT) + 1;
        let date = self.now.after(u64::from(wait));
        self.queue.schedule(date, Event::TestPulse { pulse });
    }
}

#[cfg(test)]
mod tests;
