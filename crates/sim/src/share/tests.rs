use super::*;

#[test]
fn gives_the_leftover_to_the_largest_remainder() {
    // Exact shares are 1.4, 3.5 and 2.1.
    assert_eq!(split(7, &[2, 5, 3]), Some(vec![1, 4, 2]));
}

#[test]
fn gives_an_equal_remainder_to_the_first() {
    assert_eq!(split(5, &[1, 1, 1]), Some(vec![2, 2, 1]));
}

#[test]
fn keeps_the_total_at_the_largest_numbers() {
    let parts = split(u64::MAX, &[u64::MAX, u64::MAX, 1]).expect("some weight is not zero");

    let total: u128 = parts.iter().copied().map(u128::from).sum();
    assert_eq!(total, u128::from(u64::MAX));
}

#[test]
fn gives_nothing_to_a_weight_of_zero() {
    assert_eq!(split(10, &[0, 1]), Some(vec![0, 10]));
}

#[test]
fn refuses_to_share_something_between_nobody() {
    assert_eq!(split(1, &[0, 0]), None);
    assert_eq!(split(0, &[]), Some(vec![]));
}
