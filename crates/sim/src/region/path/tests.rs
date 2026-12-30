use super::*;
use crate::id::RegionId;
use crate::region::Orbit;

fn born(region: &mut Region) -> Id<Entity> {
    let id = Id::new(RegionId::default(), region.entities.len() as u64 + 1);
    let entity = Entity {
        id,
        name: None,
        birth_profile_id: Id::new(RegionId::default(), 1),
        born_at: GameTime::START,
        ended_at: None,
        lives_in_id: None,
        located_in_id: None,
    };
    region.entities.insert(id, entity);
    id
}

// A moon turning every 100 seconds comes over a ship waiting a quarter of a turn away, between
// two of four looks spread over a turn and a half.
#[test]
fn looks_often_enough_to_see_a_moon_that_turns_fast() {
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let (star, moon) = (born(&mut region), born(&mut region));
    let orbit = Orbit {
        centre_id: star,
        radius: 1_000,
        period: 100,
        phase: 0,
    };
    region.set_orbit(moon, Some(orbit)).expect("in orbit");
    let met = Met {
        centre: moon,
        zone: Zone {
            inner: 0,
            outer: 100,
            pace: 0,
            danger: 0,
            effect_id: None,
            eased_by: None,
            starts: GameTime::START,
            lasts: None,
            every: None,
        },
        pace: 0,
        blocks: true,
        fixed: None,
        span: None,
    };
    let waiting = Position { x: 0, y: 1_000 };
    let piece = Piece {
        ends: [waiting, waiting],
        dates: [GameTime::START, GameTime::from_seconds(150)],
    };

    let crossing = region.crossing(&met, &piece).expect("a known moon");

    assert!(crossing.is_some());
}

#[test]
fn leaves_out_a_zone_that_neither_stops_nor_slows() {
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let (star, ship) = (born(&mut region), born(&mut region));
    let harmless = Zone {
        inner: 0,
        outer: 100,
        pace: 100,
        danger: 0,
        effect_id: None,
        eased_by: None,
        starts: GameTime::START,
        lasts: None,
        every: None,
    };
    let slowing = Zone {
        pace: 50,
        ..harmless
    };
    region
        .set_zones(star, vec![harmless, slowing])
        .expect("a star");
    let catalog = Catalog::new(crate::catalog::Rows::default()).expect("an empty catalogue");

    let met = region.met(&catalog, ship, false).expect("zones read");

    assert_eq!(met.len(), 1);
    assert_eq!(met[0].fixed, Some(Position::default()));
}

#[test]
fn a_ship_caught_in_a_still_zone_does_not_leave_through_its_middle() {
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let star = born(&mut region);
    let met = Met {
        centre: star,
        zone: Zone {
            inner: 0,
            outer: 1_000,
            pace: 0,
            danger: 0,
            effect_id: None,
            eased_by: None,
            starts: GameTime::START,
            lasts: None,
            every: None,
        },
        pace: 0,
        blocks: true,
        fixed: Some(Position::default()),
        span: None,
    };
    let ends = [Position { x: -900, y: 0 }, Position { x: 1_000_000, y: 0 }];

    let path = region.path(&[met], ends, 3_600, GameTime::START);

    let path = path.expect("a known star").expect("a way round");
    let straight = distance(ends[0], ends[1]);
    assert!(path.seconds > straight, "it goes out another way");
}

#[test]
fn leaves_out_only_what_can_never_come_over_the_way() {
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let (star, planet) = (born(&mut region), born(&mut region));
    let orbit = Orbit {
        centre_id: star,
        radius: 1_000_000,
        period: 1_000_000,
        phase: 0,
    };
    region.set_orbit(planet, Some(orbit)).expect("in orbit");
    let met = region.wall(planet, 1_000).expect("a wall");
    let at = |x| [Position { x, y: 0 }; 3];

    // Inside its ring, across it, and past it.
    let touched = [100_000, 1_000_000, 2_000_000].map(|x| met.may_touch(at(x), 1));

    assert_eq!(touched, [false, true, false]);
    // A piece longer than many of its turns may cut across the ring.
    assert!(met.may_touch(at(100_000), u64::MAX));
}
