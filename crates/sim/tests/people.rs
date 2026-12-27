//! A world with inhabitants replays identically and always adds up.

use sim::ledger::Quantity;
use sim::matter::PlaceId;
use sim::matter::crew::Machine;
use sim::matter::setup::{Deposit, Extractor, PlaceSetup, Setup, good};
use sim::matter::trip::Point;
use sim::people::setup::{Home, Population, Workplace};
use sim::photo;
use sim::time::{GameTime, SECONDS_PER_DAY, SECONDS_PER_YEAR};
use sim::world::World;

const END: GameTime = GameTime::from_seconds(SECONDS_PER_YEAR);

fn born() -> World {
    let planet = PlaceId::new(0);
    let setup = Setup {
        goods: vec!["water".into(), "food".into()],
        places: vec![PlaceSetup {
            name: "planet".into(),
            system: "home".into(),
            at: Point::default(),
        }],
        deposits: (0..2)
            .map(|kind| Deposit {
                place: planet,
                good: good(kind),
                left: Quantity::new(100_000),
            })
            .collect(),
        extractors: (0..2)
            .map(|deposit| Extractor {
                deposit,
                per_cycle: Quantity::new(60),
                cycle: SECONDS_PER_DAY,
            })
            .collect(),
        ..Setup::default()
    };
    let population = Population {
        inhabitants: 40,
        water: good(0),
        food: good(1),
        homes: [-800, 900]
            .map(|x| Home {
                place: planet,
                at: Point { x, y: 300 },
                beds: 30,
            })
            .into(),
        workplaces: (0..2)
            .map(|rank| Workplace {
                machine: Machine::Extractor(rank),
                at: Point { x: 4_000, y: 0 },
                crew: 4,
            })
            .collect(),
    };
    World::with_inhabitants(42, setup, population).expect("a sound population")
}

#[test]
fn a_world_with_people_on_the_way_reloads_and_ends_the_same() {
    let mut straight = born();
    straight.run_until(END);

    let mut world = born();
    let mut date = GameTime::START;
    while date < END {
        date = date.after(SECONDS_PER_DAY + 4321).min(END);
        world.run_until(date);
        world.matter().check().unwrap();
        world = photo::load(&photo::take(&world)).unwrap();
    }

    assert!(world.matter().consumed(good(1)).units() > 0);
    assert_eq!(photo::fingerprint(&world), photo::fingerprint(&straight));
}
