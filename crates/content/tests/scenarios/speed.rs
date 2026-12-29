//! The stronger the causes, the faster a bar moves, and each person at their own pace, as the
//! owner decided on 2026-12-29.

use super::world::World;

const GARRISON: &str = r#"
[[link]]
name = "garrison"
from = "militarism"
to = "anger"
coefficient = 20
scope = "contents"

[[entity]]
name = "district"
profile = "place"
values = { militarism = 50 }

[[entity]]
name = "ana"
profile = "person"
home = "district"
"#;

fn anger_after(text: &str, days: u32) -> f64 {
    let mut world = World::new(text);
    world.pass_days(days);
    world.number("ana", "anger")
}

#[test]
fn a_weak_cause_moves_anger_much_slower_than_a_strong_one() {
    let weak = GARRISON.replace("coefficient = 20", "coefficient = 5");

    let (strong, weak) = (anger_after(GARRISON, 5), anger_after(&weak, 5));

    // Four times the cause, about four times the way covered in the same days.
    assert!(strong > weak * 3.0, "strong {strong}, weak {weak}");
}

#[test]
fn a_garrison_that_goes_on_still_wears_at_the_new_pace() {
    let worn = GARRISON.replace(
        "scope = \"contents\"",
        "scope = \"contents\"\ndays = 60\nlasting = 40",
    );
    let mut world = World::new(&worn);
    world.pass_days(40);
    let early = world.number("ana", "anger");

    world.pass_days(900);

    // Anger lags behind the push, so it peaks lower than the 40 pushed, then fades to 16.
    let late = world.number("ana", "anger");
    assert!(early > late && early < 30.0, "early {early}, late {late}");
    assert!((late - 16.0).abs() < 0.5, "{late}");
}
