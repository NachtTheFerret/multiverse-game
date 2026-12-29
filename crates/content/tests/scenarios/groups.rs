//! A group feels what a person feels: its parts each take their way, and it weighs as many as
//! it has members.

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
    acting(crowd, when, 1_000, actions)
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

const ANGRY: &str = "spread = { anger = { \"-2\" = 100, \"2\" = 150 } }";

#[test]
fn has_the_members_past_a_threshold_act_and_only_them_feel_it() {
    let mut world = riot(ANGRY, "{ property = \"anger\", at_least = 40 }", 1_000);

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
        let mut world = riot(ANGRY, &when, 1_000);

        world.pass_days(2);

        assert_eq!(turnouts(&world), expected, "{share} %");
    }
}

#[test]
fn has_as_many_of_a_group_act_as_people_alone_would() {
    // 1 % a day, over a wait of ten days: 191 of 2 000 in each wave.
    let when = "{ property = \"anger\", risk_from = -100, risk_to = -99, percent = 1 }";
    let mut world = riot("", when, 10);

    world.pass_days(2);

    let [members] = turnouts(&world)[..] else {
        panic!("one wave")
    };
    assert!((191..=192).contains(&members), "{members}");
}

#[test]
fn has_one_of_a_group_act_now_and_then_when_fewer_than_one_would_in_a_wait() {
    // Three members, 1 % a day: one acts on a day in thirty-three, never three at once.
    let when = "{ property = \"anger\", risk_from = -100, risk_to = -99, percent = 1 }";
    let mut world = riot("", when, 10);
    let crowd = world.id("crowd");
    world.region.make_group(crowd, 3).expect("a group");

    world.pass_days(1_000);

    let done = turnouts(&world);
    assert!((10..=50).contains(&done.len()), "{}", done.len());
    assert!(done.iter().all(|&members| members == 1), "{done:?}");
}

#[test]
fn loses_nothing_of_the_rate_to_the_wait_just_below_one_member() {
    // Ten members, 1 % a day, a wait of ten days: 0.96 of a member in each wait, so about one
    // every ten days and a half.
    let when = "{ property = \"anger\", risk_from = -100, risk_to = -99, percent = 1 }";
    let mut world = riot("", when, 10);
    let crowd = world.id("crowd");
    world.region.make_group(crowd, 10).expect("a group");

    world.pass_days(2_000);

    let done = turnouts(&world).len();
    assert!((160..=220).contains(&done), "{done}");
}

#[test]
fn has_everyone_of_a_group_alike_act_when_it_is_sure() {
    let mut world = riot(
        "values = { anger = 60 }",
        "{ property = \"anger\", at_least = 40 }",
        1_000,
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
    let mut world = riot(crowd, when, 1_000);

    world.pass_days(2);

    assert_eq!(turnouts(&world), [500]);
}

#[test]
fn keeps_the_change_an_act_of_a_group_makes_for_good() {
    let mut world = riot_with(
        ANGRY,
        "{ change = \"anger\", by = -40, lasting = true }, { add_tag = \"wolf\" }",
    );

    world.pass_days(400);

    // 150 of 2 000 did it: all rest 3 lower, and those who did it went down by the whole 40.
    let parts = parts(&world, "crowd");
    assert_eq!(parts[1], (1_750, -3.0));
    // A tag is of the whole group, which did not all take part.
    assert!(!world.tags("crowd").contains(&"wolf"));
}
