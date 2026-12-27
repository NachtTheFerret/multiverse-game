use super::*;
use crate::matter::setup::{PlaceSetup, ShipSetup, good};
use crate::time::SECONDS_PER_DAY;
use crate::world::World;

const ORE: usize = 0;
const FUEL: usize = 1;
const METAL: usize = 2;
const BELT: PlaceId = PlaceId::new(0);
const PLANET: PlaceId = PlaceId::new(1);
const MULE: ShipId = ShipId::new(0);

fn units(number: u64) -> Quantity {
    Quantity::new(number)
}

fn day(number: u64) -> GameTime {
    GameTime::from_seconds(number * SECONDS_PER_DAY)
}

// Ore is dug on the belt and smelted on the planet, two days away. Fuel is dug on both.
pub(crate) fn setup() -> Setup {
    let place = |name: &str, x| PlaceSetup {
        name: name.into(),
        system: "home".into(),
        at: Point { x, y: 0 },
    };
    let deposit = |place, kind, left| Deposit {
        place,
        good: good(kind),
        left: units(left),
    };
    let extractor = |deposit, per_day| Extractor {
        deposit,
        per_cycle: units(per_day),
        cycle: SECONDS_PER_DAY,
    };
    Setup {
        goods: vec!["ore".into(), "fuel".into(), "metal".into()],
        places: vec![place("belt", 0), place("planet", 480)],
        deposits: vec![
            deposit(BELT, ORE, 25),
            deposit(BELT, FUEL, 1_000),
            deposit(PLANET, FUEL, 1_000),
        ],
        extractors: vec![extractor(0, 10), extractor(1, 5), extractor(2, 5)],
        recipes: vec![Recipe {
            inputs: vec![(good(ORE), units(2)), (good(FUEL), units(1))],
            output: (good(METAL), units(1)),
            duration: 3_600,
        }],
        factories: vec![Factory {
            place: PLANET,
            recipe: 0,
        }],
        ships: vec![ShipSetup {
            name: "mule".into(),
            load_at: BELT,
            unload_at: PLANET,
            good: good(ORE),
            capacity: units(20),
            speed: 10,
            fuel: good(FUEL),
            range: 100,
        }],
    }
}

fn world(setup: Setup, days: u64) -> World {
    let mut world = World::with_matter(1, setup).unwrap();
    world.run_until(day(days));
    world.matter().check().unwrap();
    world
}

fn state(world: &World) -> ship::State {
    world.matter().ships()[0].state()
}

#[test]
fn a_deposit_gives_what_it_holds_and_no_more() {
    let mut setup = setup();
    setup.ships.clear();
    setup.factories.clear();

    let world = world(setup, 10);

    assert_eq!(world.matter().stock(BELT, good(ORE)), units(25));
}

#[test]
fn a_ship_leaves_with_a_full_hold_and_burns_the_fuel_of_the_way() {
    // Ore reaches 20 at the end of the second day.
    let waiting = world(setup(), 1);
    assert_eq!(state(&waiting), ship::State::Docked(BELT));
    assert_eq!(waiting.matter().cargo(MULE, good(ORE)), units(0));

    let left = world(setup(), 2);
    assert_eq!(
        state(&left),
        ship::State::Travelling(trip::Trip {
            from: BELT,
            to: PLANET,
            departed: day(2),
            arrives: day(4),
        })
    );
    assert_eq!(left.matter().cargo(MULE, good(ORE)), units(20));
    // Ten units dug in two days, five burnt for 480 units of distance.
    assert_eq!(left.matter().stock(BELT, good(FUEL)), units(5));
}

#[test]
fn a_ship_on_its_way_has_a_position_at_any_date() {
    let world = world(setup(), 3);

    assert_eq!(
        world.matter().position(MULE, day(3)),
        Point { x: 240, y: 0 }
    );
}

#[test]
fn a_ship_without_fuel_stays_and_keeps_nothing_until_fuel_arrives() {
    let mut setup = setup();
    setup.extractors[1].cycle = 6 * SECONDS_PER_DAY;

    let stuck = world(setup.clone(), 5);
    assert_eq!(state(&stuck), ship::State::Docked(BELT));
    assert_eq!(stuck.matter().cargo(MULE, good(ORE)), units(0));
    assert_eq!(stuck.matter().stock(BELT, good(ORE)), units(25));

    let woken = world(setup, 6);
    assert!(matches!(state(&woken), ship::State::Travelling(_)));
}

#[test]
fn the_ore_of_the_belt_becomes_metal_on_the_planet() {
    let world = world(setup(), 10);

    // 20 units of ore carried, two for each unit of metal.
    assert_eq!(world.matter().produced(good(METAL)), units(10));
    assert_eq!(world.matter().stock(PLANET, good(METAL)), units(10));
    assert_eq!(world.matter().stock(PLANET, good(ORE)), units(0));
    // It went back empty and waits: the deposit cannot fill its hold again.
    assert_eq!(state(&world), ship::State::Docked(BELT));
}

#[test]
fn every_place_knows_its_system() {
    assert_eq!(world(setup(), 0).matter().system(PLANET), "home");
}

#[test]
fn a_factory_makes_one_batch_at_a_time() {
    let mut setup = setup();
    setup.recipes[0].duration = 100 * SECONDS_PER_DAY;

    // Ore is on the planet since day 4: a single batch has taken its share of it.
    let world = world(setup, 10);

    assert_eq!(world.matter().stock(PLANET, good(ORE)), units(18));
}

#[test]
fn a_check_finds_ore_taken_from_nowhere() {
    let mut matter = world(setup(), 3).matter().clone();
    matter.extracted[0] = units(1);

    assert_eq!(matter.check(), Err(MatterError::Deposits(good(ORE))));
}
