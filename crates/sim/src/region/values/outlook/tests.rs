use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{
    Carrier, Link, Profile, ProfileType, PropertyKind, PropertyRule, Rules, Scope,
};
use crate::id::RegionId;
use crate::time::{GameTime, SECONDS_PER_DAY};

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

fn points(points: i64) -> Value {
    Value::from_points(points).expect("a small number of points")
}

// Numbers fast enough to reach their target in one day: the first pushes the second.
fn catalog() -> Catalog {
    let property = |number: u64| Property {
        id: id(number),
        name: format!("p{number}"),
        kind: PropertyKind::Number,
        carried_by: Carrier::Mind,
        default_min: points(0),
        default_max: points(1_000),
        default_speed: points(1_000),
        reference: points(10),
        pacing: Default::default(),
        splits_groups: false,
    };
    Catalog::new(Rows {
        properties: vec![property(1), property(2), property(3)],
        types: vec![ProfileType {
            id: id(1),
            name: "any".to_owned(),
            properties: BTreeSet::from([id(1), id(2)]),
        }],
        profiles: vec![
            Profile {
                // Gives the third property to who takes it.
                id: id(2),
                name: "gifted".to_owned(),
                type_id: id(1),
                family_id: None,
                parent_id: Some(id(1)),
                values: BTreeMap::from([(
                    id(3),
                    PropertyRule {
                        has: Some(true),
                        ..PropertyRule::default()
                    },
                )]),
                tags: Vec::new(),
                effects: Default::default(),
                trigger_id: None,
                aims: false,
                kept: false,
                rooms: Vec::new(),
            },
            Profile {
                id: id(1),
                name: "any".to_owned(),
                type_id: id(1),
                family_id: None,
                parent_id: None,
                values: Default::default(),
                tags: Vec::new(),
                effects: Default::default(),
                trigger_id: None,
                aims: false,
                kept: false,
                rooms: Vec::new(),
            },
        ],
        links: vec![Link {
            id: id(1),
            name: "drives".to_owned(),
            intensity_property_id: id(1),
            sensitivity_property_id: None,
            changed_property_id: id(2),
            coefficient: points(7),
            scope: Scope::Itself,
            replaces_copy: false,
            here: false,
            place_property_id: None,
            response: Default::default(),
            wear: None,
        }],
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

#[test]
fn names_the_target_the_next_day_goes_to() {
    let catalog = catalog();
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let one = region
        .create(&catalog, None, id(1), GameTime::START)
        .expect("a known profile");
    region
        .set_own_base(&catalog, one, id(1), points(30))
        .expect("within limits");

    let ahead = region
        .outlook(&catalog, one, id(2))
        .expect("a sound region");
    let tomorrow = GameTime::from_seconds(SECONDS_PER_DAY);
    region.beat(&catalog, tomorrow, 1).expect("a sound region");

    assert_eq!(ahead.target, points(21));
    assert_eq!(ahead.pushes.len(), 1);
    let read = region.values_read(&catalog).expect("a sound region");
    assert_eq!(read, [(one, id(1), points(30)), (one, id(2), ahead.target)]);
}

#[test]
fn reads_a_property_gained_after_birth() {
    let catalog = catalog();
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let one = region
        .create(&catalog, None, id(1), GameTime::START)
        .expect("a known profile");

    region
        .add_profile(&catalog, one, id(2), GameTime::START)
        .expect("a known profile");

    let read = region.values_read(&catalog).expect("a sound region");
    assert!(read.iter().any(|&(_, property, _)| property == id(3)));
}
