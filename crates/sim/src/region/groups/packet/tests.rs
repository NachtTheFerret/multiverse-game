use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{
    Carrier, Modifier, Profile, ProfileType, Property, PropertyKind, Rules, TagMode,
};
use crate::id::RegionId;
use crate::value::Value;

const ANGER: u64 = 1;
// Takes 20 points of anger away for 30 days.
const SOOTHED: u64 = 1;
// Adds 10 points of anger, for ever.
const BITTER: u64 = 2;
// Cancels the soothing.
const DEAF: u64 = 3;
// Raises the lowest anger to 30.
const RAISED: u64 = 4;
// Cuts whatever changes anger.
const NUMB: u64 = 5;

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

fn points(points: i64) -> Value {
    Value::from_points(points).expect("a small number of points")
}

fn day(number: u64) -> GameTime {
    GameTime::from_seconds(number * SECONDS_PER_DAY)
}

fn effect(counter: u64, days: Option<u64>, modifier: Modifier) -> Effect {
    Effect {
        id: id(counter),
        name: format!("effect {counter}"),
        exclusive_family: None,
        strength: 0,
        duration: days.map(|days| days * SECONDS_PER_DAY),
        tag_mode: TagMode::All,
        tags: BTreeSet::new(),
        modifiers: vec![modifier],
        actions: Vec::new(),
        reach: Default::default(),
    }
}

fn catalog() -> Catalog {
    let add = |amount| Modifier::Add {
        property: id(ANGER),
        amount: points(amount),
    };
    let rules = Rules {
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
        turn_keeps: 70,
        slowest: 10,
        calm_days: 20,
        revive: 17,
        most_lasting: 300,
        days_ratio: Rules::default_days_ratio(),
        risk_ratio: Rules::default_risk_ratio(),
        author_days: Rules::default_author_days(),
        fact_years: 1,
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
    };
    Catalog::new(Rows {
        properties: vec![Property {
            id: id(ANGER),
            name: "anger".to_owned(),
            kind: PropertyKind::Bar,
            carried_by: Carrier::Mind,
            default_min: points(-100),
            default_max: points(100),
            default_speed: points(4),
            reference: points(10),
            pacing: Default::default(),
            splits_groups: false,
        }],
        types: vec![ProfileType {
            id: id(1),
            name: "any".to_owned(),
            properties: BTreeSet::from([id(ANGER)]),
        }],
        effects: vec![
            effect(SOOTHED, Some(30), add(-20)),
            effect(BITTER, None, add(10)),
            effect(
                DEAF,
                None,
                Modifier::CutEffect {
                    effect: id(SOOTHED),
                },
            ),
            effect(
                RAISED,
                None,
                Modifier::AddMin {
                    property: id(ANGER),
                    amount: points(130),
                },
            ),
            effect(
                NUMB,
                None,
                Modifier::CutProperty {
                    property: id(ANGER),
                },
            ),
        ],
        profiles: vec![Profile {
            rooms: Vec::new(),
            id: id(1),
            name: "person".to_owned(),
            type_id: id(1),
            family_id: None,
            parent_id: None,
            values: BTreeMap::new(),
            effects: Default::default(),
            trigger_id: None,
            aims: false,
            kept: false,
            tags: Vec::new(),
        }],
        rules: Some(rules),
        ..Rows::default()
    })
    .expect("a sound catalogue")
}

fn crowd(headcount: u32) -> (Region, Catalog, Id<Entity>) {
    let catalog = catalog();
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let group = region
        .create(&catalog, None, id(1), GameTime::START)
        .expect("a known profile");
    region.make_group(group, headcount).expect("some members");
    (region, catalog, group)
}

fn put(
    region: &mut Region,
    catalog: &Catalog,
    group: Id<Entity>,
    effect: u64,
    members: u32,
    at: u64,
) {
    region
        .put_effect(catalog, group, id(effect), Some(members), day(at))
        .expect("a known effect");
}

// The members who have the effect, packet by packet.
fn packets(region: &Region, group: Id<Entity>, effect: u64) -> Vec<u32> {
    let put = region.effects.get(&(group, id(effect)));
    put.map_or_else(Vec::new, |put| {
        put.packets.iter().map(|packet| packet.members).collect()
    })
}

fn anger(region: &Region, catalog: &Catalog, group: Id<Entity>) -> Value {
    let read = region.resolve(catalog, group, id(ANGER));
    read.expect("its own property").value
}

// How many read each anger, from the lowest.
fn spread(region: &Region, catalog: &Catalog, group: Id<Entity>) -> Vec<u64> {
    let found = region.distribution(catalog, group, id(ANGER));
    found.expect("a group on a bar")
}

#[test]
fn moves_only_the_part_that_has_the_effect() {
    let (mut region, catalog, group) = crowd(100);

    put(&mut region, &catalog, group, SOOTHED, 30, 0);

    assert_eq!(anger(&region, &catalog, group), points(-6));
    assert_eq!(
        spread(&region, &catalog, group),
        [0, 0, 0, 30, 70, 0, 0, 0, 0]
    );
}

#[test]
fn counts_two_parts_as_independent_of_each_other() {
    let (mut region, catalog, group) = crowd(100);

    put(&mut region, &catalog, group, SOOTHED, 50, 0);
    put(&mut region, &catalog, group, BITTER, 40, 0);

    // 30 soothed alone, 20 both, and 50 who read less than the first level.
    assert_eq!(
        spread(&region, &catalog, group),
        [0, 0, 0, 30, 70, 0, 0, 0, 0]
    );
    assert_eq!(anger(&region, &catalog, group), points(-6));
}

#[test]
fn cancels_an_effect_only_for_those_who_have_what_cancels_it() {
    let (mut region, catalog, group) = crowd(100);
    region
        .add_effect(&catalog, group, id(SOOTHED), GameTime::START)
        .expect("a known effect");

    put(&mut region, &catalog, group, DEAF, 25, 0);

    assert_eq!(anger(&region, &catalog, group), points(-15));
    assert_eq!(
        spread(&region, &catalog, group),
        [0, 0, 0, 75, 25, 0, 0, 0, 0]
    );
}

#[test]
fn starts_over_those_given_it_again_and_never_passes_the_group() {
    let (mut region, catalog, group) = crowd(100);

    put(&mut region, &catalog, group, SOOTHED, 60, 0);
    put(&mut region, &catalog, group, SOOTHED, 60, 6);

    // 36 of the first 60 were drawn again.
    assert_eq!(packets(&region, group, SOOTHED), [24, 60]);
    for at in 7..60 {
        put(&mut region, &catalog, group, SOOTHED, 99, at);
        assert!(packets(&region, group, SOOTHED).iter().sum::<u32>() <= 100);
    }
}

#[test]
fn keeps_no_more_packets_than_the_world_allows() {
    let (mut region, catalog, group) = crowd(2_000);

    for at in 0..100 {
        region.end_effects(day(at));
        put(&mut region, &catalog, group, SOOTHED, 18, at);
        assert!(packets(&region, group, SOOTHED).len() <= 10);
    }
}

#[test]
fn ends_a_packet_for_all_its_members_together() {
    let (mut region, catalog, group) = crowd(100);
    put(&mut region, &catalog, group, SOOTHED, 10, 0);
    put(&mut region, &catalog, group, SOOTHED, 10, 1);
    put(&mut region, &catalog, group, SOOTHED, 10, 3);
    // Those of the first three days end with the first of them.
    assert_eq!(packets(&region, group, SOOTHED).len(), 2);

    region.end_effects(day(30));

    assert_eq!(packets(&region, group, SOOTHED), [10]);
    region.end_effects(day(33));
    assert!(region.effects.is_empty());
}

#[test]
fn leaves_the_others_their_end_when_a_part_starts_over_what_all_had() {
    let (mut region, catalog, group) = crowd(100);
    region
        .add_effect(&catalog, group, id(SOOTHED), GameTime::START)
        .expect("a known effect");

    put(&mut region, &catalog, group, SOOTHED, 20, 10);

    assert_eq!(packets(&region, group, SOOTHED), [80, 20]);
    region.end_effects(day(30));
    assert_eq!(packets(&region, group, SOOTHED), [20]);
}

#[test]
fn gives_the_whole_group_what_all_of_it_is_given() {
    let (mut region, catalog, group) = crowd(100);
    put(&mut region, &catalog, group, SOOTHED, 20, 0);

    put(&mut region, &catalog, group, SOOTHED, 100, 1);

    assert!(packets(&region, group, SOOTHED).is_empty());
    assert_eq!(anger(&region, &catalog, group), points(-20));
}

#[test]
fn forgets_the_parts_of_an_effect_when_the_group_is_counted_again() {
    let (mut region, catalog, group) = crowd(100);
    put(&mut region, &catalog, group, SOOTHED, 20, 0);

    region.make_group(group, 50).expect("some members");

    assert!(region.effects.is_empty());
}

#[test]
fn keeps_no_more_packets_when_their_members_come_late_in_their_stretch() {
    let (mut region, catalog, group) = crowd(2_000);

    for at in std::iter::once(2).chain((3..=60).step_by(3)) {
        region.end_effects(day(at));
        put(&mut region, &catalog, group, SOOTHED, 18, at);
        assert!(packets(&region, group, SOOTHED).len() <= 10, "day {at}");
    }
}

#[test]
fn forgets_the_temperaments_of_a_packet_when_the_bar_is_spread_anew() {
    let (mut region, catalog, group) = crowd(100);
    let segments = BTreeMap::from([(2, 40)]);
    region
        .spread(&catalog, group, id(ANGER), &segments)
        .expect("a group on a bar");
    let who = Who {
        members: 20,
        of: Some(id(ANGER)),
        parts: BTreeMap::from([(2, 20)]),
    };
    region
        .put_on(&catalog, group, id(SOOTHED), Some(who), day(0))
        .expect("a known effect");

    region
        .spread(&catalog, group, id(ANGER), &segments)
        .expect("a group on a bar");

    let put = &region.effects[&(group, id(SOOTHED))];
    assert_eq!(put.packets[0].of, None);
    assert!(put.packets[0].parts.is_empty());
    assert_eq!(region.held_share(group, put, Some((id(ANGER), 2))), 200_000);
}

#[test]
fn keeps_the_limits_of_all_when_a_few_cut_the_property() {
    let (mut region, catalog, group) = crowd(100);
    region
        .add_effect(&catalog, group, id(RAISED), GameTime::START)
        .expect("a known effect");
    let before = anger(&region, &catalog, group);

    put(&mut region, &catalog, group, NUMB, 1, 0);

    assert!(anger(&region, &catalog, group) >= before.plus(points(-1)));
}

// By chance, one of 200 given it 40 times reaches 36 of them, and 200 times 127.
#[test]
fn gathers_those_given_it_a_few_at_a_time_as_chance_would() {
    let (mut region, catalog, group) = crowd(200);
    let holders = |region: &Region| packets(region, group, BITTER).iter().sum::<u32>();

    for at in 0..200 {
        put(&mut region, &catalog, group, BITTER, 1, at);
        if at == 39 {
            assert!(
                (33..=39).contains(&holders(&region)),
                "{}",
                holders(&region)
            );
        }
    }

    assert!(
        (117..=137).contains(&holders(&region)),
        "{}",
        holders(&region)
    );
}

#[test]
fn gathers_a_few_of_one_temperament_at_a_time() {
    let (mut region, catalog, group) = crowd(200);
    let segments = BTreeMap::from([(2, 100)]);
    region
        .spread(&catalog, group, id(ANGER), &segments)
        .expect("a group on a bar");

    for at in 0..100 {
        let who = Who {
            members: 1,
            of: Some(id(ANGER)),
            parts: BTreeMap::from([(2, 1)]),
        };
        region
            .put_on(&catalog, group, id(BITTER), Some(who), day(at))
            .expect("a known effect");
    }

    // By chance, 63 of the hundred.
    let holders: u32 = packets(&region, group, BITTER).iter().sum();
    assert!((55..=72).contains(&holders), "{holders}");
}

#[test]
fn gathers_those_given_it_one_by_one_the_same_day() {
    let (mut region, catalog, group) = crowd(200);

    for _ in 0..200 {
        put(&mut region, &catalog, group, BITTER, 1, 0);
    }

    // By chance, 127.
    let holders: u32 = packets(&region, group, BITTER).iter().sum();
    assert!((117..=137).contains(&holders), "{holders}");
}

#[test]
fn never_holds_more_of_a_temperament_than_it_has() {
    let (mut region, catalog, group) = crowd(5);
    let segments = BTreeMap::from([(2, 4)]);
    region
        .spread(&catalog, group, id(ANGER), &segments)
        .expect("a group on a bar");
    let told = |parts: &[(i8, u32)]| Who {
        members: parts.iter().map(|&(_, count)| count).sum(),
        of: Some(id(ANGER)),
        parts: parts.iter().copied().collect(),
    };
    let mut give = |who, at| {
        region
            .put_on(&catalog, group, id(BITTER), Some(who), day(at))
            .expect("a known effect");
        let put = &region.effects[&(group, id(BITTER))];
        for (segment, size) in [(0, 1), (2, 4)] {
            let held = put.packets.iter().filter_map(|p| p.parts.get(&segment));
            assert!(held.sum::<u32>() <= size, "{put:?}");
        }
    };

    for at in 0..50 {
        give(told(&[(2, 4)]), at * 4);
        let drawn = Who {
            members: 3,
            of: None,
            parts: BTreeMap::new(),
        };
        give(drawn, at * 4 + 1);
        give(told(&[(0, 1), (2, 2)]), at * 4 + 2);
    }
}
