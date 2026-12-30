use super::{changed, most, of_the_way, rises};
use crate::catalog::records::{More, Rules};
use crate::value::Value;

fn points(number: i64) -> Value {
    Value::from_points(number).expect("small")
}

fn rules() -> Rules {
    Rules {
        bar: Rules::default_bar(),
        speed_property_id: None,
        handling: Default::default(),
        place_tag_id: None,
        docking: None,
        trip_acts: Default::default(),
        protection: Default::default(),
        ways: None,
        modes: Vec::new(),
        accepted_risk: 5,
        risk_property_id: None,
        days_per_year: 364,
        levels: vec![points(16), points(46), points(71), points(89)],
        resistance: points(125),
        reactions: vec![0; 9],
        max_intensity: 4,
        max_sensitivity: 2,
        turn_keeps: 50,
        slowest: 5,
        calm_days: 100,
        revive: Rules::default_revive(),
        most_lasting: Rules::default_most_lasting(),
        days_ratio: Rules::default_days_ratio(),
        risk_ratio: Rules::default_risk_ratio(),
        author_days: Rules::default_author_days(),
        fact_years: Rules::default_fact_years(),
        tally_days: Rules::default_tally_days(),
        most_strikes: 24,
        effect_packets: Rules::default_effect_packets(),
        sorting_days: Rules::default_sorting_days(),
        split_share: Rules::default_split_share(),
        split_segment: Rules::default_split_segment(),
        groups_per_place: Rules::default_groups_per_place(),
        merge_gap: Rules::default_merge_gap(),
        crowd_curve: Rules::default_crowd_curve(),
        crowd_habit_property_id: None,
        arrived: 1,
        speed_ratio: Rules::default_speed_ratio(),
        day_factors: Rules::default_day_factors(),
    }
}

#[test]
fn covers_a_share_of_the_way_left() {
    // A speed of 4: 4 % of what is left, so 40 points away is 1.6 points today.
    assert_eq!(of_the_way(40_000, 4_000, 4_000), 1_600);
    assert_eq!(of_the_way(-10_000, 4_000, 4_000), 400);
}

#[test]
fn never_moves_more_than_its_speed_in_points() {
    assert_eq!(of_the_way(200_000, 4_000, 4_000), 4_000);
}

#[test]
fn lets_the_most_points_a_day_grow_with_the_furthest_bound() {
    let reaching = |bar: [i64; 2]| {
        let mut rules = rules();
        rules.bar = bar.map(|points| Value::from_points(points).expect("a small number"));
        most(&rules, 4_000)
    };

    assert_eq!(
        [[-100, 100], [-1_000, 1_000], [-20, 10]].map(reaching),
        [4_000, 40_000, 800]
    );
}

#[test]
fn arrives_however_little_is_left_unless_it_cannot_move() {
    assert_eq!(of_the_way(3, 4_000, 4_000), 1);
    assert_eq!(of_the_way(3, 0, 0), 0);
}

#[test]
fn leaving_zero_is_rising_and_coming_back_is_not() {
    assert!(rises(Value::ZERO, points(-10)));
    assert!(rises(points(-20), points(-30)));
    assert!(!rises(points(40), points(10)));
}

#[test]
fn a_property_speeds_a_bar_up_or_slows_it_within_the_bounds_of_the_world() {
    let speed = points(4);

    assert_eq!(changed(&rules(), speed, 200, More::Slower), points(2));
    assert_eq!(changed(&rules(), speed, 200, More::Faster), points(8));
    assert_eq!(changed(&rules(), speed, 5_000, More::Faster), points(16));
    assert_eq!(
        changed(&rules(), points(60), 400, More::Faster),
        points(100)
    );
}
