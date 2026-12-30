use super::*;
use crate::catalog::records::Rules;

fn people(count: u64, used_to: u64) -> u64 {
    weighed(&Rules::default_crowd_curve(), count, used_to * ONE_FELT)
}

#[test]
fn weighs_one_person_as_one_whatever_they_are_used_to() {
    assert_eq!(people(1, 0), ONE_FELT);
    assert_eq!(people(1, 1_000), ONE_FELT);
    assert_eq!(people(0, 0), 0);
}

#[test]
fn follows_the_points_of_the_curve() {
    let felt = [10, 100, 1_000, 10_000].map(|count| people(count, 0));

    assert_eq!(felt, [3_000, 10_000, 32_000, 100_000]);
}

#[test]
fn weighs_two_as_a_little_more_than_one() {
    assert_eq!(people(2, 0), 1_383);
}

#[test]
fn never_weighs_a_crowd_more_than_its_people() {
    let curve = [[1, 1], [100, 100]];

    assert_eq!(weighed(&curve, 4, 0), 4 * ONE_FELT);
}

#[test]
fn weighs_every_person_more_but_less_than_the_one_before() {
    assert!((1..2_000).all(|count| people(count + 1, 0) >= people(count, 0)));
    assert!(people(20_000, 0) > people(10_000, 0));
    assert!(people(1_000_000, 0) < 1_000 * ONE_FELT * 10);
}

#[test]
fn hardly_moves_someone_used_to_crowds_until_thousands() {
    assert!(people(100, 1_000) < 2 * ONE_FELT);
    assert!(people(10_000, 1_000) > 90 * ONE_FELT);
}
