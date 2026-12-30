//! The way a captain draws round what lets no one through: the shortest one that keeps their
//! margin, bowed their own way, then bent into one supple line. Whole numbers only, so that a
//! world replays the same.

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::region::Position;

mod bend;

use crate::region::path::{distance, nearest};

// The line is bent over this many pieces.
const PIECES: i64 = 60;
// Around zones the line is bent in that many leaps, then that many rounds one by one, the
// last half of which bring it back to the margin asked, from the wider one before.
const LEAPS: u32 = 8;
const POLISH: u32 = 100;
// The line is bent in 256ths of a metre, in the plain whole numbers a server adds fastest:
// no farther than this many metres from its start do they hold.
const FINE: i64 = 256;
const WIDEST: i64 = 1_000_000_000_000_000;
// The corners around a disc, as thousandths of its radius, and how far out they stand for the
// sides between them to stay off it.
const CORNERS: [(i64, i64); 12] = [
    (1_000, 0),
    (866, 500),
    (500, 866),
    (0, 1_000),
    (-500, 866),
    (-866, 500),
    (-1_000, 0),
    (-866, -500),
    (-500, -866),
    (0, -1_000),
    (500, -866),
    (866, -500),
];
const OUT: u64 = 1_037;
// The margin kept, in percent of what the captain likes, when nothing goes through with more.
const SHRUNK: [u64; 4] = [100, 50, 20, 5];

/// What lets no one through, as the captain reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::region) struct Disc {
    pub(in crate::region) centre: Position,
    pub(in crate::region) radius: u64,
}

/// How one captain flies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::region) struct Captain {
    /// What keeps one captain's choices apart from another's.
    pub(in crate::region) seed: u64,
    /// How far off a disc is kept, in percent of its radius.
    pub(in crate::region) margin: u16,
    /// How far the way is bowed to a side, in thousandths of its length.
    pub(in crate::region) bulge: i16,
    /// Where it bows the most: towards the start below zero, towards the end above, in
    /// thousandths.
    pub(in crate::region) skew: i16,
    /// How much longer a way on the left looks to them than it is, in thousandths.
    pub(in crate::region) side: i16,
    /// How many times the line is bent: the more, the longer and gentler its turns.
    pub(in crate::region) rounds: u32,
}

// A disc with the room kept around it.
#[derive(Clone, Copy)]
struct Kept {
    centre: Position,
    core: u64,
    room: u64,
}

/// The points of the captain's way from one end to the other; none when no supple line goes
/// through, however close it passes.
pub(in crate::region) fn way(
    [from, toward]: [Position; 2],
    discs: &[Disc],
    captain: Captain,
) -> Option<Vec<Position>> {
    // Farther than the line holds: left to the curve.
    if distance(from, toward) > WIDEST.unsigned_abs() {
        return None;
    }
    // What one is in already, or heads into, is not gone round here.
    let around: Vec<Disc> = discs
        .iter()
        .copied()
        .filter(|disc| {
            distance(from, disc.centre) > disc.radius && distance(toward, disc.centre) > disc.radius
        })
        .collect();
    for shrunk in SHRUNK {
        let kept = fitted([from, toward], &around, captain.margin, shrunk);
        let Some(corners) = shortest([from, toward], &kept, captain) else {
            continue;
        };
        for bulge in [bowed(&corners, captain.bulge), 0] {
            let line = supple(&corners, &kept, bulge, captain);
            if clear(&line, &kept) && gentle(&line) {
                return Some(line);
            }
        }
    }
    None
}

// Which side of a way a point is on: above zero on its left.
fn side_of([from, toward]: [Position; 2], at: Position) -> i128 {
    let gap = |a: i64, b: i64| i128::from(a) - i128::from(b);
    let (dx, dy) = (gap(toward.x, from.x), gap(toward.y, from.y));
    let left = dx.saturating_mul(gap(at.y, from.y));
    left.saturating_sub(dy.saturating_mul(gap(at.x, from.x)))
        .signum()
}

// Which way the captain bows: to their own side over open space, outwards round what is in the
// way, and not at all where the way passes on both sides, so that one curve never fights a zone.
fn bowed(corners: &[Position], bulge: i16) -> i16 {
    let ends = [corners[0], corners[corners.len() - 1]];
    let between = &corners[1..corners.len() - 1];
    let left = between.iter().any(|&p| side_of(ends, p) > 0);
    let right = between.iter().any(|&p| side_of(ends, p) < 0);
    match (left, right) {
        (false, false) => bulge,
        (true, false) => bulge.saturating_abs(),
        (false, true) => -bulge.saturating_abs(),
        (true, true) => 0,
    }
}

// The room kept around each disc: the captain's margin, less where two of them leave a passage
// still wide enough to take, and never past either end of the way.
fn fitted(ends: [Position; 2], discs: &[Disc], margin: u16, shrunk: u64) -> Vec<Kept> {
    let kept = |disc: &Disc| {
        let liked = percent(percent(disc.radius, u64::from(margin)), shrunk);
        let mut room = liked;
        for other in discs.iter().filter(|&other| other != disc) {
            let gap = distance(disc.centre, other.centre)
                .saturating_sub(disc.radius.saturating_add(other.radius));
            if gap > 0 && gap / 2 < room && (gap / 2 >= liked / 3 || shrunk < 100) {
                room = percent(gap, 45);
            }
        }
        for end in ends {
            let off = distance(end, disc.centre).saturating_sub(disc.radius);
            room = room.min(off / 2);
        }
        Kept {
            centre: disc.centre,
            core: disc.radius,
            room: disc.radius.saturating_add(room),
        }
    };
    discs.iter().map(kept).collect()
}

fn percent(of: u64, percent: u64) -> u64 {
    of.saturating_mul(percent) / 100
}

// Whether a straight piece comes nearer than `reach` to a middle.
fn hits([a, b]: [Position; 2], centre: Position, reach: u64) -> bool {
    distance(nearest([a, b], centre), centre) < reach
}

// The shortest way over the corners of the discs in the way, each captain weighing the regions
// of space their own way, so that two of them do not take the same side.
fn shortest(
    [from, toward]: [Position; 2],
    discs: &[Kept],
    captain: Captain,
) -> Option<Vec<Position>> {
    let mut met: Vec<bool> = discs
        .iter()
        .map(|disc| hits([from, toward], disc.centre, disc.room))
        .collect();
    let cell = (distance(from, toward) / 3).max(1);
    loop {
        let active: Vec<Kept> = discs
            .iter()
            .zip(&met)
            .filter_map(|(&disc, &met)| met.then_some(disc))
            .collect();
        // A cell's taste is drawn once: the same cells are asked again and again.
        let drawn = RefCell::new(BTreeMap::new());
        let line = over_corners([from, toward], &active, |a, b| {
            let length = distance(a, b);
            let middle = Position {
                x: a.x / 2 + b.x / 2,
                y: a.y / 2 + b.y / 2,
            };
            // Up to a tenth more or less than its length, and their side of the way.
            let at = cell_of(middle, cell);
            let taste = *drawn
                .borrow_mut()
                .entry(at)
                .or_insert_with(|| taste(captain.seed, at));
            let liked = 900 + taste;
            let left = side_of([from, toward], middle) > 0;
            let lean = i64::from(captain.side) * i64::from(left);
            let liked = liked.saturating_add_signed(lean);
            length.saturating_mul(liked) / 1_000
        })?;
        let mut more = false;
        for (disc, met) in discs.iter().zip(&mut met) {
            let hit = |ends: &[Position]| hits([ends[0], ends[1]], disc.centre, disc.room);
            if !*met && line.windows(2).any(hit) {
                (*met, more) = (true, true);
            }
        }
        if !more {
            return Some(line);
        }
    }
}

// The cell of space a point is in.
fn cell_of(at: Position, cell: u64) -> [i64; 2] {
    let cell = i64::try_from(cell).unwrap_or(i64::MAX);
    [at.x.div_euclid(cell), at.y.div_euclid(cell)]
}

// Two hundred thousandths at most, the same all over a cell of space.
fn taste(seed: u64, [x, y]: [i64; 2]) -> u64 {
    crate::region::danger::draw([seed, x.cast_unsigned(), y.cast_unsigned(), 0, 0]) % 201
}

fn over_corners(
    [from, toward]: [Position; 2],
    discs: &[Kept],
    cost: impl Fn(Position, Position) -> u64,
) -> Option<Vec<Position>> {
    let mut nodes = vec![from];
    for disc in discs {
        let out = i128::from(disc.room.saturating_mul(OUT) / 1_000 + 1);
        for (x, y) in CORNERS {
            let corner = Position {
                x: narrow(i128::from(disc.centre.x) + out * i128::from(x) / 1_000),
                y: narrow(i128::from(disc.centre.y) + out * i128::from(y) / 1_000),
            };
            if discs
                .iter()
                .all(|other| distance(corner, other.centre) >= other.room)
            {
                nodes.push(corner);
            }
        }
    }
    nodes.push(toward);
    let last = nodes.len() - 1;
    let mut gone = vec![u64::MAX; nodes.len()];
    let mut before = vec![0; nodes.len()];
    let mut done = vec![false; nodes.len()];
    gone[0] = 0;
    loop {
        let next = (0..nodes.len())
            .filter(|&at| !done[at] && gone[at] < u64::MAX)
            .min_by_key(|&at| gone[at].saturating_add(distance(nodes[at], toward)))?;
        if next == last {
            break;
        }
        done[next] = true;
        for at in 0..nodes.len() {
            if done[at] {
                continue;
            }
            let through = gone[next].saturating_add(cost(nodes[next], nodes[at]));
            let open = |disc: &Kept| !hits([nodes[next], nodes[at]], disc.centre, disc.room);
            if through < gone[at] && discs.iter().all(open) {
                gone[at] = through;
                before[at] = next;
            }
        }
    }
    let mut line = vec![toward];
    let mut at = last;
    while at > 0 {
        at = before[at];
        line.push(nodes[at]);
    }
    line.reverse();
    Some(line)
}

/// That many pieces of equal length along a line of points.
pub(in crate::region) fn evenly(line: &[Position], pieces: i64) -> Vec<Position> {
    let lengths: Vec<u64> = line.windows(2).map(|w| distance(w[0], w[1])).collect();
    let whole: u128 = lengths.iter().map(|&l| u128::from(l)).sum();
    let mut even = Vec::new();
    let (mut at, mut walked) = (0, 0_u128);
    for piece in 0..pieces {
        let far = whole * u128::from(piece.unsigned_abs()) / u128::from(pieces.unsigned_abs());
        while at + 1 < lengths.len() && walked + u128::from(lengths[at]) < far {
            walked += u128::from(lengths[at]);
            at += 1;
        }
        let (a, b) = (line[at], line[(at + 1).min(line.len() - 1)]);
        let part = i128::try_from(far - walked).unwrap_or(0);
        let length = i128::from(lengths.get(at).copied().unwrap_or(0));
        let along = |a: i64, b: i64| {
            let gap = i128::from(b) - i128::from(a);
            narrow(i128::from(a) + (gap * part).checked_div(length).unwrap_or(0))
        };
        even.push(Position {
            x: along(a.x, b.x),
            y: along(a.y, b.y),
        });
    }
    even.extend(line.last());
    even
}

// Bows the corners to the captain's side, then bends the whole into one long line that is
// never inside a disc.
fn supple(corners: &[Position], discs: &[Kept], bulge: i16, captain: Captain) -> Vec<Position> {
    let origin = corners[0];
    let even = evenly(corners, PIECES);
    let length: u64 = corners.windows(2).map(|w| distance(w[0], w[1])).sum();
    let fine = |p: Position| {
        let away = |from: i64, to: i64| to.saturating_sub(from).clamp(-WIDEST, WIDEST) * FINE;
        [away(origin.x, p.x), away(origin.y, p.y)]
    };
    let mut line: Vec<[i64; 2]> = even.iter().map(|&p| fine(p)).collect();
    let n = i128::from(PIECES);
    for i in 1..line.len() - 1 {
        let wide = |p: [i64; 2]| p.map(i128::from);
        let (a, b) = (wide(fine(even[i - 1])), wide(fine(even[i + 1])));
        let across = [a[1] - b[1], b[0] - a[0]];
        let size = (across[0] * across[0] + across[1] * across[1])
            .isqrt()
            .max(1);
        let t = i as i128;
        // Thousandths of the length, in metres: nothing at both ends, the most where the
        // captain turns the most, and always to the one side.
        let skewed = 1_000 + i128::from(captain.skew.clamp(-1_000, 1_000)) * (2 * t - n) / n;
        let bow = i128::from(bulge) * 4 * t * (n - t) * skewed / (n * 1_000);
        let off = i128::from(length) * bow / (n * 1_000);
        for axis in 0..2 {
            let aside = across[axis] * off * i128::from(FINE) / size;
            line[i][axis] = line[i][axis].saturating_add(narrow(aside));
        }
    }
    // Only the discs it starts near are looked at, the thousands of a field would cost too
    // much: one it wanders into anyway is seen when the line is checked.
    let near = i128::from(length / 16) * i128::from(FINE);
    let discs: Vec<([i64; 2], i64, i64)> = discs
        .iter()
        .filter_map(|disc| {
            let widest = WIDEST.unsigned_abs();
            let room = i64::try_from(disc.room.min(widest)).expect("bounded") * FINE;
            let spare = i64::try_from((disc.room - disc.core).min(widest)).expect("bounded") * FINE;
            let (centre, soft) = (fine(disc.centre), room + spare * 3 / 10);
            let reach = i128::from(soft) + near;
            let close = |p: &[i64; 2]| {
                let off = [0, 1].map(|axis| i128::from(p[axis]) - i128::from(centre[axis]));
                off.iter().all(|v| v.abs() < reach)
            };
            line.iter().any(close).then_some((centre, room, soft))
        })
        .collect();
    let end = line.len() - 1;
    // Pushed to a little more than the room first, so that the line settles off its edge.
    let push = |line: &mut [[i64; 2]], soft_room: bool| {
        let mut pushed = false;
        for point in &mut line[1..end] {
            for &(centre, room, soft) in &discs {
                let reach = if soft_room { soft } else { room };
                let off = [point[0] - centre[0], point[1] - centre[1]];
                if off[0].abs() >= reach || off[1].abs() >= reach {
                    continue;
                }
                let wide = off.map(i128::from);
                let size = (wide[0] * wide[0] + wide[1] * wide[1]).isqrt();
                if size >= i128::from(reach) {
                    continue;
                }
                pushed = true;
                *point = if size == 0 {
                    [centre[0], centre[1] + reach]
                } else {
                    [0, 1].map(|axis| centre[axis] + narrow(wide[axis] * i128::from(reach) / size))
                };
            }
        }
        pushed
    };
    let mut free = line.clone();
    bend::rounds(&mut free, captain.rounds);
    // Nothing is where the line settles: that is the line.
    if !push(&mut free.clone(), true) {
        line = free;
    } else {
        // Bent by leaps, pushed out after each, then round by round to smooth the last push.
        let by_leaps = captain.rounds.saturating_sub(POLISH);
        for _ in 0..LEAPS {
            bend::rounds(&mut line, by_leaps / LEAPS);
            push(&mut line, true);
        }
        let mut last = line.clone();
        for at in 0..POLISH.min(captain.rounds) {
            bend::round(&mut line, &mut last);
            push(&mut line, at < POLISH / 2);
        }
    }
    let back = |p: &[i64; 2]| Position {
        x: origin.x.saturating_add(p[0] / FINE),
        y: origin.y.saturating_add(p[1] / FINE),
    };
    line.iter().map(back).collect()
}

// Whether no piece goes into a disc itself.
fn clear(line: &[Position], discs: &[Kept]) -> bool {
    line.windows(2).all(|w| {
        discs
            .iter()
            .all(|disc| !hits([w[0], w[1]], disc.centre, disc.core))
    })
}

// Whether no two pieces in a row turn by more than 35 degrees.
fn gentle(line: &[Position]) -> bool {
    let piece = |w: &[Position]| {
        [
            i128::from(w[1].x) - i128::from(w[0].x),
            i128::from(w[1].y) - i128::from(w[0].y),
        ]
    };
    let pieces: Vec<_> = line.windows(2).map(piece).collect();
    pieces.windows(2).all(|pair| {
        let (mut a, mut b) = (pair[0], pair[1]);
        while a.iter().chain(&b).any(|v| v.abs() >= 1 << 30) {
            a = a.map(|v| v / 2);
            b = b.map(|v| v / 2);
        }
        let dot = a[0] * b[0] + a[1] * b[1];
        let sizes = (a[0] * a[0] + a[1] * a[1]) * (b[0] * b[0] + b[1] * b[1]);
        // The square of the cosine of 35 degrees, in thousandths.
        sizes == 0 || (dot > 0 && dot * dot >= sizes / 1_000 * 671)
    })
}

fn narrow(metres: i128) -> i64 {
    i64::try_from(metres).unwrap_or(if metres < 0 { i64::MIN } else { i64::MAX })
}

#[cfg(test)]
mod tests;
