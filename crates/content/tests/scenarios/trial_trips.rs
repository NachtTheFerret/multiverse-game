//! The trips of the trial world last, in real time, what the owner asked for, a year of the
//! game being a week.

use content::compile::{IdBook, compile};
use content::parse;
use content::world::populate;
use sim::catalog::Catalog;
use sim::id::RegionId;
use sim::region::Region;
use sim::time::{GameTime, SECONDS_PER_DAY};
use sim::world::World;

// A week of real time for the 364 days of a year of the game.
const GAME_SECONDS_A_REAL_MINUTE: u64 = 364 * SECONDS_PER_DAY / (7 * 24 * 60);

// The real minutes a shuttle of the trial world takes from one of its places to another.
fn minutes(from: &str, to: &str) -> u64 {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/trial");
    let mut file = content::read_folder(&folder).expect("the trial content");
    let ship = format!(
        "[[entity]]\nname = \"ferry\"\nprofile = \"Navette\"\nlocation = \"{from}\"\ngoing = \"{to}\"\n"
    );
    file.append(parse(&ship).expect("well written"));
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
    let ferry = region
        .entities()
        .find(|entity| entity.name.as_deref() == Some("ferry"))
        .expect("the ferry");
    let trip = region.trip(ferry.id).expect("under way");
    (trip.arrives.seconds() - trip.departs.seconds()) / GAME_SECONDS_A_REAL_MINUTE
}

#[test]
fn crosses_between_planets_in_one_to_two_hours() {
    let taken = minutes("Station d'essai", "Planète d'essai");
    assert!((60..=130).contains(&taken), "{taken} minutes");
}

#[test]
fn reaches_the_moon_of_a_planet_in_a_few_minutes() {
    let taken = minutes("Planète d'essai", "Lune d'essai");
    assert!((2..=10).contains(&taken), "{taken} minutes");
}

// The trial world as it is written.
fn trial() -> (Catalog, World) {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/trial");
    let file = content::read_folder(&folder).expect("the trial content");
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut world = World::new(1);
    let region = world.region_mut(RegionId::default());
    populate(&file, &catalog, region, GameTime::START).expect("a sound world");
    (catalog, world)
}

#[test]
fn sends_the_courier_and_the_freighter_on_their_way() {
    let (_, world) = trial();
    let region = world.region(RegionId::default()).expect("a region");
    for name in ["Courrier d'essai", "Cargo d'essai"] {
        let ship = region.entities().find(|e| e.name.as_deref() == Some(name));
        let ship = ship.expect("written");
        assert!(region.trip(ship.id).is_some(), "{name} stayed");
    }
}

#[test]
fn does_not_send_the_freighter_to_a_planet_too_small_for_it() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/trial");
    let mut file = content::read_folder(&folder).expect("the trial content");
    let ship = "[[entity]]\nname = \"hauler\"\nprofile = \"Cargo\"\nlocation = \"Lune d'essai\"\ngoing = \"Planète d'essai\"\n";
    file.append(parse(ship).expect("well written"));
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
    let hauler = region
        .entities()
        .find(|entity| entity.name.as_deref() == Some("hauler"))
        .expect("the hauler");
    assert!(region.trip(hauler.id).is_none());
}

#[test]
fn takes_years_and_not_days_to_give_a_visitor_the_garrison_spirit() {
    let (catalog, mut world) = trial();
    let spirit = catalog.properties().find(|p| p.name == "Esprit militaire");
    let spirit = spirit.expect("written").id;
    // Ilse lives in the calm district of the temple and is lodged in the military one.
    let region = world.region_mut(RegionId::default());
    let found = |name: &str| {
        let entity = region.entities().find(|e| e.name.as_deref() == Some(name));
        entity.expect("written").id
    };
    let (ilse, garrison) = (found("Ilse"), found("Quartier d'essai"));
    region.set_location(ilse, Some(garrison)).expect("a place");
    let read = |world: &World| {
        let region = world.region(RegionId::default()).expect("a region");
        let value = region.resolve(&catalog, ilse, spirit).expect("readable");
        value.value.thousandths() / 1000
    };

    for _ in 0..3 {
        world.pass_day(&catalog).expect("a sound world");
    }
    let after_days = read(&world);
    for _ in 0..3 * 364 {
        world.pass_day(&catalog).expect("a sound world");
    }
    let after_years = read(&world);

    assert!(after_days < 10, "{after_days} after three days");
    assert!(after_years > 40, "{after_years} after three years");
}

#[test]
fn notes_the_arrival_of_the_trial_ships() {
    let (catalog, mut world) = trial();
    for _ in 0..30 {
        world.pass_day(&catalog).expect("a sound world");
    }
    let region = world.region(RegionId::default()).expect("a region");
    let noted = region
        .facts()
        .filter_map(|fact| catalog.profile(fact.act_profile_id))
        .any(|act| act.name == "Arrivée");
    assert!(noted);
}

#[test]
fn drops_out_of_cruise_the_ships_whose_shield_would_be_down_and_not_the_courier() {
    let (_, world) = trial();
    let region = world.region(RegionId::default()).expect("a region");
    // The longest a ship spends at ordinary speed in one go, in hours of the game.
    let slow = |name: &str| {
        let ship = region.entities().find(|e| e.name.as_deref() == Some(name));
        let trip = region.trip(ship.expect("written").id).expect("under way");
        let ordinary = trip.stages.iter().filter(|stage| stage.danger == 1);
        ordinary
            .map(|stage| stage.seconds / 3_600)
            .max()
            .unwrap_or(0)
    };

    assert!(slow("Navette d'essai") >= 8, "{}", slow("Navette d'essai"));
    assert!(slow("Courrier d'essai") < 8, "{}", slow("Courrier d'essai"));
    assert!(slow("Cargo d'essai") >= 8, "{}", slow("Cargo d'essai"));
}
