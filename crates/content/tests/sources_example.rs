//! A value pushed from several sides: several links add up, some against the others, and one link
//! averages everyone it reads.

use content::compile::{IdBook, compile};
use content::parse;
use content::world::populate;
use sim::catalog::Catalog;
use sim::id::RegionId;
use sim::region::Region;
use sim::time::{GameTime, SECONDS_PER_DAY};

const WORLD: &str = r#"
[rules]
levels = [16, 46, 71, 89]
resistance = 125
reactions = [-200, -150, -100, -50, 0, 50, 100, 150, 200]
max_intensity = 4
max_sensitivity = 2

[[property]]
name = "militarism"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 4

[[property]]
name = "piety"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 4

[[property]]
name = "anger"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 100

[[profile_type]]
name = "character"
properties = ["anger"]

[[profile_type]]
name = "place"
properties = ["militarism", "piety", "anger"]

[[profile]]
name = "person"
type = "character"

[[profile]]
name = "place"
type = "place"

[[link]]
name = "martial district"
from = "militarism"
to = "anger"
coefficient = 5
scope = "contents"

[[link]]
name = "devout district"
from = "piety"
to = "anger"
coefficient = -5
scope = "contents"

[[link]]
name = "angry neighbours"
from = "anger"
to = "anger"
coefficient = 3
scope = "contacts"

[[entity]]
name = "district"
profile = "place"
values = { militarism = 90, piety = 50 }

[[entity]]
name = "one"
profile = "person"
home = "district"
location = "district"

[[entity]]
name = "furious"
profile = "person"
location = "district"
values = { anger = 80 }

[[entity]]
name = "annoyed"
profile = "person"
location = "district"
values = { anger = 20 }
"#;

const CROWD: &str = r#"
[[link]]
name = "people make their district"
from = "anger"
to = "anger"
coefficient = 10
scope = "container"
"#;

struct World {
    catalog: Catalog,
    region: Region,
}

impl World {
    fn new(text: &str) -> Self {
        let file = parse(text).expect("well written");
        let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
        let mut region = Region::new(RegionId::default(), GameTime::START);
        populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
        Self { catalog, region }
    }

    // What pushes the anger of an entity: the link, its points, and who it reads, heaviest first.
    fn pushing_anger(&self, entity: &str) -> Vec<(&str, String, Vec<&str>)> {
        let name = |id| {
            let found = self.region.entities().find(|e| e.id == id);
            found.and_then(|e| e.name.as_deref()).expect("named")
        };
        let target = self
            .region
            .entities()
            .find(|e| e.name.as_deref() == Some(entity));
        let anger = self.catalog.properties().find(|p| p.name == "anger");
        let pushes = self.region.pushes(
            &self.catalog,
            target.expect("an entity").id,
            anger.expect("anger").id,
        );
        let mut found: Vec<_> = pushes
            .expect("known")
            .into_iter()
            .map(|push| {
                let link = self.catalog.links().find(|l| l.id == push.link);
                let sources = push.sources.iter().map(|source| name(source.id));
                (
                    link.expect("a link").name.as_str(),
                    push.amount.to_string(),
                    sources.collect(),
                )
            })
            .collect();
        found.sort();
        found
    }

    fn anger_after_a_beat(&mut self, entity: &str) -> String {
        self.after_a_beat(1, entity, "anger")
    }

    fn after_a_beat(&mut self, day: u64, entity: &str, property: &str) -> String {
        let now = GameTime::from_seconds(day * SECONDS_PER_DAY);
        self.region
            .beat(&self.catalog, now, 1)
            .expect("a sound region");
        let target = self
            .region
            .entities()
            .find(|e| e.name.as_deref() == Some(entity));
        let property = self.catalog.properties().find(|p| p.name == property);
        let found = self.region.resolve(
            &self.catalog,
            target.expect("an entity").id,
            property.expect("a property").id,
        );
        found.expect("known").value.to_string()
    }
}

#[test]
fn adds_up_several_links_on_one_value_even_against_each_other() {
    let world = World::new(WORLD);

    assert_eq!(
        world.pushing_anger("one"),
        [
            ("angry neighbours", "6".into(), vec!["furious", "annoyed"]),
            ("devout district", "-10".into(), vec!["district"]),
            ("martial district", "20".into(), vec!["district"]),
        ]
    );
}

#[test]
fn moves_a_value_towards_the_sum_of_its_pushes() {
    // 20 from the district, -10 from its piety, 6 from the neighbours; a bar leaving zero takes
    // its full speed on the first day.
    assert_eq!(World::new(WORLD).anger_after_a_beat("one"), "16");
}

#[test]
fn averages_every_inhabitant_of_a_place() {
    let world = World::new(&format!("{WORLD}{CROWD}"));

    // Levels of 0, 3 and 1 make 1.333, ten points each.
    let push = world.pushing_anger("district");
    let crowd = push.iter().find(|p| p.0 == "people make their district");

    assert_eq!(
        crowd.map(|p| (p.1.as_str(), p.2.clone())),
        Some(("13.33", vec!["furious", "annoyed", "one"]))
    );
}

fn with_cap(cap: &str) -> String {
    WORLD.replace("max_intensity = 4", cap)
}

#[test]
fn caps_what_one_source_weighs_both_ways() {
    let text = with_cap("max_intensity = 1").replace("piety = 50", "piety = -100");
    let world = World::new(&text);

    let points: Vec<_> = world
        .pushing_anger("one")
        .into_iter()
        .map(|p| p.1)
        .collect();

    // Each neighbour weighs 1 at most, the district -1 for its piety.
    assert_eq!(points, ["3", "5", "5"]);
}

#[test]
fn reads_the_place_where_one_is_when_the_home_says_nothing() {
    let text = WORLD.replace("home = \"district\"\n", "");
    let world = World::new(&text);

    assert_eq!(world.pushing_anger("one").len(), 3);
}

#[test]
fn refuses_rules_written_twice() {
    let again = "[rules]\nlevels = [16, 46, 71, 89]\nresistance = 125\nreactions = [0, 0, 0, 0, 0, 0, 0, 0, 0]\nmax_intensity = 4\nmax_sensitivity = 2\n";
    let mut file = parse(WORLD).expect("well written");
    file.append(parse(again).expect("well written"));

    let refused = compile(&file, &mut IdBook::default());

    assert!(refused.is_err_and(|error| error.to_string() == "`[rules]` is written twice"));
}

#[test]
fn keeps_a_stored_value_that_an_effect_narrows_for_a_while() {
    let calm = "[[effect]]\nname = \"calm\"\nfamily = \"calm\"\ndays = 4\n\
                add_max = { militarism = -80 }\n";
    let text = WORLD.replace("piety = 50 }", "piety = 50 }\neffects = [\"calm\"]");
    let mut world = World::new(&format!("{text}{calm}"));

    let days: Vec<_> = (1..=5)
        .map(|day| world.after_a_beat(day, "district", "militarism"))
        .collect();

    assert_eq!(days, ["20", "20", "20", "90", "90"]);
}

#[test]
fn ends_an_effect_before_it_could_weigh_on_the_day() {
    let calm = "[[effect]]\nname = \"calm\"\nfamily = \"calm\"\ndays = 1\n\
                add = { militarism = -90 }\n";
    let text = WORLD.replace("piety = 50 }", "piety = 50 }\neffects = [\"calm\"]");
    let mut world = World::new(&format!("{text}{calm}"));

    assert_eq!(world.anger_after_a_beat("one"), "16");
}

#[test]
fn caps_how_strongly_a_number_makes_one_react() {
    let will = "[[property]]\nname = \"will\"\nkind = \"number\"\ncarried_by = \"mind\"\n\
                min = 0\nmax = 1000\nspeed = 1\n";
    let text = WORLD
        .replace(
            "properties = [\"anger\"]",
            "properties = [\"anger\", \"will\"]",
        )
        .replace(
            "coefficient = 3\n",
            "coefficient = 3\nsensitivity = \"will\"\n",
        )
        .replace(
            "home = \"district\"\n",
            "home = \"district\"\nvalues = { will = 100 }\n",
        );
    let world = World::new(&format!("{text}{will}"));

    assert_eq!(world.pushing_anger("one")[0].1, "12");
}

#[test]
fn takes_the_settings_of_a_swing_from_the_rules() {
    let text = with_cap("max_intensity = 4\nturn_keeps = 42\nslowest = 7\ncalm_days = 9");
    let file = parse(&text).expect("well written");
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let rules = catalog.rules().expect("rules");

    assert_eq!(
        (rules.turn_keeps, rules.slowest, rules.calm_days),
        (42, 7, 9)
    );
}

#[test]
fn leaves_a_tired_value_5_percent_of_its_pace_unless_the_rules_say_otherwise() {
    let file = parse(WORLD).expect("well written");
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");

    assert_eq!(catalog.rules().expect("rules").slowest, 5);
}
