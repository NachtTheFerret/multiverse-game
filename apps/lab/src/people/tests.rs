use std::fs;
use std::path::PathBuf;

use super::*;

fn content_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

#[test]
fn passes_a_year_with_the_content_of_the_repository() {
    let report = run(42, 364, &content_folder()).unwrap();

    assert!(report.ends_with("every total was exact every day"));
    assert!(report.contains("inhabitants: 500"));
}

#[test]
fn fails_naming_who_goes_without_when_there_is_no_water() {
    let folder = std::env::temp_dir().join(format!("lab-people-{}", std::process::id()));
    fs::create_dir_all(&folder).unwrap();
    for file in [
        "goods.toml",
        "recipes.toml",
        "system.toml",
        "people.toml",
        "needs.toml",
    ] {
        let text = fs::read_to_string(content_folder().join(file)).unwrap();
        // The two water deposits are the only ones this large.
        let text = text.replace("units = 100000000", "units = 0");
        fs::write(folder.join(file), text).unwrap();
    }

    let result = run(42, 10, &folder);
    fs::remove_dir_all(folder).unwrap();

    assert!(matches!(
        result,
        Err(PeopleProofError::Without { what, .. }) if what == "water"
    ));
}
