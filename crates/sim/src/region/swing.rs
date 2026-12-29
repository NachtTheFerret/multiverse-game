//! A value that keeps turning back moves by smaller and smaller steps, so that two things that
//! push each other to and fro calm down. A target it has not seen lately, or days without
//! moving, give it its pace again.

use serde::{Deserialize, Serialize};

use crate::catalog::Catalog;
use crate::time::{GameTime, SECONDS_PER_DAY};
use crate::value::Value;

// The whole pace, in thousandths.
const WHOLE: u16 = 1_000;

/// Which way a value last moved, and how tired its turns made it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Swing {
    // -1 down, 1 up.
    way: i8,
    // The last day it moved.
    moved: GameTime,
    // Whether it has turned back since it was last calm.
    turned: bool,
    // The pace left, in thousandths.
    pace: u16,
    // The lowest and highest targets it has headed for since it was last calm.
    low: Value,
    high: Value,
}

impl Swing {
    /// The speed this value may move at.
    pub(super) fn slowed(self, speed: Value) -> Value {
        // Wider than a value, so that the product cannot overflow before the division.
        let kept = i128::from(speed.thousandths()) * i128::from(self.pace) / i128::from(WHOLE);
        Value::from_thousandths(i64::try_from(kept).expect("less than the speed"))
    }
}

/// The swing of a value that heads for `target`, `way` from where it is: -1, 1, or 0 when it is
/// there. None until it first moves, or in a world without rules.
pub(super) fn turn(
    catalog: &Catalog,
    had: Option<Swing>,
    way: i64,
    target: Value,
    now: GameTime,
) -> Option<Swing> {
    let rules = catalog.rules()?;
    let way = match way {
        0 => None,
        down if down < 0 => Some(-1),
        _ => Some(1),
    };
    let Some(mut swing) = had else {
        return way.map(|way| Swing {
            way,
            moved: now,
            turned: false,
            pace: WHOLE,
            low: target,
            high: target,
        });
    };
    // Calm: it has not moved for a while. A swing that only slows down is not calm.
    let calm = u64::from(rules.calm_days) * SECONDS_PER_DAY;
    if now.seconds().saturating_sub(swing.moved.seconds()) > calm {
        swing.turned = false;
        swing.pace = WHOLE;
        swing.low = target;
        swing.high = target;
    }
    // Something new happens: a war is not one more swing.
    let new = target < swing.low || target > swing.high;
    if new {
        swing.pace = WHOLE;
        swing.low = swing.low.min(target);
        swing.high = swing.high.max(target);
    }
    let Some(way) = way else {
        return Some(swing);
    };
    swing.moved = now;
    if way != swing.way {
        // One turn after a calm is a change like any other: it costs nothing. Turning again
        // is what tires.
        if swing.turned && !new {
            let kept = u32::from(swing.pace) * u32::from(rules.turn_keeps) / 100;
            let kept = u16::try_from(kept).expect("a share of the pace");
            swing.pace = kept.max(u16::from(rules.slowest) * 10);
        }
        swing.way = way;
        swing.turned = true;
    }
    Some(swing)
}

#[cfg(test)]
mod tests;
