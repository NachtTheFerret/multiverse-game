use std::path::Path;

use super::*;
use crate::compare::objectives::Bound;

fn measures(value: i64, times: u64) -> Measures {
    let series = Series {
        years: vec![(i128::from(value), 1)],
        lowest: 0,
        highest: value,
        first_year: vec![0, value],
        marks: Default::default(),
        pushed: [("War <here>".to_owned(), 1)].into(),
    };
    Measures {
        values: [(("Ana".to_owned(), "Anger".to_owned()), series)].into(),
        acts: [(("Ana".to_owned(), "Shout".to_owned()), times)].into(),
    }
}

#[test]
fn shows_before_and_after_with_the_main_cause() {
    let asked = Asked {
        before: Path::new("old"),
        after: Path::new("new"),
        years: 1,
        seeds: 2,
        objectives: Path::new("none"),
    };

    let changed = ["link <x> : 20 → 10".to_owned()];

    let page = page(
        &asked,
        &changed,
        &[],
        &measures(39_400, 36),
        &measures(18_600, 1),
    );

    assert!(page.contains("<td>39 → <b>19</b></td>"), "{page}");
    assert!(page.contains("Shout : 18,0 → <b>0,5</b>"), "{page}");
    assert!(page.contains("<li>link &lt;x&gt; : 20 → 10</li>"), "{page}");
    assert!(
        page.contains("change nettement : Anger d'Ana (39 → 19), Shout d'Ana (18,0 → 0,5 par an)"),
        "{page}"
    );
    assert_eq!(page.matches("<polyline").count(), 2);
    // Day 1 at zero, the last one at the value: 39 and 19 of 100.
    assert!(page.contains("points=\"36,160 490,101\""), "{page}");
    assert!(page.contains("points=\"36,160 490,131\""), "{page}");
    assert!(page.contains("jour 2</text>"), "{page}");
    assert!(page.contains("War &lt;here&gt;"), "{page}");
}

#[test]
fn leaves_out_a_value_that_never_moves() {
    let asked = Asked {
        before: Path::new("old"),
        after: Path::new("old"),
        years: 1,
        seeds: 1,
        objectives: Path::new("none"),
    };
    let mut still = measures(10, 0);
    for series in still.values.values_mut() {
        series.lowest = series.highest;
    }

    let page = page(&asked, &[], &[], &still, &still);

    assert!(!page.contains("<td>Anger</td>"));
    assert!(page.contains("Aucun réglage ne diffère."));
}

#[test]
fn says_which_objectives_each_side_holds_to() {
    let asked = Asked {
        before: Path::new("old"),
        after: Path::new("new"),
        years: 1,
        seeds: 2,
        objectives: Path::new("none"),
    };
    let objective: Objective = Objective {
        name: "Calm".to_owned(),
        bound: Bound::ActsAYear {
            acts: vec!["Shout".to_owned()],
            at_most: 3.0,
        },
    };

    let page = page(&asked, &[], &[objective], &measures(1, 36), &measures(1, 1));

    assert!(page.contains("<td>Calm</td><td>18,0 <span"), "{page}");
    assert!(page.contains("✗ raté</span></td><td>0,5 <span"), "{page}");
}
