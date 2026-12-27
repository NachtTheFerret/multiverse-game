//! Inhabitants: their needs, their home and post, and what they do next.
//!
//! An inhabitant decides when what they were doing ends, never in between. Nothing saves them:
//! where there is no food or water, they go without.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::ledger::GoodId;
use crate::matter::trip::{Point, Trip};
use crate::matter::{Matter, PlaceId};
use crate::random::Randomness;
use crate::time::GameTime;
use profile::{Demand, NeedId, NeedKind, Satisfaction, Source, SourceId};
use setup::{Home, Population, Workplace};

pub mod changes;
pub mod day;
mod hiring;
pub mod needs;
pub mod profile;
pub mod setup;
pub mod sources;

/// An inhabitant, known by their rank at birth.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PersonId(usize);

impl PersonId {
    /// The inhabitant of that rank.
    pub const fn new(rank: usize) -> Self {
        Self(rank)
    }

    /// Their rank.
    pub const fn index(self) -> usize {
        self.0
    }
}

/// A building an inhabitant goes to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Spot {
    /// A home, by rank.
    Home(usize),
    /// A workplace, by rank.
    Work(usize),
}

/// A post: a workplace and the shift held there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Job {
    /// The workplace, by rank.
    pub workplace: usize,
    /// Which third of the day, from 0.
    pub shift: u32,
}

// What a company offers for the posts of a workplace.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Offer {
    // Teams wanted, of the three of a day.
    pub(crate) shifts: u32,
    pub(crate) wage: u64,
}

/// What an inhabitant is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Activity {
    /// Resting at home, to satisfy a need.
    Resting {
        /// The need.
        need: NeedId,
        /// When they started.
        since: GameTime,
    },
    /// Awake at home, with nothing to do.
    Free,
    /// At their post.
    Working,
    /// Between two buildings of their place.
    Travelling(Trip<Spot>),
}

/// One inhabitant.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Person {
    home: usize,
    job: Option<Job>,
    // The building they are in; while travelling, the one they left.
    at: Spot,
    activity: Activity,
    until: GameTime,
    // Sources of their own; those of their place are kept by place.
    sources: BTreeSet<SourceId>,
    profile: Vec<Demand>,
    needs: needs::Needs,
    // The entry stays after they left: it is the trace of their life.
    left: Option<GameTime>,
}

impl Person {
    /// Their home, by rank.
    pub fn home(&self) -> usize {
        self.home
    }

    /// Their post, if they found one.
    pub fn job(&self) -> Option<Job> {
        self.job
    }

    /// What they are doing.
    pub fn activity(&self) -> Activity {
        self.activity
    }

    /// When they left the world, if they did.
    pub fn left(&self) -> Option<GameTime> {
        self.left
    }

    /// What they need, at their own rhythm.
    pub fn profile(&self) -> &[Demand] {
        &self.profile
    }

    pub(super) fn demand(&self, need: NeedId) -> Option<Demand> {
        self.profile
            .iter()
            .copied()
            .find(|demand| demand.need == need)
    }

    /// When that ends, and they decide again.
    pub fn until(&self) -> GameTime {
        self.until
    }
}

/// Every inhabitant of the world.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct People {
    kinds: Vec<NeedKind>,
    sources: Vec<Source>,
    of_places: BTreeSet<(PlaceId, SourceId)>,
    // Sources every newcomer carries.
    everyone: Vec<SourceId>,
    // Workplaces whose machine is gone, by rank: ranks are never reused.
    closed: BTreeSet<usize>,
    homes: Vec<Home>,
    workplaces: Vec<Workplace>,
    persons: Vec<Person>,
    // Who is waiting at a place for the good of a need.
    waiting: BTreeMap<(PlaceId, NeedId), BTreeSet<PersonId>>,
}

impl People {
    /// Every inhabitant still there, by rank.
    pub fn ids(&self) -> impl Iterator<Item = PersonId> + '_ {
        (0..self.persons.len())
            .map(PersonId)
            .filter(|id| self.persons[id.0].left.is_none())
    }

    /// One inhabitant.
    pub fn person(&self, id: PersonId) -> &Person {
        &self.persons[id.0]
    }

    /// The workplaces, by rank, those whose machine is gone included.
    pub fn workplaces(&self) -> &[Workplace] {
        &self.workplaces
    }

    /// Whether the machine of a workplace is gone.
    pub fn is_closed(&self, workplace: usize) -> bool {
        self.closed.contains(&workplace)
    }

    // The goods an inhabitant eats or drinks, each once.
    pub(crate) fn goods_taken(&self, id: PersonId) -> BTreeSet<GoodId> {
        let demands = self.persons[id.0].profile.iter();
        demands
            .filter_map(|demand| match self.kinds[demand.need.index()].by {
                Satisfaction::Take(good) => Some(good),
                Satisfaction::Rest { .. } => None,
            })
            .collect()
    }

    /// The place an inhabitant lives in.
    pub fn place_of(&self, id: PersonId) -> PlaceId {
        self.homes[self.persons[id.0].home].place
    }

    /// Every need an inhabitant may have, by rank.
    pub fn need_kinds(&self) -> &[NeedKind] {
        &self.kinds
    }

    /// Where an inhabitant is inside their place, at a date of their present activity.
    pub fn position(&self, id: PersonId, at: GameTime) -> Point {
        let person = &self.persons[id.0];
        match person.activity {
            Activity::Travelling(trip) => {
                trip.position(self.spot(trip.from), self.spot(trip.to), at)
            }
            _ => self.spot(person.at),
        }
    }

    fn spot(&self, spot: Spot) -> Point {
        match spot {
            Spot::Home(rank) => self.homes[rank].at,
            Spot::Work(rank) => self.workplaces[rank].at,
        }
    }

    // Everybody is born at home, every need satisfied, and with a post if one is left in their place.
    // The population has been checked: there is a bed for each.
    pub(crate) fn born(
        population: Population,
        matter: &Matter,
        randomness: &mut Randomness,
    ) -> Self {
        let mut people = Self {
            kinds: population.needs,
            sources: population.sources,
            of_places: population.of_places.into_iter().collect(),
            everyone: population.everyone,
            closed: BTreeSet::new(),
            homes: population.homes,
            workplaces: population.workplaces,
            persons: Vec::new(),
            waiting: BTreeMap::new(),
        };
        people.house(population.inhabitants, randomness);
        people.hire(matter, &[], randomness);
        people
    }

    // Each newborn takes one of the free beds, any of them.
    fn house(&mut self, inhabitants: u32, randomness: &mut Randomness) {
        let mut beds: Vec<usize> = (0..self.homes.len())
            .flat_map(|home| (0..self.homes[home].beds).map(move |_| home))
            .collect();
        for _ in 0..inhabitants {
            let home = beds.swap_remove(day::draw(randomness, beds.len()));
            self.settle_in(home, GameTime::START);
        }
    }

    // Someone new in a home, with every need just satisfied and no post yet.
    fn settle_in(&mut self, home: usize, now: GameTime) -> PersonId {
        let id = PersonId(self.persons.len());
        self.persons.push(Person {
            home,
            job: None,
            at: Spot::Home(home),
            activity: Activity::Free,
            until: now,
            sources: self.everyone.iter().copied().collect(),
            profile: Vec::new(),
            needs: needs::Needs::default(),
            left: None,
        });
        self.reprofile(id, now);
        id
    }
}

#[cfg(test)]
mod tests;
