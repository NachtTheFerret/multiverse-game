//! What the approved change of settings promises to a world that already lives: a value at rest
//! follows at once, a tightened limit brings it in, what runs keeps its end, the past stays.

use crate::world::World;

// A character of a profile whose values the scenario changes.
fn one_of(values: &str) -> String {
    format!(
        "[[profile]]\nname = \"changed\"\ntype = \"character\"\nparent = \"person\"\n\
         values = {values}\n[[entity]]\nname = \"ana\"\nprofile = \"changed\"\n"
    )
}

fn take(world: &mut World, scenario: &str) {
    world.catalog = World::new(scenario).catalog;
}

#[test]
fn moves_a_value_at_rest_as_soon_as_its_profile_says_otherwise() {
    let mut world = World::new(&one_of("{ piety = { base = 60 } }"));
    world.pass_days(10);

    take(&mut world, &one_of("{ piety = { base = 20 } }"));

    assert_eq!(world.read("ana", "piety"), "20");
}

#[test]
fn moves_a_value_that_came_back_to_rest_as_soon_as_its_profile_says_otherwise() {
    let calm = |piety: u32| {
        format!(
            "{}[[effect]]\nname = \"sermon\"\ndays = 3\nadd = {{ piety = 10 }}\n",
            one_of(&format!("{{ piety = {{ base = {piety} }} }}"))
        )
    };
    let mut world = World::new(&calm(60));
    world.put("ana", "sermon");
    world.pass_days(2);
    // It did move, so there is something to come back from.
    assert!(world.number("ana", "piety") > 60.0);
    world.pass_days(30);
    assert_eq!(world.read("ana", "piety"), "60");

    take(&mut world, &calm(20));

    assert_eq!(world.read("ana", "piety"), "20");
}

#[test]
fn brings_a_value_inside_a_limit_that_was_tightened() {
    let own = format!(
        "{}values = {{ vigour = 50 }}\n",
        one_of("{ vigour = { base = 20 } }")
    );
    let mut world = World::new(&own);
    assert_eq!(world.read("ana", "vigour"), "50");

    take(&mut world, &one_of("{ vigour = { base = 20, max = 30 } }"));

    assert_eq!(world.read("ana", "vigour"), "30");
}

#[test]
fn keeps_the_end_of_a_running_effect_and_gives_it_its_new_strength() {
    let tonic = |days: u32, add: u32| {
        format!(
            "{}[[effect]]\nname = \"tonic\"\ndays = {days}\nadd = {{ vigour = {add} }}\n",
            one_of("{}")
        )
    };
    let mut world = World::new(&tonic(5, 5));
    world.put("ana", "tonic");
    world.pass_days(2);

    take(&mut world, &tonic(20, 7));

    assert_eq!(world.read("ana", "vigour"), "17");
    // Put for five days: still on the fourth, gone on the fifth.
    world.pass_days(2);
    assert_eq!(world.read("ana", "vigour"), "17");
    world.pass_a_day();
    assert_eq!(world.read("ana", "vigour"), "10");
}

#[test]
fn leaves_the_past_facts_as_they_were_written() {
    let temper = |wait: u32| {
        format!(
            "{}[[profile]]\nname = \"outburst\"\ntype = \"character\"\nparent = \"person\"\ntrigger = \"always\"\n\
             effects = [\"venting\"]\n[[trigger]]\nname = \"always\"\n\
             when = [{{ property = \"piety\", at_least = 0 }}]\nwait_days = {wait}\n\
             [[effect]]\nname = \"venting\"\nactions = [{{ change = \"anger\", by = -1 }}]\n",
            one_of("{}")
        )
    };
    let mut world = World::new(&temper(3));
    world.pass_days(9);
    let past: Vec<_> = world.region.facts().cloned().collect();
    assert!(!past.is_empty());

    take(&mut world, &temper(30));
    world.pass_days(9);

    let now: Vec<_> = world.region.facts().cloned().collect();
    assert_eq!(now[..past.len()], past[..]);
    // The wait already running ends as set; the new one holds from there.
    assert_eq!(now.len(), past.len() + 1, "{past:?} then {now:?}");
}
