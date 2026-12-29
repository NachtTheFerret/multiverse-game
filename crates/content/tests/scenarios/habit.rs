//! An act done again and again is felt less and less, by each of those it is done to, and
//! comes back when it stops.

use crate::world::World;

// A vigil every few days, raising the piety of everyone at the district for good.
fn vigils(wears: &str) -> String {
    format!(
        r#"
[[profile_type]]
name = "act"
properties = []

[[profile]]
name = "act"
type = "act"

[[profile]]
name = "vigil"
type = "act"
parent = "act"
trigger = "bell"
effects = ["comfort"]

[[trigger]]
name = "bell"
when = [{{ property = "vigour", at_least = 40 }}]
wait_days = 5

[[effect]]
name = "comfort"
actions = [{{ on = "present", change = "piety", by = 10, lasting = true{wears} }}]

[[entity]]
name = "district"
profile = "place"

[[entity]]
name = "priest"
profile = "person"
location = "district"
values = {{ vigour = 50 }}

[[entity]]
name = "ana"
profile = "person"
location = "district"
"#
    )
}

fn piety_after(days: u32, wears: &str) -> f64 {
    let mut world = World::new(&vigils(wears));
    world.pass_days(days);
    world.number("ana", "piety")
}

const WORN: &str = ", wears = { times = 5, lasting = 10, recover_days = 60 }";

#[test]
fn moves_less_and_less_what_is_done_again_and_again() {
    // Twenty vigils of 10 points: up to the bound in full, well short of it once used to them.
    let (full, worn) = (piety_after(100, ""), piety_after(100, WORN));

    assert!(worn < full - 30.0, "worn {worn}, full {full}");
    assert!(worn > 40.0, "{worn}");
}

#[test]
fn is_felt_in_full_the_first_time() {
    assert!((piety_after(3, WORN) - piety_after(3, "")).abs() < f64::EPSILON);
}

#[test]
fn is_forgotten_sooner_by_those_who_recover_sooner() {
    let quick = ", wears = { times = 5, lasting = 10, recover_days = 1 }";

    assert!(piety_after(100, quick) > piety_after(100, WORN));
}

#[test]
fn refuses_wear_said_by_halves_or_out_of_bounds() {
    for wears in [
        "times = 0, lasting = 10, recover_days = 60",
        "times = 5, lasting = 101, recover_days = 60",
        "times = 5, lasting = 10, recover_days = 0",
        "times = 5, lasting = 10, recover_days = 60, days_with = \"shorter\"",
        "times = 5, lasting = 10, recover_days = 60, days_property = \"vigour\"",
    ] {
        let rows = vigils(&format!(", wears = {{ {wears} }}"));
        let file = content::parse(&format!("{}{rows}", World::rows())).expect("well written");

        let refused = content::compile::compile(&file, &mut Default::default());

        assert!(refused.is_err(), "{wears}");
    }
    // The same rows with sound figures are accepted.
    let file = content::parse(&format!("{}{}", World::rows(), vigils(WORN))).expect("well written");
    assert!(content::compile::compile(&file, &mut Default::default()).is_ok());
}

#[test]
fn refuses_getting_used_to_what_is_not_a_change() {
    let text = vigils("").replace(
        "change = \"piety\", by = 10, lasting = true",
        "add_tag = \"marked\", wears = { times = 5, lasting = 10, recover_days = 60 }",
    );
    let text = format!("[[tag]]\nname = \"marked\"\n{text}");
    let file = content::parse(&text).expect("well written");

    let refused = content::compile::compile(&file, &mut Default::default());

    assert!(refused.is_err(), "{refused:?}");
}
