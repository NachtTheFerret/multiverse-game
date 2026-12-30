use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{
    Carrier, Effect, Modifier, Profile, ProfileType, Property, PropertyKind, Rules, TagMode,
    Visibility,
};
use crate::id::RegionId;
use crate::region::entity::{AddedProfile, EntityEffect, OwnTag, OwnValue, Packet, TagChange};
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
        splits_groups: true,
    }
}

fn catalog_with(change: impl FnOnce(&mut Rules)) -> Catalog {
    let mut rules = Rules {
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
        most_strikes: 24,
        effect_packets: 10,
        sorting_days: 30,
        split_share: 25,
        split_segment: 1,
        groups_per_place: 20,
        merge_gap: 10,
        crowd_curve: Rules::default_crowd_curve(),
        crowd_habit_property_id: None,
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
        reach: Default::default(),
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
            rooms: Vec::new(),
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

// The same two groups, with a change made to the second: do they still make one?
fn merged_after(change: impl FnOnce(&mut Region, Id<Entity>)) -> usize {
    let catalog = catalog_with(|_| {});
    let (mut region, [_, second]) = two(&catalog, [20, 20]);
    change(&mut region, second);
    merge(&mut region, &catalog);
    region
        .entities()
        .filter(|e| region.group(e.id).is_some())
        .count()
}

#[test]
fn keeps_two_groups_apart_for_any_difference_of_kin() {
    let place = |region: &mut Region| {
        let catalog = catalog_with(|_| {});
        region
            .create(&catalog, None, id(1), GameTime::START)
            .expect("a known profile")
    };
    assert_eq!(merged_after(|_, _| {}), 1);
    assert_eq!(
        merged_after(|region, second| {
            let there = place(region);
            region.set_location(second, Some(there)).expect("a place");
        }),
        2
    );
    assert_eq!(
        merged_after(|region, second| {
            let above = place(region);
            region.make_group(above, 1).expect("a member");
            region
                .spread(
                    &catalog_with(|_| {}),
                    above,
                    id(ANGER),
                    &BTreeMap::from([(-2, 1)]),
                )
                .expect("a group on a bar");
            region
                .set_parent_group(second, Some(above))
                .expect("a parent");
        }),
        3
    );
    let added = |until| AddedProfile {
        since: GameTime::START,
        until,
        degree: 100,
        origin_id: None,
        rank: 1,
    };
    assert_eq!(
        merged_after(|region, second| {
            region.profiles.insert((second, id(1)), added(None));
        }),
        2
    );
    // One that is over no longer tells them apart.
    assert_eq!(
        merged_after(|region, second| {
            region.profiles.insert((second, id(1)), added(Some(day(2))));
        }),
        1
    );
    let tag = OwnTag {
        change: TagChange::Adds,
        visibility: Visibility::Visible,
        cause_id: None,
    };
    assert_eq!(
        merged_after(|region, second| {
            region.tags.insert((second, id(1)), tag);
        }),
        2
    );
}

#[test]
fn keeps_a_group_that_waits_at_a_way_apart() {
    let waits = merged_after(|region, second| {
        let order = crate::region::trip::Queued {
            from: id(98),
            to: id(99),
            cross: false,
            until: None,
        };
        region.queued.insert(second, order);
    });

    assert_eq!(waits, 2);
}

#[test]
fn keeps_the_larger_group() {
    let catalog = catalog_with(|_| {});
    let (mut region, [first, second]) = two(&catalog, [20, 20]);
    region.make_group(second, 300).expect("some members");
    region
        .spread(&catalog, second, id(ANGER), &BTreeMap::from([(2, 60)]))
        .expect("a group on a bar");

    merge(&mut region, &catalog);

    assert_eq!(region.members(second), 400);
    assert!(region.group(first).is_none());
}

#[test]
fn averages_where_the_members_are() {
    let catalog = catalog_with(|_| {});
    let (mut region, [first, second]) = two(&catalog, [20, 20]);
    let part = region
        .parts
        .get_mut(&(second, id(ANGER), 0))
        .expect("a part");
    part.value = points(10);
    // All alike on fear: one at rest, the other a little afraid.
    let own = OwnValue {
        base: None,
        value: points(10),
    };
    region.values.insert((second, id(FEAR)), own);

    merge(&mut region, &catalog);

    assert_eq!(region.parts[&(first, id(ANGER), 0)].value, points(5));
    assert_eq!(region.values[&(first, id(FEAR))].value, points(5));
    assert!(!region.values.contains_key(&(second, id(FEAR))));
}

#[test]
fn keeps_each_end_of_an_effect_both_had_as_a_whole() {
    let catalog = catalog_with(|_| {});
    let (mut region, [first, second]) = two(&catalog, [20, 20]);
    for (group, end) in [(first, 31), (second, 55)] {
        let put = EntityEffect {
            since: day(1),
            until: Some(day(end)),
            by_id: (group == second).then_some(second),
            packets: Vec::new(),
        };
        region.effects.insert((group, id(SOOTHED)), put);
    }

    merge(&mut region, &catalog);

    let put = &region.effects[&(first, id(SOOTHED))];
    assert_eq!(region.held_share(first, put, None), 1_000_000);
    assert_eq!(put.by_id, Some(first));
    region.end_effects(day(32));
    let put = &region.effects[&(first, id(SOOTHED))];
    assert_eq!(region.held_share(first, put, None), 500_000);
}

#[test]
fn moves_subgroups_and_places_to_the_group_that_stays() {
    let catalog = catalog_with(|_| {});
    let (mut region, [first, second]) = two(&catalog, [20, 20]);
    let [sub, guest] = [(); 2].map(|()| {
        region
            .create(&catalog, None, id(1), GameTime::START)
            .expect("a known profile")
    });
    region.make_group(sub, 1).expect("a member");
    region
        .spread(&catalog, sub, id(ANGER), &BTreeMap::from([(-2, 1)]))
        .expect("a group on a bar");
    region
        .set_parent_group(sub, Some(second))
        .expect("a parent");
    region.set_location(guest, Some(second)).expect("a place");

    merge(&mut region, &catalog);

    assert_eq!(region.group(sub).expect("kept").parent_id, Some(first));
    let guest = region.entity(guest).expect("there");
    assert_eq!(guest.located_in_id, Some(first));
}

#[test]
fn leaves_an_ended_group_out_of_the_world() {
    let catalog = catalog_with(|_| {});
    let (mut region, [first, second]) = two(&catalog, [20, 20]);
    merge(&mut region, &catalog);
    let guest = region
        .create(&catalog, None, id(1), GameTime::START)
        .expect("a known profile");

    assert_eq!(
        region.set_home(guest, Some(second)),
        Err(EntityError::Ended(second))
    );
    for at in 31..=35 {
        region.beat(&catalog, day(at), 1).expect("a day");
    }
    assert!(!region.values.keys().any(|key| key.0 == second));
    assert!(region.entities().all(|entity| entity.id != second));
    assert_eq!(region.members(first), 200);
}
