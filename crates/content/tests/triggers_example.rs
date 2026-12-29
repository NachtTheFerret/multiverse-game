//! The worked example of a threshold, written as content files: anger pushed by a district
//! crosses 70, a fact is noted the next day, and the act waits before it can happen again.

use content::compile::{IdBook, compile};
use content::parse;
use content::world::populate;
use sim::catalog::Catalog;
use sim::id::RegionId;
use sim::region::Region;
use sim::time::{GameTime, SECONDS_PER_DAY};

const BASE: &str = r#"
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
name = "anger"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 4

[[tag]]
name = "watched"

[[profile_type]]
name = "character"
properties = ["anger"]
[[profile_type]]
name = "place"
properties = ["militarism"]
[[profile_type]]
name = "act"
properties = []

[[profile]]
name = "person"
type = "character"
[[profile]]
name = "hothead"
type = "character"
parent = "person"
effects = ["rage"]
[[profile]]
name = "place"
type = "place"
[[profile]]
name = "act"
type = "act"
[[profile]]
name = "outburst"
type = "act"
parent = "act"
trigger = "boiling over"
effects = ["outburst"]

[[trigger]]
name = "boiling over"
when = [{ property = "anger", at_least = 70 }]
wait_days = 7

[[effect]]
name = "rage"
family = "rage"
add = { anger = 1 }

[[link]]
name = "martial district"
from = "militarism"
to = "anger"
coefficient = 20
scope = "contents"

[[entity]]
name = "district"
profile = "place"
values = { militarism = 90 }

[[entity]]
name = "one"
profile = "person"
home = "district"
location = "district"

[[entity]]
name = "neighbour"
profile = "person"
location = "district"
"#;

// What the act does, written by each test.
fn outburst(actions: &str) -> String {
    format!(
        "{BASE}\n[[effect]]\nname = \"outburst\"\nfamily = \"outburst\"\nactions = [{actions}]\n"
    )
}

struct World {
    catalog: Catalog,
    region: Region,
    day: u64,
}

impl World {
    fn new(text: &str) -> Self {
        let file = parse(text).expect("well written");
        let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
        let mut region = Region::new(RegionId::default(), GameTime::START);
        populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
        Self {
            catalog,
            region,
            day: 0,
        }
    }

    fn until_day(&mut self, day: u64) -> &mut Self {
        while self.day < day {
            self.day += 1;
            let now = GameTime::from_seconds(self.day * SECONDS_PER_DAY);
            self.region
                .beat(&self.catalog, now, 7)
                .expect("a sound region");
        }
        self
    }

    fn read(&self, entity: &str, property: &str) -> String {
        let entity = self
            .region
            .entities()
            .find(|e| e.name.as_deref() == Some(entity));
        let property = self.catalog.properties().find(|p| p.name == property);
        let found = self.region.resolve(
            &self.catalog,
            entity.expect("an entity").id,
            property.expect("a property").id,
        );
        found.expect("known").value.to_string()
    }

    // The day and the actor of each fact.
    fn facts(&self) -> Vec<(u64, String)> {
        self.region
            .facts()
            .map(|fact| {
                let actor = self.region.entities().find(|e| e.id == fact.actor_id);
                let name = actor.and_then(|e| e.name.clone()).expect("named");
                (fact.at.seconds() / SECONDS_PER_DAY, name)
            })
            .collect()
    }
}

fn days_of_one(world: &World) -> Vec<u64> {
    let facts = world.facts().into_iter();
    facts.filter(|f| f.1 == "one").map(|f| f.0).collect()
}

#[test]
fn notes_a_fact_the_day_after_the_threshold_and_waits_before_the_next() {
    let mut world = World::new(&outburst(""));

    assert_eq!(world.until_day(26).read("one", "anger"), "71.33");
    assert_eq!(days_of_one(&world), Vec::<u64>::new());
    assert_eq!(days_of_one(world.until_day(33)), [27]);
    assert_eq!(days_of_one(world.until_day(41)), [27, 34, 41]);
}

#[test]
fn never_happens_without_luck() {
    let mut world = World::new(&outburst("").replace("wait_days", "chance = 0\nwait_days"));

    assert!(world.until_day(60).facts().is_empty());
}

#[test]
fn draws_the_same_luck_for_the_same_world() {
    let text = outburst("").replace("wait_days = 7", "chance = 30\nwait_days = 0");
    let mut first = World::new(&text);
    let mut second = World::new(&text);

    let facts = first.until_day(60).facts();

    assert_eq!(facts, second.until_day(60).facts());
    // Some days, not all of the thirty-odd the threshold holds.
    assert!((2..30).contains(&days_of_one(&first).len()), "{facts:?}");
}

#[test]
fn moves_a_bar_for_a_while_or_for_good() {
    let mut passing = World::new(&outburst("{ change = \"anger\", by = -50 }"));
    let mut lasting = World::new(&outburst(
        "{ change = \"anger\", by = -50, lasting = true }",
    ));

    // The same drop on day 27; only the lasting one moves where the value goes back to.
    let dropped = passing.until_day(27).read("one", "anger");

    assert_eq!(dropped, lasting.until_day(27).read("one", "anger"));
    assert_eq!(rest(&passing, "one"), "0");
    assert_eq!(rest(&lasting, "one"), "-50");
}

fn rest(world: &World, entity: &str) -> String {
    let entity = world
        .region
        .entities()
        .find(|e| e.name.as_deref() == Some(entity));
    let anger = world.catalog.properties().find(|p| p.name == "anger");
    let found = world.region.resolve(
        &world.catalog,
        entity.expect("an entity").id,
        anger.expect("anger").id,
    );
    found.expect("known").rest.to_string()
}

#[test]
fn acts_on_everyone_present_who_has_the_tag() {
    let actions = "{ on = \"present\", add_tag = \"watched\" }, \
                   { on = \"present\", with_tag = \"watched\", change = \"anger\", by = -100 }";
    let mut world = World::new(&outburst(actions));

    world.until_day(27);

    assert_eq!(world.read("one", "anger"), world.read("neighbour", "anger"));
    assert!(world.read("neighbour", "anger").starts_with('-'));
}

#[test]
fn adds_a_profile_at_its_degree() {
    let text = outburst("{ add_profile = \"hothead\", degree = 30 }");
    let mut world = World::new(&text);
    let before = world.until_day(27).read("one", "anger");

    // 30 % of the point the effect of the profile adds.
    let without = World::new(&outburst("")).until_day(27).read("one", "anger");

    let difference = |a: &str, b: &str| a.parse::<f64>().unwrap() - b.parse::<f64>().unwrap();
    assert!(
        (difference(&before, &without) - 0.3).abs() < 1e-9,
        "{before} {without}"
    );
}

#[test]
fn does_all_of_an_effect_or_none_of_it() {
    // The second action fails: militarism is not a property of a person.
    let actions = "{ change = \"anger\", by = -50 }, { change = \"militarism\", by = 1 }";
    let mut world = World::new(&outburst(actions));

    world.until_day(27);

    assert_eq!(days_of_one(&world), [27]);
    let without = World::new(&outburst("")).until_day(27).read("one", "anger");
    assert_eq!(world.read("one", "anger"), without);
}

#[test]
fn records_the_fact_that_caused_the_next_one() {
    // The outburst of one angers the neighbour past a second threshold.
    let text = outburst("{ on = \"present\", change = \"anger\", by = 20 }")
        + "[[trigger]]\nname = \"fury\"\nwhen = [{ property = \"anger\", at_least = 85 }]\n\
           wait_days = 100\n[[profile]]\nname = \"fury\"\ntype = \"act\"\nparent = \"act\"\n\
           trigger = \"fury\"\n";
    let mut world = World::new(&text);
    world.until_day(30);

    let facts: Vec<_> = world.region.facts().collect();
    let caused = facts
        .iter()
        .filter_map(|fact| fact.cause_id)
        .collect::<Vec<_>>();

    assert!(!caused.is_empty(), "{facts:?}");
    assert!(
        caused
            .iter()
            .all(|cause| facts.iter().any(|f| f.id == *cause))
    );
}

#[test]
fn puts_and_takes_away_effects_tags_and_profiles() {
    let extra = "[[effect]]\nname = \"calm\"\nfamily = \"calm\"\nadd = { anger = -10 }\n";
    let given = outburst(
        "{ put_effect = \"calm\" }, { add_tag = \"watched\" }, { add_profile = \"hothead\" }",
    ) + extra;
    let taken = outburst(
        "{ put_effect = \"calm\" }, { add_tag = \"watched\" }, { add_profile = \"hothead\" }, \
         { remove_effect = \"calm\" }, { remove_tag = \"watched\" }, \
         { remove_profile = \"hothead\" }",
    ) + extra;

    let held = |text: &str| {
        let mut world = World::new(text);
        world.until_day(27);
        let one = world
            .region
            .entities()
            .find(|e| e.name.as_deref() == Some("one"))
            .expect("one")
            .id;
        let effects = world.region.effects(&world.catalog, one).expect("known");
        let tags = world.region.tags(&world.catalog, one).expect("known");
        (effects.len(), tags.len())
    };

    // The calm, and the rage of the added profile.
    assert_eq!(held(&given), (2, 1));
    assert_eq!(held(&taken), (0, 0));
}

#[test]
fn changes_the_place_of_the_actor() {
    let mut world = World::new(&outburst(
        "{ on = \"place\", change = \"militarism\", by = -90, lasting = true }",
    ));

    // Both people of the district boil over, and each takes 90 away from it.
    assert_eq!(world.until_day(27).read("district", "militarism"), "-90");
}

#[test]
fn tests_a_tag_and_the_place_of_the_actor() {
    let when = |conditions: &str| {
        let text = outburst("").replace("{ property = \"anger\", at_least = 70 }", conditions);
        let mut world = World::new(&text);
        world.until_day(2);
        world.facts().len()
    };

    // A tag alone says who: the district lacks it too, with its two people.
    assert_eq!(when("{ lacks = \"watched\" }"), 3);
    assert_eq!(when("{ has = \"watched\" }"), 0);
    assert_eq!(
        when("{ on = \"place\", property = \"militarism\", at_least = 90 }"),
        2
    );
    assert_eq!(
        when("{ on = \"place\", property = \"militarism\", at_most = 89 }"),
        0
    );
}

#[test]
fn starts_an_entity_with_an_added_profile_at_its_degree() {
    let text = outburst("").replace(
        "name = \"neighbour\"\n",
        "name = \"neighbour\"\nprofiles = [{ name = \"hothead\", degree = 30 }]\n",
    );

    assert_eq!(World::new(&text).read("neighbour", "anger"), "0.3");
}

#[test]
fn refuses_an_action_or_a_condition_that_does_not_say_one_thing() {
    let refused = |text: String| {
        let file = parse(&text).expect("well written");
        let found = compile(&file, &mut IdBook::default());
        found.expect_err("refused").to_string()
    };
    let unclear = "`outburst`: an action does one thing, and a condition tests one thing";

    for action in [
        "{ }",
        "{ add_tag = \"watched\", remove_tag = \"watched\" }",
        "{ add_tag = \"watched\", degree = 30 }",
    ] {
        assert_eq!(refused(outburst(action)), unclear, "{action}");
    }
    let both = outburst("").replace("at_least = 70 }", "at_least = 70, at_most = 80 }");
    assert_eq!(refused(both), unclear.replace("outburst", "boiling over"));
}
