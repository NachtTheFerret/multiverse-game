use super::*;
use crate::id::RegionId;

fn id(counter: u64) -> Id<Entity> {
    Id::new(RegionId::default(), counter)
}

fn orbit(radius: u64, period: u64, phase: u16) -> Orbit {
    Orbit {
        centre_id: id(1),
        radius,
        period,
        phase,
    }
}

fn at(orbit: Orbit, seconds: u64) -> (i64, i64) {
    let position = offset(&orbit, GameTime::from_seconds(seconds));
    (position.x, position.y)
}

#[test]
fn goes_around_in_one_period_through_its_four_quarters() {
    let turning = orbit(1_000_000, 400, 0);

    assert_eq!(
        [0, 100, 200, 300, 400].map(|second| at(turning, second)),
        [
            (1_000_000, 0),
            (0, 1_000_000),
            (-1_000_000, 0),
            (0, -1_000_000),
            (1_000_000, 0),
        ]
    );
}

#[test]
fn starts_from_its_phase_and_stays_there_without_a_period() {
    let still = orbit(1_000_000, 0, 16_384);

    assert_eq!(
        [0, 12_345].map(|second| at(still, second)),
        [(0, 1_000_000), (0, 1_000_000)]
    );
}

// Halfway between two steps of the table: the value read is halfway between theirs.
#[test]
fn reads_halfway_between_two_steps_of_the_table() {
    // One second is one 2^32th of a turn: halfway through the 513th step.
    let second = 512 * (1 << 20) + (1 << 19);

    assert_eq!(
        at(orbit(1_000_000_000, 1 << 32, 0), second),
        (706_564_021, 707_648_708)
    );
}

// An eighth of a turn: both sides are radius ÷ √2, to the metre in a million kilometres.
#[test]
fn reads_an_eighth_of_a_turn_closely() {
    let (x, y) = at(orbit(1_000_000_000, 8, 0), 1);

    assert!((x - 707_106_781).abs() < 100, "{x}");
    assert_eq!(x, y);
}

fn born_at(region: &mut Region) -> Id<Entity> {
    let id = id(region.entities.len() as u64 + 1);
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

#[test]
fn refuses_to_count_a_position_from_itself() {
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let (planet, moon) = (born_at(&mut region), born_at(&mut region));
    let around = |centre_id| Orbit {
        centre_id,
        ..orbit(10, 4, 0)
    };
    region
        .set_orbit(moon, Some(around(planet)))
        .expect("a moon");

    let back = region.set_orbit(planet, Some(around(moon)));
    let inside = region.set_location(planet, Some(moon));

    // With its own orbit a ship may be said to be at its moon: leaving the orbit would then
    // count its position from itself.
    let ship = born_at(&mut region);
    let far = born_at(&mut region);
    region
        .set_orbit(ship, Some(around(planet)))
        .expect("in orbit");
    region
        .set_orbit(far, Some(around(ship)))
        .expect("a moon of the ship");
    region
        .set_location(ship, Some(far))
        .expect("it has an orbit");
    let left = region.set_orbit(ship, None);

    assert_eq!(left, Err(EntityError::InsideItself(ship)));
    assert_eq!(
        (back, inside),
        (
            Err(EntityError::InsideItself(planet)),
            Err(EntityError::InsideItself(planet))
        )
    );
}
