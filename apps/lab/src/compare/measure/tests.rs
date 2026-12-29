use super::*;

const TRIAL: &str = "../../content/trial";

#[test]
fn measures_every_year_of_every_seed() {
    let measures = measure(Path::new(TRIAL), 2, 2).expect("the trial content");

    let calm = measures
        .values
        .values()
        .find(|series| series.pushed.values().any(|&points| points > 0))
        .expect("a value that a link pushes");

    assert_eq!(
        calm.years.iter().map(|&(_, days)| days).collect::<Vec<_>>(),
        [728, 728]
    );
    assert!(calm.main_cause().is_some());
    assert!(calm.lowest <= calm.average(1).expect("a first year"));
    assert_eq!(calm.average(3), None);
    assert!(!measures.acts.is_empty());
}

#[test]
fn gives_the_same_measures_for_the_same_content() {
    let once = measure(Path::new(TRIAL), 1, 1).expect("the trial content");

    assert_eq!(
        once,
        measure(Path::new(TRIAL), 1, 1).expect("the trial content")
    );
}
