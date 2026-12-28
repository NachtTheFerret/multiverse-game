use std::path::Path;

use super::*;
use crate::{parse, read_folder};

const SMALL: &str = r#"
[[property]]
name = "piety"
kind = "bar"
carried_by = "mind"
min = -100
max = 100
speed = 4

[[tag]]
name = "alive"

[[profile_type]]
name = "character"
properties = ["piety"]

[[profile]]
name = "elf"
type = "character"
parent = "root"
values = { piety = { base = 10 } }

[[profile]]
name = "root"
type = "character"
tags = [{ tag = "alive" }]
"#;

fn compiled(text: &str, book: &mut IdBook) -> Result<Catalog, ContentError> {
    compile(&parse(text).expect("well written"), book)
}

#[test]
fn links_rows_by_their_names_in_any_order() {
    let catalog = compiled(SMALL, &mut IdBook::default()).expect("a sound catalogue");

    let lineage: Vec<_> = catalog
        .profiles()
        .find(|profile| profile.name == "elf")
        .map(|elf| catalog.lineage(elf.id).map(|p| p.name.as_str()).collect())
        .expect("the elf");
    assert_eq!(lineage, ["elf", "root"]);
}

#[test]
fn keeps_the_identifier_a_name_already_has() {
    let mut book = IdBook::default();
    book.tags
        .keep("alive".to_owned(), Id::new(RegionId::default(), 7));

    let catalog = compiled(SMALL, &mut book).expect("a sound catalogue");

    assert_eq!(
        catalog
            .tags()
            .map(|tag| tag.id.counter())
            .collect::<Vec<_>>(),
        [7]
    );
}

#[test]
fn refuses_an_unknown_name() {
    let text = SMALL.replace("{ piety =", "{ courage =");

    let refused = compiled(&text, &mut IdBook::default());

    assert_eq!(
        refused.map_err(|error| error.to_string()),
        Err("`elf` names an unknown property: `courage`".to_owned())
    );
}

#[test]
fn refuses_a_name_written_twice() {
    let text = format!("{SMALL}\n[[tag]]\nname = \"alive\"\n");

    let refused = compiled(&text, &mut IdBook::default());

    assert!(
        matches!(refused, Err(ContentError::Catalog(_))),
        "{refused:?}"
    );
}

#[test]
fn refuses_a_field_it_does_not_know() {
    assert!(parse("[[tag]]\nname = \"alive\"\ncolour = \"red\"\n").is_err());
}

#[test]
fn accepts_the_trial_content() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/trial");

    let content = read_folder(&folder).expect("readable files");

    assert!(compile(&content, &mut IdBook::default()).is_ok());
}
