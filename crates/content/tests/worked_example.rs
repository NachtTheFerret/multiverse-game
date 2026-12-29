//! The worked example of step 1, on the trial content: Aria, born an elf, lives in a district
//! of a town whose profile gives a piety of 40.

use std::path::Path;

use content::compile::{IdBook, compile};
use content::read_folder;
use sim::catalog::Catalog;
use sim::catalog::records::Profile;
use sim::id::{Id, RegionId};
use sim::region::Region;
use sim::region::entity::Entity;
use sim::time::GameTime;
use sim::value::Value;

fn trial() -> Catalog {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/trial");
    let content = read_folder(&folder).expect("readable files");
    compile(&content, &mut IdBook::default()).expect("a sound catalogue")
}

fn profile(catalog: &Catalog, name: &str) -> Id<Profile> {
    let found = catalog.profiles().find(|profile| profile.name == name);
    found.expect("a trial profile").id
}

fn aria(catalog: &Catalog) -> (Region, Id<Entity>) {
    let mut region = Region::new(RegionId::default(), GameTime::START);
    let mut born = |name: &str| {
        region
            .create(catalog, None, profile(catalog, name), GameTime::START)
            .expect("a trial profile")
    };
    let (town, district, aria) = (born("Ville"), born("Quartier"), born("Elfe"));
    region.set_home(district, Some(town)).expect("no loop");
    region.set_home(aria, Some(district)).expect("no loop");
    (region, aria)
}

fn read(catalog: &Catalog, region: &Region, entity: Id<Entity>, name: &str) -> String {
    let property = catalog.properties().find(|property| property.name == name);
    let property = property.expect("a trial property").id;
    let found = region.resolve(catalog, entity, property).expect("known");
    found.value.to_string()
}

#[test]
fn gives_an_elf_of_the_town_its_agility_and_the_piety_of_the_town() {
    let catalog = trial();
    let (region, aria) = aria(&catalog);

    assert_eq!(read(&catalog, &region, aria, "Agilité"), "12");
    assert_eq!(read(&catalog, &region, aria, "Piété"), "40");
}

#[test]
fn lets_the_birth_profile_pass_before_the_town() {
    let mut book = IdBook::default();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/trial");
    let mut content = read_folder(&folder).expect("readable files");
    let elf = content.profile.iter_mut().find(|p| p.name == "Elfe");
    let rule = content::files::RuleEntry {
        base: Some(10),
        min: None,
        max: None,
        speed: None,
        has: None,
    };
    elf.expect("the elf")
        .values
        .insert("Piété".to_owned(), rule);
    let catalog = compile(&content, &mut book).expect("a sound catalogue");
    let (region, aria) = aria(&catalog);

    assert_eq!(read(&catalog, &region, aria, "Piété"), "10");
}

#[test]
fn keeps_her_own_value_when_she_becomes_a_vampire() {
    let catalog = trial();
    let (mut region, aria) = aria(&catalog);
    let piety = catalog.properties().find(|p| p.name == "Piété");
    let piety = piety.expect("piety").id;
    let value = Value::from_points(-15).expect("small");
    region
        .set_own_base(&catalog, aria, piety, value)
        .expect("within limits");
    assert_eq!(read(&catalog, &region, aria, "Piété"), "-15");

    region
        .add_profile(
            &catalog,
            aria,
            profile(&catalog, "Vampire"),
            GameTime::START,
        )
        .expect("a trial profile");

    assert_eq!(read(&catalog, &region, aria, "Agilité"), "12");
    assert_eq!(read(&catalog, &region, aria, "Piété"), "-15");
    let tags = region.tags(&catalog, aria).expect("known");
    let names: Vec<_> = tags
        .iter()
        .filter_map(|tag| catalog.tag(tag.tag))
        .map(|tag| tag.name.as_str())
        .collect();
    assert_eq!(names, ["vivant", "elfe", "vampire"]);
}
