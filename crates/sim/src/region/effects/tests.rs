use std::collections::{BTreeMap, BTreeSet};

use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{Carrier, Gesture, ProfileTag, ProfileType, Reach, Visibility};
use crate::id::RegionId;
use crate::region::entity::Packet;

const AGILITY: u64 = 1;
const ANGER: u64 = 2;
const HUMAN: u64 = 1;
const VAMPIRE_KIND: u64 = 2;
const UNDEAD: u64 = 1;
const ALIVE: u64 = 2;
const VAMPIRE: u64 = 1;
const WOUNDED: u64 = 2;
const IMMUNE: u64 = 3;
const CURSE: u64 = 4;
const BLESSING: u64 = 5;
const NUMB: u64 = 6;
const HOLY: u64 = 7;

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

fn points(points: i64) -> Value {
    Value::from_points(points).expect("a small number of points")
}

fn add(property: u64, amount: i64) -> Modifier {
    Modifier::Add {
        property: id(property),
        amount: points(amount),
    }
}

fn percent(ratio: i32) -> Modifier {
    Modifier::Percent {
        property: id(AGILITY),
        ratio,
    }
}

fn effect(counter: u64, modifiers: Vec<Modifier>) -> Effect {
    Effect {
        id: id(counter),
        name: format!("effect {counter}"),
        exclusive_family: None,
        strength: 0,
        duration: None,
        tag_mode: TagMode::All,
        tags: BTreeSet::new(),
        modifiers,
        actions: Vec::new(),
        reach: Default::default(),
    }
}

fn property(counter: u64, kind: PropertyKind) -> Property {
    let min = if kind == PropertyKind::Number {
        0
    } else {
        -100
    };
    Property {
        id: id(counter),
        name: format!("property {counter}"),
        kind,
        carried_by: Carrier::Mind,
        default_min: points(min),
        default_max: points(100),
        default_speed: points(4),
        reference: points(10),
        pacing: Default::default(),
        splits_groups: false,
    }
}

fn profile(counter: u64, parent: Option<u64>, effects: &[u64]) -> Profile {
    let base = |counter: u64, value| {
        let rule = crate::catalog::records::PropertyRule {
            base: Some(points(value)),
            ..Default::default()
        };
        (id(counter), rule)
    };
    Profile {
        id: id(counter),
        name: format!("profile {counter}"),
        type_id: id(1),
        family_id: None,
        parent_id: parent.map(id),
        values: if parent.is_none() {
            BTreeMap::from([base(AGILITY, 12), base(ANGER, 0)])
        } else {
            BTreeMap::new()
        },
        tags: vec![ProfileTag {
            tag_id: id(if counter == VAMPIRE_KIND {
                UNDEAD
            } else {
                ALIVE
            }),
            gesture: Gesture::Gives,
            visibility: Visibility::Visible,
        }],
        effects: effects.iter().map(|&effect| id(effect)).collect(),
        trigger_id: None,
        aims: false,
        kept: false,
        rooms: Vec::new(),
    }
}

fn rows() -> Rows {
    let tag = |counter| crate::catalog::records::Tag {
        id: id(counter),
        name: format!("tag {counter}"),
    };
    let family = |mut effect: Effect, strength| {
        effect.exclusive_family = Some("fate".to_owned());
        effect.strength = strength;
        effect
    };
    let mut holy = effect(HOLY, vec![add(AGILITY, 1)]);
    holy.tags = BTreeSet::from([id(UNDEAD), id(ALIVE)]);
    Rows {
        properties: vec![
            property(AGILITY, PropertyKind::Number),
            property(ANGER, PropertyKind::Bar),
        ],
        tags: vec![tag(UNDEAD), tag(ALIVE)],
        types: vec![ProfileType {
            id: id(1),
            name: "any".to_owned(),
            properties: [id(AGILITY), id(ANGER)].into(),
        }],
        families: Vec::new(),
        links: Vec::new(),
        triggers: Vec::new(),
        rules: None,
        profiles: vec![
            profile(HUMAN, None, &[]),
            profile(VAMPIRE_KIND, Some(HUMAN), &[VAMPIRE]),
        ],
        effects: vec![
            effect(VAMPIRE, vec![add(AGILITY, 4), percent(1_000)]),
            effect(WOUNDED, vec![percent(-2_000)]),
            effect(
                IMMUNE,
                vec![Modifier::CutEffect {
                    effect: id(WOUNDED),
                }],
            ),
            family(effect(CURSE, vec![add(ANGER, 10)]), 1),
            family(effect(BLESSING, vec![add(ANGER, -5)]), 2),
            effect(
                NUMB,
                vec![Modifier::CutProperty {
                    property: id(ANGER),
                }],
            ),
            holy,
        ],
    }
}

fn world(effects: &[u64]) -> (Catalog, Region, Id<Entity>) {
    let catalog = Catalog::new(rows()).expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let someone = region
        .create(&catalog, None, id(HUMAN), GameTime::START)
        .expect("a known profile");
    for &effect in effects {
        region
            .add_effect(&catalog, someone, id(effect), GameTime::START)
            .expect("a known effect");
    }
    (catalog, region, someone)
}

fn read(catalog: &Catalog, region: &Region, entity: Id<Entity>, property: u64) -> String {
    let found = region.resolve(catalog, entity, id(property));
    found.expect("a known property").value.to_string()
}

fn agility(effects: &[u64]) -> String {
    let (catalog, region, someone) = world(effects);
    read(&catalog, &region, someone, AGILITY)
}

#[test]
fn adds_points_before_the_sum_of_percentages() {
    assert_eq!(agility(&[VAMPIRE]), "17.6");
    assert_eq!(agility(&[VAMPIRE, WOUNDED]), "14.4");
}

#[test]
fn lets_an_immunity_cancel_a_whole_effect() {
    assert_eq!(agility(&[VAMPIRE, WOUNDED, IMMUNE]), "17.6");
}

#[test]
fn counts_an_added_profile_at_its_degree() {
    let (catalog, mut region, someone) = world(&[]);
    region
        .add_profile(&catalog, someone, id(VAMPIRE_KIND), GameTime::START)
        .expect("a known profile");
    region
        .profiles
        .get_mut(&(someone, id(VAMPIRE_KIND)))
        .expect("just added")
        .degree = 30;

    assert_eq!(read(&catalog, &region, someone, AGILITY), "13.596");
}

#[test]
fn counts_effects_once_however_often_a_value_is_read() {
    let (catalog, region, someone) = world(&[VAMPIRE]);
    let first = region.resolve(&catalog, someone, id(AGILITY));
    let found = first.expect("a known property");

    assert_eq!(found.moment, points(12));
    assert_eq!(found.rest, points(12));
    assert_eq!(read(&catalog, &region, someone, AGILITY), "17.6");
}

#[test]
fn keeps_only_the_strongest_effect_of_a_family() {
    let (catalog, region, someone) = world(&[CURSE, BLESSING]);
    let found = region.resolve(&catalog, someone, id(ANGER));

    let statuses: Vec<_> = found
        .expect("a known property")
        .effects
        .iter()
        .map(|applied| applied.status)
        .collect();
    assert_eq!(statuses, [EffectStatus::Weaker, EffectStatus::Counted]);
    assert_eq!(read(&catalog, &region, someone, ANGER), "-5");
}

#[test]
fn cancels_every_modifier_of_a_cut_property() {
    let (catalog, region, someone) = world(&[CURSE, NUMB]);

    assert_eq!(read(&catalog, &region, someone, ANGER), "0");
}

#[test]
fn needs_all_the_tags_of_an_effect_or_any_of_them() {
    let (catalog, region, someone) = world(&[HOLY]);
    assert_eq!(read(&catalog, &region, someone, AGILITY), "12");

    let mut rows = rows();
    rows.effects[6].tag_mode = TagMode::Any;
    let catalog = Catalog::new(rows).expect("a sound catalogue");

    assert_eq!(read(&catalog, &region, someone, AGILITY), "13");
}

#[test]
fn ends_an_effect_when_its_time_is_over() {
    let mut rows = rows();
    rows.effects[1].duration = Some(10);
    let catalog = Catalog::new(rows).expect("a sound catalogue");
    let (_, mut region, someone) = world(&[]);
    region
        .add_effect(&catalog, someone, id(WOUNDED), GameTime::START)
        .expect("a known effect");

    region.end_effects(GameTime::from_seconds(9));
    assert_eq!(read(&catalog, &region, someone, AGILITY), "9.6");
    region.end_effects(GameTime::from_seconds(10));

    assert_eq!(read(&catalog, &region, someone, AGILITY), "12");
}

#[test]
fn refuses_a_percentage_on_a_bar() {
    let mut rows = rows();
    rows.effects[0].modifiers = vec![Modifier::Percent {
        property: id(ANGER),
        ratio: 100,
    }];

    assert!(matches!(
        Catalog::new(rows),
        Err(crate::catalog::CatalogError::PercentOnBar { .. })
    ));
}

#[test]
fn lets_an_effect_move_the_limits_and_the_pace() {
    let mut rows = rows();
    rows.effects[1].modifiers = vec![
        Modifier::AddMax {
            property: id(AGILITY),
            amount: points(-90),
        },
        Modifier::AddSpeed {
            property: id(AGILITY),
            amount: points(2),
        },
    ];
    let catalog = Catalog::new(rows).expect("a sound catalogue");
    let (_, region, someone) = world(&[WOUNDED]);

    let found = region.resolve(&catalog, someone, id(AGILITY));
    let found = found.expect("a known property");

    assert_eq!(found.limits.max, points(10));
    assert_eq!(found.limits.speed, points(6));
    assert_eq!(found.value, points(10));
}

fn statuses(catalog: &Catalog, region: &Region, entity: Id<Entity>) -> Vec<EffectStatus> {
    let effects = region.effects(catalog, entity).expect("a known entity");
    effects.iter().map(|active| active.status).collect()
}

#[test]
fn counts_the_same_effect_from_two_sources_once() {
    let (catalog, mut region, someone) = world(&[VAMPIRE]);
    region
        .add_profile(&catalog, someone, id(VAMPIRE_KIND), GameTime::START)
        .expect("a known profile");

    assert_eq!(read(&catalog, &region, someone, AGILITY), "17.6");
}

#[test]
fn names_every_source_of_an_effect_it_counts_once() {
    let (catalog, mut region, someone) = world(&[VAMPIRE]);
    region
        .add_profile(&catalog, someone, id(VAMPIRE_KIND), GameTime::START)
        .expect("a known profile");

    let effects = region.effects(&catalog, someone).expect("a known entity");

    assert_eq!(
        effects
            .iter()
            .map(|e| e.sources.clone())
            .collect::<Vec<_>>(),
        [vec![
            EffectSource::Profile(id(VAMPIRE_KIND)),
            EffectSource::Own
        ]]
    );
}

#[test]
fn names_a_profile_once_however_it_is_reached() {
    let mut rows = rows();
    rows.profiles[1].id = id(3);
    rows.profiles.push(profile(4, Some(3), &[]));
    let catalog = Catalog::new(rows).expect("a sound catalogue");
    let (_, mut region, _) = world(&[]);
    let kin = region
        .create(&catalog, None, id(3), GameTime::START)
        .expect("a known profile");
    region
        .add_profile(&catalog, kin, id(4), GameTime::START)
        .expect("a known profile");

    let effects = region.effects(&catalog, kin).expect("a known entity");

    assert_eq!(effects[0].sources, [EffectSource::Profile(id(3))]);
}

#[test]
fn keeps_the_latest_of_two_effects_as_strong_as_each_other() {
    let mut rows = rows();
    rows.effects[4].strength = 1;
    let catalog = Catalog::new(rows).expect("a sound catalogue");
    let (_, mut region, someone) = world(&[BLESSING]);
    region
        .add_effect(&catalog, someone, id(CURSE), GameTime::from_seconds(1))
        .expect("a known effect");

    assert_eq!(read(&catalog, &region, someone, ANGER), "10");
}

#[test]
fn lets_what_is_cancelled_or_weaker_cancel_nothing() {
    let cut = |effect| Modifier::CutEffect { effect: id(effect) };
    let mut rows = rows();
    rows.effects[3].modifiers = vec![cut(VAMPIRE)];
    let catalog = Catalog::new(rows.clone()).expect("a sound catalogue");
    let (_, region, someone) = world(&[VAMPIRE, CURSE, BLESSING]);
    assert_eq!(read(&catalog, &region, someone, AGILITY), "17.6");

    // The immunity cancels the wound, which then cancels nothing.
    rows.effects[1].modifiers = vec![cut(VAMPIRE)];
    let catalog = Catalog::new(rows).expect("a sound catalogue");
    let (_, region, someone) = world(&[VAMPIRE, WOUNDED, IMMUNE]);
    assert_eq!(
        statuses(&catalog, &region, someone),
        [
            EffectStatus::Counted,
            EffectStatus::Cut,
            EffectStatus::Counted
        ]
    );
}

#[test]
fn applies_the_limits_after_the_percentages() {
    let mut rows = rows();
    rows.effects[0].modifiers = vec![Modifier::AddMax {
        property: id(AGILITY),
        amount: points(-90),
    }];
    rows.effects[1].modifiers = vec![percent(-2_000)];
    let catalog = Catalog::new(rows).expect("a sound catalogue");
    let (_, region, someone) = world(&[VAMPIRE, WOUNDED]);

    let found = region.resolve(&catalog, someone, id(AGILITY));
    let found = found.expect("a known property");

    assert_eq!(found.value.to_string(), "9.6");
    assert_eq!(found.effects[0].max, points(-90));
}

#[test]
fn moves_the_minimum_and_keeps_a_bar_within_its_ends() {
    let mut rows = rows();
    rows.effects[0].modifiers = vec![
        Modifier::AddMin {
            property: id(ANGER),
            amount: points(120),
        },
        Modifier::AddMax {
            property: id(ANGER),
            amount: points(50),
        },
    ];
    let catalog = Catalog::new(rows).expect("a sound catalogue");
    let (_, region, someone) = world(&[VAMPIRE]);

    let found = region.resolve(&catalog, someone, id(ANGER));
    let found = found.expect("a known property");

    assert_eq!(
        (found.limits.min, found.limits.max, found.value),
        (points(20), points(100), points(20))
    );
}

#[test]
fn refuses_an_amount_too_large_to_add_up() {
    let mut rows = rows();
    rows.effects[0].modifiers = vec![add(AGILITY, 2_000_000_000_000)];

    assert!(matches!(
        Catalog::new(rows),
        Err(crate::catalog::CatalogError::TooLarge(_))
    ));
}

#[test]
fn takes_the_highest_degree_of_an_effect_from_two_sources() {
    let mut rows = rows();
    rows.profiles[0].effects = [id(VAMPIRE)].into();
    let catalog = Catalog::new(rows).expect("a sound catalogue");
    let (_, mut region, someone) = world(&[]);
    region
        .add_profile(&catalog, someone, id(VAMPIRE_KIND), GameTime::START)
        .expect("a known profile");
    region
        .profiles
        .get_mut(&(someone, id(VAMPIRE_KIND)))
        .expect("just added")
        .degree = 30;

    assert_eq!(read(&catalog, &region, someone, AGILITY), "17.6");
}

#[test]
fn drops_both_effects_that_cancel_each_other() {
    let cut = |effect| vec![Modifier::CutEffect { effect: id(effect) }];
    let mut rows = rows();
    rows.effects[0].modifiers = cut(WOUNDED);
    rows.effects[1].modifiers = cut(VAMPIRE);
    let catalog = Catalog::new(rows).expect("a sound catalogue");
    let (_, region, someone) = world(&[VAMPIRE, WOUNDED]);

    assert_eq!(
        statuses(&catalog, &region, someone),
        [EffectStatus::Cut, EffectStatus::Cut]
    );
}

#[test]
fn follows_a_chain_of_cancels_to_its_end() {
    let cut = |effect| vec![Modifier::CutEffect { effect: id(effect) }];
    let mut rows = rows();
    rows.effects[0].modifiers = cut(WOUNDED);
    rows.effects[1].modifiers = cut(IMMUNE);
    rows.effects[2].modifiers = cut(CURSE);
    rows.effects[3].modifiers = cut(BLESSING);
    let catalog = Catalog::new(rows).expect("a sound catalogue");
    let (_, region, someone) = world(&[VAMPIRE, WOUNDED, IMMUNE, CURSE, BLESSING]);

    assert_eq!(
        statuses(&catalog, &region, someone),
        [
            EffectStatus::Counted,
            EffectStatus::Cut,
            EffectStatus::Counted,
            EffectStatus::Cut,
            EffectStatus::Counted
        ]
    );
}

#[test]
fn never_turns_a_number_negative_with_percentages() {
    let mut rows = rows();
    rows.effects[1].modifiers = vec![percent(-20_000)];
    let catalog = Catalog::new(rows).expect("a sound catalogue");
    let (_, region, someone) = world(&[WOUNDED]);

    let found = region.resolve(&catalog, someone, id(AGILITY));

    let found = found.expect("a known property");
    assert_eq!(found.value, Value::ZERO);
    // The factor stops at zero by itself: no limit had to step in.
    assert!(!found.limited);
}

#[test]
fn lets_the_stored_value_go_where_an_effect_opens_the_way() {
    let mut rows = rows();
    rows.effects[0].modifiers = vec![Modifier::AddMax {
        property: id(AGILITY),
        amount: points(50),
    }];
    let catalog = Catalog::new(rows).expect("a sound catalogue");
    let (_, mut region, someone) = world(&[VAMPIRE]);
    let stored = crate::region::entity::OwnValue {
        base: None,
        value: points(130),
    };
    region.values.insert((someone, id(AGILITY)), stored);

    assert_eq!(read(&catalog, &region, someone, AGILITY), "130");
    region.end_effects(GameTime::START);
    region.effects.clear();
    assert_eq!(read(&catalog, &region, someone, AGILITY), "100");
}

#[test]
fn says_when_a_narrowed_limit_changes_what_is_read() {
    let mut rows = rows();
    rows.effects[0].modifiers = vec![Modifier::AddMax {
        property: id(AGILITY),
        amount: points(-95),
    }];
    let catalog = Catalog::new(rows).expect("a sound catalogue");
    let (_, region, someone) = world(&[VAMPIRE]);

    let found = region.resolve(&catalog, someone, id(AGILITY));

    assert!(found.expect("a known property").limited);
}

// Someone in a house of a city, with an effect of one reach on the city.
fn city(reach: Reach) -> (Catalog, Region, [Id<Entity>; 3]) {
    let mut rows = rows();
    let vampire = rows.effects.iter_mut().find(|row| row.id == id(VAMPIRE));
    vampire.expect("in the rows").reach = reach;
    let catalog = Catalog::new(rows).expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let [city, house, someone] = [(); 3].map(|()| {
        region
            .create(&catalog, None, id(HUMAN), GameTime::START)
            .expect("a known profile")
    });
    region
        .add_effect(&catalog, city, id(VAMPIRE), GameTime::START)
        .expect("a known effect");
    region.set_location(house, Some(city)).expect("a place");
    (catalog, region, [city, house, someone])
}

#[test]
fn reaches_those_in_a_place_at_any_depth_and_not_the_place() {
    let (catalog, mut region, [town, house, someone]) = city(Reach::Present);
    region.set_location(someone, Some(house)).expect("a place");

    assert_eq!(read(&catalog, &region, someone, AGILITY), "17.6");
    assert_eq!(read(&catalog, &region, house, AGILITY), "17.6");
    assert_eq!(read(&catalog, &region, town, AGILITY), "12");
    let on_town = region.effects(&catalog, town).expect("known");
    assert_eq!(on_town[0].status, EffectStatus::Elsewhere);

    region.set_location(someone, None).expect("may leave");
    assert_eq!(read(&catalog, &region, someone, AGILITY), "12");
}

#[test]
fn reaches_those_who_live_in_a_place_wherever_they_are() {
    let (catalog, mut region, [town, house, someone]) = city(Reach::Residents);
    region.set_location(someone, Some(house)).expect("a place");
    assert_eq!(read(&catalog, &region, someone, AGILITY), "12");

    region.set_location(someone, None).expect("may leave");
    region.set_home(someone, Some(house)).expect("a home");
    assert_eq!(read(&catalog, &region, someone, AGILITY), "17.6");
    let on_them = region.effects(&catalog, someone).expect("known");
    assert_eq!(on_them[0].sources, [EffectSource::From(town)]);
}

#[test]
fn keeps_an_effect_for_itself_unless_it_says_otherwise() {
    let (catalog, mut region, [town, _, someone]) = city(Reach::Itself);
    region.set_location(someone, Some(town)).expect("a place");

    assert_eq!(read(&catalog, &region, town, AGILITY), "17.6");
    assert_eq!(read(&catalog, &region, someone, AGILITY), "12");
}

#[test]
fn takes_what_reaches_it_from_above_and_not_its_own_copy_for_others() {
    let (catalog, mut region, [town, _, someone]) = city(Reach::Present);
    region.set_location(someone, Some(town)).expect("a place");
    region.profiles.remove(&(someone, id(VAMPIRE_KIND)));
    region
        .add_effect(&catalog, someone, id(VAMPIRE), GameTime::START)
        .expect("a known effect");

    let on_them = region.effects(&catalog, someone).expect("known");
    assert_eq!(on_them[0].sources, [EffectSource::From(town)]);
    region.set_location(someone, None).expect("may leave");
    let on_them = region.effects(&catalog, someone).expect("known");
    assert_eq!(on_them[0].status, EffectStatus::Elsewhere);
}

#[test]
fn picks_among_those_reached_by_the_tags_of_the_effect() {
    let mut rows = rows();
    let holy = rows.effects.iter_mut().find(|row| row.id == id(HOLY));
    holy.expect("in the rows").reach = Reach::Present;
    let catalog = Catalog::new(rows).expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let [town, someone] = [HUMAN, HUMAN].map(|profile| {
        region
            .create(&catalog, None, id(profile), GameTime::START)
            .expect("a known profile")
    });
    region
        .add_effect(&catalog, town, id(HOLY), GameTime::START)
        .expect("a known effect");
    region.set_location(someone, Some(town)).expect("a place");

    // A human is alive, and the effect needs the dead too.
    let on_them = region.effects(&catalog, someone).expect("known");
    assert_eq!(on_them[0].status, EffectStatus::TagsMissing);
}

#[test]
fn does_not_make_one_a_resident_of_where_their_group_stands() {
    let (catalog, mut region, [town, _, someone]) = city(Reach::Residents);
    let crew = region
        .create(&catalog, None, id(HUMAN), GameTime::START)
        .expect("a known profile");
    region.make_group(crew, 10).expect("some members");
    region.set_location(crew, Some(town)).expect("a place");
    region.set_home(someone, Some(crew)).expect("a home");

    assert_eq!(read(&catalog, &region, someone, AGILITY), "12");
}

#[test]
fn keeps_to_a_part_of_a_group_what_only_that_part_has() {
    let (catalog, mut region, [town, _, someone]) = city(Reach::Present);
    region.make_group(town, 10).expect("some members");
    let put = region.effects.get_mut(&(town, id(VAMPIRE)));
    put.expect("put on it").packets = vec![Packet {
        members: 1,
        since: GameTime::START,
        until: None,
        of: None,
        parts: Default::default(),
    }];
    region.set_location(someone, Some(town)).expect("a place");

    assert_eq!(read(&catalog, &region, someone, AGILITY), "12");
}
