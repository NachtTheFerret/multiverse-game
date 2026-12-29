//! Facts are kept one by one for some years; older ones are only counted, unless their act is
//! one to keep or they are still the last cause of a value.

use crate::world::World;

// Someone who works every other day, in years of ten days.
fn works(rules: &str, more: &str) -> World {
    let scenario = format!(
        r#"
[[profile_type]]
name = "act"
properties = []

[[profile]]
name = "act"
type = "act"

[[profile]]
name = "work"
type = "act"
parent = "act"
trigger = "morning"
effects = ["toil"]
{more}
[[trigger]]
name = "morning"
when = [{{ property = "vigour", at_least = 40 }}]
wait_days = 2

[[effect]]
name = "toil"
actions = [{{ change = "piety", by = 1 }}]

[[entity]]
name = "ana"
profile = "person"
values = {{ vigour = 50 }}
"#
    );
    let rules = format!("resistance = 125\ndays_per_year = 10\n{rules}");
    let mut world = World::with_rules(&scenario, &[("resistance = 125", &rules)]);
    world.pass_days(100);
    world
}

fn facts_and_counted(world: &World) -> (u64, u64) {
    let facts = world.region.facts().count() as u64;
    (facts, world.region.totals().map(|total| total.times).sum())
}

#[test]
fn counts_the_old_facts_and_loses_none() {
    let (all, none) = facts_and_counted(&works("fact_years = 1000", ""));
    let (held, counted) = facts_and_counted(&works("fact_years = 2", ""));

    assert_eq!(none, 0);
    // Two years and the one under way, at five a year.
    assert!(held <= 16, "{held}");
    assert_eq!(held + counted, all);
}

#[test]
fn counts_them_by_act_place_and_year() {
    let world = works("fact_years = 2", "");

    let first = world.region.totals().next().expect("a total");

    assert_eq!((first.year, first.place_id), (1, None));
    assert!(first.times > 1, "{}", first.times);
}

#[test]
fn keeps_every_fact_of_an_act_to_keep() {
    let (held, counted) = facts_and_counted(&works("fact_years = 1", "kept = true"));

    assert_eq!(counted, 0);
    assert!(held > 40, "{held}");
}

#[test]
fn keeps_the_fact_that_last_caused_a_value() {
    // A vow is made once, then work goes on around it.
    let vow = r#"
[[tag]]
name = "sworn"

[[profile]]
name = "vow"
type = "act"
parent = "act"
trigger = "unsworn"
effects = ["swear"]

[[trigger]]
name = "unsworn"
when = [{ lacks = "sworn" }]
wait_days = 1

[[effect]]
name = "swear"
actions = [{ add_tag = "sworn" }, { change = "karma", by = 1 }]
"#;
    let world = works("fact_years = 1", vow);

    let vows = world
        .region
        .facts()
        .filter(|fact| fact.at.year(10) == 1)
        .count();

    assert_eq!(vows, 1);
}
