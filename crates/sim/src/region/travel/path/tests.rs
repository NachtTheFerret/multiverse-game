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
            rock: 0,
            crush_id: None,
            damage: 0,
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

    let crossing = region.crossing(&met, &piece, false).expect("a known moon");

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
        rock: 0,
        crush_id: None,
        damage: 0,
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

    let met = region
        .met(&catalog, ship, false, (1, false), GameTime::START)
        .expect("zones read");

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
            rock: 0,
            crush_id: None,
            damage: 0,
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

    let path = region.path(&[met], ends, 3_600, GameTime::START, None);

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
    let touched = [100_000, 1_000_000, 2_000_000].map(|x| met.may_touch(&at(x), 1));

    assert_eq!(touched, [false, true, false]);
    // A piece longer than many of its turns may cut across the ring.
    assert!(met.may_touch(&at(100_000), u64::MAX));
}

#[test]
fn finds_the_same_way_with_what_is_far_left_out() {
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let [star, planet, moon, rock] = [(); 4].map(|()| born(&mut region));
    let around = |centre_id, radius, period| {
        Some(Orbit {
            centre_id,
            radius,
            period,
            phase: 0,
        })
    };
    // A still rock off the middle, a planet and its moon that turn.
    for (body, orbit) in [
        (rock, around(star, 3_000_000, 0)),
        (planet, around(star, 1_000_000, 100_000)),
        (moon, around(planet, 100_000, 1_000)),
    ] {
        region.set_orbit(body, orbit).expect("in orbit");
    }
    let met = [(planet, 50_000), (moon, 20_000), (rock, 100_000)]
        .map(|(body, radius)| region.wall(body, radius).expect("a wall"));
    let all = met.map(|met| Met { span: None, ..met });
    for x in [-3_000_000, -900_000, 0, 500_000, 1_100_000, 3_000_000] {
        for y in [-1_000_000, 0, 200_000, 1_200_000] {
            let ends = [Position { x, y }, Position { x: -y, y: x / 2 }];
            let way = |met: &[Met]| {
                let found = region.path(met, ends, 3_600_000, GameTime::START, None);
                found.expect("known bodies").map(|path| path.seconds)
            };

            assert_eq!(way(&met), way(&all), "{ends:?}");
        }
    }
}

#[test]
fn charges_a_narrow_slowing_zone_across_a_captain_s_way_for_little_more_than_itself() {
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let cloud = born(&mut region);
    let zone = Zone {
        inner: 0,
        outer: 1_000_000,
        pace: 5,
        danger: 0,
        effect_id: None,
        eased_by: None,
        rock: 0,
        crush_id: None,
        damage: 0,
        starts: GameTime::START,
        lasts: None,
        every: None,
    };
    let met = [Met {
        centre: cloud,
        zone,
        pace: 5,
        blocks: false,
        fixed: Some(Position { x: 0, y: 0 }),
        span: None,
    }];
    let captain = Captain {
        seed: 1,
        margin: 30,
        bulge: 0,
        skew: 0,
        side: 0,
        rounds: 900,
    };
    let ends = [
        Position {
            x: -128_000_000,
            y: 0,
        },
        Position {
            x: 128_000_000,
            y: 0,
        },
    ];
    // In metres an hour: a metre a second.
    let speed = 3_600;

    let path = region
        .path(&met, ends, speed, GameTime::START, Some(captain))
        .expect("read")
        .expect("a way");

    // 254 000 km at full pace and 2 000 at a twentieth of it, and a piece over at each end.
    let exact = 254_000_000 + 2_000_000 * 20;
    assert!(path.seconds >= exact, "{}", path.seconds);
    assert!(
        path.seconds <= exact + 2 * 1_000_000 * 20,
        "{}",
        path.seconds
    );
}
