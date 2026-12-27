use super::*;

fn draws(randomness: &mut Randomness, count: usize) -> Vec<u32> {
    (0..count)
        .map(|_| randomness.below(Stream::TestPulse, 1000))
        .collect()
}

#[test]
fn draws_the_same_numbers_from_the_same_seed() {
    assert_eq!(
        draws(&mut Randomness::new(7), 100),
        draws(&mut Randomness::new(7), 100)
    );
}

#[test]
fn draws_other_numbers_from_another_seed() {
    assert_ne!(
        draws(&mut Randomness::new(7), 100),
        draws(&mut Randomness::new(8), 100)
    );
}

// A change of library or of code that alters the draws would silently rewrite every world.
#[test]
fn keeps_the_draws_of_a_known_seed() {
    assert_eq!(draws(&mut Randomness::new(1), 5), [472, 592, 565, 594, 701]);
}

#[test]
fn stays_under_the_bound() {
    let mut randomness = Randomness::new(3);
    for bound in [1, 2, 3, 1000, u32::MAX] {
        for _ in 0..100 {
            assert!(randomness.below(Stream::TestPulse, bound) < bound);
        }
    }
}

#[test]
#[should_panic(expected = "at least one possible result")]
fn refuses_to_draw_among_nothing() {
    Randomness::new(1).below(Stream::TestPulse, 0);
}
