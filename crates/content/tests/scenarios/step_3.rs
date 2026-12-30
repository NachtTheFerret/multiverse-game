//! End of step 3: ships go back and forth, and a world saved, stopped and loaded again holds
//! everything where it was. What must happen is written before each play.

use content::compile::{IdBook, compile};
use content::galaxy::populate_world;
use content::parse;
use sim::catalog::Catalog;
use sim::id::{Id, RegionId};
use sim::photo::{load, take};
use sim::region::entity::Entity;
use sim::time::SECONDS_PER_DAY;
use sim::world::{Gate, World};

// Two systems, a passage of three days between their docks, and two ships with a hand aboard.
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
name = "far dock"
profile = "place"
system = "Vega"
[[entity]]
name = "first"
profile = "ship"
location = "dock"
[[entity]]
name = "second"
profile = "ship"
location = "dock"
[[entity]]
name = "hand"
profile = "place"
location = "first"

[[passage]]
between = ["dock", "far dock"]
seconds = 259200
"#;

// The same passage, but it lets one in every five days.
const NARROW: &str = "at_once = 1\ninterval = 432000\n";

struct Played {
    catalog: Catalog,
    world: World,
}

impl Played {
    fn new(more: &str) -> Self {
        let text = [WORLD, more].concat();
        let file = parse(&text).unwrap_or_else(|error| panic!("badly written: {error}"));
        let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
        let mut world = World::new(1);
        populate_world(&file, &catalog, &mut world).expect("a sound world");
        Self { catalog, world }
    }

    fn find(&self, name: &str) -> Option<(RegionId, Id<Entity>)> {
        self.world.regions().find_map(|region| {
            let mut all = region.all_entities();
            let entity = all.find(|entity| entity.name.as_deref() == Some(name))?;
            Some((region.id(), entity.id))
        })
    }

    // Where one is: the name of what holds it, or nothing while between two systems.
    fn holder(&self, name: &str) -> Option<String> {
        let (region, id) = self.find(name)?;
        let region = self.world.region(region).expect("a region");
        let holder = region.entity(id).expect("known").located_in_id?;
        region.entity(holder).expect("known").name.clone()
    }

    fn send(&mut self, who: &str, to: &str) -> u64 {
        let (from, traveller) = self.find(who).expect("at a gate");
        let (region, place) = self.find(to).expect("a gate");
        let gate = Gate { region, place };
        let due = self.world.travel(&self.catalog, from, traveller, gate);
        let due = due.expect("a way there").seconds() - self.world.now().seconds();
        due / SECONDS_PER_DAY
    }

    fn days(&mut self, count: u32) {
        for _ in 0..count {
            self.world.pass_day(&self.catalog).expect("a sound world");
        }
    }

    // The server stops and starts again from what it saved.
    fn restart(&mut self) {
        let saved = take(&self.world);
        self.world = load(&saved).expect("a sound save");
    }

    fn places(&self) -> Vec<Option<String>> {
        let names = ["first", "second", "hand"];
        names.iter().map(|name| self.holder(name)).collect()
    }
}

fn at(places: [&str; 3]) -> Vec<Option<String>> {
    let named = |name: &str| (!name.is_empty()).then(|| name.to_owned());
    places.iter().map(|name| named(name)).collect()
}

// Expected: three days there, three days back, the hand with its ship all along.
#[test]
fn a_ship_goes_and_comes_back_with_who_is_aboard() {
    let mut played = Played::new("");

    assert_eq!(played.send("first", "far dock"), 3);
    played.days(3);
    assert_eq!(played.places(), at(["far dock", "dock", "first"]));

    assert_eq!(played.send("first", "dock"), 3);
    played.days(3);
    assert_eq!(played.places(), at(["dock", "dock", "first"]));
}

// Expected: a stop in the middle of a crossing changes nothing to what follows.
#[test]
fn a_restart_in_the_middle_of_a_crossing_changes_nothing() {
    let mut straight = Played::new("");
    let mut stopped = Played::new("");
    for played in [&mut straight, &mut stopped] {
        played.send("first", "far dock");
        played.days(1);
    }

    stopped.restart();
    assert!(stopped.find("first").is_none(), "still on its way");
    for played in [&mut straight, &mut stopped] {
        played.days(2);
    }

    assert_eq!(stopped.places(), at(["far dock", "dock", "first"]));
    assert_eq!(stopped.places(), straight.places());
    assert_eq!(take(&stopped.world), take(&straight.world));
}

// Expected: the second waits five days at the entrance, keeps its turn through a restart, and
// arrives on day eight. The first comes back meanwhile, by the other entrance.
#[test]
fn a_line_at_a_narrow_passage_survives_a_restart() {
    let mut played = Played::new(NARROW);
    assert_eq!(played.send("first", "far dock"), 3);
    assert_eq!(played.send("second", "far dock"), 8);

    played.days(2);
    played.restart();
    played.days(1);
    assert_eq!(played.places(), at(["far dock", "dock", "first"]));

    // Each entrance has its own line: the way back waits for no one.
    assert_eq!(played.send("first", "dock"), 3);
    played.restart();
    // Day eight, as announced before the restarts, and not before.
    played.days(4);
    assert!(played.find("second").is_none(), "still on its way");
    played.days(1);
    assert_eq!(played.holder("second").as_deref(), Some("far dock"));
    assert_eq!(played.places(), at(["dock", "far dock", "first"]));
}
