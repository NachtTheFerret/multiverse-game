use super::*;

const HOUR: u64 = 3_600;
// Ten thousand kilometres an hour, reached in an hour.
const SPEED: u64 = 10_000_000;
const PUSH: u64 = 772;

fn motion(front: Option<u64>, turn: u64) -> Motion {
    Motion {
        speed: SPEED,
        push: Some(PUSH),
        front,
        turn,
    }
}

fn minutes(seconds: u64) -> u64 {
    (seconds + 30) / 60
}

#[test]
fn adds_the_time_of_pushing_and_braking_to_a_long_way() {
    let (seconds, phases) = motion(None, 120).plan(100_000_000);

    assert_eq!(minutes(seconds), 11 * 60);
    assert_eq!(phases.map(|phases| minutes(phases.up)), Some(60));
}

#[test]
fn brakes_before_full_speed_on_a_short_way() {
    let (seconds, _) = motion(None, 0).plan(1_000_000);

    assert_eq!(minutes(seconds), 38);
}

#[test]
fn turns_round_as_it_coasts_on_a_way_long_enough() {
    let turning = motion(None, 120).plan(100_000_000).0;

    assert_eq!(turning, motion(None, 0).plan(100_000_000).0);
}

#[test]
fn takes_whichever_way_of_braking_stops_it_sooner() {
    // Front thrusters a quarter as strong: on a short hop, turning round is worth it only if
    // quick.
    let weak = motion(Some(PUSH / 4), 120).plan(1_000_000).1;
    let slow_to_turn = motion(Some(PUSH / 4), 3 * HOUR).plan(1_000_000).1;

    assert_eq!(weak.map(|phases| phases.turn), Some(120));
    assert_eq!(slow_to_turn.map(|phases| phases.turn), Some(0));
}

#[test]
fn is_there_at_once_when_the_way_is_nothing() {
    assert_eq!(motion(None, 120).plan(0), (0, None));
}

#[test]
fn goes_at_full_speed_at_once_without_a_thrust() {
    let plain = Motion {
        push: None,
        ..motion(None, 120)
    };

    assert_eq!(plain.plan(100_000_000), (10 * HOUR, None));
}

#[test]
fn covers_little_while_pushing_and_all_of_it_on_arrival() {
    for (turn, metres) in [(0, 100_000_000), (120, 100_000_000), (120, 1_000_000)] {
        let (seconds, phases) = motion(None, turn).plan(metres);
        let phases = phases.expect("under thrust");
        let along = |gone| phases.at_full_speed(gone);

        assert!(
            2 * along(phases.up) <= (phases.up + 2) * 1_000,
            "{metres} {turn}"
        );
        assert_eq!(along(seconds), phases.cruise() * 1_000, "{metres} {turn}");
        let samples: Vec<_> = (0..=100).map(|step| along(seconds * step / 100)).collect();
        // It never stands still on the way, not even while turning round.
        assert!(
            samples.is_sorted_by(|one, other| one < other),
            "{metres} {turn}"
        );
    }
}

#[test]
fn pushes_and_brakes_over_a_way_counted_in_seconds_at_full_speed() {
    let long = motion(None, 120);

    assert_eq!(long.plan_over(10 * HOUR), long.plan(100_000_000));
}

#[test]
fn dates_a_point_of_the_way_by_the_pushing_and_braking() {
    let (moving, phases) = motion(None, 0).plan_over(minutes(600));
    let phases = phases.expect("it pushes");

    let half = phases.seconds_at(minutes(300));

    assert_eq!(phases.seconds_at(0), 0);
    assert_eq!(phases.seconds_at(phases.cruise()), moving);
    assert!(half > minutes(300), "it lags behind full speed: {half}");
    assert!(phases.at_full_speed(half) >= minutes(300) * 1_000);
    assert!(phases.at_full_speed(half - 1) < minutes(300) * 1_000);
}
