//! The path of a ship across the zones of space: straight when nothing bars the way, else the
//! gentlest curve that goes round what lets no one through. Zones are read where they are when
//! the ship gets there.

use crate::time::LONGEST;
use serde::{Deserialize, Serialize};

use crate::catalog::Catalog;
use crate::id::Id;
use crate::region::entity::Entity;
use crate::region::orbit::offset;
use crate::region::trip::duration;
use crate::region::way::{Captain, Disc, evenly, way};
use crate::region::zone::Zone;
use crate::region::{EntityError, Position, Region};
use crate::time::GameTime;

// A path is measured in this many pieces, and kept as one point out of sixteen of them.
const PIECES: i128 = 256;
const PIECES_A_LEG: i128 = 16;
// A captain's way is flown by the pieces it is drawn in, keeping one point out of two. Where
// something slows it, it is cut as finely as a curve, a slowed piece counting whole, and more
// of its points are kept: it winds more.
const DRAWN_PIECES_A_LEG: i128 = 2;
const PIECES_A_WINDING_LEG: i128 = 8;
// A curve leans to a side by sixteenths of its length: these, the gentlest first.
const LEANS: [i64; 13] = [0, 1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64];
// A zone may move while a piece is flown: it is looked at this many times along it, and more
// when it turns fast, this many times a turn up to the most.
const LOOKS: u64 = 4;
const LOOKS_A_TURN: u64 = 128;
const MOST_LOOKS: u64 = 1_024;
const PERCENT: u8 = 100;

/// A point of a curved or slowed trip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Leg {
    /// Seconds after departure.
    pub after: u64,
    /// Where the traveller is then.
    pub at: Position,
}

struct Piece {
    ends: [Position; 2],
    dates: [GameTime; 2],
}

#[derive(Default)]
struct Crossing {
    draws_near: bool,
    ends_in: bool,
}

// A zone as one ship crosses it: the pace it keeps there is its own.
#[derive(Clone, Copy)]
pub(in crate::region) struct Met {
    centre: Id<Entity>,
    zone: Zone,
    pace: u8,
    // Whether the ship goes round it: nothing gets through, or the risk is past what is taken.
    blocks: bool,
    // Where the middle is, when nothing moves it: read once.
    fixed: Option<Position>,
    // Where it keeps to; none when a trip carries it.
    span: Option<Span>,
}

// Where a zone stays for ever, its width counted: never farther from `base` than `outer`, nor
// nearer than `inner` as long as it turns slowly enough, `turn` being its quickest.
#[derive(Clone, Copy)]
struct Span {
    base: Position,
    inner: u64,
    outer: u64,
    // The radius of its widest turning orbit, which its cuts across the circle go with.
    widest: u64,
    turn: Option<u64>,
}

impl Met {
    // Whether it may ever come among those points, or between them, when no piece of the path
    // takes longer than `piece`.
    fn may_touch(&self, points: &[Position], piece: u64) -> bool {
        // Metres of roundings.
        const SLACK: u64 = 8;
        let Some(span) = self.span else {
            return true;
        };
        // Outside: the box around the points is past its reach.
        let reach = i128::from(span.outer.saturating_add(SLACK));
        let near = |base: i64, along: fn(&Position) -> i64| {
            let low = points.iter().map(along).min().unwrap_or(0);
            let high = points.iter().map(along).max().unwrap_or(0);
            i128::from(low) - reach <= i128::from(base)
                && i128::from(base) <= i128::from(high) + reach
        };
        if !(near(span.base.x, |p| p.x) && near(span.base.y, |p| p.y)) {
            return false;
        }
        // Inside: it turns all around. Between two looks it cuts across its circle, hardly at
        // all while a piece does not outlast the looks it is given and a look, a second at
        // least, is a small part of a turn.
        let looked = span.turn.is_none_or(|turn| {
            turn >= 2 * LOOKS_A_TURN && piece / (MOST_LOOKS / LOOKS_A_TURN) <= turn
        });
        let cut = (span.widest / 1_000).saturating_add(SLACK);
        let farthest = points.iter().map(|&point| distance(point, span.base));
        let farthest = farthest.max().unwrap_or(0);
        !(looked && farthest < span.inner.saturating_sub(cut))
    }
}

pub(in crate::region) struct Path {
    pub(in crate::region) seconds: u64,
    pub(in crate::region) legs: Vec<Leg>,
}

impl Region {
    // How much of a hundred percent of a zone the ship takes off what it risks there.
    pub(in crate::region) fn ease(
        &self,
        catalog: &Catalog,
        ship: Id<Entity>,
        zone: &Zone,
    ) -> Result<u8, EntityError> {
        let ease = match zone.eased_by.map(|p| self.resolve(catalog, ship, p)) {
            Some(Ok(read)) => read.value.thousandths().clamp(0, 100_000) / 1_000,
            Some(Err(EntityError::NotItsProperty(_))) | None => 0,
            Some(Err(error)) => return Err(error),
        };
        Ok(u8::try_from(ease).expect("a percent"))
    }

    // The risk of a day a ship takes without being ordered to: its own when it is written.
    pub(in crate::region) fn accepted_risk(
        &self,
        catalog: &Catalog,
        ship: Id<Entity>,
    ) -> Result<u8, EntityError> {
        let Some(rules) = catalog.rules() else {
            return Ok(0);
        };
        let own = rules
            .risk_property_id
            .map(|p| self.resolve(catalog, ship, p));
        match own {
            Some(Ok(read)) if !read.unwritten() => {
                let percent = read.value.thousandths().clamp(0, 100_000) / 1_000;
                Ok(u8::try_from(percent).expect("a percent"))
            }
            Some(Ok(_) | Err(EntityError::NotItsProperty(_))) | None => Ok(rules.accepted_risk),
            Some(Err(error)) => Err(error),
        }
    }

    // How large a ship is, in whole points; zero in a world that does not say.
    pub(in crate::region) fn size(
        &self,
        catalog: &Catalog,
        ship: Id<Entity>,
    ) -> Result<u64, EntityError> {
        let Some(docking) = catalog.rules().and_then(|rules| rules.docking) else {
            return Ok(0);
        };
        Ok(self.thousandths(catalog, ship, Some(docking.size_property_id))? / 1_000)
    }

    // The days, one at least, a ship takes to go through a zone at what it keeps of its speed, in and
    // out, and the thousandths its shield gets back in each.
    fn days_through(
        &self,
        catalog: &Catalog,
        ship: Id<Entity>,
        zone: &Zone,
        pace: u8,
    ) -> Result<(u64, u64), EntityError> {
        let rules = catalog.rules();
        let speed = rules.and_then(|rules| rules.speed_property_id);
        // In kilometres an hour, so its thousandths are metres an hour.
        let day = self.thousandths(catalog, ship, speed)?.saturating_mul(24);
        let day = day.saturating_mul(u64::from(pace)) / u64::from(PERCENT);
        let through = zone.outer.saturating_sub(zone.inner).saturating_mul(2);
        let days = through.div_ceil(day.max(1)).max(1);
        let recharge = rules.and_then(|rules| rules.protection.recharge_property_id);
        Ok((days, self.thousandths(catalog, ship, recharge)?))
    }

    // Every zone of the region, eased by what the ship has against it, in a mode that
    // multiplies their danger. Ordered to cross, only what lets no one through turns it aside,
    // and shocks a mode would take with its shield down: those it crosses out of that mode.
    pub(in crate::region) fn met(
        &self,
        catalog: &Catalog,
        ship: Id<Entity>,
        cross: bool,
        (times, down): (u8, bool),
        now: GameTime,
    ) -> Result<Vec<Met>, EntityError> {
        let accepted = self.accepted_risk(catalog, ship)?;
        let size = self.size(catalog, ship)?;
        let most = most_strikes(catalog);
        // Read only once a zone wears.
        let mut shield = None;
        let mut met = Vec::new();
        for (&centre, zones) in &self.zones {
            for &zone in zones {
                let ease = self.ease(catalog, ship, &zone)?;
                let slowed = u16::from(PERCENT.saturating_sub(zone.pace));
                let slowed = slowed * u16::from(PERCENT - ease) / u16::from(PERCENT);
                let slowed = u8::try_from(slowed).expect("a percent");
                // What lets no one through does so whatever the ship.
                let pace = if zone.pace == 0 { 0 } else { PERCENT - slowed };
                let risked = u64::from(eased(zone.danger, ease))
                    .saturating_mul(zone.strikes(size, most))
                    .saturating_mul(u64::from(times));
                let mut feared = risked > u64::from(accepted) * u64::from(PERCENT);
                // Nor is a zone feared whose shocks, all the way through, the shield is expected to take.
                if feared && zone.damage > 0 && !down {
                    let left = match shield {
                        Some(left) => left,
                        None => *shield.insert(self.shield_left(catalog, ship, now)?),
                    };
                    let (days, back) = self.days_through(catalog, ship, &zone, pace)?;
                    let had = left.saturating_add(back.saturating_mul(days - 1));
                    // Hundredths of a percent of a day, times points: ten are a thousandth.
                    let shocks = risked.saturating_mul(u64::from(zone.damage));
                    // What a day brings must be there when it starts, whatever comes back later.
                    feared = shocks > left.saturating_mul(10)
                        || shocks.saturating_mul(days) > had.saturating_mul(10);
                }
                let bare = down && zone.damage > 0;
                let blocks = pace == 0 || (feared && (!cross || bare));
                // What neither stops nor slows the ship changes nothing of its path.
                if !blocks && pace == PERCENT {
                    continue;
                }
                met.push(Met {
                    fixed: self.fixed(centre)?,
                    span: self.span(centre, zone.outer)?,
                    centre,
                    zone,
                    pace,
                    blocks,
                });
            }
        }
        Ok(met)
    }

    // The discs, at that date, of the zones a mode goes round and the ordinary way crosses.
    pub(in crate::region) fn crossable(
        &self,
        ordinary: &[Met],
        mode: &[Met],
        (at, lead): (GameTime, u64),
    ) -> Result<Vec<(Position, [u64; 2])>, EntityError> {
        let barred = |met: &Met| {
            let same = |other: &&Met| other.centre == met.centre && other.zone == met.zone;
            ordinary.iter().filter(same).any(|other| other.blocks)
        };
        let mut discs = Vec::new();
        for met in mode.iter().filter(|met| met.blocks && !barred(met)) {
            if met.zone.is_there(at) {
                let lead = if met.zone.damage > 0 { lead } else { 0 };
                let inner = met.zone.inner.saturating_sub(lead);
                let bounds = [inner, met.zone.outer.saturating_add(lead)];
                discs.push((self.middle(met, at)?, bounds));
            }
        }
        Ok(discs)
    }

    // A disc nothing goes through, for who has to keep that far off what is at its middle.
    pub(in crate::region) fn wall(
        &self,
        centre: Id<Entity>,
        radius: u64,
    ) -> Result<Met, EntityError> {
        let zone = Zone {
            inner: 0,
            outer: radius,
            pace: 0,
            danger: 0,
            effect_id: None,
            eased_by: None,
            rock: 0,
            crush_id: None,
            damage: 0,
            starts: GameTime::START,
            lasts: None,
            every: None,
        };
        Ok(Met {
            fixed: self.fixed(centre)?,
            span: self.span(centre, radius)?,
            centre,
            zone,
            pace: 0,
            blocks: true,
        })
    }

    // The place of an entity that stays where it is: nothing that holds it turns or travels.
    pub(in crate::region) fn fixed(&self, id: Id<Entity>) -> Result<Option<Position>, EntityError> {
        let mut next = Some(id);
        while let Some(current) = next {
            let orbit = self.orbits.get(&current);
            if orbit.is_some_and(|orbit| orbit.period > 0) || self.trips.contains_key(&current) {
                return Ok(None);
            }
            next = self.anchor(self.entity(current)?);
        }
        Ok(Some(self.position(id, GameTime::START)?))
    }

    // What stands still on the way to its middle places it, and each turn lets it stray by its
    // radius: the widest one, less the others, keeps it off the base.
    fn span(&self, id: Id<Entity>, width: u64) -> Result<Option<Span>, EntityError> {
        let mut base = Position::default();
        let (mut strays, mut widest) = (0_u64, 0_u64);
        let mut next = Some(id);
        while let Some(current) = next {
            if self.trips.contains_key(&current) {
                return Ok(None);
            }
            // Broken down in open space, it moves no more.
            if let Some(stopped) = self.damaged.get(&current).and_then(|damage| damage.adrift) {
                base.x = base.x.saturating_add(stopped.x);
                base.y = base.y.saturating_add(stopped.y);
                break;
            }
            if let Some(orbit) = self.orbits.get(&current) {
                if orbit.period == 0 {
                    let offset = offset(orbit, GameTime::START);
                    base.x = base.x.saturating_add(offset.x);
                    base.y = base.y.saturating_add(offset.y);
                } else {
                    strays = strays.saturating_add(orbit.radius);
                    widest = widest.max(orbit.radius);
                }
            }
            next = self.anchor(self.entity(current)?);
        }
        let others = strays.saturating_sub(widest);
        Ok(Some(Span {
            base,
            inner: widest.saturating_sub(others).saturating_sub(width),
            outer: strays.saturating_add(width),
            widest,
            turn: self.fastest_turn(id)?,
        }))
    }

    fn middle(&self, met: &Met, at: GameTime) -> Result<Position, EntityError> {
        met.fixed.map_or_else(|| self.position(met.centre, at), Ok)
    }

    // The captain's own way when the world has them and it goes through; else the least
    // leaning curve that does, the quicker side of two.
    pub(in crate::region) fn path(
        &self,
        met: &[Met],
        [from, toward]: [Position; 2],
        speed: u64,
        now: GameTime,
        captain: Option<Captain>,
    ) -> Result<Option<Path>, EntityError> {
        if let Some(captain) = captain {
            let discs = self.discs(met, [from, toward], speed, now)?;
            if let Some(line) = way([from, toward], &discs, captain) {
                let (points, kept) = Self::flown(met, line, speed);
                if let Some(path) = self.walk(met, &points, kept, speed, now)? {
                    return Ok(Some(path));
                }
            }
        }
        for lean in LEANS {
            let mut found: Option<Path> = None;
            let sides = [Some(lean), (lean > 0).then_some(-lean)];
            for side in sides.into_iter().flatten() {
                let control = control(from, toward, side);
                let points: Vec<_> = (0..=PIECES)
                    .map(|piece| on_curve([from, control, toward], piece))
                    .collect();
                if let Some(path) = self.walk(met, &points, PIECES_A_LEG, speed, now)?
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

    // The pieces a captain's line is walked by, and how many of them make a leg.
    fn flown(met: &[Met], line: Vec<Position>, speed: u64) -> (Vec<Position>, i128) {
        let piece = Self::longest_piece(met, &line, speed);
        let slows = |met: &Met| met.pace > 0 && met.pace < PERCENT;
        if met
            .iter()
            .any(|met| slows(met) && met.may_touch(&line, piece))
        {
            let pieces = i64::try_from(PIECES).expect("a few");
            return (evenly(&line, pieces), PIECES_A_WINDING_LEG);
        }
        (line, DRAWN_PIECES_A_LEG)
    }

    // What lets no one through, each where it is about when the ship gets there. A ring is
    // left to the curves when an end is within its bounds.
    fn discs(
        &self,
        met: &[Met],
        [from, toward]: [Position; 2],
        speed: u64,
        now: GameTime,
    ) -> Result<Vec<Disc>, EntityError> {
        let mut discs = Vec::new();
        for met in met.iter().filter(|met| met.blocks) {
            let gone = distance(from, self.middle(met, now)?).min(distance(from, toward));
            let when = now.after(duration(gone, speed.max(1)).min(LONGEST));
            if met.zone.is_there(when) {
                discs.push(Disc {
                    centre: self.middle(met, when)?,
                    radius: met.zone.outer,
                });
            }
        }
        Ok(discs)
    }

    // How a zone meets a piece of the path, if it does: seen from the zone, which moves too.
    fn crossing(
        &self,
        met: &Met,
        piece: &Piece,
        caught: bool,
    ) -> Result<Option<Crossing>, EntityError> {
        let [start, end] = piece.dates;
        if !met.zone.is_there_during(start, end) {
            return Ok(None);
        }
        let [a, b] = piece.ends;
        let span = end.seconds() - start.seconds();
        let looks = match met.fixed {
            // Still, a straight piece tells all of it, but for one caught in a zone that
            // blocks: they may not pass its middle within a piece.
            Some(_) if !(met.blocks && caught) => 1,
            Some(_) => LOOKS,
            None => {
                let turn = self.fastest_turn(met.centre)?;
                let turning = turn.map_or(0, |turn| span.saturating_mul(LOOKS_A_TURN) / turn);
                turning.clamp(LOOKS, MOST_LOOKS)
            }
        };
        let seen = |look: u64| {
            let along = |a: i64, b: i64| {
                let gap = i128::from(b) - i128::from(a);
                narrow(i128::from(a) + gap * i128::from(look) / i128::from(looks))
            };
            let gone = u128::from(span) * u128::from(look) / u128::from(looks);
            let gone = u64::try_from(gone).expect("within the piece");
            let centre = self.middle(met, start.after(gone))?;
            Ok::<_, EntityError>(Position {
                x: along(a.x, b.x).saturating_sub(centre.x),
                y: along(a.y, b.y).saturating_sub(centre.y),
            })
        };
        let middle = Position::default();
        let mut found: Option<Crossing> = None;
        let mut last = seen(0)?;
        for look in 1..=looks {
            let next = seen(look)?;
            if touches([last, next], middle, &met.zone) {
                let crossing = found.get_or_insert_default();
                crossing.draws_near |= distance(next, middle) < distance(last, middle);
                crossing.ends_in = touches([next, next], middle, &met.zone);
            }
            last = next;
        }
        Ok(found)
    }

    // The shortest turn among those that move an entity, if any turns.
    fn fastest_turn(&self, id: Id<Entity>) -> Result<Option<u64>, EntityError> {
        let mut fastest: Option<u64> = None;
        let mut next = Some(id);
        while let Some(current) = next {
            if let Some(orbit) = self.orbits.get(&current).filter(|orbit| orbit.period > 0) {
                fastest = Some(fastest.map_or(orbit.period, |found| found.min(orbit.period)));
            }
            next = self.anchor(self.entity(current)?);
        }
        Ok(fastest)
    }

    // Whether what waits at a place from one date to another is let be: nothing that lets no
    // one through comes over it.
    pub(in crate::region) fn rests(
        &self,
        met: &[Met],
        at: Position,
        [from, to]: [GameTime; 2],
    ) -> Result<bool, EntityError> {
        const DATES: u64 = 64;
        let span = to.seconds().saturating_sub(from.seconds());
        for met in met.iter().filter(|met| met.blocks) {
            for date in 0..=DATES {
                let when = from.after(span / DATES * date);
                let when = if date == DATES { to } else { when };
                let centre = self.middle(met, when)?;
                if met.zone.is_there(when) && touches([at, at], centre, &met.zone) {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    // No piece of those points takes longer, in seconds, however slowed.
    fn longest_piece(met: &[Met], points: &[Position], speed: u64) -> u64 {
        let pace = met
            .iter()
            .map(|met| met.pace)
            .filter(|&pace| pace > 0)
            .min();
        let pace = u128::from(pace.unwrap_or(PERCENT).min(PERCENT));
        let longest = points.windows(2).map(|w| distance(w[0], w[1])).max();
        let metres = u128::from(longest.unwrap_or(0)) + 2;
        let seconds = metres * 3_600 * u128::from(PERCENT) / (pace * u128::from(speed.max(1)));
        u64::try_from(seconds).unwrap_or(u64::MAX)
    }

    // Follows a line piece by piece, keeping a point every `kept` pieces. None when something
    // lets no one through it.
    fn walk(
        &self,
        met: &[Met],
        points: &[Position],
        kept: i128,
        speed: u64,
        now: GameTime,
    ) -> Result<Option<Path>, EntityError> {
        let from = points[0];
        // What never comes near this line changes nothing of it: left out, at every piece.
        let piece = Self::longest_piece(met, points, speed);
        let met: Vec<&Met> = met
            .iter()
            .filter(|met| met.may_touch(points, piece))
            .collect();
        let mut legs = Vec::new();
        // Metres, a slowed one counting for more.
        let mut work = 0_u128;
        let mut seconds = 0;
        let mut last = from;
        // What it is in when it leaves lets it out, until it is out.
        let mut caught = Vec::with_capacity(met.len());
        for met in &met {
            let centre = self.middle(met, now)?;
            caught.push(met.zone.is_there(now) && touches([from, from], centre, &met.zone));
        }
        for (piece, &next) in (1..).zip(&points[1..]) {
            let metres = u128::from(distance(last, next));
            let flown = |pace: u8| {
                let slowed = metres * 3_600 * u128::from(PERCENT) / u128::from(pace.max(1));
                let work = work.saturating_add(slowed);
                let taken = work.div_ceil(u128::from(speed));
                let taken = u64::try_from(taken).unwrap_or(u64::MAX).min(LONGEST);
                (work, taken)
            };
            // How long the piece takes depends on what is crossed: looked at at full pace
            // first, then with the slowing found.
            let mut pace = PERCENT;
            let mut still = caught.clone();
            for _ in 0..2 {
                let looked = pace;
                let piece = Piece {
                    ends: [last, next],
                    dates: [now.after(seconds), now.after(flown(pace).1)],
                };
                for (at, &met) in met.iter().enumerate() {
                    let Some(crossing) = self.crossing(met, &piece, caught[at])? else {
                        still[at] = false;
                        continue;
                    };
                    // Caught in it, one may only draw away from its middle.
                    if met.blocks && (!caught[at] || crossing.draws_near) {
                        return Ok(None);
                    }
                    still[at] = caught[at] && crossing.ends_in;
                    if met.pace > 0 {
                        pace = pace.min(met.pace);
                    }
                }
                // Nothing slows it: a second look would see the same.
                if pace == looked {
                    break;
                }
            }
            (work, seconds) = flown(pace);
            caught = still;
            if piece % kept == 0 {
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

pub(in crate::region) fn most_strikes(catalog: &Catalog) -> u64 {
    catalog
        .rules()
        .map_or(1, |rules| u64::from(rules.most_strikes))
}

// What is left of a chance once eased, in ten-thousandths: a chance in percent and what is left
// of it in percent lose nothing to rounding.
pub(in crate::region) fn eased(chance: u8, ease: u8) -> u16 {
    u16::from(chance) * u16::from(PERCENT.saturating_sub(ease))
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
pub(in crate::region) fn touches([a, b]: [Position; 2], centre: Position, zone: &Zone) -> bool {
    // Both ends past the zone on one side: no need to look further.
    let past = |a: i64, b: i64, centre: i64| {
        let low = i128::from(a.min(b)) - i128::from(centre);
        let high = i128::from(a.max(b)) - i128::from(centre);
        // Two metres of roundings.
        let reach = i128::from(zone.outer) + 2;
        low > reach || high < -reach
    };
    if past(a.x, b.x, centre.x) || past(a.y, b.y, centre.y) {
        return false;
    }
    let farthest = distance(a, centre).max(distance(b, centre));
    distance(nearest([a, b], centre), centre) <= zone.outer && farthest >= zone.inner
}

// The point of a straight piece the nearest to another.
pub(in crate::region) fn nearest([a, b]: [Position; 2], centre: Position) -> Position {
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
    // Saturating, and scaled down when long: no distance stops the program.
    let length = dx.saturating_mul(dx).saturating_add(dy.saturating_mul(dy));
    let dot = cx.saturating_mul(dx).saturating_add(cy.saturating_mul(dy));
    let along = if length < ONE * ONE {
        (dot.saturating_mul(ONE)).checked_div(length).unwrap_or(0)
    } else {
        dot / (length / ONE)
    };
    let along = along.clamp(0, ONE);
    Position {
        x: narrow(i128::from(a.x) + dx * along / ONE),
        y: narrow(i128::from(a.y) + dy * along / ONE),
    }
}

// In a straight line, in whole metres.
pub(crate) fn distance(from: Position, to: Position) -> u64 {
    let square = |from: i64, to: i64| u128::from(from.abs_diff(to)).pow(2);
    let sum = square(from.x, to.x).saturating_add(square(from.y, to.y));
    u64::try_from(sum.isqrt()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests;
