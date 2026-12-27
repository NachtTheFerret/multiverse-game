//! A world with places and ships replays identically and always adds up.

use sim::ledger::Quantity;
use sim::matter::setup::{Deposit, Extractor, Factory, PlaceSetup, Recipe, Setup, ShipSetup, good};
use sim::matter::trip::Point;
use sim::matter::{PlaceId, ShipId};
use sim::photo;
use sim::time::{GameTime, SECONDS_PER_DAY, SECONDS_PER_YEAR};
use sim::world::World;

const END: GameTime = GameTime::from_seconds(SECONDS_PER_YEAR);

fn setup() -> Setup {
    let units = Quantity::new;
    let place = |name: &str, x, y| PlaceSetup {
        name: name.into(),
        system: "home".into(),
        at: Point { x, y },
    };
    Setup {
        goods: vec!["ore".into(), "fuel".into(), "metal".into()],
        places: vec![place("belt", 900, 700), place("planet", 0, 0)],
        deposits: [(0, 0), (0, 1), (1, 1)]
            .map(|(place, kind)| Deposit {
                place: PlaceId::new(place),
                good: good(kind),
                left: units(2_000),
            })
            .into(),
        extractors: (0..3)
            .map(|deposit| Extractor {
                deposit,
                per_cycle: units(7),
                cycle: SECONDS_PER_DAY,
            })
            .collect(),
        recipes: vec![Recipe {
            inputs: vec![(good(0), units(2)), (good(1), units(1))],
            output: (good(2), units(1)),
            duration: 5_000,
        }],
        factories: vec![
            Factory {
                place: PlaceId::new(1),
                recipe: 0,
            };
            2
        ],
        ships: ["one", "two", "three"]
            .map(|name| ShipSetup {
                name: name.into(),
                load_at: PlaceId::new(0),
                unload_at: PlaceId::new(1),
                good: good(0),
                capacity: units(30),
                speed: 9,
                fuel: good(1),
                range: 130,
            })
            .into(),
    }
}

#[test]
fn a_world_with_cargo_on_the_way_reloads_and_ends_the_same() {
    let mut straight = World::with_matter(42, setup()).unwrap();
    straight.run_until(END);

    let mut world = World::with_matter(42, setup()).unwrap();
    let mut date = GameTime::START;
    let mut carried = 0;
    while date < END {
        date = date.after(SECONDS_PER_DAY + 4321).min(END);
        world.run_until(date);
        world.matter().check().unwrap();
        carried += world.matter().cargo(ShipId::new(0), good(0)).units();
        world = photo::load(&photo::take(&world)).unwrap();
    }

    assert!(carried > 0);
    assert!(world.matter().produced(good(2)).units() > 0);
    assert_eq!(photo::fingerprint(&world), photo::fingerprint(&straight));
}
