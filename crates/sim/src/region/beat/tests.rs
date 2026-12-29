use super::*;
use crate::catalog::Rows;
use crate::catalog::records::Rules;

fn points(points: i64) -> Value {
    Value::from_points(points).expect("a small number of points")
}

fn catalog() -> Catalog {
    Catalog::new(Rows {
        rules: Some(Rules {
            levels: [points(16), points(46), points(71), points(89)],
            resistance: points(125),
            reactions: [-2_000, -1_500, -1_000, -500, 0, 500, 1_000, 1_500, 2_000],
            max_intensity: 4,
            max_sensitivity: 2,
            turn_keeps: 70,
            slowest: 10,
            calm_days: 20,
        }),
        ..Rows::default()
    })
    .expect("a sound catalogue")
}

fn moved(kind: PropertyKind, from: i64, target: i64) -> String {
    let limits = Limits {
        min: points(-100),
        max: points(100),
        speed: points(5),
    };
    step(&catalog(), kind, points(from), points(target), limits).to_string()
}

#[test]
fn slows_a_bar_that_leaves_zero_and_not_one_that_comes_back() {
    assert_eq!(moved(PropertyKind::Bar, 50, 80), "53");
    assert_eq!(moved(PropertyKind::Bar, 50, 0), "45");
    assert_eq!(moved(PropertyKind::Bar, -50, -80), "-53");
}

#[test]
fn slows_a_slow_bar_both_ways_and_never_a_number() {
    assert_eq!(moved(PropertyKind::SlowBar, 50, 0), "47");
    assert_eq!(moved(PropertyKind::Number, 50, 80), "55");
}

#[test]
fn never_passes_its_target() {
    assert_eq!(moved(PropertyKind::Number, 50, 52), "52");
}
