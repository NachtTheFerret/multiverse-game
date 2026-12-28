use super::*;
use crate::economy::FirmId;
use crate::economy::setup::EconomySetup;
use crate::matter::PlaceId;
use crate::matter::setup::{
    Deposit, Extractor, Factory, PlaceSetup, Recipe, Setup, ShipSetup, good,
};
use crate::matter::trip::Point;
use crate::matter::upkeep::Upkeep;
use crate::people::setup::{Home, Population, Workplace};
use crate::time::{GameTime, SECONDS_PER_DAY};
use crate::world::World;

const WELL: Machine = Machine::Extractor(0);

// A well with a team of one, no post held, and its company left with nothing.
fn idle(left: u64, savings: u64, price: u64) -> (Economy, Matter, People) {
    idle_in(well(left), WELL, savings, price)
}

fn well(left: u64) -> Setup {
    Setup {
        goods: vec!["water".into()],
        places: vec![PlaceSetup {
            name: "planet".into(),
            system: "home".into(),
            at: Point::default(),
        }],
        deposits: vec![Deposit {
            place: PlaceId::new(0),
            good: good(0),
            left: Quantity::new(left),
        }],
        extractors: vec![Extractor {
            deposit: 0,
            per_cycle: Quantity::new(10),
            cycle: SECONDS_PER_DAY,
        }],
        ..Setup::default()
    }
}

fn idle_in(setup: Setup, machine: Machine, savings: u64, price: u64) -> (Economy, Matter, People) {
    let population = Population {
        inhabitants: 2,
        needs: Vec::new(),
        sources: Vec::new(),
        everyone: Vec::new(),
        of_places: Vec::new(),
        homes: vec![Home {
            place: PlaceId::new(0),
            at: Point::default(),
            beds: 2,
        }],
        workplaces: vec![Workplace {
            machine,
            at: Point::default(),
            crew: 1,
        }],
    };
    let money = EconomySetup {
        per_inhabitant: Amount::new(savings),
        per_firm: Amount::new(100),
        treasury: Amount::new(0),
        wage: Amount::new(10),
        minimum_wage: Amount::new(0),
        untaxed: Amount::new(0),
        tax_percent: 0,
        upkeep: None,
        prices: vec![Amount::new(price); setup.goods.len()],
    };
    let world = World::with_economy(3, setup, population, money).unwrap();
    let mut economy = world.economy().unwrap().clone();
    let mut matter = world.matter().clone();
    let mut people = world.people().clone();
    for shift in 0..SHIFTS {
        people.dismiss(0, shift, &mut matter);
    }
    economy.firms[0].shifts = 0;
    let account = economy.firms[0].account;
    matter.transfer(&[Movement::Pay {
        from: account,
        to: economy.treasury,
        currency: CURRENCY,
        amount: Amount::new(100),
    }]);
    (economy, matter, people)
}

#[test]
fn closes_a_company_that_stays_unable_to_pay_a_team() {
    let (mut economy, mut matter, people) = idle(1_000, 0, 5);
    for _ in 1..GRACE {
        economy.fail(&mut matter, &people);
    }
    assert!(!economy.firms[0].is_closed());

    economy.fail(&mut matter, &people);

    assert!(economy.firms[0].is_closed());
    matter.check().unwrap();
}

#[test]
fn keeps_a_company_that_can_still_pay_a_team() {
    let (mut economy, mut matter, people) = idle(1_000, 0, 5);
    let account = economy.firms[0].account;
    matter.transfer(&[Movement::Pay {
        from: economy.treasury,
        to: account,
        currency: CURRENCY,
        amount: Amount::new(1),
    }]);
    for _ in 0..2 * GRACE {
        economy.fail(&mut matter, &people);
    }

    assert!(!economy.firms[0].is_closed());
}

#[test]
fn money_short_of_the_minimum_wage_does_not_keep_a_company_open() {
    let (mut economy, mut matter, people) = idle(1_000, 0, 5);
    economy.lowest_wage = 10;
    let account = economy.firms[0].account;
    matter.transfer(&[Movement::Pay {
        from: economy.treasury,
        to: account,
        currency: CURRENCY,
        amount: Amount::new(9),
    }]);
    for _ in 0..GRACE {
        economy.fail(&mut matter, &people);
    }

    assert!(economy.firms[0].is_closed());
}

#[test]
fn an_inhabitant_with_savings_takes_over_a_machine_that_would_pay() {
    let (mut economy, mut matter, people) = idle(1_000, 50, 100);
    economy.close(Property::Machine(WELL), &mut matter);

    economy.take_over(&mut matter, &people);

    let firm = &economy.firms[1];
    let owner = firm.owner.expect("someone took it");
    // Two days of one wage of ten.
    assert_eq!(economy.cash(&matter, FirmId::new(1)), Amount::new(20));
    assert!(economy.purse(&matter, owner).units() >= 30);
    assert_eq!((firm.shifts(), firm.wage()), (1, Amount::new(10)));
    matter.check().unwrap();
}

#[test]
fn takes_over_nothing_without_savings_profit_or_anything_to_dig() {
    for (left, savings, price) in [(1_000, 1, 100), (1_000, 50, 1), (0, 50, 100)] {
        let (mut economy, mut matter, people) = idle(left, savings, price);
        economy.close(Property::Machine(WELL), &mut matter);

        economy.take_over(&mut matter, &people);

        assert_eq!(economy.firms.len(), 1, "{left} {savings} {price}");
    }
}

#[test]
fn takes_over_no_machine_without_the_savings_to_pay_the_minimum_wage() {
    // Savings for two days of a wage of nine, under a minimum of ten.
    let (mut economy, mut matter, people) = idle(1_000, 18, 100);
    economy.lowest_wage = 10;
    economy.close(Property::Machine(WELL), &mut matter);

    economy.take_over(&mut matter, &people);

    assert_eq!(economy.firms.len(), 1);
}

#[test]
fn takes_over_no_machine_taken_out_of_the_world() {
    let (mut economy, mut matter, people) = idle(1_000, 50, 100);
    economy.close(Property::Machine(WELL), &mut matter);
    matter.close(WELL, GameTime::from_seconds(0));

    economy.take_over(&mut matter, &people);

    assert_eq!(economy.firms.len(), 1);
}

#[test]
fn a_takeover_creates_no_spare_part() {
    let (mut economy, mut matter, people) = idle(1_000, 50, 100);
    matter.wear_out(Upkeep {
        part: good(0),
        machine_days: 5,
        ship_trips: 5,
    });
    economy.close(Property::Machine(WELL), &mut matter);

    economy.take_over(&mut matter, &people);

    assert_eq!(matter.held(matter.store_of(WELL), good(0)), 0);
}

#[test]
fn takes_over_no_factory_whose_inputs_nobody_sells() {
    let mut setup = well(1_000);
    setup.goods.push("food".into());
    setup.extractors.clear();
    setup.recipes = vec![Recipe {
        inputs: vec![(good(0), Quantity::new(1))],
        output: (good(1), Quantity::new(1)),
        duration: SECONDS_PER_DAY,
    }];
    setup.factories = vec![Factory {
        place: PlaceId::new(0),
        recipe: 0,
    }];
    let (mut economy, mut matter, people) = idle_in(setup, Machine::Factory(0), 50, 100);
    economy.close(Property::Machine(Machine::Factory(0)), &mut matter);

    economy.take_over(&mut matter, &people);

    assert_eq!(economy.firms.len(), 1);
}

#[test]
fn a_ship_without_fuel_nor_money_fails_and_savings_take_it_over() {
    let mut setup = well(1_000);
    setup.places.push(PlaceSetup {
        name: "moon".into(),
        system: "home".into(),
        at: Point { x: 100, y: 0 },
    });
    setup.ships = vec![ShipSetup {
        name: "mule".into(),
        load_at: PlaceId::new(0),
        unload_at: PlaceId::new(1),
        good: good(0),
        capacity: Quantity::new(10),
        speed: 10,
        fuel: good(0),
        range: 100,
    }];
    let (mut economy, mut matter, people) = idle_in(setup, WELL, 50, 5);
    // The well has its team again: only the ship is stuck.
    economy.firms[0].shifts = 1;
    let account = economy.firms[1].account;
    let all = matter.money(account);
    matter.transfer(&[Movement::Pay {
        from: account,
        to: economy.treasury,
        currency: CURRENCY,
        amount: all,
    }]);
    for _ in 0..GRACE {
        economy.fail(&mut matter, &people);
    }
    assert!(economy.firms[1].is_closed());

    economy.take_over(&mut matter, &people);

    assert_eq!(economy.firms[2].property, Property::Ship(ShipId::new(0)));
    assert!(matter.money(economy.firms[2].account).units() >= 5);
    matter.check().unwrap();
}
