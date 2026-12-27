//! The day of an inhabitant: when something ends, what comes next.

use super::needs::Need;
use super::{Activity, Job, People, PersonId, Spot, setup};
use crate::matter::trip::{self, Trip};
use crate::matter::{Matter, Plan};
use crate::random::{Randomness, Stream};
use crate::time::{GameTime, SECONDS_PER_DAY};

const HOUR: u64 = SECONDS_PER_DAY / 24;
const SHIFT: u64 = SECONDS_PER_DAY / setup::SHIFTS as u64;
// Distance walked or ridden in one hour, inside a place.
const SPEED: u64 = 5_000;
// Sleep is wanted after this long awake, and lasts this long.
const AWAKE: u64 = 14 * HOUR;
const NIGHT: u64 = 8 * HOUR;
// A shorter sleep is only a nap and does not count as rest.
const REAL_SLEEP: u64 = 4 * HOUR;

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
        let (activity, until) = match self.persons[id.index()].job {
            Some(job) => self.with_a_post(id, job, matter, randomness, now),
            None => self.at_home(id, None, randomness, now),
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
                if let Spot::Work(rank) = trip.to {
                    matter.clock_in(self.workplaces[rank].machine, plan);
                }
            }
            Activity::Sleeping { since } => {
                if now.seconds() - since.seconds() >= REAL_SLEEP {
                    person.needs.satisfy(Need::Rest, now);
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

    // Sleep if awake for long, or else idle a few hours; never past the time to leave.
    fn at_home(
        &self,
        id: PersonId,
        leave: Option<u64>,
        randomness: &mut Randomness,
        now: GameTime,
    ) -> (Activity, GameTime) {
        let awake = self.persons[id.index()].needs.since(Need::Rest, now);
        let (activity, lasts) = if awake >= AWAKE {
            (Activity::Sleeping { since: now }, NIGHT)
        } else {
            let hours = 1 + draw(randomness, 3);
            (Activity::Free, hours as u64 * HOUR)
        };
        let end = now.seconds() + lasts;
        let end = leave.map_or(end, |leave| end.min(leave));
        (activity, GameTime::from_seconds(end))
    }
}
