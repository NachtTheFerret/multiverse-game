use super::*;
use crate::catalog::records::{Carrier, Gesture, ProfileTag, PropertyRule, Visibility};
use crate::id::RegionId;

fn id<T>(counter: u64) -> Id<T> {
    Id::new(RegionId::default(), counter)
}

fn points(points: i64) -> Value {
    Value::from_points(points).expect("a small number of points")
}

fn bar(counter: u64, name: &str) -> Property {
    Property {
        id: id(counter),
        name: name.to_owned(),
        kind: PropertyKind::Bar,
        carried_by: Carrier::Mind,
        default_min: points(-100),
        default_max: points(100),
        default_speed: points(4),
        reference: points(10),
    }
}

fn profile(counter: u64, name: &str, parent: Option<u64>) -> Profile {
    Profile {
        id: id(counter),
        name: name.to_owned(),
        type_id: id(1),
        family_id: None,
        parent_id: parent.map(id),
        values: BTreeMap::new(),
        tags: Vec::new(),
    }
}

fn rows() -> Rows {
    Rows {
        properties: vec![bar(1, "piety")],
        types: vec![ProfileType {
            id: id(1),
            name: "character".to_owned(),
        }],
        profiles: vec![profile(1, "root", None), profile(2, "elf", Some(1))],
        ..Rows::default()
    }
}

fn rule(base: Option<i64>, min: Option<i64>, max: Option<i64>) -> PropertyRule {
    PropertyRule {
        base: base.map(points),
        min: min.map(points),
        max: max.map(points),
        speed: None,
    }
}

fn reason_of(rows: Rows) -> &'static str {
    match Catalog::new(rows) {
        Err(CatalogError::Bounds { reason, .. }) => reason,
        other => panic!("expected a refusal about limits, got {other:?}"),
    }
}

#[test]
fn takes_each_limit_from_the_nearest_profile_that_sets_it() {
    let mut rows = rows();
    rows.profiles[0]
        .values
        .insert(id(1), rule(None, Some(-50), Some(50)));
    rows.profiles[1]
        .values
        .insert(id(1), rule(None, None, Some(20)));

    let catalog = Catalog::new(rows).expect("limits that hold");

    let piety = catalog.property(id(1)).expect("piety");
    let limits = catalog.limits(id(2), piety);
    assert_eq!(
        (limits.min, limits.max, limits.speed),
        (points(-50), points(20), points(4))
    );
}

#[test]
fn refuses_a_parent_loop() {
    let mut rows = rows();
    rows.profiles.push(profile(3, "a", Some(4)));
    rows.profiles.push(profile(4, "b", Some(3)));

    assert_eq!(
        Catalog::new(rows),
        Err(CatalogError::ParentLoop("a".to_owned()))
    );
}

#[test]
fn refuses_an_unknown_identifier() {
    let mut rows = rows();
    rows.profiles[1].tags.push(ProfileTag {
        tag_id: id(9),
        gesture: Gesture::Gives,
        visibility: Visibility::Visible,
    });

    let refused = Catalog::new(rows);

    assert_eq!(
        refused,
        Err(CatalogError::Unknown {
            name: "elf".to_owned(),
            table: "tag"
        })
    );
}

#[test]
fn refuses_a_name_used_twice() {
    let mut rows = rows();
    rows.properties.push(bar(2, "piety"));

    assert_eq!(
        Catalog::new(rows),
        Err(CatalogError::Twice {
            table: "property",
            name: "piety".to_owned()
        })
    );
}

#[test]
fn refuses_a_second_root_for_a_type() {
    let mut rows = rows();
    rows.profiles.push(profile(3, "stray", None));

    assert_eq!(
        Catalog::new(rows),
        Err(CatalogError::Roots {
            name: "character".to_owned(),
            roots: 2
        })
    );
}

#[test]
fn refuses_a_parent_of_another_type() {
    let mut rows = rows();
    rows.types.push(ProfileType {
        id: id(2),
        name: "place".to_owned(),
    });
    let mut town = profile(3, "town", Some(1));
    town.type_id = id(2);
    rows.profiles.push(town);

    assert_eq!(
        Catalog::new(rows),
        Err(CatalogError::OtherType("town".to_owned()))
    );
}

#[test]
fn refuses_a_minimum_above_the_maximum() {
    let mut rows = rows();
    // Each profile is fine alone: the child's minimum passes the parent's maximum.
    rows.profiles[0]
        .values
        .insert(id(1), rule(None, None, Some(10)));
    rows.profiles[1]
        .values
        .insert(id(1), rule(None, Some(11), None));

    assert_eq!(reason_of(rows), "the minimum is above the maximum");
}

#[test]
fn accepts_a_starting_value_on_its_limit() {
    let mut rows = rows();
    rows.profiles[1]
        .values
        .insert(id(1), rule(Some(100), None, None));

    assert!(Catalog::new(rows).is_ok());
}

#[test]
fn refuses_a_starting_value_outside_its_limits() {
    let mut rows = rows();
    rows.profiles[1]
        .values
        .insert(id(1), rule(Some(101), None, None));

    assert_eq!(reason_of(rows), "the starting value is outside its limits");
}

#[test]
fn refuses_a_bar_wider_than_a_bar() {
    let mut rows = rows();
    rows.properties[0].default_max = points(101);

    assert_eq!(reason_of(rows), "a bar stays between -100 and 100");
}
