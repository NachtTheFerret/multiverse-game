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

// An eighth of a turn: both sides are radius ÷ √2, to the metre in a million kilometres.
#[test]
fn reads_between_the_steps_of_the_table_closely() {
    let (x, y) = at(orbit(1_000_000_000, 8, 0), 1);

    assert!((x - 707_106_781).abs() < 100, "{x}");
    assert_eq!(x, y);
}

#[test]
fn refuses_to_count_a_position_from_itself() {
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let mut born = || {
        let entity = Entity {
            id: Id::new(RegionId::default(), 1),
            name: None,
            birth_profile_id: Id::new(RegionId::default(), 1),
            born_at: GameTime::START,
            ended_at: None,
            lives_in_id: None,
            located_in_id: None,
        };
        let id = id(region.entities.len() as u64 + 1);
        region.entities.insert(id, Entity { id, ..entity });
        id
    };
    let (planet, moon) = (born(), born());
    let around = |centre_id| Orbit {
        centre_id,
        ..orbit(10, 4, 0)
    };
    region
        .set_orbit(moon, Some(around(planet)))
        .expect("a moon");

    let back = region.set_orbit(planet, Some(around(moon)));
    let inside = region.set_location(planet, Some(moon));

    assert_eq!(
        (back, inside),
        (
            Err(EntityError::InsideItself(planet)),
            Err(EntityError::InsideItself(planet))
        )
    );
}
