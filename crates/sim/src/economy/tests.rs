use std::collections::BTreeSet;

use super::setup::{EconomyError, EconomySetup};
use super::*;
use crate::matter::PlaceId;
use crate::matter::setup::{Deposit, Extractor, PlaceSetup, Setup, good};
use crate::matter::trip::Point;
use crate::people::setup::{Home, Population};
use crate::time::{GameTime, SECONDS_PER_DAY};
use crate::world::World;

const HOME: PlaceId = PlaceId::new(0);

fn setup(machines: usize) -> Setup {
    let deposit = Deposit {
        place: HOME,
        good: good(0),
        left: crate::ledger::Quantity::new(1_000),
    };
    Setup {
        goods: vec!["water".into()],
        places: vec![PlaceSetup {
            name: "planet".into(),
            system: "home".into(),
            at: Point::default(),
        }],
        deposits: vec![deposit; machines],
        extractors: (0..machines)
            .map(|deposit| Extractor {
                deposit,
                per_cycle: crate::ledger::Quantity::new(1),
                cycle: SECONDS_PER_DAY,
            })
            .collect(),
        ..Setup::default()
    }
}

fn population(inhabitants: u32) -> Population {
    Population {
        inhabitants,
        needs: Vec::new(),
        sources: Vec::new(),
        everyone: Vec::new(),
        of_places: Vec::new(),
        homes: vec![Home {
            place: HOME,
            at: Point::default(),
            beds: 10,
        }],
        workplaces: Vec::new(),
    }
}

fn money() -> EconomySetup {
    EconomySetup {
        wage: Amount::new(1),
        minimum_wage: Amount::new(0),
        untaxed: Amount::new(0),
        tax_percent: 0,
        upkeep: None,
        prices: vec![Amount::new(1)],
        per_inhabitant: Amount::new(10),
        per_firm: Amount::new(100),
        treasury: Amount::new(1_000),
    }
}

fn world(machines: usize, inhabitants: u32) -> World {
    World::with_economy(7, setup(machines), population(inhabitants), money()).unwrap()
}

fn economy(world: &World) -> &Economy {
    world.economy().expect("born with one")
}

// Purses, companies and treasury together.
fn all_the_money(world: &World) -> u64 {
    let (economy, matter) = (economy(world), world.matter());
    let purses: u64 = (0..economy.purses.len())
        .map(|rank| economy.purse(matter, PersonId::new(rank)).units())
        .sum();
    let firms: u64 = (0..economy.firms().len())
        .map(|rank| economy.cash(matter, FirmId::new(rank)).units())
        .sum();
    purses + firms + economy.treasury(matter).units()
}

fn owners(world: &World) -> Vec<PersonId> {
    let firms = economy(world).firms().iter();
    firms
        .map(|firm| firm.owner().expect("someone is left"))
        .collect()
}

#[test]
fn every_machine_belongs_to_a_company_with_its_own_owner() {
    let world = world(3, 5);
    let owned: Vec<Property> = economy(&world).firms().iter().map(Firm::property).collect();
    let machines: Vec<Property> = (0..3)
        .map(|rank| Property::Machine(Machine::Extractor(rank)))
        .collect();
    assert_eq!(owned, machines);
    assert_eq!(owners(&world).iter().collect::<BTreeSet<_>>().len(), 3);
}

#[test]
fn gives_a_second_company_only_once_everyone_owns_one() {
    let owners = owners(&world(4, 2));
    for person in [PersonId::new(0), PersonId::new(1)] {
        assert_eq!(owners.iter().filter(|&&owner| owner == person).count(), 2);
    }
}

#[test]
fn shares_the_money_out_at_birth() {
    let world = world(2, 3);
    let (economy, matter) = (economy(&world), world.matter());
    assert_eq!(economy.treasury(matter), Amount::new(1_000));
    assert_eq!(economy.purse(matter, PersonId::new(2)), Amount::new(10));
    assert_eq!(economy.cash(matter, FirmId::new(1)), Amount::new(100));
    assert_eq!(all_the_money(&world), 1_230);
}

#[test]
fn keeps_the_same_money_through_departures_and_arrivals() {
    let mut world = world(2, 3);
    let leaving = owners(&world)[0];
    world.remove_inhabitant(leaving).unwrap();
    let newcomer = world.add_inhabitant(HOME).unwrap();
    world.run_until(GameTime::from_seconds(10 * SECONDS_PER_DAY));

    let (economy, matter) = (economy(&world), world.matter());
    assert_eq!(economy.purse(matter, leaving), Amount::new(0));
    assert_eq!(economy.purse(matter, newcomer), Amount::new(0));
    assert_eq!(economy.treasury(matter), Amount::new(1_010));
    assert!(!owners(&world).contains(&leaving));
    assert_eq!(all_the_money(&world), 1_230);
    matter.check().unwrap();
}

#[test]
fn a_company_has_no_owner_once_everyone_left() {
    let mut world = world(1, 1);
    world.remove_inhabitant(PersonId::new(0)).unwrap();
    assert_eq!(economy(&world).firms()[0].owner(), None);
}

#[test]
fn gives_a_company_without_owner_to_the_next_who_arrives() {
    let mut world = world(1, 1);
    world.remove_inhabitant(PersonId::new(0)).unwrap();
    let newcomer = world.add_inhabitant(HOME).unwrap();
    assert_eq!(owners(&world), [newcomer]);
}

#[test]
fn founds_a_company_with_what_is_built_and_closes_it_with_what_leaves() {
    let mut world = world(1, 2);
    let extractor = Extractor {
        deposit: 0,
        per_cycle: crate::ledger::Quantity::new(1),
        cycle: SECONDS_PER_DAY,
    };
    let built = world.add_extractor(extractor, None).unwrap();
    let firm = &economy(&world).firms()[1];
    assert_eq!(firm.property(), Property::Machine(built));
    assert_ne!(firm.owner(), economy(&world).firms()[0].owner());

    let first = Machine::Extractor(0);
    let heir = owners(&world)[0];
    world.remove_machine(first).unwrap();

    let (economy, matter) = (economy(&world), world.matter());
    assert!(economy.firms()[0].is_closed());
    assert_eq!(economy.cash(matter, FirmId::new(0)), Amount::new(0));
    assert_eq!(economy.purse(matter, heir), Amount::new(110));
    matter.check().unwrap();
}

#[test]
fn a_reloaded_economy_goes_on_the_same() {
    let mut straight = world(3, 4);
    straight.run_until(GameTime::from_seconds(5 * SECONDS_PER_DAY));
    let mut reloaded = crate::photo::load(&crate::photo::take(&straight)).unwrap();
    for world in [&mut straight, &mut reloaded] {
        world.remove_inhabitant(PersonId::new(1)).unwrap();
        world.run_until(GameTime::from_seconds(10 * SECONDS_PER_DAY));
    }
    assert_eq!(
        crate::photo::fingerprint(&reloaded),
        crate::photo::fingerprint(&straight)
    );
}

#[test]
fn refuses_sums_too_large_to_count() {
    let money = EconomySetup {
        per_firm: Amount::new(u64::MAX),
        ..money()
    };
    let refused = World::with_economy(7, setup(1), population(1), money);
    assert_eq!(refused.err(), Some(EconomyError::OutOfBounds("a company")));
}

#[test]
fn a_world_without_economy_has_no_money() {
    let world = World::with_inhabitants(7, setup(1), population(1)).unwrap();
    assert!(world.economy().is_none());
}

#[test]
fn refuses_a_minimum_wage_too_large_to_count() {
    let money = EconomySetup {
        minimum_wage: Amount::new(u64::MAX),
        ..money()
    };
    let refused = World::with_economy(7, setup(1), population(1), money);
    let expected = EconomyError::OutOfBounds("the minimum wage");
    assert_eq!(refused.err(), Some(expected));
}
