//! The line at the entrance of a passage, and the choice of how to cross before leaving. What a
//! traveller knows of a passage is read in one place, here: for now, all of it.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::{Gate, Passage, Schedule, World};
use crate::catalog::Catalog;
use crate::catalog::records::Property;
use crate::id::{Id, RegionId};
use crate::region::entity::Entity;
use crate::region::zone::recurring;
use crate::region::{Access, EntityError, Region};
use crate::time::GameTime;
use crate::value::Value;

/// How many a passage lets in, and how often.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Flow {
    /// How many enter each time.
    pub at_once: u32,
    /// The seconds from one time to the next.
    pub every: u64,
}

/// The sizes a passage takes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sizes {
    /// Nothing smaller enters.
    pub smallest: Option<Value>,
    /// Nothing larger enters.
    pub largest: Option<Value>,
}

/// What the crossings of a world read on a traveller, as content sets it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Transit {
    /// The number that says how large it is.
    pub size: Option<Id<Property>>,
    /// The number that says how long it accepts to wait, in hours.
    pub patience: Option<Id<Property>>,
    /// How long one without that number accepts to wait, in seconds; for ever without it.
    pub usual_patience: Option<u64>,
}

// Who waits at one entrance, the first come first, and how many entered in the current time.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Line {
    since: GameTime,
    used: u32,
    waiting: BTreeSet<(GameTime, Id<Entity>)>,
}

/// One way of crossing open to a traveller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// The means; the passage from where it is without it.
    pub means: Option<String>,
    /// When it would arrive.
    pub arrives: GameTime,
}

impl World {
    /// Says what crossings read on a traveller.
    pub fn set_transit(&mut self, transit: Transit) {
        self.transit = transit;
    }

    /// Who waits to go from a gate to another, the next one first.
    pub fn waiting(&self, from: Gate, to: Gate) -> impl Iterator<Item = Id<Entity>> {
        let line = self.queues.get(&(from, to));
        line.into_iter()
            .flat_map(|line| line.waiting.iter().map(|&(_, id)| id))
    }

    /// Takes a traveller out of the line it waits in.
    pub fn leave_queue(&mut self, traveller: Id<Entity>) {
        for line in self.queues.values_mut() {
            line.waiting.retain(|&(_, id)| id != traveller);
        }
    }

    /// The ways a traveller can cross to a place of another system, the soonest first. What it
    /// cannot take, for its size, its access, its range or its patience, is not offered.
    pub fn offers(
        &mut self,
        catalog: &Catalog,
        region: RegionId,
        traveller: Id<Entity>,
        to: Gate,
    ) -> Result<Vec<Offer>, EntityError> {
        self.serve(catalog, self.now)?;
        let mut offers = Vec::new();
        if let Ok((passage, turn)) = self.quote(catalog, region, traveller, to) {
            let arrives = turn.after(passage.seconds);
            offers.push(Offer {
                means: None,
                arrives,
            });
        }
        for name in self.means.keys() {
            if let Ok((_, lasting)) = self.quote_means(catalog, region, traveller, name, to) {
                offers.push(Offer {
                    means: Some(name.clone()),
                    arrives: self.now.after(lasting),
                });
            }
        }
        // The passage, then the means by name, when they arrive together.
        offers.sort_by_key(|offer| offer.arrives);
        Ok(offers)
    }

    /// Sends a traveller by the soonest way it can take. Returns when it is due.
    pub fn travel(
        &mut self,
        catalog: &Catalog,
        region: RegionId,
        traveller: Id<Entity>,
        to: Gate,
    ) -> Result<GameTime, EntityError> {
        let offers = self.offers(catalog, region, traveller, to)?;
        match offers.into_iter().next() {
            Some(Offer {
                means: Some(name), ..
            }) => self.cross(catalog, region, traveller, &name, to),
            _ => self.send(catalog, region, traveller, to),
        }
    }

    // The passage from where the traveller is, and when its turn would come.
    pub(super) fn quote(
        &self,
        catalog: &Catalog,
        region: RegionId,
        traveller: Id<Entity>,
        to: Gate,
    ) -> Result<(Passage, GameTime), EntityError> {
        let (here, place) = self.ready(region, traveller)?;
        let from = Gate { region, place };
        let passage = *self.passage(from, to).ok_or(EntityError::NoWay(to.place))?;
        self.check_gate(to)?;
        self.check_entry(catalog, here, traveller, (from, to), &passage)?;
        let shut = EntityError::Shut(to.place);
        let line = self.queues.get(&(from, to));
        let ahead = line.map_or(0, |line| {
            let others = line.waiting.iter().filter(|(_, id)| *id != traveller);
            others.count() as u64
        });
        let opening = next_open(passage.open, self.now).ok_or(shut)?;
        let turn = passage
            .flow
            .map_or(opening, |flow| turn(line, flow, opening, ahead));
        let turn = next_open(passage.open, turn).ok_or(EntityError::Shut(to.place))?;
        let patience = self.patience(catalog, here, traveller)?;
        if patience.is_some_and(|most| turn.seconds() - self.now.seconds() > most) {
            return Err(EntityError::TooLong(traveller));
        }
        Ok((passage, turn))
    }

    // What shuts a passage to a traveller, its turn left aside.
    fn check_entry(
        &self,
        catalog: &Catalog,
        here: &Region,
        traveller: Id<Entity>,
        (from, to): (Gate, Gate),
        passage: &Passage,
    ) -> Result<(), EntityError> {
        let tags = here.tags(catalog, traveller)?;
        let passes = passage.access.is_none_or(|access| match access {
            Access::Closed => false,
            Access::Reserved(tag) => tags.iter().any(|found| found.tag == tag),
        });
        if !passes {
            return Err(EntityError::Shut(to.place));
        }
        if let Some(shut) = here.closed_around(from.place)? {
            return Err(EntityError::Shut(shut));
        }
        let size = match self
            .transit
            .size
            .map(|p| here.resolve(catalog, traveller, p))
        {
            Some(Ok(read)) => read.value,
            Some(Err(EntityError::NotItsProperty(_))) | None => Value::ZERO,
            Some(Err(error)) => return Err(error),
        };
        let small = passage.sizes.smallest.is_some_and(|least| size < least);
        let large = passage.sizes.largest.is_some_and(|most| size > most);
        if small || large {
            return Err(EntityError::WrongSize(traveller));
        }
        Ok(())
    }

    fn patience(
        &self,
        catalog: &Catalog,
        here: &Region,
        traveller: Id<Entity>,
    ) -> Result<Option<u64>, EntityError> {
        let usual = self.transit.usual_patience;
        match self
            .transit
            .patience
            .map(|p| here.resolve(catalog, traveller, p))
        {
            Some(Ok(read)) => {
                let hours = u64::try_from(read.value.thousandths()).unwrap_or(0);
                Ok(Some(hours.saturating_mul(36) / 10))
            }
            Some(Err(EntityError::NotItsProperty(_))) | None => Ok(usual),
            Some(Err(error)) => Err(error),
        }
    }

    // Puts a traveller at the end of a line.
    pub(super) fn line_up(&mut self, from: Gate, to: Gate, traveller: Id<Entity>) {
        let now = self.now;
        let line = self.queues.entry((from, to)).or_insert_with(|| Line {
            since: now,
            used: 0,
            waiting: BTreeSet::new(),
        });
        line.waiting.insert((now, traveller));
    }

    // Counts one that enters now.
    pub(super) fn enter(&mut self, from: Gate, to: Gate, flow: Flow, at: GameTime) {
        let line = self.queues.entry((from, to)).or_insert_with(|| Line {
            since: at,
            used: 0,
            waiting: BTreeSet::new(),
        });
        if at >= line.since.after(flow.every) || line.used == 0 {
            (line.since, line.used) = (at, 0);
        }
        line.used += 1;
    }

    // Lets in, each at the date of its turn, those whose turn has come by `now`. One who can no
    // longer enter, or would wait too long, leaves the line for another way, or stays.
    pub(super) fn serve(&mut self, catalog: &Catalog, now: GameTime) -> Result<(), EntityError> {
        let entrances: Vec<_> = self.queues.keys().copied().collect();
        let mut gave_up = Vec::new();
        for (from, to) in entrances {
            while let Some(line) = self.queues.get(&(from, to))
                && let Some(&head) = line.waiting.first()
            {
                let (since, traveller) = head;
                let passage = self.passage(from, to).copied();
                let flow = passage.and_then(|passage| passage.flow);
                let slot = flow.map_or(since.max(line.since), |flow| {
                    turn(Some(line), flow, since, 0)
                });
                if slot > now {
                    break;
                }
                let line = self.queues.get_mut(&(from, to)).expect("just read");
                line.waiting.remove(&head);
                // Gone elsewhere since: its place is lost.
                let stands = self.ready(from.region, traveller);
                let Ok((here, place)) = stands else {
                    continue;
                };
                if place != from.place {
                    continue;
                }
                let allowed = passage.filter(|passage| {
                    let entry = self.check_entry(catalog, here, traveller, (from, to), passage);
                    entry.is_ok() && self.check_gate(to).is_ok()
                });
                let patience = self.patience(catalog, here, traveller)?;
                let open = allowed.and_then(|passage| next_open(passage.open, slot));
                let too_long = open.is_none_or(|open| {
                    patience.is_some_and(|most| open.seconds() - slot.seconds() > most)
                });
                let (Some(passage), Some(open), false) = (allowed, open, too_long) else {
                    gave_up.push((from.region, traveller, to));
                    continue;
                };
                let line = self.queues.get_mut(&(from, to)).expect("just read");
                if open > slot {
                    // Shut for a while: the line waits for it.
                    (line.since, line.used) = (open, 0);
                    line.waiting.insert(head);
                    continue;
                }
                if let Some(flow) = passage.flow {
                    self.enter(from, to, flow, slot);
                }
                let risk = (None, passage.hazard);
                self.depart(
                    catalog,
                    (from, to),
                    traveller,
                    (slot, passage.seconds),
                    risk,
                )?;
            }
        }
        for (region, traveller, to) in gave_up {
            // With no other way, it stays where it is.
            match self.travel(catalog, region, traveller, to) {
                Ok(_) | Err(EntityError::NoWay(_) | EntityError::Shut(_)) => {}
                Err(EntityError::WrongSize(_) | EntityError::TooLong(_)) => {}
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

// When the turn comes of one who has `ahead` before it and could enter from `date`.
fn turn(line: Option<&Line>, flow: Flow, date: GameTime, ahead: u64) -> GameTime {
    let current = line.filter(|line| date < line.since.after(flow.every));
    let (since, used) = current.map_or((date, 0), |line| (line.since, line.used));
    let free = u64::from(flow.at_once.saturating_sub(used));
    if ahead < free {
        return since.max(date);
    }
    let times = 1 + (ahead - free) / u64::from(flow.at_once.max(1));
    since.after(flow.every.saturating_mul(times)).max(date)
}

// The first date from `at` on that a passage is there.
fn next_open(open: Option<Schedule>, at: GameTime) -> Option<GameTime> {
    let Some(open) = open else {
        return Some(at);
    };
    if recurring(open.starts, open.lasts, open.every, at) {
        return Some(at);
    }
    if at < open.starts {
        return Some(open.starts);
    }
    let every = open.every.filter(|&every| every > 0)?;
    let gone = at.seconds() - open.starts.seconds();
    Some(at.after(every - gone % every))
}
