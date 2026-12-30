use std::env::VarError;
use std::time::Duration;

use super::read;

#[test]
fn lasts_a_week_for_a_year_when_nothing_is_asked() {
    let day = read(Err(VarError::NotPresent)).expect("a length");

    assert_eq!(day, Duration::from_secs(1_662));
}

#[test]
fn lasts_the_seconds_asked() {
    assert_eq!(read(Ok("5".into())).ok(), Some(Duration::from_secs(5)));
}

#[test]
fn refuses_what_is_not_a_number_of_seconds_above_zero() {
    for variable in [
        Ok("0".into()),
        Ok("soon".into()),
        Err(VarError::NotUnicode("x".into())),
    ] {
        assert!(read(variable).is_err());
    }
}
