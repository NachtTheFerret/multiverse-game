//! Inhabitants who arrive or leave, and posts that open or close, during the life of the world.

use super::setup::Workplace;
use super::{Activity, People, PersonId, day};
use crate::matter::crew::Machine;
use crate::matter::{Matter, PlaceId};
use crate::random::Randomness;
use crate::time::GameTime;

impl People {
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

    pub(super) fn quit(&mut self, id: PersonId, matter: &mut Matter) {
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
}
