use std::path::Path;

use sim::id::RegionId;
use sim::time::SECONDS_PER_DAY;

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

    assert_eq!((first.ok(), second.ok()), (Some(17), Some(0)));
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

// The trial world with a crowd and a part of it, written before the crowd it belongs to.
fn with_a_group(written: &str) -> (Result<usize, ContentError>, Region, Catalog) {
    let (mut file, catalog) = trial();
    file.append(parse(written).expect("well written"));
    let mut region = empty();
    let added = populate(&file, &catalog, &mut region, GameTime::START);
    (added, region, catalog)
}

#[test]
fn places_a_group_and_spreads_its_members() {
    let written = "[[entity]]\nname = \"Novices\"\nprofile = \"Humain\"\nheadcount = 20\n\
        parent = \"Fidèles\"\n\
        [[entity]]\nname = \"Fidèles\"\nprofile = \"Humain\"\nheadcount = 100\n\
        home = \"Quartier du temple\"\nspread = { \"Colère\" = { \"-1\" = 30, \"2\" = 10 } }\n";

    let (added, region, catalog) = with_a_group(written);

    added.expect("sound groups");
    let named = |name| {
        let found = region.entities().find(|e| e.name.as_deref() == Some(name));
        found.expect("written").id
    };
    let anger = catalog.properties().find(|p| p.name == "Colère");
    let read = region.distribution(&catalog, named("Fidèles"), anger.expect("anger").id);
    assert_eq!(read, Ok(vec![0, 0, 0, 30, 60, 0, 10, 0, 0]));
    assert_eq!(region.total_headcount(named("Fidèles")), Ok(120));
}

#[test]
fn refuses_what_only_a_group_says_on_one_person() {
    for said in [
        "parent = \"Aria\"",
        "spread = { \"Colère\" = { \"1\" = 1 } }",
    ] {
        let written = format!("[[entity]]\nname = \"Zed\"\nprofile = \"Humain\"\n{said}\n");

        let (refused, region, _) = with_a_group(&written);

        assert!(
            matches!(&refused, Err(ContentError::NotAGroup(name)) if name == "Zed"),
            "{refused:?}"
        );
        assert_eq!(region.entities().count(), 0);
    }
}

#[test]
fn refuses_a_segment_that_is_not_a_number_or_is_written_twice() {
    for (written, wrong) in [
        ("{ \"calm\" = 1 }", "calm"),
        ("{ \"+1\" = 1, \"1\" = 2 }", "1"),
    ] {
        let text = format!(
            "[[entity]]\nname = \"Zed\"\nprofile = \"Humain\"\nheadcount = 5\n\
             spread = {{ \"Colère\" = {written} }}\n"
        );

        let (refused, ..) = with_a_group(&text);

        assert!(
            matches!(&refused, Err(ContentError::Segment { segment, .. }) if segment == wrong),
            "{refused:?}"
        );
    }
}

#[test]
fn does_not_bring_back_an_entity_that_ended() {
    let written = "[[entity]]\nname = \"Mob\"\nprofile = \"Humain\"\nheadcount = 10\nhome = \"Quartier d'essai\"\n\
                   [[entity]]\nname = \"Crowd\"\nprofile = \"Humain\"\nheadcount = 10\nhome = \"Quartier d'essai\"\n";
    let (mut file, catalog) = trial();
    let extra = parse(written).expect("well written");
    file.entity.extend(extra.entity);
    let mut region = empty();
    populate(&file, &catalog, &mut region, GameTime::START).expect("sound entities");
    let month = GameTime::from_seconds(30 * SECONDS_PER_DAY);
    let count = region.entities().count();
    region.beat(&catalog, month, 1).expect("a sound region");
    assert_eq!(region.entities().count(), count - 1);

    let added = populate(&file, &catalog, &mut region, month).expect("sound entities");

    assert_eq!(added, 0);
}

#[test]
fn turns_the_moon_with_its_planet_and_leaves_the_station_where_it_is() {
    let (file, catalog) = trial();
    let mut region = empty();
    populate(&file, &catalog, &mut region, GameTime::START).expect("the trial world");
    let at = |name: &str, day: u64| {
        let entity = region.entities().find(|e| e.name.as_deref() == Some(name));
        let date = GameTime::from_seconds(day * SECONDS_PER_DAY);
        let found = region.position(entity.expect("an entity").id, date);
        let found = found.expect("placed");
        (found.x, found.y)
    };
    let metres = 1_000;

    // A quarter of its year later, the planet is a quarter of a turn on, its city with it.
    assert_eq!(at("Planète d'essai", 0), (150_000_000 * metres, 0));
    assert_eq!(at("Planète d'essai", 91), (0, 150_000_000 * metres));
    assert_eq!(at("Aria", 91), at("Planète d'essai", 91));
    // Four weeks later the moon is where it was beside the planet.
    let beside = |day| {
        let (moon, planet) = (at("Lune d'essai", day), at("Planète d'essai", day));
        (moon.0 - planet.0, moon.1 - planet.1)
    };
    assert_eq!(beside(28), beside(0));
    assert_eq!(beside(0), (0, 400_000 * metres));
    assert_eq!(at("Station d'essai", 0), at("Station d'essai", 1_000));
}
