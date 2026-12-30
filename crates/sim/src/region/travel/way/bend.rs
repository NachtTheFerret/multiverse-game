//! Bending a line into a supple one. Each round moves every point by a little of how sharply
//! the line turns there. With nothing in the way, any number of rounds is worked out in one go:
//! the line is a sum of a few waves, and a round only shrinks each of them by its own part.

use std::sync::LazyLock;

use super::{PIECES, narrow};
use crate::region::orbit::sine;

#[allow(
    clippy::cast_possible_truncation,
    reason = "a few dozen pieces, not negative"
)]
const N: usize = PIECES as usize;
// The part of a wave that is left is counted in 2^32nds.
const WHOLE: u128 = 1 << 32;

// One round, moving nothing past the ends: there the line goes on as it came.
pub(super) fn round(line: &mut [[i64; 2]], last: &mut [[i64; 2]]) {
    let end = line.len() - 1;
    last.copy_from_slice(line);
    for (i, point) in line.iter_mut().enumerate().take(end).skip(1) {
        for axis in 0..2 {
            let at = |i: usize| last[i][axis];
            let before = if i > 1 { at(i - 2) } else { 2 * at(0) - at(1) };
            let after = if i + 1 < end {
                at(i + 2)
            } else {
                2 * at(end) - at(end - 1)
            };
            let bend = before - 4 * at(i - 1) + 6 * at(i) - 4 * at(i + 1) + after;
            point[axis] = at(i) - bend * 3 / 50;
        }
    }
}

// The sines of a whole turn cut in twice as many parts as the line has pieces, in 2^30ths:
// every wave reads its points there.
static SINES: LazyLock<[i64; 2 * N]> = LazyLock::new(|| {
    std::array::from_fn(|turn| {
        let angle = ((turn as u64) << 32) / (2 * N as u64);
        sine(u32::try_from(angle).expect("less than a turn"))
    })
});

// What one round leaves of a wave: the longer it is, the more.
fn left(number: usize) -> u128 {
    let angle = ((number as u64) << 32) / (4 * N as u64);
    let half = sine(u32::try_from(angle).expect("a quarter at most"));
    let half = u128::from(half.unsigned_abs());
    let square = (half * half) >> 30;
    let fourth = (square * square) >> 30;
    // 24/25 of the fourth power of the sine of half its angle.
    WHOLE - (fourth << 2) * 24 / 25
}

fn after(mut part: u128, mut rounds: u32) -> u128 {
    let mut left = WHOLE;
    while rounds > 0 {
        if rounds % 2 == 1 {
            left = left * part / WHOLE;
        }
        part = part * part / WHOLE;
        rounds /= 2;
    }
    left
}

/// The line as that many rounds leave it when nothing is in their way.
pub(super) fn rounds(line: &mut [[i64; 2]], rounds: u32) {
    let end = line.len() - 1;
    let (first, last) = (line[0], line[end]);
    let sines = &*SINES;
    for axis in 0..2 {
        // The straight line between the ends, which no round changes.
        let straight = |i: usize| {
            let gap = i128::from(last[axis]) - i128::from(first[axis]);
            i128::from(first[axis]) + gap * i as i128 / i128::from(PIECES)
        };
        // A wave reads the two halves of the line the same, or the same turned over: each
        // point is taken with the one facing it.
        let mut same = [0_i64; N / 2 + 1];
        let mut turned = [0_i64; N / 2 + 1];
        for i in 1..N / 2 {
            let at = |i: usize| narrow(i128::from(line[i][axis]) - straight(i));
            same[i] = at(i) + at(N - i);
            turned[i] = at(i) - at(N - i);
        }
        let middle = narrow(i128::from(line[N / 2][axis]) - straight(N / 2));
        (same[N / 2], turned[N / 2]) = (middle, 0);
        let mut even = [0_i128; N / 2 + 1];
        let mut odd = [0_i128; N / 2 + 1];
        for number in 1..N {
            let part = after(left(number), rounds);
            // The shorter waves are all gone once one is.
            if part == 0 {
                break;
            }
            let wave = |i: usize| i128::from(sines[(number * i) % (2 * N)]);
            let (half, bent) = if number % 2 == 1 {
                (&same, &mut odd)
            } else {
                (&turned, &mut even)
            };
            let amount: i128 = (1..=N / 2).map(|i| i128::from(half[i]) * wave(i)).sum();
            let amount = ((amount >> 30) * part.cast_signed()) >> 32;
            for (i, point) in bent.iter_mut().enumerate().skip(1) {
                *point += amount * wave(i);
            }
        }
        let bent: [i128; N + 1] = std::array::from_fn(|i| match i {
            0 => 0,
            i if i <= N / 2 => odd[i] + even[i],
            i => odd[N - i] - even[N - i],
        });
        for i in 1..end {
            let at = straight(i) + ((bent[i] * 2 / i128::from(PIECES)) >> 30);
            line[i][axis] = narrow(at);
        }
    }
}

#[cfg(test)]
mod tests;
