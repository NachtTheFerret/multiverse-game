use super::*;

fn at(x: i64, y: i64) -> Position {
    Position { x, y }
}

#[test]
fn leaves_a_disc_by_the_way_it_takes() {
    let ends = [at(0, 0), at(1_000, 0)];

    assert_eq!(way_out(ends, at(0, 0), 100), 102);
    // Behind it, the middle leaves less to go; ahead, more.
    assert_eq!(way_out(ends, at(-60, 0), 100), 42);
    assert_eq!(way_out(ends, at(60, 0), 100), 162);
    assert_eq!(way_out(ends, at(0, 0), 5_000), 1_000);
}

#[test]
fn goes_part_of_the_way_between_two_points() {
    let ends = [at(0, 0), at(300, 400)];

    assert_eq!(between(ends, 100, 500), at(60, 80));
}
