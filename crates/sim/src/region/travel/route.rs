//! How a way through space is gone: all of it in the ordinary way, or out of reach of the
//! bodies around both ends, then cruising, which goes round the other bodies on the way.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::catalog::Catalog;
use crate::catalog::records::Property;
use crate::id::Id;
use crate::region::danger::draw;
use crate::region::entity::Entity;
use crate::region::motion::{Motion, Phases};
use crate::region::path::{Leg, Met, distance, nearest};
use crate::region::way::Captain;
use crate::region::{EntityError, Position, Region};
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
    /// What the danger of zones is multiplied by in the mode it is gone in.
    #[serde(default = "once", skip_serializing_if = "is_once")]
    pub danger: u8,
    /// Whether the shield is down in it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lowered: bool,
}

fn once() -> u8 {
    1
}

fn is_once(times: &u8) -> bool {
    *times == 1
}

// A further mode a traveller has, with the bodies it cannot be used near.
struct Cruise {
    motion: Motion,
    // Each with how far from it, in metres.
    near: Vec<(Id<Entity>, u64)>,
    // What it multiplies the danger of zones by, and the zones as met in it.
    danger: u8,
    // Whether this traveller flies it with its shield down.
    down: bool,
    met: Vec<Met>,
}

// What is gone in one mode: what it meets in it, how it moves, what it multiplies the danger
// by, and its two ends.
type Part<'a> = (&'a [Met], Motion, (u8, bool), [Position; 2]);

/// What a traveller goes through space with, and what it meets there.
pub(in crate::region) struct Travel {
    pub(in crate::region) normal: Motion,
    pub(in crate::region) met: Vec<Met>,
    cruises: Vec<Cruise>,
    captain: Option<Captain>,
    // The seconds its shield takes to come up.
    raise: u64,
}

/// A way gone: one stage, or several chained.
pub(in crate::region) struct Route {
    pub(in crate::region) seconds: u64,
    pub(in crate::region) stages: Vec<Stage>,
}

impl Travel {
    /// Whether its ways are drawn by a captain.
    pub(in crate::region) fn draws(&self) -> bool {
        self.captain.is_some()
    }
}

impl Region {
    pub(in crate::region) fn travel(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        cross: bool,
        now: GameTime,
    ) -> Result<Travel, EntityError> {
        let normal = self.motion(catalog, id)?;
        let met = self.met(catalog, id, cross, (1, false), now)?;
        let mut cruises = Vec::new();
        for mode in catalog.rules().map_or(&[][..], |rules| &rules.modes) {
            let Some(motion) = self.motion_of(catalog, id, mode.speed, mode.handling)? else {
                continue;
            };
            let near = match mode.clear_of {
                Some(clear_of) => self.bodies(catalog, id, clear_of)?,
                None => Vec::new(),
            };
            let down = mode.lowers_shields && self.drops_shield(catalog, id)?;
            cruises.push(Cruise {
                down,
                motion,
                near,
                danger: mode.danger,
                // A mode as risky as the ordinary way meets the same zones.
                met: match (mode.danger, down) {
                    (1, false) => met.clone(),
                    (times, down) => self.met(catalog, id, cross, (times, down), now)?,
                },
            });
        }
        Ok(Travel {
            normal,
            met,
            cruises,
            captain: self.captain(catalog, id, now)?,
            raise: self.raise_seconds(catalog, id)?,
        })
    }

    // How this one flies this trip: drawn from who it is and when it leaves. One that accepts
    // more risk than the world does passes closer, one that accepts less, wider; a large one
    // keeps more room.
    fn captain(
        &self,
        catalog: &Catalog,
        id: Id<Entity>,
        now: GameTime,
    ) -> Result<Option<Captain>, EntityError> {
        let Some((rules, ways)) = catalog.rules().and_then(|rules| Some((rules, rules.ways?)))
        else {
            return Ok(None);
        };
        let pick = |rank: u64, most: u64| draw([id.bits(), now.seconds(), rank, 0, 0]) % (most + 1);
        let own = self.accepted_risk(catalog, id)?;
        let [least, most] = liked(ways.margin, own.cmp(&rules.accepted_risk));
        let size = self.size(catalog, id)?;
        let wider = size.saturating_mul(u64::from(ways.margin_per_size));
        let margin = (least + pick(1, most - least)).saturating_add(wider);
        let drawn = pick(3, u64::from(ways.sweep[1].saturating_sub(ways.sweep[0])));
        let rounds = bends(ways.sweep, drawn, size);
        // Thousandths, to one side or the other.
        let bend = |rank: u64, most: u64| {
            let drawn = i64::try_from(pick(rank, 2 * most)).unwrap_or(0);
            let bend = drawn - i64::try_from(most).unwrap_or(0);
            i16::try_from(bend).unwrap_or(0)
        };
        let bulge = u64::from(ways.bulge.min(100)) * 10;
        Ok(Some(Captain {
            seed: pick(0, u64::MAX - 1),
            margin: u16::try_from(margin).unwrap_or(u16::MAX),
            bulge: bend(2, bulge),
            skew: bend(4, u64::from(ways.skew.min(100)) * 10),
            side: bend(5, u64::from(ways.side.min(50)) * 10),
            rounds,
        }))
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
    pub(in crate::region) fn route(
        &self,
        travel: &Travel,
        ends: [Position; 2],
        dates: [GameTime; 2],
    ) -> Result<Option<Route>, EntityError> {
        let mut best: Option<Route> = None;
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
        // No way of the ordinary mode beats a straight line: when a cruise does, that way is
        // not planned at all.
        let straight = travel.normal.plan(distance(ends[0], ends[1])).0;
        if best.as_ref().is_some_and(|best| best.seconds < straight) {
            return Ok(best);
        }
        let plain = self.stage(&travel.met, travel.normal, ends, dates[0], travel.captain)?;
        if let Some(stage) = plain
            && best
                .as_ref()
                .is_none_or(|best| stage.seconds <= best.seconds)
        {
            best = Some(Route {
                seconds: stage.seconds,
                stages: vec![stage],
            });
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
        // With its shield down in the mode, it leaves early enough to have it up on the way in.
        let lead = match (cruise.down, travel.raise) {
            (true, raise) if raise > 0 => {
                let metres = u128::from(travel.normal.speed) * u128::from(raise) / 3_600;
                u64::try_from(metres).unwrap_or(u64::MAX)
            }
            _ => 0,
        };
        // An end inside such a zone is one more thing to be that far from.
        if lead > 0 {
            for (end, at, keep_off) in [(from, departs, &mut left), (toward, arrives, &mut reached)]
            {
                for (centre, [_, outer]) in self.crossable(&travel.met, &cruise.met, (at, lead))? {
                    if distance(end, centre) < outer.saturating_sub(lead) {
                        keep_off.push((centre, outer.saturating_add(outer / 100)));
                    }
                }
            }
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
        let met = [&cruise.met[..], &walls].concat();
        let ordinary = |ends| (&travel.met[..], travel.normal, (1, false), ends);
        let cruising = |ends| (&met[..], cruise.motion, (cruise.danger, cruise.down), ends);
        let round = [
            ordinary([from, first]),
            cruising([first, last]),
            ordinary([last, toward]),
        ];
        let mut best = self.chain(travel.captain, &round, departs)?;
        // Or out of cruise on the way, across what the ordinary way takes and cruise does not.
        let discs = self.crossable(&travel.met, &cruise.met, (departs, lead))?;
        let across = stretches([first, last], &discs);
        if across.is_empty() {
            return Ok(best);
        }
        let length = distance(first, last);
        let mut parts = vec![ordinary([from, first])];
        let mut reached = first;
        for [enters, leaves] in across {
            let into = between([first, last], enters, length);
            let out_of = between([first, last], leaves, length);
            parts.push(cruising([reached, into]));
            parts.push(ordinary([into, out_of]));
            reached = out_of;
        }
        parts.push(cruising([reached, last]));
        parts.push(ordinary([last, toward]));
        let through = self.chain(travel.captain, &parts, departs)?;
        if let Some(through) = through
            && best
                .as_ref()
                .is_none_or(|best| through.seconds < best.seconds)
        {
            best = Some(through);
        }
        Ok(best)
    }

    // The stages of those parts one after the other; none when one of them has no way.
    fn chain(
        &self,
        captain: Option<Captain>,
        parts: &[Part<'_>],
        departs: GameTime,
    ) -> Result<Option<Route>, EntityError> {
        let mut route = Route {
            seconds: 0,
            stages: Vec::new(),
        };
        for &(met, motion, (danger, down), ends) in parts {
            if ends[0] == ends[1] {
                continue;
            }
            let start = departs.after(route.seconds);
            let Some(mut stage) = self.stage(met, motion, ends, start, captain)? else {
                return Ok(None);
            };
            stage.after = route.seconds;
            stage.danger = danger;
            stage.lowered = down;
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
        captain: Option<Captain>,
    ) -> Result<Option<Stage>, EntityError> {
        let ((seconds, phases), legs) = if met.is_empty() && captain.is_none() {
            (motion.plan(distance(from, toward)), Vec::new())
        } else {
            let Some(path) = self.path(met, [from, toward], motion.speed, start, captain)? else {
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
            danger: 1,
            lowered: false,
        }))
    }
}

// The least and most margin a captain draws from, by how the risk they accept compares with
// that of the world: bolder in the lower half, more prudent in the upper one.
fn liked([least, most]: [u16; 2], risk: Ordering) -> [u64; 2] {
    let [least, most] = [u64::from(least), u64::from(most.max(least))];
    let half = least.midpoint(most);
    match risk {
        Ordering::Greater => [least, half],
        Ordering::Less => [half, most],
        Ordering::Equal => [least, most],
    }
}

// How many times a line is bent: what was drawn within the bounds, and a tenth of their span
// more for each point of size, up to the most. Sizes are meant to run from 0 to 10.
fn bends([short, long]: [u16; 2], drawn: u64, size: u64) -> u32 {
    let [short, long] = [u64::from(short), u64::from(long.max(short))];
    let heavy = size.saturating_mul(long - short) / 10;
    let rounds = short.saturating_add(drawn).saturating_add(heavy);
    u32::try_from(rounds.min(long)).unwrap_or(u32::MAX)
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

// The parts of the straight line that lie in one of those zones, a disc or a ring, each from
// where it enters to where it leaves, a little wide so that both are outside.
fn stretches(ends: [Position; 2], zones: &[(Position, [u64; 2])]) -> Vec<[u64; 2]> {
    let mut found = Vec::new();
    for &(centre, [inner, outer]) in zones {
        // A hundredth wider on either side.
        let wide = chord(ends, centre, outer.saturating_add(outer / 100));
        let Some([enters, leaves]) = wide else {
            continue;
        };
        match chord(ends, centre, inner - inner / 100) {
            // The hole of a ring is no part of it.
            Some([out, back]) => found.extend([[enters, out], [back, leaves]]),
            None => found.push([enters, leaves]),
        }
    }
    found.retain(|[enters, leaves]| enters < leaves);
    found.sort_unstable();
    let mut joined: Vec<[u64; 2]> = Vec::new();
    for [enters, leaves] in found {
        match joined.last_mut() {
            Some(last) if enters <= last[1] => last[1] = last[1].max(leaves),
            _ => joined.push([enters, leaves]),
        }
    }
    joined
}

// From how far to how far along the straight line one is in a disc, if it meets it.
fn chord([from, toward]: [Position; 2], centre: Position, radius: u64) -> Option<[u64; 2]> {
    let nearest = nearest([from, toward], centre);
    if distance(nearest, centre) >= radius {
        return None;
    }
    // Out of the disc from its nearest point, both ways, unless an end is in it.
    let length = distance(from, toward);
    let middle = distance(from, nearest);
    let enters = if distance(from, centre) < radius {
        0
    } else {
        middle.saturating_sub(way_out([nearest, from], centre, radius))
    };
    let leaves = if distance(toward, centre) < radius {
        length
    } else {
        middle.saturating_add(way_out([nearest, toward], centre, radius))
    };
    Some([enters, leaves.min(length)])
}

#[cfg(test)]
mod tests;
