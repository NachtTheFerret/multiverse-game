//! Step 2: what people do when a value crosses a line, and what follows from it.

use content::compile::{IdBook, compile};
use content::parse;
use content::world::populate;
use sim::catalog::Catalog;
use sim::id::RegionId;
use sim::region::Region;
use sim::region::entity::Fact;
use sim::time::{GameTime, SECONDS_PER_DAY};

use crate::world::World;

// A district with two people in it, and the roots that acts need.
const SQUARE: &str = r#"
[[profile_type]]
name = "act"
properties = []
[[profile]]
name = "act"
type = "act"

[[entity]]
name = "district"
profile = "place"

[[entity]]
name = "ana"
profile = "person"
location = "district"
values = { anger = 80 }

[[entity]]
name = "bo"
profile = "person"
location = "district"
"#;

// An act of anyone as angry as `at_least`, at most once in `wait` days.
fn act(name: &str, condition: &str, wait: u32, actions: &str) -> String {
    format!(
        "[[profile]]\nname = \"{name}\"\ntype = \"act\"\nparent = \"act\"\ntrigger = \"{name}\"\n\
         effects = [\"{name}\"]\n[[trigger]]\nname = \"{name}\"\nwhen = [{condition}]\n\
         wait_days = {wait}\n[[effect]]\nname = \"{name}\"\nactions = [{actions}]\n"
    )
}

const FURIOUS: &str = "{ property = \"anger\", at_least = 70 }";

fn days(world: &World) -> Vec<u64> {
    let facts = world.region.facts();
    facts
        .map(|fact| fact.at.seconds() / SECONDS_PER_DAY)
        .collect()
}

fn facts(world: &World) -> Vec<Fact> {
    world.region.facts().copied().collect()
}

#[test]
fn does_it_the_day_after_and_waits_before_doing_it_again() {
    let shout = act("shout", FURIOUS, 7, "{ add_tag = \"wolf\" }");
    let mut world = World::new(&format!("{SQUARE}{shout}"));

    world.pass_days(20);

    // Seen on day 1, done on day 2, then a week between two.
    assert_eq!(days(&world), [2, 9, 16]);
}

#[test]
fn keeps_which_act_drove_the_next_one() {
    let strikes = act(
        "strikes",
        FURIOUS,
        100,
        "{ on = \"present\", change = \"anger\", by = 75, lasting = true }",
    );
    let fights_back = act(
        "fights back",
        &format!("{FURIOUS}, {{ lacks = \"wolf\" }}"),
        100,
        "{ add_tag = \"wolf\" }",
    );
    let mut world = World::new(&format!("{SQUARE}{strikes}{fights_back}"));

    world.pass_days(10);

    let all = facts(&world);
    let first = all
        .iter()
        .find(|f| f.actor_id == world.id("ana") && f.cause_id.is_none());
    let first = first.expect("the first blow").id;
    let answers = all.iter().filter(|f| f.actor_id == world.id("bo"));
    assert!(answers.clone().count() > 0);
    assert!(answers.into_iter().all(|f| f.cause_id == Some(first)));
}

#[test]
fn keeps_both_of_two_acts_that_undo_each_other_the_same_day() {
    let burns = act(
        "burns",
        FURIOUS,
        100,
        "{ on = \"place\", change = \"anger\", by = 30, lasting = true }",
    );
    let soothes = act(
        "soothes",
        FURIOUS,
        100,
        "{ on = \"place\", change = \"anger\", by = -20, lasting = true }",
    );
    let mut world = World::new(&format!("{SQUARE}{burns}{soothes}"));

    world.pass_days(2);

    assert_eq!(days(&world), [2, 2]);
    assert_eq!(world.read("district", "anger"), "10");
}

#[test]
fn bites_at_thirty_percent_and_remembers_who_did() {
    let bite = act(
        "bite",
        FURIOUS,
        100,
        "{ on = \"present\", with_tag = \"alive\", add_profile = \"thirst\", degree = 30 }",
    );
    let thirst = "[[profile]]\nname = \"thirst\"\ntype = \"character\"\nparent = \"person\"\n\
                  effects = [\"strength\"]\n[[effect]]\nname = \"strength\"\nadd = { vigour = 10 }\n";
    let mut world = World::new(&format!("{SQUARE}{bite}{thirst}"));

    world.pass_days(2);

    assert_eq!(world.read("bo", "vigour"), "13");
    let added = world.region.added_profiles(world.id("bo")).next();
    assert_eq!(added.expect("bitten").1.origin_id, Some(world.id("ana")));
}

// The value of "vigour" and the days of the facts, after a rite of these deeds.
fn rite(deeds: &str) -> (String, Vec<u64>) {
    let rite = act("rite", FURIOUS, 100, deeds);
    let mut world = World::new(&format!("{SQUARE}{rite}"));
    world.pass_days(2);
    (world.read("ana", "vigour"), days(&world))
}

#[test]
fn does_all_of_an_effect_or_none_of_it_and_keeps_the_fact() {
    let strength = "{ change = \"vigour\", by = 5 }";
    assert_eq!(rite(strength), ("15".into(), vec![2]));

    // A district has no karma: the second deed cannot be done, so neither is the first.
    let impossible = format!("{strength}, {{ on = \"place\", change = \"karma\", by = 5 }}");

    assert_eq!(rite(&impossible), ("10".into(), vec![2]));
}

#[test]
fn holds_its_bounds_when_a_whole_district_riots() {
    let riot = act(
        "riot",
        FURIOUS,
        5,
        "{ on = \"present\", change = \"anger\", by = 100, lasting = true }, { on = \"actor\", change = \"karma\", by = -100, lasting = true }",
    );
    let mut crowd = String::new();
    for number in 0..30 {
        crowd += &format!(
            "[[entity]]\nname = \"rioter {number}\"\nprofile = \"person\"\nlocation = \"district\"\n"
        );
    }
    let mut world = World::new(&format!("{SQUARE}{crowd}{riot}"));

    world.pass_days(30);

    for who in ["ana", "bo", "rioter 0", "rioter 29"] {
        assert_eq!(world.read(who, "anger"), "100");
        assert_eq!(world.read(who, "karma"), "-100");
    }
    // Ana alone on day 2; the 31 others answer the next day.
    assert_eq!(days(&world).iter().filter(|&&day| day == 2).count(), 1);
    assert_eq!(days(&world).iter().filter(|&&day| day == 3).count(), 31);
}

// The facts of thirty days of an act that happens three days in ten.
fn drawn(seed: u64) -> Vec<(u64, u64)> {
    let brawl = act("brawl", FURIOUS, 1, "{ add_tag = \"wolf\" }")
        .replace("wait_days = 1", "wait_days = 1\nchance = 30");
    let text = format!("{}{SQUARE}{brawl}", World::rows());
    let file = parse(&text).expect("well written");
    let catalog: Catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
    for day in 1..=30 {
        let now = GameTime::from_seconds(day * SECONDS_PER_DAY);
        region.beat(&catalog, now, seed).expect("a sound region");
    }
    region
        .facts()
        .map(|fact| (fact.at.seconds(), fact.actor_id.bits()))
        .collect()
}

#[test]
fn draws_the_same_luck_again_from_the_same_seed() {
    let first = drawn(1);

    assert_eq!(first, drawn(1));
    assert_ne!(first, drawn(2));
    assert!(!first.is_empty() && first.len() < 15);
}
