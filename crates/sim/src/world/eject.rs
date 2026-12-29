//! Throwing a traveller off its way between two systems. A passage shutting does it; another
//! cause can do it the same way.

use super::{Gate, Passage, World};
use crate::catalog::Catalog;
use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::path::distance;
use crate::region::trip::duration;
use crate::region::{EntityError, Position, Region, danger::draw};
use crate::time::GameTime;

use super::passage::LONGEST;

impl World {
    /// Throws a traveller off its way, on that date, to a place drawn at most `aside` metres
    /// beside it. From there it goes on to where it was going through the void, at its speed;
    /// one that cannot move stays adrift.
    pub fn eject(
        &mut self,
        catalog: &Catalog,
        traveller: Id<Entity>,
        at: GameTime,
        aside: u64,
    ) -> Result<(), EntityError> {
        let seed = self.randomness.seed();
        let voyage = self
            .voyages
            .get_mut(&traveller)
            .ok_or(EntityError::UnknownEntity(traveller))?;
        let no_way = EntityError::NoWay(voyage.to.place);
        let from = voyage
            .adrift
            .or_else(|| self.stars.get(&voyage.from.region).copied());
        let (Some(from), Some(&to)) = (from, self.stars.get(&voyage.to.region)) else {
            return Err(no_way);
        };
        if at < voyage.departs || at >= voyage.arrives {
            return Err(no_way);
        }
        let whole = voyage.arrives.seconds() - voyage.departs.seconds();
        let gone = at.seconds() - voyage.departs.seconds();
        let name = [seed, traveller.bits(), 1, 0, voyage.departs.seconds()];
        let thrown = beside(from, to, (gone, whole), aside, draw(name));
        let left = drifting(&voyage.load, catalog, traveller, distance(thrown, to));
        voyage.adrift = Some(thrown);
        (voyage.collapses, voyage.shut) = (None, None);
        voyage.departs = at;
        voyage.arrives = at.after(left);
        Ok(())
    }

    // Notes on who is inside the passages between two gates when they are to shut on it.
    pub(super) fn shut_on_crossing(&mut self, one: Gate, other: Gate) {
        let now = self.now;
        let closes = shuts(self.passage(one, other), now);
        for voyage in self.voyages.values_mut() {
            let ends = (voyage.from, voyage.to);
            let inside = ends == (one, other) || ends == (other, one);
            // What has already shut on it stays so.
            if inside && voyage.collapses.is_some() && voyage.shut.is_none_or(|at| at > now) {
                voyage.shut = closes.filter(|&at| at < voyage.arrives);
            }
        }
    }

    // Throws out those a passage has shut on by that date.
    pub(super) fn collapse(&mut self, catalog: &Catalog, now: GameTime) {
        let caught: Vec<_> = self
            .voyages
            .iter()
            .filter_map(|(&id, voyage)| {
                let at = voyage.shut.filter(|&at| at <= now)?;
                Some((id, at, voyage.collapses?))
            })
            .collect();
        for (traveller, at, aside) in caught {
            // Between systems with no known place, there is no beside: it stays on its way.
            if self.eject(catalog, traveller, at, aside).is_err() {
                continue;
            }
        }
    }
}

// From when a passage is no longer there for who is inside, if ever.
pub(super) fn shuts(passage: Option<&Passage>, now: GameTime) -> Option<GameTime> {
    let Some(passage) = passage else {
        return Some(now);
    };
    let closed = passage.access == Some(crate::region::Access::Closed);
    match passage.open {
        _ if closed => Some(now),
        Some(open) if !open.is_there(now) => Some(now),
        Some(open) => open.ends_after(now),
        None => None,
    }
}

// The seconds through the void over that distance.
pub(super) fn drifting(
    load: &Region,
    catalog: &Catalog,
    traveller: Id<Entity>,
    metres: u64,
) -> u64 {
    let speed = load.speed(catalog, traveller);
    speed.map_or(LONGEST, |speed| duration(metres, speed).min(LONGEST))
}

// The point reached after that share of the way, pushed off it by what was drawn.
fn beside(
    from: Position,
    to: Position,
    (gone, whole): (u64, u64),
    aside: u64,
    drawn: u64,
) -> Position {
    let (dx, dy) = (
        i128::from(to.x) - i128::from(from.x),
        i128::from(to.y) - i128::from(from.y),
    );
    let share = |span: i128| span.saturating_mul(i128::from(gone)) / i128::from(whole.max(1));
    let length = i128::from(distance(from, to).max(1));
    let off = i128::from(drawn >> 1) % (i128::from(aside) + 1);
    let off = if drawn & 1 == 0 { off } else { -off };
    let place = |start: i64, along: i128, across: i128| {
        let at = i128::from(start) + along + across.saturating_mul(off) / length;
        let at = at.clamp(i128::from(i64::MIN), i128::from(i64::MAX));
        i64::try_from(at).expect("clamped to its range")
    };
    Position {
        x: place(from.x, share(dx), -dy),
        y: place(from.y, share(dy), dx),
    }
}
