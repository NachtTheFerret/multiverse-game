use super::super::FirmId;
use super::super::setup::EconomySetup;
use super::*;
use crate::ledger::Quantity;
use crate::matter::Matter;
use crate::matter::setup::{Deposit, Extractor, Factory, PlaceSetup, Recipe, Setup, good};
use crate::matter::trip::Point;
use crate::people::profile::{NeedId, NeedKind, Satisfaction, Source, SourceId};
use crate::people::setup::{Home, Population, Workplace};
use crate::time::{GameTime, SECONDS_PER_DAY};
use crate::world::World;
use crate::world::changes::Team;

const HOME: PlaceId = PlaceId::new(0);

// One well with a team of one, on a planet of `inhabitants` who drink.
fn world(inhabitants: u32, per_day: u64, economy: EconomySetup, days: u64) -> World {
    world_on(1_000_000, inhabitants, per_day, economy, days)
}

// The same with a deposit of `left` units.
fn world_on(left: u64, inhabitants: u32, per_day: u64, economy: EconomySetup, days: u64) -> World {
    let setup = Setup {
        goods: vec!["water".into()],
        places: vec![PlaceSetup {
            name: "planet".into(),
            system: "home".into(),
            at: Point::default(),
        }],
        deposits: vec![Deposit {
            place: HOME,
            good: good(0),
            left: Quantity::new(left),
        }],
        extractors: vec![Extractor {
            deposit: 0,
            per_cycle: Quantity::new(per_day),
            cycle: SECONDS_PER_DAY,
        }],
        ..Setup::default()
    };
    let population = Population {
        inhabitants,
        needs: vec![NeedKind {
            name: "water".into(),
            by: Satisfaction::Take(good(0)),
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
            place: HOME,
            at: Point::default(),
            beds: 20,
        }],
        workplaces: vec![Workplace {
            machine: Machine::Extractor(0),
            at: Point { x: 100, y: 0 },
            crew: 1,
        }],
    };
    let mut world = World::with_economy(3, setup, population, economy).unwrap();
    world.run_until(GameTime::from_seconds(days * SECONDS_PER_DAY));
    world.matter().check().unwrap();
    world
}

fn economy() -> EconomySetup {
    EconomySetup {
        per_inhabitant: Amount::new(0),
        per_firm: Amount::new(1_000),
        treasury: Amount::new(0),
        wage: Amount::new(10),
        minimum_wage: Amount::new(0),
        untaxed: Amount::new(5),
        tax_percent: 50,
        upkeep: None,
        prices: vec![Amount::new(1)],
    }
}

fn read(world: &World) -> (&Economy, &Matter) {
    (world.economy().expect("born with one"), world.matter())
}

fn posts(world: &World) -> usize {
    let people = world.people();
    let held = people.ids().filter(|&id| people.person(id).job().is_some());
    held.count()
}

#[test]
fn pays_each_worker_and_taxes_what_they_save() {
    let world = world(3, 100, economy(), 1);
    let (economy, matter) = read(&world);
    // One morning: three workers, one for each team, ten each. Half of what each holds above
    // five goes to the treasury.
    assert_eq!(economy.cash(matter, FirmId::new(0)), Amount::new(970));
    assert_eq!(economy.treasury(matter), Amount::new(6));
}

#[test]
fn gives_the_jobless_what_they_miss_while_the_treasury_has_money() {
    let rich = EconomySetup {
        treasury: Amount::new(1_000),
        tax_percent: 0,
        ..economy()
    };
    let world = world(10, 100, rich, 6);
    let (economy, matter) = read(&world);
    assert!(economy.treasury(matter).units() < 1_000);
    // Most have no post, and drink all the same.
    assert!(posts(&world) <= 3);
    assert!(matter.consumed(good(0)).units() > 45);
}

#[test]
fn without_treasury_nor_wage_the_jobless_go_without() {
    let none = EconomySetup {
        tax_percent: 0,
        ..economy()
    };
    let world = world(10, 100, none, 6);
    // Seven never get more than what they were born with.
    let (economy, matter) = read(&world);
    assert_eq!(economy.treasury(matter), Amount::new(0));
    assert!(matter.consumed(good(0)).units() < 50);
}

#[test]
fn dismisses_teams_while_the_output_stays_unsold() {
    let world = world(3, 500, economy(), 40);
    let (economy, _) = read(&world);
    assert_eq!(economy.firms()[0].shifts(), 0);
    assert_eq!(posts(&world), 0);
}

#[test]
fn lowers_its_wage_and_its_teams_when_short_of_money() {
    let poor = EconomySetup {
        per_firm: Amount::new(100),
        ..economy()
    };
    let world = world(3, 2, poor, 40);
    let (economy, _) = read(&world);
    assert!(economy.firms()[0].wage().units() < 10);
    assert!(economy.firms()[0].shifts() < 3);
}

#[test]
fn raises_its_wage_while_posts_stay_empty() {
    // Nobody can fill the two other teams.
    // It sells its water dear enough to make money.
    let dear = EconomySetup {
        per_inhabitant: Amount::new(10_000),
        tax_percent: 0,
        prices: vec![Amount::new(30)],
        ..economy()
    };
    let world = world(1, 1, dear, 10);
    let (economy, _) = read(&world);
    assert!(economy.firms()[0].wage().units() > 10);
}

#[test]
fn keeps_no_team_it_cannot_pay() {
    // The well is empty: once the money is gone, nobody may stay at a post unpaid.
    let poor = EconomySetup {
        per_firm: Amount::new(100),
        ..economy()
    };
    let world = world_on(0, 1, 1, poor, 400);
    assert_eq!(posts(&world), 0);
}

#[test]
fn asks_no_less_than_what_a_unit_costs_to_make() {
    // Each team costs about ten a day for two units: nobody can sell them for one.
    let world = world(3, 2, economy(), 3);
    let (economy, _) = read(&world);
    assert!(economy.firms()[0].price().units() >= 5);
}

#[test]
fn does_not_help_with_what_is_already_at_home() {
    let rich = EconomySetup {
        treasury: Amount::new(1_000),
        tax_percent: 0,
        ..economy()
    };
    // One morning: each jobless holds at least two of their three units.
    let world = world(10, 100, rich, 2);
    let (economy, matter) = read(&world);
    assert!(economy.treasury(matter).units() >= 980);
}

#[test]
fn a_company_founded_later_is_not_judged_as_losing_money() {
    let mut world = world(3, 100, economy(), 1);
    let extractor = Extractor {
        deposit: 0,
        per_cycle: Quantity::new(1),
        cycle: SECONDS_PER_DAY,
    };
    let team = Team {
        at: Point { x: 100, y: 0 },
        crew: 1,
    };
    world.add_extractor(extractor, Some(team)).unwrap();
    world.run_until(GameTime::from_seconds(2 * SECONDS_PER_DAY));
    let (economy, _) = read(&world);
    assert!(economy.firms()[1].wage().units() >= 10);
}

// A world just born, its company brought down to no team and `cash` in its account.
fn idle(per_inhabitant: u64, cash: u64) -> (World, Economy, Matter) {
    let born = EconomySetup {
        per_inhabitant: Amount::new(per_inhabitant),
        ..economy()
    };
    let world = world(3, 2, born, 0);
    let (mut economy, mut matter) = (read(&world).0.clone(), read(&world).1.clone());
    economy.firms[0].shifts = 0;
    let account = economy.firms[0].account;
    matter.transfer(&[money(account, economy.treasury, 1_000 - cash)]);
    (world, economy, matter)
}

#[test]
fn an_owner_puts_savings_back_into_their_idle_company() {
    let (world, economy, mut matter) = idle(500, 0);
    let owner = economy.firms[0].owner.expect("someone owns it");
    let before = economy.purse(&matter, owner).units();

    economy.invest(&mut matter, world.people());

    // Two days of wages for a team of one.
    assert_eq!(economy.cash(&matter, FirmId::new(0)), Amount::new(20));
    assert_eq!(economy.purse(&matter, owner).units(), before - 20);
}

#[test]
fn an_idle_company_short_of_money_starts_again_at_the_wage_it_can_pay() {
    let (world, mut economy, mut matter) = idle(0, 4);

    let mut people = world.people().clone();
    for shift in 0..SHIFTS {
        people.dismiss(0, shift, &mut matter);
    }

    economy.review(&mut matter, &people);

    assert_eq!(economy.firms[0].shifts(), 1);
    assert_eq!(economy.firms[0].wage(), Amount::new(4));
}

#[test]
fn gives_nothing_for_what_nobody_sells() {
    let rich = EconomySetup {
        treasury: Amount::new(1_000),
        tax_percent: 0,
        ..economy()
    };
    // The well is empty: after the first reserves, there is nothing to buy.
    let world = world_on(0, 5, 1, rich, 10);
    let (economy, matter) = read(&world);
    assert_eq!(economy.treasury(matter), Amount::new(1_000));
}

#[test]
fn an_owner_also_pays_a_day_of_inputs_to_a_starved_factory() {
    let born = EconomySetup {
        per_inhabitant: Amount::new(500),
        prices: vec![Amount::new(1), Amount::new(3)],
        ..economy()
    };
    let setup = Setup {
        goods: vec!["water".into(), "food".into()],
        places: vec![PlaceSetup {
            name: "planet".into(),
            system: "home".into(),
            at: Point::default(),
        }],
        recipes: vec![Recipe {
            inputs: vec![(good(0), Quantity::new(2))],
            output: (good(1), Quantity::new(1)),
            duration: SECONDS_PER_DAY / 4,
        }],
        factories: vec![Factory {
            place: HOME,
            recipe: 0,
        }],
        ..Setup::default()
    };
    let population = Population {
        inhabitants: 1,
        needs: Vec::new(),
        sources: Vec::new(),
        everyone: Vec::new(),
        of_places: Vec::new(),
        homes: vec![Home {
            place: HOME,
            at: Point::default(),
            beds: 1,
        }],
        workplaces: vec![Workplace {
            machine: Machine::Factory(0),
            at: Point::default(),
            crew: 1,
        }],
    };
    let world = World::with_economy(3, setup, population, born).unwrap();
    let mut economy = world.economy().unwrap().clone();
    let mut matter = world.matter().clone();
    economy.firms[0].shifts = 0;
    let account = economy.firms[0].account;
    matter.transfer(&[money(account, economy.treasury, 1_000)]);
    assert!(matter.is_starved(Machine::Factory(0)));

    economy.invest(&mut matter, world.people());

    // Two days of wages, and four batches of two units of water at one.
    assert_eq!(economy.cash(&matter, FirmId::new(0)), Amount::new(20 + 8));
}

#[test]
fn starts_every_company_at_the_minimum_wage_at_least() {
    let born = EconomySetup {
        wage: Amount::new(3),
        minimum_wage: Amount::new(7),
        ..economy()
    };
    let world = world(3, 2, born, 0);

    assert_eq!(read(&world).0.firms()[0].wage(), Amount::new(7));
}

#[test]
fn a_company_losing_money_never_goes_below_the_minimum_wage() {
    let born = EconomySetup {
        minimum_wage: Amount::new(10),
        ..economy()
    };
    let world = world(3, 2, born, 0);
    let (mut economy, mut matter) = (read(&world).0.clone(), read(&world).1.clone());
    // Under what it works with, and less than yesterday.
    let account = economy.firms[0].account;
    matter.transfer(&[money(account, economy.treasury, 500)]);

    economy.review(&mut matter, world.people());

    assert_eq!(economy.firms[0].wage(), Amount::new(10));
}

#[test]
fn an_idle_company_unable_to_pay_the_minimum_wage_does_not_start_again() {
    let (world, mut economy, mut matter) = idle(0, 4);
    economy.lowest_wage = 7;
    let mut people = world.people().clone();
    for shift in 0..SHIFTS {
        people.dismiss(0, shift, &mut matter);
    }

    economy.review(&mut matter, &people);

    assert_eq!(economy.firms[0].shifts(), 0);
}
