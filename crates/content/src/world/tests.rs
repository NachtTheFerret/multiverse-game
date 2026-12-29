use std::path::Path;

use sim::id::RegionId;

use super::*;
use crate::compile::compile;
use crate::{parse, read_folder};

fn trial() -> (File, Catalog) {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/trial");
    let file = read_folder(&folder).expect("readable files");
    let catalog = compile(&file, &mut Default::default()).expect("a sound catalogue");
    (file, catalog)
}

fn empty() -> Region {
    Region::new(RegionId::default(), GameTime::START)
}

#[test]
fn places_the_trial_entities_once() {
    let (file, catalog) = trial();
    let mut region = empty();

    let first = populate(&file, &catalog, &mut region, GameTime::START);
    let second = populate(&file, &catalog, &mut region, GameTime::START);

    assert_eq!((first.ok(), second.ok()), (Some(9), Some(0)));
    let aria = region
        .entities()
        .find(|e| e.name.as_deref() == Some("Aria"));
    let home = aria.and_then(|aria| aria.lives_in_id).expect("a home");
    assert_eq!(
        region.entity(home).map(|e| e.name.as_deref()),
        Ok(Some("Quartier d'essai"))
    );
}

#[test]
fn adds_nothing_when_one_entity_is_refused() {
    let (mut file, catalog) = trial();
    let extra = "[[entity]]\nname = \"Zed\"\nprofile = \"Elfe\"\nhome = \"Nowhere\"\n";
    file.append(parse(extra).expect("well written"));
    let mut region = empty();

    let refused = populate(&file, &catalog, &mut region, GameTime::START);

    assert!(
        matches!(refused, Err(ContentError::Unknown { .. })),
        "{refused:?}"
    );
    assert_eq!(region.entities().count(), 0);
}

#[test]
fn refuses_two_entities_with_one_name() {
    let (mut file, catalog) = trial();
    let extra = "[[entity]]\nname = \"Aria\"\nprofile = \"Elfe\"\n";
    file.append(parse(extra).expect("well written"));

    let refused = populate(&file, &catalog, &mut empty(), GameTime::START);

    assert!(matches!(refused, Err(ContentError::TwiceEntity(name)) if name == "Aria"));
}

#[test]
fn gives_an_entity_its_own_values() {
    let (mut file, catalog) = trial();
    let extra = "[[entity]]\nname = \"Zed\"\nprofile = \"Elfe\"\nvalues = { \"Piété\" = -15 }\n";
    file.append(parse(extra).expect("well written"));
    let mut region = empty();

    populate(&file, &catalog, &mut region, GameTime::START).expect("sound entities");

    let zed = region.entities().find(|e| e.name.as_deref() == Some("Zed"));
    let piety = catalog.properties().find(|p| p.name == "Piété");
    let found = region.resolve(&catalog, zed.expect("Zed").id, piety.expect("piety").id);
    assert_eq!(found.map(|f| f.value.to_string()), Ok("-15".to_owned()));
}
