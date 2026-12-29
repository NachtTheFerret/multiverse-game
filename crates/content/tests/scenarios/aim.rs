//! Who a crisis is aimed at: whoever or whatever outside the person pushes the hardest.

use crate::world::World;

const ANGER: &str = r#"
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
when = [{ property = "anger", at_least = 15 }]
wait_days = 1000

[[entity]]
name = "district"
profile = "place"

[[entity]]
name = "ana"
profile = "person"
home = "district"
location = "district"
"#;

// Whom Ana's first outburst names, in a world with these rows as well.
fn aimed(rows: &str) -> Option<String> {
    let mut world = World::new(&format!("{ANGER}{rows}"));
    world.pass_days(60);
    let ana = world.id("ana");
    let fact = world.region.facts().find(|fact| fact.actor_id == ana);
    let aim = fact.expect("an outburst").aim?;
    let named = ["district", "ana", "bob", "cy"]
        .into_iter()
        .filter(|name| !["bob", "cy"].contains(name) || rows.contains(&format!("\"{name}\"")))
        .find(|&name| world.id(name) == aim.entity_id);
    Some(named.expect("a known entity").to_owned())
}

fn link(from: &str, scope: &str, coefficient: i64) -> String {
    format!(
        "[[link]]\nname = \"{from} {scope}\"\nfrom = \"{from}\"\nto = \"anger\"\ncoefficient = {coefficient}\nscope = \"{scope}\"\n"
    )
}

fn person(name: &str, values: &str) -> String {
    format!(
        "[[entity]]\nname = \"{name}\"\nprofile = \"person\"\nlocation = \"district\"\nvalues = {{ {values} }}\n"
    )
}

fn militarist_district(rows: &str) -> String {
    let file = ANGER.replace(
        "profile = \"place\"",
        "profile = \"place\"\nvalues = { militarism = 90 }",
    );
    format!("{file}{rows}")
}

#[test]
fn names_the_place_that_pushes() {
    let mut world = World::new(&militarist_district(&link("militarism", "contents", 10)));
    world.pass_days(60);

    let fact = world.region.facts().next().expect("an outburst");

    assert_eq!(
        fact.aim.map(|aim| aim.entity_id),
        Some(world.id("district"))
    );
}

#[test]
fn names_the_neighbour_who_pushes_the_most_among_those_averaged() {
    let rows = [
        link("piety", "contacts", 10),
        person("bob", "piety = 30"),
        person("cy", "piety = 90"),
    ]
    .concat();

    assert_eq!(aimed(&rows).as_deref(), Some("cy"));
}

#[test]
fn names_nobody_when_only_the_person_pushes() {
    let rows = link("piety", "self", 30).replace("name = \"piety self\"", "name = \"own\"");
    let devout = ANGER.replace(
        "location = \"district\"\n",
        "location = \"district\"\nvalues = { piety = 90 }\n",
    );
    let mut world = World::new(&format!("{devout}{rows}"));
    world.pass_days(60);

    let fact = world.region.facts().next().expect("an outburst");

    assert_eq!(fact.aim, None);
}

#[test]
fn names_whoever_made_the_place_push() {
    let rows = [
        link("militarism", "contents", 10),
        person("bob", "vigour = 50"),
        "[[effect]]\nname = \"agitate\"\nactions = [{ on = \"place\", change = \"militarism\", by = 90, lasting = true }]\n\
         [[profile]]\nname = \"agitation\"\ntype = \"act\"\nparent = \"act\"\ntrigger = \"keen\"\neffects = [\"agitate\"]\n\
         [[trigger]]\nname = \"keen\"\nwhen = [{ property = \"vigour\", at_least = 40 }]\nwait_days = 1000\n"
            .to_owned(),
    ]
    .concat();
    let mut world = World::new(&format!("{ANGER}{rows}"));
    world.pass_days(60);

    let ana = world.id("ana");
    let fact = world.region.facts().find(|fact| fact.actor_id == ana);

    let aim = fact.expect("an outburst").aim.expect("a target");
    assert_eq!(aim.entity_id, world.id("bob"));
}
