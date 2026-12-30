//! Trips leave facts, when the world names the acts to note.

use content::compile::{IdBook, compile};
use content::parse;
use content::world::populate;
use sim::id::RegionId;
use sim::time::{GameTime, SECONDS_PER_DAY};
use sim::world::World;

// A ship sent from a dock to a port it reaches within the day, through a harm that is sure.
const WORLD: &str = r#"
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
[[profile_type]]
name = "any"
properties = []
[[profile_type]]
name = "vessel"
properties = ["speed"]
[[profile_type]]
name = "act"
properties = []
[[profile]]
name = "place"
type = "any"
[[profile]]
name = "ship"
type = "vessel"
values = { speed = { base = 1000 } }
[[profile]]
name = "act"
type = "act"
[[profile]]
name = "landed"
type = "act"
parent = "act"
[[profile]]
name = "stuck"
type = "act"
parent = "act"
[[profile]]
name = "refused"
type = "act"
parent = "act"
[[profile]]
name = "hurt"
type = "act"
parent = "act"

[[entity]]
name = "sun"
profile = "place"
[[entity]]
name = "dock"
profile = "place"
orbit = { around = "sun", distance = 1000 }
[[entity]]
name = "port"
profile = "place"
orbit = { around = "sun", distance = 2000 }
[[entity]]
name = "boat"
profile = "ship"
location = "dock"
going = "port"

[[effect]]
name = "burn"
add = { speed = -1 }
[[zone]]
around = "sun"
outer = 10000000
pace = 100
danger = 100
effect = "burn"
"#;

const ACTS: &str = "[rules]\ntrip_acts = { arrived = \"landed\", harmed = \"hurt\", shut = \"refused\", no_way = \"stuck\" }";

// The acts noted after two days, by the name of their profile. The boat is first ordered to
// the port when the content does not send it there itself.
fn noted(text: &str) -> Vec<String> {
    let file = parse(text).expect("the test content reads");
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut world = World::new(1);
    let region = world.region_mut(RegionId::default());
    populate(&file, &catalog, region, GameTime::START).expect("a sound world");
    if !text.contains("going =") {
        let region = world.region_mut(RegionId::default());
        let [boat, port] = ["boat", "port"].map(|name| {
            let mut all = region.entities();
            let found = all.find(|entity| entity.name.as_deref() == Some(name));
            found.expect("written above").id
        });
        let sent = region.set_out(&catalog, boat, port, GameTime::START);
        assert!(sent.is_err(), "it must be turned away: {sent:?}");
    }
    for _ in 0..2 {
        world.pass_day(&catalog).expect("the day passes");
    }
    assert_eq!(world.now().seconds() % SECONDS_PER_DAY, 0);
    let region = world.regions().next().expect("a system");
    let mut names: Vec<_> = region
        .facts()
        .filter_map(|fact| catalog.profile(fact.act_profile_id))
        .map(|profile| profile.name.clone())
        .collect();
    names.sort();
    names
}

#[test]
fn a_trip_leaves_the_facts_the_world_names() {
    // The boat must cross the harm: it accepts the whole of it.
    let bold = WORLD.replace("resistance = 125", "resistance = 125\naccepted_risk = 100");

    assert!(noted(&bold).is_empty());
    let named = bold.replacen("[rules]", ACTS, 1);
    // Harmed on the way the first day, and where it then rests the second.
    assert_eq!(noted(&named), ["hurt", "hurt", "landed"]);
}

#[test]
fn who_is_turned_away_leaves_a_fact_of_why() {
    let staying = WORLD
        .replace("going = \"port\"\n", "")
        .replace("outer = 10000000", "outer = 1")
        .replacen("[rules]", ACTS, 1);

    let shut = staying.replace(
        "distance = 2000 }",
        "distance = 2000 }\naccess = \"closed\"",
    );
    assert_eq!(noted(&shut), ["refused"]);
    let small = staying
        .replace(
            "resistance = 125",
            "resistance = 125\ndocking = { size = \"speed\", largest = \"door\" }",
        )
        .replace(
            "[[profile_type]]\nname = \"any\"\nproperties = []",
            "[[property]]\nname = \"door\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 10\nspeed = 1\n[[profile_type]]\nname = \"any\"\nproperties = [\"door\"]",
        )
        .replace("distance = 2000 }", "distance = 2000 }\nvalues = { door = 1 }");
    assert_eq!(noted(&small), ["refused"]);
    let walled = staying.replace(
        "[[effect]]",
        "[[zone]]\naround = \"port\"\nouter = 10\npace = 0\n[[effect]]",
    );
    assert_eq!(noted(&walled), ["stuck"]);
}

#[test]
fn harm_on_a_way_leaves_a_fact() {
    let road = WORLD
        .replace("outer = 10000000", "outer = 1")
        .replacen("[rules]", ACTS, 1)
        .replace(
            "[[effect]]",
            "[[way]]\nbetween = [\"dock\", \"port\"]\nmetres = 1000\nchance = 100\neffect = \"burn\"\n[[effect]]",
        );

    assert_eq!(noted(&road), ["hurt", "landed"]);
    let safe = road.replace("chance = 100\neffect = \"burn\"\n[[effect]]", "[[effect]]");
    assert_eq!(noted(&safe), ["landed"]);
}
