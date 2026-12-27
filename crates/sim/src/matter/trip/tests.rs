use super::*;

fn at(x: i64, y: i64) -> Point {
    Point { x, y }
}

fn trip() -> Trip {
    Trip {
        from: PlaceId::new(0),
        to: PlaceId::new(1),
        departed: GameTime::from_seconds(100),
        arrives: GameTime::from_seconds(200),
    }
}

#[test]
fn measures_the_straight_line_rounded_down() {
    assert_eq!(at(0, 0).distance(at(3, 4)), 5);
    assert_eq!(at(1, 1).distance(at(0, 0)), 1);
    assert_eq!(at(7, -2).distance(at(7, -2)), 0);
}

#[test]
fn a_stronger_ship_takes_less_time() {
    assert_eq!(duration(1_200, 10), 120 * 3_600);
    assert_eq!(duration(1_200, 20), 60 * 3_600);
    assert_eq!(duration(0, 20), 1);
}

#[test]
fn gives_the_position_at_any_date_of_the_way() {
    let (from, to) = (at(0, 100), at(-1_000, 500));
    let position = |seconds| trip().position(from, to, GameTime::from_seconds(seconds));

    assert_eq!(position(0), from);
    assert_eq!(position(100), from);
    assert_eq!(position(150), at(-500, 300));
    assert_eq!(position(175), at(-750, 400));
    assert_eq!(position(200), to);
    assert_eq!(position(999), to);
}
