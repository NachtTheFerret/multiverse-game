use std::fs;
use std::path::PathBuf;

use sim::people::profile::{NeedId, SourceId};

use super::*;

fn repository_content() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

// The content of the repository with one of its files changed by the test.
fn load_changed(
    changed: &str,
    name: &str,
    old: &str,
    new: &str,
) -> Result<(Setup, Population), ContentError> {
    let folder = std::env::temp_dir().join(format!("content-{name}-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    for file in [
        "goods.toml",
        "recipes.toml",
        "system.toml",
        "people.toml",
        "needs.toml",
    ] {
        let text = fs::read_to_string(repository_content().join(file)).unwrap();
        let text = if file == changed {
            text.replacen(old, new, 1)
        } else {
            text
        };
        fs::write(folder.join(file), text).unwrap();
    }
    let loaded = load_inhabited(&folder);
    fs::remove_dir_all(folder).unwrap();
    loaded
}

#[test]
fn loads_the_inhabitants_of_the_repository() {
    let (_, population) = load_inhabited(&repository_content()).unwrap();

    assert_eq!(population.inhabitants, 500);
    assert_eq!(population.workplaces.len(), 6);
}

#[test]
fn refuses_a_workplace_without_its_machine() {
    let loaded = load_changed(
        "people.toml",
        "machine",
        r#"recipe = "metal""#,
        r#"recipe = "materials""#,
    );

    assert!(matches!(
        loaded,
        Err(ContentError::Unknown {
            kind: "machine",
            ..
        })
    ));
}

#[test]
fn refuses_a_workplace_with_both_a_good_and_a_recipe() {
    let both = "recipe = \"metal\"\ngood = \"water\"";
    let loaded = load_changed("people.toml", "both", r#"recipe = "metal""#, both);

    assert!(matches!(loaded, Err(ContentError::Workplace { .. })));
}

#[test]
fn refuses_inhabitants_the_world_refuses() {
    let loaded = load_changed(
        "people.toml",
        "beds",
        "inhabitants = 500",
        "inhabitants = 601",
    );

    assert!(matches!(loaded, Err(ContentError::Population(_))));
}

#[test]
fn refuses_a_need_that_is_both_taken_and_rested() {
    let both = "take = \"food\"\nrest_hours = 1";
    let loaded = load_changed("needs.toml", "need", r#"take = "food""#, both);

    assert!(matches!(loaded, Err(ContentError::Need(name)) if name == "food"));
}

#[test]
fn refuses_an_inhabitant_source_that_does_not_exist() {
    let loaded = load_changed("people.toml", "source", r#"["body"]"#, r#"["ghost"]"#);

    assert!(matches!(
        loaded,
        Err(ContentError::Unknown { kind: "source", .. })
    ));
}

#[test]
fn loads_what_a_source_removes_and_the_rhythms_it_changes() {
    let gives = r#"gives = ["water", "food", "sleep"]"#;
    let more = format!(
        "{gives}\n[[source]]\nname = \"other\"\nremoves = [\"sleep\"]\n\
         rhythm = [{{ need = \"food\", every = 10, lasts = -20 }}]"
    );

    let (_, population) = load_changed("needs.toml", "rhythm", gives, &more).unwrap();

    let other = &population.sources[1];
    assert_eq!(other.removes, [NeedId::new(2)]);
    let rhythm = other.rhythms[0];
    assert_eq!(
        (rhythm.need, rhythm.every, rhythm.lasts),
        (NeedId::new(1), 10, -20)
    );
}

#[test]
fn loads_the_source_of_a_place() {
    let everyone = r#"everyone = ["body"]"#;
    let more = format!("{everyone}\n[[place_source]]\nplace = \"planet-two\"\nsource = \"body\"");

    let (_, population) = load_changed("people.toml", "place-source", everyone, &more).unwrap();

    assert_eq!(population.of_places, [(PlaceId::new(1), SourceId::new(0))]);
}
