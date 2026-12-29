//! Step 1: who gives a value, what an entity is, what it has.

use sim::region::EntityError;

use crate::world::World;

const VILLAGE: &str = r#"
[[entity]]
name = "town"
profile = "town"

[[entity]]
name = "district"
profile = "place"
home = "town"

[[entity]]
name = "ana"
profile = "person"
home = "district"

[[entity]]
name = "elf"
profile = "devout elf"
home = "district"

[[entity]]
name = "ship"
profile = "ship"
location = "district"
"#;

#[test]
fn takes_the_value_of_the_nearest_place_that_has_one() {
    let world = World::new(VILLAGE);
    assert_eq!(world.read("ana", "piety"), "40");

    let text = VILLAGE.replace(
        "home = \"town\"",
        "home = \"town\"\nvalues = { piety = -30 }",
    );
    assert_eq!(World::new(&text).read("ana", "piety"), "-30");

    let text = text.replace(
        "home = \"district\"",
        "home = \"district\"\nvalues = { piety = 10 }",
    );
    assert_eq!(World::new(&text).read("ana", "piety"), "10");
}

#[test]
fn keeps_what_one_is_born_with_over_the_town() {
    assert_eq!(World::new(VILLAGE).read("elf", "piety"), "60");
}

#[test]
fn gives_a_ship_no_mood() {
    let world = World::new(VILLAGE);

    let refused = world.try_read("ship", "anger");

    assert!(matches!(refused, Err(EntityError::NotItsProperty(_))));
}

#[test]
fn stops_healing_the_one_who_became_a_vampire() {
    let mut world = World::new(VILLAGE);
    world.put("ana", "healing");
    assert_eq!(world.read("ana", "vigour"), "13");

    world.gain("ana", "vampire").expect("accepted");

    assert_eq!(world.tags("ana"), ["vampire"]);
    // No longer alive: the healing is lost, the blood of the night is gained.
    assert_eq!(world.read("ana", "vigour"), "15");
}

#[test]
#[ignore = "not built: a profile is refused on another type than the birth one"]
fn lays_the_same_curse_on_a_person_and_on_a_ship() {
    let mut world = World::new(VILLAGE);

    assert_eq!(world.gain("ana", "werewolf"), Ok(()));
    assert_eq!(world.gain("ship", "werewolf"), Ok(()));
}

#[test]
#[ignore = "not built: two profiles of one family do not exclude each other"]
fn keeps_one_curse_of_a_family_at_a_time() {
    let mut world = World::new(VILLAGE);

    world.gain("ana", "vampire").expect("accepted");
    world.gain("ana", "werewolf").expect("accepted");

    assert_eq!(world.tags("ana"), ["alive", "wolf"]);
}
