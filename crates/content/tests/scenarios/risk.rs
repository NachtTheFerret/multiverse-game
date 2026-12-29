//! A crisis comes at a risk that grows with a value, whatever the property, and the person
//! sways it.

use content::ContentError;

use crate::world::World;

// Ana, the district pushing her anger.
fn district(risk: &str, vigour: i64) -> World {
    district_with(risk, "less_with", vigour, "")
}

// The same, the vigour swaying the risk either way, under one more rule of the world.
fn district_with(risk: &str, sway: &str, vigour: i64, rule: &str) -> World {
    let scenario = format!(
        r#"
[[link]]
name = "garrison"
from = "militarism"
to = "anger"
coefficient = 20
scope = "contents"

[[effect]]
name = "spent"
family = "spent"
actions = [{{ change = "anger", by = -50 }}]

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
when = [{{ property = "anger", {risk}, {sway} = "vigour" }}]
wait_days = 0

[[entity]]
name = "district"
profile = "place"
values = {{ militarism = 90 }}

[[entity]]
name = "ana"
profile = "person"
home = "district"
values = {{ vigour = {vigour} }}
"#
    );
    let rules = format!("resistance = 125\n{rule}");
    World::with_rules(&scenario, &[("resistance = 125", &rules)])
}

fn happened(world: &World) -> bool {
    let ana = world.id("ana");
    world.region.facts().any(|fact| fact.actor_id == ana)
}

// Days until the act happens to her.
fn first(risk: &str, vigour: i64) -> u32 {
    district(risk, vigour).days_until(happened)
}

const LIKELY: &str = "risk_from = 30, risk_to = 100, percent = 40";

#[test]
fn comes_later_to_a_strong_will_than_to_a_weak_one() {
    let (weak, strong) = (first(LIKELY, 5), first(LIKELY, 40));

    assert!(weak < strong, "weak {weak}, strong {strong}");
}

#[test]
fn never_comes_before_the_value_where_the_risk_starts() {
    // Anger never passes 80, short of the 90 where this risk starts.
    let mut world = district("risk_from = 90, risk_to = 100, percent = 100", 10);

    world.pass_days(700);

    assert!(!happened(&world));
}

#[test]
fn comes_sooner_to_those_who_have_more_of_what_feeds_it() {
    let risk = LIKELY.replace("percent = 40", "percent = 10");
    let fed = |vigour| {
        let mut world = district_with(&risk, "more_with", vigour, "");
        world.days_until(happened)
    };

    assert!(fed(40) < fed(5), "{} {}", fed(40), fed(5));
}

#[test]
fn sways_a_risk_no_further_than_the_world_allows() {
    let held = |vigour| {
        let rules = "risk_ratio = [100, 100]";
        district_with(LIKELY, "less_with", vigour, rules).days_until(happened)
    };

    assert_eq!(held(5), held(40));
}

#[test]
fn refuses_a_risk_said_by_halves_or_mixed_with_a_bound() {
    for condition in [
        "risk_from = 30, percent = 40",
        "risk_from = 30, risk_to = 100",
        "percent = 40",
        "risk_from = 30, risk_to = 100, percent = 40, at_least = 5",
        "risk_from = 30, risk_to = 100, percent = 40, more_with = \"vigour\", less_with = \"vigour\"",
    ] {
        let text = format!(
            "[[property]]\nname = \"anger\"\nkind = \"bar\"\ncarried_by = \"mind\"\nmin = -100\nmax = 100\nspeed = 4\n\
             [[property]]\nname = \"vigour\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 100\nspeed = 1\n\
             [[trigger]]\nname = \"brim\"\nwhen = [{{ property = \"anger\", {condition} }}]\nwait_days = 0\n"
        );
        let file = content::parse(&text).expect("well written");

        let refused = content::compile::compile(&file, &mut Default::default());

        assert!(
            matches!(refused, Err(ContentError::Unclear(_))),
            "{condition}: {refused:?}"
        );
    }
}
