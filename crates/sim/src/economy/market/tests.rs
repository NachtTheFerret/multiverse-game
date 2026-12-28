use super::super::setup::EconomySetup;
use super::super::{FirmId, Property};
use super::*;
use crate::matter::ShipId;
use crate::matter::crew::Machine;
use crate::matter::setup::{
    Deposit, Extractor, Factory, PlaceSetup, Recipe, Setup, ShipSetup, good,
};
use crate::matter::ship::State;
use crate::matter::trip::Point;
use crate::matter::upkeep::Upkeep;
use crate::people::PersonId;
use crate::people::profile::{NeedId, NeedKind, Satisfaction, Source, SourceId};
use crate::people::setup::{Home, Population};
use crate::time::SECONDS_PER_DAY;
use crate::world::World;

const PLANET: PlaceId = PlaceId::new(0);
const MOON: PlaceId = PlaceId::new(1);
const WATER: usize = 0;
const FOOD: usize = 1;

fn day(number: u64) -> GameTime {
    GameTime::from_seconds(number * SECONDS_PER_DAY)
}

// A well on the planet gives `per_day` water.
fn setup(per_day: u64) -> Setup {
    let place = |name: &str, x| PlaceSetup {
        name: name.into(),
        system: "home".into(),
        at: Point { x, y: 0 },
    };
    Setup {
        goods: vec!["water".into(), "food".into()],
        places: vec![place("planet", 0), place("moon", 240)],
        deposits: vec![Deposit {
            place: PLANET,
            good: good(WATER),
            left: Quantity::new(1_000_000),
        }],
        extractors: vec![Extractor {
            deposit: 0,
            per_cycle: Quantity::new(per_day),
            cycle: SECONDS_PER_DAY,
        }],
        ..Setup::default()
    }
}

// Ten inhabitants who only drink, on the planet.
fn population() -> Population {
    living_on(PLANET)
}

fn living_on(place: PlaceId) -> Population {
    Population {
        inhabitants: 10,
        needs: vec![NeedKind {
            name: "water".into(),
            by: Satisfaction::Take(good(WATER)),
            every: 20 * 3_600,
        }],
        sources: vec![Source {
            name: "body".into(),
            gives: vec![NeedId::new(0)],
            ..Source::default()
        }],
        everyone: vec![SourceId::new(0)],
        of_places: Vec::new(),
        homes: vec![Home {
            place,
            at: Point::default(),
            beds: 10,
        }],
        workplaces: Vec::new(),
    }
}

fn economy(water: u64, per_inhabitant: u64) -> EconomySetup {
    EconomySetup {
        per_inhabitant: Amount::new(per_inhabitant),
        per_firm: Amount::new(1_000),
        treasury: Amount::new(0),
        wage: Amount::new(1),
        minimum_wage: Amount::new(0),
        untaxed: Amount::new(0),
        tax_percent: 0,
        upkeep: None,
        prices: vec![Amount::new(water), Amount::new(100)],
    }
}

fn world(setup: Setup, economy: EconomySetup, days: u64) -> World {
    let mut world = World::with_economy(3, setup, population(), economy).unwrap();
    world.run_until(day(days));
    world.matter().check().unwrap();
    world
}

fn price(world: &World, firm: usize) -> u64 {
    let economy = world.economy().expect("born with one");
    economy.firms()[firm].price().units()
}

fn cash(world: &World, firm: usize) -> u64 {
    let economy = world.economy().expect("born with one");
    economy.cash(world.matter(), FirmId::new(firm)).units()
}

fn purses(world: &World) -> u64 {
    let economy = world.economy().expect("born with one");
    let people = (0..10).map(PersonId::new);
    people
        .map(|person| economy.purse(world.matter(), person).units())
        .sum()
}

#[test]
fn inhabitants_pay_for_what_they_drink() {
    let world = world(setup(100), economy(10, 1_000), 20);
    assert!(world.matter().consumed(good(WATER)).units() > 100);
    assert!(cash(&world, 0) > 1_000);
    assert_eq!(purses(&world) + cash(&world, 0), 11_000);
}

#[test]
fn what_is_paid_on_average_is_remembered_with_its_date() {
    let world = world(setup(100), economy(10, 1_000), 2);
    let paid = world.economy().unwrap().last_price(PLANET, good(WATER));
    let paid = paid.expect("water was sold");
    assert!(paid.amount.units() > 0);
    assert_eq!(paid.date, GameTime::from_seconds(SECONDS_PER_DAY + 3_600));
}

#[test]
fn a_price_rises_when_there_is_not_enough() {
    let world = world(setup(4), economy(20, 100_000), 30);
    assert!(price(&world, 0) > 40, "{}", price(&world, 0));
}

#[test]
fn a_price_falls_when_much_stays_unsold() {
    let world = world(setup(500), economy(100, 100_000), 30);
    assert!(price(&world, 0) < 50, "{}", price(&world, 0));
}

#[test]
fn who_has_no_money_goes_without() {
    let world = world(setup(100), economy(10, 0), 20);
    // Only what each held at birth.
    assert_eq!(world.matter().consumed(good(WATER)), Quantity::new(30));
}

#[test]
fn a_machine_stops_once_two_days_of_output_stay_unsold() {
    let world = world(setup(100), economy(10, 0), 20);
    assert_eq!(world.matter().extracted(good(WATER)), Quantity::new(200));
}

#[test]
fn a_factory_buys_its_inputs_to_work() {
    let mut setup = setup(1_000);
    setup.recipes = vec![Recipe {
        inputs: vec![(good(WATER), Quantity::new(2))],
        output: (good(FOOD), Quantity::new(1)),
        duration: 3_600,
    }];
    setup.factories = vec![Factory {
        place: PLANET,
        recipe: 0,
    }];
    let world = world(setup, economy(1, 0), 5);
    assert!(world.matter().produced(good(FOOD)).units() > 0);
    assert!(cash(&world, 1) < 1_000);
    // Whatever the companies no longer hold, their owners took.
    assert_eq!(cash(&world, 0) + cash(&world, 1) + purses(&world), 2_000);
}

// The ship buys water on the planet and sells it on the moon.
fn with_a_ship() -> Setup {
    let mut setup = setup(100);
    setup.ships = vec![ShipSetup {
        name: "mule".into(),
        load_at: PLANET,
        unload_at: MOON,
        good: good(WATER),
        capacity: Quantity::new(20),
        speed: 10,
        fuel: good(WATER),
        range: 240,
    }];
    setup
}

// The thirsty live on the moon, where there is no water.
fn carried(setup: Setup, days: u64) -> World {
    let economy = economy(5, 500);
    let mut world = World::with_economy(3, setup, living_on(MOON), economy).unwrap();
    world.run_until(day(days));
    world.matter().check().unwrap();
    world
}

#[test]
fn a_ship_buys_its_cargo_and_carries_it_where_it_is_missed() {
    let world = carried(with_a_ship(), 30);
    let firm = &world.economy().unwrap().firms()[1];
    assert_eq!(firm.property(), Property::Ship(ShipId::new(0)));
    let water = (MOON, good(WATER));
    assert!(
        world
            .economy()
            .unwrap()
            .last_price(water.0, water.1)
            .is_some()
    );
    assert!(cash(&world, 0) > 1_000);
}

#[test]
fn a_ship_that_earns_nothing_by_leaving_stays() {
    // At birth water costs the same everywhere.
    let world = world(with_a_ship(), economy(5, 0), 1);
    let ship = &world.matter().ships()[0];
    assert!(matches!(ship.state(), State::Docked(PLANET)));
}

#[test]
fn a_closed_company_sells_what_is_left_for_its_owner() {
    let mut world = World::with_economy(3, setup(100), population(), economy(10, 1_000)).unwrap();
    world.run_until(day(1));
    let economy = world.economy().unwrap();
    let owner = economy.firms()[0].owner().expect("someone owns it");
    let before = economy.purse(world.matter(), owner).units();
    world.remove_machine(Machine::Extractor(0)).unwrap();
    world.run_until(day(2));

    let economy = world.economy().unwrap();
    // Their company's money, and the water the others bought, less their own.
    assert!(economy.purse(world.matter(), owner).units() > before + 1_000);
    assert_eq!(economy.cash(world.matter(), FirmId::new(0)), Amount::new(0));
    world.matter().check().unwrap();
}

#[test]
fn a_ship_that_burns_its_cargo_good_keeps_leaving() {
    for per_day in [12, 20, 100] {
        let mut setup = with_a_ship();
        setup.extractors[0].per_cycle = Quantity::new(per_day);
        let world = carried(setup, 60);
        let drunk = world.matter().consumed(good(WATER)).units();
        // More than two full holds reached the thirsty.
        assert!(drunk >= 70, "{per_day}: {drunk}");
    }
}

#[test]
fn who_leaves_takes_no_money_of_a_closed_company_and_leaves_no_pantry() {
    let mut world = World::with_economy(3, setup(100), population(), economy(10, 1_000)).unwrap();
    world.run_until(day(2));
    let economy = world.economy().unwrap();
    let owner = economy.firms()[0].owner().expect("someone owns it");
    world.remove_machine(Machine::Extractor(0)).unwrap();
    world.remove_inhabitant(owner).unwrap();
    world.run_until(day(20));

    let economy = world.economy().unwrap();
    assert_eq!(economy.purse(world.matter(), owner), Amount::new(0));
    world.matter().check().unwrap();
}

// What a company of `setup` at birth asks to buy of `good`, once `change` is done to the world.
fn wanted(setup: Setup, good: GoodId, change: impl Fn(&mut Economy, &mut Matter)) -> Vec<u64> {
    let money = EconomySetup {
        upkeep: Some(Upkeep {
            part: crate::matter::setup::good(FOOD),
            machine_days: 5,
            ship_trips: 1,
        }),
        ..economy(5, 0)
    };
    let world = World::with_economy(3, setup, population(), money).unwrap();
    let mut economy = world.economy().unwrap().clone();
    let mut matter = world.matter().clone();
    change(&mut economy, &mut matter);
    let mut stalls = Stalls::new();
    economy.company_buyers(&matter, &mut stalls);
    let stall = stalls.remove(&(PLANET, good));
    let buyers = stall.map(|stall| stall.buyers).unwrap_or_default();
    buyers.iter().map(|buyer| buyer.wants).collect()
}

#[test]
fn a_worn_ship_bids_for_a_part() {
    let part = good(FOOD);
    // Born with its spares, it wants nothing.
    assert!(wanted(with_a_ship(), part, |_, _| {}).is_empty());

    let worn = wanted(with_a_ship(), part, |_, matter| {
        let ship = ShipId::new(0);
        let hold = matter.hold(ship);
        matter.unload(ship, PLANET);
        matter.count_trip(ship);
        assert_eq!(matter.held(hold, part), 0);
    });
    // The planet's well has spares; only the ship lacks one.
    assert_eq!(worn, [1]);
}
