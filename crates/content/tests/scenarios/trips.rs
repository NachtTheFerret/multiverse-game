//! Ships go from place to place: nothing changes place without a trip.

use content::compile::{IdBook, compile};
use content::parse;
use content::world::populate;
use sim::catalog::Catalog;
use sim::id::{Id, RegionId};
use sim::region::entity::Entity;
use sim::region::{EntityError, Region};
use sim::time::{GameTime, SECONDS_PER_DAY};

const WORLD: &str = r#"
[rules]
speed = "speed"
levels = [16, 46, 71, 89]
resistance = 125
reactions = [-200, -150, -100, -50, 0, 50, 100, 150, 200]
max_intensity = 4
max_sensitivity = 2

[[property]]
name = "speed"
kind = "number"
carried_by = "body"
min = 0
max = 1000000
speed = 1000000

[[profile_type]]
name = "place"
properties = []
[[profile_type]]
name = "ship"
properties = ["speed"]
[[profile]]
name = "place"
type = "place"
[[profile]]
name = "ship"
type = "ship"
values = { speed = { base = 1000 } }

# Two ports 240 000 km apart, and a planet that turns, 100 000 km from the star.
[[entity]]
name = "star"
profile = "place"
[[entity]]
name = "west"
profile = "place"
orbit = { around = "star", distance = 120000, angle = 180 }
[[entity]]
name = "east"
profile = "place"
orbit = { around = "star", distance = 120000 }
[[entity]]
name = "planet"
profile = "place"
orbit = { around = "star", distance = 100000, days = 40 }
[[entity]]
name = "ship"
profile = "ship"
location = "west"
[[entity]]
name = "sailor"
profile = "place"
location = "ship"
"#;

struct Played {
    catalog: Catalog,
    region: Region,
}

impl Played {
    fn new() -> Self {
        let file = parse(WORLD).expect("well written");
        let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
        let mut region = Region::new(RegionId::default(), GameTime::START);
        populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
        Self { catalog, region }
    }

    fn id(&self, name: &str) -> Id<Entity> {
        let mut all = self.region.entities();
        let found = all.find(|entity| entity.name.as_deref() == Some(name));
        found.expect("a named entity").id
    }

    fn send(&mut self, who: &str, to: &str, day: u64) -> Result<u64, EntityError> {
        let (who, to) = (self.id(who), self.id(to));
        let now = date(day);
        let arrives = self.region.set_out(&self.catalog, who, to, now)?;
        Ok(arrives.seconds() - now.seconds())
    }

    fn beat(&mut self, day: u64) {
        let now = date(day);
        self.region
            .beat(&self.catalog, now, 1)
            .expect("a sound region");
    }

    fn place_of(&self, name: &str) -> Option<Id<Entity>> {
        let found = self.region.entity(self.id(name)).expect("known");
        found.located_in_id
    }

    fn x(&self, name: &str, seconds: u64) -> i64 {
        let at = GameTime::from_seconds(seconds);
        let found = self.region.position(self.id(name), at);
        found.expect("known").x
    }
}

fn date(day: u64) -> GameTime {
    GameTime::from_seconds(day * SECONDS_PER_DAY)
}

// 240 000 km at 1 000 km/h: ten days.
const CROSSING: u64 = 10 * SECONDS_PER_DAY;

#[test]
fn takes_the_time_its_speed_needs_and_carries_who_is_aboard() {
    let mut played = Played::new();

    let lasts = played.send("ship", "east", 0).expect("a free way");
    let halfway = CROSSING / 2;

    assert_eq!(lasts, CROSSING);
    assert_eq!(played.place_of("ship"), None);
    assert_eq!(played.x("ship", halfway), 0);
    assert_eq!(played.x("sailor", halfway), 0);
    assert_eq!(played.place_of("sailor"), Some(played.id("ship")));
}

#[test]
fn arrives_on_the_day_it_is_due_and_goes_back() {
    let mut played = Played::new();
    played.send("ship", "east", 0).expect("a free way");

    played.beat(9);
    assert_eq!(played.place_of("ship"), None);
    played.beat(10);
    assert_eq!(played.place_of("ship"), Some(played.id("east")));
    assert_eq!(played.send("ship", "west", 10), Ok(CROSSING));
    played.beat(20);
    assert_eq!(played.place_of("ship"), Some(played.id("west")));
}

#[test]
fn aims_where_a_moving_destination_will_be() {
    let mut played = Played::new();

    let lasts = played.send("ship", "planet", 0).expect("a free way");

    let there = played.x("planet", lasts);
    assert!((played.x("ship", lasts) - there).abs() < 1_000, "{there}");
    assert_ne!(there, played.x("planet", 0));
}

#[test]
fn replays_the_same_trip() {
    let mut first = Played::new();
    let mut second = Played::new();

    assert_eq!(
        first.send("ship", "planet", 0),
        second.send("ship", "planet", 0)
    );
    let ship = first.id("ship");
    assert_eq!(first.region.trip(ship), second.region.trip(ship));
}

#[test]
fn refuses_what_cannot_set_out_and_moving_what_is_under_way() {
    let mut played = Played::new();
    let (ship, west) = (played.id("ship"), played.id("west"));
    let sailor = played.id("sailor");

    assert_eq!(
        played.send("ship", "west", 0),
        Err(EntityError::AlreadyThere(ship))
    );
    assert_eq!(
        played.send("ship", "sailor", 0),
        Err(EntityError::InsideItself(ship))
    );
    assert_eq!(
        played.send("sailor", "east", 0),
        Err(EntityError::CannotTravel(sailor))
    );
    played.send("ship", "east", 0).expect("a free way");
    assert_eq!(
        played.send("ship", "west", 1),
        Err(EntityError::Travelling(ship))
    );
    assert_eq!(
        played.region.set_location(ship, Some(west)),
        Err(EntityError::Travelling(ship))
    );
    assert_eq!(
        played.region.set_orbit(ship, None),
        Err(EntityError::Travelling(ship))
    );
}
