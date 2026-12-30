//! Several systems written in content, with what goes between them.

use content::compile::{IdBook, compile};
use content::galaxy::populate_world;
use content::{ContentError, parse};
use sim::catalog::Catalog;
use sim::id::{Id, RegionId};
use sim::region::entity::Entity;
use sim::region::{Access, EntityError};
use sim::world::{Flow, Gate, LIGHT_YEAR, World};

const GALAXY: &str = r#"
[rules]
speed = "speed"
levels = [16, 46, 71, 89]
resistance = 125
reactions = [-200, -150, -100, -50, 0, 50, 100, 150, 200]
max_intensity = 4
max_sensitivity = 2

[[property]]
name = "speed"
kind = "number"
carried_by = "body"
min = 0
max = 1000000
speed = 1000000

[[tag]]
name = "pass"
[[effect]]
name = "shaken"

[[profile_type]]
name = "any"
properties = ["speed"]
[[profile]]
name = "place"
type = "any"
[[profile]]
name = "ship"
type = "any"
parent = "place"
values = { speed = { base = 1000 } }

[[system]]
name = "Sol"
[[system]]
name = "Vega"
x = 1000
y = -500

[[entity]]
name = "dock"
profile = "place"
system = "Sol"
[[entity]]
name = "ship"
profile = "ship"
location = "dock"
[[entity]]
name = "warden"
profile = "ship"
location = "dock"
[[entity]]
name = "far dock"
profile = "place"
system = "Vega"
[[entity]]
name = "moon"
profile = "place"
orbit = { around = "far dock", distance = 1000 }

[transit]
size = "speed"
patience = "speed"
usual_patience = 2

[[passage]]
between = ["dock", "far dock"]
seconds = 3600
access = "reserved"
pass_tag = "pass"
starts = 1
lasts = 2
every = 3
at_once = 4
interval = 5
smallest = 1
largest = 6
accepts = [{ property = "speed", at_least = 1 }, { tag = "pass" }]
collapses = 7
chance = 8
effect = "shaken"

[[end]]
place = "dock"
owner = "warden"
first = "pass"

[[means]]
name = "jump"
range = "speed"
load = "speed"
seconds = 9
through = "pass"
"#;

fn read(text: &str) -> (content::files::File, Catalog) {
    let file = parse(text).unwrap_or_else(|error| panic!("badly written: {error}"));
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    (file, catalog)
}

fn find(world: &World, name: &str) -> (RegionId, Id<Entity>) {
    let found = world.regions().find_map(|region| {
        let mut all = region.all_entities();
        let entity = all.find(|entity| entity.name.as_deref() == Some(name))?;
        Some((region.id(), entity.id))
    });
    found.expect("a named entity")
}

fn gate(world: &World, name: &str) -> Gate {
    let (region, place) = find(world, name);
    Gate { region, place }
}

#[test]
fn builds_the_systems_and_what_goes_between_them() {
    let (file, catalog) = read(GALAXY);
    let mut world = World::new(1);

    populate_world(&file, &catalog, &mut world).expect("a sound galaxy");

    let [sol, vega] = [0, 1].map(|number| RegionId::new(number).expect("a small one"));
    let homes = ["dock", "ship", "far dock", "moon"].map(|name| find(&world, name).0);
    assert_eq!(homes, [sol, sol, vega, vega]);
    let thousandth = i64::try_from(LIGHT_YEAR / 1_000).expect("short");
    let at = world.star(vega).expect("placed");
    assert!((at.x - 1_000 * thousandth).abs() < 1_000);
    assert!((at.y + 500 * thousandth).abs() < 1_000);
    let (one, other) = (gate(&world, "dock"), gate(&world, "far dock"));
    let passage = world.passage(one, other).expect("a passage");
    assert_eq!(passage.seconds, 3_600);
    assert!(matches!(passage.access, Some(Access::Reserved(_))));
    let open = passage.open.expect("comes and goes");
    let days = [
        open.starts.seconds(),
        open.lasts.unwrap(),
        open.every.unwrap(),
    ];
    assert_eq!(days, [86_400, 172_800, 259_200]);
    assert_eq!(
        passage.flow,
        Some(Flow {
            at_once: 4,
            every: 5
        })
    );
    let sizes = [passage.sizes.smallest, passage.sizes.largest];
    let sizes = sizes.map(|size| size.expect("set").thousandths());
    assert_eq!(sizes, [1_000, 6_000]);
    assert_eq!(passage.accepts.len(), 2);
    assert_eq!(passage.collapses, Some(7_000));
    assert_eq!(passage.hazard.map(|hazard| hazard.chance), Some(8));
    let end = world.end(one).expect("an owner");
    assert_eq!(end.owner, Some(find(&world, "warden").1));
    assert!(end.first.is_some());
    let jump = world.means("jump").expect("a means");
    assert_eq!(jump.seconds, Some(9));
    let speed = catalog.properties().next().expect("the speed").id;
    assert_eq!((jump.range, jump.load), (Some(speed), Some(speed)));
    assert!(jump.through.is_some());
    let transit = world.transit();
    assert!(transit.size.is_some() && transit.patience.is_some());
    assert_eq!(transit.usual_patience, Some(7_200));
}

#[test]
fn leaves_a_living_galaxy_as_it_is_the_second_time() {
    let (file, catalog) = read(GALAXY);
    let mut world = World::new(1);
    populate_world(&file, &catalog, &mut world).expect("a sound galaxy");

    assert_eq!(
        populate_world(&file, &catalog, &mut world).expect("read again"),
        0
    );
}

#[test]
fn changes_nothing_when_something_is_written_wrong() {
    for (from, to) in [
        ("system = \"Vega\"", "system = \"Nowhere\""),
        (
            "between = [\"dock\", \"far dock\"]",
            "between = [\"dock\", \"gone\"]",
        ),
        ("interval = 5\n", ""),
        ("effect = \"shaken\"\n", ""),
        ("name = \"Vega\"", "name = \"Sol\""),
        ("owner = \"warden\"", "owner = \"nobody\""),
        ("largest = 6", "largest = 0"),
        (
            "[[means]]",
            "[[means]]\nname = \"jump\"\nseconds = 1\n[[means]]",
        ),
    ] {
        let (file, catalog) = read(&GALAXY.replacen(from, to, 1));
        let mut world = World::new(1);

        let refused = populate_world(&file, &catalog, &mut world);

        assert!(
            matches!(
                refused,
                Err(ContentError::Unknown { .. }
                    | ContentError::Galaxy(_)
                    | ContentError::Entity {
                        source: EntityError::NoWay(_) | EntityError::UnknownEntity(_),
                        ..
                    })
            ),
            "{to}: {refused:?}"
        );
        assert_eq!(world.regions().count(), 0, "{to}");
    }
}

#[test]
fn does_not_bear_again_who_has_gone_to_another_system() {
    let text = GALAXY
        .replace(
            "access = \"reserved\"\npass_tag = \"pass\"\nstarts = 1\nlasts = 2\nevery = 3\n",
            "",
        )
        .replace("smallest = 1\nlargest = 6\n", "")
        .replace("collapses = 7\nchance = 8\neffect = \"shaken\"\n", "")
        + "\n[[entity]]\nname = \"hold\"\nprofile = \"place\"\nlocation = \"ship\"\n\
           [[way]]\nbetween = [\"ship\", \"hold\"]\nseconds = 60\n\
           [[zone]]\naround = \"ship\"\nouter = 5\npace = 50\n";
    let (file, catalog) = read(&text);
    let mut world = World::new(1);
    populate_world(&file, &catalog, &mut world).expect("a sound galaxy");
    let (sol, ship) = find(&world, "ship");
    let there = gate(&world, "far dock");
    world
        .send(&catalog, sol, ship, there)
        .expect("an open passage");

    // Between the two, then arrived.
    for _ in 0..2 {
        assert_eq!(
            populate_world(&file, &catalog, &mut world).expect("read again"),
            0
        );
        world.pass_day(&catalog).expect("a sound world");
    }
}

#[test]
fn says_what_a_new_catalogue_would_take_from_under_the_galaxy() {
    let mut book = IdBook::default();
    let file = parse(GALAXY).expect("well written");
    let before = compile(&file, &mut book).expect("a sound catalogue");
    let mut world = World::new(1);
    populate_world(&file, &before, &mut world).expect("a sound galaxy");
    let gone = GALAXY.replace("name = \"pass\"", "name = \"other\"");
    let gone = gone.replace("pass_tag = \"pass\"", "pass_tag = \"other\"");
    let gone = gone.replace("first = \"pass\"", "first = \"other\"");
    let gone = gone.replace("through = \"pass\"", "through = \"other\"");
    let after = compile(&parse(&gone).expect("well written"), &mut book).expect("sound");

    let problems = world.unfit(&before, &after);

    assert_eq!(problems.len(), 3, "{problems:?}");
}

#[test]
fn joins_the_rooms_of_a_ship_of_another_system() {
    let ship = "\n[[profile]]\nname = \"liner\"\ntype = \"any\"\nparent = \"place\"\n\
                rooms = [{ name = \"deck\", profile = \"place\" }, { name = \"bay\", profile = \"place\" }]\n\
                [[entity]]\nname = \"queen\"\nprofile = \"liner\"\nlocation = \"far dock\"\n\
                [[way]]\nbetween = [\"queen / deck\", \"queen / bay\"]\nseconds = 60\n";
    let (file, catalog) = read(&format!("{GALAXY}{ship}"));
    let mut world = World::new(1);

    populate_world(&file, &catalog, &mut world).expect("a sound galaxy");

    assert_eq!(find(&world, "queen / deck").0, find(&world, "far dock").0);
}

#[test]
fn refuses_what_a_passage_cannot_accept() {
    let written = r#"accepts = [{ property = "speed", at_least = 1 }, { tag = "pass" }]"#;
    for wrong in [
        "{}",
        r#"{ property = "speed", tag = "pass" }"#,
        r#"{ tag = "pass", at_least = 1 }"#,
        r#"{ tag = "nothing" }"#,
        r#"{ property = "nothing" }"#,
        r#"{ property = "speed", at_least = -1 }"#,
    ] {
        let text = GALAXY.replace(written, &format!("accepts = [{wrong}]"));
        let (file, catalog) = read(&text);

        let refused = populate_world(&file, &catalog, &mut World::new(1));

        assert!(refused.is_err(), "{wrong}");
    }
}

#[test]
fn says_that_a_tag_only_a_passage_accepts_is_still_asked() {
    let text = GALAXY
        .replace(
            "[[tag]]\nname = \"pass\"",
            "[[tag]]\nname = \"pass\"\n[[tag]]\nname = \"gift\"",
        )
        .replace(r#"{ tag = "pass" }]"#, r#"{ tag = "gift" }]"#);
    let mut book = IdBook::default();
    let file = parse(&text).expect("well written");
    let before = compile(&file, &mut book).expect("a sound catalogue");
    let mut world = World::new(1);
    populate_world(&file, &before, &mut world).expect("a sound galaxy");
    let gone = text
        .replace("\n[[tag]]\nname = \"gift\"", "")
        .replace(r#", { tag = "gift" }"#, "");
    let after = compile(&parse(&gone).expect("well written"), &mut book).expect("sound");

    let problems = world.unfit(&before, &after);

    assert_eq!(problems, ["tag gift is still asked by a passage"]);
}
