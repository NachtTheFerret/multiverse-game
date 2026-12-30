//! A shock is taken by the shield first and by the hull after it, the shield fills back, a hull
//! that is gone leaves the ship where it is, and a captain counts on their shield.

use content::compile::{IdBook, compile};
use content::parse;
use content::world::populate;
use sim::catalog::Catalog;
use sim::id::{Id, RegionId};
use sim::region::entity::Entity;
use sim::region::{Damage, EntityError, Region};
use sim::time::{GameTime, SECONDS_PER_DAY};
use sim::world::World;

// A ship at rest by a port, under a shower that strikes once a day.
const WORLD: &str = r#"
[rules]
speed = "speed"
protection = { hull = "hull", shield = "shield", recharge = "recharge" }
trip_acts = { harmed = "hurt", broken = "help" }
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
name = "hull"
kind = "number"
carried_by = "body"
min = 0
max = 1000
speed = 1000
[[property]]
name = "shield"
kind = "number"
carried_by = "body"
min = 0
max = 1000
speed = 1000
[[property]]
name = "recharge"
kind = "number"
carried_by = "body"
min = 0
max = 1000
speed = 1000
[[profile_type]]
name = "any"
properties = []
[[profile_type]]
name = "vessel"
properties = ["speed", "hull", "shield", "recharge"]
[[profile_type]]
name = "act"
properties = []
[[profile]]
name = "place"
type = "any"
[[profile]]
name = "ship"
type = "vessel"
values = { speed = { base = 1000 }, hull = { base = 100 }, shield = { base = 15 } }
[[profile]]
name = "act"
type = "act"
[[profile]]
name = "hurt"
type = "act"
parent = "act"
[[profile]]
name = "help"
type = "act"
parent = "act"

[[entity]]
name = "sun"
profile = "place"
[[entity]]
name = "port"
profile = "place"
orbit = { around = "sun", distance = 1000 }
[[entity]]
name = "boat"
profile = "ship"
location = "port"

[[effect]]
name = "dent"
add = { speed = -1 }
[[zone]]
around = "sun"
outer = 10000000
pace = 100
danger = 100
damage = 10
effect = "dent"
"#;

struct Played {
    catalog: Catalog,
    world: World,
}

impl Played {
    fn new(text: &str) -> Self {
        let file = parse(text).expect("the test content reads");
        let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
        let mut world = World::new(1);
        let region = world.region_mut(RegionId::default());
        populate(&file, &catalog, region, GameTime::START).expect("a sound world");
        Self { catalog, world }
    }

    fn days(&mut self, count: u32) {
        for _ in 0..count {
            self.world.pass_day(&self.catalog).expect("the day passes");
        }
    }

    fn region(&self) -> &Region {
        self.world.regions().next().expect("a system")
    }

    fn id(&self, name: &str) -> Id<Entity> {
        let found = self
            .region()
            .entities()
            .find(|entity| entity.name.as_deref() == Some(name));
        found.expect("written").id
    }

    // The hull lost and the shield spent, in points, and the times noted harmed.
    fn worn(&self) -> (u64, u64, usize) {
        let damage = self.region().damage(self.id("boat"));
        let damage = damage.copied().unwrap_or_default();
        let Damage { hull, shield, .. } = damage;
        (hull / 1_000, shield / 1_000, self.noted("hurt").len())
    }

    // Who was noted doing an act, and when.
    fn noted(&self, act: &str) -> Vec<(Id<Entity>, GameTime)> {
        let facts = self.region().facts().filter(|fact| {
            let profile = self.catalog.profile(fact.act_profile_id);
            profile.is_some_and(|profile| profile.name == act)
        });
        facts.map(|fact| (fact.actor_id, fact.at)).collect()
    }
}

#[test]
fn takes_each_shock_on_the_shield_and_what_is_past_it_on_the_hull() {
    let mut played = Played::new(WORLD);

    played.days(1);
    assert_eq!(played.worn(), (0, 10, 0));
    played.days(1);
    assert_eq!(played.worn(), (5, 15, 1));
    played.days(1);
    assert_eq!(played.worn(), (15, 15, 2));
}

#[test]
fn fills_the_shield_back_with_time() {
    let filled = WORLD.replace(
        "shield = { base = 15 }",
        "shield = { base = 15 }, recharge = { base = 10 }",
    );
    let mut played = Played::new(&filled);

    played.days(30);

    assert_eq!(played.worn(), (0, 10, 0));
}

#[test]
fn breaks_down_a_ship_whose_hull_is_gone() {
    let mut played = Played::new(&WORLD.replace("hull = { base = 100 }", "hull = { base = 5 }"));
    played.days(2);
    let (boat, sun) = (played.id("boat"), played.id("sun"));
    let now = played.world.now();
    let catalog = played.catalog;

    let region = played.world.region_mut(RegionId::default());
    let left = region.set_out(&catalog, boat, sun, now);

    assert_eq!(left, Err(EntityError::Broken(boat)));
    assert_eq!(region.damage(boat).map(|d| d.hull), Some(5_000));
}

#[test]
fn stops_where_it_is_a_ship_that_breaks_down_under_way() {
    let flying = WORLD
        .replace("hull = { base = 100 }, shield = { base = 15 }", "hull = { base = 5 }")
        .replace(
            "location = \"port\"",
            "location = \"port\"\ngoing = \"far\"\ncross = true\n[[entity]]\nname = \"far\"\nprofile = \"place\"\norbit = { around = \"sun\", distance = 1000000, angle = 180 }",
        );
    let mut played = Played::new(&flying);
    played.days(1);
    let boat = played.id("boat");
    let at = |played: &Played| {
        let now = played.world.now();
        played.region().position(boat, now).expect("somewhere")
    };
    let stopped = at(&played);

    played.days(100);

    assert_eq!(played.region().trip(boat), None);
    assert_eq!(at(&played), stopped);
    let far = played.id("far");
    let goal = played.region().position(far, played.world.now());
    assert_ne!(Ok(stopped), goal);
}

#[test]
fn leaves_where_it_was_going_a_ship_broken_by_the_shock_of_its_last_day() {
    // A trip of less than a day: the shocks of the day are drawn once it is there.
    let near = WORLD.replace("hull = { base = 100 }, shield = { base = 15 }", "hull = { base = 5 }")
        .replace(
            "location = \"port\"",
            "location = \"port\"\ngoing = \"near\"\ncross = true\n[[entity]]\nname = \"near\"\nprofile = \"place\"\norbit = { around = \"sun\", distance = 2000 }",
        );
    let mut played = Played::new(&near);

    played.days(2);

    let (boat, near) = (played.id("boat"), played.id("near"));
    let region = played.region();
    let held = region.entity(boat).expect("the boat").located_in_id;
    assert_eq!(held, Some(near));
    assert_eq!(
        region.damage(boat).map(|d| (d.broken, d.adrift)),
        Some((true, None))
    );
}

#[test]
fn harms_as_before_an_unshielded_ship_struck_by_a_rock_of_nothing() {
    // Rocks of one point are drawn of sizes zero, one and two.
    let pebbles = WORLD
        .replace(", shield = { base = 15 }", "")
        .replace("effect = \"dent\"", "effect = \"dent\"\nrock = 1");
    let mut played = Played::new(&pebbles);

    played.days(60);

    let (_, _, noted) = played.worn();
    assert_eq!(noted, 60);
}

// When the boat reaches a far port, a shower across the way that it only enters if it may.
fn arrives(shield: u32) -> u64 {
    arrives_with(&format!("shield = {{ base = {shield} }}"))
}

fn arrives_with(shield: &str) -> u64 {
    arrives_in(shield, 100)
}

fn arrives_in(shield: &str, pace: u8) -> u64 {
    let text = WORLD
        .replace("shield = { base = 15 }", shield)
        .replace("pace = 100", &format!("pace = {pace}"))
        .replace("danger = 100", "danger = 60")
        .replace("outer = 10000000", "outer = 100000")
        .replace(
            "location = \"port\"",
            "location = \"port\"\ngoing = \"far\"\n[[entity]]\nname = \"far\"\nprofile = \"place\"\norbit = { around = \"sun\", distance = 1000000, angle = 180 }\n[[entity]]\nname = \"cloud\"\nprofile = \"place\"\norbit = { around = \"sun\", distance = 500000, angle = 180 }",
        )
        .replace("around = \"sun\"\nouter", "around = \"cloud\"\nouter");
    let played = Played::new(&text);
    let trip = played.region().trip(played.id("boat"));
    let trip = trip.expect("under way");
    (trip.arrives.seconds() - trip.departs.seconds()) % (1_000 * SECONDS_PER_DAY)
}

#[test]
fn crosses_what_its_shield_is_expected_to_take_all_the_way_through() {
    // Nine days inside, each worth six points of shocks.
    assert!(arrives(54) < arrives(53));
}

#[test]
fn calls_for_help_once_when_it_breaks_down() {
    let mut played = Played::new(&WORLD.replace("hull = { base = 100 }", "hull = { base = 5 }"));

    played.days(10);

    let calls = played.noted("help");
    let second_day = GameTime::from_seconds(2 * SECONDS_PER_DAY);
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, played.id("boat"));
    assert!(calls[0].1 >= second_day, "{:?}", calls[0].1);
}

#[test]
fn lets_a_craft_stowed_in_a_broken_ship_set_out_from_where_it_stopped() {
    let flying = WORLD
        .replace("hull = { base = 100 }, shield = { base = 15 }", "hull = { base = 5 }")
        .replace(
            "location = \"port\"",
            "location = \"port\"\ngoing = \"far\"\ncross = true\n[[entity]]\nname = \"pod\"\nprofile = \"ship\"\nlocation = \"boat\"\n[[entity]]\nname = \"far\"\nprofile = \"place\"\norbit = { around = \"sun\", distance = 1000000, angle = 180 }",
        );
    let mut played = Played::new(&flying);
    played.days(2);
    let (boat, pod, port) = (played.id("boat"), played.id("pod"), played.id("port"));
    let now = played.world.now();
    let stopped = played.region().position(boat, now).expect("somewhere");
    let catalog = played.catalog;

    let region = played.world.region_mut(RegionId::default());
    region
        .set_out_across(&catalog, pod, port, now)
        .expect("it flies");

    let trip = region.trip(pod).expect("under way");
    assert_eq!(trip.from, stopped);
}

#[test]
fn does_not_count_on_what_comes_back_to_a_shield_too_small_for_one_day() {
    // Recharged by ten a day, a shield of five never holds the six of a day.
    let slow = arrives_with("shield = { base = 5 }, recharge = { base = 10 }");

    assert_eq!(slow, arrives(5));
}

#[test]
fn counts_the_longer_time_a_slowing_zone_holds_it() {
    let shield = "shield = { base = 54 }";

    assert!(arrives_in(shield, 50) > arrives_in(shield, 100) * 101 / 100);
}

// The same shower, across the way of a ship that can cruise, where shields are down.
fn cruising(ship: &str, accepted: u8) -> Played {
    Played::new(&cruising_text(ship, accepted))
}

fn cruising_text(ship: &str, accepted: u8) -> String {
    WORLD
        .replace(
            "speed = \"speed\"\nprotection",
            &format!("speed = \"speed\"\naccepted_risk = {accepted}\nmodes = [{{ speed = \"cruise\", lowers_shields = true }}]\nprotection"),
        )
        .replace("recharge = \"recharge\" }", "recharge = \"recharge\", raise = \"raise\", kept = \"kept\" }")
        .replace(
            "[[profile_type]]\nname = \"any\"",
            "[[property]]\nname = \"cruise\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000000\nspeed = 1000000\n[[property]]\nname = \"raise\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1000000\nspeed = 1000000\n[[property]]\nname = \"kept\"\nkind = \"number\"\ncarried_by = \"body\"\nmin = 0\nmax = 1\nspeed = 1\n[[profile_type]]\nname = \"any\"",
        )
        .replace("\"shield\", \"recharge\"]", "\"shield\", \"recharge\", \"cruise\", \"raise\", \"kept\"]")
        .replace("shield = { base = 15 }", &format!("cruise = {{ base = 2000 }}, {ship}"))
        .replace("danger = 100", "danger = 60")
        .replace("outer = 10000000", "outer = 200000")
        .replace(
            "location = \"port\"",
            "location = \"port\"\ngoing = \"far\"\n[[entity]]\nname = \"far\"\nprofile = \"place\"\norbit = { around = \"sun\", distance = 1000000, angle = 180 }\n[[entity]]\nname = \"cloud\"\nprofile = \"place\"\norbit = { around = \"sun\", distance = 1000000, angle = 180 }",
        )
        .replace("around = \"sun\"\nouter", "around = \"cloud\"\nouter")
}

// The kilometres from its destination at which a ship is last at cruise speed.
fn drops_out(played: &Played) -> u64 {
    let trip = played.region().trip(played.id("boat")).expect("under way");
    let last = trip.stages.iter().rev().find(|stage| stage.lowered);
    let last = last.expect("it cruises").toward;
    let (x, y) = (last.x - trip.toward.x, last.y - trip.toward.y);
    x.unsigned_abs().max(y.unsigned_abs()) / 1_000
}

#[test]
fn leaves_cruise_early_enough_to_raise_its_shield_before_the_rocks() {
    let at_once = drops_out(&cruising("shield = { base = 1000 }", 5));
    let slow = drops_out(&cruising(
        "shield = { base = 1000 }, raise = { base = 36000 }",
        5,
    ));

    // Ten hours at a thousand kilometres an hour.
    assert!(
        (9_000..=11_000).contains(&(slow - at_once)),
        "{at_once} {slow}"
    );
}

#[test]
fn takes_on_the_hull_the_shocks_that_come_while_the_shield_is_down() {
    // It accepts the risk and cruises in, its shield no use there.
    let mut lowered = cruising("shield = { base = 1000 }", 100);
    let mut kept = cruising("shield = { base = 1000 }, kept = { base = 1 }", 100);

    lowered.days(30);
    kept.days(30);

    assert!(lowered.worn().0 > 0);
    assert_eq!(kept.worn().0, 0);
}

#[test]
fn leaves_cruise_early_enough_when_bound_for_a_place_among_the_rocks() {
    // The far place keeps cruise two hundred thousand kilometres off: the edge of the rocks.
    let bound = |ship: &str| {
        let text = cruising_text(ship, 5)
            .replace(
                "name = \"any\"\nproperties = []",
                "name = \"any\"\nproperties = [\"cruise\"]",
            )
            .replace(
                "lowers_shields = true",
                "lowers_shields = true, clear_of = \"cruise\"",
            )
            .replacen(
                "name = \"far\"\n",
                "name = \"far\"\nvalues = { cruise = 200000 }\n",
                1,
            );
        drops_out(&Played::new(&text))
    };

    let at_once = bound("shield = { base = 1000 }");
    let slow = bound("shield = { base = 1000 }, raise = { base = 36000 }");

    assert!(
        (10_000..=13_000).contains(&(slow - at_once)),
        "{at_once} {slow}"
    );
}

#[test]
fn drops_out_of_cruise_to_cross_as_ordered_with_its_shield_up() {
    let text = cruising_text("shield = { base = 1000 }", 5)
        .replace("going = \"far\"", "going = \"far\"\ncross = true");
    let mut played = Played::new(&text);

    played.days(30);

    let (hull, shield, _) = played.worn();
    assert_eq!(hull, 0);
    assert!(shield > 0);
}
