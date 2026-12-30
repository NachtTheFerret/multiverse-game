//! A line at an entrance that lets in so many at a time: those who go first, then the others,
//! each group in the order it came. Passages have one; so can anything with a limited flow.

use std::collections::{BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::id::Id;
use crate::region::entity::Entity;
use crate::time::GameTime;
use crate::world::Flow;

/// Who waits at one entrance, each with when it joined, and how many entered in the current
/// time.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(from = "Saved")]
pub(crate) struct Line {
    pub(crate) since: GameTime,
    // When the entrance was last changed: no turn is dated before what it is now.
    pub(crate) changed: GameTime,
    pub(crate) used: u32,
    waiting: VecDeque<Waiting>,
    // Who is in it, so that finding one does not read the whole line. Not saved: read back from
    // those who wait.
    #[serde(skip)]
    held: BTreeSet<Id<Entity>>,
}

// A line as it is saved.
#[derive(Deserialize)]
struct Saved {
    since: GameTime,
    changed: GameTime,
    used: u32,
    waiting: VecDeque<Waiting>,
}

impl From<Saved> for Line {
    fn from(saved: Saved) -> Self {
        let held = saved.waiting.iter().map(|w| w.traveller).collect();
        Self {
            since: saved.since,
            changed: saved.changed,
            used: saved.used,
            waiting: saved.waiting,
            held,
        }
    }
}

/// One who waits in a line.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(crate) struct Waiting {
    pub(crate) joined: GameTime,
    pub(crate) traveller: Id<Entity>,
    pub(crate) first: bool,
}

impl Line {
    pub(crate) fn new(now: GameTime) -> Self {
        Self {
            since: now,
            changed: now,
            used: 0,
            waiting: VecDeque::new(),
            held: BTreeSet::new(),
        }
    }

    // Where one of that rank joins.
    pub(crate) fn place_for(&self, first: bool) -> usize {
        if first {
            self.waiting.iter().take_while(|w| w.first).count()
        } else {
            self.waiting.len()
        }
    }

    pub(crate) fn join(&mut self, joined: GameTime, traveller: Id<Entity>, first: bool) {
        let entry = Waiting {
            joined,
            traveller,
            first,
        };
        self.waiting.insert(self.place_for(first), entry);
        self.held.insert(traveller);
    }

    pub(crate) fn holds(&self, traveller: Id<Entity>) -> bool {
        self.held.contains(&traveller)
    }

    // How many are before it.
    pub(crate) fn position(&self, traveller: Id<Entity>) -> Option<usize> {
        if !self.holds(traveller) {
            return None;
        }
        self.waiting.iter().position(|w| w.traveller == traveller)
    }

    pub(crate) fn len(&self) -> usize {
        self.waiting.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    pub(crate) fn head(&self) -> Option<Waiting> {
        self.waiting.front().copied()
    }

    // The next one first.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &Waiting> {
        self.waiting.iter()
    }

    // Takes out those it is not to keep, wherever they stand.
    pub(crate) fn retain(&mut self, mut keep: impl FnMut(&Waiting) -> bool) {
        let held = &mut self.held;
        self.waiting.retain(|waiting| {
            let kept = keep(waiting);
            if !kept {
                held.remove(&waiting.traveller);
            }
            kept
        });
    }

    pub(crate) fn leave(&mut self, traveller: Id<Entity>) {
        if self.holds(traveller) {
            self.retain(|waiting| waiting.traveller != traveller);
        }
    }

    // The first leaves the line: it enters, or gives up.
    pub(crate) fn pop(&mut self) {
        if let Some(gone) = self.waiting.pop_front() {
            self.held.remove(&gone.traveller);
        }
    }

    // Counts one that enters at that date.
    pub(crate) fn count(&mut self, flow: Flow, at: GameTime) {
        if at >= self.since.after(flow.every) || self.used == 0 {
            (self.since, self.used) = (at, 0);
        }
        self.used += 1;
    }
}

// When the turn comes of one who has `ahead` before it and could enter from `date`. `open` gives
// the first date from another on at which the entrance lets in at all; none when it never does
// again, and then neither does the turn.
pub(crate) fn turn(
    line: Option<&Line>,
    flow: Flow,
    date: GameTime,
    ahead: usize,
    open: impl Fn(GameTime) -> Option<GameTime>,
) -> Option<GameTime> {
    let current = line.filter(|line| date < line.since.after(flow.every));
    let (mut since, mut used) = current.map_or((date, 0), |line| (line.since, line.used));
    let mut ahead = ahead;
    loop {
        if used < flow.at_once {
            let at = open(since.max(date))?;
            if used > 0 && at >= since.after(flow.every) {
                (since, used) = (at, 0);
                continue;
            }
            if used == 0 {
                since = at;
            }
            let Some(left) = ahead.checked_sub(1) else {
                return Some(at);
            };
            ahead = left;
            used += 1;
        } else {
            (since, used) = (since.after(flow.every), 0);
        }
    }
}

// The same as `turn` at an entrance that is never shut, without reading each of those ahead.
pub(crate) fn turn_always_open(
    line: Option<&Line>,
    flow: Flow,
    date: GameTime,
    ahead: usize,
) -> GameTime {
    let current = line.filter(|line| date < line.since.after(flow.every));
    let (since, used) = current.map_or((date, 0), |line| (line.since, line.used));
    // A time no one has entered yet starts with the first who does.
    let since = if used == 0 { since.max(date) } else { since };
    let taken = u64::from(used.min(flow.at_once)).saturating_add(ahead as u64);
    match taken / u64::from(flow.at_once.max(1)) {
        0 => since.max(date),
        times => since.after(flow.every.saturating_mul(times)),
    }
}

#[cfg(test)]
mod tests;
