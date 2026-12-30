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

    assert_eq!(world.until_day(87).read("one", "anger"), "70.165");
    assert_eq!(days_of_one(&world), Vec::<u64>::new());
    assert_eq!(days_of_one(world.until_day(94)), [88]);
    assert_eq!(days_of_one(world.until_day(102)), [88, 95, 102]);
}

#[test]
fn never_happens_without_luck() {
    let mut world = World::new(&outburst("").replace("wait_days", "chance = 0\nwait_days"));

    assert!(world.until_day(121).facts().is_empty());
}

#[test]
fn draws_the_same_luck_for_the_same_world() {
    let text = outburst("").replace("wait_days = 7", "chance = 30\nwait_days = 0");
    let mut first = World::new(&text);
    let mut second = World::new(&text);

    let facts = first.until_day(121).facts();

    assert_eq!(facts, second.until_day(121).facts());
    // Some days, not all of the thirty-odd the threshold holds.
    assert!((2..30).contains(&days_of_one(&first).len()), "{facts:?}");
}

#[test]
fn moves_a_bar_for_a_while_or_for_good() {
    let mut passing = World::new(&outburst("{ change = \"anger\", by = -50 }"));
    let mut lasting = World::new(&outburst(
        "{ change = \"anger\", by = -50, lasting = true }",
    ));

    // The same drop on day 88; only the lasting one moves where the value goes back to.
    let dropped = passing.until_day(88).read("one", "anger");

    // The day then takes each a share of its own way: the one that stays has further to go down.
    let stayed = lasting.until_day(88).read("one", "anger");
    let number = |value: &str| value.parse::<f64>().expect("a number");
    assert!(number(&dropped) < 30.0 && number(&stayed) <= number(&dropped));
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

    world.until_day(88);

    assert_eq!(world.read("one", "anger"), world.read("neighbour", "anger"));
    assert!(world.read("neighbour", "anger").starts_with('-'));
}

#[test]
fn adds_a_profile_at_its_degree() {
    let text = outburst("{ add_profile = \"hothead\", degree = 30 }");
    let mut world = World::new(&text);
    let before = world.until_day(88).read("one", "anger");

    // 30 % of the point the effect of the profile adds.
    let without = World::new(&outburst("")).until_day(88).read("one", "anger");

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

    world.until_day(88);

    assert_eq!(days_of_one(&world), [88]);
    let without = World::new(&outburst("")).until_day(88).read("one", "anger");
    assert_eq!(world.read("one", "anger"), without);
}

#[test]
fn forgets_getting_used_to_an_effect_that_fails() {
    let actions = |wears: &str| {
        format!("{{ change = \"anger\", by = -50{wears} }}, {{ change = \"militarism\", by = 1 }}")
    };
    let wears = ", wears = { times = 5, lasting = 10, recover_days = 60 }";
    let mut used = World::new(&outburst(&actions(wears)));
    let mut plain = World::new(&outburst(&actions("")));

    used.until_day(88);
    plain.until_day(88);

    let left = |world: &World| sim::photo::take_region(&world.region);
    assert!(
        left(&used) == left(&plain),
        "something is left of the failed effect"
    );
}

#[test]
fn records_the_fact_that_caused_the_next_one() {
    // The outburst of one angers the neighbour past a second threshold.
    let text = outburst("{ on = \"present\", change = \"anger\", by = 20 }")
        + "[[trigger]]\nname = \"fury\"\nwhen = [{ property = \"anger\", at_least = 85 }]\n\
           wait_days = 100\n[[profile]]\nname = \"fury\"\ntype = \"act\"\nparent = \"act\"\n\
           trigger = \"fury\"\n";
    let mut world = World::new(&text);
    world.until_day(91);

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
    // A cause always happened before: what happens later the same day cannot be one.
    for fact in &facts {
        if let Some(cause) = fact.cause_id {
            let before = facts.iter().any(|f| f.id == cause && f.at < fact.at);
            assert!(before, "{facts:?}");
        }
    }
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
        world.until_day(88);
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

    // Both people of the district boil over: together they weigh as 1.383 of them, and take
    // that many times 90 away from it.
    assert_eq!(world.until_day(88).read("district", "militarism"), "-34.47");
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

// Anger starts at 80, over the threshold, so the act is noted on day 1 and done on day 2.
fn angry(actions: &str) -> String {
    outburst(actions)
        .replace("coefficient = 20", "coefficient = 0")
        .replace(
            "home = \"district\"\nlocation = \"district\"",
            "location = \"district\"\nvalues = { anger = 80 }",
        )
}

#[test]
fn includes_the_bound_of_at_most() {
    let text = angry("").replace("at_least = 70", "at_most = 80");

    assert_eq!(days_of_one(World::new(&text).until_day(2)), [2]);
}

#[test]
fn reads_the_tags_of_the_place_for_a_condition_on_it() {
    let watched = |conditions: &str| {
        let text = angry("")
            .replace(
                "name = \"place\"\ntype = \"place\"",
                "name = \"place\"\ntype = \"place\"\ntags = [{ tag = \"watched\" }]",
            )
            .replace("{ property = \"anger\", at_least = 70 }", conditions);
        days_of_one(World::new(&text).until_day(2))
    };
    let person = "{ property = \"anger\", at_least = 70 }, ";

    assert_eq!(
        watched(&format!("{person}{{ on = \"place\", has = \"watched\" }}")),
        [2]
    );
    assert!(
        watched(&format!(
            "{person}{{ on = \"place\", lacks = \"watched\" }}"
        ))
        .is_empty()
    );
}

#[test]
fn keeps_a_changed_value_within_its_limits() {
    let mut world = World::new(&angry("{ change = \"anger\", by = 500, lasting = true }"));

    world.until_day(2);

    assert_eq!(rest(&world, "one"), "100");
    assert!(world.read("one", "anger").parse::<f64>().expect("a number") <= 100.0);
}

#[test]
fn keeps_a_changed_number_changed() {
    let number = "[[property]]\nname = \"will\"\nkind = \"number\"\ncarried_by = \"mind\"\n\
                  min = 0\nmax = 100\nspeed = 50\n";
    let text = angry("{ change = \"will\", by = 5 }").replace(
        "properties = [\"anger\"]",
        "properties = [\"anger\", \"will\"]",
    );
    let mut world = World::new(&format!("{text}{number}"));

    assert_eq!(world.until_day(8).read("one", "will"), "5");
}

#[test]
fn reaches_the_others_present_and_only_those_with_the_tag() {
    let calm = "{ on = \"present\", change = \"anger\", by = -50, lasting = true }";
    let tagged = "{ on = \"present\", with_tag = \"watched\", change = \"anger\", by = -50, \
                  lasting = true }";

    let mut all = World::new(&angry(calm));
    let mut none = World::new(&angry(tagged));

    // Only one is angry enough to act; the neighbour is reached all the same.
    assert_eq!(rest(all.until_day(2), "neighbour"), "-50");
    assert_eq!(rest(none.until_day(2), "neighbour"), "0");
}

#[test]
fn leaves_out_of_a_crowd_those_a_deed_does_not_concern() {
    let text = angry("{ on = \"present\", change = \"anger\", by = -50, lasting = true }")
        + "[[entity]]\nname = \"stall\"\nprofile = \"place\"\nlocation = \"district\"\n";
    let mut world = World::new(&text);

    assert_eq!(rest(world.until_day(2), "neighbour"), "-50");
}

#[test]
fn puts_the_modifiers_of_an_act_on_the_actor() {
    let text = angry("").replace(
        "name = \"outburst\"\nfamily = \"outburst\"",
        "name = \"outburst\"\nfamily = \"outburst\"\nadd = { anger = 5 }",
    );
    let mut world = World::new(&text);

    assert_eq!(world.until_day(2).read("one", "anger"), "85");
}

#[test]
fn does_each_effect_of_an_act_whatever_the_others_do() {
    let broken = "[[effect]]\nname = \"broken\"\nfamily = \"broken\"\n\
                  actions = [{ change = \"militarism\", by = 1 }]\n";
    let text = angry("{ add_tag = \"watched\" }").replace(
        "effects = [\"outburst\"]",
        "effects = [\"broken\", \"outburst\"]",
    );
    let mut world = World::new(&format!("{text}{broken}"));

    assert_eq!(tags_of(world.until_day(2), "one"), 1);
}

#[test]
fn brings_the_effects_of_the_parents_of_an_act() {
    let text = angry("{ add_tag = \"watched\" }")
        .replace(
            "trigger = \"boiling over\"\neffects = [\"outburst\"]",
            "trigger = \"boiling over\"",
        )
        .replace(
            "name = \"act\"\ntype = \"act\"\n",
            "name = \"act\"\ntype = \"act\"\n[[profile]]\nname = \"violent\"\ntype = \"act\"\n\
             parent = \"act\"\neffects = [\"outburst\"]\n",
        )
        .replace("parent = \"act\"\ntrigger", "parent = \"violent\"\ntrigger");
    let mut world = World::new(&text);

    assert_eq!(tags_of(world.until_day(2), "one"), 1);
}

fn tags_of(world: &World, entity: &str) -> usize {
    let id = entity_id(world, entity);
    world.region.tags(&world.catalog, id).expect("known").len()
}

fn entity_id(world: &World, name: &str) -> sim::id::Id<sim::region::entity::Entity> {
    let found = world
        .region
        .entities()
        .find(|e| e.name.as_deref() == Some(name));
    found.expect("an entity").id
}

#[test]
fn names_the_fact_that_put_the_effect_that_caused_it() {
    let calm = "[[effect]]\nname = \"calm\"\nfamily = \"calm\"\nadd = { anger = -20 }\n\
                [[trigger]]\nname = \"relief\"\nwhen = [{ property = \"anger\", at_most = 70 }]\n\
                wait_days = 100\n[[profile]]\nname = \"relief\"\ntype = \"act\"\n\
                parent = \"act\"\ntrigger = \"relief\"\n";
    let text = angry("{ put_effect = \"calm\" }") + calm;
    let mut world = World::new(&text);
    world.until_day(3);

    let one = entity_id(&world, "one");
    let facts: Vec<_> = world.region.facts().filter(|f| f.actor_id == one).collect();

    assert_eq!(facts.len(), 2, "{facts:?}");
    assert_eq!(facts[1].cause_id, Some(facts[0].id));
}

#[test]
fn finds_the_cause_of_a_condition_on_the_place_at_the_place() {
    let quiet = "[[trigger]]\nname = \"quiet\"\n\
                 when = [{ on = \"place\", property = \"militarism\", at_most = 85 }]\n\
                 wait_days = 100\n[[profile]]\nname = \"quiet\"\ntype = \"act\"\n\
                 parent = \"act\"\ntrigger = \"quiet\"\n";
    let text = angry("{ on = \"place\", change = \"militarism\", by = -10, lasting = true }");
    let mut world = World::new(&format!("{text}{quiet}"));
    world.until_day(3);

    let one = entity_id(&world, "one");
    let facts: Vec<_> = world.region.facts().filter(|f| f.actor_id == one).collect();

    assert_eq!(facts.len(), 2, "{facts:?}");
    assert_eq!(facts[1].cause_id, Some(facts[0].id));
}

#[test]
fn takes_a_degree_without_forgetting_since_when() {
    let mut world = World::new(&angry(""));
    let one = entity_id(&world, "one");
    let hothead = world
        .catalog
        .profiles()
        .find(|p| p.name == "hothead")
        .expect("a profile")
        .id;
    let day = |d| GameTime::from_seconds(d * SECONDS_PER_DAY);
    let region = &mut world.region;
    let refused = region.add_profile_at(&world.catalog, one, hothead, 101, day(1));
    assert!(refused.is_err(), "{refused:?}");

    region
        .add_profile_at(&world.catalog, one, hothead, 30, day(1))
        .expect("a degree");
    region
        .add_profile(&world.catalog, one, hothead, day(2))
        .expect("already there");
    let kept = region.effects(&world.catalog, one).expect("known");
    assert_eq!(kept[0].degree, 30);
    region
        .add_profile_at(&world.catalog, one, hothead, 40, day(3))
        .expect("another degree");

    let effects = region.effects(&world.catalog, one).expect("known");
    let rage: Vec<_> = effects.iter().map(|e| (e.degree, e.since)).collect();
    assert_eq!(rage, [(40, day(1))]);
}

#[test]
fn refuses_what_an_action_or_a_condition_would_silently_drop() {
    let refused = |text: String| {
        let file = parse(&text).expect("well written");
        compile(&file, &mut IdBook::default()).is_err()
    };

    for action in [
        "{ add_profile = \"hothead\", degree = 150 }",
        "{ change = \"anger\", add_tag = \"watched\" }",
        "{ add_tag = \"watched\", by = 5 }",
        "{ add_tag = \"watched\", lasting = true }",
    ] {
        assert!(refused(outburst(action)), "{action}");
    }
    let lacks = outburst("").replace("at_least = 70 }", "at_least = 70, lacks = \"watched\" }");
    assert!(refused(lacks));
    let both = outburst("").replace(
        "{ property = \"anger\", at_least = 70 }",
        "{ has = \"watched\", lacks = \"watched\" }",
    );
    assert!(refused(both));
}

#[test]
fn stores_a_changed_value_within_its_limits() {
    let number = "[[property]]\nname = \"will\"\nkind = \"number\"\ncarried_by = \"mind\"\n\
                  min = 0\nmax = 100\nspeed = 50\n[[effect]]\nname = \"open\"\nfamily = \"open\"\n\
                  add_max = { will = 1000 }\n";
    let text = angry("{ change = \"will\", by = 500 }").replace(
        "properties = [\"anger\"]",
        "properties = [\"anger\", \"will\"]",
    );
    let mut world = World::new(&format!("{text}{number}"));
    world.until_day(2);
    let one = entity_id(&world, "one");
    let open = world.catalog.effects().find(|e| e.name == "open");
    let open = open.expect("an effect").id;

    // An effect that opens the way later shows what was really stored.
    let now = GameTime::from_seconds(2 * SECONDS_PER_DAY);
    world
        .region
        .add_effect(&world.catalog, one, open, now)
        .expect("a known effect");

    let will = world.catalog.properties().find(|p| p.name == "will");
    let will = will.expect("a property").id;
    let found = world.region.resolve(&world.catalog, one, will);
    let found = found.expect("known");
    assert_eq!(
        [found.value, found.rest].map(|value| value.to_string()),
        ["100", "100"]
    );
}

#[test]
fn names_the_latest_of_several_causes() {
    let more = "[[property]]\nname = \"fear\"\nkind = \"bar\"\ncarried_by = \"mind\"\nmin = -100\n\
                max = 100\nspeed = 4\n\
                [[effect]]\nname = \"fright\"\nfamily = \"fright\"\n\
                actions = [{ change = \"fear\", by = 50, lasting = true }]\n\
                [[trigger]]\nname = \"scare\"\nwhen = [{ property = \"anger\", at_most = 70 }]\n\
                wait_days = 100\n[[profile]]\nname = \"scare\"\ntype = \"act\"\nparent = \"act\"\n\
                trigger = \"scare\"\neffects = [\"fright\"]\n\
                [[trigger]]\nname = \"panic\"\nwhen = [{ property = \"anger\", at_most = 70 }, \
                { property = \"fear\", at_least = 40 }]\nwait_days = 100\n\
                [[profile]]\nname = \"panic\"\ntype = \"act\"\nparent = \"act\"\n\
                trigger = \"panic\"\n";
    let text = angry("{ change = \"anger\", by = -30, lasting = true }").replace(
        "properties = [\"anger\"]",
        "properties = [\"anger\", \"fear\"]",
    );
    let mut world = World::new(&format!("{text}{more}"));
    world.until_day(6);
    let one = entity_id(&world, "one");

    let facts: Vec<_> = world.region.facts().filter(|f| f.actor_id == one).collect();

    // Anger falls (first fact), which scares (second), which panics, naming the second.
    assert_eq!(facts.len(), 3, "{facts:?}");
    assert_eq!(facts[2].cause_id, Some(facts[1].id));
}

#[test]
fn keeps_a_value_within_reach_before_a_later_action_widens_it() {
    let number = "[[property]]\nname = \"will\"\nkind = \"number\"\ncarried_by = \"mind\"\n\
                  min = 0\nmax = 100\nspeed = 50\n[[effect]]\nname = \"open\"\nfamily = \"open\"\n\
                  add_max = { will = 1000 }\n";
    let text = angry("{ change = \"will\", by = 500 }, { put_effect = \"open\" }").replace(
        "properties = [\"anger\"]",
        "properties = [\"anger\", \"will\"]",
    );
    let mut world = World::new(&format!("{text}{number}"));

    assert_eq!(world.until_day(2).read("one", "will"), "100");
}

#[test]
fn does_the_effects_of_an_act_that_is_the_root_of_its_type() {
    let text = angry("{ add_tag = \"watched\" }")
        .replace("name = \"act\"\ntype = \"act\"\n", "name = \"act\"\ntype = \"act\"\ntrigger = \"boiling over\"\neffects = [\"outburst\"]\n")
        .replace(
            "trigger = \"boiling over\"\neffects = [\"outburst\"]\n\n[[trigger]]",
            "\n[[trigger]]",
        );
    let mut world = World::new(&text);

    assert_eq!(tags_of(world.until_day(2), "one"), 1);
}

#[test]
fn notes_who_gave_a_profile_and_a_tag() {
    let actions = "{ on = \"present\", add_profile = \"hothead\", degree = 30 }, \
                   { on = \"present\", add_tag = \"watched\" }";
    let mut world = World::new(&outburst(actions));

    world.until_day(88);

    let actors: Vec<_> = world.region.facts().map(|fact| fact.actor_id).collect();
    let target = world
        .region
        .entities()
        .find(|entity| entity.name.as_deref() == Some("neighbour"))
        .expect("the neighbour")
        .id;
    let origin = world
        .region
        .added_profiles(target)
        .next()
        .expect("a profile")
        .1
        .origin_id;
    assert!(
        origin.is_some_and(|origin| actors.contains(&origin)),
        "{origin:?}"
    );
    let watched = world.catalog.tags().find(|tag| tag.name == "watched");
    let written = world
        .region
        .own_tag(target, watched.expect("the tag").id)
        .expect("written on the neighbour");
    assert!(
        written
            .cause_id
            .is_some_and(|cause| actors.contains(&cause)),
        "{written:?}"
    );
}
