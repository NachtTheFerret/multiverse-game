use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{Carrier, Profile, ProfileType, Property, Rules};
use crate::id::RegionId;
use crate::time::SECONDS_PER_DAY;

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
        }),
        ..Rows::default()
    })
    .expect("a sound catalogue")
}

fn moved(kind: PropertyKind, from: i64, target: i64) -> String {
    let way = (points(from), points(target));
    step(&catalog(), kind, way, points(5)).to_string()
}

#[test]
fn slows_a_bar_that_leaves_zero_and_not_one_that_comes_back() {
    // A speed of 5 kept at 3 by the distance from zero: 3 % of the 30 points left.
    assert_eq!(moved(PropertyKind::Bar, 50, 80), "50.9");
    assert_eq!(moved(PropertyKind::Bar, 50, 0), "47.5");
    assert_eq!(moved(PropertyKind::Bar, -50, -80), "-50.9");
}

#[test]
fn slows_a_slow_bar_both_ways_and_never_a_number() {
    assert_eq!(moved(PropertyKind::SlowBar, 50, 0), "48.5");
    assert_eq!(moved(PropertyKind::Number, 50, 80), "55");
}

#[test]
fn never_passes_its_target() {
    assert_eq!(moved(PropertyKind::Number, 50, 52), "52");
}

// A day that only forgets a swing must not be skipped by the spread save.
#[test]
fn forgets_a_calm_swing_and_leaves_the_region_to_save() {
    let id = crate::id::Id::new(RegionId::default(), 1);
    let catalog = Catalog::new(Rows {
        rules: catalog().rules().cloned(),
        properties: vec![Property {
            id: crate::id::Id::new(RegionId::default(), 1),
            name: "will".to_owned(),
            kind: PropertyKind::Number,
            carried_by: Carrier::Mind,
            default_min: points(0),
            default_max: points(100),
            default_speed: points(5),
            reference: points(10),
            pacing: Default::default(),
            splits_groups: false,
        }],
        types: vec![ProfileType {
            id: crate::id::Id::new(RegionId::default(), 1),
            name: "any".to_owned(),
            properties: [crate::id::Id::new(RegionId::default(), 1)].into(),
        }],
        profiles: vec![Profile {
            id,
            name: "any".to_owned(),
            type_id: crate::id::Id::new(RegionId::default(), 1),
            family_id: None,
            parent_id: None,
            values: Default::default(),
            tags: Vec::new(),
            effects: Default::default(),
            trigger_id: None,
            aims: false,
            kept: false,
            rooms: Vec::new(),
        }],
        ..Rows::default()
    })
    .expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let one = region
        .create(&catalog, None, id, GameTime::START)
        .expect("a known profile");
    let property = crate::id::Id::new(RegionId::default(), 1);
    let own = OwnValue {
        base: Some(points(10)),
        value: points(10),
    };
    region.values.insert((one, property), own);
    // It has turned back once, then stays where it is.
    let first = swing::turn(&catalog, None, 1, points(10), GameTime::START);
    let turned = swing::turn(&catalog, first, -1, points(10), GameTime::START);
    region
        .swings
        .insert((one, property), turned.expect("it moved"));
    region.mark_saved();

    // Still for longer than the calm days: only the band it remembers is renewed.
    let now = GameTime::from_seconds(40 * SECONDS_PER_DAY);
    region.beat(&catalog, now, 1).expect("a sound region");

    assert!(!region.swings.contains_key(&(one, property)));
    assert!(!region.is_saved());
}
