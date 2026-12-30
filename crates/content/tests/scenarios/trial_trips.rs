//! The trips of the trial world last, in real time, what the owner asked for, a year of the
//! game being a week.

use content::compile::{IdBook, compile};
use content::parse;
use content::world::populate;
use sim::id::RegionId;
use sim::region::Region;
use sim::time::{GameTime, SECONDS_PER_DAY};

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
