use std::path::PathBuf;

use super::*;

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("lab-proof-{name}-{}", std::process::id()))
}

#[test]
fn passes_and_leaves_the_halfway_photo() {
    let folder = folder("passes");
    let mut start = World::new(42);
    start.region_mut(RegionId::default());

    let report = run(&start, 1, &folder).unwrap();

    assert!(report.ends_with("PASSED: both worlds are identical"));
    let halfway = photo::load(&read(&folder, &[RegionId::default()]).unwrap()).unwrap();
    assert_eq!(halfway.now().seconds(), SECONDS_PER_YEAR / 2);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn reports_a_photo_file_it_cannot_write() {
    let folder = folder("unwritable");
    // A folder where a file should be.
    fs::create_dir_all(folder.join("core.photo")).unwrap();

    let refused = run(&World::new(42), 1, &folder);

    assert!(matches!(refused, Err(ProofError::File(_))));
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn fails_when_the_two_worlds_differ() {
    assert!(matches!(
        compare(&World::new(1), &World::new(2)),
        Err(ProofError::Differ { .. })
    ));
}
