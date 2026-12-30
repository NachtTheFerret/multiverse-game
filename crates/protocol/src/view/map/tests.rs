use sim::id::RegionId;
use sim::world::World;

use super::*;

// A sun, a planet and its moon, a station, and a shuttle with a crew on its way to the planet.
const CONTENT: &str = r#"
[rules]
levels = [16, 46, 71, 89]
resistance = 125
reactions = [-200, -150, -100, -50, 0, 50, 100, 150, 200]
max_intensity = 4
max_sensitivity = 2
speed = "speed"

[[property]]
name = "speed"
kind = "number"
carried_by = "body"
min = 0
max = 100000000
speed = 1

[[profile_type]]
name = "thing"
properties = []
[[property]]
name = "mood"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 1

[[profile_type]]
name = "person"
properties = ["mood"]
[[profile_type]]
name = "ship"
properties = ["speed"]
[[profile]]
name = "thing"
type = "thing"
[[profile]]
name = "person"
type = "person"
[[profile]]
name = "ship"
type = "ship"
values = { speed = { base = 1000 } }

[[entity]]
name = "sun"
profile = "thing"
[[entity]]
name = "planet"
profile = "thing"
orbit = { around = "sun", distance = 150000000, days = 364 }
[[entity]]
name = "moon"
profile = "thing"
orbit = { around = "planet", distance = 400000, days = 28, angle = 90 }
[[entity]]
name = "station"
profile = "thing"
orbit = { around = "sun", distance = 250000000, angle = 180 }
[[entity]]
name = "shuttle"
profile = "ship"
location = "station"
going = "planet"
[[entity]]
name = "crew"
profile = "person"
location = "shuttle"
[[entity]]
name = "crate"
profile = "thing"
location = "shuttle"
"#;

fn world() -> (World, Catalog) {
    world_of(CONTENT)
}

fn world_of(content: &str) -> (World, Catalog) {
    let file = content::parse(content).expect("well written");
    let catalog = content::compile::compile(&file, &mut Default::default()).expect("sound");
    let mut world = World::new(1);
    let now = world.now();
    let region = world.region_mut(RegionId::default());
    content::world::populate(&file, &catalog, region, now).expect("entities");
    (world, catalog)
}

#[test]
fn shows_what_turns_around_what() {
    let (world, catalog) = world();

    let map = map_view(&world, &catalog, 0).expect("a system");

    let named: Vec<_> = map.bodies.iter().map(|body| body.name.as_str()).collect();
    assert_eq!(named, ["sun", "planet", "moon", "station"]);
    let moon = &map.bodies[2];
    assert_eq!(moon.around.as_deref(), Some(map.bodies[1].id.as_str()));
    assert_eq!((moon.radius_km, moon.turn), (400_000, 250));
}

#[test]
fn shows_a_trip_with_its_ends_and_who_is_aboard() {
    let (world, catalog) = world();

    let map = map_view(&world, &catalog, 0).expect("a system");

    let [trip] = &map.trips[..] else {
        panic!("one trip: {:?}", map.trips);
    };
    assert_eq!(trip.traveller.name, "shuttle");
    assert_eq!(trip.to.name, "planet");
    assert_eq!(
        trip.from.as_ref().map(|from| from.name.as_str()),
        Some("station")
    );
    assert_eq!(trip.start.body.as_deref(), Some(map.bodies[3].id.as_str()));
    assert_eq!((trip.departs_day, trip.percent, trip.people), (1, 0, 1));
    assert!(trip.arrives_day > trip.departs_day);
    assert_eq!(trip.speed_kmh.as_deref(), Some("1000"));
    let aboard: Vec<_> = trip
        .aboard
        .iter()
        .map(|one| one.entity.name.as_str())
        .collect();
    assert_eq!(aboard, ["crew", "crate"]);
}

#[test]
fn leaves_out_a_walk_within_one_body() {
    let walk = "[[entity]]\nname = \"town\"\nprofile = \"thing\"\nlocation = \"planet\"\n\
                [[entity]]\nname = \"walker\"\nprofile = \"ship\"\nlocation = \"planet\"\n\
                going = \"town\"\n";
    let (world, catalog) = world_of(&format!("{CONTENT}{walk}"));

    let map = map_view(&world, &catalog, 0).expect("a system");

    let under_way: Vec<_> = map
        .trips
        .iter()
        .map(|trip| trip.traveller.name.as_str())
        .collect();
    assert_eq!(under_way, ["shuttle"]);
}

#[test]
fn shows_the_zones_the_way_round_them_and_the_ships_at_rest() {
    let more = "[[zone]]\naround = \"sun\"\nouter = 60000000\npace = 0\n\
                [[entity]]\nname = \"cargo\"\nprofile = \"ship\"\nlocation = \"station\"\n";
    // Fast enough that the planet has hardly moved: its way goes through the sun.
    let fast = CONTENT.replace("base = 1000 }", "base = 1000000 }");
    let (world, catalog) = world_of(&[&fast, more].concat());

    let map = map_view(&world, &catalog, 0).expect("the only system");

    let id = |name: &str| {
        let found = map.bodies.iter().find(|body| body.name == name);
        found.expect("a body").id.clone()
    };
    let [zone] = &map.zones[..] else {
        panic!("one zone: {:?}", map.zones)
    };
    assert_eq!(
        (&zone.around, zone.outer_km, zone.pace, zone.rock),
        (&id("sun"), 60_000_000, 0, false)
    );
    let [ship] = &map.ships[..] else {
        panic!("one ship at rest: {:?}", map.ships)
    };
    assert_eq!(
        (ship.ship.name.as_str(), &ship.at),
        ("cargo", &id("station"))
    );
    let trip = &map.trips[0];
    assert!(!trip.path.is_empty() && trip.now.is_some());
    // Round the zone, so longer than the straight line, and never inside it.
    assert!(trip.path.iter().all(|point| point.radius_km >= 60_000_000));
    let region = world.region(RegionId::default()).expect("the system");
    let found = region
        .entities()
        .find(|one| one.name.as_deref() == Some("shuttle"));
    let flown = region
        .trip(found.expect("the shuttle").id)
        .expect("on its way");
    let straight = kilometres(between(flown.from, flown.toward).0);
    assert!(
        trip.distance_km > straight,
        "{} {straight}",
        trip.distance_km
    );
}

#[test]
fn shows_no_map_of_a_system_the_world_lacks() {
    let (world, catalog) = world();

    assert_eq!(map_view(&world, &catalog, 7), None);
}

#[test]
fn says_the_speed_a_trip_is_made_at_not_the_ordinary_one() {
    // A way takes its own time, whatever the speed of who takes it.
    let way = "[[way]]\nbetween = [\"station\", \"planet\"]\nmetres = 7200000\nseconds = 3600\n";
    let (world, catalog) = world_of(&[CONTENT, way].concat());

    let map = map_view(&world, &catalog, 0).expect("the only system");

    let trip = &map.trips[0];
    let hour = f64::from(trip.distance_km);
    assert_eq!(trip.speed_kmh.as_deref(), Some(format!("{hour}").as_str()));
}
