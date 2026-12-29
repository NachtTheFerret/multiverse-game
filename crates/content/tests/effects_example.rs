//! The first worked example of step 2, written as a content file: an agility of 12, a vampire
//! effect that adds 4 and 10 %, a wound that takes 20 %, and an immunity to the wound.

use content::compile::{IdBook, compile};
use content::parse;
use content::world::populate;
use sim::id::RegionId;
use sim::region::Region;
use sim::time::GameTime;

const WORLD: &str = r#"
[[property]]
name = "agility"
kind = "number"
carried_by = "body"
min = 0
max = 1000
speed = 1

[[profile_type]]
name = "character"
properties = ["agility"]

[[profile]]
name = "person"
type = "character"
values = { agility = { base = 12 } }

[[effect]]
name = "vampire"
add = { agility = 4 }
percent = { agility = 10 }

[[effect]]
name = "wounded"
percent = { agility = -20 }

[[effect]]
name = "immune to wounds"
cut = ["wounded"]
"#;

fn agility(effects: &str) -> String {
    let entity = format!("[[entity]]\nname = \"one\"\nprofile = \"person\"\neffects = {effects}");
    let file = parse(&format!("{WORLD}{entity}")).expect("well written");
    let catalog = compile(&file, &mut IdBook::default()).expect("a sound catalogue");
    let mut region = Region::new(RegionId::default(), GameTime::START);
    populate(&file, &catalog, &mut region, GameTime::START).expect("a sound world");
    let entity = region.entities().next().expect("one entity").id;
    let property = catalog.properties().next().expect("one property").id;
    let found = region.resolve(&catalog, entity, property).expect("known");
    found.value.to_string()
}

#[test]
fn gives_the_agility_of_the_worked_example() {
    assert_eq!(agility(r#"["vampire"]"#), "17.6");
    assert_eq!(agility(r#"["vampire", "wounded"]"#), "14.4");
    assert_eq!(
        agility(r#"["vampire", "wounded", "immune to wounds"]"#),
        "17.6"
    );
}
