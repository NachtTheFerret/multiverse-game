//! A group feels what a person feels: its parts each take their way, and it weighs as many as
//! it has members.

use sim::region::ALL_MEMBERS;
use sim::region::Part;

use crate::world::World;

fn person(name: &str, rows: &str) -> String {
    format!(
        "[[entity]]\nname = \"{name}\"\nprofile = \"person\"\nhome = \"district\"\n\
         location = \"district\"\n{rows}\n"
    )
}

fn district(militarism: i64) -> String {
    format!(
        "[[entity]]\nname = \"district\"\nprofile = \"place\"\nvalues = {{ militarism = {militarism} }}\n"
    )
}

fn link(name: &str, from: &str, scope: &str, more: &str) -> String {
    format!(
        "[[link]]\nname = \"{name}\"\nfrom = \"{from}\"\nto = \"anger\"\ncoefficient = 20\n\
         scope = \"{scope}\"\n{more}\n"
    )
}

// The count and value of each part of the anger of an entity, in points.
fn parts(world: &World, name: &str) -> Vec<(u32, f64)> {
    let anger = world.catalog.properties().find(|p| p.name == "anger");
    let anger = anger.expect("anger").id;
    let in_points = |(_, part): (i8, Part)| (part.count, part.value.thousandths() as f64 / 1_000.0);
    let found = world.region.parts(world.id(name), anger);
    found.map(in_points).collect()
}

#[test]
fn lets_a_group_of_one_live_as_that_person_would() {
    let rows = |group: &str| {
        [
            district(70),
            person("witness", "values = { anger = 30 }"),
            person("watched", &format!("values = {{ piety = 30 }}\n{group}")),
            link("heat", "militarism", "contents", "days = 20\nlasting = 40"),
            link("calm", "piety", "self", ""),
            link("caught", "anger", "contacts", ""),
        ]
        .concat()
    };
    let mut alone = World::new(&rows(""));
    let mut group = World::new(&rows("headcount = 1"));

    for day in 1..=60 {
        alone.pass_a_day();
        group.pass_a_day();
        for name in ["watched", "witness"] {
            let (one, many) = (alone.read(name, "anger"), group.read(name, "anger"));
            assert_eq!(one, many, "{name}, day {day}");
        }
    }
    assert!(alone.number("watched", "anger") > 20.0);
}

#[test]
fn moves_each_part_towards_its_own_rest_and_keeps_every_member() {
    let rows = [
        district(70),
        person(
            "crowd",
            "headcount = 100\nspread = { anger = { \"-2\" = 10, \"2\" = 30 } }",
        ),
        link("heat", "militarism", "contents", ""),
    ]
    .concat();
    let mut world = World::new(&rows);

    world.pass_days(1_000);

    // The district pushes 40: each part ends 40 above where it rests.
    assert_eq!(
        parts(&world, "crowd"),
        [(10, -18.0), (60, 40.0), (30, 98.0)]
    );
    assert_eq!(world.read("crowd", "anger"), "51.6");
}

#[test]
fn weighs_each_neighbour_as_many_times_as_it_has_members() {
    let pushed_by = |members: &str| {
        let rows = [
            district(0),
            person("crowd", &format!("values = {{ anger = 60 }}\n{members}")),
            person("calm", ""),
            person("watched", ""),
            link("caught", "anger", "contacts", ""),
        ]
        .concat();
        let world = World::new(&rows);
        world.pushes_on("watched", "anger")[0].1.clone()
    };

    // One angry and one calm average one level; ninety-nine angry and one calm almost two.
    assert_eq!(pushed_by(""), "20");
    assert_eq!(pushed_by("headcount = 99"), "39.6");
}

#[test]
fn counts_the_other_members_of_a_group_among_its_neighbours() {
    let rows = [
        district(0),
        person("crowd", "headcount = 100\nvalues = { anger = 60 }"),
        link("caught", "anger", "contacts", ""),
    ]
    .concat();
    let world = World::new(&rows);

    assert_eq!(world.pushes_on("crowd", "anger")[0].1, "40");
    assert_eq!(world.sources_of("crowd", "anger", "caught"), ["crowd"]);
}

#[test]
fn still_feels_those_at_the_far_ends_of_a_group() {
    let rows = [
        district(0),
        person(
            "crowd",
            "headcount = 100\nspread = { anger = { \"2\" = 20 } }",
        ),
        person("watched", ""),
        link("caught", "anger", "contacts", ""),
    ]
    .concat();
    let world = World::new(&rows);

    // On average 11.6, which is no level at all; but one in five is two levels up.
    assert_eq!(world.read("crowd", "anger"), "11.6");
    assert_eq!(world.pushes_on("watched", "anger")[0].1, "8");
}

#[test]
fn reacts_as_its_members_do_on_average() {
    let rows = [
        district(70),
        person(
            "crowd",
            "headcount = 100\nvalues = { piety = 30 }\nspread = { piety = { \"2\" = 25 } }",
        ),
        link("heat", "militarism", "contents", "sensitivity = \"piety\""),
    ]
    .concat();
    let world = World::new(&rows);

    // Three in four react half as much, one in four half as much again: 30, where the average
    // piety alone, 44.5, would give 20.
    assert_eq!(world.pushes_on("crowd", "anger")[0].1, "30");
}

#[test]
fn lets_a_group_push_those_of_the_groups_inside_it() {
    let rows = [
        district(0),
        person("faith", "headcount = 100\nvalues = { piety = 60 }"),
        person(
            "novices",
            "headcount = 10\nparent = \"faith\"\nvalues = { piety = 0 }",
        ),
        link("preached", "piety", "contents", ""),
    ]
    .concat();
    let world = World::new(&rows);

    assert_eq!(world.sources_of("novices", "anger", "preached"), ["faith"]);
}

// A crowd of 2 000 with these rows of its own, and an outburst that calms those who have it.
fn riot(crowd: &str, when: &str, wait: u32) -> World {
    acting(crowd, when, wait, "{ change = \"anger\", by = -50 }")
}

// The same crowd past 40 of anger, doing something else.
fn riot_with(crowd: &str, actions: &str) -> World {
    let when = "{ property = \"anger\", at_least = 40 }";
    acting(crowd, when, 1, actions)
}

fn acting(crowd: &str, when: &str, wait: u32, actions: &str) -> World {
    let rows = [
        district(0),
        person("crowd", &format!("headcount = 2000\n{crowd}")),
        format!(
            "[[profile_type]]\nname = \"act\"\nproperties = []\n[[profile]]\nname = \"act\"\ntype = \"act\"\n\
             [[effect]]\nname = \"spent\"\nactions = [{actions}]\n\
             [[profile]]\nname = \"outburst\"\ntype = \"act\"\nparent = \"act\"\ntrigger = \"brim\"\neffects = [\"spent\"]\n\
             [[trigger]]\nname = \"brim\"\nwhen = [{when}]\nwait_days = {wait}\n"
        ),
    ]
    .concat();
    World::new(&rows)
}

fn turnouts(world: &World) -> Vec<u32> {
    let facts = world.region.facts();
    facts.filter_map(|fact| fact.members).collect()
}

fn members_who_did(world: &World) -> u32 {
    turnouts(world).iter().sum()
}

const ANGRY: &str = "spread = { anger = { \"-2\" = 100, \"2\" = 150 } }";

#[test]
fn has_the_members_past_a_threshold_act_and_only_them_feel_it() {
    let mut world = riot(ANGRY, "{ property = \"anger\", at_least = 40 }", 1);

    world.pass_days(2);

    assert_eq!(turnouts(&world), [150]);
    // Those who did it lose 50 and start back: the others did not move from their rest.
    let parts = parts(&world, "crowd");
    assert_eq!(parts[0], (100, -58.0));
    assert_eq!(parts[1], (1_750, 0.0));
    assert_eq!(parts[2].0, 150);
    assert!(parts[2].1 < 12.0, "{parts:?}");
}

#[test]
fn asks_the_least_share_the_condition_names() {
    for (share, expected) in [(7, vec![150]), (8, vec![])] {
        let when = format!("{{ property = \"anger\", at_least = 40, share = {share} }}");
        let mut world = riot(ANGRY, &when, 1);

        world.pass_days(2);

        assert_eq!(turnouts(&world), expected, "{share} %");
    }
}

#[test]
fn puts_what_an_act_gives_on_those_who_did_it_until_it_ends() {
    let rows = "{ put_effect = \"shaken\" }]\n[[effect]]\nname = \"shaken\"\ndays = 20\nadd = { anger = -20 }\n#";
    let mut world = riot_with(ANGRY, rows);
    let crowd = world.id("crowd");

    world.pass_days(2);

    // 150 of the 2 000 did it, and only they have it.
    let on = world
        .region
        .effects(&world.catalog, crowd)
        .expect("a group");
    let held: Vec<_> = on.iter().map(|active| active.held).collect();
    assert_eq!(held, [75_000]);
    // Those who did it read under the threshold: nobody does it again while it lasts.
    world.pass_days(10);
    assert_eq!(turnouts(&world), [150]);
}

const ONE_PERCENT: &str = "{ property = \"anger\", risk_from = -100, risk_to = -99, percent = 1 }";

#[test]
fn never_has_more_of_a_group_hold_an_effect_than_there_are() {
    let rows = "{ put_effect = \"shaken\" }]\n[[effect]]\nname = \"shaken\"\ndays = 100\nadd = { anger = -1 }\n#";
    let when = "{ property = \"anger\", risk_from = 0, risk_to = 1, percent = 40 }";
    let mut world = acting(ANGRY, when, 1, rows);
    let crowd = world.id("crowd");

    for _ in 0..30 {
        world.pass_days(10);
        let on = world
            .region
            .effects(&world.catalog, crowd)
            .expect("a group");
        assert!(on.iter().all(|active| active.held <= ALL_MEMBERS), "{on:?}");
        assert_eq!(
            parts(&world, "crowd").iter().map(|p| p.0).sum::<u32>(),
            2_000
        );
    }
}

#[test]
fn has_a_few_of_a_group_act_each_day_as_often_as_people_alone_would() {
    // 1 % a day and ten days between two: once in 109 days each, 18.35 of 2 000 a day.
    let mut world = riot("", ONE_PERCENT, 10);

    world.pass_days(2);
    let first = members_who_did(&world);
    world.pass_days(100);

    assert!((18..=19).contains(&first), "{first}");
    let done = members_who_did(&world);
    assert!((1_840..=1_870).contains(&done), "{done}");
}

#[test]
fn tells_what_a_group_does_in_one_fact_for_each_stretch_of_days() {
    let mut world = riot("", ONE_PERCENT, 10);

    world.pass_days(90);

    // Days 1 to 29, 30 to 59, 60 to 89, and the one of day 90.
    let done = turnouts(&world);
    assert_eq!(done.len(), 4, "{done:?}");
    assert!((530..=570).contains(&done[1]), "{done:?}");
}

#[test]
fn tells_apart_what_a_group_does_at_another_place() {
    let mut world = riot("", ONE_PERCENT, 10);
    world.pass_days(10);
    let crowd = world.id("crowd");

    world.region.set_location(crowd, None).expect("a group");
    world.pass_days(10);

    assert_eq!(turnouts(&world).len(), 2);
}

#[test]
fn has_one_of_a_small_group_act_now_and_then() {
    // Three members, 1 % a day: one acts about once in thirty-six days.
    let mut world = riot("", ONE_PERCENT, 10);
    let crowd = world.id("crowd");
    world.region.make_group(crowd, 3).expect("a group");

    world.pass_days(1_000);

    let done = members_who_did(&world);
    assert!((14..=42).contains(&done), "{done}");
}

#[test]
fn has_everyone_of_a_group_alike_act_when_it_is_sure_and_nobody_waits() {
    let mut world = riot(
        "values = { anger = 60 }",
        "{ property = \"anger\", at_least = 40 }",
        1,
    );

    world.pass_days(2);

    assert_eq!(turnouts(&world), [2_000]);
    assert!(world.number("crowd", "anger") < 15.0);
}

#[test]
fn reaches_every_part_of_a_group_with_the_act_of_another() {
    let rows = [
        district(0),
        person(
            "crowd",
            "headcount = 100\nspread = { anger = { \"2\" = 40 } }",
        ),
        person("watched", "values = { anger = 30 }"),
        "[[profile_type]]\nname = \"act\"\nproperties = []\n[[profile]]\nname = \"act\"\ntype = \"act\"\n\
         [[effect]]\nname = \"soothe\"\nactions = [{ on = \"present\", change = \"anger\", by = -20 }]\n\
         [[profile]]\nname = \"vigil\"\ntype = \"act\"\nparent = \"act\"\ntrigger = \"keen\"\neffects = [\"soothe\"]\n\
         [[trigger]]\nname = \"keen\"\nwhen = [{ property = \"anger\", at_least = 25, on = \"actor\" }, \
         { property = \"anger\", at_most = 35 }]\nwait_days = 1000\n"
            .to_owned(),
    ]
    .concat();
    let mut world = World::new(&rows);

    world.pass_days(2);

    // Both parts took the 20 away and went a day back towards their rest.
    let parts = parts(&world, "crowd");
    assert!(parts[0].1 < -15.0 && parts[1].1 < 42.0, "{parts:?}");
}

#[test]
fn thins_those_who_act_by_the_other_values_asked() {
    // All past the anger, and one in four of them past the piety too.
    let crowd = "values = { anger = 60 }\nspread = { piety = { \"2\" = 500 } }";
    let when = "{ property = \"anger\", at_least = 40 }, { property = \"piety\", at_least = 40 }";
    let mut world = riot(crowd, when, 1);

    world.pass_days(2);

    assert_eq!(turnouts(&world), [500]);
}

#[test]
fn keeps_the_change_an_act_of_a_group_makes_for_good() {
    let mut world = riot_with(
        ANGRY,
        "{ change = \"anger\", by = -40, lasting = true }, { add_tag = \"wolf\" }",
    );

    world.pass_days(2);

    // 150 of 2 000 did it: all rest 3 lower, and those who did it went down by the whole 40.
    let id = world.id("crowd");
    let anger = world.catalog.properties().find(|p| p.name == "anger");
    let found = world
        .region
        .resolve(&world.catalog, id, anger.expect("anger").id)
        .expect("a group");
    assert_eq!(found.rest.to_string(), "-3");
    // A tag is of the whole group, which did not all take part.
    assert!(!world.tags("crowd").contains(&"wolf"));
}

fn officiants(name: &str, count: u32) -> String {
    let many = if count > 1 {
        format!("headcount = {count}\n")
    } else {
        String::new()
    };
    person(
        name,
        &format!("profiles = [{{ name = \"vampire\" }}]\n{many}"),
    )
}

// The anger of a bystander after two vigils of those given, each soothing those present.
fn soothed(vigil: &[(&str, u32)]) -> f64 {
    after_vigils(vigil, "on = \"present\", change = \"anger\", by = -1", "")
        .number("bystander", "anger")
}

// The world after two days of vigils, each doing that, around a bystander with those rows.
fn after_vigils(vigil: &[(&str, u32)], action: &str, bystander: &str) -> World {
    let rows = [
        district(0),
        person("bystander", bystander),
        vigil.iter().map(|&(name, count)| officiants(name, count)).collect(),
        format!("[[effect]]\nname = \"calming\"\nactions = [{{ {action} }}]\n"),
        "[[profile_type]]\nname = \"act\"\nproperties = []\n[[profile]]\nname = \"act\"\ntype = \"act\"\n\
         [[profile]]\nname = \"vigil\"\ntype = \"act\"\nparent = \"act\"\ntrigger = \"faithful\"\neffects = [\"calming\"]\n\
         [[trigger]]\nname = \"faithful\"\nwhen = [{ has = \"vampire\" }]\nchance = 100\nwait_days = 1\n\
         [[property]]\nname = \"used to crowds\"\nkind = \"number\"\ncarried_by = \"mind\"\nmin = 0\nmax = 100000\nspeed = 1\n"
            .to_owned(),
    ]
    .concat();
    let changes = [
        (
            "resistance = 125",
            "resistance = 125\ncrowd_habit = \"used to crowds\"",
        ),
        (
            "\"karma\", \"vigour\"]",
            "\"karma\", \"vigour\", \"used to crowds\"]",
        ),
    ];
    let mut world = World::with_rules(&rows, &changes);
    world.pass_days(2);
    world
}

#[test]
fn weighs_a_group_act_on_others_as_that_many_people_whether_split_or_not() {
    let three = soothed(&[("a", 1), ("b", 1), ("c", 1)]);

    assert!(three < soothed(&[("a", 1)]));
    assert_eq!(soothed(&[("crowd", 3)]), three);
    assert_eq!(soothed(&[("crowd", 2), ("other", 1)]), three);
}

#[test]
fn weighs_a_larger_crowd_more_and_each_one_more_less() {
    let [ten, hundred, thousand] = [10, 100, 1_000].map(|count| soothed(&[("crowd", count)]));

    assert!(
        ten > hundred && hundred > thousand,
        "{ten} {hundred} {thousand}"
    );
    // A hundred times the people of ten, far from a hundred times the calm.
    assert!(thousand > 20.0 * ten);
    assert_eq!(soothed(&[("crowd", 50), ("other", 50)]), hundred);
}

#[test]
fn hardly_moves_someone_used_to_crowds_with_a_small_one() {
    let action = "on = \"present\", change = \"anger\", by = -1";
    let used = "values = { \"used to crowds\" = 1000 }";
    let calm = |count| after_vigils(&[("crowd", count)], action, used).number("bystander", "anger");

    assert!(calm(1) == soothed(&[("a", 1)]));
    assert!(calm(100) > soothed(&[("crowd", 100)]) / 3.0);
    assert!(calm(1_000) < calm(100));
}

#[test]
fn weighs_what_a_group_does_to_its_place_as_that_many_people() {
    let action = "on = \"place\", change = \"militarism\", by = 2, lasting = true";
    let militarism =
        |vigil: &[(&str, u32)]| after_vigils(vigil, action, "").number("district", "militarism");

    let three = militarism(&[("a", 1), ("b", 1), ("c", 1)]);
    assert!(three > militarism(&[("a", 1)]));
    assert_eq!(militarism(&[("crowd", 3)]), three);
}

#[test]
fn gets_used_to_an_act_once_for_each_who_did_it() {
    let action = "on = \"present\", change = \"anger\", by = -4, \
                  wears = { times = 5, lasting = 10, recover_days = 60 }";
    let anger =
        |vigil: &[(&str, u32)]| after_vigils(vigil, action, "").number("bystander", "anger");

    assert_eq!(
        anger(&[("crowd", 3)]),
        anger(&[("a", 1), ("b", 1), ("c", 1)])
    );
}

#[test]
fn adds_up_what_a_crowd_does_to_a_number_however_large() {
    let action = "on = \"present\", change = \"vigour\", by = 1";
    let vigour =
        |vigil: &[(&str, u32)]| after_vigils(vigil, action, "").number("bystander", "vigour");

    let crowd = vigour(&[("crowd", 100)]);

    assert_eq!(crowd - vigour(&[("crowd", 50)]), 50.0);
    assert_eq!(vigour(&[("crowd", 50), ("other", 50)]), crowd);
    assert_eq!(
        vigour(&[("crowd", 3)]),
        vigour(&[("a", 1), ("b", 1), ("c", 1)])
    );
}

#[test]
fn gets_used_to_an_act_on_a_number_once_for_each_who_did_it() {
    let action = "on = \"present\", change = \"vigour\", by = 4, \
                  wears = { times = 5, lasting = 10, recover_days = 60 }";
    let vigour =
        |vigil: &[(&str, u32)]| after_vigils(vigil, action, "").number("bystander", "vigour");

    assert_eq!(
        vigour(&[("crowd", 3)]),
        vigour(&[("a", 1), ("b", 1), ("c", 1)])
    );
    assert!(vigour(&[("crowd", 30)]) > vigour(&[("crowd", 3)]));
}
