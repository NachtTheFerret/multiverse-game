//! The world: its clock, the events to come and the state of chance.

use serde::{Deserialize, Serialize};

use crate::economy::setup::{EconomyError, EconomySetup};
use crate::economy::{Birth, Economy, Property};
use crate::ledger::Ledger;
use crate::matter::setup::{Setup, SetupError};
use crate::matter::{Matter, MatterEvent, PlaceId, Plan, ShipId};
use crate::people::profile::SourceId;
use crate::people::setup::{Population, PopulationError};
use crate::people::sources::SourceError;
use crate::people::{People, PersonId};
use crate::queue::EventQueue;
use crate::random::{Randomness, Stream};
use crate::time::{GameTime, SECONDS_PER_DAY};

pub mod changes;

const PULSES: u32 = 16;
const LONGEST_WAIT: u32 = 86_400;
const _: () = assert!(LONGEST_WAIT as u64 == SECONDS_PER_DAY);

// TestPulse is a placeholder which gives an empty world something to do. It is not game
// content, and is due to be removed (issue 16).
#[derive(Debug, Clone, Serialize, Deserialize)]
enum Event {
    TestPulse { pulse: u32 },
    Matter(MatterEvent),
    // The end of what an inhabitant was doing: one per inhabitant is waiting at any time.
    Person(PersonId),
    // Once a day, free posts are offered to those without one.
    Hiring,
    // Once a day, goods change hands.
    Market,
}

/// Everything that exists. Two worlds built from the same seed and run to the same date are equal.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct World {
    now: GameTime,
    queue: EventQueue<Event>,
    randomness: Randomness,
    events_applied: u64,
    matter: Matter,
    people: People,
    economy: Option<Economy>,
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
            people: People::default(),
            economy: None,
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
        world.matter = Matter::start(Ledger::default(), setup, &[], &mut plan)?;
        world.schedule_matter(plan);
        Ok(world)
    }

    /// The same world with inhabitants, who decide at once what to do. The machines which give
    /// them work only run while their team is there.
    pub fn with_inhabitants(
        seed: u64,
        setup: Setup,
        population: Population,
    ) -> Result<Self, PopulationError> {
        population.check(&setup)?;
        Self::populated(seed, Ledger::default(), setup, population)
    }

    /// The same inhabited world with money: each machine and ship belongs to a company, run by
    /// an inhabitant.
    pub fn with_economy(
        seed: u64,
        setup: Setup,
        population: Population,
        economy: EconomySetup,
    ) -> Result<Self, EconomyError> {
        economy.check(setup.goods.len())?;
        population.check(&setup)?;
        let inhabitants =
            usize::try_from(population.inhabitants).expect("a checked population fits an index");
        let machines = setup.extractors.len() + setup.factories.len();
        let ships = setup.ships.len();
        let birth = Birth::new(&economy, inhabitants, machines + ships);
        let accounts = birth.accounts().to_vec();
        let mut world = Self::populated(seed, birth.ledger, setup, population)?;
        let properties: Vec<Property> = world
            .matter
            .machines()
            .map(Property::Machine)
            .chain((0..ships).map(|rank| Property::Ship(ShipId::new(rank))))
            .collect();
        world.economy = Some(Economy::born(
            &accounts,
            economy,
            &properties,
            &world.people,
            &mut world.matter,
            &mut world.randomness,
        ));
        // Markets open an hour into each day, once the night's production is in.
        let first = world.now.after(SECONDS_PER_DAY / 24);
        world.queue.schedule(first, Event::Market);
        Ok(world)
    }

    // The population has been checked.
    fn populated(
        seed: u64,
        ledger: Ledger,
        setup: Setup,
        population: Population,
    ) -> Result<Self, PopulationError> {
        let mut world = Self::new(seed);
        let mut plan = Plan::new(world.now);
        world.matter = Matter::start(ledger, setup, &population.teams(), &mut plan)?;
        world.schedule_matter(plan);
        world.people = People::born(population, &world.matter, &mut world.randomness);
        for person in world.people.ids() {
            world.queue.schedule(world.now, Event::Person(person));
        }
        let tomorrow = world.now.after(SECONDS_PER_DAY);
        world.queue.schedule(tomorrow, Event::Hiring);
        Ok(world)
    }

    /// Makes a source act, or stop acting, on an inhabitant, from their next decision.
    pub fn set_source(
        &mut self,
        person: PersonId,
        source: SourceId,
        acts: bool,
    ) -> Result<(), SourceError> {
        self.people.set_source(person, source, acts, self.now)
    }

    /// Makes a source act, or stop acting, on whoever lives in a place.
    pub fn set_place_source(
        &mut self,
        place: PlaceId,
        source: SourceId,
        acts: bool,
    ) -> Result<(), SourceError> {
        if place.index() >= self.matter.places().count() {
            return Err(SourceError::UnknownPlace);
        }
        self.people.set_place_source(place, source, acts, self.now)
    }

    /// The money and companies of the world, if it has any.
    pub fn economy(&self) -> Option<&Economy> {
        self.economy.as_ref()
    }

    /// The inhabitants of the world.
    pub fn people(&self) -> &People {
        &self.people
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
                self.settle(plan);
            }
            // Whoever left has one last event waiting, which is dropped.
            Event::Person(person) if self.people.person(person).left().is_some() => {}
            Event::Person(person) => {
                let mut plan = Plan::new(self.now);
                let next =
                    self.people
                        .act(person, &mut self.matter, &mut self.randomness, &mut plan);
                self.queue.schedule(next, Event::Person(person));
                self.settle(plan);
            }
            Event::Hiring => {
                let offers = match &self.economy {
                    Some(economy) => economy.offers(&self.people),
                    None => Vec::new(),
                };
                self.people
                    .hire(&self.matter, &offers, &mut self.randomness);
                let tomorrow = self.now.after(SECONDS_PER_DAY);
                self.queue.schedule(tomorrow, Event::Hiring);
            }
            Event::Market => self.hold_market(),
        }
        self.events_applied += 1;
    }

    fn hold_market(&mut self) {
        let Some(economy) = &mut self.economy else {
            return;
        };
        for (workplace, shift) in economy.review(&mut self.matter, &self.people) {
            self.people.dismiss(workplace, shift, &mut self.matter);
        }
        economy.pay(&mut self.matter, &self.people, &mut self.randomness);
        economy.steer(&self.matter);
        economy.trade(
            &mut self.matter,
            &self.people,
            &mut self.randomness,
            self.now,
        );
        let mut plan = Plan::new(self.now);
        economy.dispatch(&mut self.matter, &mut plan);
        for place in 0..self.matter.places().count() {
            self.matter.wake(PlaceId::new(place), &mut plan);
        }
        self.settle(plan);
        let tomorrow = self.now.after(SECONDS_PER_DAY);
        self.queue.schedule(tomorrow, Event::Market);
    }

    // Serves those who waited where goods arrived, then keeps what the machines planned.
    fn settle(&mut self, plan: Plan) {
        for &place in &plan.restocked {
            self.people.serve(place, &mut self.matter, self.now);
        }
        self.schedule_matter(plan);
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
