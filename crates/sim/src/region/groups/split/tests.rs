use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{Carrier, Effect, Modifier, Profile, ProfileType, TagMode};
use crate::id::RegionId;
use crate::region::entity::{OwnValue, Packet};
use crate::region::habit::ActHabit;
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
    catalog_of(vec![bar(ANGER), bar(FEAR)], change)
}

fn catalog_of(properties: Vec<Property>, change: impl FnOnce(&mut Rules)) -> Catalog {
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
        properties,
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

// A group of a hundred, with that many far below and far above on anger.
fn crowd(catalog: &Catalog, below: u32, above: u32) -> (Region, Id<Entity>) {
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let group = region
        .create(catalog, Some("Crowd".to_owned()), id(1), GameTime::START)
        .expect("a known profile");
    region.make_group(group, 100).expect("some members");
    let segments = BTreeMap::from([(-2, below), (2, above)]);
    region
        .spread(catalog, group, id(ANGER), &segments)
        .expect("a group on a bar");
    (region, group)
}

// Each group, by its name, with its members.
fn groups(region: &Region) -> Vec<(String, u32)> {
    let named = |(&of, group): (&Id<Entity>, &Group)| {
        let name = region.entity(of).expect("a group").name.clone();
        (name.expect("named"), group.headcount)
    };
    region.groups.iter().map(named).collect()
}

fn counts(region: &Region, group: Id<Entity>, property: u64) -> Vec<(i8, u32)> {
    let parts = region.parts(group, id(property));
    parts.map(|(segment, part)| (segment, part.count)).collect()
}

fn second(region: &Region) -> Id<Entity> {
    *region.groups.keys().nth(1).expect("a second group")
}

#[test]
fn splits_a_group_whose_camps_are_far_apart() {
    let catalog = catalog_with(|_| {});
    let (mut region, group) = crowd(&catalog, 30, 40);

    region.split_groups(&catalog, day(30));

    assert_eq!(
        groups(&region),
        [("Crowd".to_owned(), 70), ("Crowd (2)".to_owned(), 30)]
    );
    assert_eq!(counts(&region, group, ANGER), [(0, 30), (2, 40)]);
    assert_eq!(counts(&region, second(&region), ANGER), [(-2, 30)]);
}

#[test]
fn keeps_whole_a_group_that_waits_at_a_way() {
    let catalog = catalog_with(|_| {});
    let (mut region, group) = crowd(&catalog, 50, 50);
    let order = crate::region::trip::Queued {
        from: id(98),
        to: id(99),
        cross: false,
        until: None,
    };
    region.queued.insert(group, order);

    region.split_groups(&catalog, day(30));

    assert_eq!(groups(&region).len(), 1);
}

#[test]
fn keeps_whole_a_group_divided_over_a_bar_that_splits_none() {
    let mut property = bar(ANGER);
    property.splits_groups = false;
    let catalog = catalog_of(vec![property, bar(FEAR)], |_| {});
    let (mut region, group) = crowd(&catalog, 30, 40);

    region.split_groups(&catalog, day(30));

    assert_eq!(groups(&region).len(), 1);
    let camps = region.camps(&catalog, group, id(ANGER));
    assert!(camps.is_some_and(|camps| !camps.splits && !camps.divided()));
}

#[test]
fn splits_on_the_first_bar_that_splits_groups_and_not_on_one_before_it() {
    let mut property = bar(ANGER);
    property.splits_groups = false;
    let catalog = catalog_of(vec![property, bar(FEAR)], |_| {});
    let (mut region, group) = crowd(&catalog, 30, 40);
    region
        .spread(
            &catalog,
            group,
            id(FEAR),
            &BTreeMap::from([(-2, 40), (2, 30)]),
        )
        .expect("a group on a bar");

    region.split_groups(&catalog, day(30));

    assert_eq!(
        groups(&region),
        [("Crowd".to_owned(), 60), ("Crowd (2)".to_owned(), 40)]
    );
    assert_eq!(counts(&region, second(&region), FEAR), [(-2, 40)]);
}

#[test]
fn keeps_a_group_with_a_camp_too_small() {
    let catalog = catalog_with(|_| {});
    let (mut region, _) = crowd(&catalog, 24, 60);

    region.split_groups(&catalog, day(30));

    assert_eq!(groups(&region).len(), 1);
}

#[test]
fn checks_only_as_often_as_the_world_says() {
    let catalog = catalog_with(|_| {});
    let (mut region, _) = crowd(&catalog, 30, 30);
    region.split_groups(&catalog, day(29));
    assert_eq!(groups(&region).len(), 1);

    let never = catalog_with(|rules| rules.sorting_days = 0);
    region.split_groups(&never, day(30));
    assert_eq!(groups(&region).len(), 1);
}

#[test]
fn splits_no_group_where_there_are_as_many_as_allowed() {
    let catalog = catalog_with(|rules| rules.groups_per_place = 1);
    let (mut region, _) = crowd(&catalog, 30, 30);

    region.split_groups(&catalog, day(30));

    assert_eq!(groups(&region).len(), 1);
}

#[test]
fn shares_the_other_bars_in_proportion() {
    let catalog = catalog_with(|_| {});
    let (mut region, group) = crowd(&catalog, 30, 40);
    let segments = BTreeMap::from([(-1, 33), (1, 17)]);
    region
        .spread(&catalog, group, id(FEAR), &segments)
        .expect("a group on a bar");

    region.split_groups(&catalog, day(30));

    let gone = second(&region);
    assert_eq!(counts(&region, group, FEAR), [(-1, 24), (0, 35), (1, 11)]);
    assert_eq!(counts(&region, gone, FEAR), [(-1, 9), (0, 15), (1, 6)]);
}

#[test]
fn leaves_an_effect_with_those_who_have_it() {
    let catalog = catalog_with(|_| {});
    let (mut region, group) = crowd(&catalog, 30, 40);
    region
        .put_effect(&catalog, group, id(SOOTHED), Some(50), day(0))
        .expect("a known effect");

    region.split_groups(&catalog, day(30));

    let held = |of| {
        let put = region.effects.get(&(of, id::<Effect>(SOOTHED)));
        put.map_or(0, |put| put.packets.iter().map(|p| p.members).sum())
    };
    assert_eq!((held(group), held(second(&region))), (35, 15));
}

#[test]
fn keeps_an_effect_of_all_on_both() {
    let catalog = catalog_with(|_| {});
    let (mut region, group) = crowd(&catalog, 30, 30);
    region
        .add_effect(&catalog, group, id(SOOTHED), GameTime::START)
        .expect("a known effect");

    region.split_groups(&catalog, day(30));

    let gone = second(&region);
    assert!(region.effects.contains_key(&(group, id(SOOTHED))));
    assert!(region.effects.contains_key(&(gone, id(SOOTHED))));
}

#[test]
fn numbers_the_groups_that_split_off() {
    let catalog = catalog_with(|_| {});
    let (region, _) = crowd(&catalog, 30, 30);

    assert_eq!(region.next_name("Crowd"), "Crowd (2)");
    assert_eq!(region.next_name("Crowd (7)"), "Crowd (2)");
    assert_eq!(region.next_name("Crowd (north)"), "Crowd (north) (2)");
}

#[test]
fn splits_on_the_beat() {
    let catalog = catalog_with(|_| {});
    let (mut region, group) = crowd(&catalog, 30, 40);
    let segments = BTreeMap::from([(-1, 33), (1, 17)]);
    region
        .spread(&catalog, group, id(FEAR), &segments)
        .expect("a group on a bar");

    for at in 1..=200 {
        region
            .put_effect(&catalog, group, id(SOOTHED), Some(3), day(at))
            .expect("a known effect");
        region.beat(&catalog, day(at), 1).expect("a day");
    }

    assert!(groups(&region).len() >= 2);
    // Nobody is made or lost, on any bar.
    let total: u32 = region.groups.values().map(|group| group.headcount).sum();
    assert_eq!(total, 100);
    for (&of, group) in &region.groups {
        for property in [ANGER, FEAR] {
            let placed: u32 = counts(&region, of, property).iter().map(|c| c.1).sum();
            assert!(placed == 0 || placed == group.headcount);
        }
    }
}

#[test]
fn moves_those_who_are_below_today_whatever_their_temperament() {
    let catalog = catalog_with(|_| {});
    let (mut region, group) = crowd(&catalog, 30, 40);
    // Those of the middle temperament are calmer than usual today.
    let middle = region
        .parts
        .get_mut(&(group, id(ANGER), 0))
        .expect("a part");
    middle.value = points(-20);

    region.split_groups(&catalog, day(30));

    assert_eq!(counts(&region, group, ANGER), [(2, 40)]);
    assert_eq!(counts(&region, second(&region), ANGER), [(-2, 30), (0, 30)]);
}

#[test]
fn keeps_on_both_what_the_members_are_and_got_used_to() {
    let catalog = catalog_with(|_| {});
    let (mut region, group) = crowd(&catalog, 30, 40);
    let own = OwnValue {
        base: Some(points(5)),
        value: points(7),
    };
    region.values.insert((group, id(FEAR)), own);
    region.habits.insert((group, id(1)), 1_000);
    let habit = ActHabit {
        times: 2_000,
        last: day(3),
    };
    region.act_habits.insert((group, id(1), id(FEAR)), habit);
    region.waits.insert((id(1), group), day(40));

    region.split_groups(&catalog, day(30));

    let gone = second(&region);
    assert_eq!(region.values.get(&(gone, id(FEAR))), Some(&own));
    assert_eq!(region.habits.get(&(gone, id(1))), Some(&1_000));
    assert_eq!(
        region.act_habits.get(&(gone, id(1), id(FEAR))),
        Some(&habit)
    );
    assert_eq!(region.waits.get(&(id(1), gone)), Some(&day(40)));
}

#[test]
fn sends_an_effect_with_the_temperaments_that_hold_it() {
    let catalog = catalog_with(|_| {});
    let (mut region, group) = crowd(&catalog, 30, 40);
    let packet = Packet {
        members: 30,
        since: day(1),
        until: None,
        of: Some(id(ANGER)),
        parts: BTreeMap::from([(-2, 20), (2, 10)]),
    };
    let put = EntityEffect {
        since: day(1),
        until: None,
        by_id: None,
        packets: vec![packet],
    };
    region.effects.insert((group, id(SOOTHED)), put);

    region.split_groups(&catalog, day(30));

    let held = |of| region.effects[&(of, id::<Effect>(SOOTHED))].packets[0].clone();
    assert_eq!(held(group).parts, BTreeMap::from([(2, 10)]));
    assert_eq!(held(second(&region)).parts, BTreeMap::from([(-2, 20)]));
    assert_eq!(held(second(&region)).members, 20);
}

#[test]
fn takes_along_what_a_group_remembers_of_a_home_left_behind() {
    let catalog = catalog_with(|_| {});
    let (mut region, group) = crowd(&catalog, 30, 40);
    region.remembered.insert((group, id(FEAR)), points(40));

    region.split_groups(&catalog, day(30));

    let kept = region.remembered.get(&(second(&region), id(FEAR)));
    assert_eq!(kept, Some(&points(40)));
}
