use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{
    Carrier, Effect, Modifier, Profile, ProfileType, Property, PropertyKind, Rules, TagMode,
};
use crate::id::RegionId;
use crate::region::entity::{EntityEffect, OwnValue, Packet};
use crate::region::habit::ActHabit;
use crate::time::SECONDS_PER_DAY;
use crate::value::Value;

const ANGER: u64 = 1;
const FEAR: u64 = 2;
const SOOTHED: u64 = 1;

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

fn points(points: i64) -> Value {
    Value::from_points(points).expect("a small number of points")
}

fn day(number: u64) -> GameTime {
    GameTime::from_seconds(number * SECONDS_PER_DAY)
}

fn bar(counter: u64) -> Property {
    Property {
        id: id(counter),
        name: format!("property {counter}"),
        kind: PropertyKind::Bar,
        carried_by: Carrier::Mind,
        default_min: points(-100),
        default_max: points(100),
        default_speed: points(4),
        reference: points(10),
        pacing: Default::default(),
    }
}

fn catalog_with(change: impl FnOnce(&mut Rules)) -> Catalog {
    let mut rules = Rules {
        bar: Rules::default_bar(),
        days_per_year: 364,
        levels: vec![points(16), points(46), points(71), points(89)],
        resistance: points(125),
        reactions: vec![0; 9],
        max_intensity: 4,
        max_sensitivity: 4,
        turn_keeps: 70,
        slowest: 5,
        calm_days: 60,
        revive: 17,
        most_lasting: 300,
        days_ratio: [25, 400],
        risk_ratio: [25, 400],
        author_days: 90,
        fact_years: 10,
        tally_days: 30,
        effect_packets: 10,
        sorting_days: 30,
        split_share: 25,
        split_segment: 1,
        groups_per_place: 20,
        merge_gap: 10,
        arrived: 1,
        speed_ratio: [25, 400],
        day_factors: Rules::default_day_factors(),
    };
    change(&mut rules);
    let soothed = Effect {
        id: id(SOOTHED),
        name: "soothed".to_owned(),
        exclusive_family: None,
        strength: 0,
        duration: None,
        tag_mode: TagMode::All,
        tags: BTreeSet::new(),
        modifiers: vec![Modifier::Add {
            property: id(ANGER),
            amount: points(-20),
        }],
        actions: Vec::new(),
    };
    Catalog::new(Rows {
        properties: vec![bar(ANGER), bar(FEAR)],
        types: vec![ProfileType {
            id: id(1),
            name: "any".to_owned(),
            properties: BTreeSet::from([id(ANGER), id(FEAR)]),
        }],
        effects: vec![soothed],
        profiles: vec![Profile {
            id: id(1),
            name: "person".to_owned(),
            type_id: id(1),
            family_id: None,
            parent_id: None,
            values: BTreeMap::new(),
            effects: BTreeSet::new(),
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

// Two groups of a hundred living together, each with that many far above on anger.
fn two(catalog: &Catalog, above: [u32; 2]) -> (Region, [Id<Entity>; 2]) {
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let groups = above.map(|above| {
        let group = region
            .create(
                catalog,
                Some(format!("crowd of {above}")),
                id(1),
                GameTime::START,
            )
            .expect("a known profile");
        region.make_group(group, 100).expect("some members");
        region
            .spread(catalog, group, id(ANGER), &BTreeMap::from([(2, above)]))
            .expect("a group on a bar");
        group
    });
    (region, groups)
}

fn counts(region: &Region, group: Id<Entity>) -> Vec<(i8, u32)> {
    let parts = region.parts(group, id(ANGER));
    parts.map(|(segment, part)| (segment, part.count)).collect()
}

fn merge(region: &mut Region, catalog: &Catalog) {
    region.merge_groups(catalog, day(30)).expect("sound groups");
}

#[test]
fn makes_one_of_two_groups_almost_alike() {
    let catalog = catalog_with(|_| {});
    let (mut region, [first, second]) = two(&catalog, [20, 30]);

    merge(&mut region, &catalog);

    assert_eq!(region.members(first), 200);
    assert_eq!(counts(&region, first), [(0, 150), (2, 50)]);
    assert!(region.group(second).is_none());
    assert!(counts(&region, second).is_empty());
    let ended = region.entity(second).expect("its facts name it");
    assert_eq!(ended.ended_at, Some(day(30)));
    assert_eq!(region.entities().count(), 1);
    assert_eq!(region.all_entities().count(), 2);
}

#[test]
fn keeps_two_groups_that_differ_more_than_the_world_allows() {
    let catalog = catalog_with(|_| {});
    let (mut region, _) = two(&catalog, [20, 31]);

    merge(&mut region, &catalog);

    assert_eq!(region.entities().count(), 2);
}

#[test]
fn keeps_two_groups_that_do_not_live_together() {
    let catalog = catalog_with(|_| {});
    let (mut region, [first, second]) = two(&catalog, [20, 20]);
    region.set_home(second, Some(first)).expect("a home");

    merge(&mut region, &catalog);

    assert_eq!(region.entities().count(), 2);
}

#[test]
fn keeps_two_groups_with_different_resting_values() {
    let catalog = catalog_with(|_| {});
    let (mut region, [_, second]) = two(&catalog, [20, 20]);
    let own = OwnValue {
        base: Some(points(5)),
        value: points(5),
    };
    region.values.insert((second, id(FEAR)), own);

    merge(&mut region, &catalog);

    assert_eq!(region.entities().count(), 2);
}

#[test]
fn keeps_an_effect_with_those_who_had_it() {
    let catalog = catalog_with(|_| {});
    let (mut region, [first, second]) = two(&catalog, [20, 20]);
    region
        .add_effect(&catalog, second, id(SOOTHED), GameTime::START)
        .expect("a known effect");

    merge(&mut region, &catalog);

    let put = &region.effects[&(first, id(SOOTHED))];
    assert_eq!(put.packets.iter().map(|p| p.members).sum::<u32>(), 100);
    assert_eq!(region.held_share(first, put, None), 500_000);
    assert!(!region.effects.contains_key(&(second, id(SOOTHED))));
}

#[test]
fn keeps_an_effect_both_had_as_a_whole() {
    let catalog = catalog_with(|_| {});
    let (mut region, [first, second]) = two(&catalog, [20, 20]);
    for group in [first, second] {
        region
            .add_effect(&catalog, group, id(SOOTHED), GameTime::START)
            .expect("a known effect");
    }

    merge(&mut region, &catalog);

    assert!(region.effects[&(first, id(SOOTHED))].packets.is_empty());
}

#[test]
fn averages_what_the_members_got_used_to() {
    let catalog = catalog_with(|_| {});
    let (mut region, [first, second]) = two(&catalog, [20, 20]);
    region.habits.insert((second, id(1)), 1_000);
    let habit = ActHabit {
        times: 2_000,
        last: day(3),
    };
    region.act_habits.insert((first, id(1), id(FEAR)), habit);

    merge(&mut region, &catalog);

    assert_eq!(region.habits.get(&(first, id(1))), Some(&500));
    let kept = region.act_habits[&(first, id(1), id(FEAR))];
    assert_eq!((kept.times, kept.last), (1_000, day(3)));
}

#[test]
fn moves_who_lived_in_the_group_that_ends() {
    let catalog = catalog_with(|_| {});
    let (mut region, [first, second]) = two(&catalog, [20, 20]);
    let guest = region
        .create(&catalog, None, id(1), GameTime::START)
        .expect("a known profile");
    region.set_home(guest, Some(second)).expect("a home");

    merge(&mut region, &catalog);

    assert_eq!(
        region.entity(guest).expect("there").lives_in_id,
        Some(first)
    );
}

#[test]
fn leaves_a_group_that_just_split_in_two() {
    let catalog = catalog_with(|_| {});
    let (mut region, [first, second]) = two(&catalog, [40, 40]);
    region.set_home(second, Some(first)).expect("a home");
    region
        .spread(
            &catalog,
            first,
            id(ANGER),
            &BTreeMap::from([(-2, 40), (2, 40)]),
        )
        .expect("a group on a bar");

    region.beat(&catalog, day(30), 1).expect("a day");

    assert_eq!(region.entities().count(), 3);
}

#[test]
fn keeps_the_temperaments_of_those_who_hold_an_effect() {
    let catalog = catalog_with(|_| {});
    let (mut region, [first, second]) = two(&catalog, [20, 20]);
    let packet = Packet {
        members: 15,
        since: day(1),
        until: None,
        of: Some(id(ANGER)),
        parts: BTreeMap::from([(2, 15)]),
    };
    let put = EntityEffect {
        since: day(1),
        until: None,
        by_id: None,
        packets: vec![packet],
    };
    region.effects.insert((first, id(SOOTHED)), put);
    region
        .add_effect(&catalog, second, id(SOOTHED), GameTime::START)
        .expect("a known effect");

    merge(&mut region, &catalog);

    let put = &region.effects[&(first, id(SOOTHED))];
    let held = |segment| -> u32 {
        let of_segment = put.packets.iter().filter_map(|p| p.parts.get(&segment));
        of_segment.sum()
    };
    // The 15 of one and the whole of the other: 20 far above and 80 in the middle.
    assert_eq!((held(2), held(0)), (35, 80));
}
