use std::path::PathBuf;

use super::*;

fn content_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

#[test]
fn passes_with_metal_made_and_every_ship_located() {
    let report = run(42, 364, &content_folder()).unwrap();

    assert!(report.ends_with("cargo on its way included"));
    assert!(report.contains("hauler-one: ") && report.contains("hauler-two: "));
}

#[test]
fn fails_when_the_time_is_too_short_to_make_metal() {
    assert!(matches!(
        run(42, 1, &content_folder()),
        Err(MatterProofError::NoMetal)
    ));
}
