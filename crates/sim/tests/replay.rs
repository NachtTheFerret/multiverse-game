//! The same seed gives the same world, stopped on the way or not.

use sim::photo;
use sim::time::{GameTime, SECONDS_PER_DAY, SECONDS_PER_YEAR};
use sim::world::World;

const END: GameTime = GameTime::from_seconds(SECONDS_PER_YEAR);

fn straight(seed: u64) -> World {
    let mut world = World::new(seed);
    world.run_until(END);
    world
}

#[test]
fn two_runs_of_the_same_seed_give_the_same_world() {
    assert_eq!(
        photo::fingerprint(&straight(42)),
        photo::fingerprint(&straight(42))
    );
}

#[test]
fn two_seeds_give_two_worlds() {
    assert_ne!(
        photo::fingerprint(&straight(42)),
        photo::fingerprint(&straight(43))
    );
}

#[test]
fn a_world_stopped_and_reloaded_many_times_ends_the_same() {
    let mut world = World::new(42);
    let mut date = GameTime::START;
    // Irregular stops, several of them between two events of a same day.
    while date < END {
        date = date.after(5 * SECONDS_PER_DAY + 1234).min(END);
        world.run_until(date);
        world = photo::load(&photo::take(&world)).unwrap();
    }

    assert_eq!(
        photo::fingerprint(&world),
        photo::fingerprint(&straight(42))
    );
}
