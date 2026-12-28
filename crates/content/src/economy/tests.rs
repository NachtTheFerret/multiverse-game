use std::path::Path;

use super::*;

#[test]
fn reads_the_economy_of_the_repository() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let economy = load_economy(&folder).unwrap();
    assert_eq!(economy.prices.len(), 10);
    assert_eq!(economy.minimum_wage, Amount::new(7));
}

#[test]
fn a_world_may_leave_out_the_minimum_wage() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let copy = std::env::temp_dir().join(format!("content-no-minimum-{}", std::process::id()));
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::copy(folder.join("goods.toml"), copy.join("goods.toml")).unwrap();
    let text = std::fs::read_to_string(folder.join("economy.toml")).unwrap();
    let without = text.replace("minimum_wage = 7\n", "");
    assert_ne!(without, text);
    std::fs::write(copy.join("economy.toml"), without).unwrap();

    let economy = load_economy(&copy);

    std::fs::remove_dir_all(copy).unwrap();
    assert_eq!(economy.unwrap().minimum_wage, Amount::new(0));
}
