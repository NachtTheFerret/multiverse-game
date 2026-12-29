use super::*;

const TRIAL: &str = "../../content/trial";

#[test]
fn measures_every_year_of_every_seed() {
    let measures =
        measure(Path::new(TRIAL), &mut IdBook::default(), 2, 2).expect("the trial content");

    let calm = measures
        .values
        .values()
        .find(|series| series.pushed.values().any(|&points| points > 0))
        .expect("a value that a link pushes");

    assert_eq!(
        calm.years.iter().map(|&(_, days)| days).collect::<Vec<_>>(),
        [728, 728]
    );
    let cause = calm.main_cause().expect("a cause");
    assert!(cause.ends_with(')') && cause.contains(" (+"), "{cause}");
    assert_eq!(calm.first_year.len(), 364);
    assert!(calm.lowest <= calm.average(1).expect("a first year"));
    assert_eq!(calm.average(3), None);
    assert!(!measures.acts.is_empty());
}

#[test]
fn gives_the_same_measures_for_the_same_content() {
    let once = measure(Path::new(TRIAL), &mut IdBook::default(), 1, 1).expect("the trial content");

    assert_eq!(
        once,
        measure(Path::new(TRIAL), &mut IdBook::default(), 1, 1).expect("the trial content")
    );
}

#[test]
fn names_the_link_that_pushed_the_most() {
    let series = |pushed: &[(&str, i128)]| Series {
        pushed: pushed
            .iter()
            .map(|&(name, by)| (name.to_owned(), by))
            .collect(),
        ..Series::default()
    };

    assert_eq!(series(&[("a", 1), ("b", 3)]).main_cause(), Some("b"));
    assert_eq!(series(&[("a", 0)]).main_cause(), None);
    assert_eq!(series(&[]).main_cause(), None);
}
