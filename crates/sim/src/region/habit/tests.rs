use super::*;

#[test]
fn forgets_half_after_the_days_to_recover_and_less_and_less_afterwards() {
    let habit = ActHabit {
        times: 4_000,
        last: GameTime::START,
    };
    let after = |days| remembered(habit, 60, GameTime::from_seconds(days * SECONDS_PER_DAY));

    assert_eq!([0, 60, 180].map(after), [4_000, 2_000, 1_000]);
}

#[test]
fn feels_all_of_the_first_time_and_what_lasts_once_used_to_it() {
    let felt = |times| felt(times, 5_000, 10);

    assert_eq!([0, 2_500, 5_000, 9_000].map(felt), [1_000, 550, 100, 100]);
}
