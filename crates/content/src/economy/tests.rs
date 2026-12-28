use std::path::Path;

use super::*;

#[test]
fn reads_the_economy_of_the_repository() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let economy = load_economy(&folder).unwrap();
    assert_eq!(economy.prices.len(), 10);
    assert_eq!(economy.minimum_wage, Amount::new(7));
}
