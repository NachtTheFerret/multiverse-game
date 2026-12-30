use std::collections::BTreeSet;

use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{
    Action, Carrier, Condition, Deed, Effect, Modifier, Profile, ProfileType, TagMode, Target,
    Test, Trigger,
};
use crate::id::RegionId;
use crate::region::entity::OwnValue;
use crate::time::{GameTime, SECONDS_PER_DAY};

const ANGER: u64 = 1;
const STRENGTH: u64 = 2;
const PERSON: u64 = 1;
const OUTBURST: u64 = 2;

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

fn points(points: i64) -> Value {
    Value::from_points(points).expect("a small number of points")
}

fn property(counter: u64, kind: PropertyKind) -> Property {
    Property {
        id: id(counter),
        name: format!("property {counter}"),
        kind,
        carried_by: Carrier::Mind,
        default_min: points(if kind == PropertyKind::Number {
            0
        } else {
            -100
        }),
        default_max: points(100),
        default_speed: points(4),
        reference: points(10),
        pacing: Default::default(),
        splits_groups: false,
    }
}

fn profile(counter: u64, trigger_id: Option<Id<Trigger>>) -> Profile {
    Profile {
        rooms: Vec::new(),
        id: id(counter),
        name: format!("profile {counter}"),
        type_id: id(1),
        family_id: None,
        parent_id: None,
        values: BTreeMap::new(),
        effects: Default::default(),
        trigger_id,
        aims: false,
        kept: false,
        tags: Vec::new(),
    }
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
    }
}

// Anger and strength for everyone, and an outburst from anyone who is not calm.
fn catalog() -> Catalog {
    catalog_with(Vec::new())
}

fn catalog_with(effects: Vec<Effect>) -> Catalog {
    // An effect that does something comes with the outburst; the others are put by hand.
    let acts = effects.iter().any(|effect| !effect.actions.is_empty());
    let trigger = Trigger {
        id: id(1),
        name: "outburst".to_owned(),
        conditions: vec![Condition {
            share: None,
            on: Target::Actor,
            test: Test::AtLeast {
                property: id(ANGER),
                value: points(10),
            },
        }],
        chance: 10_000,
        cooldown: SECONDS_PER_DAY,
    };
    let brought = effects
        .iter()
        .map(|effect| effect.id)
        .filter(|_| acts)
        .collect();
    Catalog::new(Rows {
        properties: vec![
            property(ANGER, PropertyKind::Bar),
            property(STRENGTH, PropertyKind::Number),
        ],
        types: vec![ProfileType {
            id: id(1),
            name: "any".to_owned(),
            properties: BTreeSet::from([id(ANGER), id(STRENGTH)]),
        }],
        triggers: vec![trigger],
        effects,
        profiles: vec![
            profile(PERSON, None),
            Profile {
                parent_id: Some(id(PERSON)),
                effects: brought,
                ..profile(OUTBURST, Some(id(1)))
            },
        ],
        rules: Some(rules()),
        ..Rows::default()
    })
    .expect("a sound catalogue")
}

fn born(region: &mut Region, catalog: &Catalog) -> Id<Entity> {
    region
        .create(catalog, None, id(PERSON), GameTime::START)
        .expect("a known profile")
}

// A region with one group of that many.
fn group(headcount: u32) -> (Region, Catalog, Id<Entity>) {
    let catalog = catalog();
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let group = born(&mut region, &catalog);
    region.make_group(group, headcount).expect("some members");
    (region, catalog, group)
}

fn segments(written: &[(i8, u32)]) -> BTreeMap<i8, u32> {
    written.iter().copied().collect()
}

#[test]
fn spreads_the_members_around_the_rest_of_the_group() {
    let (mut region, catalog, group) = group(2_000);
    let written = segments(&[(-2, 100), (-1, 300), (1, 350), (2, 150)]);

    region
        .spread(&catalog, group, id(ANGER), &written)
        .expect("fewer than the group");

    let parts: Vec<_> = region
        .parts(group, id(ANGER))
        .map(|(segment, part)| (segment, part.count, part.value.thousandths()))
        .collect();
    assert_eq!(
        parts,
        [
            (-2, 100, -58_000),
            (-1, 300, -30_500),
            (0, 1_100, 0),
            (1, 350, 30_500),
            (2, 150, 58_000),
        ]
    );
    let read = region
        .distribution(&catalog, group, id(ANGER))
        .expect("a bar");
    assert_eq!(read, [0, 0, 100, 300, 1_100, 350, 150, 0, 0]);
}

#[test]
fn tells_where_each_temperament_rests_and_where_it_is_today() {
    let (mut region, catalog, group) = group(100);
    region
        .spread(&catalog, group, id(ANGER), &segments(&[(2, 40)]))
        .expect("a group on a bar");

    let temperaments = region
        .temperaments(&catalog, group, id(ANGER))
        .expect("a group on a bar");

    let told: Vec<_> = temperaments
        .iter()
        .map(|each| (each.count, each.rest, each.now))
        .collect();
    let at = |segment| middle(&rules(), segment);
    assert_eq!(told, [(60, at(0), at(0)), (40, at(2), at(2))]);
}

#[test]
fn counts_everyone_at_the_value_of_the_group_when_all_are_alike() {
    let (mut region, catalog, group) = group(40);
    region
        .set_own_base(&catalog, group, id(ANGER), points(50))
        .expect("within the limits");

    let read = region
        .distribution(&catalog, group, id(ANGER))
        .expect("a bar");

    assert_eq!(read, [0, 0, 0, 0, 0, 0, 40, 0, 0]);
    assert_eq!(region.parts(group, id(ANGER)).count(), 0);
}

#[test]
fn keeps_a_part_within_the_bar_without_losing_members() {
    let (mut region, catalog, group) = group(10);
    region
        .set_own_base(&catalog, group, id(ANGER), points(90))
        .expect("within the limits");

    region
        .spread(&catalog, group, id(ANGER), &segments(&[(4, 4)]))
        .expect("fewer than the group");

    let read = region
        .distribution(&catalog, group, id(ANGER))
        .expect("a bar");
    assert_eq!(read, [0, 0, 0, 0, 0, 0, 0, 0, 10]);
    let values: Vec<_> = region
        .parts(group, id(ANGER))
        .map(|(_, p)| p.value)
        .collect();
    assert_eq!(values, [points(90), points(100)]);
}

#[test]
fn refuses_to_place_more_members_than_the_group_counts() {
    let (mut region, catalog, group) = group(10);

    let refused = region.spread(&catalog, group, id(ANGER), &segments(&[(1, 6), (2, 5)]));

    assert_eq!(
        refused,
        Err(EntityError::TooManyPlaced {
            placed: 11,
            headcount: 10
        })
    );
    assert_eq!(region.parts(group, id(ANGER)).count(), 0);
}

#[test]
fn refuses_a_segment_that_cannot_be_written() {
    let (mut region, catalog, group) = group(10);

    for segment in [0, 5, -5] {
        let refused = region.spread(&catalog, group, id(ANGER), &segments(&[(segment, 1)]));
        assert_eq!(refused, Err(EntityError::Segment(segment)));
    }
}

#[test]
fn refuses_to_spread_a_number_or_a_person() {
    let (mut region, catalog, group) = group(10);
    let person = born(&mut region, &catalog);
    let written = segments(&[(1, 1)]);

    let number = region.spread(&catalog, group, id(STRENGTH), &written);
    let alone = region.spread(&catalog, person, id(ANGER), &written);

    assert_eq!(number, Err(EntityError::NotABar(id(STRENGTH))));
    assert_eq!(alone, Err(EntityError::NotAGroup(person)));
    assert_eq!(region.make_group(person, 0), Err(EntityError::EmptyGroup));
}

#[test]
fn counts_the_members_of_subgroups_once_in_their_parent() {
    let (mut region, catalog, parent) = group(100);
    let below = born(&mut region, &catalog);
    let lowest = born(&mut region, &catalog);
    region.make_group(below, 30).expect("some members");
    region.make_group(lowest, 5).expect("some members");
    region
        .set_parent_group(below, Some(parent))
        .expect("a group");
    region
        .set_parent_group(lowest, Some(below))
        .expect("a group");

    assert_eq!(region.total_headcount(parent), Ok(135));
    assert_eq!(region.total_headcount(below), Ok(35));
}

#[test]
fn refuses_a_group_inside_itself_or_inside_a_person() {
    let (mut region, catalog, parent) = group(100);
    let below = born(&mut region, &catalog);
    let person = born(&mut region, &catalog);
    region.make_group(below, 30).expect("some members");
    region
        .set_parent_group(below, Some(parent))
        .expect("a group");

    let looped = region.set_parent_group(parent, Some(below));
    let alone = region.set_parent_group(below, Some(person));

    assert_eq!(looped, Err(EntityError::InsideItself(parent)));
    assert_eq!(alone, Err(EntityError::NotAGroup(person)));
    assert_eq!(region.group(parent).expect("a group").parent_id, None);
}

#[test]
fn moves_a_group_as_a_person() {
    let (mut region, catalog, group) = group(100);
    let person = born(&mut region, &catalog);
    // Both are away from their rest, so both would come back towards it and burst out.
    for entity in [group, person] {
        let own = OwnValue {
            base: None,
            value: points(40),
        };
        region.values.insert((entity, id(ANGER)), own);
    }

    for day in 1..=2 {
        let now = GameTime::from_seconds(day * SECONDS_PER_DAY);
        region.beat(&catalog, now, 1).expect("a sound region");
    }

    let went = |of| region.values[&(of, id(ANGER))].value;
    assert!(went(group) < points(40));
}

#[test]
fn writes_nothing_about_groups_for_a_world_without_one() {
    let catalog = catalog();
    let mut region = Region::new(RegionId::default(), GameTime::START);
    born(&mut region, &catalog);
    let (with_group, ..) = group(10);

    let without = rmp_serde::to_vec_named(&region).expect("writable");
    let with = rmp_serde::to_vec_named(&with_group).expect("writable");

    let names = |bytes: &[u8], name: &str| bytes.windows(name.len()).any(|w| w == name.as_bytes());
    assert!(!names(&without, "groups") && !names(&without, "parts"));
    assert!(names(&with, "groups"));
}

#[test]
fn reads_each_part_with_the_effects_on_the_group() {
    let effect = Effect {
        id: id(1),
        name: "fright".to_owned(),
        exclusive_family: None,
        strength: 1,
        duration: None,
        tag_mode: TagMode::All,
        tags: Default::default(),
        modifiers: vec![Modifier::Add {
            property: id(ANGER),
            amount: points(20),
        }],
        actions: Vec::new(),
        reach: Default::default(),
    };
    let (mut region, _, group) = group(10);
    let catalog = catalog_with(vec![effect]);
    region
        .spread(&catalog, group, id(ANGER), &segments(&[(1, 4)]))
        .expect("fewer than the group");

    region
        .add_effect(&catalog, group, id(1), GameTime::START)
        .expect("a known effect");

    // Six go from 0 to 20 and four from 30.5 to 50.5, while what is stored does not move.
    let read = region
        .distribution(&catalog, group, id(ANGER))
        .expect("a bar");
    assert_eq!(read, [0, 0, 0, 0, 0, 6, 4, 0, 0]);
    let stored: Vec<_> = region
        .parts(group, id(ANGER))
        .map(|(_, p)| p.value)
        .collect();
    assert_eq!(stored, [Value::ZERO, Value::from_thousandths(30_500)]);
}

#[test]
fn keeps_groups_and_their_parts_through_a_save() {
    let (mut region, catalog, group) = group(2_000);
    region
        .spread(&catalog, group, id(ANGER), &segments(&[(-1, 300)]))
        .expect("fewer than the group");

    let bytes = crate::photo::take_region(&region);
    let photos = crate::photo::Photos {
        core: crate::photo::take_core(&crate::world::World::new(1)),
        regions: BTreeMap::from([(region.id(), bytes)]),
    };
    let world = crate::photo::load(&photos).expect("a sound photo");

    let loaded = world.regions().next().expect("the region");
    assert_eq!(loaded.group(group), region.group(group));
    assert_eq!(
        loaded.parts(group, id(ANGER)).collect::<Vec<_>>(),
        region.parts(group, id(ANGER)).collect::<Vec<_>>()
    );
}

#[test]
fn does_to_a_group_what_an_act_does_to_those_present() {
    let soothing = Effect {
        id: id(1),
        name: "soothing".to_owned(),
        exclusive_family: None,
        strength: 1,
        duration: None,
        tag_mode: TagMode::All,
        tags: Default::default(),
        modifiers: Vec::new(),
        actions: vec![Action {
            on: Target::Present,
            with_tag: None,
            deed: Deed::Change {
                property: id(ANGER),
                amount: points(-10),
                lasting: false,
            },
            wears: None,
        }],
        reach: Default::default(),
    };
    let (mut region, _, group) = group(100);
    let catalog = catalog_with(vec![soothing]);
    let person = born(&mut region, &catalog);
    let place = born(&mut region, &catalog);
    for entity in [group, person] {
        region.set_location(entity, Some(place)).expect("a place");
        let own = OwnValue {
            base: None,
            value: points(40),
        };
        region.values.insert((entity, id(ANGER)), own);
    }

    for day in 1..=2 {
        let now = GameTime::from_seconds(day * SECONDS_PER_DAY);
        region.beat(&catalog, now, 1).expect("a sound region");
    }

    assert!(region.values[&(person, id(ANGER))].value <= points(30));
    // Its members lost what the person lost: without the act it would be at 36.864.
    let went = region.values[&(group, id(ANGER))].value;
    assert!(went <= points(30), "{went:?}");
}
