//! The life of groups over the years: they split, make one again and lose nobody.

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

fn outbursts(world: &World) -> u32 {
    let act = world.catalog.profiles().find(|p| p.name == "outburst");
    let act = act.expect("the act").id;
    let done = world
        .region
        .facts()
        .filter(|fact| fact.act_profile_id == act);
    done.map(|fact| fact.members.unwrap_or(1)).sum()
}

#[test]
fn splits_two_camps_and_loses_nobody_over_years_of_war_and_peace() {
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
    let mut seen = std::collections::BTreeSet::new();

    for month in 1..=260 {
        world.pass_days(28);
        let (standing, members) = groups(&world);
        assert_eq!(members, 200, "month {month}");
        seen.insert(standing);
    }

    assert_eq!(seen.into_iter().collect::<Vec<_>>(), [1, 2]);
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
    let (one, two) = (outbursts(&whole), outbursts(&split));
    assert!(one.abs_diff(two) * 10 < one, "{one} against {two}");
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
fn keeps_every_member_of_many_groups_of_several_districts() {
    let mut rows = [
        OUTBURST.to_owned(),
        link("militarism", "contents", 20),
        link("anger", "contacts", 3),
    ]
    .concat();
    let mut members = 0;
    for (at, militarism) in [70, 30, -20].into_iter().enumerate() {
        let name = format!("district {at}");
        rows += &district(&name, militarism);
        for size in 1..=4_u32 {
            let count = 100 * size;
            let spread = format!(
                "spread = {{ anger = {{ \"-3\" = {}, \"-1\" = 10, \"3\" = {} }} }}",
                20 * size,
                25 * size
            );
            rows += &group(&format!("crowd {at} {size}"), &name, count, &spread);
            members += count;
        }
    }
    let mut world = World::new(&rows);

    for year in 1..=20 {
        world.pass_days(364);
        assert_eq!(groups(&world).1, members, "year {year}");
    }
}
