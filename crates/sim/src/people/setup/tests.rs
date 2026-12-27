use super::super::profile::{NeedId, Rhythm};
use super::*;
use crate::ledger::Quantity;
use crate::matter::setup::{Deposit, Extractor, PlaceSetup, good};

const PLANET: PlaceId = PlaceId::new(0);

fn setup() -> Setup {
    Setup {
        goods: vec!["water".into(), "food".into()],
        places: vec![PlaceSetup {
            name: "planet".into(),
            system: "home".into(),
            at: Point::default(),
        }],
        deposits: vec![Deposit {
            place: PLANET,
            good: good(0),
            left: Quantity::new(1),
        }],
        extractors: vec![Extractor {
            deposit: 0,
            per_cycle: Quantity::new(1),
            cycle: 1,
        }],
        ..Setup::default()
    }
}

fn population() -> Population {
    Population {
        inhabitants: 2,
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
            place: PLANET,
            at: Point::default(),
            beds: 2,
        }],
        workplaces: vec![Workplace {
            machine: Machine::Extractor(0),
            at: Point::default(),
            crew: 1,
        }],
    }
}

fn refusal(change: impl FnOnce(&mut Population)) -> Option<PopulationError> {
    let mut population = population();
    change(&mut population);
    population.check(&setup()).err()
}

#[test]
fn accepts_a_population_that_fits_its_world() {
    assert_eq!(refusal(|_| {}), None);
}

#[test]
fn refuses_fewer_beds_than_inhabitants() {
    assert_eq!(
        refusal(|population| population.inhabitants = 3),
        Some(PopulationError::NotEnoughBeds)
    );
}

#[test]
fn refuses_what_does_not_exist() {
    let unknown = |what| Some(PopulationError::Unknown(what));

    assert_eq!(
        refusal(|population| population.needs[0].by = Satisfaction::Take(good(9))),
        unknown("a need")
    );
    assert_eq!(
        refusal(|population| population.sources[0].removes.push(NeedId::new(1))),
        unknown("a source")
    );
    assert_eq!(
        refusal(|population| population.everyone.push(SourceId::new(1))),
        unknown("what everyone carries")
    );
    assert_eq!(
        refusal(|population| {
            let source = (PlaceId::new(1), SourceId::new(0));
            population.of_places.push(source);
        }),
        unknown("a source of a place")
    );
    assert_eq!(
        refusal(|population| population.homes[0].place = PlaceId::new(1)),
        unknown("a home")
    );
    assert_eq!(
        refusal(|population| population.workplaces[0].machine = Machine::Factory(0)),
        unknown("a workplace")
    );
}

#[test]
fn refuses_numbers_out_of_bounds() {
    assert_eq!(
        refusal(|population| population.workplaces[0].crew = 0),
        Some(PopulationError::OutOfBounds("a workplace"))
    );
    assert_eq!(
        refusal(|population| population.homes[0].at.x = 10_001),
        Some(PopulationError::OutOfBounds("a home"))
    );
    assert_eq!(
        refusal(|population| population.inhabitants = 1_000_001),
        Some(PopulationError::OutOfBounds("the number of inhabitants"))
    );
}

#[test]
fn refuses_more_beds_than_a_world_can_hold() {
    assert_eq!(
        refusal(|population| {
            population.homes[0].beds = 600_000;
            population.homes.push(population.homes[0]);
        }),
        Some(PopulationError::OutOfBounds("the number of beds"))
    );
}

#[test]
fn refuses_two_teams_for_one_machine() {
    assert_eq!(
        refusal(|population| population.workplaces.push(population.workplaces[0])),
        Some(PopulationError::TwoTeams)
    );
}

#[test]
fn refuses_rhythms_out_of_bounds() {
    assert_eq!(
        refusal(|population| population.needs[0].every = 3_599),
        Some(PopulationError::OutOfBounds("a need"))
    );
    assert_eq!(
        refusal(|population| population.sources[0].rhythms.push(Rhythm {
            need: NeedId::new(0),
            every: 1_001,
            lasts: 0,
        })),
        Some(PopulationError::OutOfBounds("a source"))
    );
}
