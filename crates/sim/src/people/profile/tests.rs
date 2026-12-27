use super::*;

const SLEEP: NeedId = NeedId::new(0);
const HOUR: u64 = 3_600;

fn kinds() -> Vec<NeedKind> {
    vec![NeedKind {
        name: "sleep".into(),
        by: Satisfaction::Rest { lasts: 10 * HOUR },
        every: 20 * HOUR,
    }]
}

fn changes(every: i32, lasts: i32) -> Source {
    Source {
        rhythms: vec![Rhythm {
            need: SLEEP,
            every,
            lasts,
        }],
        ..Source::default()
    }
}

fn gives() -> Source {
    Source {
        gives: vec![SLEEP],
        ..Source::default()
    }
}

fn of(sources: &[Source]) -> Vec<Demand> {
    let acting = (0..sources.len()).map(SourceId::new).collect();
    combine(&kinds(), sources, &acting)
}

fn demand(every: u64, lasts: u64) -> Vec<Demand> {
    vec![Demand {
        need: SLEEP,
        every,
        lasts,
    }]
}

#[test]
fn changes_of_one_rhythm_add_up_in_any_order() {
    let one = of(&[gives(), changes(50, -20), changes(-10, 10)]);
    let other = of(&[changes(-10, 10), changes(50, -20), gives()]);

    assert_eq!(one, demand(28 * HOUR, 9 * HOUR));
    assert_eq!(one, other);
}

#[test]
fn removing_a_need_wins_over_giving_it() {
    let removes = Source {
        removes: vec![SLEEP],
        ..Source::default()
    };

    assert_eq!(of(&[removes, gives()]), []);
}

#[test]
fn a_rhythm_stays_between_a_quarter_and_four_times_its_base() {
    assert_eq!(
        of(&[gives(), changes(-1000, 1000)]),
        demand(5 * HOUR, 40 * HOUR)
    );
}

#[test]
fn a_change_of_rhythm_gives_no_need() {
    assert_eq!(of(&[changes(50, 50)]), []);
}
