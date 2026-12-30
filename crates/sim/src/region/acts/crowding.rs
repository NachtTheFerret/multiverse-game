//! How a crowd weighs on a mood: each one more who does the same act weighs less than the one
//! before, and someone used to crowds hardly feels a small one.

/// One person, or the weight of one, in thousandths.
pub(in crate::region) const ONE_FELT: u64 = 1_000;

// The square root of a number of people, finely enough to tell any two of them apart.
fn root(people: u128) -> u128 {
    (people * 1_000_000_000_000).isqrt()
}

// What the curve of the world gives that many people, both in thousandths. Between two points
// the weight follows the square root of the people, as the curve of the default world does.
fn along(curve: &[[u32; 2]], people: u128) -> u128 {
    let one = u128::from(ONE_FELT);
    let point = |[at, felt]: [u32; 2]| (u128::from(at) * one, u128::from(felt) * one);
    let Some(&last) = curve.last() else {
        return people;
    };
    let (end, most) = point(last);
    // Past its last point the curve goes on as it did over its last doubling of people, so
    // that more always weighs more.
    let half = curve.iter().rev().find(|[at, _]| *at <= last[0] / 2);
    let (from, least) = point(half.copied().unwrap_or([1, 1]));
    let (mut people, mut times) = (people, 0);
    while people > end && from < end {
        people = people * from / end;
        times += 1;
    }
    let next = curve.partition_point(|&[at, _]| u128::from(at) * one < people);
    let felt = match curve.get(..=next).and_then(<[_]>::last_chunk) {
        Some(&[from, to]) => {
            let ((low, below), (high, above)) = (point(from), point(to));
            let gone = root(people.min(high)) - root(low);
            below + (above - below) * gone / (root(high) - root(low))
        }
        None => people.min(one),
    };
    (0..times).fold(felt, |felt, _| felt.saturating_mul(most) / least)
}

/// How many people `count` of them weigh as, in thousandths, on someone used to crowds of
/// `used_to` people (in thousandths too). One always weighs as one.
pub(in crate::region) fn weighed(curve: &[[u32; 2]], count: u64, used_to: u64) -> u64 {
    if count == 0 {
        return 0;
    }
    let one = u128::from(ONE_FELT);
    let people = u128::from(count) * one;
    // Between two points far apart the square root may pass the people themselves.
    let extra = along(curve, people).min(people).saturating_sub(one);
    let felt = one + extra.saturating_mul(people) / (people + u128::from(used_to));
    u64::try_from(felt).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests;
