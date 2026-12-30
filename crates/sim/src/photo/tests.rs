use super::*;
use crate::catalog::records::{
    Carrier, Profile, ProfileType, Property, PropertyKind, Tag, Visibility,
};
use crate::catalog::{Catalog, Rows};
use crate::id::{Id, RegionId};
use crate::region::Region;
use crate::region::entity::TagChange;
use crate::time::GameTime;
use crate::value::Value;

fn lived_world() -> World {
    let mut world = World::new(5);
    world.run_until(GameTime::from_seconds(1_000_000));
    settle(&mut world);
    world
}

// A region with one row of each table, so that a change of shape shows in the fingerprint.
fn settle(world: &mut World) {
    let number = |counter| Id::new(RegionId::default(), counter);
    let catalog = Catalog::new(Rows {
        properties: vec![Property {
            id: Id::new(RegionId::default(), 1),
            name: "height".to_owned(),
            kind: PropertyKind::Number,
            carried_by: Carrier::Body,
            default_min: Value::ZERO,
            default_max: Value::from_thousandths(9_000),
            default_speed: Value::ZERO,
            reference: Value::from_thousandths(1_000),
            pacing: Default::default(),
            splits_groups: false,
        }],
        effects: vec![],
        links: vec![],
        triggers: Vec::new(),
        rules: None,
        tags: vec![Tag {
            id: Id::new(RegionId::default(), 1),
            name: "tall".to_owned(),
        }],
        types: vec![ProfileType {
            id: Id::new(RegionId::default(), 1),
            name: "any".to_owned(),
            properties: [Id::new(RegionId::default(), 1)].into(),
        }],
        profiles: vec![Profile {
            id: number(1),
            name: "any".to_owned(),
            type_id: Id::new(RegionId::default(), 1),
            family_id: None,
            parent_id: None,
            values: Default::default(),
            tags: Vec::new(),
            effects: Default::default(),
            trigger_id: None,
            aims: false,
            kept: false,
            rooms: Vec::new(),
        }],
        ..Rows::default()
    })
    .expect("a sound catalogue");
    let now = world.now();
    let region = world.region_mut(RegionId::default());
    let mut born = || {
        region
            .create(&catalog, Some("one".to_owned()), number(1), now)
            .expect("a known profile")
    };
    let (home, one) = (born(), born());
    region.set_home(one, Some(home)).expect("no loop");
    region
        .add_profile(&catalog, one, number(1), now)
        .expect("its own type");
    let tag = Id::new(RegionId::default(), 1);
    region
        .set_tag(&catalog, one, tag, TagChange::Adds, Visibility::Visible)
        .expect("a known tag");
    let property = Id::new(RegionId::default(), 1);
    region
        .set_own_base(&catalog, one, property, Value::from_thousandths(1_500))
        .expect("within limits");
}

fn spoiled(change: impl Fn(&mut Vec<u8>)) -> [Result<World, PhotoError>; 2] {
    let photos = take(&lived_world());
    let mut core = photos.clone();
    change(&mut core.core);
    let mut region = photos;
    change(region.regions.values_mut().next().unwrap());
    [load(&core), load(&region)]
}

#[test]
fn loads_the_world_it_was_taken_from() {
    let world = lived_world();
    let loaded = load(&take(&world)).unwrap();

    assert_eq!(fingerprint(&loaded), fingerprint(&world));
    assert_eq!(take(&loaded), take(&world));
    assert!(loaded.regions().all(Region::is_saved));
}

#[test]
fn counts_a_region_as_unsaved_until_it_is_marked() {
    let mut world = lived_world();
    assert!(!world.regions().any(Region::is_saved));

    world.mark_saved(1);

    assert!(world.regions().all(Region::is_saved));
}

#[test]
fn refuses_bytes_that_are_not_a_photo() {
    for length in [0, 5] {
        for refused in spoiled(|photo| *photo = b"hello"[..length].to_vec()) {
            assert!(matches!(refused, Err(PhotoError::NotAPhoto)));
        }
    }
}

#[test]
fn refuses_a_photo_of_another_version() {
    for refused in spoiled(|photo| photo[CORE_MARK.len()] += 1) {
        assert!(matches!(
            refused,
            Err(PhotoError::OtherVersion { found: 45 })
        ));
    }
}

#[test]
fn refuses_a_photo_with_one_byte_changed() {
    for refused in spoiled(|photo| *photo.last_mut().unwrap() ^= 1) {
        assert!(matches!(refused, Err(PhotoError::Damaged)));
    }
}

#[test]
fn refuses_a_photo_cut_anywhere() {
    let photos = take(&lived_world());
    let region = *photos.regions.keys().next().unwrap();
    for length in 0..photos.regions[&region].len() {
        let mut cut = photos.clone();
        cut.regions.get_mut(&region).unwrap().truncate(length);
        assert!(load(&cut).is_err(), "cut at {length}");
    }
}

#[test]
fn refuses_the_photo_of_one_region_given_as_another() {
    let mut photos = take(&lived_world());
    let region = photos.regions.pop_first().unwrap().1;
    photos.regions.insert(RegionId::new(5).unwrap(), region);

    assert!(matches!(load(&photos), Err(PhotoError::Damaged)));
}

#[test]
fn refuses_an_intact_body_that_is_not_a_world() {
    let mut photos = take(&lived_world());
    photos.core = seal(CORE_MARK, b"\x01");

    assert!(matches!(load(&photos), Err(PhotoError::Unreadable(_))));
}

// Fails when the shape or the rules of the world change: then raise VERSION and this value.
#[test]
fn keeps_the_fingerprint_of_a_known_world_for_this_version() {
    assert_eq!(
        (VERSION, fingerprint(&lived_world()).as_str()),
        (
            44,
            "b354ed4c6d9e268f2a55b40e5270fbfff8f91ab10edc8616565458b140157ddc"
        )
    );
}
