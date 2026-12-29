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
