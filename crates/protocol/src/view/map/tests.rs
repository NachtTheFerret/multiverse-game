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
[[profile_type]]
name = "ship"
properties = ["speed"]
[[profile]]
name = "thing"
type = "thing"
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
profile = "thing"
location = "shuttle"
"#;

fn world() -> (World, Catalog) {
    let file = content::parse(CONTENT).expect("well written");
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
    assert_eq!(trip.aboard[0].entity.name, "crew");
}

#[test]
fn shows_no_map_of_a_system_the_world_lacks() {
    let (world, catalog) = world();

    assert_eq!(map_view(&world, &catalog, 7), None);
}
