use super::*;

#[test]
fn passes_a_million_operations_with_some_applied_and_some_refused() {
    let report = run(42, 1_000_000).unwrap();

    assert!(report.ends_with("PASSED: every total was exact after every operation"));
    assert!(!report.contains(" 0 applied") && !report.contains(" 0 refused"));
}

#[test]
fn gives_the_same_report_for_the_same_seed() {
    assert_eq!(run(7, 1_000).unwrap(), run(7, 1_000).unwrap());
}
