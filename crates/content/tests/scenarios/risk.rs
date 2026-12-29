//! A crisis comes at a risk that grows with a value, whatever the property, and the person
//! sways it.

use crate::world::World;

// Ana, the district pushing her anger.
fn district(risk: &str, vigour: i64) -> World {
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
when = [{{ property = "anger", {risk}, less_with = "vigour" }}]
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
    World::new(&scenario)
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
