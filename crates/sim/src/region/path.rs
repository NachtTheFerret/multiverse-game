//! The path of a ship across the zones of space: straight when nothing bars the way, else the
//! gentlest curve that goes round what lets no one through. Zones are read where they are when
//! the ship gets there.

use serde::{Deserialize, Serialize};

use super::zone::Zone;
use super::{EntityError, Position, Region};
use crate::catalog::Catalog;
use crate::id::Id;
use crate::region::entity::Entity;
use crate::time::GameTime;

// A path is measured in this many pieces, and kept as one point out of sixteen of them.
const PIECES: i128 = 256;
const PIECES_A_LEG: i128 = 16;
// A curve leans to a side by sixteenths of its length, this many at most.
const WIDEST: i64 = 64;
const PERCENT: u8 = 100;

/// A point of a curved or slowed trip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leg {
    /// Seconds after departure.
    pub after: u64,
    /// Where the traveller is then.
    pub at: Position,
}

// A zone as one ship crosses it: the pace it keeps there is its own.
pub(super) struct Met {
    centre: Id<Entity>,
    zone: Zone,
    pace: u8,
}

pub(super) struct Path {
    pub(super) seconds: u64,
    pub(super) legs: Vec<Leg>,
}

impl Region {
    // Every zone of the region, eased by what the ship has against it.
    pub(super) fn met(&self, catalog: &Catalog, ship: Id<Entity>) -> Result<Vec<Met>, EntityError> {
        let mut met = Vec::new();
        for (&centre, zones) in &self.zones {
            for &zone in zones {
                let ease = match zone.eased_by.map(|p| self.resolve(catalog, ship, p)) {
                    Some(Ok(read)) => read.value.thousandths().clamp(0, 100_000) / 1_000,
                    Some(Err(EntityError::NotItsProperty(_))) | None => 0,
                    Some(Err(error)) => return Err(error),
                };
                let ease = u8::try_from(ease).expect("a percent");
                let slowed = u16::from(PERCENT.saturating_sub(zone.pace));
                let slowed = slowed * u16::from(PERCENT - ease) / u16::from(PERCENT);
                let slowed = u8::try_from(slowed).expect("a percent");
                // What lets no one through does so whatever the ship.
                let pace = if zone.pace == 0 { 0 } else { PERCENT - slowed };
                met.push(Met { centre, zone, pace });
            }
        }
        Ok(met)
    }

    // The least leaning curve that goes through, the quicker side of two.
    pub(super) fn path(
        &self,
        met: &[Met],
        [from, toward]: [Position; 2],
        speed: u64,
        now: GameTime,
    ) -> Result<Option<Path>, EntityError> {
        for lean in 0..=WIDEST {
            let mut found: Option<Path> = None;
            let sides = if lean == 0 {
                [Some(0), None]
            } else {
                [Some(lean), Some(-lean)]
            };
            for side in sides.into_iter().flatten() {
                if let Some(path) = self.walk(met, [from, toward], side, speed, now)?
                    && found.as_ref().is_none_or(|f| path.seconds < f.seconds)
                {
                    found = Some(path);
                }
            }
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }

    // Follows one curve piece by piece. None when something lets no one through it.
    fn walk(
        &self,
        met: &[Met],
        [from, toward]: [Position; 2],
        lean: i64,
        speed: u64,
        now: GameTime,
    ) -> Result<Option<Path>, EntityError> {
        let control = control(from, toward, lean);
        let mut legs = Vec::new();
        // Metres, a slowed one counting for more.
        let mut work = 0_u128;
        let mut seconds = 0;
        let mut last = from;
        // What it is in when it leaves lets it out, until it is out.
        let mut caught = Vec::with_capacity(met.len());
        for met in met {
            let centre = self.position(met.centre, now)?;
            caught.push(met.zone.is_there(now) && touches([from, from], centre, &met.zone));
        }
        for piece in 1..=PIECES {
            let next = on_curve([from, control, toward], piece);
            let when = now.after(seconds);
            let mut pace = PERCENT;
            for (met, caught) in met.iter().zip(&mut caught) {
                if !met.zone.is_there(when) {
                    *caught = false;
                    continue;
                }
                let centre = self.position(met.centre, when)?;
                *caught &= touches([last, last], centre, &met.zone);
                if !touches([last, next], centre, &met.zone) {
                    continue;
                }
                // Nor may it end there.
                let ends = piece == PIECES && touches([next, next], centre, &met.zone);
                if met.pace == 0 && (!*caught || ends) {
                    return Ok(None);
                }
                if met.pace > 0 {
                    pace = pace.min(met.pace);
                }
            }
            let metres = u128::from(distance(last, next));
            work =
                work.saturating_add(metres * 3_600 * u128::from(PERCENT) / u128::from(pace.max(1)));
            let taken = work.div_ceil(u128::from(speed));
            seconds = u64::try_from(taken)
                .unwrap_or(u64::MAX)
                .min(super::trip::LONGEST);
            if piece % PIECES_A_LEG == 0 {
                legs.push(Leg {
                    after: seconds,
                    at: next,
                });
            }
            last = next;
        }
        Ok(Some(Path { seconds, legs }))
    }
}

// The point that draws the curve aside, square to the straight line from its middle.
fn control(from: Position, toward: Position, lean: i64) -> Position {
    let beside = |a: i64, b: i64, across: i128| {
        let middle = (i128::from(a) + i128::from(b)) / 2;
        narrow(middle + across * i128::from(lean) / 16)
    };
    let (dx, dy) = (
        i128::from(toward.x) - i128::from(from.x),
        i128::from(toward.y) - i128::from(from.y),
    );
    Position {
        x: beside(from.x, toward.x, -dy),
        y: beside(from.y, toward.y, dx),
    }
}

// The point of that rank on the curve of the three points.
fn on_curve([from, control, toward]: [Position; 3], piece: i128) -> Position {
    let rest = PIECES - piece;
    let mix = |a: i64, b: i64, c: i64| {
        let sum = rest * rest * i128::from(a)
            + 2 * rest * piece * i128::from(b)
            + piece * piece * i128::from(c);
        narrow(sum / (PIECES * PIECES))
    };
    Position {
        x: mix(from.x, control.x, toward.x),
        y: mix(from.y, control.y, toward.y),
    }
}

fn narrow(metres: i128) -> i64 {
    i64::try_from(metres).unwrap_or(if metres < 0 { i64::MIN } else { i64::MAX })
}

// Whether a straight piece comes within the zone, hole of a ring left out.
fn touches([a, b]: [Position; 2], centre: Position, zone: &Zone) -> bool {
    // Fixed point, in 2^20ths of the piece, keeps the products small.
    const ONE: i128 = 1 << 20;
    let (dx, dy) = (
        i128::from(b.x) - i128::from(a.x),
        i128::from(b.y) - i128::from(a.y),
    );
    let (cx, cy) = (
        i128::from(centre.x) - i128::from(a.x),
        i128::from(centre.y) - i128::from(a.y),
    );
    let length = dx * dx + dy * dy;
    let along = ((cx * dx + cy * dy) * ONE)
        .checked_div(length)
        .unwrap_or(0)
        .clamp(0, ONE);
    let nearest = Position {
        x: narrow(i128::from(a.x) + dx * along / ONE),
        y: narrow(i128::from(a.y) + dy * along / ONE),
    };
    let farthest = distance(a, centre).max(distance(b, centre));
    distance(nearest, centre) <= zone.outer && farthest >= zone.inner
}

// In a straight line, in whole metres.
pub(super) fn distance(from: Position, to: Position) -> u64 {
    let square = |from: i64, to: i64| u128::from(from.abs_diff(to)).pow(2);
    let sum = square(from.x, to.x).saturating_add(square(from.y, to.y));
    u64::try_from(sum.isqrt()).unwrap_or(u64::MAX)
}
