//! End of step 3, seen from the decisions: contact depends on the place, what travels carries its
//! causes with it, a shut door stops, a gate asks for what content says, and no one is lost on
//! the way. What must happen is written before each play.

use content::compile::{IdBook, compile};
use content::galaxy::populate_world;
use content::parse;
use sim::catalog::Catalog;
use sim::id::{Id, RegionId};
use sim::photo::{load, take};
use sim::region::entity::Entity;
use sim::region::{Access, EntityError, Region};
use sim::value::Value;
use sim::world::{Gate, Passage, World};

// Two systems, Sol and Vega, a passage of three days between their docks.
const WORLD: &str = r#"
[rules]
speed = "speed"
place = "place"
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
name = "warp"
kind = "number"
carried_by = "body"
min = 0
max = 1000
speed = 1000
[[property]]
name = "fold"
kind = "number"
carried_by = "body"
min = 0
max = 1000
speed = 1000
[[property]]
name = "ambience"
kind = "number"
carried_by = "body"
reference = 100
min = 0
max = 1000
speed = 1000
[[property]]
name = "sickness"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 10
[[property]]
name = "cheer"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 4

[[property]]
name = "reach"
kind = "number"
carried_by = "body"
min = 0
max = 100000
speed = 100000
[[property]]
name = "cargo"
kind = "number"
carried_by = "body"
min = 0
max = 100000
speed = 100000
[[property]]
name = "bulk"
kind = "number"
carried_by = "body"
min = 0
max = 100000
speed = 100000
[[property]]
name = "wait"
kind = "number"
carried_by = "body"
min = 0
max = 100000
speed = 100000
[[tag]]
name = "place"
[[tag]]
name = "old-drive"

[[effect]]
name = "fever"
add = { sickness = 40 }

[[effect]]
name = "festival"
reaches = "residents"
add = { cheer = 40 }

[[profile_type]]
name = "place"
properties = ["ambience"]
[[profile_type]]
name = "ship"
properties = ["speed", "warp", "fold", "reach", "cargo", "bulk"]
[[profile_type]]
name = "tanker"
properties = ["speed", "warp", "fold", "reach", "cargo", "bulk", "wait"]
[[profile_type]]
name = "person"
properties = ["speed", "sickness", "cheer"]

[[profile]]
name = "place"
type = "place"
tags = [{ tag = "place" }]
values = { ambience = { base = 100 } }
[[profile]]
name = "cabin"
type = "place"
parent = "place"
[[profile]]
name = "ship"
type = "ship"
values = { speed = { base = 1000 } }
rooms = [{ name = "cabin", profile = "cabin" }]
[[profile]]
name = "tanker"
type = "tanker"
rooms = [{ name = "cabin", profile = "cabin" }]
[[profile]]
name = "person"
type = "person"
values = { speed = { base = 5 } }

[[link]]
name = "contagion"
from = "sickness"
to = "sickness"
coefficient = 40
scope = "contacts"
place = "ambience"

[[system]]
name = "Sol"
[[system]]
name = "Vega"
x = 1000

[[entity]]
name = "harbor"
profile = "place"
system = "Sol"
[[entity]]
name = "far harbor"
profile = "place"
system = "Vega"
[[entity]]
name = "far town"
profile = "place"
location = "far harbor"

[[passage]]
between = ["harbor", "far harbor"]
seconds = 259200
"#;

fn points(value: Value) -> i64 {
    value.thousandths() / 1_000
}

struct Played {
    catalog: Catalog,
    world: World,
}

fn person(name: &str, place: &str, more: &str) -> String {
    format!(
        "[[entity]]\nname = \"{name}\"\nprofile = \"person\"\nhome = \"{place}\"\nlocation = \"{place}\"\n{more}\n"
    )
}

fn ship(name: &str, more: &str) -> String {
    format!("[[entity]]\nname = \"{name}\"\nprofile = \"ship\"\nlocation = \"harbor\"\n{more}\n")
}

impl Played {
    fn new(more: &str) -> Self {
        Self::from_text(&[WORLD, more].concat())
    }

    fn from_text(text: &str) -> Self {
        let file = parse(text).unwrap_or_else(|error| panic!("badly written: {error}"));
        let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
        let mut world = World::new(1);
        populate_world(&file, &catalog, &mut world).expect("a sound world");
        Self { catalog, world }
    }

    fn find(&self, name: &str) -> Option<(RegionId, Id<Entity>)> {
        self.world.regions().find_map(|region| {
            let mut all = region.all_entities();
            let entity = all.find(|entity| entity.name.as_deref() == Some(name))?;
            Some((region.id(), entity.id))
        })
    }

    // A value of one who is between two systems, aboard that traveller.
    fn aboard(&self, id: Id<Entity>, who: &str, property: &str) -> i64 {
        let load = self.world.voyage(id).expect("under way").load();
        let found = load
            .all_entities()
            .find(|entity| entity.name.as_deref() == Some(who));
        let id = found.expect("aboard").id;
        let property = self.catalog.properties().find(|p| p.name == property);
        let read = load.resolve(&self.catalog, id, property.expect("known").id);
        points(read.expect("readable").value)
    }

    fn gate(&self, name: &str) -> Gate {
        let (region, place) = self.find(name).expect("a gate");
        Gate { region, place }
    }

    fn send(&mut self, who: &str, to: &str) -> Result<(), EntityError> {
        let (from, traveller) = self.find(who).expect("at a gate");
        let gate = self.gate(to);
        self.world
            .travel(&self.catalog, from, traveller, gate)
            .map(|_| ())
    }

    fn walk(&mut self, who: &str, to: &str) {
        let (region, walker) = self.find(who).expect("known");
        let place = self.gate(to).place;
        let now = self.world.now();
        let region = self.world.region_mut(region);
        region
            .set_out(&self.catalog, walker, place, now)
            .expect("a free way");
    }

    fn days(&mut self, count: u32) {
        for _ in 0..count {
            self.world.pass_day(&self.catalog).expect("a sound world");
        }
    }

    // A value of one who is in a system; nothing while between two.
    fn value(&self, who: &str, property: &str) -> Option<i64> {
        let (region, id) = self.find(who)?;
        let property = self.catalog.properties().find(|p| p.name == property);
        let region = self.world.region(region).expect("a region");
        let read = region.resolve(&self.catalog, id, property.expect("known").id);
        Some(points(read.expect("readable").value))
    }

    fn shut(&mut self, place: &str, access: Option<Access>) {
        let gate = self.gate(place);
        let region = self.world.region_mut(gate.region);
        region.set_access(gate.place, access).expect("a place");
    }
}

// Expected: the same sickness spreads more in a crowded tavern (150) than in a quiet library (50),
// and not at all from one room of the world to another.
#[test]
fn contact_is_stronger_in_some_places_than_in_others() {
    let mut more = String::new();
    for (room, ambience) in [("tavern", 150), ("library", 50), ("alone", 100)] {
        more += &format!(
            "[[entity]]\nname = \"{room}\"\nprofile = \"place\"\nsystem = \"Sol\"\nvalues = {{ ambience = {ambience} }}\n"
        );
    }
    for room in ["tavern", "library"] {
        more += &person(
            &format!("sick in {room}"),
            room,
            "values = { sickness = 80 }",
        );
        more += &person(&format!("guest of {room}"), room, "");
    }
    more += &person("hermit", "alone", "");
    let mut played = Played::new(&more);

    played.days(10);

    let tavern = played.value("guest of tavern", "sickness").expect("there");
    let library = played.value("guest of library", "sickness").expect("there");
    assert!(tavern > library, "{tavern} against {library}");
    assert!(library > 0, "{library}");
    assert_eq!(played.value("hermit", "sickness"), Some(0));
}

// Expected (scenario 18, the epidemic): it reaches the other system only with who travels, keeps
// spreading aboard, and a closed harbour keeps it out.
#[test]
fn an_epidemic_crosses_only_with_those_who_travel() {
    let crew = [
        ship("trader", ""),
        person("carrier", "harbor", "")
            .replace("location = \"harbor\"", "location = \"trader / cabin\"")
            + "values = { sickness = 80 }\n",
        person("mate", "harbor", "")
            .replace("location = \"harbor\"", "location = \"trader / cabin\""),
        person("local", "far harbor", ""),
    ]
    .concat();
    let mut open = Played::new(&crew);
    let mut closed = Played::new(&crew);
    closed.shut("far harbor", Some(Access::Closed));

    let (_, trader) = open.find("trader").expect("at the gate");
    open.send("trader", "far harbor").expect("an open way");
    assert!(closed.send("trader", "far harbor").is_err());
    open.days(2);
    // Caught on the way, before anyone arrives.
    assert!(open.aboard(trader, "mate", "sickness") > 0);
    open.days(2);
    // Still in the cabin, a place of its own: the harbour is not touched.
    assert_eq!(open.value("local", "sickness"), Some(0));
    open.walk("carrier", "far harbor");
    open.days(20);
    closed.days(24);

    assert!(open.value("local", "sickness") > Some(0));
    assert_eq!(closed.value("local", "sickness"), Some(0));
}

// Expected: the festival of a town reaches those who live there, not a visitor, and not one of
// them who is between two systems.
#[test]
fn the_effect_of_a_place_reaches_who_lives_there() {
    let more = [
        person("townsman", "far town", ""),
        person("visitor", "far harbor", "")
            .replace("location = \"far harbor\"", "location = \"far town\""),
        ship("leaver", "").replace("location = \"harbor\"", "location = \"far harbor\""),
        person("away", "far town", "")
            .replace("location = \"far town\"", "location = \"leaver / cabin\""),
    ]
    .concat();
    let mut played = Played::new(&more);
    let (_, leaver) = played.find("leaver").expect("at the gate");
    played.send("leaver", "harbor").expect("an open way");
    let festival = played
        .catalog
        .effects()
        .find(|e| e.name == "festival")
        .expect("known")
        .id;
    let town = played.gate("far town");
    let now = played.world.now();
    let region = played.world.region_mut(town.region);
    region
        .add_effect(&played.catalog, town.place, festival, now)
        .expect("put");

    played.days(2);
    assert_eq!(played.aboard(leaver, "away", "cheer"), 0);
    played.days(28);

    assert!(played.value("townsman", "cheer") > Some(10));
    assert_eq!(played.value("visitor", "cheer"), Some(0));
}

// Expected: a gate that asks for a warp of 3, an old drive, or any fold takes one of the three,
// however many kinds of engine content invents.
#[test]
fn a_gate_takes_any_one_of_what_it_accepts() {
    let gate = "accepts = [{ property = \"warp\", at_least = 3 }, { tag = \"old-drive\" }, { property = \"fold\", at_least = 1 }]\n";
    let more = [
        gate.to_owned(),
        ship("warped", "values = { warp = 5 }"),
        ship("weak", "values = { warp = 2 }"),
        ship("folding", "values = { fold = 1 }"),
        ship("plain", ""),
        "[[profile]]\nname = \"relic\"\ntype = \"ship\"\nparent = \"ship\"\ntags = [{ tag = \"old-drive\" }]\n".to_owned(),
        ship("antique", "").replace("profile = \"ship\"", "profile = \"relic\""),
    ]
    .concat();
    let mut played = Played::new(&more);

    assert_eq!(played.send("warped", "far harbor"), Ok(()));
    assert_eq!(played.send("folding", "far harbor"), Ok(()));
    assert_eq!(played.send("antique", "far harbor"), Ok(()));
    for refused in ["weak", "plain"] {
        let (_, id) = played.find(refused).expect("at the gate");
        assert_eq!(
            played.send(refused, "far harbor"),
            Err(EntityError::NotAccepted(id))
        );
    }
}

// Expected: with someone served first arriving every day, an ordinary traveller does not wait
// beyond its patience of three days; no one stays in that line for ever.
#[test]
fn no_one_waits_for_ever_behind_those_served_first() {
    let mut more = String::from(
        "at_once = 1\ninterval = 86400\n[transit]\nusual_patience = 72\n\
         [[end]]\nplace = \"harbor\"\nfirst = \"old-drive\"\n\
         [[profile]]\nname = \"courier\"\ntype = \"ship\"\nparent = \"ship\"\ntags = [{ tag = \"old-drive\" }]\n",
    );
    more += &ship("ordinary", "");
    for i in 0..30 {
        more += &ship(&format!("courier {i}"), "")
            .replace("profile = \"ship\"", "profile = \"courier\"");
    }
    let mut played = Played::new(&more);
    let gates = (played.gate("harbor"), played.gate("far harbor"));
    played.send("courier 0", "far harbor").expect("enters");
    played.send("courier 1", "far harbor").expect("lines up");
    // Told two days of wait, within its patience.
    played.send("ordinary", "far harbor").expect("lines up");

    let (_, ordinary) = played.find("ordinary").expect("in line");
    for day in 2..12 {
        played
            .send(&format!("courier {day}"), "far harbor")
            .expect("lines up");
        played.days(1);
        let waits = played
            .world
            .waiting(gates.0, gates.1)
            .any(|id| id == ordinary);
        // `days` have passed: still there on the third, gone by the fifth.
        if day - 1 == 2 {
            assert!(waits, "within its patience");
        }
        if day > 4 {
            assert!(!waits, "day {}: beyond its patience", day - 1);
        }
    }

    let left = played.find("ordinary").expect("never crossed");
    assert_eq!(left.0, gates.0.region);
}

// Expected: with ships crossing, a harbour shutting and opening and the server stopping every
// day, the replay is identical and each crew is always with its ship.
#[test]
fn nothing_is_lost_when_all_goes_wrong_at_once() {
    let mut more = String::from("at_once = 1\ninterval = 86400\n[transit]\nusual_patience = 240\n");
    for i in 0..6 {
        more += &ship(&format!("hauler {i}"), "");
        let values = if i == 0 {
            "values = { sickness = 90 }"
        } else {
            ""
        };
        more += &person(&format!("sailor {i}"), "harbor", values).replace(
            "location = \"harbor\"",
            &format!("location = \"hauler {i} / cabin\""),
        );
    }
    let play = |restarts: bool| {
        let mut played = Played::new(&more);
        let mut crews = Vec::new();
        for i in 0..6 {
            let hauler = played.find(&format!("hauler {i}")).expect("born").1;
            let sailor = played.find(&format!("sailor {i}")).expect("born").1;
            crews.push((hauler, sailor));
        }
        let far = played.gate("far harbor").region;
        let mut arrivals = 0;
        for day in 0..120u32 {
            let who = format!("hauler {}", day % 6);
            if let Some((region, _)) = played.find(&who) {
                let to = if region == played.gate("harbor").region {
                    "far harbor"
                } else {
                    "harbor"
                };
                // Refused while the far side is shut, or while it is in line.
                let _ = played.send(&who, to);
            }
            let access = (day % 20 >= 14).then_some(Access::Closed);
            played.shut("far harbor", access);
            played.days(1);
            if restarts {
                played.world = load(&take(&played.world)).expect("a sound save");
            }
            for (i, &(hauler, sailor)) in crews.iter().enumerate() {
                let holds = |region: &Region| {
                    let has = |id| region.all_entities().any(|entity| entity.id == id);
                    (has(hauler), has(sailor))
                };
                let mut found: Vec<_> = played.world.regions().map(holds).collect();
                found.extend(played.world.voyage(hauler).map(|v| holds(v.load())));
                found.retain(|&(one, other)| one || other);
                assert_eq!(found, [(true, true)], "day {day}: hauler {i} lost or apart");
                let there = played.world.region(far).expect("a system");
                arrivals += usize::from(holds(there).0);
            }
        }
        assert!(arrivals > 0, "no one ever crossed");
        take(&played.world)
    };

    assert_eq!(play(false), play(true));
}

// What goes between two systems, each value written once, so that one can be changed alone.
const BETWEEN: &str = r#"
access = "reserved"
pass_tag = "place-pass"
starts = 0
lasts = 10
every = 20
at_once = 1
interval = 86400
smallest = 2
largest = 8
accepts = [{ property = "warp", at_least = 3 }, { tag = "old-drive" }]
collapses = 1000
chance = 100
effect = "fever"

[transit]
size = "bulk"
patience = "wait"
usual_patience = 100

[[end]]
place = "harbor"
first = "old-drive"

[[means]]
name = "jump"
range = "reach"
load = "cargo"
seconds = 86400
through = "old-drive"

[[tag]]
name = "place-pass"
[[tag]]
name = "other"
[[profile]]
name = "liner"
type = "ship"
parent = "ship"
tags = [{ tag = "place-pass" }]
values = { speed = { base = 1000 }, warp = { base = 5 }, bulk = { base = 4 }, reach = { base = 10 }, cargo = { base = 5 } }
[[profile]]
name = "courier"
type = "ship"
parent = "liner"
tags = [{ tag = "place-pass" }, { tag = "old-drive" }]

[[profile]]
name = "patient"
type = "tanker"
parent = "tanker"
tags = [{ tag = "place-pass" }]
rooms = [{ name = "cabin", profile = "cabin" }]
values = { speed = { base = 1000 }, warp = { base = 5 }, bulk = { base = 4 }, reach = { base = 10 }, cargo = { base = 5 } }

[[entity]]
name = "vault"
profile = "place"
system = "Vega"
access = "closed"
[[entity]]
name = "a"
profile = "liner"
location = "harbor"
[[entity]]
name = "b"
profile = "patient"
location = "harbor"
values = { wait = 100 }
[[entity]]
name = "c"
profile = "courier"
location = "harbor"
values = { warp = 1 }
[[entity]]
name = "d"
profile = "courier"
location = "harbor"
[[entity]]
name = "e"
profile = "liner"
location = "harbor"
[[entity]]
name = "rider"
profile = "person"
location = "a / cabin"
"#;

// What a player would see of thirty days of departures, with the passage shut under way once.
fn told(text: &str) -> String {
    let mut played = Played::from_text(text);
    let (here, there) = (played.gate("harbor"), played.gate("far harbor"));
    let mut seen = String::new();
    for day in 0..30u32 {
        if day == 0 || day == 6 || day == 22 {
            for who in ["a", "b", "c"] {
                let sent = played.find(who).map(|(region, id)| {
                    let gate = if region == here.region { there } else { here };
                    played.world.send(&played.catalog, region, id, gate)
                });
                seen += &format!("{day} {who} {sent:?}\n");
            }
            for (who, to) in [("d", "vault"), ("e", "far harbor")] {
                let gate = played.gate(to);
                let crossed = played.find(who).map(|(region, id)| {
                    played
                        .world
                        .cross(&played.catalog, region, id, "jump", gate)
                });
                seen += &format!("{day} {who} {crossed:?}\n");
            }
        }
        if day == 8 {
            let open = played
                .world
                .passage(here, there)
                .expect("a passage")
                .clone();
            let shut = Passage {
                access: Some(Access::Closed),
                ..open.clone()
            };
            played
                .world
                .set_passage(here, there, Some(shut))
                .expect("shut");
            played.days(1);
            played
                .world
                .set_passage(here, there, Some(open))
                .expect("open");
        } else {
            played.days(1);
        }
        for who in ["a", "b", "c", "d", "e"] {
            let region = played.find(who).map(|found| found.0);
            seen += &format!("{day} {who} {region:?}\n");
        }
        seen += &format!("{day} rider {:?}\n", played.value("rider", "sickness"));
    }
    seen
}

// Expected: whatever content writes of passages, means, crossings and ends changes what happens.
#[test]
fn every_value_of_what_goes_between_systems_counts() {
    let written = [WORLD, BETWEEN].concat();
    let base = told(&written);
    let changes = [
        ("seconds = 259200", "seconds = 432000"),
        (
            "access = \"reserved\"\npass_tag = \"place-pass\"",
            "access = \"closed\"",
        ),
        ("pass_tag = \"place-pass\"", "pass_tag = \"other\""),
        ("starts = 0", "starts = 3"),
        ("lasts = 10", "lasts = 4"),
        ("every = 20", "every = 40"),
        ("at_once = 1", "at_once = 3"),
        ("interval = 86400", "interval = 259200"),
        ("smallest = 2", "smallest = 5"),
        ("largest = 8", "largest = 3"),
        ("at_least = 3", "at_least = 6"),
        ("property = \"warp\"", "property = \"fold\""),
        (
            "{ tag = \"old-drive\" }]\ncollapses",
            "{ tag = \"other\" }]\ncollapses",
        ),
        ("collapses = 1000\n", ""),
        ("chance = 100\neffect = \"fever\"\n", ""),
        ("effect = \"fever\"", "effect = \"festival\""),
        ("size = \"bulk\"", "size = \"fold\""),
        ("patience = \"wait\"", "patience = \"cargo\""),
        ("usual_patience = 100", "usual_patience = 1"),
        ("first = \"old-drive\"", "first = \"other\""),
        ("range = \"reach\"", "range = \"fold\""),
        ("load = \"cargo\"", "load = \"fold\""),
        ("seconds = 86400\nthrough", "seconds = 432000\nthrough"),
        ("through = \"old-drive\"", "through = \"other\""),
    ];

    let mut still = Vec::new();
    for (from, to) in changes {
        assert!(written.contains(from), "{from}");
        // The first place it is written only.
        if told(&written.replacen(from, to, 1)) == base {
            still.push(from);
        }
    }

    assert_eq!(still, Vec::<&str>::new(), "values with no effect");
}
