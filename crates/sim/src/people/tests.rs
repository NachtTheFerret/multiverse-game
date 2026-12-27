use super::needs::Need;
use super::setup::{Home, Population, Workplace};
use super::*;
use crate::ledger::Quantity;
use crate::matter::crew::Machine;
use crate::matter::setup::{Deposit, Extractor, Factory, PlaceSetup, Recipe, Setup, good};
use crate::time::SECONDS_PER_DAY;
use crate::world::World;

const PLANET: PlaceId = PlaceId::new(0);
const WATER: usize = 0;
const FOOD: usize = 1;
const HOUR: u64 = 3_600;
const WELL: Machine = Machine::Extractor(0);

// A planet with a well and a farm, both extractors for the test, one block of homes a walk
// of one hour from the well.
fn setup() -> Setup {
    let deposit = |kind| Deposit {
        place: PLANET,
        good: good(kind),
        left: Quantity::new(100_000),
    };
    let extractor = |deposit| Extractor {
        deposit,
        per_cycle: Quantity::new(100),
        cycle: SECONDS_PER_DAY,
    };
    Setup {
        goods: vec!["water".into(), "food".into()],
        places: vec![PlaceSetup {
            name: "planet".into(),
            system: "home".into(),
            at: Point::default(),
        }],
        deposits: vec![deposit(WATER), deposit(FOOD)],
        extractors: vec![extractor(0), extractor(1)],
        ..Setup::default()
    }
}

fn population(inhabitants: u32) -> Population {
    let at_work = Point { x: 5_000, y: 0 };
    Population {
        inhabitants,
        water: good(WATER),
        food: good(FOOD),
        homes: vec![Home {
            place: PLANET,
            at: Point::default(),
            beds: 20,
        }],
        workplaces: vec![Workplace {
            machine: WELL,
            at: at_work,
            crew: 2,
        }],
    }
}

fn hours(number: u64) -> GameTime {
    GameTime::from_seconds(number * HOUR)
}

fn world(setup: Setup, population: Population, until: GameTime) -> World {
    let mut world = World::with_inhabitants(1, setup, population).unwrap();
    world.run_until(until);
    world.matter().check().unwrap();
    world
}

fn on_shift(world: &World, shift: u32) -> Vec<PersonId> {
    let people = world.people();
    people
        .ids()
        .filter(|&id| {
            people
                .person(id)
                .job()
                .is_some_and(|job| job.shift == shift)
        })
        .collect()
}

#[test]
fn a_machine_hires_its_crew_for_each_of_the_three_shifts() {
    let world = world(setup(), population(10), GameTime::START);

    for shift in 0..3 {
        assert_eq!(on_shift(&world, shift).len(), 2);
    }
}

#[test]
fn teams_are_hired_whole_when_people_are_short() {
    let world = world(setup(), population(5), GameTime::START);

    let filled: Vec<usize> = (0..3).map(|shift| on_shift(&world, shift).len()).collect();
    assert_eq!(filled, [2, 2, 0]);
}

#[test]
fn a_shortage_of_people_leaves_every_machine_running_part_of_the_day() {
    // Four people for two machines which each want two at once, day and night.
    let mut short = population(4);
    short.workplaces.push(Workplace {
        machine: Machine::Extractor(1),
        ..short.workplaces[0]
    });

    let world = world(setup(), short, hours(72));

    assert!(world.matter().extracted(good(WATER)).units() > 0);
    assert!(world.matter().extracted(good(FOOD)).units() > 0);
}

#[test]
fn a_factory_with_posts_makes_nothing_without_its_team() {
    let mut setup = setup();
    setup.recipes.push(Recipe {
        inputs: vec![(good(WATER), Quantity::new(1))],
        output: (good(FOOD), Quantity::new(1)),
        duration: HOUR,
    });
    setup.factories.push(Factory {
        place: PLANET,
        recipe: 0,
    });
    // The well runs by itself and the food only comes from the factory.
    setup.deposits[FOOD].left = Quantity::new(0);
    let mut staffed = population(10);
    staffed.workplaces[0].machine = Machine::Factory(0);
    let mut empty = staffed.clone();
    empty.inhabitants = 1;

    let empty = world(setup.clone(), empty, hours(72));
    let staffed = world(setup, staffed, hours(72));

    assert_eq!(empty.matter().produced(good(FOOD)), Quantity::new(0));
    assert!(staffed.matter().produced(good(FOOD)).units() > 0);
}

#[test]
fn a_worker_walks_to_work_and_has_a_position_on_the_way() {
    let world = world(setup(), population(10), GameTime::START);
    let worker = on_shift(&world, 0)[0];

    let halfway = world
        .people()
        .position(worker, GameTime::from_seconds(HOUR / 2));

    assert_eq!(halfway, Point { x: 2_500, y: 0 });
}

#[test]
fn a_worker_holds_their_shift_and_goes_home() {
    let working = world(setup(), population(10), hours(9));
    let worker = on_shift(&working, 1)[0];
    let person = working.people().person(worker);
    assert_eq!(person.activity(), Activity::Working);
    assert_eq!(person.until(), hours(16));

    let after = world(setup(), population(10), hours(18));
    assert_eq!(after.people().position(worker, hours(18)), Point::default());
}

#[test]
fn a_machine_with_posts_stands_still_until_its_whole_crew_is_there() {
    let mut short = population(10);
    short.inhabitants = 1;

    let empty = world(setup(), short, hours(72));
    let staffed = world(setup(), population(10), hours(72));

    assert_eq!(empty.matter().stock(PLANET, good(WATER)), Quantity::new(0));
    assert!(staffed.matter().extracted(good(WATER)).units() > 0);
}

#[test]
fn someone_without_a_post_still_drinks_eats_and_sleeps() {
    let world = world(setup(), population(10), hours(30 * 24));
    let people = world.people();
    let now = world.now();

    for id in people.ids() {
        assert!(people.person(id).until() >= now);
        for need in Need::ALL {
            let longest = people.longest_without(id, need, now);
            assert!(longest <= 2 * SECONDS_PER_DAY, "{id:?} {need:?} {longest}");
        }
    }
}

#[test]
fn each_inhabitant_takes_about_one_unit_a_day() {
    let world = world(setup(), population(10), hours(10 * 24));

    let drunk = world.matter().consumed(good(WATER)).units();

    assert!((70..=110).contains(&drunk), "{drunk}");
}

#[test]
fn where_there_is_no_food_people_go_without() {
    let mut setup = setup();
    setup.deposits[FOOD].left = Quantity::new(0);

    let world = world(setup, population(10), hours(10 * 24));

    let hungry = world
        .people()
        .longest_without(PersonId::new(0), Need::Food, world.now());
    assert_eq!(hungry, 10 * SECONDS_PER_DAY);
}

#[test]
fn those_who_waited_are_served_as_soon_as_goods_arrive() {
    let mut setup = setup();
    // Food only comes after three days.
    setup.extractors[FOOD].cycle = 3 * SECONDS_PER_DAY;

    let waiting = world(setup.clone(), population(10), hours(71));
    let served = world(setup, population(10), hours(73));

    assert_eq!(waiting.matter().consumed(good(FOOD)), Quantity::new(0));
    assert_eq!(served.matter().consumed(good(FOOD)), Quantity::new(10));
}
