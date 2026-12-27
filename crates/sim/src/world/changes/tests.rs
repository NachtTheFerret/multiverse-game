use super::*;
use crate::ledger::{GoodId, Quantity};
use crate::matter::setup::{Deposit, PlaceSetup, Recipe, Setup, good};
use crate::matter::ship::State;
use crate::people::profile::{NeedId, NeedKind, Satisfaction, Source, SourceId};
use crate::people::setup::{Home, Population};
use crate::people::sources::SourceError;
use crate::people::{Activity, Spot};
use crate::time::{GameTime, SECONDS_PER_DAY};

const PLANET: PlaceId = PlaceId::new(0);
const MOON: PlaceId = PlaceId::new(1);
const WELL: Machine = Machine::Extractor(0);
const HOUR: u64 = 3_600;

fn water() -> GoodId {
    good(0)
}

// A planet with a well of ten workers a shift, and an empty moon for ships to go to.
fn setup() -> Setup {
    let place = |name: &str, x| PlaceSetup {
        name: name.into(),
        system: "home".into(),
        at: Point { x, y: 0 },
    };
    Setup {
        goods: vec!["water".into(), "food".into()],
        places: vec![place("planet", 0), place("moon", 1_000)],
        deposits: (0..2)
            .map(|kind| Deposit {
                place: PLANET,
                good: good(kind),
                left: Quantity::new(100_000),
            })
            .collect(),
        extractors: vec![extractor(0)],
        recipes: vec![Recipe {
            inputs: vec![(good(0), Quantity::new(1))],
            output: (good(1), Quantity::new(1)),
            duration: 10 * HOUR,
        }],
        ..Setup::default()
    }
}

fn extractor(deposit: usize) -> Extractor {
    Extractor {
        deposit,
        per_cycle: Quantity::new(100),
        cycle: SECONDS_PER_DAY,
    }
}

fn born(inhabitants: u32) -> World {
    let population = Population {
        inhabitants,
        needs: vec![NeedKind {
            name: "water".into(),
            by: Satisfaction::Take(water()),
            every: 20 * HOUR,
        }],
        sources: vec![Source {
            name: "body".into(),
            gives: vec![NeedId::new(0)],
            ..Source::default()
        }],
        everyone: vec![SourceId::new(0)],
        of_places: Vec::new(),
        homes: vec![Home {
            place: PLANET,
            at: Point::default(),
            beds: 8,
        }],
        workplaces: vec![Workplace {
            machine: WELL,
            at: Point { x: 5_000, y: 0 },
            crew: 2,
        }],
    };
    World::with_inhabitants(1, setup(), population).unwrap()
}

fn hours(number: u64) -> GameTime {
    GameTime::from_seconds(number * HOUR)
}

fn workers(world: &World, workplace: usize) -> Vec<PersonId> {
    let people = world.people();
    people
        .ids()
        .filter(|&id| {
            let job = people.person(id).job();
            job.is_some_and(|job| job.workplace == workplace)
        })
        .collect()
}

fn ship() -> ShipSetup {
    ShipSetup {
        name: "carrier".into(),
        load_at: PLANET,
        unload_at: MOON,
        good: water(),
        capacity: Quantity::new(10),
        speed: 100,
        fuel: water(),
        range: 1_000,
    }
}

#[test]
fn whoever_leaves_frees_their_bed_and_post_and_is_never_reused() {
    let mut world = born(8);
    world.run_until(hours(1));
    let gone = workers(&world, 0)[0];
    assert_eq!(world.add_inhabitant(PLANET), Err(ChangeError::NoBed));

    world.remove_inhabitant(gone).unwrap();
    let newcomer = world.add_inhabitant(PLANET).unwrap();
    world.run_until(hours(100));

    assert_eq!(newcomer, PersonId::new(8));
    assert_eq!(world.people().ids().count(), 8);
    assert_eq!(world.people().person(gone).left(), Some(hours(1)));
    assert_eq!(world.people().person(gone).job(), None);
    assert!(world.people().person(newcomer).until() >= world.now());
    world.matter().check().unwrap();
}

#[test]
fn a_post_left_free_is_filled_within_a_day() {
    let mut world = born(8);
    let gone = workers(&world, 0)[0];
    world.remove_inhabitant(gone).unwrap();
    assert_eq!(workers(&world, 0).len(), 5);

    world.run_until(hours(24));

    assert_eq!(workers(&world, 0).len(), 6);
}

#[test]
fn a_worker_who_leaves_from_their_post_is_no_longer_counted() {
    let mut world = born(8);
    world.run_until(hours(4));
    assert_eq!(world.matter().present(WELL), 2);
    let working = workers(&world, 0)
        .into_iter()
        .find(|&id| world.people().person(id).activity() == Activity::Working)
        .unwrap();

    world.remove_inhabitant(working).unwrap();

    assert_eq!(world.matter().present(WELL), 1);
}

#[test]
fn a_machine_taken_away_closes_its_posts_and_sends_its_team_home() {
    let mut world = born(8);
    world.run_until(hours(4));

    world.remove_machine(WELL).unwrap();
    assert_eq!(world.matter().present(WELL), 0);
    assert!(workers(&world, 0).is_empty());
    world.run_until(hours(72));

    for id in world.people().ids() {
        let at = world.people().position(id, world.now());
        assert_eq!(at, Point::default());
    }
    assert_eq!(world.remove_machine(WELL), Err(ChangeError::UnknownMachine));
    world.matter().check().unwrap();
}

#[test]
fn a_batch_already_started_ends_after_its_factory_is_gone() {
    let mut world = born(8);
    world.run_until(hours(25));
    let factory = Factory {
        place: PLANET,
        recipe: 0,
    };
    let factory = world.add_factory(factory, None).unwrap();

    world.remove_machine(factory).unwrap();
    world.run_until(hours(100));

    assert_eq!(world.matter().produced(good(1)), Quantity::new(1));
    world.matter().check().unwrap();
}

#[test]
fn a_new_machine_with_a_team_runs_once_hired() {
    let mut world = born(8);
    let team = Team {
        at: Point::default(),
        crew: 1,
    };
    let farm = world.add_extractor(extractor(1), Some(team)).unwrap();
    assert!(workers(&world, 1).is_empty());

    world.run_until(hours(96));

    // Six of eight work at the well: the two others take a shift each.
    assert_eq!(workers(&world, 1).len(), 2);
    assert!(world.matter().extracted(good(1)).units() > 0);
    assert!(world.matter().has_machine(farm));
}

#[test]
fn a_ship_on_its_way_delivers_before_it_leaves() {
    let mut world = born(8);
    world.run_until(hours(25));
    let id = world.add_ship(ship()).unwrap();

    world.remove_ship(id).unwrap();
    assert_eq!(world.remove_ship(id), Err(ChangeError::UnknownShip));
    world.run_until(hours(100));

    let state = world.matter().ships()[id.index()].state();
    assert!(matches!(state, State::Gone { from: MOON, .. }));
    assert_eq!(world.matter().stock(MOON, water()), Quantity::new(10));
    world.matter().check().unwrap();
}

#[test]
fn refuses_what_does_not_fit_and_changes_nothing() {
    let mut world = born(1);
    world.run_until(hours(1));
    let before = crate::photo::fingerprint(&world);
    let nowhere = Team {
        at: Point { x: 10_001, y: 0 },
        crew: 1,
    };
    let mut lost = ship();
    lost.unload_at = PlaceId::new(9);

    assert!(world.add_extractor(extractor(1), Some(nowhere)).is_err());
    assert!(world.add_extractor(extractor(9), None).is_err());
    assert!(world.add_ship(lost).is_err());
    assert_eq!(
        world.add_inhabitant(PlaceId::new(9)),
        Err(ChangeError::UnknownPlace)
    );
    assert_eq!(world.add_inhabitant(MOON), Err(ChangeError::NoBed));
    assert_eq!(
        world.remove_inhabitant(PersonId::new(9)),
        Err(ChangeError::UnknownPerson)
    );
    assert_eq!(crate::photo::fingerprint(&world), before);
}

fn gone_from(world: &World, ship: ShipId) -> Option<PlaceId> {
    match world.matter().ships()[ship.index()].state() {
        State::Gone { from, .. } => Some(from),
        _ => None,
    }
}

#[test]
fn a_ship_waiting_at_a_quay_leaves_at_once_and_for_good() {
    let mut world = born(8);
    // Nothing to load yet: the well has not ended its first cycle.
    let id = world.add_ship(ship()).unwrap();

    world.remove_ship(id).unwrap();
    assert_eq!(gone_from(&world, id), Some(PLANET));
    assert_eq!(world.remove_ship(id), Err(ChangeError::UnknownShip));
    world.run_until(hours(100));

    assert_eq!(gone_from(&world, id), Some(PLANET));
    assert_eq!(world.matter().stock(MOON, water()), Quantity::new(0));
}

#[test]
fn an_extractor_taken_away_ends_its_cycle_and_digs_no_more() {
    let mut world = born(8);
    let farm = world.add_extractor(extractor(1), None).unwrap();

    world.remove_machine(farm).unwrap();
    world.run_until(hours(100));

    assert_eq!(world.matter().extracted(good(1)), Quantity::new(100));
}

#[test]
fn whoever_left_while_waiting_is_not_served() {
    let mut world = born(8);
    // No water before the first cycle of the well ends: everybody waits from hour 20.
    world.run_until(hours(23));
    // The second of them is in the queue at that hour.
    let gone = world.people().ids().nth(1).unwrap();
    world.remove_inhabitant(gone).unwrap();

    world.run_until(hours(25));

    assert_eq!(world.matter().consumed(water()), Quantity::new(7));
    let waited = world
        .people()
        .longest_without(gone, NeedId::new(0), world.now());
    assert_eq!(waited, 23 * HOUR);
    assert_eq!(
        world.set_source(gone, SourceId::new(0), true),
        Err(SourceError::UnknownPerson)
    );
}

#[test]
fn workers_of_a_closed_machine_go_home_before_their_new_post() {
    let mut world = born(8);
    // The first shift is on its way to the well, the others are at home.
    world.run_until(GameTime::from_seconds(HOUR / 2));
    let on_the_way = workers(&world, 0);
    // Taken away just before the day's hiring, while some are still far from home.
    world.run_until(hours(23));
    let team = Team {
        at: Point { x: -5_000, y: 0 },
        crew: 2,
    };
    world.remove_machine(WELL).unwrap();
    world.add_extractor(extractor(1), Some(team)).unwrap();

    for hour in 23..100 {
        world.run_until(hours(hour));
        assert_eq!(world.matter().present(WELL), 0);
        for &id in &on_the_way {
            let person = world.people().person(id);
            // Nobody sets out for the new post from anywhere but home.
            if let Activity::Travelling(trip) = person.activity()
                && trip.to == Spot::Work(1)
            {
                assert!(matches!(trip.from, Spot::Home(_)));
            }
        }
    }
    assert!(world.matter().extracted(good(1)).units() > 0);
}

#[test]
fn whoever_was_walking_to_a_machine_that_closed_never_clocks_in() {
    let mut world = born(8);
    world.run_until(GameTime::from_seconds(HOUR / 2));

    world.remove_machine(WELL).unwrap();
    world.run_until(hours(2));

    assert_eq!(world.matter().present(WELL), 0);
}

#[test]
fn whoever_is_hired_while_still_at_a_closed_machine_walks_home_from_it() {
    let mut world = born(8);
    world.run_until(hours(23));
    let there: Vec<PersonId> = workers(&world, 0)
        .into_iter()
        .filter(|&id| world.people().person(id).activity() == Activity::Working)
        .collect();
    let team = Team {
        at: Point { x: -5_000, y: 0 },
        crew: 2,
    };
    world.remove_machine(WELL).unwrap();
    world.add_extractor(extractor(1), Some(team)).unwrap();

    // The day's hiring comes before their shift ends.
    world.run_until(hours(24));

    assert!(!there.is_empty());
    assert!(
        there
            .iter()
            .any(|&id| world.people().person(id).job().is_some())
    );
    for id in there {
        let activity = world.people().person(id).activity();
        assert!(
            matches!(activity, Activity::Travelling(trip) if trip.from == Spot::Work(0)),
            "{activity:?}"
        );
    }
}

#[test]
fn a_cut_mine_takes_less_from_then_on() {
    let mut world = born(0);
    world.add_extractor(extractor(1), None).unwrap();
    world.run_until(GameTime::from_seconds(10 * SECONDS_PER_DAY));
    let before = world.matter().extracted(good(1)).units();

    world
        .change_yield(Machine::Extractor(1), Quantity::new(50))
        .unwrap();
    world.run_until(GameTime::from_seconds(20 * SECONDS_PER_DAY));

    assert_eq!(world.matter().extracted(good(1)).units(), before + 10 * 50);
}

#[test]
fn only_a_mine_that_is_there_changes_its_yield() {
    let mut world = born(0);
    let gone = world.change_yield(Machine::Extractor(9), Quantity::new(1));
    assert_eq!(gone, Err(ChangeError::UnknownMachine));
    let factory = world.change_yield(Machine::Factory(0), Quantity::new(1));
    assert_eq!(factory, Err(ChangeError::UnknownMachine));
}

#[test]
fn a_mine_keeps_its_yield_when_the_new_one_is_refused() {
    let mut world = born(0);
    for per_cycle in [0, u64::MAX] {
        let refused = world.change_yield(WELL, Quantity::new(per_cycle));
        assert!(
            matches!(refused, Err(ChangeError::Refused(_))),
            "{per_cycle}"
        );
    }
}
