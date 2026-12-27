//! Needs as they are lived: each is kept as the date it was last satisfied, so nothing drifts
//! hour by hour. The longest wait is remembered, so that a world can be judged.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::profile::{Demand, NeedId, Satisfaction};
use super::{People, PersonId};
use crate::matter::{Matter, PlaceId};
use crate::time::GameTime;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
struct Record {
    last: GameTime,
    longest: u64,
}

impl Record {
    fn waited(&self, now: GameTime) -> u64 {
        now.seconds() - self.last.seconds()
    }
}

// A need is born just satisfied. A need once lost keeps its longest wait.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub(super) struct Needs(BTreeMap<NeedId, Record>);

impl Needs {
    pub(super) fn since(&self, need: NeedId, now: GameTime) -> u64 {
        self.0.get(&need).map_or(0, |record| record.waited(now))
    }

    pub(super) fn satisfy(&mut self, need: NeedId, now: GameTime) {
        let record = self.0.entry(need).or_default();
        record.longest = record.longest.max(record.waited(now));
        record.last = now;
    }

    // Follows a change of profile: a wait stops with its need, and starts with it.
    pub(super) fn follow(&mut self, before: &[Demand], after: &[Demand], now: GameTime) {
        let has = |demands: &[Demand], need| demands.iter().any(|demand| demand.need == need);
        for demand in before {
            if !has(after, demand.need) {
                self.satisfy(demand.need, now);
            }
        }
        for demand in after {
            if !has(before, demand.need) {
                self.0.entry(demand.need).or_default().last = now;
            }
        }
    }
}

impl People {
    /// The longest an inhabitant has gone without something they needed, up to now.
    pub fn longest_without(&self, id: PersonId, need: NeedId, now: GameTime) -> u64 {
        let person = &self.persons[id.index()];
        // Nobody waits for anything once gone.
        let now = person.left.map_or(now, |left| left.min(now));
        let waiting = if person.demand(need).is_some() {
            person.needs.since(need, now)
        } else {
            0
        };
        let longest = person.needs.0.get(&need).map_or(0, |record| record.longest);
        longest.max(waiting)
    }

    /// How long an inhabitant has now gone without something they need.
    pub fn waiting_for(&self, id: PersonId, need: NeedId, now: GameTime) -> u64 {
        let person = &self.persons[id.index()];
        match person.demand(need) {
            Some(_) if person.left.is_none() => person.needs.since(need, now),
            _ => 0,
        }
    }

    // Takes everything that is due, where the inhabitant lives. What is missing is waited for.
    pub(super) fn consume(&mut self, id: PersonId, matter: &mut Matter, now: GameTime) {
        let person = &self.persons[id.index()];
        let due: Vec<NeedId> = person
            .profile
            .iter()
            .filter(|demand| person.needs.since(demand.need, now) >= demand.every)
            .map(|demand| demand.need)
            .collect();
        let place = self.place_of(id);
        for need in due {
            let taken = matches!(self.kinds[need.index()].by, Satisfaction::Take(_));
            if taken && !self.take(id, need, matter, now) {
                self.waiting.entry((place, need)).or_default().insert(id);
            }
        }
    }

    // Goods reached a place: those who waited there for them are served, while there is enough.
    pub(crate) fn serve(&mut self, place: PlaceId, matter: &mut Matter, now: GameTime) {
        for need in (0..self.kinds.len()).map(NeedId::new) {
            let Some(mut queue) = self.waiting.remove(&(place, need)) else {
                continue;
            };
            // Each may have a pantry of their own: one left empty-handed stops nobody else.
            queue.retain(|&id| {
                // While they waited, the need may have gone, or become less frequent.
                let person = &self.persons[id.index()];
                let due = person
                    .demand(need)
                    .is_some_and(|demand| person.needs.since(need, now) >= demand.every);
                due && !self.take(id, need, matter, now)
            });
            if !queue.is_empty() {
                self.waiting.insert((place, need), queue);
            }
        }
    }

    fn take(&mut self, id: PersonId, need: NeedId, matter: &mut Matter, now: GameTime) -> bool {
        let Satisfaction::Take(good) = self.kinds[need.index()].by else {
            return false;
        };
        let place = self.place_of(id);
        let taken = matter.consume(id.index(), place, good);
        if taken {
            self.persons[id.index()].needs.satisfy(need, now);
        }
        taken
    }
}
