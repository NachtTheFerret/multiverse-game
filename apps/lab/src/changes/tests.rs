use std::path::PathBuf;

use super::*;

#[test]
fn passes_a_year_of_arrivals_and_departures_with_the_content_of_the_repository() {
    let content: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");

    let report = run(42, 364, &content).unwrap();

    assert!(report.contains("inhabitants: 480"));
    assert!(report.ends_with("the world ends the same"));
}
