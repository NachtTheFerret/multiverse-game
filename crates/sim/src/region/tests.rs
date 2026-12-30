use std::collections::BTreeMap;

use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{
    Carrier, Gesture, ProfileFamily, ProfileTag, ProfileType, PropertyKind, PropertyRule,
};

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

fn points(points: i64) -> Value {
    Value::from_points(points).expect("a small number of points")
}

const PIETY: u64 = 1;
const ALIVE: u64 = 1;
const UNDEAD: u64 = 2;
const ROOT: u64 = 1;
const ELF: u64 = 2;
const VAMPIRE: u64 = 3;
const TOWN: u64 = 4;
const NIGHT_LORD: u64 = 5;
const CURED: u64 = 6;
const HOUSE: u64 = 7;
const SOBER: u64 = 8;

fn profile(
    counter: u64,
    parent: Option<u64>,
    piety: Option<i64>,
    tags: &[(u64, Gesture)],
) -> Profile {
    let rule = PropertyRule {
        base: piety.map(points),
        ..PropertyRule::default()
    };
    Profile {
        rooms: Vec::new(),
        id: id(counter),
        name: format!("profile {counter}"),
        type_id: id(1),
        family_id: None,
        parent_id: parent.map(id),
        values: BTreeMap::from([(id(PIETY), rule)]),
        effects: Default::default(),
        trigger_id: None,
        aims: false,
        kept: false,
        tags: tags
            .iter()
            .map(|&(tag, gesture)| ProfileTag {
                tag_id: id(tag),
                gesture,
                visibility: Visibility::Visible,
            })
            .collect(),
    }
}

fn catalog(root_piety: Option<i64>) -> Catalog {
    let tag = |counter, name: &str| Tag {
        id: id(counter),
        name: name.to_owned(),
    };
    Catalog::new(Rows {
        properties: vec![Property {
            id: id(PIETY),
            name: "piety".to_owned(),
            kind: PropertyKind::Bar,
            carried_by: Carrier::Mind,
            default_min: points(-100),
            default_max: points(100),
            default_speed: points(4),
            reference: points(10),
            pacing: Default::default(),
            splits_groups: false,
        }],
        effects: vec![],
        links: vec![],
        triggers: Vec::new(),
        rules: None,
        tags: vec![tag(ALIVE, "alive"), tag(UNDEAD, "undead")],
        types: vec![
            ProfileType {
                id: id(1),
                name: "any".to_owned(),
                properties: [id(PIETY)].into(),
            },
            ProfileType {
                id: id(2),
                name: "building".to_owned(),
                properties: [].into(),
            },
        ],
        profiles: vec![
            profile(ROOT, None, root_piety, &[(ALIVE, Gesture::Gives)]),
            profile(ELF, Some(ROOT), None, &[]),
            profile(
                VAMPIRE,
                Some(ROOT),
                None,
                &[(UNDEAD, Gesture::Gives), (ALIVE, Gesture::Removes)],
            ),
            profile(TOWN, Some(ROOT), Some(40), &[]),
            profile(NIGHT_LORD, Some(VAMPIRE), None, &[]),
            profile(
                CURED,
                Some(ROOT),
                None,
                &[(ALIVE, Gesture::Gives), (UNDEAD, Gesture::Removes)],
            ),
            Profile {
                type_id: id(2),
                values: BTreeMap::new(),
                ..profile(HOUSE, None, None, &[])
            },
            Profile {
                values: BTreeMap::from([(
                    id(PIETY),
                    PropertyRule {
                        max: Some(points(30)),
                        ..PropertyRule::default()
                    },
                )]),
                ..profile(SOBER, Some(ROOT), None, &[])
            },
        ],
        ..Rows::default()
    })
    .expect("a sound catalogue")
}

fn region() -> Region {
    Region::new(RegionId::new(3).expect("a small region"), GameTime::START)
}

fn born(region: &mut Region, catalog: &Catalog, profile: u64) -> Id<Entity> {
    region
        .create(catalog, None, id(profile), GameTime::START)
        .expect("a known profile")
}

fn piety(region: &Region, catalog: &Catalog, entity: Id<Entity>) -> Resolution {
    region
        .resolve(catalog, entity, id(PIETY))
        .expect("a known entity")
}

#[test]
fn takes_the_value_of_the_home_of_its_home() {
    let (catalog, mut region) = (catalog(None), region());
    let town = born(&mut region, &catalog, TOWN);
    let district = born(&mut region, &catalog, ELF);
    let aria = born(&mut region, &catalog, ELF);
    region.set_home(district, Some(town)).expect("no loop");
    region.set_home(aria, Some(district)).expect("no loop");

    let found = piety(&region, &catalog, aria);

    assert_eq!(found.value, points(40));
    assert_eq!(found.steps.len(), 4, "own, birth, district, town");
}

#[test]
fn says_when_its_limits_lowered_what_the_source_said() {
    let (catalog, mut region) = (catalog(None), region());
    let town = born(&mut region, &catalog, TOWN);
    let aria = born(&mut region, &catalog, SOBER);
    region.set_home(aria, Some(town)).expect("no loop");

    let found = piety(&region, &catalog, aria);

    assert_eq!((found.value, found.limited), (points(30), true));
    assert!(!piety(&region, &catalog, town).limited);
}

#[test]
fn prefers_its_own_value_to_every_other_source() {
    let (catalog, mut region) = (catalog(None), region());
    let town = born(&mut region, &catalog, TOWN);
    let aria = born(&mut region, &catalog, TOWN);
    region.set_home(aria, Some(town)).expect("no loop");
    region
        .set_own_base(&catalog, aria, id(PIETY), points(-15))
        .expect("within limits");

    let found = piety(&region, &catalog, aria);

    assert_eq!(found.value, points(-15));
    assert_eq!(found.steps, [Step::Own(Some(points(-15)))]);
}

#[test]
fn falls_back_to_the_root_profile_then_to_zero() {
    let mut region = region();
    let with_default = catalog(Some(5));
    let aria = born(&mut region, &with_default, ELF);

    assert_eq!(piety(&region, &with_default, aria).value, points(5));
    assert_eq!(piety(&region, &catalog(None), aria).value, Value::ZERO);
}

#[test]
fn lets_an_added_profile_change_tags_and_not_values() {
    let (catalog, mut region) = (catalog(None), region());
    let aria = born(&mut region, &catalog, ELF);
    region
        .add_profile(&catalog, aria, id(VAMPIRE), GameTime::START)
        .expect("a known profile");

    let tags = region.tags(&catalog, aria).expect("a known entity");

    assert_eq!(tags.iter().map(|t| t.tag).collect::<Vec<_>>(), [id(UNDEAD)]);
    assert_eq!(piety(&region, &catalog, aria).value, Value::ZERO);
}

#[test]
fn lets_its_own_tags_win_over_its_profiles() {
    let (catalog, mut region) = (catalog(None), region());
    let aria = born(&mut region, &catalog, ELF);
    let mut write = |tag: u64, change| {
        region
            .set_tag(&catalog, aria, id(tag), change, Visibility::Hidden)
            .expect("a known tag");
    };
    write(ALIVE, TagChange::Removes);
    write(UNDEAD, TagChange::Adds);

    let tags = region.tags(&catalog, aria).expect("a known entity");

    assert_eq!(
        tags,
        [EffectiveTag {
            tag: id(UNDEAD),
            visibility: Visibility::Hidden,
            source: TagSource::Own
        }]
    );
}

#[test]
fn refuses_a_loop_of_homes() {
    let (catalog, mut region) = (catalog(None), region());
    let first = born(&mut region, &catalog, TOWN);
    let second = born(&mut region, &catalog, TOWN);
    region.set_home(second, Some(first)).expect("no loop");

    assert_eq!(
        region.set_home(first, Some(second)),
        Err(EntityError::InsideItself(first))
    );
    assert_eq!(
        region.set_location(first, Some(first)),
        Err(EntityError::InsideItself(first))
    );
    assert_eq!(region.entity(first).map(|e| e.lives_in_id), Ok(None));
}

#[test]
fn refuses_a_home_in_another_region() {
    let (catalog, mut region) = (catalog(None), region());
    let aria = born(&mut region, &catalog, ELF);
    let far = Id::new(RegionId::new(4).expect("a small region"), 1);

    assert_eq!(
        region.set_home(aria, Some(far)),
        Err(EntityError::UnknownEntity(far))
    );
}

#[test]
fn refuses_an_unknown_profile_and_uses_no_identifier() {
    let (catalog, mut region) = (catalog(None), region());

    let refused = region.create(&catalog, None, id(99), GameTime::START);

    assert_eq!(refused, Err(EntityError::UnknownProfile(id(99))));
    assert_eq!(born(&mut region, &catalog, ELF).counter(), 1);
}

#[test]
fn refuses_an_own_value_outside_the_limits() {
    let (catalog, mut region) = (catalog(None), region());
    let aria = born(&mut region, &catalog, ELF);

    let refused = region.set_own_base(&catalog, aria, id(PIETY), points(101));

    assert!(matches!(refused, Err(EntityError::OutOfLimits { .. })));
}

fn tag_names(region: &Region, catalog: &Catalog, entity: Id<Entity>) -> Vec<Id<Tag>> {
    let tags = region.tags(catalog, entity).expect("a known entity");
    tags.iter().map(|t| t.tag).collect()
}

fn gain(region: &mut Region, catalog: &Catalog, entity: Id<Entity>, profile: u64, at: u64) {
    region
        .add_profile(catalog, entity, id(profile), GameTime::from_seconds(at))
        .expect("a known profile");
}

#[test]
fn takes_the_tags_of_the_parents_of_an_added_profile() {
    let (catalog, mut region) = (catalog(None), region());
    let aria = born(&mut region, &catalog, ELF);

    gain(&mut region, &catalog, aria, NIGHT_LORD, 0);

    assert_eq!(tag_names(&region, &catalog, aria), [id(UNDEAD)]);
}

#[test]
fn gives_the_last_word_to_the_profile_gained_last() {
    let (catalog, mut region) = (catalog(None), region());
    let aria = born(&mut region, &catalog, ELF);

    gain(&mut region, &catalog, aria, VAMPIRE, 1);
    // Cured has a lower number than the night lord, but comes after it here.
    gain(&mut region, &catalog, aria, CURED, 2);

    assert_eq!(tag_names(&region, &catalog, aria), [id(ALIVE)]);
}

#[test]
fn has_no_value_for_a_property_its_type_does_not_have() {
    let (catalog, mut region) = (catalog(Some(5)), region());
    let house = born(&mut region, &catalog, HOUSE);

    let asked = region.resolve(&catalog, house, id(PIETY));
    let written = region.set_own_base(&catalog, house, id(PIETY), points(1));

    assert_eq!(asked, Err(EntityError::NotItsProperty(id(PIETY))));
    assert_eq!(written, Err(EntityError::NotItsProperty(id(PIETY))));
}

#[test]
fn goes_past_a_home_whose_type_does_not_have_the_property() {
    let (catalog, mut region) = (catalog(None), region());
    let town = born(&mut region, &catalog, TOWN);
    let house = born(&mut region, &catalog, HOUSE);
    let aria = born(&mut region, &catalog, ELF);
    region.set_home(house, Some(town)).expect("no loop");
    region.set_home(aria, Some(house)).expect("no loop");

    assert_eq!(piety(&region, &catalog, aria).value, points(40));
}

// Added profiles that give or take the piety, on the catalogue of the other tests.
fn saying(counter: u64, kind: u64, family: Option<u64>, rule: PropertyRule) -> Profile {
    Profile {
        type_id: id(kind),
        family_id: family.map(id),
        values: BTreeMap::from([(id(PIETY), rule)]),
        ..profile(counter, (kind == 1).then_some(ROOT), None, &[])
    }
}

const RELIC: u64 = 9;
const ATHEIST: u64 = 10;
const ZEALOT: u64 = 11;
const IDOL: u64 = 12;
const HEATHEN: u64 = 13;
const BANE: u64 = 14;

// A house has no piety; a relic or an idol gives it one. Atheist and zealot are of one family.
// A heathen is born without piety.
fn wider() -> Catalog {
    let relic = PropertyRule {
        has: Some(true),
        base: Some(points(70)),
        max: Some(points(80)),
        ..PropertyRule::default()
    };
    let atheist = PropertyRule {
        has: Some(false),
        ..PropertyRule::default()
    };
    let idol = PropertyRule {
        has: Some(true),
        base: Some(points(20)),
        ..PropertyRule::default()
    };
    let kind = |counter, name: &str, properties: &[u64]| ProfileType {
        id: id(counter),
        name: name.to_owned(),
        properties: properties.iter().map(|&p| id(p)).collect(),
    };
    Catalog::new(Rows {
        properties: catalog(None).properties().cloned().collect(),
        types: vec![
            kind(1, "any", &[PIETY]),
            kind(2, "building", &[]),
            kind(3, "curse", &[]),
        ],
        families: vec![ProfileFamily {
            id: id(1),
            type_id: id(1),
            name: "faith".to_owned(),
        }],
        profiles: vec![
            profile(ROOT, None, None, &[]),
            profile(ELF, Some(ROOT), Some(10), &[]),
            Profile {
                type_id: id(2),
                values: BTreeMap::new(),
                ..profile(HOUSE, None, None, &[])
            },
            saying(RELIC, 1, None, relic),
            saying(ATHEIST, 1, Some(1), atheist),
            saying(ZEALOT, 1, Some(1), PropertyRule::default()),
            saying(IDOL, 1, None, idol),
            saying(
                BANE,
                3,
                None,
                PropertyRule {
                    has: Some(true),
                    base: Some(points(5)),
                    ..PropertyRule::default()
                },
            ),
            saying(
                HEATHEN,
                1,
                None,
                PropertyRule {
                    has: Some(false),
                    ..PropertyRule::default()
                },
            ),
        ],
        ..Rows::default()
    })
    .expect("a sound catalogue")
}

#[test]
fn gains_a_property_with_its_value_and_limits_from_a_profile_of_another_type() {
    let (catalog, mut region) = (wider(), region());
    let house = born(&mut region, &catalog, HOUSE);

    gain(&mut region, &catalog, house, RELIC, 1);
    let found = piety(&region, &catalog, house);

    assert_eq!((found.value, found.limits.max), (points(70), points(80)));
    assert!(matches!(found.steps.last(), Some(Step::Brought(_))));
}

#[test]
fn loses_a_property_to_a_profile_and_gets_it_back_from_its_family() {
    let (catalog, mut region) = (wider(), region());
    let aria = born(&mut region, &catalog, ELF);

    gain(&mut region, &catalog, aria, ATHEIST, 1);
    let lost = region.resolve(&catalog, aria, id(PIETY));
    gain(&mut region, &catalog, aria, ZEALOT, 2);

    assert_eq!(lost, Err(EntityError::NotItsProperty(id(PIETY))));
    assert_eq!(piety(&region, &catalog, aria).value, points(10));
    let applying: Vec<_> = region.gained(aria).iter().map(|&(p, _)| p).collect();
    assert_eq!(applying, [id(ZEALOT)]);
}

#[test]
fn keeps_a_profile_of_another_family_beside_the_new_one() {
    let (catalog, mut region) = (wider(), region());
    let aria = born(&mut region, &catalog, ELF);

    gain(&mut region, &catalog, aria, RELIC, 1);
    gain(&mut region, &catalog, aria, ZEALOT, 2);

    assert_eq!(region.gained(aria).len(), 2);
}

#[test]
fn takes_the_value_of_the_last_profile_that_gave_the_property() {
    let (catalog, mut region) = (wider(), region());
    let house = born(&mut region, &catalog, HOUSE);

    // At the same moment, and the last one has the lower number.
    gain(&mut region, &catalog, house, IDOL, 1);
    gain(&mut region, &catalog, house, RELIC, 1);
    let first = piety(&region, &catalog, house).value;
    let other = born(&mut region, &catalog, HOUSE);
    gain(&mut region, &catalog, other, RELIC, 1);
    gain(&mut region, &catalog, other, IDOL, 1);

    assert_eq!(
        (first, piety(&region, &catalog, other).value),
        (points(70), points(20))
    );
}

#[test]
fn gives_the_last_word_between_profiles_of_two_families() {
    let (catalog, mut region) = (wider(), region());
    let aria = born(&mut region, &catalog, ELF);

    gain(&mut region, &catalog, aria, RELIC, 1);
    gain(&mut region, &catalog, aria, ATHEIST, 2);

    let lost = region.resolve(&catalog, aria, id(PIETY));
    assert_eq!(lost, Err(EntityError::NotItsProperty(id(PIETY))));
}

#[test]
fn has_no_property_that_its_birth_profile_takes_away() {
    let (catalog, mut region) = (wider(), region());
    let born_without = born(&mut region, &catalog, HEATHEN);

    let refused = region.resolve(&catalog, born_without, id(PIETY));

    assert_eq!(refused, Err(EntityError::NotItsProperty(id(PIETY))));
}

#[test]
fn reads_the_birth_of_a_home_that_lost_a_property_and_got_it_back() {
    let (catalog, mut region) = (wider(), region());
    let town = born(&mut region, &catalog, ELF);
    let aria = born(&mut region, &catalog, ROOT);
    region.set_home(aria, Some(town)).expect("a sound home");

    gain(&mut region, &catalog, town, ATHEIST, 1);
    gain(&mut region, &catalog, town, IDOL, 2);

    assert_eq!(piety(&region, &catalog, aria).value, points(10));
}

#[test]
fn applies_the_root_of_another_type_when_its_profile_is_put() {
    let (catalog, mut region) = (wider(), region());
    let house = born(&mut region, &catalog, HOUSE);

    gain(&mut region, &catalog, house, BANE, 1);

    assert_eq!(piety(&region, &catalog, house).value, points(5));
}

#[test]
fn counts_nothing_that_has_ended_in_what_a_traveller_carries() {
    let (catalog, mut region) = (catalog(None), region());
    let ship = born(&mut region, &catalog, ELF);
    let [living, gone] = [(); 2].map(|()| born(&mut region, &catalog, ELF));
    for aboard in [living, gone] {
        region.set_location(aboard, Some(ship)).expect("no loop");
    }
    region.entities.get_mut(&gone).expect("born").ended_at = Some(GameTime::START);

    assert_eq!(region.carried(ship), 1);
}

#[test]
fn takes_in_what_happened_aboard_what_lands() {
    let catalog = catalog(None);
    let far = RegionId::new(1).expect("a small region");
    let mut region = Region::new(far, GameTime::START);
    let gate = region
        .create(&catalog, None, id(ELF), GameTime::START)
        .expect("a known profile");
    let mut load = Region::new(RegionId::default(), GameTime::START);
    let traveller = load
        .create(&catalog, None, id(ELF), GameTime::START)
        .expect("a known profile");
    let fact = Fact {
        id: id(9),
        act_profile_id: id(ELF),
        actor_id: traveller,
        place_id: None,
        at: GameTime::START,
        cause_id: None,
        aim: None,
        members: None,
    };
    load.facts.insert(fact.id, fact);
    load.causes.insert((traveller, id(PIETY)), fact.id);
    load.totals.insert((None, id(ELF), 1), 3);
    region.totals.insert((None, id(ELF), 1), 2);

    region
        .put_in(&catalog, load, traveller, gate)
        .expect("a gate");

    assert_eq!(region.facts().copied().collect::<Vec<_>>(), [fact]);
    assert_eq!(region.causes.get(&(traveller, id(PIETY))), Some(&fact.id));
    assert_eq!(region.totals().map(|total| total.times).sum::<u64>(), 5);
}
