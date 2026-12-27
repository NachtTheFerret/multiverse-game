use super::*;

fn measure(metal_price: u64, parts_price: u64, parts_made: u64) -> Measure {
    Measure {
        metal_price,
        parts_price,
        parts_made,
    }
}

#[test]
fn passes_when_metal_gets_dearer_and_parts_follow() {
    let whole = measure(100, 100, 10);

    assert!(passes(&whole, &measure(120, 110, 10)));
    assert!(passes(&whole, &measure(120, 100, 9)));
}

#[test]
fn fails_without_dear_enough_metal_or_without_a_reaction() {
    let whole = measure(100, 100, 100);

    assert!(!passes(&whole, &measure(119, 200, 0)));
    assert!(!passes(&whole, &measure(200, 109, 91)));
}

#[test]
fn proves_nothing_against_a_world_that_made_and_priced_nothing() {
    let nothing = measure(0, 0, 0);

    assert!(!passes(&nothing, &nothing));
    assert!(!passes(&measure(100, 0, 0), &measure(120, 0, 0)));
}
