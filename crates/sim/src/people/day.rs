//! The day of an inhabitant: when something ends, what comes next.

use std::cmp::Reverse;

use super::profile::{Demand, Satisfaction};
use super::{Activity, Job, People, PersonId, Spot, setup};
use crate::matter::trip::{self, Trip};
use crate::matter::{Matter, Plan};
use crate::random::{Randomness, Stream};
use crate::time::{GameTime, SECONDS_PER_DAY};

const HOUR: u64 = SECONDS_PER_DAY / 24;
const SHIFT: u64 = SECONDS_PER_DAY / setup::SHIFTS as u64;
// Distance walked or ridden in one hour, inside a place.
const SPEED: u64 = 5_000;
// Urgency is the time waited, in percent of the rhythm of the need: a need is wanted from 100.
// Going to work counts as this much, so only a rest twice overdue keeps someone from it.
const WANTED: u64 = 100;
const WORK: u64 = 200;

// A draw from 0 to `bound - 1`.
pub(super) fn draw(randomness: &mut Randomness, bound: usize) -> usize {
    let bound = u32::try_from(bound).expect("there are never that many beds or candidates");
    let drawn = randomness.below(Stream::People, bound);
    usize::try_from(drawn).expect("a draw fits an index")
}

// The first shift of that rank that ends after a date: its start and end, in seconds.
fn shift_after(shift: u32, after: u64) -> (u64, u64) {
    let offset = u64::from(shift) * SHIFT;
    let mut start = after.saturating_sub(offset) / SECONDS_PER_DAY * SECONDS_PER_DAY + offset;
    if start + SHIFT <= after {
        start += SECONDS_PER_DAY;
    }
    (start, start + SHIFT)
}

impl People {
    // What the inhabitant was doing ends. Returns when what they do next will end.
    pub(crate) fn act(
        &mut self,
        id: PersonId,
        matter: &mut Matter,
        randomness: &mut Randomness,
        plan: &mut Plan,
    ) -> GameTime {
        let now = plan.now();
        self.finish(id, matter, plan);
        self.consume(id, matter, now);
        let person = &self.persons[id.index()];
        let (home, at, job) = (Spot::Home(person.home), person.at, person.job);
        // Whoever is still in a building that is no longer their post goes home first.
        let stranded = match at {
            Spot::Work(rank) => job.is_none_or(|job| job.workplace != rank),
            Spot::Home(_) => false,
        };
        let (activity, until) = if stranded {
            let walk = trip::duration(self.spot(at).distance(self.spot(home)), SPEED);
            self.travel(id, at, home, walk, now)
        } else {
            match job {
                Some(job) => self.with_a_post(id, job, matter, randomness, now),
                None => self.at_home(id, None, randomness, now),
            }
        };
        let person = &mut self.persons[id.index()];
        person.activity = activity;
        person.until = until;
        until
    }

    fn finish(&mut self, id: PersonId, matter: &mut Matter, plan: &mut Plan) {
        let now = plan.now();
        let person = &mut self.persons[id.index()];
        match person.activity {
            Activity::Travelling(trip) => {
                person.at = trip.to;
                if let Spot::Work(rank) = trip.to
                    && person.job.is_some_and(|job| job.workplace == rank)
                {
                    matter.clock_in(self.workplaces[rank].machine, plan);
                }
            }
            Activity::Resting { need, since } => {
                // Under half its length, a rest does not count.
                let enough = person
                    .demand(need)
                    .is_some_and(|demand| now.seconds() - since.seconds() >= demand.lasts / 2);
                if enough {
                    person.needs.satisfy(need, now);
                }
            }
            Activity::Free | Activity::Working => {}
        }
    }

    fn with_a_post(
        &mut self,
        id: PersonId,
        job: Job,
        matter: &mut Matter,
        randomness: &mut Randomness,
        now: GameTime,
    ) -> (Activity, GameTime) {
        let person = &self.persons[id.index()];
        let home = Spot::Home(person.home);
        let work = Spot::Work(job.workplace);
        let distance = self.spot(home).distance(self.spot(work));
        let walk = trip::duration(distance, SPEED);
        // A rest more urgent than work sends them home, or keeps them there.
        if self
            .rest_wanted(id, now)
            .is_some_and(|(urgency, _)| urgency > WORK)
        {
            if person.at == work {
                matter.clock_out(self.workplaces[job.workplace].machine);
                return self.travel(id, work, home, walk, now);
            }
            return self.at_home(id, None, randomness, now);
        }
        if person.at == work {
            let (start, end) = shift_after(job.shift, now.seconds());
            if now.seconds() >= start {
                return (Activity::Working, GameTime::from_seconds(end));
            }
            matter.clock_out(self.workplaces[job.workplace].machine);
            return self.travel(id, work, home, walk, now);
        }
        // The next shift that can still be reached before it ends.
        let (start, _) = shift_after(job.shift, now.seconds() + walk);
        let leave = start.saturating_sub(walk).max(now.seconds());
        if leave == now.seconds() {
            return self.travel(id, home, work, walk, now);
        }
        self.at_home(id, Some(leave), randomness, now)
    }

    fn travel(
        &mut self,
        id: PersonId,
        from: Spot,
        to: Spot,
        walk: u64,
        now: GameTime,
    ) -> (Activity, GameTime) {
        let arrives = now.after(walk);
        self.persons[id.index()].at = from;
        let trip = Trip {
            from,
            to,
            departed: now,
            arrives,
        };
        (Activity::Travelling(trip), arrives)
    }

    // The most urgent of the rests that are wanted, with its urgency.
    fn rest_wanted(&self, id: PersonId, now: GameTime) -> Option<(u64, Demand)> {
        let person = &self.persons[id.index()];
        person
            .profile
            .iter()
            .filter(|demand| {
                let by = self.kinds[demand.need.index()].by;
                matches!(by, Satisfaction::Rest { .. })
            })
            .map(|&demand| {
                let waited = person.needs.since(demand.need, now);
                (waited * WANTED / demand.every, demand)
            })
            .filter(|&(urgency, _)| urgency >= WANTED)
            .max_by_key(|&(urgency, demand)| (urgency, Reverse(demand.need)))
    }

    // Rest if one is wanted, or else idle a few hours; never past the time to leave.
    fn at_home(
        &self,
        id: PersonId,
        leave: Option<u64>,
        randomness: &mut Randomness,
        now: GameTime,
    ) -> (Activity, GameTime) {
        let (activity, lasts) = match self.rest_wanted(id, now) {
            Some((_, demand)) => {
                let activity = Activity::Resting {
                    need: demand.need,
                    since: now,
                };
                (activity, demand.lasts)
            }
            None => {
                let hours = 1 + draw(randomness, 3);
                (Activity::Free, hours as u64 * HOUR)
            }
        };
        let end = now.seconds() + lasts;
        let end = leave.map_or(end, |leave| end.min(leave));
        (activity, GameTime::from_seconds(end))
    }
}
