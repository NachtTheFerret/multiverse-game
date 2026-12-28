use super::*;
use crate::economy::SPARES;
use crate::matter::ShipId;
use crate::matter::setup::{Deposit, Extractor, PlaceSetup, Setup, ShipSetup};
use crate::matter::trip::Point;
use crate::matter::upkeep::Upkeep;
use crate::people::setup::{Home, Population};
use crate::time::{GameTime, SECONDS_PER_DAY};
use crate::world::World;
use crate::{economy::setup::EconomySetup, ledger::Amount};

const PLANET: PlaceId = PlaceId::new(0);
const FAR: PlaceId = PlaceId::new(1);
const WATER: GoodId = GoodId::new(0);

// A well on the planet, two ships, and a moon three days of news away.
fn world() -> World {
    let place = |name: &str, x| PlaceSetup {
        name: name.into(),
        system: "home".into(),
        at: Point { x, y: 0 },
    };
    let ship = |name: &str| ShipSetup {
        name: name.into(),
        load_at: PLANET,
        unload_at: FAR,
        good: WATER,
        capacity: Quantity::new(20),
        speed: 10,
        fuel: WATER,
        range: 3_000,
    };
    let setup = Setup {
        goods: vec!["water".into()],
        places: vec![place("planet", 0), place("moon", 3_000)],
        deposits: vec![Deposit {
            place: PLANET,
            good: WATER,
            left: Quantity::new(1_000),
        }],
        extractors: vec![Extractor {
            deposit: 0,
            per_cycle: Quantity::new(30),
            cycle: SECONDS_PER_DAY,
        }],
        ships: vec![ship("first"), ship("second")],
        ..Setup::default()
    };
    let population = Population {
        inhabitants: 1,
        needs: Vec::new(),
        sources: Vec::new(),
        everyone: Vec::new(),
        of_places: Vec::new(),
        homes: vec![Home {
            place: PLANET,
            at: Point::default(),
            beds: 1,
        }],
        workplaces: Vec::new(),
    };
    let money = EconomySetup {
        per_inhabitant: Amount::new(0),
        per_firm: Amount::new(1_000),
        treasury: Amount::new(0),
        wage: Amount::new(1),
        minimum_wage: Amount::new(0),
        untaxed: Amount::new(0),
        tax_percent: 0,
        upkeep: None,
        prices: vec![Amount::new(100)],
    };
    World::with_economy(3, setup, population, money).unwrap()
}

#[test]
fn a_far_price_is_known_only_once_the_news_has_travelled() {
    let world = world();
    let mut economy = world.economy().unwrap().clone();
    for price in [200, 300, 400] {
        let report = Report { price, stock: 0 };
        publish(&mut economy.news, BTreeMap::from([((FAR, WATER), report)]));
    }

    let seen = |from| economy.known(world.matter(), from, FAR, WATER).price;
    assert_eq!(seen(FAR), 400);
    // Three days on the way.
    assert_eq!(seen(PLANET), 100);
}

#[test]
fn keeps_only_the_news_of_the_last_days() {
    let mut news = News::new();
    for _ in 0..40 {
        publish(&mut news, BTreeMap::new());
    }

    assert_eq!(news.len(), NEWS_KEPT);
}

#[test]
fn a_ship_leaves_to_others_the_load_they_already_go_for() {
    let mut world = world();
    world.run_until(GameTime::from_seconds(SECONDS_PER_DAY));
    let mut economy = world.economy().unwrap().clone();
    // Twenty units wait on the planet, dear on the moon: a load for one ship.
    let cheap = Report {
        price: 1,
        stock: 20,
    };
    let dear = Report {
        price: 500,
        stock: 0,
    };
    let today = BTreeMap::from([((PLANET, WATER), cheap), ((FAR, WATER), dear)]);
    economy.news = News::from([today]);

    economy.steer(world.matter());

    let courses = economy.firms.iter().filter(|firm| firm.course.is_some());
    assert_eq!(courses.count(), 1);
}

// The first ship at birth, with a course and `water` in its hold.
fn loading(source: PlaceId, water: u64) -> (Economy, Matter) {
    let world = world();
    let mut economy = world.economy().unwrap().clone();
    let mut matter = world.matter().clone();
    let hold = matter.hold(ShipId::new(0));
    matter.endow(hold, WATER, Quantity::new(water));
    economy.firms[1].course = Some(Course {
        source,
        destination: FAR,
        good: WATER,
        limit: 400,
    });
    (economy, matter)
}

fn dispatch(economy: &mut Economy, matter: &mut Matter) {
    let mut plan = Plan::new(GameTime::from_seconds(0));
    economy.dispatch(matter, &mut plan);
}

#[test]
fn asks_for_its_cargo_at_least_what_it_paid() {
    // One unit of the hold is burnt on the way.
    let (mut economy, mut matter) = loading(PLANET, 21);
    economy.firms[1].spent = 100;

    dispatch(&mut economy, &mut matter);

    let ship = &economy.firms[1];
    assert_eq!(ship.floors.get(&(FAR, WATER)), Some(&5));
    assert!(ship.course.is_none());
}

#[test]
fn drops_a_course_it_has_no_fuel_to_start() {
    let (mut economy, mut matter) = loading(FAR, 0);

    dispatch(&mut economy, &mut matter);

    assert!(economy.firms[1].course.is_none());
}

#[test]
fn never_sells_its_spare_parts_as_cargo() {
    let (mut economy, mut matter) = loading(PLANET, 0);
    let part = GoodId::new(0);
    matter.wear_out(Upkeep {
        part,
        machine_days: 5,
        ship_trips: 5,
    });
    let hold = matter.hold(ShipId::new(0));
    // Its spares and the unit the way burns: nothing to sell.
    matter.endow(hold, part, Quantity::new(SPARES + 1));
    let course = economy.firms[1].course.expect("set above");

    assert_eq!(economy.cargo(&matter, ShipId::new(0), course), 0);
    dispatch(&mut economy, &mut matter);
    assert_eq!(matter.held(hold, part), SPARES + 1);
}

#[test]
fn chooses_no_source_it_has_no_fuel_to_reach() {
    let world = world();
    let mut economy = world.economy().unwrap().clone();
    // Twenty cheap units on the moon, where the ship, on the planet, has no fuel to go.
    let cheap = Report {
        price: 1,
        stock: 20,
    };
    let dear = Report {
        price: 500,
        stock: 0,
    };
    let today = BTreeMap::from([((FAR, WATER), cheap), ((PLANET, WATER), dear)]);
    economy.news = News::from(vec![today; NEWS_KEPT]);

    economy.steer(world.matter());

    assert!(economy.firms.iter().all(|firm| firm.course.is_none()));
}

#[test]
fn takes_a_small_trip_however_long_the_way() {
    let mut world = world();
    world.run_until(GameTime::from_seconds(SECONDS_PER_DAY));
    let mut economy = world.economy().unwrap().clone();
    // A few coins to earn over days of way: little for the time, but still a gain.
    let cheap = Report {
        price: 1,
        stock: 20,
    };
    let fair = Report { price: 3, stock: 0 };
    let today = BTreeMap::from([((PLANET, WATER), cheap), ((FAR, WATER), fair)]);
    economy.news = News::from([today]);

    economy.steer(world.matter());

    assert!(economy.firms.iter().any(|firm| firm.course.is_some()));
}
