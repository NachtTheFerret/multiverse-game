use super::*;

#[test]
fn builds_a_load_that_holds_and_computes_its_days() {
    let report = run(60).expect("a sound load");

    assert!(
        report.starts_with("60 people, 40 properties, 200 links, 3 effects, 50 triggers: median ")
    );
}
