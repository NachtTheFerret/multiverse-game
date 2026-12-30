use super::*;

// A line with sharp turns, in 256ths of a metre.
fn crooked() -> Vec<[i64; 2]> {
    let point = |i: i64| {
        let across = [0, 9, 4, -7, 2, 8][usize::try_from(i % 6).expect("small")];
        [i * 256_000_000, across * 512_000_000]
    };
    (0..=PIECES).map(point).collect()
}

#[test]
fn bends_in_one_go_as_round_by_round() {
    for count in [1, 40, 900, 4_000] {
        let (mut stepped, mut at_once) = (crooked(), crooked());
        let mut last = stepped.clone();
        for _ in 0..count {
            round(&mut stepped, &mut last);
        }
        rounds(&mut at_once, count);
        for (a, b) in stepped.iter().zip(&at_once) {
            // A few metres of roundings, on a line of 60 000 km.
            assert!(
                a[0].abs_diff(b[0]) < 5_000 && a[1].abs_diff(b[1]) < 5_000,
                "{count}: {a:?} {b:?}"
            );
        }
    }
}
