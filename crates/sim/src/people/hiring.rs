//! Who holds which post: at birth, then once a day for the posts left free.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::{Job, Offer, People, PersonId, day, setup};
use crate::matter::Matter;
use crate::random::Randomness;

impl People {
    // A machine needs its whole team, so the posts a shift lacks are filled together or not at
    // all: when people are short, some machines run part of the day rather than none at all.
    // Every workplace gets its first shift before any gets a second one.
    // With offers, only the teams wanted are hired, the best paid first.
    pub(crate) fn hire(&mut self, matter: &Matter, offers: &[Offer], randomness: &mut Randomness) {
        let mut held: BTreeMap<(usize, u32), u32> = BTreeMap::new();
        for id in self.ids() {
            if let Some(job) = self.persons[id.0].job {
                *held.entry((job.workplace, job.shift)).or_default() += 1;
            }
        }
        let mut order: Vec<usize> = (0..self.workplaces.len()).collect();
        order.sort_by_key(|&at| Reverse(offers.get(at).map_or(0, |offer| offer.wage)));
        for shift in 0..setup::SHIFTS {
            for &workplace in &order {
                if offers
                    .get(workplace)
                    .is_some_and(|offer| shift >= offer.shifts)
                {
                    continue;
                }
                let holders = held.get(&(workplace, shift)).copied().unwrap_or(0);
                let missing = self.workplaces[workplace].crew.saturating_sub(holders);
                if missing > 0 && !self.closed.contains(&workplace) {
                    self.fill(Job { workplace, shift }, missing, matter, randomness);
                }
            }
        }
    }

    // Sends a whole team away from its post.
    pub(crate) fn dismiss(&mut self, workplace: usize, shift: u32, matter: &mut Matter) {
        let job = Job { workplace, shift };
        let team: Vec<PersonId> = self
            .ids()
            .filter(|id| self.persons[id.0].job == Some(job))
            .collect();
        for id in team {
            self.quit(id, matter);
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
