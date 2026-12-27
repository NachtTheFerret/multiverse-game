//! Thirst, hunger and sleep, kept as the date each was last satisfied: nothing drifts hour by
//! hour. The longest wait is remembered, so that a world can be judged.

use serde::{Deserialize, Serialize};

use super::{People, PersonId};
use crate::matter::{Matter, PlaceId};
use crate::time::GameTime;

// Water and food are taken again once this long has passed: one of each a day.
const DUE_AFTER: u64 = 20 * 3_600;

/// Something an inhabitant cannot do without.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Need {
    /// Thirst.
    Water,
    /// Hunger.
    Food,
    /// Sleep.
    Rest,
}

impl Need {
    /// Every need.
    pub const ALL: [Self; 3] = [Self::Water, Self::Food, Self::Rest];
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
struct Record {
    last: GameTime,
    longest: u64,
}

// Everybody is born with every need just satisfied.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub(super) struct Needs {
    water: Record,
    food: Record,
    rest: Record,
}

impl Needs {
    fn record(&self, need: Need) -> &Record {
        match need {
            Need::Water => &self.water,
            Need::Food => &self.food,
            Need::Rest => &self.rest,
        }
    }

    pub(super) fn since(&self, need: Need, now: GameTime) -> u64 {
        now.seconds() - self.record(need).last.seconds()
    }

    pub(super) fn satisfy(&mut self, need: Need, now: GameTime) {
        let waited = self.since(need, now);
        let record = match need {
            Need::Water => &mut self.water,
            Need::Food => &mut self.food,
            Need::Rest => &mut self.rest,
        };
        record.longest = record.longest.max(waited);
        record.last = now;
    }
}

impl People {
    /// The longest an inhabitant has gone without something, up to now.
    pub fn longest_without(&self, id: PersonId, need: Need, now: GameTime) -> u64 {
        let needs = &self.persons[id.index()].needs;
        needs.record(need).longest.max(needs.since(need, now))
    }

    // Drinks and eats what is due, where the inhabitant lives. What is missing is waited for.
    pub(super) fn consume(&mut self, id: PersonId, matter: &mut Matter, now: GameTime) {
        for need in [Need::Water, Need::Food] {
            if self.persons[id.index()].needs.since(need, now) < DUE_AFTER {
                continue;
            }
            let place = self.place_of(id);
            if !self.take(id, need, matter, now) {
                self.waiting.entry((place, need)).or_default().insert(id);
            }
        }
    }

    // Goods reached a place: those who waited there for them are served, while there is enough.
    pub(crate) fn serve(&mut self, place: PlaceId, matter: &mut Matter, now: GameTime) {
        for need in [Need::Water, Need::Food] {
            let Some(mut queue) = self.waiting.remove(&(place, need)) else {
                continue;
            };
            while let Some(&id) = queue.first() {
                if !self.take(id, need, matter, now) {
                    break;
                }
                queue.pop_first();
            }
            if !queue.is_empty() {
                self.waiting.insert((place, need), queue);
            }
        }
    }

    fn take(&mut self, id: PersonId, need: Need, matter: &mut Matter, now: GameTime) -> bool {
        let Some((water, food)) = self.goods else {
            return false;
        };
        let good = match need {
            Need::Water => water,
            Need::Food => food,
            // Sleep is not taken from a stock.
            Need::Rest => return false,
        };
        let place = self.place_of(id);
        let taken = matter.consume(place, good);
        if taken {
            self.persons[id.index()].needs.satisfy(need, now);
        }
        taken
    }
}
