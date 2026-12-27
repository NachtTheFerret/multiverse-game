use super::super::FirmId;
use super::super::setup::EconomySetup;
use super::*;
use crate::ledger::Quantity;
use crate::matter::setup::{Deposit, Extractor, PlaceSetup, Setup, good};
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
