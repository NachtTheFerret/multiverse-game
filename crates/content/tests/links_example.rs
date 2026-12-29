//! The worked examples of a link and of a chain, written as content files, and the town that
//! pushes its district, which pushes those who live there.

use content::compile::{IdBook, compile};
use content::world::populate;
use content::{ContentError, parse};
use sim::catalog::Catalog;
use sim::id::RegionId;
use sim::region::Region;
use sim::time::{GameTime, SECONDS_PER_DAY};

const BASE: &str = r#"
[rules]
levels = [16, 46, 71, 89]
resistance = 125
reactions = [-200, -150, -100, -50, 0, 50, 100, 150, 200]
max_intensity = 4
max_sensitivity = 2

[[property]]
name = "militarism"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 4

[[property]]
name = "anger"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 4

[[property]]
name = "will"
kind = "number"
carried_by = "mind"
min = 0
max = 1000
speed = 1

[[profile_type]]
name = "character"
properties = ["anger", "will"]

[[profile_type]]
name = "place"
properties = ["militarism"]

[[profile]]
name = "person"
type = "character"
values = { will = { base = 15 } }

[[profile]]
name = "place"
type = "place"

[[profile]]
name = "town"
type = "place"
parent = "place"
values = { militarism = { base = 50 } }

[[entity]]
name = "town"
profile = "town"

[[entity]]
name = "district"
profile = "place"
home = "town"

[[entity]]
name = "one"
profile = "person"
home = "district"
"#;

struct World {
    catalog: Catalog,
    region: Region,
    day: u64,
}

impl World {
    fn new(text: &str) -> Self {
        let file = parse(text).expect("well written");
        let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
        let mut region = Region::new(RegionId::default(), GameTime::START);
        populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
        Self {
            catalog,
            region,
            day: 0,
        }
    }

    fn pass_a_day(&mut self) {
        self.day += 1;
        let now = GameTime::from_seconds(self.day * SECONDS_PER_DAY);
        self.region
            .beat(&self.catalog, now, 1)
            .expect("a sound region");
    }

    fn read(&self, entity: &str, property: &str) -> String {
        let entity = self
            .region
            .entities()
            .find(|e| e.name.as_deref() == Some(entity));
        let property = self.catalog.properties().find(|p| p.name == property);
        let found = self.region.resolve(
            &self.catalog,
            entity.expect("an entity").id,
            property.expect("a property").id,
        );
        found.expect("known").value.to_string()
    }

    fn days(&mut self, count: usize, entity: &str, property: &str) -> Vec<String> {
        (0..count)
            .map(|_| {
                self.pass_a_day();
                self.read(entity, property)
            })
            .collect()
    }
}

fn link(more: &str) -> String {
    format!(
        "{BASE}\n[[link]]\nname = \"martial town\"\nfrom = \"militarism\"\nto = \"anger\"\n\
         coefficient = 5\nscope = \"contents\"\n{more}"
    )
}

#[test]
fn moves_anger_to_the_target_of_a_link_day_by_day() {
    let mut world = World::new(&link(""));

    assert_eq!(
        world.days(4, "one", "anger"),
        ["0.4", "0.782", "1.148", "1.498"]
    );
}

#[test]
fn makes_a_strong_will_react_half_as_much_again() {
    let mut world = World::new(&link("sensitivity = \"will\""));

    assert_eq!(
        world.days(300, "one", "anger").last().map(String::as_str),
        Some("15")
    );
}

// The district copies nothing from the town: the link brings the value, and only the link.
#[test]
fn lets_the_town_push_its_district_which_pushes_its_people() {
    let chain = "[[link]]\nname = \"town to district\"\nfrom = \"militarism\"\n\
                 to = \"militarism\"\ncoefficient = 25\nscope = \"contents\"\n\
                 replaces_copy = true\n";
    let mut world = World::new(&format!("{}\n{chain}", link("")));
    assert_eq!(world.read("district", "militarism"), "0");
    assert_eq!(world.read("one", "anger"), "0");

    for _ in 0..600 {
        world.pass_a_day();
    }

    assert_eq!(world.read("district", "militarism"), "50");
    assert_eq!(world.read("one", "anger"), "10");
}

#[test]
fn passes_a_push_along_a_chain_one_day_at_a_time() {
    let text = r#"
[rules]
levels = [16, 46, 71, 89]
resistance = 125
reactions = [-200, -150, -100, -50, 0, 50, 100, 150, 200]
max_intensity = 4
max_sensitivity = 2

[[property]]
name = "a"
kind = "number"
carried_by = "mind"
min = 0
max = 1000
speed = 1000
[[property]]
name = "b"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 10
[[property]]
name = "c"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 10

[[profile_type]]
name = "thing"
properties = ["a", "b", "c"]
[[profile]]
name = "thing"
type = "thing"
values = { a = { base = 20 } }

[[link]]
name = "a to b"
from = "a"
to = "b"
coefficient = 20
scope = "self"
[[link]]
name = "b to c"
from = "b"
to = "c"
coefficient = 10
scope = "self"

[[entity]]
name = "one"
profile = "thing"
"#;
    let mut world = World::new(text);

    let days: Vec<_> = (0..7)
        .map(|_| {
            world.pass_a_day();
            (world.read("one", "b"), world.read("one", "c"))
        })
        .collect();

    let days: Vec<_> = days.iter().map(|(b, c)| (b.as_str(), c.as_str())).collect();
    assert_eq!(
        days,
        [
            // Each link reads the day before: `c` waits for `b` to reach its first level.
            ("4", "0"),
            ("7.484", "0"),
            ("10.54", "0"),
            ("13.237", "0"),
            ("15.629", "0"),
            ("17.761", "0"),
            ("19.668", "1")
        ]
    );
}

#[test]
fn refuses_a_link_that_says_only_part_of_how_its_push_changes() {
    for half in [
        "lasting = 40\n",
        "days = 5\ndays_with = \"shorter\"\n",
        "days = 5\ndays_property = \"anger\"\n",
        "days = 5\nlasting = 200\n",
        "worsens = \"up\"\n",
    ] {
        let file = parse(&format!("{}{half}", link(""))).expect("well written");

        let refused = compile(&file, &mut IdBook::default());

        assert!(
            matches!(refused, Err(ContentError::Wear { .. })),
            "{half}: {refused:?}"
        );
    }
}
