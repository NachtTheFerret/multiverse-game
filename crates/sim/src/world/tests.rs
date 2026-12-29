use super::*;

fn day(number: u64) -> GameTime {
    GameTime::from_seconds(number * SECONDS_PER_DAY)
}

#[test]
fn starts_at_the_birth_of_the_world_with_nothing_applied() {
    let world = World::new(1);
    assert_eq!(world.now(), GameTime::START);
    assert_eq!(world.events_applied(), 0);
}

#[test]
fn sets_the_clock_on_the_requested_date() {
    let mut world = World::new(1);
    world.run_until(day(10));

    assert_eq!(world.now(), day(10));
    assert!(world.events_applied() >= u64::from(PULSES) * 10);
}

#[test]
fn lets_one_day_go_by_and_beats_every_region() {
    let catalog = Catalog::default();
    let mut world = World::new(1);
    world.region_mut(RegionId::default());
    world.run_until(day(3));

    world.pass_day(&catalog).expect("an empty world");

    assert_eq!(world.now(), day(4));
}

#[test]
fn never_goes_back_in_time() {
    let mut world = World::new(1);
    world.run_until(day(10));
    let applied = world.events_applied();

    world.run_until(day(2));

    assert_eq!(world.now(), day(10));
    assert_eq!(world.events_applied(), applied);
}
