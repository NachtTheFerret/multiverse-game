use std::path::PathBuf;

use super::*;

fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("lab-proof-{name}-{}", std::process::id()))
}

fn content_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

#[test]
fn passes_and_leaves_the_halfway_photo() {
    let folder = folder("passes");
    let path = folder.join("halfway.photo");

    let report = run(42, 1, &content_folder(), &path).unwrap();

    assert!(report.ends_with("PASSED: both worlds are identical"));
    let halfway = photo::load(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(halfway.now().seconds(), SECONDS_PER_YEAR / 2);
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn reports_a_photo_file_it_cannot_write() {
    let folder = folder("unwritable");
    // A folder where the file should be.
    fs::create_dir_all(&folder).unwrap();

    assert!(matches!(
        run(42, 1, &content_folder(), &folder),
        Err(ProofError::File(_))
    ));
    fs::remove_dir_all(folder).unwrap();
}

#[test]
fn fails_when_the_two_worlds_differ() {
    assert!(matches!(
        compare(&World::new(1), &World::new(2)),
        Err(ProofError::Differ { .. })
    ));
}
