use super::*;

#[test]
fn counts_a_point_as_a_thousand_thousandths() {
    assert_eq!(
        Value::from_points(-100),
        Some(Value::from_thousandths(-100_000))
    );
}

#[test]
fn refuses_more_points_than_it_can_hold() {
    assert_eq!(Value::from_points(i64::MAX / PER_POINT + 1), None);
}

#[test]
fn shows_only_the_decimals_it_needs() {
    let shown = |thousandths| Value::from_thousandths(thousandths).to_string();

    assert_eq!(shown(40_000), "40");
    assert_eq!(shown(13_596), "13.596");
    assert_eq!(shown(-500), "-0.5");
    assert_eq!(shown(0), "0");
}

#[test]
#[should_panic(expected = "largest number")]
fn stops_on_an_overflowing_sum() {
    Value::from_thousandths(i64::MAX).plus(Value::from_thousandths(1));
}

#[test]
#[should_panic(expected = "smallest number")]
fn stops_on_an_overflowing_difference() {
    Value::from_thousandths(i64::MIN).minus(Value::from_thousandths(1));
}

#[test]
fn adds_and_takes_away_thousandths() {
    let value = Value::from_thousandths(13_596);
    let other = Value::from_thousandths(-20_000);

    assert_eq!(value.plus(other), Value::from_thousandths(-6_404));
    assert_eq!(value.minus(other), Value::from_thousandths(33_596));
}
