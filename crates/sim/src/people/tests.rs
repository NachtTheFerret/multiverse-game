use super::profile::{NeedId, NeedKind, Rhythm, Satisfaction, Source, SourceId};
use super::setup::{Home, Population, Workplace};
use super::sources::SourceError;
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
const THIRST: NeedId = NeedId::new(0);
const HUNGER: NeedId = NeedId::new(1);
const SLEEP: NeedId = NeedId::new(2);
const BODY: SourceId = SourceId::new(0);
const NO_SLEEP: SourceId = SourceId::new(1);
const APPETITE: SourceId = SourceId::new(2);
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

fn needs() -> Vec<NeedKind> {
    let need = |name: &str, by, every: u64| NeedKind {
        name: name.into(),
        by,
        every: every * HOUR,
    };
    vec![
        need("water", Satisfaction::Take(good(WATER)), 20),
        need("food", Satisfaction::Take(good(FOOD)), 20),
        need("sleep", Satisfaction::Rest { lasts: 8 * HOUR }, 14),
    ]
}

// Test sources, not game content.
fn sources() -> Vec<Source> {
    vec![
        Source {
            name: "body".into(),
            gives: vec![THIRST, HUNGER, SLEEP],
            ..Source::default()
        },
        Source {
            name: "no sleep".into(),
            removes: vec![SLEEP],
            ..Source::default()
        },
        Source {
            name: "appetite".into(),
            rhythms: vec![Rhythm {
                need: HUNGER,
                every: -50,
                lasts: 0,
            }],
            ..Source::default()
        },
        Source {
            name: "fasting".into(),
            removes: vec![HUNGER],
            ..Source::default()
        },
    ]
}

fn population(inhabitants: u32) -> Population {
    let at_work = Point { x: 5_000, y: 0 };
    Population {
        inhabitants,
        needs: needs(),
        sources: sources(),
        everyone: vec![BODY],
        of_places: Vec::new(),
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
        for need in [THIRST, HUNGER, SLEEP] {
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
        .longest_without(PersonId::new(0), HUNGER, world.now());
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

fn rests(world: &World) -> usize {
    let people = world.people();
    people
        .ids()
        .filter(|&id| matches!(people.person(id).activity(), Activity::Resting { .. }))
        .count()
}

// Runs hour by hour and counts the hours anybody was seen resting.
fn hours_with_rest(world: &mut World, from: u64, to: u64) -> usize {
    (from..to)
        .filter(|&hour| {
            world.run_until(hours(hour));
            rests(world) > 0
        })
        .count()
}

#[test]
fn whoever_a_source_frees_of_sleep_never_rests() {
    let mut population = population(10);
    population.everyone.push(NO_SLEEP);
    let mut world = world(setup(), population, GameTime::START);

    assert_eq!(hours_with_rest(&mut world, 1, 96), 0);
}

#[test]
fn a_source_can_start_and_stop_during_a_life() {
    let mut world = world(setup(), population(10), hours(48));
    for id in world.people().ids().collect::<Vec<_>>() {
        world.set_source(id, NO_SLEEP, true).unwrap();
    }
    // Nights already begun end first.
    world.run_until(hours(60));
    assert_eq!(hours_with_rest(&mut world, 61, 160), 0);

    for id in world.people().ids().collect::<Vec<_>>() {
        world.set_source(id, NO_SLEEP, false).unwrap();
    }
    assert!(hours_with_rest(&mut world, 161, 220) > 0);
    // The time without the need does not count as going without.
    let worst = world
        .people()
        .longest_without(PersonId::new(0), SLEEP, world.now());
    assert!(worst < 2 * SECONDS_PER_DAY, "{worst}");
}

#[test]
fn the_source_of_a_place_acts_on_whoever_lives_there() {
    let mut world = world(setup(), population(10), GameTime::START);
    let someone = PersonId::new(0);
    let hunger = |world: &World| world.people().person(someone).profile()[1].every;

    world.set_place_source(PLANET, APPETITE, true).unwrap();
    assert_eq!(hunger(&world), 10 * HOUR);
    world.set_place_source(PLANET, APPETITE, false).unwrap();
    assert_eq!(hunger(&world), 20 * HOUR);
}

#[test]
fn a_hungrier_inhabitant_eats_more_often() {
    let mut hungry = population(10);
    hungry.everyone.push(APPETITE);

    let usual = world(setup(), population(10), hours(10 * 24));
    let hungry = world(setup(), hungry, hours(10 * 24));

    let eaten = |world: &World| world.matter().consumed(good(FOOD)).units();
    assert!(eaten(&hungry) > eaten(&usual) * 3 / 2);
}

#[test]
fn refuses_a_change_of_source_that_points_nowhere() {
    let mut world = world(setup(), population(1), GameTime::START);

    let nobody = world.set_source(PersonId::new(1), NO_SLEEP, true);
    let nothing = world.set_source(PersonId::new(0), SourceId::new(9), true);
    let nowhere = world.set_place_source(PlaceId::new(1), NO_SLEEP, true);

    assert_eq!(nobody, Err(SourceError::UnknownPerson));
    assert_eq!(nothing, Err(SourceError::UnknownSource));
    assert_eq!(nowhere, Err(SourceError::UnknownPlace));
}

#[test]
fn whoever_stops_needing_something_while_waiting_is_not_served_before_it_is_due_again() {
    let mut setup = setup();
    setup.extractors[FOOD].cycle = 3 * SECONDS_PER_DAY;
    let mut world = world(setup, population(10), hours(50));
    let fasting = SourceId::new(3);
    for id in world.people().ids().collect::<Vec<_>>() {
        world.set_source(id, fasting, true).unwrap();
    }
    world.run_until(hours(60));
    for id in world.people().ids().collect::<Vec<_>>() {
        world.set_source(id, fasting, false).unwrap();
    }

    world.run_until(hours(73));

    assert_eq!(world.matter().consumed(good(FOOD)), Quantity::new(0));
}

// A rest too long to fit before work never counts, so it grows more urgent all morning.
fn second_shift_at_nine(wanted_every: u64) -> Activity {
    let mut population = population(10);
    population.needs[SLEEP.index()] = NeedKind {
        name: "sleep".into(),
        by: Satisfaction::Rest { lasts: 40 * HOUR },
        every: wanted_every * HOUR,
    };
    let world = world(setup(), population, hours(9));
    let worker = on_shift(&world, 1)[0];
    world.people().person(worker).activity()
}

#[test]
fn a_rest_wins_over_work_only_when_twice_overdue() {
    // They leave at seven: 175 % of a rest wanted every four hours, 233 % of every three.
    assert_eq!(second_shift_at_nine(4), Activity::Working);
    assert!(matches!(second_shift_at_nine(3), Activity::Resting { .. }));
}

#[test]
fn of_two_wanted_rests_the_most_urgent_wins() {
    let recharge = NeedId::new(3);
    let rest = |name: &str, every: u64| NeedKind {
        name: name.into(),
        by: Satisfaction::Rest { lasts: 8 * HOUR },
        every: every * HOUR,
    };
    let mut population = population(10);
    population.needs[SLEEP.index()] = rest("sleep", 2);
    population.needs.push(rest("recharge", 1));
    population.sources[BODY.index()].gives.push(recharge);
    population.workplaces.clear();

    let world = world(setup(), population, hours(3));

    let people = world.people();
    for id in people.ids() {
        let activity = people.person(id).activity();
        assert!(
            matches!(activity, Activity::Resting { need, .. } if need == recharge),
            "{activity:?}"
        );
    }
}

#[test]
fn hires_for_the_best_paid_posts_first_and_only_the_teams_wanted() {
    let mut population = population(2);
    population.workplaces.push(Workplace {
        machine: Machine::Extractor(1),
        at: Point { x: 5_000, y: 0 },
        crew: 2,
    });
    let mut plan = crate::matter::Plan::new(GameTime::START);
    let ledger = crate::ledger::Ledger::default();
    let matter = Matter::start(ledger, setup(), &population.teams(), &mut plan).unwrap();
    let mut randomness = Randomness::new(1);
    let mut people = People::born(population, &matter, &mut randomness);
    people.dismiss(0, 0, &mut matter.clone());

    let offer = |shifts, wage| Offer { shifts, wage };
    people.hire(&matter, &[offer(3, 5), offer(1, 9)], &mut randomness);

    let held: Vec<usize> = people
        .ids()
        .filter_map(|id| people.person(id).job())
        .map(|job| job.workplace)
        .collect();
    assert_eq!(held, [1, 1]);
}
