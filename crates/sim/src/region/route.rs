//! How a way through space is gone: all of it in the ordinary way, or out of reach of the
//! bodies around both ends, then cruising, which goes round the other bodies on the way.

use serde::{Deserialize, Serialize};

use super::motion::{Motion, Phases};
use super::path::{Leg, Met, distance};
use super::{EntityError, Position, Region};
use crate::catalog::Catalog;
use crate::catalog::records::Property;
use crate::id::Id;
use crate::region::entity::Entity;
use crate::time::GameTime;

/// A part of a trip gone in one mode, from a standstill to a standstill.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stage {
    /// Seconds after departure it starts.
    pub after: u64,
    /// How long it takes.
    pub seconds: u64,
    /// Where it starts.
    pub from: Position,
    /// Where it ends.
    pub toward: Position,
    /// The points it goes through where its way is curved or slowed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub legs: Vec<Leg>,
    /// How it pushes and brakes, when it does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub phases: Option<Phases>,
}

// A further mode a traveller has, with the bodies it cannot be used near.
struct Cruise {
    motion: Motion,
    // Each with how far from it, in metres.
    near: Vec<(Id<Entity>, u64)>,
}

/// What a traveller goes through space with, and what it meets there.
pub(super) struct Travel {
    pub(super) normal: Motion,
    pub(super) met: Vec<Met>,
    cruises: Vec<Cruise>,
}

/// A way gone: one stage, or several chained.
pub(super) struct Route {
    pub(super) seconds: u64,
    pub(super) stages: Vec<Stage>,
}

impl Region {
    pub(super) fn travel(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        cross: bool,
    ) -> Result<Travel, EntityError> {
        let normal = self.motion(catalog, id)?;
        let mut cruises = Vec::new();
        for mode in catalog.rules().map_or(&[][..], |rules| &rules.modes) {
            let Some(motion) = self.motion_of(catalog, id, mode.speed, mode.handling)? else {
                continue;
            };
            let near = match mode.clear_of {
                Some(clear_of) => self.bodies(catalog, id, clear_of)?,
                None => Vec::new(),
            };
            cruises.push(Cruise { motion, near });
        }
        Ok(Travel {
            normal,
            met: self.met(catalog, id, cross)?,
            cruises,
        })
    }

    // What turns, or is turned around, and says how far off it keeps a mode, in kilometres.
    fn bodies(
        &self,
        catalog: &Catalog,
        traveller: Id<Entity>,
        clear_of: Id<Property>,
    ) -> Result<Vec<(Id<Entity>, u64)>, EntityError> {
        let centres = self.orbits.values().map(|orbit| orbit.centre_id);
        let mut bodies: Vec<_> = self.orbits.keys().copied().chain(centres).collect();
        bodies.sort_unstable();
        bodies.dedup();
        let mut near = Vec::new();
        for body in bodies.into_iter().filter(|&body| body != traveller) {
            // In kilometres, so its thousandths are metres.
            let radius = self.thousandths(catalog, body, Some(clear_of))?;
            if radius > 0 {
                near.push((body, radius));
            }
        }
        Ok(near)
    }

    /// The quickest way from one point to another, leaving then and there by that date; none
    /// when the zones let nothing through.
    pub(super) fn route(
        &self,
        travel: &Travel,
        ends: [Position; 2],
        dates: [GameTime; 2],
    ) -> Result<Option<Route>, EntityError> {
        let plain = self.stage(&travel.met, travel.normal, ends, dates[0])?;
        let mut best = plain.map(|stage| Route {
            seconds: stage.seconds,
            stages: vec![stage],
        });
        for cruise in &travel.cruises {
            let Some(route) = self.cruising(travel, cruise, ends, dates)? else {
                continue;
            };
            if best
                .as_ref()
                .is_none_or(|best| route.seconds < best.seconds)
            {
                best = Some(route);
            }
        }
        Ok(best)
    }

    // Out of what it cannot cruise in at each end, then cruising between the two.
    fn cruising(
        &self,
        travel: &Travel,
        cruise: &Cruise,
        [from, toward]: [Position; 2],
        [departs, arrives]: [GameTime; 2],
    ) -> Result<Option<Route>, EntityError> {
        let length = distance(from, toward);
        let (mut left, mut reached) = (Vec::new(), Vec::new());
        for &(body, radius) in &cruise.near {
            left.push((self.position(body, departs)?, radius));
            reached.push((self.position(body, arrives)?, radius));
        }
        let out = clear([from, toward], &left);
        let into = clear([toward, from], &reached);
        if out.saturating_add(into) >= length {
            return Ok(None);
        }
        let first = between([from, toward], out, length);
        let last = between([toward, from], into, length);
        // The rest is gone round. What an end was in is too, when it stays where it is: one
        // that moves would be read where it no longer is.
        let mut walls = Vec::new();
        for (at, &(body, radius)) in cruise.near.iter().enumerate() {
            let held =
                distance(from, left[at].0) < radius || distance(toward, reached[at].0) < radius;
            if !held || self.fixed(body)?.is_some() {
                walls.push(self.wall(body, radius)?);
            }
        }
        let met = [&travel.met[..], &walls].concat();
        let parts = [
            (&travel.met, travel.normal, [from, first]),
            (&met, cruise.motion, [first, last]),
            (&travel.met, travel.normal, [last, toward]),
        ];
        let mut route = Route {
            seconds: 0,
            stages: Vec::new(),
        };
        for (met, motion, ends) in parts {
            if ends[0] == ends[1] {
                continue;
            }
            let start = departs.after(route.seconds);
            let Some(mut stage) = self.stage(met, motion, ends, start)? else {
                return Ok(None);
            };
            stage.after = route.seconds;
            route.seconds = route.seconds.saturating_add(stage.seconds);
            route.stages.push(stage);
        }
        Ok(Some(route))
    }

    // One mode from one point to another, round the zones.
    fn stage(
        &self,
        met: &[Met],
        motion: Motion,
        [from, toward]: [Position; 2],
        start: GameTime,
    ) -> Result<Option<Stage>, EntityError> {
        let ((seconds, phases), legs) = if met.is_empty() {
            (motion.plan(distance(from, toward)), Vec::new())
        } else {
            let Some(path) = self.path(met, [from, toward], motion.speed, start)? else {
                return Ok(None);
            };
            // Pushing and braking come on top of the way round, as they do of a straight one.
            (motion.plan_over(path.seconds), path.legs)
        };
        Ok(Some(Stage {
            after: 0,
            seconds,
            from,
            toward,
            legs,
            phases,
        }))
    }
}

// The point that far from the first end towards the other, `length` apart.
fn between([from, toward]: [Position; 2], far: u64, length: u64) -> Position {
    let along = |from: i64, to: i64| {
        let gap = i128::from(to) - i128::from(from);
        let done = (gap * i128::from(far)).checked_div(i128::from(length));
        let done = i128::from(from) + done.unwrap_or(0);
        i64::try_from(done).expect("between two positions")
    };
    Position {
        x: along(from.x, toward.x),
        y: along(from.y, toward.y),
    }
}

// How far along the straight line one is out of every disc it starts in, and of those it then
// runs into before being out.
fn clear([from, toward]: [Position; 2], discs: &[(Position, u64)]) -> u64 {
    let length = distance(from, toward);
    let mut out = 0;
    loop {
        let here = between([from, toward], out, length);
        let inside = discs
            .iter()
            .filter(|&&(centre, radius)| distance(here, centre) < radius);
        let further = inside.map(|&(centre, radius)| way_out([from, toward], centre, radius));
        match further.max() {
            Some(further) if further > out => out = further,
            _ => return out,
        }
    }
}

// How far along the straight line one is out of one disc.
fn way_out([from, toward]: [Position; 2], centre: Position, radius: u64) -> u64 {
    let length = i128::from(distance(from, toward));
    let gap = |a: i64, b: i64| i128::from(a) - i128::from(b);
    let (ex, ey) = (gap(from.x, centre.x), gap(from.y, centre.y));
    let (dx, dy) = (gap(toward.x, from.x), gap(toward.y, from.y));
    let dot = ex.saturating_mul(dx).saturating_add(ey.saturating_mul(dy));
    // How far the way has already taken it from the middle, at its start.
    let ahead = dot.checked_div(length).unwrap_or(0);
    let square = |a: i128| a.saturating_mul(a);
    let short = square(i128::from(radius)) - square(ex).saturating_add(square(ey));
    let root = square(ahead).saturating_add(short).max(0).isqrt();
    // Two metres more, so that the rounding leaves it outside.
    let out = root
        .saturating_sub(ahead)
        .saturating_add(2)
        .clamp(0, length);
    u64::try_from(out).expect("within the way")
}

#[cfg(test)]
mod tests;
