use super::*;

fn points(points: i64) -> Value {
    Value::from_points(points).expect("a small number of points")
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
        reactions: vec![-2_000, -1_500, -1_000, -500, 0, 500, 1_000, 1_500, 2_000],
        max_intensity: 4,
        max_sensitivity: 2,
        turn_keeps: 70,
        slowest: 10,
        calm_days: 20,
        revive: 17,
        most_lasting: 300,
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
        speed_ratio: [25, 400],
        day_factors: Rules::default_day_factors(),
    }
}

#[test]
fn changes_level_exactly_at_each_bound() {
    let rules = rules();
    let level = |value| level(&rules, points(value));

    assert_eq!([level(15), level(16), level(45), level(46)], [0, 1, 1, 2]);
    assert_eq!([level(89), level(-16), level(-100)], [4, -1, -4]);
}

#[test]
fn ignores_what_one_does_not_care_about_and_turns_around_what_one_hates() {
    let rules = rules();
    let reaction = |value| reaction(&rules, points(value));

    assert_eq!(
        [reaction(0), reaction(50), reaction(100)],
        [0, 1_000, 2_000]
    );
    assert_eq!([reaction(-50), reaction(-100)], [-1_000, -2_000]);
}

#[test]
fn bounds_the_push_of_absurd_settings() {
    let coefficient = Value::from_thousandths(1_000_000_000_000_000);
    let most = 255 * ONE;

    let pushed = [most, -most].map(|intensity| amount(coefficient, intensity, most, ONE));

    assert_eq!(
        pushed.map(Value::thousandths),
        [1_000_000_000_000_000, -1_000_000_000_000_000]
    );
}

#[test]
fn rises_little_by_little_and_gains_a_level_in_the_middle_of_each_segment() {
    let rules = rules();
    let thousandths = |value| gradual_level(&rules, Value::from_thousandths(value));

    // The middles of the four segments, the last one ending with the bar.
    assert_eq!(
        [31_000, 58_500, 80_000, 94_500].map(thousandths),
        [1_000, 2_000, 3_000, 4_000]
    );
    assert_eq!(
        [0, 15_500, 44_750, 100_000, -31_000].map(thousandths),
        [0, 500, 1_500, 4_000, -1_000]
    );
}

#[test]
fn ends_the_last_segment_of_each_side_with_the_bar() {
    let rules = Rules {
        bar: [points(-50), points(100)],
        ..rules()
    };
    let level = |value| gradual_level(&rules, points(value));

    // Downwards the bar ends inside the second segment: two levels in the middle of what is left.
    assert_eq!(
        [level(-48), level(-50), level(100)],
        [-2_000, -2_000, 4_000]
    );
}
