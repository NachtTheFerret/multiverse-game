//! The life of groups over the years: they split, make one again and lose nobody.

use std::collections::BTreeMap;

use crate::world::World;

const OUTBURST: &str = r#"
[[effect]]
name = "spent"
family = "spent"
actions = [{ change = "anger", by = -50 }]

[[profile_type]]
name = "act"
properties = []

[[profile]]
name = "act"
type = "act"

[[profile]]
name = "outburst"
type = "act"
parent = "act"
trigger = "brim"
effects = ["spent"]

[[trigger]]
name = "brim"
when = [{ property = "anger", risk_from = 50, risk_to = 100, percent = 6 }]
wait_days = 7
"#;

// Two camps far apart, and as many in between.
const DIVIDED: &str = "spread = { anger = { \"-3\" = 80, \"3\" = 80 } }";

fn district(name: &str, militarism: i64) -> String {
    format!(
        "[[entity]]\nname = \"{name}\"\nprofile = \"place\"\nvalues = {{ militarism = {militarism} }}\n"
    )
}

fn group(name: &str, district: &str, count: u32, rows: &str) -> String {
    format!(
        "[[entity]]\nname = \"{name}\"\nprofile = \"person\"\nhome = \"{district}\"\n\
         location = \"{district}\"\nheadcount = {count}\n{rows}\n"
    )
}

fn link(from: &str, scope: &str, coefficient: i64) -> String {
    format!(
        "[[link]]\nname = \"{from} {scope}\"\nfrom = \"{from}\"\nto = \"anger\"\n\
         coefficient = {coefficient}\nscope = \"{scope}\"\n"
    )
}

// The groups still standing, and how many members they count together.
fn groups(world: &World) -> (usize, u32) {
    let counts = world
        .region
        .entities()
        .filter_map(|entity| world.region.group(entity.id))
        .map(|group| group.headcount);
    counts.fold((0, 0), |(groups, members), count| {
        (groups + 1, members + count)
    })
}

// How many members of each temperament there are, over all the groups.
fn temperaments(world: &World) -> BTreeMap<i8, u32> {
    let anger = world.catalog.properties().find(|p| p.name == "anger");
    let anger = anger.expect("anger").id;
    let mut found = BTreeMap::new();
    for entity in world.region.entities() {
        let Some(group) = world.region.group(entity.id) else {
            continue;
        };
        let mut parts = world.region.parts(entity.id, anger).peekable();
        if parts.peek().is_none() {
            *found.entry(0).or_default() += group.headcount;
        }
        for (segment, part) in parts {
            *found.entry(segment).or_default() += part.count;
        }
    }
    found
}

// The average anger of all the members of all the groups.
fn anger(world: &World) -> f64 {
    let property = world.catalog.properties().find(|p| p.name == "anger");
    let property = property.expect("anger").id;
    let (mut total, mut members) = (0.0, 0_u32);
    for entity in world.region.entities() {
        let Some(group) = world.region.group(entity.id) else {
            continue;
        };
        let found = world.region.resolve(&world.catalog, entity.id, property);
        let value = found.expect("its anger").value.to_string();
        let value: f64 = value.parse().expect("a number");
        total += value * f64::from(group.headcount);
        members += group.headcount;
    }
    total / f64::from(members)
}

#[test]
fn splits_in_war_and_peace_and_makes_one_again_losing_nobody() {
    let war = r#"
[[effect]]
name = "levy"
actions = [{ on = "place", put_effect = "armed" }]

[[effect]]
name = "armed"
days = 500
add = { militarism = 100 }

[[profile_type]]
name = "act"
properties = []

[[profile]]
name = "act"
type = "act"

[[profile]]
name = "mobilise"
type = "act"
parent = "act"
trigger = "order"
effects = ["levy"]

[[trigger]]
name = "order"
when = [{ has = "vampire" }]
chance = 100
wait_days = 1000
"#;
    let rows = [
        war.to_owned(),
        link("militarism", "contents", 50),
        district("district", 0),
        "[[entity]]\nname = \"lord\"\nprofile = \"person\"\nprofiles = [{ name = \"vampire\" }]\n\
         home = \"district\"\nlocation = \"district\"\n"
            .to_owned(),
        group("crowd", "district", 200, DIVIDED),
    ]
    .concat();
    let mut world = World::new(&rows);
    let born = temperaments(&world);
    let mut standing = vec![1];

    for month in 1..=260 {
        world.pass_days(28);
        assert_eq!(temperaments(&world), born, "month {month}");
        let (count, _) = groups(&world);
        if standing.last() != Some(&count) {
            standing.push(count);
        }
    }

    // Split, made one again, and split anew.
    assert_eq!(standing.get(..4), Some(&[1, 2, 1, 2][..]), "{standing:?}");
}

#[test]
fn changes_little_for_the_same_people_when_their_group_splits() {
    let lived = |sorting: u32| {
        let rows = [
            OUTBURST.to_owned(),
            link("militarism", "contents", 20),
            link("anger", "contacts", 3),
            district("district", 30),
            group("crowd", "district", 200, DIVIDED),
        ]
        .concat();
        let days = format!("resistance = 125\nsorting_days = {sorting}");
        let mut world = World::with_rules(&rows, &[("resistance = 125", &days)]);
        world.pass_days(5 * 364);
        world
    };
    let (whole, split) = (lived(0), lived(30));

    assert_eq!(groups(&whole), (1, 200));
    assert_eq!(groups(&split), (2, 200));
    assert_eq!(temperaments(&split), temperaments(&whole));
    let (one, two) = (anger(&whole), anger(&split));
    assert!((one - two).abs() < 3.0, "{one} against {two}");
}

#[test]
fn makes_one_of_two_groups_only_when_their_members_stand_alike() {
    let standing = |spread: &str| {
        let rows = [
            district("district", 0),
            group("first", "district", 50, spread),
            group("second", "district", 50, ""),
        ]
        .concat();
        let mut world = World::new(&rows);
        world.pass_days(30);
        groups(&world)
    };

    assert_eq!(standing(""), (1, 100));
    // Ten points of a hundred apart, then twelve, against a gap of ten.
    assert_eq!(standing("spread = { anger = { \"2\" = 5 } }"), (1, 100));
    assert_eq!(standing("spread = { anger = { \"2\" = 6 } }"), (2, 100));
}

#[test]
fn keeps_every_member_of_many_groups_that_split_over_several_districts() {
    let mut rows = [
        OUTBURST.to_owned(),
        link("militarism", "contents", 20),
        link("anger", "contacts", 3),
    ]
    .concat();
    let mut members = 0;
    for (at, militarism) in [20, 0, -20].into_iter().enumerate() {
        let name = format!("district {at}");
        rows += &district(&name, militarism);
        for size in 1..=4_u32 {
            let count = 100 * size;
            // Its own resting piety keeps each apart from its neighbours.
            let apart = format!(
                "values = {{ piety = {size} }}\n\
                 spread = {{ anger = {{ \"-3\" = {}, \"3\" = {} }} }}",
                40 * size,
                40 * size
            );
            rows += &group(&format!("crowd {at} {size}"), &name, count, &apart);
            members += count;
        }
    }
    let mut world = World::new(&rows);
    let born = temperaments(&world);

    for year in 1..=20 {
        world.pass_days(364);
        assert_eq!(temperaments(&world), born, "year {year}");
        assert_eq!(groups(&world).1, members, "year {year}");
    }
    assert!(groups(&world).0 > 12, "{}", groups(&world).0);
}
