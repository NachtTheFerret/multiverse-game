use sim::catalog::Catalog;
use sim::id::{Id, RegionId};
use sim::world::World;

use super::*;
use crate::view::{EntityView, ValueView, entity_view, summaries};

// A military district, two people in it, one of whom boils over, and a charm on the other.
const CONTENT: &str = r#"
[rules]
levels = [16, 46, 71, 89]
resistance = 125
reactions = [-200, -150, -100, -50, 0, 50, 100, 150, 200]
max_intensity = 4
max_sensitivity = 2

[[property]]
name = "war"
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
[[property]]
name = "calm"
kind = "number"
carried_by = "mind"
min = 0
max = 100
speed = 1

[[tag]]
name = "alive"

[[profile_type]]
name = "person"
properties = ["anger", "calm"]
[[profile_type]]
name = "place"
properties = ["war"]

[[profile]]
name = "person"
type = "person"
tags = [{ tag = "alive" }]
[[profile]]
name = "place"
type = "place"
[[profile]]
name = "outburst"
type = "person"
parent = "person"
trigger = "boiling"

[[trigger]]
name = "boiling"
when = [{ property = "anger", at_least = 50 }]
wait_days = 7

[[effect]]
name = "charm"
family = "charm"
add = { calm = 4 }
percent = { calm = 10 }

[[effect]]
name = "ward"
family = "ward"
add = { calm = 3 }

[[effect]]
name = "numbness"
family = "numbness"
cut_values = ["calm"]

[[effect]]
name = "salt"
family = "salt"
add = { calm = 1 }
cut = ["iron"]

[[effect]]
name = "iron"
family = "iron"
add = { calm = 1 }
cut = ["salt"]

[[effect]]
name = "holy water"
family = "water"
cut = ["ward"]

[[link]]
name = "war heats"
from = "war"
to = "anger"
coefficient = 20
scope = "contents"
[[link]]
name = "anger spreads"
from = "anger"
to = "anger"
sensitivity = "calm"
coefficient = 3
scope = "contacts"

[[entity]]
name = "barracks"
profile = "place"
values = { war = 90 }
[[entity]]
name = "ann"
profile = "person"
home = "barracks"
location = "barracks"
effects = ["charm"]
values = { calm = 6 }
[[entity]]
name = "cy"
profile = "person"
effects = ["ward", "holy water"]
[[entity]]
name = "di"
profile = "person"
effects = ["ward", "numbness"]
[[entity]]
name = "ed"
profile = "person"
effects = ["salt", "iron"]
[[entity]]
name = "bob"
profile = "person"
home = "barracks"
location = "barracks"
values = { anger = 48, calm = 10 }
"#;

fn world() -> (World, Catalog) {
    world_of(CONTENT)
}

fn world_of(content: &str) -> (World, Catalog) {
    let file = content::parse(content).expect("well written");
    let catalog = content::compile::compile(&file, &mut Default::default()).expect("sound");
    let mut world = World::new(1);
    let now = world.now();
    let region = world.region_mut(RegionId::default());
    content::world::populate(&file, &catalog, region, now).expect("entities");
    (world, catalog)
}

fn view(world: &World, catalog: &Catalog, history: &History, name: &str) -> EntityView {
    let found = summaries(world, catalog)
        .into_iter()
        .find(|e| e.name == name);
    entity_view(world, catalog, history, &found.expect("it").id).expect("seen")
}

fn value<'a>(view: &'a EntityView, name: &str) -> &'a ValueView {
    view.values.iter().find(|v| v.name == name).expect("it")
}

// The world after some days, with its history.
fn after(days: u32) -> (World, Catalog, History) {
    let (mut world, catalog) = world();
    let mut history = History::default();
    history.record(&world, &catalog).expect("readable");
    for _ in 0..days {
        world.pass_day(&catalog).expect("a sound world");
        history.record(&world, &catalog).expect("readable");
    }
    (world, catalog, history)
}

#[test]
fn says_who_pushes_a_value_by_how_much_and_where_to() {
    let (world, catalog, history) = after(0);

    let ann = view(&world, &catalog, &history, "ann");
    let anger = &value(&ann, "anger").movement;

    let [war, neighbours] = &anger.pushes[..] else {
        panic!("two pushes: {:?}", anger.pushes);
    };
    assert_eq!((war.what.as_str(), war.scope), ("war", ScopeView::Contents));
    assert_eq!(war.sources[0].entity.name, "barracks");
    assert_eq!(
        (war.sources[0].value.as_str(), war.weight.as_str()),
        ("90", "4")
    );
    assert_eq!((war.strength.as_str(), war.amount.as_str()), ("20", "80"));
    assert_eq!(war.sensitivity, None);
    assert_eq!(neighbours.scope, ScopeView::Contacts);
    let cares = neighbours.sensitivity.as_ref().expect("calm counts");
    // 6, +4 and +10 %: the value the charm gives is the one that counts.
    assert_eq!(
        (
            cares.name.as_str(),
            cares.value.as_str(),
            cares.factor.as_str()
        ),
        ("calm", "11", "1.1")
    );
    assert_eq!(
        (neighbours.amount.as_str(), anger.total.as_str()),
        ("6.6", "86.6")
    );
    assert_eq!(
        (
            anger.rest.as_str(),
            anger.speed.as_str(),
            anger.target.as_str()
        ),
        ("0", "4", "86.6")
    );
}

#[test]
fn names_the_link_that_pushes() {
    let (world, catalog, history) = after(0);

    let ann = view(&world, &catalog, &history, "ann");

    let pushes = &value(&ann, "anger").movement.pushes;
    let links: Vec<_> = pushes.iter().map(|push| push.link.as_str()).collect();
    assert_eq!(links, ["war heats", "anger spreads"]);
}

#[test]
fn names_the_effect_that_cancels_another() {
    let (world, catalog, history) = after(0);

    let cy = view(&world, &catalog, &history, "cy");

    let [ward] = &value(&cy, "calm").movement.effects[..] else {
        panic!("one effect");
    };
    assert_eq!(ward.status, EffectStatusView::Cut);
    assert_eq!(ward.cut_by, ["holy water"]);
}

#[test]
fn names_the_effect_that_cuts_the_value_under_another() {
    let (world, catalog, history) = after(0);

    let di = view(&world, &catalog, &history, "di");

    let effects = &value(&di, "calm").movement.effects;
    let ward = effects
        .iter()
        .find(|one| one.name == "ward")
        .expect("put on");
    assert_eq!(ward.cut_by, ["numbness"]);
}

#[test]
fn names_each_of_two_effects_that_cancel_each_other() {
    let (world, catalog, history) = after(0);

    let ed = view(&world, &catalog, &history, "ed");

    let effects = &value(&ed, "calm").movement.effects;
    let by = |name| {
        &effects
            .iter()
            .find(|one| one.name == name)
            .expect("put on")
            .cut_by
    };
    assert_eq!(by("salt"), &["iron"]);
    assert_eq!(by("iron"), &["salt"]);
}

#[test]
fn says_what_each_effect_does() {
    let (world, catalog, history) = after(0);

    let ann = view(&world, &catalog, &history, "ann");
    let calm = &value(&ann, "calm").movement;

    let [charm] = &calm.effects[..] else {
        panic!("one effect: {:?}", calm.effects);
    };
    assert_eq!(
        (
            charm.name.as_str(),
            charm.add.as_str(),
            charm.percent.as_str()
        ),
        ("charm", "4", "10")
    );
    assert!(charm.own && charm.profiles.is_empty());
    assert_eq!(charm.status, EffectStatusView::Counted);
    assert_eq!(calm.moment, "6");
}

#[test]
fn names_the_place_an_effect_comes_from_and_says_on_it_that_it_is_for_others() {
    let content = CONTENT.replace(
        "name = \"barracks\"\nprofile = \"place\"",
        "name = \"barracks\"\nprofile = \"place\"\neffects = [\"drums\"]",
    ) + "[[effect]]\nname = \"drums\"\nreaches = \"present\"\nadd = { calm = 2, war = 1 }\n";
    let (world, catalog) = world_of(&content);
    let history = History::default();

    let bob = view(&world, &catalog, &history, "bob");
    let [drums] = &value(&bob, "calm").movement.effects[..] else {
        panic!("one effect");
    };
    assert_eq!(drums.places, ["barracks"]);
    assert!(!drums.own && drums.profiles.is_empty());

    let barracks = view(&world, &catalog, &history, "barracks");
    let [drums] = &value(&barracks, "war").movement.effects[..] else {
        panic!("one effect");
    };
    assert_eq!(drums.status, EffectStatusView::Elsewhere);
    assert!(drums.places.is_empty());
}

#[test]
fn keeps_each_change_of_a_value_and_nothing_else() {
    let (world, catalog, history) = after(3);

    let ann = view(&world, &catalog, &history, "ann");

    let anger = &value(&ann, "anger").movement.history;
    assert_eq!(
        anger.iter().map(|p| p.day).collect::<Vec<_>>(),
        [1, 2, 3, 4]
    );
    assert_eq!(
        anger.last().map(|p| &p.value),
        Some(&value(&ann, "anger").value)
    );
    // A value that stays takes one point.
    assert_eq!(value(&ann, "calm").movement.history.len(), 1);
}

#[test]
fn forgets_the_oldest_change_past_the_most_it_keeps() {
    let (world, catalog) = world();
    let mut history = History::default();
    history.record(&world, &catalog).expect("readable");
    for points in history.changes.values_mut() {
        points.resize(POINTS, (0, Value::from_thousandths(-1)));
    }

    history.record(&world, &catalog).expect("readable");

    assert!(history.changes.values().all(|p| p.len() == POINTS));
}

#[test]
fn shows_the_bound_watched_and_what_happened_because_of_it() {
    let (world, catalog, history) = after(3);

    let ann = view(&world, &catalog, &history, "ann");

    let watched = &value(&ann, "anger").movement.thresholds;
    let [bound] = &watched[..] else {
        panic!("one bound: {watched:?}");
    };
    assert_eq!(
        (bound.act.as_str(), bound.at_least, bound.value.as_str()),
        ("outburst", true, "50")
    );
    assert!(value(&ann, "calm").movement.thresholds.is_empty());
    let [fact] = &ann.facts[..] else {
        panic!("one fact: {:?}", ann.facts);
    };
    assert_eq!(
        (fact.act.as_str(), fact.actor.name.as_str()),
        ("outburst", "bob")
    );
    assert_eq!(fact.because, *watched);
}

#[test]
fn marks_the_curves_of_an_entity_with_what_it_did_alone() {
    let (world, catalog, history) = after(3);

    let ann = view(&world, &catalog, &history, "ann");
    let bob = view(&world, &catalog, &history, "bob");

    assert!(ann.marks.is_empty(), "{:?}", ann.marks);
    assert_eq!(bob.marks, ann.facts);
}

#[test]
fn shows_what_getting_used_to_a_push_takes_off_it() {
    let worn = CONTENT.replace(
        "name = \"war heats\"",
        "name = \"war heats\"\ndays = 1\nlasting = 25",
    );
    let (mut world, catalog) = world_of(&worn);
    world.pass_day(&catalog).expect("a sound world");

    let ann = view(&world, &catalog, &History::default(), "ann");
    let anger = &value(&ann, "anger").movement;

    let war = &anger.pushes[0];
    assert_eq!((war.amount.as_str(), war.worn.as_str()), ("20", "-60"));
    // The total and the target count what is felt, not the fresh push.
    assert_eq!(
        (anger.total.as_str(), anger.target.as_str()),
        ("26.6", "26.6")
    );
}

#[test]
fn says_the_pace_of_this_one_and_not_the_written_one() {
    let paced = CONTENT.replacen(
        "name = \"anger\"",
        "name = \"anger\"\nrise_pace = { property = \"calm\", more = \"slower\" }",
        1,
    );
    let (world, catalog) = world_of(&paced);

    let ann = view(&world, &catalog, &History::default(), "ann");

    assert_eq!(value(&ann, "anger").movement.speed, "3.636");
}

#[test]
fn shows_where_a_risk_starts_as_a_line_that_is_not_a_bound() {
    let risk = "risk_from = 50, risk_to = 100, percent = 100, curve = 1";
    let (world, catalog) = world_of(&CONTENT.replace("at_least = 50", risk));
    let history = History::default();

    let ann = view(&world, &catalog, &history, "ann");

    let [line] = &value(&ann, "anger").movement.thresholds[..] else {
        panic!("one line");
    };
    assert_eq!(
        (line.at_least, line.risk, line.value.as_str()),
        (true, true, "50")
    );
}

#[test]
fn shows_a_risk_that_grows_as_a_value_falls_the_other_way_round() {
    let risk = "risk_from = -50, risk_to = -100, percent = 100";
    let (world, catalog) = world_of(&CONTENT.replace("at_least = 50", risk));

    let ann = view(&world, &catalog, &History::default(), "ann");

    let [line] = &value(&ann, "anger").movement.thresholds[..] else {
        panic!("one line");
    };
    assert_eq!(
        (line.at_least, line.risk, line.value.as_str()),
        (false, true, "-50")
    );
}

#[test]
fn shows_how_a_group_differs_and_what_only_a_part_of_it_has() {
    let group = "[[entity]]\nname = \"mob\"\nprofile = \"person\"\nheadcount = 200\nspread = { anger = { \"2\" = 40 } }\n";
    let (mut world, catalog) = world_of(&format!("{CONTENT}{group}"));
    let history = History::default();
    let mob = view(&world, &catalog, &history, "mob");
    let id = Id::from_bits(mob.id.parse().expect("an identifier"));
    let ward = catalog
        .effects()
        .find(|effect| effect.name == "ward")
        .expect("it");
    let now = world.now();
    world
        .region_mut(RegionId::default())
        .put_effect(&catalog, id, ward.id, Some(25), now)
        .expect("a known effect");

    let mob = view(&world, &catalog, &history, "mob");

    let shown = mob.group.expect("a group");
    assert_eq!(shown.members, 200);
    let anger = &shown.bars[0];
    let counts: Vec<_> = anger.temperaments.iter().map(|each| each.count).collect();
    assert_eq!((counts, anger.segments.iter().sum()), (vec![160, 40], 200));
    let split = anger.split.as_ref().expect("a world that splits groups");
    assert_eq!((split.needed, split.below, split.full), (50, 0, false));
    let [ward] = &shown.partial_effects[..] else {
        panic!("{:?}", shown.partial_effects);
    };
    assert_eq!(
        (ward.name.as_str(), ward.percent.as_str()),
        ("ward", "12.50")
    );
}
