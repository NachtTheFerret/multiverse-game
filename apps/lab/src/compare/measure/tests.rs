use super::*;

const TRIAL: &str = "../../content/trial";

#[test]
fn measures_every_year_of_every_seed() {
    let measures =
        measure(Path::new(TRIAL), &mut IdBook::default(), (2, 2), &[]).expect("the trial content");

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
    let once =
        measure(Path::new(TRIAL), &mut IdBook::default(), (1, 1), &[]).expect("the trial content");

    assert_eq!(
        once,
        measure(Path::new(TRIAL), &mut IdBook::default(), (1, 1), &[]).expect("the trial content")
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

#[test]
fn marks_the_days_far_from_zero_and_the_fastest_rise() {
    let objective = |bound| Objective {
        name: String::new(),
        bound,
    };
    let objectives = [
        objective(Bound::ShareBeyond {
            beyond: 95,
            at_most_percent: 1.0,
        }),
        objective(Bound::DaysToExtreme {
            from: 10,
            to: 70,
            at_least: 30,
        }),
    ];
    let mut series = Series::default();
    let mut calm = BTreeMap::new();
    let key = ("Ana".to_owned(), "a".to_owned());

    for (day, points) in [96, 0, 50, 75, 80, -5, -99].into_iter().enumerate() {
        let day = day as u64;
        mark(
            &mut series,
            &mut calm,
            &key,
            &objectives,
            day,
            points * 1_000,
        );
    }

    // Two days at 95 or beyond; the fastest rise is the one from -5 to -99.
    assert_eq!(series.marks, [(0, 2), (1, 1)].into());
}

#[test]
fn counts_each_member_of_a_group_once_across_the_days_of_its_facts() {
    let id = |counter| Id::new(RegionId::default(), counter);
    let group = Id::new(RegionId::default(), 1);
    let mut acts = GroupActs::default();

    for (fact, members) in [(1, 10), (1, 10), (1, 30), (2, 200)] {
        acts.note(id(fact), group, "riot", members);
    }

    let done: Vec<_> = acts.done().collect();
    assert_eq!(done, [(group, "riot".to_owned(), 230)]);
    assert_eq!([times(230, 100), times(200, 100), times(1, 100)], [3, 2, 1]);
}
