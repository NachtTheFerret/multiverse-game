use super::*;
use crate::catalog::Rows;
use crate::catalog::records::Rules;

fn points(points: i64) -> Value {
    Value::from_points(points).expect("a small number of points")
}

fn catalog() -> Catalog {
    Catalog::new(Rows {
        rules: Some(Rules {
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
            slowest: 20,
            calm_days: 5,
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
        }),
        ..Rows::default()
    })
    .expect("a sound catalogue")
}

// The pace after each day heading that way.
fn paces(days: &[(u64, i64)]) -> Vec<u16> {
    let catalog = catalog();
    let mut swing = None;
    days.iter()
        .map(|&(day, way)| {
            let now = GameTime::from_seconds(day * SECONDS_PER_DAY);
            // The targets swing within one band.
            swing = turn(&catalog, swing, way.signum(), points(way), now);
            swing.map_or(0, |swing| swing.pace)
        })
        .collect()
}

#[test]
fn loses_pace_at_each_turn_back_down_to_the_least() {
    let days = [(1, 5), (2, 4), (3, -5), (4, 5), (5, -5), (6, 5)];

    assert_eq!(paces(&days), [1000, 1000, 1000, 500, 250, 200]);
}

#[test]
fn keeps_its_pace_while_it_goes_one_way_or_stays() {
    assert_eq!(
        paces(&[(1, 0), (2, 5), (3, 0), (4, 5)]),
        [0, 1000, 1000, 1000]
    );
}

#[test]
fn has_its_pace_again_after_days_without_moving() {
    // Still for five days is not calm yet, for six it is: it is forgotten, and starts over.
    let days = [(1, 5), (2, -5), (3, 5), (8, 0), (9, 0), (10, -5), (11, 5)];
    let still = [(1, 5), (2, -5), (3, 5), (8, -5), (14, 5), (15, -5), (16, 5)];

    assert_eq!(paces(&days), [1000, 1000, 500, 500, 0, 1000, 1000]);
    assert_eq!(paces(&still), [1000, 1000, 500, 250, 1000, 1000, 500]);
}

#[test]
fn moves_by_the_pace_that_is_left() {
    let swing = Swing {
        way: 1,
        moved: GameTime::START,
        turned: false,
        pace: 250,
        low: points(0),
        high: points(0),
    };

    assert_eq!(swing.slowed(points(4)), points(1));
}

#[test]
fn has_its_pace_again_for_a_target_it_has_not_seen_lately() {
    let days = [(1, 5), (2, -5), (3, 5), (4, -5), (5, -80), (6, -80)];

    assert_eq!(paces(&days), [1000, 1000, 500, 250, 1000, 1000]);
}

#[test]
fn has_its_pace_again_for_a_new_target_that_turns_it_back() {
    let below = [(1, 5), (2, -5), (3, 5), (4, -5), (5, 5), (6, -80)];
    let above = [(1, -5), (2, 5), (3, -5), (4, 5), (5, -5), (6, 80)];
    // A target seen once is not new the second time.
    let again = [(1, 5), (2, 80), (3, -5), (4, 80), (5, -5), (6, 80)];

    assert_eq!(paces(&below)[5], 1000);
    assert_eq!(paces(&above)[5], 1000);
    assert_eq!(paces(&again), [1000, 1000, 1000, 500, 250, 200]);
}

#[test]
fn forgets_what_it_headed_for_once_it_has_been_still() {
    // Still from day 3 to day 10: -80 was headed for before, and is new again.
    let days = [(1, -80), (2, 5), (10, 5), (11, -5), (12, 5), (13, -80)];

    assert_eq!(paces(&days)[5], 1000);
}
