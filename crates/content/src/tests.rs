use std::path::PathBuf;

use super::*;

fn repository_content() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

const GOODS: &str = r#"goods = ["ore", "metal"]"#;
const RECIPES: &str = r#"
[[recipe]]
name = "metal"
inputs = { ore = 2 }
output = "metal"
quantity = 1
hours = 3
"#;
const SYSTEM: &str = r#"
deposit = []
ship = []
[[place]]
name = "planet"
system = "home"
x = 0
y = 0
[[factory]]
place = "planet"
recipe = "metal"
"#;

// Loads the three small files above, as changed by the test.
fn load_texts(goods: &str, recipes: &str, system: &str) -> Result<Setup, ContentError> {
    build(
        parse("goods.toml", goods)?,
        parse("recipes.toml", recipes)?,
        parse("system.toml", system)?,
    )
}

#[test]
fn loads_the_content_of_the_repository() {
    let setup = load(&repository_content()).unwrap();

    assert_eq!(setup.goods.len(), 10);
    assert_eq!(setup.places.len(), 4);
    assert_eq!(setup.ships.len(), 2);
}

#[test]
fn accepts_small_sound_files() {
    let setup = load_texts(GOODS, RECIPES, SYSTEM).unwrap();

    assert_eq!(setup.recipes[0].duration, 3 * 3_600);
}

#[test]
fn refuses_an_unknown_name() {
    let system = SYSTEM.replace(r#"recipe = "metal""#, r#"recipe = "gold""#);

    assert!(matches!(
        load_texts(GOODS, RECIPES, &system),
        Err(ContentError::Unknown { kind: "recipe", .. })
    ));
}

#[test]
fn refuses_a_name_given_twice() {
    assert!(matches!(
        load_texts(r#"goods = ["ore", "ore"]"#, RECIPES, SYSTEM),
        Err(ContentError::Twice { kind: "good", .. })
    ));
}

#[test]
fn refuses_an_unknown_key() {
    let recipes = RECIPES.replace("hours", "days");

    assert!(matches!(
        load_texts(GOODS, &recipes, SYSTEM),
        Err(ContentError::Parse {
            file: "recipes.toml",
            ..
        })
    ));
}

#[test]
fn refuses_what_the_world_refuses() {
    let recipes = RECIPES.replace("hours = 3", "hours = 0");

    assert!(matches!(
        load_texts(GOODS, &recipes, SYSTEM),
        Err(ContentError::Setup(_))
    ));
}

#[test]
fn reports_a_missing_file() {
    assert!(matches!(
        load(Path::new("nowhere")),
        Err(ContentError::Read {
            file: "goods.toml",
            ..
        })
    ));
}

#[test]
fn the_test_system_holds_water_for_a_century() {
    let setup = load(&repository_content()).unwrap();
    let water = setup.goods.iter().position(|good| good == "water").unwrap();

    let mut checked = 0;
    for extractor in &setup.extractors {
        let deposit = &setup.deposits[extractor.deposit];
        if deposit.good.index() != water {
            continue;
        }
        let cycles = deposit.left.units() / extractor.per_cycle.units();
        let days = cycles * extractor.cycle / 86_400;
        assert!(days >= 100 * 364, "empty after {days} days");
        checked += 1;
    }
    assert_eq!(checked, 2);
}
