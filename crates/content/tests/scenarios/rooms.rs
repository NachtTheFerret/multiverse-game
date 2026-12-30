//! A ship is not a place: it holds places, and one is in one of them.

use content::compile::{IdBook, compile};
use content::galaxy::populate_world;
use content::world::populate;
use content::{ContentError, parse};
use sim::catalog::Catalog;
use sim::id::{Id, RegionId};
use sim::region::entity::Entity;
use sim::region::{Access, EntityError, Region};
use sim::time::GameTime;
use sim::world::{Gate, World};

const SHIPS: &str = r#"
[rules]
speed = "speed"
place = "place"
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

[[tag]]
name = "place"

[[profile_type]]
name = "any"
properties = ["speed"]
[[profile]]
name = "thing"
type = "any"
[[profile]]
name = "room"
type = "any"
parent = "thing"
tags = [{ tag = "place" }]
[[profile]]
name = "cargo"
type = "any"
parent = "thing"
rooms = [{ name = "cockpit", profile = "room" }, { name = "hold", profile = "room" }]
[[profile]]
name = "old cargo"
type = "any"
parent = "cargo"

[[entity]]
name = "dock"
profile = "room"
[[entity]]
name = "tug"
profile = "old cargo"
location = "dock"
[[entity]]
name = "captain"
profile = "thing"
location = "tug"
[[entity]]
name = "crate"
profile = "thing"
location = "tug / hold"
"#;

fn read(text: &str) -> (content::files::File, Catalog) {
    let file = parse(text).unwrap_or_else(|error| panic!("badly written: {error}"));
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    (file, catalog)
}

fn born(text: &str) -> Result<(Catalog, World), ContentError> {
    let (file, catalog) = read(text);
    let mut world = World::new(1);
    let region = world.region_mut(RegionId::default());
    populate(&file, &catalog, region, GameTime::default())?;
    Ok((catalog, world))
}

fn home(world: &World) -> &Region {
    world.region(RegionId::default()).expect("the first system")
}

fn find(region: &Region, name: &str) -> Id<Entity> {
    let mut all = region.all_entities();
    let found = all.find(|entity| entity.name.as_deref() == Some(name));
    found.expect("a named entity").id
}

fn whereabouts(region: &Region, name: &str) -> Option<Id<Entity>> {
    let entity = region.entity(find(region, name));
    entity.expect("known").located_in_id
}

#[test]
fn bears_the_rooms_of_a_model_and_puts_who_boards_in_the_first() {
    let (_, world) = born(SHIPS).expect("sound ships");
    let region = home(&world);

    let [tug, cockpit, hold] = ["tug", "tug / cockpit", "tug / hold"].map(|n| find(region, n));
    assert_eq!(whereabouts(region, "tug / cockpit"), Some(tug));
    assert_eq!(whereabouts(region, "captain"), Some(cockpit));
    assert_eq!(whereabouts(region, "crate"), Some(hold));
}

#[test]
fn puts_no_one_in_what_is_no_place_and_has_no_room() {
    let drone = SHIPS.replace("location = \"tug / hold\"", "location = \"captain\"");

    let refused = born(&drone).map(|_| ());

    let Err(ContentError::Entity { source, .. }) = refused else {
        panic!("{refused:?}");
    };
    assert!(matches!(source, EntityError::NotAPlace(_)));
}

#[test]
fn boards_the_first_room_at_the_end_of_a_trip() {
    let text = SHIPS.replace(
        "name = \"captain\"\nprofile = \"thing\"\nlocation = \"tug\"",
        "name = \"captain\"\nprofile = \"walker\"\nlocation = \"dock\"\ngoing = \"tug\"",
    );
    let walker = "[[profile]]\nname = \"walker\"\ntype = \"any\"\nparent = \"thing\"\nvalues = { speed = { base = 5 } }\n";
    let (catalog, mut world) = born(&format!("{text}{walker}")).expect("sound ships");

    world.pass_day(&catalog).expect("a sound world");

    let region = home(&world);
    let cockpit = find(region, "tug / cockpit");
    assert_eq!(whereabouts(region, "captain"), Some(cockpit));
}

#[test]
fn takes_for_a_room_only_a_place_that_holds_none() {
    for (from, to) in [
        ("profile = \"room\" }, {", "profile = \"thing\" }, {"),
        ("profile = \"room\" }, {", "profile = \"cargo\" }, {"),
    ] {
        let file = parse(&SHIPS.replace(from, to)).expect("well written");

        let refused = compile(&file, &mut IdBook::default());

        assert!(refused.is_err(), "{to}");
    }
}

#[test]
fn does_not_set_out_for_what_has_no_room_nor_for_a_shut_one() {
    let walker = "[[profile]]\nname = \"walker\"\ntype = \"any\"\nparent = \"thing\"\nvalues = { speed = { base = 5 } }\n[[entity]]\nname = \"mate\"\nprofile = \"walker\"\nlocation = \"dock\"\n[[entity]]\nname = \"drone\"\nprofile = \"thing\"\nlocation = \"dock\"\n";
    let (catalog, mut world) = born(&format!("{SHIPS}{walker}")).expect("sound ships");
    let region = world.region_mut(RegionId::default());
    let [mate, drone, tug, cockpit] =
        ["mate", "drone", "tug", "tug / cockpit"].map(|name| find(region, name));
    let now = GameTime::default();

    let refused = region.set_out(&catalog, mate, drone, now);
    assert_eq!(refused, Err(EntityError::NotAPlace(drone)));
    region
        .set_access(cockpit, Some(Access::Closed))
        .expect("a known room");
    let shut = region.set_out(&catalog, mate, tug, now);
    assert_eq!(shut, Err(EntityError::Shut(cockpit)));
}

#[test]
fn refuses_two_rooms_of_one_name_and_an_entity_named_like_a_room() {
    let twice = SHIPS.replace("name = \"hold\", profile", "name = \"cockpit\", profile");
    let file = parse(&twice).expect("well written");
    assert!(compile(&file, &mut IdBook::default()).is_err());

    let taken = SHIPS.replace("name = \"captain\"", "name = \"tug / cockpit\"");
    let refused = born(&taken).map(|_| ());
    assert!(
        matches!(refused, Err(ContentError::RoomName(_))),
        "{refused:?}"
    );
}

#[test]
fn takes_into_its_first_room_who_crosses_to_a_ship() {
    let galaxy = "[[system]]\nname = \"Sol\"\n[[system]]\nname = \"Vega\"\n\
        [[entity]]\nname = \"queen\"\nprofile = \"cargo\"\nsystem = \"Vega\"\n\
        [[entity]]\nname = \"mate\"\nprofile = \"thing\"\nlocation = \"dock\"\n\
        [[passage]]\nbetween = [\"dock\", \"queen\"]\nseconds = 60\n";
    let (file, catalog) = read(&format!("{SHIPS}{galaxy}"));
    let mut world = World::new(1);
    populate_world(&file, &catalog, &mut world).expect("a sound galaxy");
    let vega = RegionId::new(1).expect("a small region");
    let far = world.region(vega).expect("the second system");
    let gate = Gate {
        region: vega,
        place: find(far, "queen"),
    };
    let mate = find(home(&world), "mate");

    world
        .send(&catalog, RegionId::default(), mate, gate)
        .expect("an open passage");
    world.pass_day(&catalog).expect("a sound world");

    let far = world.region(vega).expect("the second system");
    let cockpit = find(far, "queen / cockpit");
    let arrived = far.entity(mate).expect("arrived").located_in_id;
    assert_eq!(arrived, Some(cockpit));
}

#[test]
fn does_not_set_out_for_a_place_too_small_for_it() {
    let text = SHIPS.replace(
        "place = \"place\"",
        "place = \"place\"\ndocking = { size = \"speed\", largest = \"speed\" }",
    ) + "[[profile]]\nname = \"walker\"\ntype = \"any\"\nparent = \"thing\"\nvalues = { speed = { base = 5 } }\n\
           [[profile]]\nname = \"pad\"\ntype = \"any\"\nparent = \"room\"\nvalues = { speed = { base = 4 } }\n\
           [[entity]]\nname = \"mate\"\nprofile = \"walker\"\nlocation = \"dock\"\n\
           [[entity]]\nname = \"small\"\nprofile = \"pad\"\n\
           [[entity]]\nname = \"large\"\nprofile = \"room\"\n";
    let (catalog, mut world) = born(&text).expect("sound ships");
    let region = world.region_mut(RegionId::default());
    let [mate, small, large] = ["mate", "small", "large"].map(|name| find(region, name));
    let now = GameTime::default();

    let refused = region.set_out(&catalog, mate, small, now);

    assert_eq!(refused, Err(EntityError::WrongSize(mate)));
    region
        .set_out(&catalog, mate, large, now)
        .expect("it takes any");
}

#[test]
fn reads_the_limit_of_a_station_that_is_entered_by_a_room() {
    let text = SHIPS.replace(
        "place = \"place\"",
        "place = \"place\"\ndocking = { size = \"speed\", largest = \"speed\" }",
    ) + "[[profile]]\nname = \"walker\"\ntype = \"any\"\nparent = \"thing\"\nvalues = { speed = { base = 5 } }\n\
           [[profile]]\nname = \"station\"\ntype = \"any\"\nparent = \"thing\"\nvalues = { speed = { base = 4 } }\n\
           rooms = [{ name = \"bay\", profile = \"room\" }]\n\
           [[entity]]\nname = \"mate\"\nprofile = \"walker\"\nlocation = \"dock\"\n\
           [[entity]]\nname = \"post\"\nprofile = \"station\"\n";
    let (catalog, mut world) = born(&text).expect("sound ships");
    let region = world.region_mut(RegionId::default());
    let [mate, post] = ["mate", "post"].map(|name| find(region, name));

    let refused = region.set_out(&catalog, mate, post, GameTime::default());

    assert_eq!(refused, Err(EntityError::WrongSize(mate)));
}

#[test]
fn turns_back_from_a_shut_door_to_a_place_it_would_not_set_out_for() {
    let text = SHIPS.replace(
        "place = \"place\"",
        "place = \"place\"\ndocking = { size = \"speed\", largest = \"speed\" }",
    ) + "[[profile]]\nname = \"walker\"\ntype = \"any\"\nparent = \"thing\"\nvalues = { speed = { base = 5 } }\n\
           [[profile]]\nname = \"pad\"\ntype = \"any\"\nparent = \"room\"\nvalues = { speed = { base = 4 } }\n\
           [[entity]]\nname = \"small\"\nprofile = \"pad\"\n\
           [[entity]]\nname = \"mate\"\nprofile = \"walker\"\nlocation = \"small\"\n\
           [[entity]]\nname = \"large\"\nprofile = \"room\"\n";
    let (catalog, mut world) = born(&text).expect("sound ships");
    let region = world.region_mut(RegionId::default());
    let [mate, small, large] = ["mate", "small", "large"].map(|name| find(region, name));
    let now = GameTime::default();
    let there = region
        .set_out(&catalog, mate, large, now)
        .expect("it takes any");
    region
        .set_access(large, Some(Access::Closed))
        .expect("a known place");

    let back = region.set_out(&catalog, mate, small, there.after(1));

    assert!(back.is_ok(), "{back:?}");
}
