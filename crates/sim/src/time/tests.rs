use super::*;

#[test]
fn starts_on_the_first_day_of_the_first_year() {
    assert_eq!(GameTime::START.year(), 1);
    assert_eq!(GameTime::START.day_of_year(), 1);
}

#[test]
fn changes_year_after_364_days() {
    let last_second = GameTime::from_seconds(SECONDS_PER_YEAR - 1);
    assert_eq!((last_second.year(), last_second.day_of_year()), (1, 364));

    let next = last_second.after(1);
    assert_eq!((next.year(), next.day_of_year()), (2, 1));
}

#[test]
#[should_panic(expected = "past the end of game time")]
fn stops_the_program_rather_than_wrapping_around() {
    GameTime::from_seconds(u64::MAX).after(1);
}
