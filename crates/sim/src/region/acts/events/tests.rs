use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{Carrier, Effect, Modifier, Profile, ProfileType, Property};
use crate::id::RegionId;
use crate::region::entity::Fact;

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

fn trigger(chance: u16) -> Trigger {
    Trigger {
        id: id(1),
        name: "boil".to_owned(),
        conditions: Vec::new(),
        chance,
        cooldown: 0,
    }
}

// Which of 64 days draw, for a seed, an act and an actor.
fn drawn(seed: u64, act: u64, actor: u64) -> Vec<bool> {
    (0..64)
        .map(|day| {
            let now = GameTime::from_seconds(day * SECONDS_PER_DAY);
            draws(5_000, seed, id(act), id(actor), now)
        })
        .collect()
}

#[test]
fn draws_from_the_seed_the_act_the_actor_and_the_day() {
    let first = drawn(1, 1, 1);

    assert_eq!(first, drawn(1, 1, 1));
    assert!(first.contains(&true) && first.contains(&false));
    for other in [drawn(2, 1, 1), drawn(1, 2, 1), drawn(1, 1, 2)] {
        assert_ne!(first, other);
    }
}

// A lone actor and an act whose only condition is that it lacks a tag it never has.
fn waiting() -> (Catalog, Region) {
    lone_actor(&[2])
}

fn waiting_with_two_acts() -> (Catalog, Region) {
    lone_actor(&[2, 3])
}

fn lone_actor(acts: &[u64]) -> (Catalog, Region) {
    let tag = crate::catalog::records::Tag {
        id: id(1),
        name: "calm".to_owned(),
    };
    let profile = |counter, parent: Option<u64>, trigger_id| Profile {
        rooms: Vec::new(),
        aims: false,
        kept: false,
        id: id(counter),
        name: format!("profile {counter}"),
        type_id: id(1),
        family_id: None,
        parent_id: parent.map(id),
        values: Default::default(),
        tags: Vec::new(),
        effects: Default::default(),
        trigger_id,
    };
    let mut boil = trigger(10_000);
    boil.conditions.push(Condition {
        share: None,
        on: Target::Actor,
        test: Test::Lacks { tag: id(1) },
    });
    boil.cooldown = 7 * SECONDS_PER_DAY;
    let catalog = Catalog::new(Rows {
        tags: vec![tag],
        types: vec![ProfileType {
            id: id(1),
            name: "any".to_owned(),
            properties: Default::default(),
        }],
        profiles: std::iter::once(profile(1, None, None))
            .chain(acts.iter().map(|&act| profile(act, Some(1), Some(id(1)))))
            .collect(),
        triggers: vec![boil],
        ..Rows::default()
    })
    .expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    region
        .create(&catalog, None, id(1), GameTime::START)
        .expect("a known profile");
    (catalog, region)
}

// A day that only notes waits or facts must not be skipped by the spread save.
#[test]
fn leaves_the_region_to_save_after_noting_an_act_and_after_doing_it() {
    let (catalog, mut region) = waiting();

    region.mark_saved();
    region
        .watch(&catalog, GameTime::START, 1)
        .expect("a sound region");
    assert!(!region.is_saved());

    region.mark_saved();
    region
        .happen(&catalog, GameTime::START)
        .expect("a sound region");
    assert!(!region.is_saved());
}

#[test]
fn keeps_the_day_a_profile_ended_when_it_is_removed_again() {
    let (catalog, mut region) = waiting();
    let actor = region.entities().next().expect("one").id;
    region
        .add_profile_at(&catalog, actor, id(2), 100, GameTime::START)
        .expect("a known profile");
    let remove = Deed::RemoveProfile { profile: id(2) };
    let day = |day| GameTime::from_seconds(day * SECONDS_PER_DAY);

    for now in [day(1), day(2)] {
        region
            .deed(&catalog, id(9), actor, remove, now)
            .expect("a sound deed");
    }

    assert_eq!(region.profiles[&(actor, id(2))].until, Some(day(1)));
}

#[test]
fn does_what_happens_act_by_act_then_actor_by_actor() {
    let (catalog, mut region) = waiting_with_two_acts();
    region
        .create(&catalog, None, id(1), GameTime::START)
        .expect("a second actor");

    region
        .watch(&catalog, GameTime::START, 1)
        .expect("a sound region");

    let noted: Vec<_> = region
        .pending
        .iter()
        .map(|&(act, actor, ..)| (act, actor))
        .collect();
    let actors: Vec<_> = region.entities().map(|entity| entity.id).collect();
    let expected = [2, 3]
        .into_iter()
        .flat_map(|act| actors.iter().map(move |&actor| (id(act), actor)));
    assert_eq!(noted, expected.collect::<Vec<_>>());
}

#[test]
fn only_raises_the_degree_on_a_second_bite_and_keeps_the_first_biter() {
    let (catalog, mut region) = waiting();
    let actor = region.entities().next().expect("one").id;
    let bites = [(9, 40), (8, 20), (7, 70)];
    let mut seen = Vec::new();

    for (fact, degree) in bites {
        let biter = id(fact * 10);
        let by_the_biter = Fact {
            members: None,
            id: id(fact),
            act_profile_id: id(2),
            actor_id: biter,
            place_id: None,
            at: GameTime::START,
            cause_id: None,
            aim: None,
        };
        region.facts.insert(id(fact), by_the_biter);
        let deed = Deed::AddProfile {
            profile: id(2),
            degree,
        };
        region
            .deed(&catalog, id(fact), actor, deed, GameTime::START)
            .expect("a sound deed");
        let added = &region.profiles[&(actor, id(2))];
        seen.push((added.degree, added.origin_id));
    }

    let first = Some(id(90));
    assert_eq!(seen, [(40, first), (40, first), (70, first)]);

    // After a cure, the next bite starts over.
    let cure = Deed::RemoveProfile { profile: id(2) };
    let again = Deed::AddProfile {
        profile: id(2),
        degree: 10,
    };
    for deed in [cure, again] {
        region
            .deed(&catalog, id(8), actor, deed, GameTime::START)
            .expect("a sound deed");
    }
    let added = &region.profiles[&(actor, id(2))];
    assert_eq!((added.degree, added.origin_id), (10, Some(id(80))));
}

#[test]
fn names_nobody_for_a_profile_that_was_there_before_the_first_bite() {
    let (catalog, mut region) = waiting();
    let actor = region.entities().next().expect("one").id;
    region
        .add_profile_at(&catalog, actor, id(2), 100, GameTime::START)
        .expect("a known profile");
    let deed = Deed::AddProfile {
        profile: id(2),
        degree: 100,
    };

    region
        .deed(&catalog, id(9), actor, deed, GameTime::START)
        .expect("a sound deed");

    assert_eq!(region.profiles[&(actor, id(2))].origin_id, None);
}

#[test]
fn raises_a_risk_slowly_at_first_from_where_it_starts() {
    let points = |points| Value::from_points(points).expect("a small number");
    let climbing = |value, curve| risk(points(value), [points(50), points(100)], 5_000, curve);

    assert_eq!(
        [40, 50, 60, 70, 80, 100, 120].map(|value| climbing(value, 2)),
        [0, 0, 200, 800, 1_800, 5_000, 5_000]
    );
    assert_eq!([climbing(60, 1), climbing(60, 3)], [1_000, 40]);
}

#[test]
fn raises_a_risk_as_a_value_falls_when_it_ends_below_where_it_starts() {
    let points = |points| Value::from_points(points).expect("a small number");
    let falling = |value| risk(points(value), [points(0), points(-100)], 10_000, 1);

    assert_eq!([20, 0, -50, -100].map(falling), [0, 0, 5_000, 10_000]);
    assert_eq!(share(5_000, 5_000), 2_500);
}

// An act whose effect writes on its actor, then asks for what the actor does not have.
fn failing_halfway(lasting: Vec<Modifier>) -> (Catalog, Region) {
    let tag = |counter, name: &str| crate::catalog::records::Tag {
        id: id(counter),
        name: name.to_owned(),
    };
    let effect = |counter, modifiers, actions| Effect {
        id: id(counter),
        name: format!("effect {counter}"),
        exclusive_family: None,
        strength: 0,
        duration: None,
        tag_mode: Default::default(),
        tags: Default::default(),
        modifiers,
        actions,
        reach: Default::default(),
    };
    let does = |deed| Action {
        on: Target::Actor,
        with_tag: None,
        deed,
        wears: None,
    };
    let actions = vec![
        does(Deed::AddTag { tag: id(2) }),
        does(Deed::PutEffect { effect: id(2) }),
        does(Deed::AddProfile {
            profile: id(3),
            degree: 100,
        }),
        does(Deed::Change {
            property: id(1),
            amount: Value::from_thousandths(1_000),
            lasting: false,
        }),
    ];
    let profile = |counter, trigger_id: Option<Id<Trigger>>, effects: &[u64]| Profile {
        rooms: Vec::new(),
        aims: false,
        kept: false,
        id: id(counter),
        name: format!("profile {counter}"),
        type_id: id(1),
        family_id: None,
        parent_id: (counter != 1).then(|| id(1)),
        values: Default::default(),
        tags: Vec::new(),
        effects: effects.iter().map(|&one| id(one)).collect(),
        trigger_id,
    };
    let mut boil = trigger(10_000);
    boil.conditions.push(Condition {
        share: None,
        on: Target::Actor,
        test: Test::Lacks { tag: id(1) },
    });
    let catalog = Catalog::new(Rows {
        properties: vec![Property {
            id: id(1),
            name: "anger".to_owned(),
            kind: PropertyKind::Number,
            carried_by: Carrier::Mind,
            default_min: Value::ZERO,
            default_max: Value::from_thousandths(10_000),
            default_speed: Value::ZERO,
            reference: Value::from_thousandths(1_000),
            pacing: Default::default(),
            splits_groups: false,
        }],
        tags: vec![tag(1, "calm"), tag(2, "marked")],
        types: vec![ProfileType {
            id: id(1),
            name: "any".to_owned(),
            properties: Default::default(),
        }],
        effects: vec![
            effect(1, lasting, actions),
            effect(2, Vec::new(), Vec::new()),
        ],
        profiles: vec![
            profile(1, None, &[]),
            profile(2, Some(id(1)), &[1]),
            profile(3, None, &[]),
        ],
        triggers: vec![boil],
        ..Rows::default()
    })
    .expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    region
        .create(&catalog, None, id(1), GameTime::START)
        .expect("a known profile");
    (catalog, region)
}

#[test]
fn leaves_nothing_of_an_effect_that_fails_halfway() {
    check_nothing_is_left(Vec::new());
}

#[test]
fn takes_back_the_lasting_part_of_an_effect_that_fails_halfway() {
    check_nothing_is_left(vec![Modifier::Add {
        property: id(1),
        amount: Value::from_thousandths(1_000),
    }]);
}

fn check_nothing_is_left(lasting: Vec<Modifier>) {
    let (catalog, mut region) = failing_halfway(lasting);
    region
        .watch(&catalog, GameTime::START, 1)
        .expect("a sound region");
    let before = format!(
        "{:?}",
        (
            &region.tags,
            &region.effects,
            &region.profiles,
            &region.values,
            &region.causes
        )
    );

    region
        .happen(&catalog, GameTime::START)
        .expect("a sound region");

    let after = format!(
        "{:?}",
        (
            &region.tags,
            &region.effects,
            &region.profiles,
            &region.values,
            &region.causes
        )
    );
    assert_eq!(after, before);
    assert_eq!(region.facts.len(), 1);
}
