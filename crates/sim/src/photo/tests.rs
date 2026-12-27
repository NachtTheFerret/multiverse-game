use super::*;
use crate::time::GameTime;

fn lived_world() -> World {
    let mut world = World::new(5);
    world.run_until(GameTime::from_seconds(1_000_000));
    world
}

#[test]
fn loads_the_world_it_was_taken_from() {
    let world = lived_world();
    let loaded = load(&take(&world)).unwrap();

    assert_eq!(fingerprint(&loaded), fingerprint(&world));
    assert_eq!(take(&loaded), take(&world));
}

#[test]
fn refuses_bytes_that_are_not_a_photo() {
    assert!(matches!(load(b"hello"), Err(PhotoError::NotAPhoto)));
    assert!(matches!(load(b""), Err(PhotoError::NotAPhoto)));
}

#[test]
fn refuses_a_photo_of_another_version() {
    let mut photo = take(&lived_world());
    photo[MARK.len()] += 1;

    assert!(matches!(
        load(&photo),
        Err(PhotoError::OtherVersion { found: 5 })
    ));
}

#[test]
fn refuses_a_photo_with_one_byte_changed() {
    let mut photo = take(&lived_world());
    *photo.last_mut().unwrap() ^= 1;

    assert!(matches!(load(&photo), Err(PhotoError::Damaged)));
}

#[test]
fn refuses_a_photo_cut_anywhere() {
    let photo = take(&lived_world());
    for length in 0..photo.len() {
        assert!(load(&photo[..length]).is_err(), "cut at {length}");
    }
}

#[test]
fn refuses_an_intact_body_that_is_not_a_world() {
    let mut photo = Vec::from(&MARK[..]);
    photo.extend_from_slice(&VERSION.to_le_bytes());
    photo.extend_from_slice(&Sha256::digest(b"\x01"));
    photo.push(1);

    assert!(matches!(load(&photo), Err(PhotoError::Unreadable(_))));
}

// Fails when the shape or the rules of the world change: then raise VERSION and this value.
#[test]
fn keeps_the_fingerprint_of_a_known_world_for_this_version() {
    assert_eq!(
        (VERSION, fingerprint(&lived_world()).as_str()),
        (
            4,
            "dd060e36a710cc21d1d6a65f8d9c03b8b95b290e16568d9c2ac53bf4b0c6b614"
        )
    );
}

// The same for a world with places, machines and a ship on its way.
#[test]
fn keeps_the_fingerprint_of_a_known_world_with_matter_for_this_version() {
    let mut world = World::with_matter(5, crate::matter::tests::setup()).unwrap();
    world.run_until(GameTime::from_seconds(260_000));

    assert_eq!(
        (VERSION, fingerprint(&world).as_str()),
        (
            4,
            "99c748d9189932fde1aff0a9cbeb85096f001c69840a5e8a84529720c708871f"
        )
    );
}
