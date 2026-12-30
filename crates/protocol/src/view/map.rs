//! The map of one system: what turns around what, and who is on the way. Everything is read
//! from `sim`; the page only places it, and not to scale.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use sim::catalog::Catalog;
use sim::catalog::records::Carrier;
use sim::id::{Id, RegionId};
use sim::region::Region;
use sim::region::entity::Entity;
use sim::region::{Position, Trip};
use sim::time::GameTime;
use sim::world::World;
use ts_rs::TS;

use super::{Link, day_of, headcount, link, name_of};

/// The map of one system.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MapView {
    /// The system shown.
    pub system: u32,
    /// Every system of the world.
    pub systems: Vec<u32>,
    /// What stays on the map: centres, what turns around them, and the ends of the trips.
    pub bodies: Vec<BodyView>,
    /// Who is on the way through the system.
    pub trips: Vec<TripView>,
}

/// One body of a map.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct BodyView {
    /// Its identifier.
    pub id: String,
    /// Its name.
    pub name: String,
    /// What it turns around.
    pub around: Option<String>,
    /// How far from it, in kilometres.
    pub radius_km: u32,
    /// Where it is on its way round, in thousandths of a turn.
    pub turn: u16,
    /// Whether it holds its position round its centre, as a station may.
    pub holds: bool,
}

/// An end of a trip: a body as it stands at that date, or nothing for open space.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct MapPoint {
    /// The body, if the point is on or in one.
    pub body: Option<String>,
    /// Where that body is on its way round at that date, in thousandths of a turn.
    pub turn: u16,
}

/// Someone on the way.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TripView {
    /// Who.
    pub traveller: Link,
    /// The place left.
    pub from: Option<Link>,
    /// The place headed to.
    pub to: Link,
    /// Where it left from, on the map.
    pub start: MapPoint,
    /// Where it will get to, on the map.
    pub end: MapPoint,
    /// The day it left, counted from 1.
    pub departs_day: u32,
    /// The day it gets there.
    pub arrives_day: u32,
    /// How much of its time has gone by, in percent.
    pub percent: u32,
    /// The straight distance of its way, in kilometres.
    pub distance_km: u32,
    /// Its speed, in kilometres an hour, if the world says one.
    pub speed_kmh: Option<String>,
    /// How many are aboard, each member of a group counted.
    pub people: u32,
    /// Who is aboard.
    pub aboard: Vec<AboardView>,
}

/// One aboard a traveller.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AboardView {
    /// Who.
    pub entity: Link,
    /// How many it stands for, if it is a group.
    pub headcount: Option<u32>,
}

/// The map of a system, or nothing if the world has no such system.
pub fn map_view(world: &World, catalog: &Catalog, system: u32) -> Option<MapView> {
    let now = world.now();
    let region = world.region(RegionId::new(system).ok()?)?;
    let travelling: BTreeSet<_> = region
        .entities()
        .filter(|entity| region.trip(entity.id).is_some())
        .map(|entity| entity.id)
        .collect();
    let mut bodies: BTreeSet<_> = BTreeSet::new();
    for entity in region.entities() {
        if let Some(orbit) = region.orbit(entity.id) {
            bodies.extend([entity.id, orbit.centre_id]);
        }
    }
    for &id in &travelling {
        let trip = region.trip(id)?;
        for end in [trip.from_id, Some(trip.to_id)].into_iter().flatten() {
            if body_of(region, &bodies, end).is_none() {
                bodies.insert(end);
            }
        }
    }
    bodies.retain(|id| !travelling.contains(id) && region.entity(*id).is_ok());
    // A walk from one part of a body to another is not a way on this map.
    let walks = |trip: &Trip| {
        let from = trip.from_id.and_then(|from| body_of(region, &bodies, from));
        from.is_some() && from == body_of(region, &bodies, trip.to_id)
    };
    let trips = travelling.iter().filter_map(|&id| {
        let trip = region.trip(id).filter(|trip| !walks(trip))?;
        trip_view(world, catalog, region, &bodies, (id, trip), now)
    });
    Some(MapView {
        system,
        systems: world.regions().map(|region| region.id().number()).collect(),
        trips: trips.collect(),
        bodies: bodies
            .iter()
            .filter_map(|&id| body_view(region, &bodies, id, now))
            .collect(),
    })
}

fn body_view(
    region: &Region,
    bodies: &BTreeSet<Id<Entity>>,
    id: Id<Entity>,
    now: GameTime,
) -> Option<BodyView> {
    let entity = region.entity(id).ok()?;
    let around = region.orbit(id).map(|orbit| orbit.centre_id);
    let around = around.filter(|centre| bodies.contains(centre));
    Some(BodyView {
        id: id.bits().to_string(),
        name: name_of(entity),
        around: around.map(|centre| centre.bits().to_string()),
        radius_km: region
            .orbit(id)
            .map_or(0, |orbit| kilometres(orbit.radius as f64)),
        turn: turn(region, id, now),
        holds: region.orbit(id).is_some_and(|orbit| orbit.period == 0),
    })
}

// The body an entity is, or is in.
fn body_of(region: &Region, bodies: &BTreeSet<Id<Entity>>, id: Id<Entity>) -> Option<Id<Entity>> {
    let mut next = Some(id);
    while let Some(current) = next {
        if bodies.contains(&current) {
            return Some(current);
        }
        next = region.entity(current).ok()?.located_in_id;
    }
    None
}

// Where a body is on its way round what holds it.
fn turn(region: &Region, id: Id<Entity>, at: GameTime) -> u16 {
    let Some(orbit) = region.orbit(id) else {
        return 0;
    };
    let place = |id| region.position(id, at).unwrap_or_default();
    let (body, centre) = (place(id), place(orbit.centre_id));
    let (_, angle) = between(centre, body);
    // Within a turn, so within a thousand.
    ((angle / std::f64::consts::TAU * 1_000.0)
        .round()
        .rem_euclid(1_000.0)) as u16
}

// The length and the angle of the way from one position to another, for drawing only.
fn between(from: Position, to: Position) -> (f64, f64) {
    let (x, y) = (
        to.x.saturating_sub(from.x) as f64,
        to.y.saturating_sub(from.y) as f64,
    );
    (x.hypot(y), y.atan2(x))
}

// Past four thousand million kilometres, the most that is said.
fn kilometres(metres: f64) -> u32 {
    (metres / 1_000.0).round() as u32
}

fn trip_view(
    world: &World,
    catalog: &Catalog,
    region: &Region,
    bodies: &BTreeSet<Id<Entity>>,
    (id, trip): (Id<Entity>, &Trip),
    now: GameTime,
) -> Option<TripView> {
    let point = |end: Option<Id<Entity>>, at| {
        let body = end.and_then(|end| body_of(region, bodies, end));
        MapPoint {
            body: body.map(|body| body.bits().to_string()),
            turn: body.map_or(0, |body| turn(region, body, at)),
        }
    };
    let whole = trip
        .arrives
        .seconds()
        .saturating_sub(trip.departs.seconds());
    let gone = now.seconds().saturating_sub(trip.departs.seconds());
    let percent = (gone.min(whole) * 100).checked_div(whole).unwrap_or(100);
    let aboard = aboard(region, catalog, id);
    // Who has a mind is someone: a crate is aboard and is no one.
    let minded = |one: &&Id<Entity>| {
        let mut minds = catalog
            .properties()
            .filter(|row| row.carried_by == Carrier::Mind);
        minds.any(|row| region.resolve(catalog, **one, row.id).is_ok())
    };
    let speed = catalog.rules().and_then(|rules| rules.speed_property_id);
    let speed = speed.and_then(|speed| region.resolve(catalog, id, speed).ok());
    let people = aboard
        .iter()
        .filter(minded)
        .map(|&one| headcount(world, one).unwrap_or(1))
        .sum();
    Some(TripView {
        traveller: link(region, id)?,
        from: trip.from_id.and_then(|from| link(region, from)),
        to: link(region, trip.to_id)?,
        start: point(trip.from_id, trip.departs),
        end: point(Some(trip.to_id), trip.arrives),
        departs_day: day_of(trip.departs),
        arrives_day: day_of(trip.arrives),
        percent: u32::try_from(percent).unwrap_or(100),
        distance_km: kilometres(between(trip.from, trip.toward).0),
        speed_kmh: speed.map(|speed| speed.value.to_string()),
        people,
        aboard: aboard
            .iter()
            .filter_map(|&one| {
                Some(AboardView {
                    entity: link(region, one)?,
                    headcount: headcount(world, one),
                })
            })
            .collect(),
    })
}

// Who is in a traveller, at any depth. Its places are not someone aboard.
fn aboard(region: &Region, catalog: &Catalog, traveller: Id<Entity>) -> Vec<Id<Entity>> {
    let place_tag = catalog.rules().and_then(|rules| rules.place_tag_id);
    let is_place = |id| {
        let tags = region.tags(catalog, id).unwrap_or_default();
        place_tag.is_some_and(|place| tags.iter().any(|tag| tag.tag == place))
    };
    let mut inside = vec![traveller];
    let mut found = Vec::new();
    while let Some(holder) = inside.pop() {
        for entity in region.entities() {
            if entity.located_in_id == Some(holder) && entity.ended_at.is_none() {
                inside.push(entity.id);
                if !is_place(entity.id) {
                    found.push(entity.id);
                }
            }
        }
    }
    found.sort_unstable();
    found
}

#[cfg(test)]
mod tests;
