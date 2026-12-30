//! Ships go from place to place: nothing changes place without a trip.

use content::compile::{IdBook, compile};
use content::parse;
use content::world::populate;
use sim::catalog::Catalog;
use sim::catalog::records::Property;
use sim::id::{Id, RegionId};
use sim::photo::{load, take};
use sim::region::entity::Entity;
use sim::region::{Access, EntityError, Region, Way};
use sim::time::{GameTime, SECONDS_PER_DAY};
use sim::value::Value;
use sim::world::World;

const WORLD: &str = r#"
[rules]
speed = "speed"
sorting_days = 1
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

[[property]]
name = "anger"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 4
splits_groups = true

[[tag]]
name = "guild"
[[profile]]
name = "member"
type = "ship"
parent = "ship"
tags = [{ tag = "guild" }]

[[profile_type]]
name = "place"
properties = []
[[profile_type]]
name = "ship"
properties = ["speed", "anger"]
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

#[derive(Clone)]
struct Played {
    catalog: Catalog,
    region: Region,
}

impl Played {
    fn new() -> Self {
        Self::with("")
    }

    fn with(more: &str) -> Self {
        let file = parse(&[&world(), more].concat()).expect("well written");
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

    fn speed(&self) -> Id<Property> {
        let mut all = self.catalog.properties();
        all.find(|row| row.name == "speed").expect("a speed").id
    }

    fn send(&mut self, who: &str, to: &str, day: u64) -> Result<u64, EntityError> {
        let (who, to) = (self.id(who), self.id(to));
        let now = date(day);
        let arrives = self.region.set_out(&self.catalog, who, to, now)?;
        Ok(arrives.seconds() - now.seconds())
    }

    fn beat_with(&mut self, day: u64, seed: u64) {
        let now = date(day);
        let found = self.region.beat(&self.catalog, now, seed);
        found.expect("a sound region");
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

fn world() -> String {
    WORLD.to_owned()
}

// The same world, its captains bowing their ways.
fn drawn(speed: u64) -> Played {
    let file = world()
        .replacen(
            "resistance = 125",
            "resistance = 125\nways = { margin = [10, 10], bulge = 20 }",
            1,
        )
        .replacen("base = 1000 }", &format!("base = {speed} }}"), 1);
    let file = parse(&file).expect("well written");
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
    Played { catalog, region }
}

// How long the trip lasts, and how long the flying of its way takes.
fn flown(played: &mut Played, to: &str) -> (u64, u64) {
    let lasts = played.send("ship", to, 0).expect("a free way");
    let trip = played.region.trip(played.id("ship")).expect("under way");
    (lasts, trip.legs.last().expect("a drawn way").after)
}

#[test]
fn arrives_as_its_drawn_way_ends_at_a_place_that_stays() {
    // Ten days of straight line, and a quarter of an hour.
    for speed in [1_000, 1_000_000] {
        let (lasts, way) = flown(&mut drawn(speed), "east");
        assert_eq!(lasts, way);
    }
}

#[test]
fn waits_next_to_nothing_for_a_place_that_moves() {
    // The planet goes slower than the first, faster than the second: aimed, then searched.
    for speed in [1_000_000, 500] {
        let (lasts, way) = flown(&mut drawn(speed), "planet");
        assert!(way <= lasts && lasts - way <= way / 100, "{way} {lasts}");
    }
}

// The straight line from the start to where the planet then is, over the time taken.
fn assert_flies_at(played: &Played, lasts: u64, speed: u64) {
    let ship = played.id("ship");
    let trip = played.region.trip(ship).expect("under way");
    let square = |a: i64, b: i64| u128::from(a.abs_diff(b)).pow(2);
    let metres = (square(trip.from.x, trip.toward.x) + square(trip.from.y, trip.toward.y)).isqrt();
    let flown = u64::try_from(metres * 3_600).expect("short") / lasts;
    let wanted = speed * 1_000;
    assert!(flown <= wanted && flown > wanted - wanted / 100, "{flown}");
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

    assert_flies_at(&played, lasts, 1_000);
}

// The planet goes some 650 km/h: a slower ship meets it all the same, at its own speed.
#[test]
fn meets_a_destination_faster_than_itself() {
    let mut played = Played::new();
    let (ship, speed) = (played.id("ship"), played.speed());
    let slow = Value::from_points(200).expect("small");
    played
        .region
        .set_own_base(&played.catalog, ship, speed, slow)
        .expect("within the limits");

    let lasts = played.send("ship", "planet", 0).expect("a free way");

    assert_flies_at(&played, lasts, 200);
}

#[test]
fn stays_with_its_destination_between_arrival_and_beat() {
    let mut played = Played::new();
    let lasts = played.send("ship", "planet", 0).expect("a free way");

    let later = lasts + 3_600;

    assert_eq!(played.x("ship", later), played.x("planet", later));
}

#[test]
fn refuses_two_ships_going_into_each_other() {
    let mut played =
        Played::with("[[entity]]\nname = \"other\"\nprofile = \"ship\"\nlocation = \"east\"\n");
    let other = played.id("other");
    played.send("ship", "other", 0).expect("a free way");

    assert_eq!(
        played.send("other", "ship", 0),
        Err(EntityError::InsideItself(other))
    );
    let ship = played.id("ship");
    assert_eq!(
        played.region.set_location(other, Some(ship)),
        Err(EntityError::InsideItself(other))
    );
}

// Two crews alike, living at one place: on the way, they stay two, and one divided stays one.
#[test]
fn neither_merges_nor_splits_a_group_on_the_way() {
    let crew = |name: &str| {
        format!(
            "[[entity]]\nname = \"{name}\"\nprofile = \"ship\"\nhome = \"star\"\n\
             location = \"west\"\ngoing = \"east\"\nheadcount = 10\n"
        )
    };
    let divided = "[[entity]]\nname = \"torn\"\nprofile = \"ship\"\nlocation = \"west\"\n\
         going = \"east\"\nheadcount = 100\nspread = { anger = { \"-2\" = 40, \"2\" = 40 } }\n";
    let mut played = Played::with(&[crew("first"), crew("second"), divided.to_owned()].concat());
    let count = |played: &Played| played.region.entities().count();
    let before = count(&played);
    let crews = [played.id("first"), played.id("second")];

    for day in 1..10 {
        played.beat(day);
    }
    assert_eq!(count(&played), before);
    // Arrived, the two crews make one.
    for day in 10..400 {
        played.beat(day);
    }
    let ended = |id| played.region.entity(id).expect("known").ended_at.is_some();
    assert_eq!(crews.map(ended).iter().filter(|&&gone| gone).count(), 1);
}

#[test]
fn keeps_a_trip_through_a_photo() {
    let file = parse(&world()).expect("well written");
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut world = World::new(1);
    let region = world.region_mut(RegionId::default());
    populate(&file, &catalog, region, GameTime::START).expect("a sound world");
    let ship = region
        .entities()
        .find(|e| e.name.as_deref() == Some("ship"));
    let (ship, to) = {
        let ship = ship.expect("a ship").id;
        let east = region
            .entities()
            .find(|e| e.name.as_deref() == Some("east"));
        (ship, east.expect("a port").id)
    };
    region
        .set_out(&catalog, ship, to, GameTime::START)
        .expect("a free way");
    let trip = region.trip(ship).cloned();

    let loaded = load(&take(&world)).expect("a photo");

    let kept = loaded.region(RegionId::default()).expect("the region");
    assert_eq!(kept.trip(ship).cloned(), trip);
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

#[test]
fn follows_the_group_that_stays_when_its_destination_merges() {
    let one = |name: &str, more: &str| {
        format!("[[entity]]\nname = \"{name}\"\nprofile = \"ship\"\nlocation = \"east\"\n{more}")
    };
    let fleets = ["first", "second"].map(|name| one(name, "headcount = 10\n"));
    let scout = |name: &str, to: &str| {
        format!(
            "[[entity]]\nname = \"{name}\"\nprofile = \"ship\"\nlocation = \"west\"\ngoing = \"{to}\"\n"
        )
    };
    let scouts = [scout("one", "first"), scout("two", "second")];
    let mut played = Played::with(&[fleets.concat(), scouts.concat()].concat());

    played.beat(1);
    played.beat(30);

    let there = [played.place_of("one"), played.place_of("two")];
    assert_eq!(there[0], there[1]);
    let stays = there[0].expect("arrived");
    assert_eq!(played.region.entity(stays).expect("known").ended_at, None);
}

// With an orbit, only its place says where the station is: that must not loop either.
#[test]
fn refuses_to_put_a_station_aboard_the_ship_heading_to_it() {
    let mut played = Played::with(
        "[[entity]]\nname = \"station\"\nprofile = \"place\"\norbit = { around = \"star\", distance = 130000 }\n",
    );
    let (station, ship) = (played.id("station"), played.id("ship"));
    played.send("ship", "station", 0).expect("a free way");

    assert_eq!(
        played.region.set_location(station, Some(ship)),
        Err(EntityError::InsideItself(station))
    );
}

// The ship is in the west port; the east port is shut as written.
fn shut_east(access: &str) -> Played {
    Played::with(&format!(
        "[[entity]]\nname = \"inn\"\nprofile = \"place\"\nlocation = \"east\"\n{access}\n"
    ))
}

#[test]
fn keeps_out_of_a_closed_place_and_of_what_it_holds() {
    let mut played = shut_east("access = \"closed\"");
    let inn = played.id("inn");

    assert_eq!(played.send("ship", "inn", 0), Err(EntityError::Shut(inn)));
    assert_eq!(played.send("ship", "east", 0), Ok(CROSSING));
}

#[test]
fn lets_the_tag_through_where_a_place_is_reserved() {
    let reserved = "access = \"reserved\"\npass_tag = \"guild\"";
    let member = "[[entity]]\nname = \"courier\"\nprofile = \"member\"\nlocation = \"west\"\n";
    let mut played = Played::with(&format!(
        "[[entity]]\nname = \"hall\"\nprofile = \"place\"\nlocation = \"east\"\n{reserved}\n{member}"
    ));
    let hall = played.id("hall");

    assert_eq!(played.send("ship", "hall", 0), Err(EntityError::Shut(hall)));
    played.send("courier", "hall", 0).expect("of the guild");
}

#[test]
fn does_not_let_out_of_a_closed_place() {
    let mut played = Played::new();
    let west = played.id("west");
    played
        .region
        .set_access(west, Some(Access::Closed))
        .expect("a place");

    assert_eq!(played.send("ship", "east", 0), Err(EntityError::Shut(west)));
    assert_eq!(played.region.set_access(west, None), Ok(()));
    played.send("ship", "east", 0).expect("open again");
    assert_eq!(played.place_of("ship"), None);
}

#[test]
fn waits_at_a_door_shut_on_the_way_until_it_opens_or_turns_back() {
    let mut played = Played::new();
    let east = played.id("east");
    played.send("ship", "east", 0).expect("a free way");
    let close = |played: &mut Played, access| {
        played.region.set_access(east, access).expect("a place");
    };
    close(&mut played, Some(Access::Closed));

    played.beat(11);
    assert_eq!(played.place_of("ship"), None);
    close(&mut played, None);
    played.beat(12);
    assert_eq!(played.place_of("ship"), Some(east));
}

// Two rooms of one town, the ship in the first.
fn town(access: &str) -> Played {
    Played::with(&format!(
        "[[entity]]\nname = \"town\"\nprofile = \"place\"\n{access}\n\
         [[entity]]\nname = \"home\"\nprofile = \"place\"\nlocation = \"town\"\n\
         [[entity]]\nname = \"shop\"\nprofile = \"place\"\nlocation = \"town\"\n\
         [[entity]]\nname = \"cart\"\nprofile = \"ship\"\nlocation = \"home\"\n\
         [[way]]\nbetween = [\"home\", \"shop\"]\nmetres = 2000000\n"
    ))
}

#[test]
fn counts_the_places_around_a_place() {
    let mut closed = town("access = \"closed\"");
    let town_id = closed.id("town");

    // Inside the town, one moves freely; neither in from outside nor out of it.
    closed.send("cart", "shop", 0).expect("inside");
    assert_eq!(
        closed.send("ship", "shop", 0),
        Err(EntityError::Shut(town_id))
    );
    closed.beat(1);
    assert_eq!(closed.place_of("cart"), Some(closed.id("shop")));
    assert_eq!(
        closed.send("cart", "east", 1),
        Err(EntityError::Shut(town_id))
    );
}

#[test]
fn keeps_no_one_in_where_a_place_is_reserved() {
    let mut reserved = town("access = \"reserved\"\npass_tag = \"guild\"");

    reserved.send("cart", "east", 0).expect("leaving is free");
}

#[test]
fn turns_back_the_way_it_came_from_a_door_shut_on_the_way() {
    let mut played = town("");
    let (home, shop, town_id) = (played.id("home"), played.id("shop"), played.id("town"));
    let cart = played.id("cart");
    let there = played.send("cart", "shop", 0).expect("by the road");
    let shut = Way {
        metres: Some(2_000_000),
        seconds: None,
        access: Some(Access::Closed),
        ..Way::default()
    };
    played
        .region
        .set_way(home, shop, Some(shut))
        .expect("two places");
    played
        .region
        .set_access(town_id, Some(Access::Closed))
        .expect("a place");

    played.beat(1);
    assert_eq!(played.place_of("cart"), None);
    // Neither round the shut way nor anywhere else: it waits, or goes back.
    for to in ["shop", "east"] {
        assert_eq!(
            played.send("cart", to, 1),
            Err(EntityError::Travelling(cart))
        );
    }
    assert_eq!(played.send("cart", "home", 1), Ok(there));
    played.beat(2);
    assert_eq!(played.place_of("cart"), Some(home));
}

#[test]
fn takes_the_length_or_the_time_of_a_way() {
    let way = |more: &str| format!("[[way]]\nbetween = [\"west\", \"east\"]\n{more}\n");

    let mut road = Played::with(&way("metres = 5000000"));
    let mut portal = Played::with(&way("seconds = 60"));
    let mut shut = Played::with(&way("access = \"closed\""));
    let east = shut.id("east");

    assert_eq!(road.send("ship", "east", 0), Ok(5 * 3_600));
    assert_eq!(portal.send("ship", "east", 0), Ok(60));
    assert_eq!(shut.send("ship", "east", 0), Err(EntityError::Shut(east)));
}

#[test]
fn can_turn_round_again_when_the_way_back_shuts_too() {
    let mut played = Played::new();
    let (west, east) = (played.id("west"), played.id("east"));
    let shut = |played: &mut Played, place, access| {
        played.region.set_access(place, access).expect("a place");
    };
    played.send("ship", "east", 0).expect("a free way");
    shut(&mut played, east, Some(Access::Closed));
    played.beat(11);
    played.send("ship", "west", 11).expect("back");
    shut(&mut played, west, Some(Access::Closed));
    shut(&mut played, east, None);

    played.beat(30);
    played.send("ship", "east", 30).expect("round again");
    played.beat(50);

    assert_eq!(played.place_of("ship"), Some(east));
}

#[test]
fn arrives_though_the_place_it_left_closes_behind_it() {
    let mut played = town("");
    let (town_id, east) = (played.id("town"), played.id("east"));
    played.send("cart", "east", 0).expect("open");
    played
        .region
        .set_access(town_id, Some(Access::Closed))
        .expect("a place");

    played.beat(30);

    assert_eq!(played.place_of("cart"), Some(east));
}

#[test]
fn never_makes_one_of_a_shut_group_or_of_a_ways_end() {
    let crew = |name: &str, more: &str| {
        format!(
            "[[entity]]\nname = \"{name}\"\nprofile = \"ship\"\nlocation = \"east\"\nheadcount = 10\n{more}"
        )
    };
    let shut = [crew("first", ""), crew("second", "access = \"closed\"\n")];
    let joined = [
        crew("first", ""),
        crew("second", "[[way]]\nbetween = [\"second\", \"west\"]\n"),
    ];

    let stormy = [
        crew("first", ""),
        crew(
            "second",
            "[[zone]]\naround = \"second\"\nouter = 10\npace = 50\n",
        ),
    ];

    for crews in [shut, joined, stormy] {
        let mut played = Played::with(&crews.concat());
        played.beat(1);
        let second = played.region.entity(played.id("second")).expect("known");
        let first = played.region.entity(played.id("first")).expect("known");
        assert_eq!((first.ended_at, second.ended_at), (None, None));
    }
}

#[test]
fn can_turn_back_to_a_group_that_merged_behind_it() {
    let fleet = |name: &str| {
        format!(
            "[[entity]]\nname = \"{name}\"\nprofile = \"ship\"\nlocation = \"west\"\nheadcount = 10\n"
        )
    };
    let scout = "[[entity]]\nname = \"scout\"\nprofile = \"ship\"\nlocation = \"second\"\ngoing = \"east\"\n";
    let mut played = Played::with(&[fleet("first"), fleet("second"), scout.to_owned()].concat());

    played.beat(1);

    let from = played
        .region
        .trip(played.id("scout"))
        .expect("under way")
        .from_id;
    let kept = played
        .region
        .entity(from.expect("left a place"))
        .expect("known");
    assert_eq!(kept.ended_at, None);
}

// A zone around the star, on the straight line between the two ports.
fn around_star(zone: &str) -> Played {
    Played::with(&format!("[[zone]]\naround = \"star\"\n{zone}\n"))
}

// The nearest the ship comes to the star, in kilometres, an hour at a time.
fn nearest(played: &Played, lasts: u64) -> u64 {
    let ship = played.id("ship");
    let at = |seconds| {
        let at = GameTime::from_seconds(seconds);
        let found = played.region.position(ship, at).expect("known");
        (found.x.unsigned_abs().pow(2) + found.y.unsigned_abs().pow(2)).isqrt() / 1_000
    };
    (0..=lasts).step_by(3_600).map(at).min().expect("a trip")
}

const HOUR: u64 = 3_600;

#[test]
fn is_slowed_where_a_zone_slows() {
    let mut played = around_star("outer = 30000\npace = 50");

    let lasts = played.send("ship", "east", 0).expect("slowly");

    // 60 000 km at half speed: sixty hours more, to the size of a piece of the path.
    let more = lasts - CROSSING;
    assert!(more.abs_diff(60 * HOUR) < 2 * HOUR, "{more}");
    assert!(
        played.x("ship", CROSSING / 2) < 0,
        "behind where it would be"
    );
}

#[test]
fn is_slowed_less_by_what_eases_the_zone() {
    let mut played = around_star("outer = 30000\npace = 50\neased_by = \"speed\"");

    // The speed of the ship is far past a hundred: it takes all the slowing off.
    let lasts = played.send("ship", "east", 0).expect("eased");

    assert!(lasts.abs_diff(CROSSING) < HOUR, "{lasts}");
}

#[test]
fn curves_around_what_lets_no_one_through() {
    let mut played = around_star("outer = 30000\npace = 0");

    let lasts = played.send("ship", "east", 0).expect("round it");

    assert!(lasts > CROSSING, "{lasts}");
    // A gentle curve: clear of the zone, and not far from it.
    let nearest = nearest(&played, lasts);
    assert!((30_000..45_000).contains(&nearest), "{nearest}");
    played.beat(1 + lasts / SECONDS_PER_DAY);
    assert_eq!(played.place_of("ship"), Some(played.id("east")));
}

#[test]
fn stays_when_no_curve_goes_through() {
    // A ring around the destination, the ship outside it.
    let mut ringed =
        Played::with("[[zone]]\naround = \"east\"\ninner = 60000\nouter = 80000\npace = 0\n");
    let mut inside = around_star("outer = 130000\npace = 0");
    let (ship, west) = (ringed.id("ship"), ringed.id("west"));
    let east = ringed.id("east");

    assert_eq!(
        ringed.send("ship", "east", 0),
        Err(EntityError::NoWay(east))
    );
    assert_eq!(ringed.place_of("ship"), Some(west));
    assert_eq!(ringed.region.trip(ship), None);
    // Both ports are in it: it may get out, not end there.
    assert!(inside.send("ship", "east", 0).is_err());
}

#[test]
fn takes_a_storm_into_account_only_while_it_is_there() {
    let storm = |starts| format!("outer = 30000\npace = 0\nstarts = {starts}\nlasts = 3");
    // The ship is at the star on the fifth day.
    let mut before = around_star(&storm(0));
    let mut during = around_star(&storm(4));

    assert!(before.send("ship", "east", 0).expect("over by then") < CROSSING + HOUR);
    assert!(during.send("ship", "east", 0).expect("round it") > CROSSING + HOUR);
}

#[test]
fn gets_out_of_what_it_is_caught_in() {
    let mut played = around_star("outer = 120500\npace = 0");
    let far = "[[entity]]\nname = \"far\"\nprofile = \"place\"\norbit = { around = \"star\", distance = 200000, angle = 180 }\n";
    let mut out = Played::with(&format!(
        "{far}[[zone]]\naround = \"star\"\nouter = 130000\npace = 0\n"
    ));

    out.send("ship", "far", 0).expect("away from it");
    assert!(played.send("ship", "east", 0).is_err());
}

#[test]
fn never_ends_inside_a_zone_that_moves_with_its_destination() {
    let mut played = Played::with("[[zone]]\naround = \"planet\"\nouter = 20000\npace = 0\n");
    let planet = played.id("planet");

    assert_eq!(
        played.send("ship", "planet", 0),
        Err(EntityError::NoWay(planet))
    );
}

// A rock crosses the straight line while the ship does: where it is at departure says nothing.
#[test]
fn reads_a_moving_zone_where_it_is_when_it_gets_there() {
    let rock = |angle: u32| {
        format!(
            "[[entity]]\nname = \"rock\"\nprofile = \"place\"\norbit = {{ around = \"star\", distance = 60000, days = 20, angle = {angle} }}\n\
             [[zone]]\naround = \"rock\"\nouter = 15000\npace = 0\n"
        )
    };
    // The ship is 60 000 km before the star on the third day, when the rock at 180° began.
    let mut there_at_departure = Played::with(&rock(180));
    let mut there_on_the_way = Played::with(&rock(126));

    let clear = there_at_departure
        .send("ship", "east", 0)
        .expect("gone by then");
    let round = there_on_the_way.send("ship", "east", 0).expect("round it");

    assert!(clear < CROSSING + HOUR, "{clear}");
    assert!(round > CROSSING + HOUR, "{round}");
}

#[test]
fn keeps_the_slowest_of_two_zones_and_is_never_eased_through_a_wall() {
    let zones = "outer = 30000\npace = 25\n[[zone]]\naround = \"star\"\nouter = 30000\npace = 50";
    let mut slowed = around_star(zones);
    let mut walled = around_star("outer = 30000\npace = 0\neased_by = \"speed\"");

    let lasts = slowed.send("ship", "east", 0).expect("slowly");
    // 60 000 km at a quarter of the speed: 180 hours more.
    assert!(
        (lasts - CROSSING).abs_diff(180 * HOUR) < 6 * HOUR,
        "{lasts}"
    );
    let lasts = walled.send("ship", "east", 0).expect("round it");
    assert!(lasts > CROSSING + HOUR, "{lasts}");
}

#[test]
fn does_not_cross_a_zone_it_was_at_the_edge_of() {
    // The west port is just inside: it may not cut through the middle to the other side.
    let mut played = Played::with(
        "[[zone]]\naround = \"star\"\nouter = 120500\npace = 0\n\
         [[entity]]\nname = \"beyond\"\nprofile = \"place\"\norbit = { around = \"star\", distance = 200000 }\n",
    );

    let found = played.send("ship", "beyond", 0);

    if let Ok(lasts) = found {
        assert!(
            nearest(&played, lasts) >= 119_000,
            "{}",
            nearest(&played, lasts)
        );
    }
}

#[test]
fn keeps_zones_and_the_curve_through_a_photo() {
    let file = parse(
        &[
            &world(),
            "[[zone]]\naround = \"star\"\nouter = 30000\npace = 0\n",
        ]
        .concat(),
    )
    .expect("well written");
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut world = World::new(1);
    let region = world.region_mut(RegionId::default());
    populate(&file, &catalog, region, GameTime::START).expect("a sound world");
    let id = |region: &Region, name: &str| {
        let mut all = region.entities();
        all.find(|e| e.name.as_deref() == Some(name))
            .expect("named")
            .id
    };
    let (ship, east, star) = (id(region, "ship"), id(region, "east"), id(region, "star"));
    region
        .set_out(&catalog, ship, east, GameTime::START)
        .expect("round it");
    let (trip, zones) = (region.trip(ship).cloned(), region.zones(star).to_vec());

    let loaded = load(&take(&world)).expect("a photo");

    let kept = loaded.region(RegionId::default()).expect("the region");
    assert!(!trip.as_ref().expect("under way").legs.is_empty());
    assert_eq!(
        (kept.trip(ship).cloned(), kept.zones(star)),
        (trip, &zones[..])
    );
}

// Both sides of the wall go through, but the north one is slowed: the south one is taken.
#[test]
fn takes_the_quicker_side_round_a_wall() {
    let north = "[[entity]]\nname = \"cloud\"\nprofile = \"place\"\norbit = { around = \"star\", distance = 45000, angle = 90 }\n\
                 [[zone]]\naround = \"cloud\"\nouter = 20000\npace = 10\n";
    let mut played = Played::with(&format!(
        "[[zone]]\naround = \"star\"\nouter = 30000\npace = 0\n{north}"
    ));

    let lasts = played.send("ship", "east", 0).expect("round it");

    let ship = played.id("ship");
    let at = GameTime::from_seconds(lasts / 2);
    let middle = played.region.position(ship, at).expect("known");
    assert!(middle.y < -20_000_000, "{}", middle.y);
}

// The storm it left in stops, then comes back on it: it is not let through a second time.
#[test]
fn is_not_let_through_a_storm_that_comes_back_on_it() {
    let storm = "[[zone]]\naround = \"west\"\nouter = 100000\npace = 0\nlasts = 1\nevery = 2\n";
    let mut played = Played::with(storm);
    let east = played.id("east");

    assert_eq!(
        played.send("ship", "east", 0),
        Err(EntityError::NoWay(east))
    );
}

// A zone of danger around the star, which burns those it harms.
fn radiation(danger: u8, more: &str) -> Played {
    Played::with(&format!(
        "[[effect]]\nname = \"burn\"\nadd = {{ speed = -100 }}\n[[zone]]\naround = \"star\"\nouter = 30000\npace = 100\n\
         danger = {danger}\neffect = \"burn\"\n{more}"
    ))
}

fn burnt(played: &Played, name: &str) -> bool {
    let effects = played.region.effects(&played.catalog, played.id(name));
    !effects.expect("read").is_empty()
}

fn across(played: &mut Played) {
    let (ship, east) = (played.id("ship"), played.id("east"));
    played
        .region
        .set_out_across(&played.catalog, ship, east, date(0))
        .expect("at its own risk");
}

#[test]
fn takes_a_small_risk_and_goes_round_a_great_one() {
    let mut small = radiation(5, "");
    let mut great = radiation(6, "");
    let mut shielded = radiation(90, "eased_by = \"speed\"\n");

    assert_eq!(small.send("ship", "east", 0), Ok(CROSSING));
    assert!(great.send("ship", "east", 0).expect("round it") > CROSSING + HOUR);
    assert_eq!(shielded.send("ship", "east", 0), Ok(CROSSING));
}

#[test]
fn takes_the_risk_the_ship_itself_accepts() {
    let daring = "[[property]]\nname = \"daring\"\nkind = \"number\"\ncarried_by = \"mind\"\n\
                  min = 0\nmax = 100\nspeed = 100\n";
    // Without `accepted`, nothing is written for the ship.
    let accepting = |accepted: Option<u8>, danger: u8| {
        let written = accepted.map_or_else(String::new, |accepted| {
            format!(", daring = {{ base = {accepted} }}")
        });
        let world = world()
            .replace("sorting_days = 1", "sorting_days = 1\nrisk = \"daring\"")
            .replace(
                r#"properties = ["speed", "anger"]"#,
                r#"properties = ["speed", "anger", "daring"]"#,
            )
            .replace(
                "values = { speed = { base = 1000 } }",
                &format!("values = {{ speed = {{ base = 1000 }}{written} }}"),
            );
        let zone = format!(
            "[[effect]]\nname = \"burn\"\nadd = {{ speed = -100 }}\n[[zone]]\naround = \"star\"\n\
             outer = 30000\npace = 100\ndanger = {danger}\neffect = \"burn\"\n"
        );
        let file = parse(&[&world, daring, &zone].concat()).expect("well written");
        let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
        let mut region = Region::new(RegionId::default(), GameTime::START);
        populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
        Played { catalog, region }
    };

    assert_eq!(
        accepting(Some(60), 50).send("ship", "east", 0),
        Ok(CROSSING)
    );
    let careful = accepting(Some(0), 5)
        .send("ship", "east", 0)
        .expect("round it");
    assert!(careful > CROSSING + HOUR, "{careful}");
    // The risk of the world, then.
    assert_eq!(accepting(None, 5).send("ship", "east", 0), Ok(CROSSING));
}

#[test]
fn stays_when_no_path_is_under_the_risk_unless_ordered_to_cross() {
    let mut played = Played::with(
        "[[effect]]\nname = \"burn\"\nadd = { speed = -1 }\n[[zone]]\naround = \"east\"\nouter = 30000\npace = 100\ndanger = 50\neffect = \"burn\"\n",
    );
    let east = played.id("east");

    assert_eq!(
        played.send("ship", "east", 0),
        Err(EntityError::NoWay(east))
    );
    across(&mut played);
}

#[test]
fn harms_the_ship_and_those_aboard_who_spend_days_inside() {
    // Inside from about the fourth day to the sixth, at a certain risk.
    let mut played = radiation(100, "");
    across(&mut played);

    played.beat(1);
    assert!(!burnt(&played, "ship"));
    for day in 2..=8 {
        played.beat(day);
    }
    assert!(burnt(&played, "ship"));
    assert!(burnt(&played, "sailor"));
    assert!(!burnt(&played, "west"));
}

#[test]
fn harms_a_ship_at_rest_and_those_aboard_and_no_place() {
    let mut played = Played::with(
        "[[effect]]\nname = \"burn\"\nadd = { speed = -1 }\n[[zone]]\naround = \"west\"\nouter = 10\npace = 100\ndanger = 100\neffect = \"burn\"\n",
    );

    played.beat(1);

    assert!(burnt(&played, "ship"));
    assert!(burnt(&played, "sailor"));
    assert!(!burnt(&played, "west"));
}

#[test]
fn harms_a_ship_broken_down_with_no_speed_left() {
    let mut played = Played::with(
        "[[effect]]\nname = \"burn\"\nadd = { speed = -1 }\n[[zone]]\naround = \"west\"\nouter = 10\npace = 100\ndanger = 100\neffect = \"burn\"\n",
    );
    let (ship, speed) = (played.id("ship"), played.speed());
    played
        .region
        .set_own_base(&played.catalog, ship, speed, Value::ZERO)
        .expect("its own property");

    played.beat(1);

    assert!(burnt(&played, "ship"));
}

#[test]
fn draws_the_same_harm_again() {
    let harmed_on = || {
        let mut played = radiation(30, "");
        across(&mut played);
        (1..=10).find(|&day| {
            played.beat(day);
            burnt(&played, "ship")
        })
    };

    assert_eq!(harmed_on(), harmed_on());
}

// How many of 200 worlds have their ship harmed by the beats of those days.
fn harmed(zone: &str, around: &str, days: std::ops::RangeInclusive<u64>, leaves: u64) -> usize {
    let text = format!(
        "[[effect]]\nname = \"burn\"\nadd = {{ speed = -1 }}\n[[zone]]\naround = \"{around}\"\npace = 100\neffect = \"burn\"\n{zone}\n"
    );
    let mut fresh = Played::with(&text);
    let (ship, east) = (fresh.id("ship"), fresh.id("east"));
    let now = GameTime::from_seconds(leaves);
    fresh
        .region
        .set_out_across(&fresh.catalog, ship, east, now)
        .expect("at its own risk");
    (0..200)
        .filter(|&seed| {
            let mut played = fresh.clone();
            for day in days.clone() {
                played.beat_with(day, seed);
            }
            burnt(&played, "ship")
        })
        .count()
}

#[test]
fn draws_for_the_hours_spent_inside_and_no_others() {
    // Inside from six hours before the end of the fourth day: an eighth of a chance, not a half.
    let entering = harmed("outer = 30000\ndanger = 50", "star", 1..=4, 0);
    // Left at noon inside the zone: half the hours of the day.
    let leaving = harmed(
        "outer = 30000\ndanger = 100",
        "west",
        1..=1,
        SECONDS_PER_DAY / 2,
    );
    // Entered four hours into the last day: drawn before it arrives.
    let arriving = harmed("outer = 20000\ndanger = 100", "east", 1..=10, 0);

    assert!((10..45).contains(&entering), "{entering}");
    assert!((70..130).contains(&leaving), "{leaving}");
    assert!(arriving > 140, "{arriving}");
}

#[test]
fn draws_anew_each_day_and_for_each_seed() {
    let fifth = harmed("outer = 30000\ndanger = 50", "star", 5..=5, 0);
    let both = harmed("outer = 30000\ndanger = 50", "star", 5..=6, 0);

    assert!((70..130).contains(&fifth), "{fifth}");
    assert!(both > fifth + 25, "{fifth} {both}");
}

#[test]
fn draws_nothing_for_a_zone_that_is_not_there_or_fully_eased() {
    let away = harmed(
        "outer = 30000\ndanger = 100\nstarts = 100",
        "star",
        1..=10,
        0,
    );
    let eased = harmed(
        "outer = 30000\ndanger = 100\neased_by = \"speed\"",
        "star",
        1..=10,
        0,
    );

    assert_eq!((away, eased), (0, 0));
}

#[test]
fn harms_no_one_who_goes_by_a_way_of_its_own() {
    let way = "[[way]]\nbetween = [\"west\", \"east\"]\nseconds = 864000\n";
    let mut played = radiation(100, way);
    played.send("ship", "east", 0).expect("by the portal");

    for day in 1..=10 {
        played.beat(day);
    }

    assert!(!burnt(&played, "ship"));
}

// The ship eases by its speed, set to 30: 8 percent becomes 5.6, past the 5 accepted.
#[test]
fn eases_a_danger_without_rounding_it_away() {
    let mut played = radiation(8, "eased_by = \"speed\"\n");
    let (ship, speed) = (played.id("ship"), played.speed());
    let thirty = Value::from_points(30).expect("small");
    played
        .region
        .set_own_base(&played.catalog, ship, speed, thirty)
        .expect("within the limits");

    let lasts = played.send("ship", "east", 0).expect("round it");

    // At 30 km/h the straight line takes 8 000 hours.
    assert!(lasts > 8_100 * HOUR, "{lasts}");
}

#[test]
fn goes_round_a_danger_that_moves_with_its_destination() {
    let mut played = Played::with(
        "[[effect]]\nname = \"burn\"\nadd = { speed = -1 }\n[[zone]]\naround = \"planet\"\nouter = 20000\npace = 100\ndanger = 50\neffect = \"burn\"\n",
    );
    let planet = played.id("planet");

    assert_eq!(
        played.send("ship", "planet", 0),
        Err(EntityError::NoWay(planet))
    );
}

#[test]
fn refuses_a_danger_without_an_effect_and_the_reverse() {
    for zone in ["danger = 5", "effect = \"burn\""] {
        let text = format!(
            "{}[[effect]]\nname = \"burn\"\nadd = {{ speed = -1 }}\n[[zone]]\naround = \"star\"\nouter = 1\npace = 100\n{zone}\n",
            world()
        );
        let file = parse(&text).expect("well written");
        let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
        let mut region = Region::new(RegionId::default(), GameTime::START);

        let found = populate(&file, &catalog, &mut region, GameTime::START);

        assert!(found.is_err(), "{zone}");
    }
}

#[test]
fn refuses_an_accepted_risk_past_a_hundred_percent() {
    let text = world().replace("sorting_days = 1", "sorting_days = 1\naccepted_risk = 101");
    let file = parse(&text).expect("well written");

    assert!(compile(&file, &mut IdBook::default()).is_err());
}

// The same world, where ships push at one metre a second each second and take ten minutes to
// turn round.
fn with_thrust(more: &str) -> Played {
    let world = world()
        .replace(
            "sorting_days = 1",
            "sorting_days = 1\nacceleration = \"push\"\nturn = \"turn\"",
        )
        .replace(
            r#"properties = ["speed", "anger"]"#,
            r#"properties = ["speed", "anger", "push", "turn"]"#,
        )
        .replace(
            "values = { speed = { base = 1000 } }",
            "values = { speed = { base = 1000 }, push = { base = 1 }, turn = { base = 600 } }",
        );
    let numbers: String = ["push", "turn"]
        .iter()
        .map(|name| {
            format!(
                "[[property]]\nname = \"{name}\"\nkind = \"number\"\ncarried_by = \"body\"\n\
                 min = 0\nmax = 1000\nspeed = 1000\n"
            )
        })
        .collect();
    let file = parse(&[&world, &numbers, more].concat()).expect("well written");
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
    Played { catalog, region }
}

// 1 000 km/h is reached in 278 seconds, which pushing and braking add to the way. It turns
// round as it coasts.
const THRUST: u64 = 278;

#[test]
fn pushes_coasts_turns_round_and_brakes() {
    let mut played = with_thrust("");
    let mut plain = Played::new();

    let lasts = played.send("ship", "east", 0).expect("a free way");
    plain.send("ship", "east", 0).expect("a free way");

    assert_eq!(lasts, CROSSING + THRUST);
    // Still pushing, it is half as far as at full speed from the start.
    let pushed = played.x("ship", 278) - played.x("ship", 0);
    let flown = plain.x("ship", 278) - plain.x("ship", 0);
    assert!((flown / 2 - pushed).abs() <= 300, "{pushed} of {flown}");
    // Nearly stopped a second before: half a metre to go.
    assert!(played.x("ship", lasts) - played.x("ship", lasts - 1) <= 1);
}

#[test]
fn pushes_and_brakes_along_a_way_that_zones_slow() {
    let zone = "[[zone]]\naround = \"star\"\nouter = 30000\npace = 50\n";
    let mut played = with_thrust(zone);
    let mut plain = around_star("outer = 30000\npace = 50");

    let lasts = played.send("ship", "east", 0).expect("a free way");
    let without = plain.send("ship", "east", 0).expect("a free way");

    assert_eq!(lasts, without + THRUST);
    let middle = played.x("ship", lasts / 2);
    assert!((middle - plain.x("ship", without / 2)).abs() < 1_000_000);
}

#[test]
fn reaches_what_is_close_by_under_thrust() {
    let near = "[[entity]]\nname = \"dock\"\nprofile = \"place\"\n\
                orbit = { around = \"west\", distance = 1 }\n";
    let mut played = with_thrust(near);

    let lasts = played.send("ship", "dock", 0).expect("a short hop");

    assert!(lasts < 900, "{lasts}");
}

#[test]
fn is_there_at_once_between_two_places_of_a_moving_planet() {
    let places: String = ["yard", "inn"]
        .iter()
        .map(|name| {
            format!("[[entity]]\nname = \"{name}\"\nprofile = \"place\"\nlocation = \"planet\"\n")
        })
        .collect();
    let skiff = "[[entity]]\nname = \"skiff\"\nprofile = \"ship\"\nlocation = \"yard\"\n";
    let mut played = with_thrust(&[&places, skiff].concat());

    assert_eq!(played.send("skiff", "inn", 0), Ok(0));
}

// The same world, where ships can also cruise at 100 000 km/h, but not within reach of the bodies
// that say how far off they keep it.
fn cruising(reaches: &[(&str, u64)], more: &str) -> Played {
    cruising_with("", reaches, more)
}

// The same, the mode handling as `keys` say.
fn cruising_with(keys: &str, reaches: &[(&str, u64)], more: &str) -> Played {
    let mode = format!("modes = [{{ speed = \"cruise\", clear_of = \"reach\"{keys} }}]");
    let mut world = world()
        .replace("sorting_days = 1", &format!("sorting_days = 1\n{mode}"))
        .replace(
            r#"properties = ["speed", "anger"]"#,
            r#"properties = ["speed", "anger", "cruise"]"#,
        )
        .replace(
            "values = { speed = { base = 1000 } }",
            "values = { speed = { base = 1000 }, cruise = { base = 100000 } }",
        );
    for (body, reach) in reaches {
        let named = format!("name = \"{body}\"\nprofile = \"place\"");
        let kept = format!("{named}\nvalues = {{ reach = {reach} }}");
        world = world.replace(&named, &kept);
    }
    let numbers: String = ["cruise", "reach"]
        .iter()
        .map(|name| {
            format!(
                "[[property]]\nname = \"{name}\"\nkind = \"number\"\ncarried_by = \"body\"\n\
                 min = 0\nmax = 10000000\nspeed = 10000000\n"
            )
        })
        .collect();
    // A place carries how far off it keeps the mode.
    let world = world.replace(
        "name = \"place\"\nproperties = []",
        "name = \"place\"\nproperties = [\"reach\"]",
    );
    let file = parse(&[&world, &numbers, more].concat()).expect("well written");
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
    Played { catalog, region }
}

#[test]
fn leaves_at_its_ordinary_speed_then_cruises_then_comes_in() {
    let mut played = cruising(&[("west", 1_000), ("east", 2_000)], "");

    let lasts = played.send("ship", "east", 0).expect("a free way");

    // 1 000 km out and 2 000 km in at 1 000 km/h, 237 000 km at 100 000 km/h between them.
    assert!(lasts.abs_diff(3 * HOUR + 8_532) <= 5, "{lasts}");
    let start = played.x("ship", 0);
    assert!((played.x("ship", HOUR) - start - 1_000_000).abs() <= 1_000);
    assert!(played.x("ship", 2 * HOUR) - start > 100_000_000);
    assert_eq!(
        played
            .region
            .trip(played.id("ship"))
            .map(|t| t.stages.len()),
        Some(3)
    );
}

#[test]
fn goes_round_what_it_may_not_cruise_near_on_the_way() {
    let mut played = cruising(&[("star", 30_000)], "");

    let lasts = played.send("ship", "east", 0).expect("a free way");

    assert!(lasts < 4 * HOUR, "{lasts}");
    let star = played.id("star");
    let ship = played.id("ship");
    for second in (0..lasts).step_by(60) {
        let now = GameTime::from_seconds(second);
        let at = played.region.position(ship, now).expect("known");
        let middle = played.region.position(star, now).expect("known");
        let square = |a: i64, b: i64| u128::from(a.abs_diff(b)).pow(2);
        let off = (square(at.x, middle.x) + square(at.y, middle.y)).isqrt();
        assert!(off >= 29_500_000, "{off} at {second}");
    }
}

#[test]
fn keeps_to_its_ordinary_speed_when_cruising_is_no_quicker() {
    // Within reach of what it leaves all the way.
    let mut played = cruising(&[("west", 500_000)], "");

    assert_eq!(played.send("ship", "east", 0), Ok(CROSSING));
}

#[test]
fn keeps_a_chained_trip_through_a_photo() {
    let mut played = cruising(&[("west", 1_000), ("east", 2_000)], "");
    played.send("ship", "east", 0).expect("a free way");
    let mut world = World::new(1);
    *world.region_mut(RegionId::default()) = played.region.clone();

    let loaded = load(&take(&world)).expect("a photo");

    let ship = played.id("ship");
    let kept = loaded.region(RegionId::default()).expect("its region");
    assert_eq!(kept.trip(ship), played.region.trip(ship));
}

#[test]
fn pushes_brakes_and_turns_as_the_mode_says() {
    // Its own speed numbers serve as each: 1 000 m/s² of push, and 100 000 seconds to turn round.
    let reaches = [("west", 1_000), ("east", 2_000)];
    let pushing = ", acceleration = \"speed\"";
    let slow = format!("{pushing}, turn = \"cruise\"");
    let braking = format!("{slow}, front_braking = \"speed\"");
    let [at_once, pushed, turned, braked] = ["", pushing, &slow, &braking].map(|keys| {
        let mut played = cruising_with(keys, &reaches, "");
        played.send("ship", "east", 0).expect("a free way")
    });

    // 100 000 km/h at 1 000 m/s² is reached in 28 seconds.
    assert!(pushed.abs_diff(at_once + 28) <= 1, "{pushed} {at_once}");
    // Too long a turn for the way; what brakes in front spares it.
    assert!(turned > 100_000, "{turned}");
    assert!(braked.abs_diff(pushed) <= 1, "{braked} {pushed}");
}

// A moon on the way, 1 200 km off a port, that keeps the mode 500 km off.
#[test]
fn cruises_though_a_neighbour_of_an_end_keeps_the_mode_off_too() {
    for (port, angle) in [("west", 0), ("east", 180)] {
        let moon = format!(
            "[[entity]]\nname = \"moon\"\nprofile = \"place\"\nvalues = {{ reach = 500 }}\n\
             orbit = {{ around = \"{port}\", distance = 1200, angle = {angle} }}\n"
        );
        let mut played = cruising(&[("west", 1_000), ("east", 1_000)], &moon);

        let lasts = played.send("ship", "east", 0).expect("a free way");

        // Some 2 700 km at the ordinary speed, the rest cruising.
        assert!(lasts < 6 * HOUR, "{port} {lasts}");
    }
}

// A sun beside the port it leaves holds it in its reach, and a rock on the way turns the curve
// towards that sun.
#[test]
fn does_not_cruise_back_into_the_still_reach_it_left() {
    let bodies = "[[entity]]\nname = \"sun\"\nprofile = \"place\"\nvalues = { reach = 30000 }\n\
                  orbit = { around = \"west\", distance = 29000, angle = 90 }\n\
                  [[entity]]\nname = \"rock\"\nprofile = \"place\"\nvalues = { reach = 20000 }\n\
                  orbit = { around = \"west\", distance = 60000, angle = 355 }\n";
    let mut played = cruising(&[], bodies);

    let lasts = played.send("ship", "east", 0).expect("a free way");

    let (ship, sun) = (played.id("ship"), played.id("sun"));
    let stages = &played.region.trip(ship).expect("under way").stages;
    let cruise = stages.get(1).expect("a cruise");
    for second in (cruise.after..lasts).step_by(60) {
        let now = GameTime::from_seconds(second);
        let at = played.region.position(ship, now).expect("known");
        let middle = played.region.position(sun, now).expect("known");
        let square = |a: i64, b: i64| u128::from(a.abs_diff(b)).pow(2);
        let off = (square(at.x, middle.x) + square(at.y, middle.y)).isqrt();
        assert!(off >= 29_990_000, "{off} at {second}");
    }
}

// Two carts at home, one way to the shop that lets in one an hour, two hours long.
fn queued(way: &str) -> Played {
    Played::with(&format!(
        "[[effect]]\nname = \"jolt\"\nadd = {{ anger = -10 }}\n\
         [[entity]]\nname = \"home\"\nprofile = \"place\"\n\
         [[entity]]\nname = \"shop\"\nprofile = \"place\"\n\
         [[entity]]\nname = \"cart\"\nprofile = \"ship\"\nlocation = \"home\"\n\
         [[entity]]\nname = \"wain\"\nprofile = \"ship\"\nlocation = \"home\"\n\
         [[entity]]\nname = \"rider\"\nprofile = \"ship\"\nlocation = \"cart\"\n\
         [[way]]\nbetween = [\"home\", \"shop\"]\nmetres = 2000000\n{way}\n"
    ))
}

#[test]
fn has_each_wait_its_turn_at_a_full_way() {
    let mut played = queued("at_once = 1\ninterval = 3600");

    assert_eq!(played.send("cart", "shop", 0), Ok(7_200));
    // It waits at the door: what comes back is the date of its turn.
    assert_eq!(played.send("wain", "shop", 0), Ok(3_600));
    assert!(played.region.waits_at_a_way(played.id("wain")));
    played.beat(1);
    let wain = played.region.entity(played.id("wain")).expect("known");
    assert_eq!(wain.located_in_id, Some(played.id("shop")));
    // A day later no one is before it.
    assert_eq!(played.send("cart", "home", 1), Ok(7_200));
}

#[test]
fn harms_who_takes_a_dangerous_way_and_all_aboard() {
    let mut played = queued("chance = 100\neffect = \"jolt\"");
    let anger = |played: &Played, name: &str| {
        let property = played.catalog.properties().find(|row| row.name == "anger");
        let property = property.expect("written").id;
        let found = played
            .region
            .resolve(&played.catalog, played.id(name), property);
        found.expect("read").value
    };

    played.send("cart", "shop", 0).expect("by the road");
    assert_eq!(anger(&played, "cart"), Value::ZERO);
    played.beat(1);

    let hurt = Value::from_points(-10).expect("small");
    assert_eq!(anger(&played, "cart"), hurt);
    assert_eq!(anger(&played, "rider"), hurt);
    assert_eq!(anger(&played, "wain"), Value::ZERO);
}
