use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{Carrier, Property, Rules};
use crate::id::RegionId;

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

fn points(points: i64) -> Value {
    Value::from_points(points).expect("small")
}

// A number whose reference is 10 and a bar whose first level is 16.
fn catalog() -> Catalog {
    let property = |number: u64, name: &str, kind| Property {
        id: id(number),
        name: name.to_owned(),
        kind,
        carried_by: Carrier::Mind,
        default_min: match kind {
            PropertyKind::Number => Value::ZERO,
            PropertyKind::Bar | PropertyKind::SlowBar => points(-100),
        },
        default_max: points(100),
        default_speed: Value::ZERO,
        reference: points(10),
        pacing: Default::default(),
        splits_groups: false,
    };
    let rules = Rules {
        bar: Rules::default_bar(),
        speed_property_id: None,
        handling: Default::default(),
        place_tag_id: None,
        docking: None,
        modes: Vec::new(),
        accepted_risk: 5,
        days_per_year: 364,
        levels: vec![points(16), points(46), points(71), points(89)],
        resistance: points(125),
        reactions: vec![0; 9],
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
        effect_packets: Rules::default_effect_packets(),
        sorting_days: Rules::default_sorting_days(),
        split_share: Rules::default_split_share(),
        split_segment: Rules::default_split_segment(),
        groups_per_place: Rules::default_groups_per_place(),
        merge_gap: Rules::default_merge_gap(),
        most_acting: Rules::default_most_acting(),
        arrived: 1,
        speed_ratio: [25, 400],
        day_factors: Rules::default_day_factors(),
    };
    let rows = Rows {
        rules: Some(rules),
        properties: vec![
            property(1, "crew", PropertyKind::Number),
            property(2, "anger", PropertyKind::Bar),
        ],
        ..Rows::default()
    };
    Catalog::new(rows).expect("sound")
}

fn noted(property: u64, moved: i64) -> bool {
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let of = (id(1), id(property));
    region.remember_mover(&catalog(), of, points(moved), id(2), GameTime::START);
    region.movers.contains_key(&of)
}

#[test]
fn notes_a_move_of_one_reference_of_a_number_either_way() {
    assert_eq!(
        [noted(1, 9), noted(1, 10), noted(1, -10), noted(1, 0)],
        [false, true, true, false]
    );
}

#[test]
fn notes_a_move_of_a_level_of_a_bar() {
    assert_eq!([noted(2, 15), noted(2, -16)], [false, true]);
}
