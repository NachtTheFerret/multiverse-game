use crate::region::{Part, Way};
use crate::world::Hazard;
use std::collections::BTreeSet;

use super::*;
use crate::catalog::Rows;
use crate::catalog::records::{
    Carrier, Effect, ProfileType, Property, PropertyKind, Tag, TagMode, Visibility,
};
use crate::id::RegionId;
use crate::region::entity::{OwnValue, TagChange};
use crate::time::GameTime;
use crate::value::Value;

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

fn profile(number: u64, name: &str, kind: u64, parent: Option<u64>) -> Profile {
    Profile {
        id: id(number),
        name: name.to_owned(),
        type_id: id(kind),
        family_id: None,
        parent_id: parent.map(id),
        values: Default::default(),
        tags: Vec::new(),
        effects: Default::default(),
        trigger_id: None,
        aims: false,
        kept: false,
        rooms: Vec::new(),
    }
}

// A person with one property, a child profile, an effect and a tag.
fn rows() -> Rows {
    let kind = |number: u64, name: &str, properties: BTreeSet<_>| ProfileType {
        id: id(number),
        name: name.to_owned(),
        properties,
    };
    Rows {
        properties: vec![Property {
            id: id(1),
            name: "calm".to_owned(),
            kind: PropertyKind::Number,
            carried_by: Carrier::Mind,
            default_min: Value::ZERO,
            default_max: Value::from_points(100).expect("small"),
            default_speed: Value::ZERO,
            reference: Value::from_points(10).expect("small"),
            pacing: Default::default(),
            splits_groups: false,
        }],
        types: vec![
            kind(1, "person", BTreeSet::from([id(1)])),
            kind(2, "thing", BTreeSet::new()),
        ],
        profiles: vec![
            profile(1, "person", 1, None),
            profile(2, "monk", 1, Some(1)),
            profile(3, "thing", 2, None),
        ],
        effects: vec![Effect {
            id: id(1),
            name: "charm".to_owned(),
            exclusive_family: None,
            strength: 1,
            duration: None,
            tag_mode: TagMode::All,
            tags: Default::default(),
            modifiers: Vec::new(),
            actions: Vec::new(),
            reach: Default::default(),
        }],
        tags: vec![Tag {
            id: id(1),
            name: "alive".to_owned(),
        }],
        ..Rows::default()
    }
}

fn catalog(rows: Rows) -> Catalog {
    Catalog::new(rows).expect("sound")
}

// Ann is a monk with a value of her own, a charm and a tag.
fn region(catalog: &Catalog) -> Region {
    let now = GameTime::START;
    let mut region = Region::new(RegionId::default(), now);
    let ann = region
        .create(catalog, Some("ann".to_owned()), id(2), now)
        .expect("a known profile");
    region.add_effect(catalog, ann, id(1), now).expect("known");
    region
        .set_tag(catalog, ann, id(1), TagChange::Adds, Visibility::Visible)
        .expect("known");
    let value = Value::from_points(12).expect("small");
    region.values.insert(
        (ann, id(1)),
        OwnValue {
            base: Some(value),
            value,
        },
    );
    region
}

#[test]
fn accepts_settings_that_keep_all_it_uses() {
    let before = catalog(rows());

    assert!(region(&before).unfit(&before, &before).is_empty());
}

#[test]
fn names_each_thing_still_used_that_would_be_gone() {
    let before = catalog(rows());
    let mut fewer = rows();
    fewer.profiles.retain(|row| row.name != "monk");
    fewer.effects.clear();
    fewer.tags.clear();

    let problems = region(&before).unfit(&before, &catalog(fewer));

    assert_eq!(
        problems,
        [
            "effect charm is still on ann",
            "profile monk is still used by ann",
            "tag alive is still on ann",
        ]
    );
}

#[test]
fn refuses_a_carried_profile_that_changes_its_type() {
    let before = catalog(rows());
    let mut other = rows();
    other.profiles[1] = profile(2, "monk", 2, Some(3));

    let problems = region(&before).unfit(&before, &catalog(other));

    assert_eq!(
        problems,
        [
            "profile monk changes its type while ann uses it",
            "property calm still has a value on ann",
        ]
    );
}

#[test]
fn refuses_to_take_away_a_property_that_has_a_value() {
    let before = catalog(rows());
    let mut bare = rows();
    bare.types[0].properties.clear();

    let problems = region(&before).unfit(&before, &catalog(bare));

    assert_eq!(problems, ["property calm still has a value on ann"]);
}

// A value outlives the profile that brought its property: it holds nothing back.
#[test]
fn ignores_a_value_whose_property_was_already_gone() {
    let mut bare = rows();
    bare.types[0].properties.clear();
    let before = catalog(bare);
    let region = region(&catalog(rows()));

    assert!(region.unfit(&before, &before).is_empty());
}

#[test]
fn keeps_an_act_that_is_only_counted_now() {
    let before = catalog(rows());
    let mut region = region(&before);
    region.totals.insert((None, id(2), 1), 3);
    let mut fewer = rows();
    fewer.profiles.retain(|row| row.name != "monk");

    let problems = region.unfit(&before, &catalog(fewer));

    assert!(
        problems.contains(&"profile monk is still used by what was done long ago".to_owned()),
        "{problems:?}"
    );
}

#[test]
fn refuses_to_take_away_a_property_that_parts_are_spread_on() {
    let before = catalog(rows());
    let mut region = region(&before);
    region.values.clear();
    let ann = region.entities().next().expect("ann").id;
    region.make_group(ann, 10).expect("some members");
    let part = Part {
        count: 10,
        value: Value::ZERO,
    };
    region.parts.insert((ann, id(1), 1), part);
    let mut bare = rows();
    bare.types[0].properties.clear();

    let problems = region.unfit(&before, &catalog(bare));

    assert_eq!(problems, ["property calm still has a value on ann"]);
}

#[test]
fn refuses_to_take_away_the_effect_a_way_still_risks() {
    let before = catalog(rows());
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let [one, other] = ["ann", "shed"].map(|name| {
        region
            .create(&before, Some(name.to_owned()), id(3), GameTime::START)
            .expect("a known profile")
    });
    let way = Way {
        hazard: Some(Hazard {
            chance: 5,
            effect_id: id(1),
        }),
        ..Way::default()
    };
    region.set_way(one, other, Some(way)).expect("two places");
    let mut fewer = rows();
    fewer.effects.clear();

    let problems = region.unfit(&before, &catalog(fewer));

    assert_eq!(problems, ["effect charm is still risked from ann"]);
}

#[test]
fn refuses_a_way_that_would_let_no_one_in() {
    let before = catalog(rows());
    let mut region = region(&before);
    let ann = *region.entities.keys().next().expect("born");
    let other = region
        .create(&before, None, id(3), GameTime::START)
        .expect("a known profile");

    for (at_once, every) in [(0, 60), (1, 0), (1, u64::MAX)] {
        let way = Way {
            flow: Some(crate::world::Flow { at_once, every }),
            ..Way::default()
        };
        let set = region.set_way(ann, other, Some(way));
        assert_eq!(set, Err(crate::region::EntityError::NoWay(other)));
    }
}
