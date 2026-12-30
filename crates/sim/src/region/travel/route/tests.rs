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

#[test]
fn gets_clear_of_what_it_runs_into_on_its_way_out() {
    let ends = [at(0, 0), at(10_000, 0)];

    // Out of the first disc it is in the second, and out of that one in neither.
    let out = clear(ends, &[(at(0, 0), 1_000), (at(1_200, 0), 500)]);

    assert_eq!(out, 1_702);
}

#[test]
fn a_prudent_captain_keeps_more_room_than_a_bold_one() {
    assert_eq!(liked([10, 50], Ordering::Greater), [10, 30]);
    assert_eq!(liked([10, 50], Ordering::Less), [30, 50]);
    assert_eq!(liked([10, 50], Ordering::Equal), [10, 50]);
}

#[test]
fn a_larger_ship_turns_longer_and_never_past_the_most() {
    assert_eq!(bends([1_000, 3_000], 500, 0), 1_500);
    assert_eq!(bends([1_000, 3_000], 500, 5), 2_500);
    assert_eq!(bends([1_000, 3_000], 500, 40), 3_000);
    assert_eq!(bends([1_000, 1_000], 0, 10), 1_000);
}
