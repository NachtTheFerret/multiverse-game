use super::*;

const ENDS: [Position; 2] = [Position { x: 0, y: 0 }, Position { x: 400_000, y: 0 }];

fn disc(x: i64, y: i64, radius: u64) -> Disc {
    Disc {
        centre: Position { x, y },
        radius,
    }
}

fn captain(seed: u64, bulge: i16) -> Captain {
    Captain {
        seed,
        margin: 30,
        bulge,
        skew: 0,
        side: 0,
        rounds: 1_500,
    }
}

fn nearest_to(line: &[Position], disc: Disc) -> u64 {
    line.windows(2)
        .map(|w| distance(nearest([w[0], w[1]], disc.centre), disc.centre))
        .min()
        .expect("a line")
}

#[test]
fn keeps_off_every_zone_with_room_to_spare() {
    let discs = [
        disc(120_000, 10_000, 40_000),
        disc(280_000, -20_000, 50_000),
    ];
    for seed in 0..5 {
        let line = way(ENDS, &discs, captain(seed, 0)).expect("a way");
        assert_eq!([line[0], line[line.len() - 1]], ENDS);
        for disc in discs {
            assert!(nearest_to(&line, disc) > disc.radius + disc.radius / 10);
        }
    }
}

#[test]
fn two_captains_do_not_draw_the_same_way() {
    let discs = [disc(200_000, 0, 50_000)];
    let bowed = way(ENDS, &discs, captain(1, 40)).expect("a way");
    let other = way(ENDS, &discs, captain(2, -40)).expect("a way");
    assert_ne!(bowed, other);
    assert_eq!(way(ENDS, &discs, captain(1, 40)), Some(bowed));
}

#[test]
fn goes_through_a_field_that_leaves_passages() {
    let mut field = Vec::new();
    for column in 0..4 {
        for row in -2..=2 {
            field.push(disc(
                80_000 + column * 80_000,
                row * 70_000 + column % 2 * 35_000,
                18_000,
            ));
        }
    }
    let line = way(ENDS, &field, captain(3, 20)).expect("a way");
    assert!(field.iter().all(|&d| nearest_to(&line, d) >= d.radius));
}

#[test]
fn finds_no_way_into_a_closed_ring_of_zones() {
    let ring: Vec<_> = CORNERS
        .iter()
        .map(|&(x, y)| disc(400_000 + x * 100, y * 100, 40_000))
        .collect();
    assert_eq!(way(ENDS, &ring, captain(1, 0)), None);
}

// Which way the line turns, piece after piece, ignoring what is nearly straight.
fn turns(line: &[Position]) -> Vec<bool> {
    let mut turns: Vec<bool> = line
        .windows(3)
        .filter_map(|w| {
            let (ax, ay) = (w[1].x - w[0].x, w[1].y - w[0].y);
            let (bx, by) = (w[2].x - w[1].x, w[2].y - w[1].y);
            let turn = i128::from(ax) * i128::from(by) - i128::from(ay) * i128::from(bx);
            (turn.abs() > 200_000).then_some(turn > 0)
        })
        .collect();
    turns.dedup();
    turns
}

#[test]
fn goes_round_one_zone_in_one_curve_whatever_side_the_captain_leans() {
    let discs = [disc(200_000, -10_000, 60_000)];
    for bulge in [-60, 0, 60] {
        let line = way(ENDS, &discs, captain(1, bulge)).expect("a way");
        // Out, round, and back: never a wave on the way.
        assert!(turns(&line).len() <= 3, "{bulge}: {:?}", turns(&line));
    }
}

#[test]
fn leaves_a_way_too_long_to_hold_to_the_curve() {
    let far = [
        ENDS[0],
        Position {
            x: 2 * WIDEST,
            y: 0,
        },
    ];
    assert_eq!(way(far, &[], captain(1, 40)), None);
}
