//! Inhabitants: their needs, their home and post, and what they do next.
//!
//! An inhabitant decides when what they were doing ends, never in between. Nothing saves them:
//! where there is no food or water, they go without.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::matter::crew::Machine;
use crate::matter::trip::{Point, Trip};
use crate::matter::{Matter, PlaceId};
use crate::random::Randomness;
use crate::time::GameTime;
use profile::{Demand, NeedId, NeedKind, Source, SourceId};
use setup::{Home, Population, Workplace};

pub mod day;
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
        people.hire(matter, randomness);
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

    // A newcomer takes any free bed of the place, if there is one.
    pub(crate) fn arrive(
        &mut self,
        place: PlaceId,
        randomness: &mut Randomness,
        now: GameTime,
    ) -> Option<PersonId> {
        let mut taken = vec![0; self.homes.len()];
        for id in self.ids() {
            taken[self.persons[id.0].home] += 1;
        }
        let beds: Vec<usize> = (0..self.homes.len())
            .filter(|&home| self.homes[home].place == place)
            .flat_map(|home| {
                let free = self.homes[home].beds.saturating_sub(taken[home]);
                (0..free).map(move |_| home)
            })
            .collect();
        if beds.is_empty() {
            return None;
        }
        let home = beds[day::draw(randomness, beds.len())];
        Some(self.settle_in(home, now))
    }

    // Their bed and post are free again, and nobody keeps anything for them.
    // Returns false if nobody of that rank is there.
    pub(crate) fn leave(&mut self, id: PersonId, matter: &mut Matter, now: GameTime) -> bool {
        if self.persons.get(id.0).is_none_or(|p| p.left.is_some()) {
            return false;
        }
        self.quit(id, matter);
        self.persons[id.0].left = Some(now);
        self.waiting.retain(|_, queue| {
            queue.remove(&id);
            !queue.is_empty()
        });
        true
    }

    fn quit(&mut self, id: PersonId, matter: &mut Matter) {
        let person = &mut self.persons[id.0];
        if let Some(job) = person.job.take()
            && person.activity == Activity::Working
        {
            matter.clock_out(self.workplaces[job.workplace].machine);
        }
    }

    // The posts of a machine that is gone close. Their holders go home when they next decide.
    pub(crate) fn close_posts(&mut self, machine: Machine, matter: &mut Matter) {
        for workplace in 0..self.workplaces.len() {
            if self.workplaces[workplace].machine != machine {
                continue;
            }
            self.closed.insert(workplace);
            let holders: Vec<PersonId> = self
                .ids()
                .filter(|id| {
                    let job = self.persons[id.0].job;
                    job.is_some_and(|job| job.workplace == workplace)
                })
                .collect();
            for id in holders {
                self.quit(id, matter);
            }
        }
    }

    // The posts of a new machine, filled at the next hiring.
    pub(crate) fn open_posts(&mut self, workplace: Workplace) {
        self.workplaces.push(workplace);
    }

    // A machine needs its whole team, so the posts a shift lacks are filled together or not at
    // all: when people are short, some machines run part of the day rather than none at all.
    // Every workplace gets its first shift before any gets a second one.
    pub(crate) fn hire(&mut self, matter: &Matter, randomness: &mut Randomness) {
        let mut held: BTreeMap<(usize, u32), u32> = BTreeMap::new();
        for id in self.ids() {
            if let Some(job) = self.persons[id.0].job {
                *held.entry((job.workplace, job.shift)).or_default() += 1;
            }
        }
        for shift in 0..setup::SHIFTS {
            for workplace in 0..self.workplaces.len() {
                let holders = held.get(&(workplace, shift)).copied().unwrap_or(0);
                let missing = self.workplaces[workplace].crew.saturating_sub(holders);
                if missing > 0 && !self.closed.contains(&workplace) {
                    self.fill(Job { workplace, shift }, missing, matter, randomness);
                }
            }
        }
    }

    // Each post goes to someone living near, though not always the nearest.
    fn fill(&mut self, job: Job, missing: u32, matter: &Matter, randomness: &mut Randomness) {
        const CHOICE: usize = 5;
        let work = &self.workplaces[job.workplace];
        let place = matter.place_of(work.machine);
        let mut near: Vec<(u64, usize)> = self
            .ids()
            .filter_map(|id| {
                let person = &self.persons[id.0];
                let home = self.homes[person.home];
                (person.job.is_none() && home.place == place)
                    .then(|| (home.at.distance(work.at), id.0))
            })
            .collect();
        let missing = usize::try_from(missing).expect("a checked crew fits an index");
        if near.len() < missing {
            return;
        }
        near.sort_unstable();
        for _ in 0..missing {
            let chosen = day::draw(randomness, near.len().min(CHOICE));
            let (_, rank) = near.remove(chosen);
            self.persons[rank].job = Some(job);
        }
    }
}

#[cfg(test)]
mod tests;
