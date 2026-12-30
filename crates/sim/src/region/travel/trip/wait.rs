//! The door of a full way: who came waits there, in its place, until its turn. It gives up past
//! what it accepts to wait, and the way is asked again as it leaves.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::catalog::Catalog;
use crate::id::Id;
use crate::line::{self, Line, Waiting};
use crate::region::access::both;
use crate::region::entity::Entity;
use crate::region::{EntityError, Region};
use crate::time::GameTime;
use crate::world::{Flow, Transit};

// What one who waits at a door set out for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::region) struct Queued {
    pub(in crate::region) from: Id<Entity>,
    pub(in crate::region) to: Id<Entity>,
    pub(in crate::region) cross: bool,
    // Past that date it gives up.
    pub(in crate::region) until: Option<GameTime>,
}

// A way is never shut to its line.
fn turn_at(line: Option<&Line>, flow: Flow, date: GameTime, ahead: usize) -> GameTime {
    if flow.every > 0 {
        return line::turn_always_open(line, flow, date, ahead);
    }
    line::turn(line, flow, date, ahead, Some).expect("a way is never gone for good")
}

impl Region {
    /// Whether an entity waits at the door of a way.
    pub fn waits_at_a_way(&self, id: Id<Entity>) -> bool {
        self.queued.contains_key(&id)
    }

    /// Takes an entity out of the line it waits in: it stays where it is.
    pub fn give_up(&mut self, id: Id<Entity>) {
        let Some(order) = self.queued.remove(&id) else {
            return;
        };
        if let Some(line) = self.lines.get_mut(&both(order.from, order.to)) {
            line.leave(id);
        }
        self.saved = false;
    }

    // Who has left its place since this was last asked.
    pub(crate) fn take_departed(&mut self) -> BTreeSet<Id<Entity>> {
        if !self.departed.is_empty() {
            self.saved = false;
        }
        std::mem::take(&mut self.departed)
    }

    pub(crate) fn set_transit(&mut self, transit: Transit) {
        if self.transit != transit {
            self.transit = transit;
            self.saved = false;
        }
    }

    // None when it enters at once, and is counted; the date of its turn when it must wait. Both
    // ways of going share one line.
    pub(super) fn join_line(
        &mut self,
        catalog: &Catalog,
        id: Id<Entity>,
        order: Queued,
        flow: Flow,
        now: GameTime,
    ) -> Result<Option<GameTime>, EntityError> {
        let key = both(order.from, order.to);
        // Ordered again to where it waits to go, it keeps its place and takes the new order.
        let held = self.queued.get(&id);
        let same = held.is_some_and(|held| (held.from, held.to) == (order.from, order.to));
        let line = self.lines.get(&key);
        let place = line.filter(|_| same).and_then(|line| line.position(id));
        let ahead = place.unwrap_or_else(|| line.map_or(0, Line::len));
        let turn = turn_at(line, flow, now, ahead);
        if let Some(held) = self.queued.get_mut(&id).filter(|_| place.is_some()) {
            held.cross = order.cross;
            self.saved = false;
            return Ok(Some(turn));
        }
        // Refused, it keeps what it was waiting for.
        let patience = self.patience(catalog, id, &self.transit)?;
        if patience.is_some_and(|most| turn.seconds() - now.seconds() > most) {
            return Err(EntityError::TooLong(id));
        }
        self.give_up(id);
        let waits = turn > now;
        let line = self.lines.entry(key).or_insert_with(|| Line::new(now));
        if waits {
            line.join(now, id, false);
            let until = patience.map(|most| now.after(most));
            self.queued.insert(id, Queued { until, ..order });
        } else {
            line.count(flow, now);
        }
        self.saved = false;
        Ok(waits.then_some(turn))
    }

    // Lets in, each at the date of its turn, those whose turn has come by `now`. One who has
    // gone from the door, waited too long or is turned away by then stays where it is. Only the
    // head of a line is read: what is behind costs nothing.
    pub(in crate::region) fn let_in(
        &mut self,
        catalog: &Catalog,
        now: GameTime,
    ) -> Result<(), EntityError> {
        let doors: Vec<_> = self.lines.keys().copied().collect();
        for key in doors {
            let Some(way) = self.ways.get(&key) else {
                // A way taken away takes no one: those who waited for it stay.
                let line = self.lines.remove(&key);
                for waiting in line.iter().flat_map(Line::iter) {
                    self.queued.remove(&waiting.traveller);
                }
                self.saved = false;
                continue;
            };
            let flow = way.flow;
            while let Some(line) = self.lines.get(&key)
                && let Some(Waiting {
                    joined, traveller, ..
                }) = line.head()
            {
                // A way that no longer counts who enters holds nobody back, from today.
                let from = joined.max(line.changed);
                let slot = flow.map_or(now, |flow| turn_at(Some(line), flow, from, 0));
                if slot > now {
                    break;
                }
                let line = self.lines.get_mut(&key).expect("just read");
                line.pop();
                self.saved = false;
                let Some(order) = self.queued.remove(&traveller) else {
                    continue;
                };
                let late = order.until.is_some_and(|until| slot > until);
                if late || !self.stands_at(traveller, order.from) {
                    continue;
                }
                if let Some(flow) = flow {
                    let line = self.lines.get_mut(&key).expect("just read");
                    line.count(flow, slot);
                }
                let left = self.leave(catalog, traveller, order.to, slot, (order.cross, true));
                // Nothing of one traveller stops the world: who cannot leave stays.
                self.turned_away(catalog, traveller, left).ok();
            }
            // Whatever changes about the way from here, no turn is dated before today.
            if let Some(line) = self.lines.get_mut(&key)
                && !line.is_empty()
            {
                line.changed = now;
                self.saved = false;
            }
        }
        Ok(())
    }

    // Whether it is still at that door: inside it, or held there on its way.
    fn stands_at(&self, id: Id<Entity>, door: Id<Entity>) -> bool {
        let Ok(entity) = self.entity(id) else {
            return false;
        };
        let held = self.trips.get(&id).map(|trip| trip.to_id);
        entity.ended_at.is_none() && held.or(entity.located_in_id) == Some(door)
    }

    // How long an entity accepts to wait, in seconds; for ever without it.
    pub(crate) fn patience(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        transit: &Transit,
    ) -> Result<Option<u64>, EntityError> {
        let usual = transit.usual_patience;
        match transit.patience.map(|p| self.resolve(catalog, id, p)) {
            Some(Ok(read)) if read.unwritten() => Ok(usual),
            Some(Ok(read)) => {
                let hours = u64::try_from(read.value.thousandths()).unwrap_or(0);
                Ok(Some(hours.saturating_mul(36) / 10))
            }
            Some(Err(EntityError::NotItsProperty(_))) | None => Ok(usual),
            Some(Err(error)) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests;
