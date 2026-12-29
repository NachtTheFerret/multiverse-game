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

    assert_eq!(minutes(seconds), 11 * 60 + 2);
    assert_eq!(phases.map(|phases| minutes(phases.up)), Some(60));
}

#[test]
fn brakes_before_full_speed_on_a_short_way() {
    let (seconds, _) = motion(None, 0).plan(1_000_000);

    assert_eq!(minutes(seconds), 38);
}

#[test]
fn takes_whichever_way_of_braking_stops_it_sooner() {
    // Front thrusters a quarter as strong: turning round is worth two minutes, not an hour.
    let weak = motion(Some(PUSH / 4), 120).plan(100_000_000).1;
    let slow_to_turn = motion(Some(PUSH / 4), 3 * HOUR).plan(100_000_000).1;

    assert_eq!(weak.map(|phases| phases.turn), Some(120));
    assert_eq!(slow_to_turn.map(|phases| phases.turn), Some(0));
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

        assert!(2 * along(phases.up) <= phases.up + 2, "{metres} {turn}");
        assert_eq!(along(seconds), phases.cruise(), "{metres} {turn}");
        let samples: Vec<_> = (0..=100).map(|step| along(seconds * step / 100)).collect();
        assert!(samples.is_sorted(), "{metres} {turn}");
    }
}

#[test]
fn pushes_and_brakes_over_a_way_counted_in_seconds_at_full_speed() {
    let long = motion(None, 120);

    assert_eq!(long.plan_over(10 * HOUR), long.plan(100_000_000));
}
