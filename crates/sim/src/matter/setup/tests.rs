use super::*;

fn sound() -> Setup {
    let place = |name: &str, x| PlaceSetup {
        name: name.into(),
        system: "home".into(),
        at: Point { x, y: 0 },
    };
    Setup {
        goods: vec!["ore".into(), "fuel".into()],
        places: vec![place("belt", 0), place("planet", 100)],
        deposits: vec![Deposit {
            place: PlaceId::new(0),
            good: good(0),
            left: Quantity::new(10),
        }],
        extractors: vec![Extractor {
            deposit: 0,
            per_cycle: Quantity::new(1),
            cycle: 60,
        }],
        recipes: vec![Recipe {
            inputs: vec![(good(0), Quantity::new(1))],
            output: (good(1), Quantity::new(1)),
            duration: 60,
        }],
        factories: vec![Factory {
            place: PlaceId::new(1),
            recipe: 0,
        }],
        ships: vec![ShipSetup {
            name: "mule".into(),
            load_at: PlaceId::new(0),
            unload_at: PlaceId::new(1),
            good: good(0),
            capacity: Quantity::new(5),
            speed: 10,
            fuel: good(1),
            range: 100,
        }],
    }
}

// The refusal of a sound setup after one change.
fn refusal(change: impl FnOnce(&mut Setup)) -> Option<SetupError> {
    let mut setup = sound();
    change(&mut setup);
    setup.check().err()
}

#[test]
fn refuses_batches_large_enough_to_overflow_a_total() {
    use SetupError::OutOfBounds;
    assert_eq!(
        refusal(|setup| setup.recipes[0].output.1 = Quantity::new(BATCH + 1)),
        Some(OutOfBounds("a recipe"))
    );
    assert_eq!(
        refusal(|setup| setup.extractors[0].per_cycle = Quantity::new(BATCH + 1)),
        Some(OutOfBounds("an extractor"))
    );
}

#[test]
fn refuses_a_ship_between_two_systems() {
    assert_eq!(
        refusal(|setup| setup.places[1].system = "far".into()),
        Some(SetupError::Unknown("a ship"))
    );
}

#[test]
fn accepts_a_sound_setup() {
    assert_eq!(sound().check(), Ok(()));
}

#[test]
fn refuses_what_points_to_nothing() {
    use SetupError::Unknown;
    assert_eq!(
        refusal(|setup| setup.deposits[0].place = PlaceId::new(2)),
        Some(Unknown("a deposit"))
    );
    assert_eq!(
        refusal(|setup| setup.extractors[0].deposit = 1),
        Some(Unknown("an extractor"))
    );
    assert_eq!(
        refusal(|setup| setup.recipes[0].output.0 = good(2)),
        Some(Unknown("a recipe"))
    );
    assert_eq!(
        refusal(|setup| setup.factories[0].recipe = 1),
        Some(Unknown("a factory"))
    );
    assert_eq!(
        refusal(|setup| setup.ships[0].unload_at = PlaceId::new(2)),
        Some(Unknown("a ship"))
    );
}

#[test]
fn refuses_numbers_that_would_stop_or_fool_the_world() {
    use SetupError::OutOfBounds;
    assert_eq!(
        refusal(|setup| setup.places[0].at.x = FARTHEST + 1),
        Some(OutOfBounds("a place"))
    );
    assert_eq!(
        refusal(|setup| setup.extractors[0].cycle = 0),
        Some(OutOfBounds("an extractor"))
    );
    assert_eq!(
        refusal(|setup| setup.recipes[0].inputs.clear()),
        Some(OutOfBounds("a recipe"))
    );
    assert_eq!(
        refusal(|setup| setup.ships[0].speed = 0),
        Some(OutOfBounds("a ship"))
    );
    assert_eq!(
        refusal(|setup| setup.ships[0].unload_at = PlaceId::new(0)),
        Some(OutOfBounds("a ship"))
    );
}
