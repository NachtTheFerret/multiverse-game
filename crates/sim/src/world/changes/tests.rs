use super::*;
use crate::ledger::{GoodId, Quantity};
use crate::matter::setup::{Deposit, PlaceSetup, Recipe, Setup, good};
use crate::matter::ship::State;
use crate::people::Activity;
use crate::people::profile::{NeedId, NeedKind, Satisfaction, Source, SourceId};
use crate::people::setup::{Home, Population};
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
