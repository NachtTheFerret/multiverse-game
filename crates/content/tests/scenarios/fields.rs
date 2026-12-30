//! Fields of rocks strike as many times as a ship is large next to them, a rock larger than
//! the ship does worse, and a mode may multiply what zones risk.

use content::compile::{IdBook, compile};
use content::parse;
use content::world::populate;
use sim::id::RegionId;
use sim::time::GameTime;
use sim::world::World;

// A ship at rest by a port, in a field of rocks sure to strike.
const WORLD: &str = r#"
[rules]
speed = "speed"
docking = { size = "bulk", largest = "bulk" }
trip_acts = { harmed = "hurt" }
levels = [16, 46, 71, 89]
resistance = 125
reactions = [-200, -150, -100, -50, 0, 50, 100, 150, 200]
max_intensity = 4
max_sensitivity = 2

[[property]]
name = "speed"
kind = "number"
carried_by = "body"
min = 0
max = 1000000
speed = 1000000
[[property]]
name = "bulk"
kind = "number"
carried_by = "body"
min = 0
max = 100
speed = 100
[[profile_type]]
name = "any"
properties = []
[[profile_type]]
name = "vessel"
properties = ["speed", "bulk"]
[[profile_type]]
name = "act"
properties = []
[[profile]]
name = "place"
type = "any"
[[profile]]
name = "ship"
type = "vessel"
values = { speed = { base = 1000 }, bulk = { base = 6 } }
[[profile]]
name = "act"
type = "act"
[[profile]]
name = "hurt"
type = "act"
parent = "act"

[[entity]]
name = "sun"
profile = "place"
[[entity]]
name = "port"
profile = "place"
orbit = { around = "sun", distance = 1000 }
[[entity]]
name = "boat"
profile = "ship"
location = "port"

[[effect]]
name = "dent"
add = { speed = -1 }
[[effect]]
name = "wreck"
add = { speed = -2 }
[[zone]]
around = "sun"
outer = 10000000
pace = 100
danger = 100
effect = "dent"
rock = 2
crush = "wreck"
"#;

// What a day does to the boat: the times it was noted harmed, and the effects put on it.
fn after_a_day(text: &str) -> (usize, Vec<String>) {
    let file = parse(text).expect("the test content reads");
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut world = World::new(1);
    let region = world.region_mut(RegionId::default());
    populate(&file, &catalog, region, GameTime::START).expect("a sound world");
    world.pass_day(&catalog).expect("the day passes");
    let region = world.regions().next().expect("a system");
    let boat = region
        .entities()
        .find(|entity| entity.name.as_deref() == Some("boat"))
        .expect("written above")
        .id;
    let mut effects: Vec<_> = region
        .effects(&catalog, boat)
        .expect("the boat")
        .iter()
        .filter_map(|active| catalog.effect(active.effect))
        .map(|effect| effect.name.clone())
        .collect();
    effects.sort();
    (region.facts().count(), effects)
}

#[test]
fn strikes_once_more_for_each_time_a_ship_is_as_large_as_the_rocks() {
    // Six across rocks of two: four strikes, none by a rock larger than the ship.
    let (noted, effects) = after_a_day(WORLD);

    assert_eq!((noted, effects), (4, vec!["dent".to_owned()]));
}

#[test]
fn crushes_a_ship_smaller_than_the_rock_that_strikes_it() {
    let small = WORLD
        .replace("bulk = { base = 6 }", "bulk = { base = 0 }")
        .replace("rock = 2", "rock = 1000");

    let (noted, effects) = after_a_day(&small);

    assert_eq!((noted, effects), (1, vec!["wreck".to_owned()]));
}

#[test]
fn strikes_once_where_there_is_no_field() {
    let open = WORLD.replace("rock = 2\ncrush = \"wreck\"\n", "");

    assert_eq!(after_a_day(&open), (1, vec!["dent".to_owned()]));
}

#[test]
fn refuses_a_crush_where_there_is_no_field() {
    let file = parse(&WORLD.replace("rock = 2\n", "")).expect("reads");
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut world = World::new(1);
    let region = world.region_mut(RegionId::default());

    assert!(populate(&file, &catalog, region, GameTime::START).is_err());
}

// When the boat of a world where it cruises reaches a far port, a zone across the way.
fn arrives(danger_in_cruise: u8) -> u64 {
    let text = WORLD
        .replace("rock = 2\ncrush = \"wreck\"\n", "")
        .replace("danger = 100", "danger = 6")
        .replace("outer = 10000000", "outer = 100000")
        .replace(
            "docking =",
            &format!("accepted_risk = 10\nmodes = [{{ speed = \"cruise\", danger = {danger_in_cruise} }}]\ndocking ="),
        )
        .replace(
            "properties = [\"speed\", \"bulk\"]",
            "properties = [\"speed\", \"bulk\", \"cruise\"]",
        )
        .replace("speed = { base = 1000 }", "speed = { base = 1000 }, cruise = { base = 100000 }")
        .replace(
            "[[profile_type]]\nname = \"any\"",
            "[[property]]\nname = \"cruise\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000000\nspeed = 1000000\n[[profile_type]]\nname = \"any\"",
        )
        .replace(
            "location = \"port\"",
            "location = \"port\"\ngoing = \"far\"\n[[entity]]\nname = \"far\"\nprofile = \"place\"\norbit = { around = \"sun\", distance = 1000000, angle = 180 }\n[[entity]]\nname = \"cloud\"\nprofile = \"place\"\norbit = { around = \"sun\", distance = 1 }",
        )
        .replace("around = \"sun\"\nouter", "around = \"cloud\"\nouter");
    let file = parse(&text).expect("the test content reads");
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut world = World::new(1);
    let region = world.region_mut(RegionId::default());
    populate(&file, &catalog, region, GameTime::START).expect("a sound world");
    let trip = region
        .entities()
        .find_map(|entity| region.trip(entity.id))
        .expect("the boat is under way");
    trip.arrives.seconds()
}

#[test]
fn goes_round_in_a_mode_what_it_crosses_when_the_mode_does_not_multiply_the_risk() {
    assert!(arrives(2) > arrives(1));
}

// Whether a boat crossing a slight danger in cruise was struck by the end of the first day.
fn struck_in_cruise(danger_in_cruise: u8) -> bool {
    let text = WORLD
        .replace("rock = 2\ncrush = \"wreck\"\n", "")
        .replace("danger = 100", "danger = 1")
        .replace(
            "docking =",
            &format!("modes = [{{ speed = \"cruise\", danger = {danger_in_cruise} }}]\ndocking ="),
        )
        .replace(
            "properties = [\"speed\", \"bulk\"]",
            "properties = [\"speed\", \"bulk\", \"cruise\"]",
        )
        .replace("speed = { base = 1000 }", "speed = { base = 1000 }, cruise = { base = 2000 }")
        .replace(
            "[[profile_type]]\nname = \"any\"",
            "[[property]]\nname = \"cruise\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000000\nspeed = 1000000\n[[profile_type]]\nname = \"any\"",
        )
        .replace(
            "location = \"port\"",
            "location = \"port\"\ngoing = \"far\"\ncross = true\n[[entity]]\nname = \"far\"\nprofile = \"place\"\norbit = { around = \"sun\", distance = 1000000, angle = 180 }",
        );
    after_a_day(&text).0 > 0
}

#[test]
fn draws_the_danger_of_a_cruising_ship_as_the_mode_multiplies_it() {
    // A chance in a hundred, and a hundred times that in cruise.
    assert_eq!((struck_in_cruise(1), struck_in_cruise(100)), (false, true));
}

// The stages of a boat's trip past a field across its way, which it crosses in the ordinary
// way and not in cruise, at that cruise speed.
fn stages_past_a_field(cruise: u64) -> usize {
    stages(cruise, 500_000, "")
}

// The same with the field centred that far along the way, and that hole in it.
fn stages(cruise: u64, centred: u64, hole: &str) -> usize {
    let text = WORLD
        .replace("danger = 100", "danger = 2")
        .replace("outer = 10000000", "outer = 100000")
        .replace(
            "docking =",
            "accepted_risk = 10\nmodes = [{ speed = \"cruise\", danger = 10 }]\ndocking =",
        )
        .replace(
            "properties = [\"speed\", \"bulk\"]",
            "properties = [\"speed\", \"bulk\", \"cruise\"]",
        )
        .replace(
            "speed = { base = 1000 }",
            &format!("speed = {{ base = 1000 }}, cruise = {{ base = {cruise} }}"),
        )
        .replace(
            "[[profile_type]]\nname = \"any\"",
            "[[property]]\nname = \"cruise\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000000\nspeed = 1000000\n[[profile_type]]\nname = \"any\"",
        )
        .replace(
            "location = \"port\"",
            "location = \"port\"\ngoing = \"far\"\n[[entity]]\nname = \"far\"\nprofile = \"place\"\norbit = { around = \"sun\", distance = 1000000, angle = 180 }\n[[entity]]\nname = \"cloud\"\nprofile = \"place\"\norbit = { around = \"sun\", distance = CENTRED, angle = 180 }",
        )
        .replace("CENTRED", &centred.to_string())
        .replace("pace = 100", &format!("{hole}pace = 100"))
        .replace("around = \"sun\"\nouter", "around = \"cloud\"\nouter");
    let file = parse(&text).expect("the test content reads");
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut world = World::new(1);
    let region = world.region_mut(RegionId::default());
    populate(&file, &catalog, region, GameTime::START).expect("a sound world");
    let trip = region
        .entities()
        .find_map(|entity| region.trip(entity.id))
        .expect("the boat is under way");
    trip.stages.len()
}

#[test]
fn leaves_cruise_to_cross_a_field_when_that_is_the_quickest() {
    // Cruise hardly faster: across, out of it. Much faster: round, without leaving it.
    assert_eq!(
        (stages_past_a_field(1_100), stages_past_a_field(100_000)),
        (3, 1)
    );
}

#[test]
fn cruises_to_or_from_a_field_an_end_is_in() {
    // Out of cruise inside the field, in it on the other side: two stages each.
    assert_eq!((stages(1_100, 0, ""), stages(1_100, 1_000_000, "")), (2, 2));
}

#[test]
fn cruises_in_the_hole_of_a_belt() {
    // Cruise, across the near side, cruise in the hole, across the far side, cruise.
    assert_eq!(stages(1_100, 500_000, "inner = 60000\n"), 5);
}
