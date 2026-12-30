//! The line at the entrance of a passage, and the choice of how to cross before leaving. What a
//! traveller knows of a passage is read in one place, here: for now, all of it.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use super::passage::LONGEST;
use super::{Accepted, Gate, Passage, World};
use crate::catalog::Catalog;
use crate::catalog::records::Property;
use crate::id::{Id, RegionId};
use crate::line::{self, Line, Waiting};
use crate::region::entity::Entity;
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

/// One way of crossing open to a traveller.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    /// The means; the passage from where it is without it.
    pub means: Option<String>,
    /// When it would arrive.
    pub arrives: GameTime,
}

impl World {
    /// What crossings read on a traveller.
    pub fn transit(&self) -> Transit {
        self.transit
    }

    /// Says what crossings read on a traveller.
    pub fn set_transit(&mut self, transit: Transit) {
        self.transit = transit;
        for region in self.regions.values_mut() {
            region.set_transit(transit);
        }
        for voyage in self.voyages.values_mut() {
            voyage.load.set_transit(transit);
        }
    }

    /// Who waits to go from a gate to another, the next one first.
    pub fn waiting(&self, from: Gate, to: Gate) -> impl Iterator<Item = Id<Entity>> {
        let line = self.queues.get(&(from, to));
        line.into_iter().flat_map(Line::iter).map(|w| w.traveller)
    }

    // Whether it waits in the line from a gate to another.
    pub(super) fn holds(&self, (from, to): (Gate, Gate), traveller: Id<Entity>) -> bool {
        let line = self.queues.get(&(from, to));
        line.is_some_and(|line| line.holds(traveller))
    }

    /// Takes a traveller out of the line it waits in.
    pub fn leave_queue(&mut self, traveller: Id<Entity>) {
        for line in self.queues.values_mut() {
            line.leave(traveller);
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
                    arrives: self.now.after(lasting.min(LONGEST)),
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
        let passage = self.passage(from, to).cloned();
        let passage = passage.ok_or(EntityError::NoWay(to.place))?;
        self.check_gate(to)?;
        self.check_entry(catalog, here, traveller, (from, to), &passage)?;
        let line = self.queues.get(&(from, to));
        // Those before it: those before its place when it has one, or before the place it
        // would take.
        let first = self.goes_first(catalog, here, traveller, from)?;
        let ahead = line.map_or(0, |line| {
            let held = line.position(traveller);
            held.unwrap_or_else(|| line.place_for(first))
        });
        let turn = turn(line, &passage, self.now, ahead).ok_or(EntityError::Shut(to.place))?;
        let patience = here.patience(catalog, traveller, &self.transit)?;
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
        let passes = |access: &Access| access.lets_through(&tags);
        // Each end has its own access, and both must be open to it.
        if passage.access.is_some_and(|access| !passes(&access)) {
            return Err(EntityError::Shut(to.place));
        }
        let near = here.access(from.place);
        if near.is_some_and(|access| !passes(&access)) {
            return Err(EntityError::Shut(from.place));
        }
        let far = self.regions.get(&to.region);
        if let Some(far) = far
            && let Some(shut) = far.shut_to(to.place, passes)?
        {
            return Err(EntityError::Shut(shut));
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
        let has = |accepted: &Accepted| {
            Ok::<_, EntityError>(match *accepted {
                Accepted::Tag(tag) => tags.iter().any(|found| found.tag == tag),
                Accepted::Number { property, at_least } => {
                    let held = here.thousandths(catalog, traveller, Some(property))?;
                    // Having none of it is not having it, whatever is asked.
                    let least = u64::try_from(at_least.thousandths()).unwrap_or(0);
                    held >= least.max(1)
                }
            })
        };
        let mut accepted = passage.accepts.is_empty();
        for one in &passage.accepts {
            accepted = accepted || has(one)?;
        }
        if !accepted {
            return Err(EntityError::NotAccepted(traveller));
        }
        Ok(())
    }

    // Puts a traveller in line, at the end of those of its rank.
    pub(super) fn line_up(&mut self, from: Gate, to: Gate, traveller: Id<Entity>, first: bool) {
        let now = self.now;
        let line = self
            .queues
            .entry((from, to))
            .or_insert_with(|| Line::new(now));
        line.join(now, traveller, first);
    }

    // Counts one that enters now.
    pub(super) fn enter(&mut self, from: Gate, to: Gate, flow: Flow, at: GameTime) {
        let line = self
            .queues
            .entry((from, to))
            .or_insert_with(|| Line::new(at));
        line.count(flow, at);
    }

    // Lets in, each at the date of its turn, those whose turn has come by `now`. One who can no
    // longer enter, or has waited longer than it accepts, leaves the line for a means, or stays.
    // Nothing of one traveller stops the world. Only the head of a line is read: what is behind
    // costs nothing, so this may run at each order.
    pub(super) fn serve(&mut self, catalog: &Catalog, now: GameTime) -> Result<(), EntityError> {
        self.drop_departed();
        let entrances: Vec<_> = self.queues.keys().copied().collect();
        let mut gave_up = Vec::new();
        for (from, to) in entrances {
            while let Some(line) = self.queues.get(&(from, to))
                && let Some(Waiting {
                    joined, traveller, ..
                }) = line.head()
            {
                // Who has gone from its gate since it lined up has lost its place.
                if !self.stands(from, traveller) {
                    self.queues.get_mut(&(from, to)).expect("just read").pop();
                    continue;
                }
                let turn = self.due(catalog, (from, to), line, (joined, traveller));
                if turn.as_ref().is_some_and(|&(_, slot)| slot > now) {
                    break;
                }
                let line = self.queues.get_mut(&(from, to)).expect("just read");
                line.pop();
                let Some((passage, slot)) = turn else {
                    gave_up.push((from.region, traveller, to));
                    continue;
                };
                if let Some(flow) = passage.flow {
                    self.enter(from, to, flow, slot);
                }
                let risk = (None, passage.hazard);
                let when = (slot, passage.seconds);
                // One that cannot be taken out of its system stays in it.
                if self
                    .depart(catalog, (from, to), traveller, when, risk)
                    .is_err()
                {
                    continue;
                }
            }
        }
        self.take_another_way(catalog, gave_up);
        Ok(())
    }

    // Reads every line whole, once a day: those behind the head who have gone lose their place,
    // and those who have waited as long as they accept give up.
    pub(super) fn sweep(&mut self, catalog: &Catalog, now: GameTime) {
        self.drop_gone();
        let entrances: Vec<_> = self.queues.keys().copied().collect();
        let mut gave_up = Vec::new();
        for (from, to) in entrances {
            for traveller in self.worn_out(catalog, (from, to), now) {
                gave_up.push((from.region, traveller, to));
            }
        }
        self.take_another_way(catalog, gave_up);
    }

    // It joins no line again: what it accepts to wait covers the whole of its wait.
    fn take_another_way(&mut self, catalog: &Catalog, gave_up: Vec<(RegionId, Id<Entity>, Gate)>) {
        for (region, traveller, to) in gave_up {
            let soonest = self.means.keys().filter_map(|name| {
                let quote = self.quote_means(catalog, region, traveller, name, to);
                quote.ok().map(|(_, lasting)| (lasting, name))
            });
            let Some(name) = soonest.min().map(|(_, name)| name.clone()) else {
                continue;
            };
            // With no other way, it stays where it is.
            if self.cross(catalog, region, traveller, &name, to).is_err() {
                continue;
            }
        }
    }

    // Takes out of a line those behind the first who have waited as long as they accept.
    fn worn_out(
        &mut self,
        catalog: &Catalog,
        (from, to): (Gate, Gate),
        now: GameTime,
    ) -> Vec<Id<Entity>> {
        let Some(line) = self.queues.get(&(from, to)) else {
            return Vec::new();
        };
        let worn: Vec<_> = line
            .iter()
            .skip(1)
            .filter(|waiting| {
                let waited = now.seconds().saturating_sub(waiting.joined.seconds());
                self.ready(from.region, waiting.traveller)
                    .and_then(|(here, _)| here.patience(catalog, waiting.traveller, &self.transit))
                    .is_ok_and(|most| most.is_some_and(|most| waited > most))
            })
            .map(|waiting| waiting.traveller)
            .collect();
        let gone: BTreeSet<_> = worn.iter().copied().collect();
        if let Some(line) = self.queues.get_mut(&(from, to)) {
            line.retain(|waiting| !gone.contains(&waiting.traveller));
        }
        worn
    }

    // Notes on the lines of a passage that it is not what it was.
    pub(super) fn change_lines(&mut self, one: Gate, other: Gate) {
        for entrance in [(one, other), (other, one)] {
            if let Some(line) = self.queues.get_mut(&entrance) {
                line.changed = self.now;
            }
        }
    }

    // Who has gone from its gate since it lined up has lost its place.
    fn drop_gone(&mut self) {
        let mut lines = std::mem::take(&mut self.queues);
        for (&(from, _), line) in &mut lines {
            line.retain(|waiting| self.stands(from, waiting.traveller));
        }
        self.queues = lines;
    }

    // Who has left its gate since it lined up has lost its place. Only those who have moved are
    // looked at.
    fn drop_departed(&mut self) {
        let departed: Vec<_> = (self.regions.values_mut())
            .flat_map(Region::take_departed)
            .collect();
        if departed.is_empty() {
            return;
        }
        let mut lines = std::mem::take(&mut self.queues);
        for (&(from, _), line) in &mut lines {
            for &traveller in &departed {
                if line.holds(traveller) && !self.stands(from, traveller) {
                    line.leave(traveller);
                }
            }
        }
        self.queues = lines;
    }

    // Whether it is still at that gate, able to set out.
    fn stands(&self, gate: Gate, traveller: Id<Entity>) -> bool {
        let ready = self.ready(gate.region, traveller);
        ready.is_ok_and(|(_, place)| place == gate.place)
    }

    // The passage and the date at which the first of a line enters; none when it cannot, or
    // would have waited longer than it accepts.
    fn due(
        &self,
        catalog: &Catalog,
        (from, to): (Gate, Gate),
        line: &Line,
        (joined, traveller): (GameTime, Id<Entity>),
    ) -> Option<(Passage, GameTime)> {
        let passage = self.passage(from, to)?.clone();
        let (here, _) = self.ready(from.region, traveller).ok()?;
        self.check_gate(to).ok()?;
        let entry = self.check_entry(catalog, here, traveller, (from, to), &passage);
        entry.ok()?;
        let slot = turn(Some(line), &passage, joined.max(line.changed), 0)?;
        let patience = here.patience(catalog, traveller, &self.transit).ok()?;
        let waited = slot.seconds().saturating_sub(joined.seconds());
        if patience.is_some_and(|most| waited > most) {
            return None;
        }
        Some((passage, slot))
    }
}

// When the turn comes of one who has `ahead` before it at a passage and could enter from
// `date`: each time the passage lets in, while it is there. None when it never is again.
fn turn(line: Option<&Line>, passage: &Passage, date: GameTime, ahead: usize) -> Option<GameTime> {
    let open = |at| next_open(passage, at);
    match passage.flow {
        Some(flow) if passage.open.is_none() && flow.every > 0 => {
            Some(line::turn_always_open(line, flow, date, ahead))
        }
        Some(flow) => line::turn(line, flow, date, ahead, open),
        None => open(date),
    }
}

// The first date from `at` on at which one may enter: the passage is there and, when it throws
// out who is inside as it shuts, stays for the whole crossing. None when it never does again.
fn next_open(passage: &Passage, at: GameTime) -> Option<GameTime> {
    let Some(open) = passage.open else {
        return Some(at);
    };
    let needs = passage.collapses.map_or(0, |_| passage.seconds);
    let whole = open.ends_after(at).is_none_or(|end| end >= at.after(needs));
    if open.is_there(at) && whole {
        return Some(at);
    }
    let always = open
        .every
        .zip(open.lasts)
        .is_some_and(|(every, lasts)| every > 0 && lasts >= every);
    if !always && open.lasts.is_some_and(|lasts| lasts < needs) {
        return None;
    }
    if at < open.starts {
        return Some(open.starts);
    }
    let every = open.every.filter(|&every| every > 0)?;
    let gone = at.seconds() - open.starts.seconds();
    Some(at.after(every - gone % every))
}
