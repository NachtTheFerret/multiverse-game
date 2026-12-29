//! A push that goes on wears out or gets worse, as the owner decided on 2026-12-29: each on its
//! own link, a small share stays, a push of the same theme wakes it a little, and how long it
//! takes depends on the person.

use sim::id::RegionId;
use sim::photo;
use sim::time::{GameTime, SECONDS_PER_DAY};

use super::world::World;

// A garrison one gets used to, and one who lives next to it.
const GARRISON: &str = r#"
[[link]]
name = "garrison"
from = "militarism"
to = "anger"
coefficient = 20
scope = "contents"
days = 60
lasting = 40
recover_days = 180
theme = "war"

[[entity]]
name = "district"
profile = "place"
values = { militarism = 50 }

[[entity]]
name = "quiet district"
profile = "place"

[[entity]]
name = "ana"
profile = "person"
home = "district"
"#;

#[test]
fn gets_used_to_a_garrison_without_ever_forgetting_it_is_there() {
    let mut world = World::new(GARRISON);
    world.pass_days(20);
    let early = world.number("ana", "anger");

    world.pass_days(700);

    // 40 points pushed, 40 % of them left once used to it.
    assert!(early > 18.0, "{early}");
    assert_eq!(world.read("ana", "anger"), "16");
}

#[test]
fn feels_a_garrison_again_in_full_only_after_a_long_absence() {
    let after_away_for = |days| {
        let mut world = World::new(GARRISON);
        world.pass_days(700);
        world.move_home("ana", "quiet district");
        world.pass_days(days);
        world.move_home("ana", "district");
        world.pass_days(15);
        world.number("ana", "anger")
    };

    let (soon, late) = (after_away_for(30), after_away_for(900));

    assert!(late > soon + 4.0, "soon {soon}, late {late}");
}

#[test]
fn grows_angrier_at_a_wrong_that_goes_on() {
    let wrong = GARRISON.replace("coefficient = 20", "coefficient = 5");
    let mut world = World::new(&wrong.replace("lasting = 40", "lasting = 250\nworsens = \"up\""));
    world.pass_days(10);
    let early = world.number("ana", "anger");

    world.pass_days(700);

    assert!(early < 16.0, "{early}");
    assert_eq!(world.read("ana", "anger"), "25");
}

#[test]
fn wakes_an_old_garrison_a_little_when_the_war_comes() {
    let war = "[[link]]\nname = \"war\"\nfrom = \"horror\"\nto = \"anger\"\ncoefficient = 15\n\
               scope = \"contents\"\ndays = 60\ntheme = \"war\"\n\
               [[effect]]\nname = \"dread\"\ndays = 900\nadd = { horror = 80 }\n";
    let angry_after_the_war_starts = |war: &str| {
        let mut world = World::new(&format!("{war}{GARRISON}"));
        world.pass_days(700);
        world.put("district", "dread");
        world.pass_days(40);
        world.number("ana", "anger")
    };

    let woken = angry_after_the_war_starts(war);
    let alone = angry_after_the_war_starts(&war.replace("theme = \"war\"", "theme = \"food\""));

    assert!(woken > alone, "woken {woken}, alone {alone}");
}

#[test]
fn gets_used_to_it_sooner_with_more_of_what_the_link_names() {
    let paced = GARRISON.replace(
        "lasting = 40",
        "lasting = 40\ndays_property = \"taste\"\ndays_with = \"shorter\"",
    );
    let anger_of_one_with = |taste: i32| {
        let text = paced.replace(
            "home = \"district\"",
            &format!("home = \"district\"\nvalues = {{ taste = {taste} }}"),
        );
        let mut world = World::new(&text);
        world.pass_days(60);
        world.number("ana", "anger")
    };

    let (strong, weak) = (anger_of_one_with(80), anger_of_one_with(-80));

    assert!(strong < weak - 5.0, "strong {strong}, weak {weak}");
}

#[test]
fn keeps_what_one_is_used_to_across_a_save() {
    let small = World::new(GARRISON);
    let mut world = sim::world::World::new(1);
    let region = world.region_mut(RegionId::default());
    *region = small.region;
    for day in 1..=100 {
        let now = GameTime::from_seconds(day * SECONDS_PER_DAY);
        region.beat(&small.catalog, now, 1).expect("a sound region");
    }

    let loaded = photo::load(&photo::take(&world)).expect("a world");

    let next = |world: &sim::world::World| {
        let mut region = world.regions().next().expect("one region").clone();
        let now = GameTime::from_seconds(101 * SECONDS_PER_DAY);
        region.beat(&small.catalog, now, 1).expect("a sound region");
        photo::take_region(&region)
    };
    assert_eq!(next(&loaded), next(&world));
}

#[test]
fn does_not_let_calm_feed_itself_when_only_anger_gets_worse() {
    // A push that soothes, on a link that only worsens what angers.
    let soothing = |worsens: &str| {
        let calm = GARRISON
            .replace("coefficient = 20", "coefficient = -5")
            .replace(
                "lasting = 40",
                &format!("lasting = 250\nworsens = \"{worsens}\""),
            );
        let mut world = World::new(&calm);
        world.pass_days(700);
        world.read("ana", "anger")
    };

    assert_eq!([soothing("up"), soothing("down")], ["-10", "-25"]);
}

#[test]
fn wears_out_a_push_of_either_way_whatever_way_gets_worse() {
    let soothing = |more: &str| {
        let calm = GARRISON
            .replace("coefficient = 20", "coefficient = -20")
            .replace("lasting = 40", &format!("lasting = 40\n{more}"));
        let mut world = World::new(&calm);
        world.pass_days(700);
        world.read("ana", "anger")
    };

    assert_eq!(soothing("worsens = \"up\""), soothing(""));
}
