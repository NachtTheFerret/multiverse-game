//! A line at an entrance that lets in so many at a time: those who go first, then the others,
//! each group in the order it came. Passages have one; so can anything with a limited flow.

use serde::{Deserialize, Serialize};

use crate::id::Id;
use crate::region::entity::Entity;
use crate::time::GameTime;
use crate::world::Flow;

/// Who waits at one entrance, each with when it joined, and how many entered in the current
/// time.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Line {
    pub(crate) since: GameTime,
    // When the entrance was last changed: no turn is dated before what it is now.
    pub(crate) changed: GameTime,
    pub(crate) used: u32,
    pub(crate) waiting: Vec<Waiting>,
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
            waiting: Vec::new(),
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
    }

    // The first leaves the line: it enters, or gives up.
    pub(crate) fn pop(&mut self) {
        if !self.waiting.is_empty() {
            self.waiting.remove(0);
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

#[cfg(test)]
mod tests;
