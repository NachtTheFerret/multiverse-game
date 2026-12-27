use super::*;
use crate::matter::tests::setup;
use crate::world::World;

const FACTORY: Machine = Machine::Factory(0);
const WELL: Machine = Machine::Extractor(1);
const METAL: GoodId = GoodId::new(2);

// The test world where the factory and a well have their own stores, and metal is the part.
fn worn_world(parts: u64) -> Matter {
    let world = World::with_matter(1, setup()).unwrap();
    let mut matter = world.matter().clone();
    for machine in [FACTORY, WELL] {
        let store = matter.own_machine(machine);
        matter.endow(store, METAL, Quantity::new(parts));
    }
    matter.wear_out(Upkeep {
        part: METAL,
        machine_days: 2,
        ship_trips: 2,
    });
    matter
}

fn parts(matter: &Matter, machine: Machine) -> u64 {
    matter.held(matter.store_of(machine), METAL)
}

#[test]
fn a_machine_uses_up_a_part_after_its_days_of_work() {
    let mut matter = worn_world(1);
    // The well works once a day.
    for _ in 0..2 {
        assert_eq!(matter.maintain_machine(WELL), 1);
        matter.count_run(WELL);
    }
    assert_eq!(parts(&matter, WELL), 1);

    assert_eq!(matter.maintain_machine(WELL), 1);
    assert_eq!(parts(&matter, WELL), 0);
    matter.check().unwrap();
}

#[test]
fn a_worn_machine_without_a_part_goes_half_as_fast() {
    let mut matter = worn_world(0);
    for _ in 0..2 {
        matter.count_run(WELL);
    }

    assert_eq!(matter.maintain_machine(WELL), WORN);
}

#[test]
fn a_machine_nobody_owns_never_wears() {
    let mut matter = worn_world(0);
    for _ in 0..100 {
        matter.count_run(Machine::Extractor(0));
    }

    assert_eq!(matter.maintain_machine(Machine::Extractor(0)), 1);
}

#[test]
fn a_factory_without_its_inputs_is_starved_and_a_well_with_ore_left_is_not() {
    let matter = worn_world(0);

    assert!(matter.is_starved(FACTORY));
    assert!(!matter.is_starved(WELL));
}

#[test]
fn a_ship_uses_up_a_part_of_its_hold_after_its_trips() {
    let mut matter = worn_world(0);
    let ship = ShipId::new(0);
    matter.own_ship(ship);
    for _ in 0..2 {
        matter.count_trip(ship);
    }
    assert_eq!(matter.maintain_ship(ship), WORN);

    let hold = matter.hold(ship);
    matter.endow(hold, METAL, Quantity::new(1));

    assert_eq!(matter.maintain_ship(ship), 1);
    assert_eq!(matter.held(hold, METAL), 0);
    assert!(!matter.is_worn(ship));
}
