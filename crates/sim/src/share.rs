//! Sharing people or goods without losing or inventing a single one.

/// Splits `total` in proportion to `weights`. The units left by rounding go to the largest
/// remainders, then to the first of the list: callers list their parts by identifier.
/// Returns `None` when there is something to share and every weight is zero.
pub fn split(total: u64, weights: &[u64]) -> Option<Vec<u64>> {
    let sum: u128 = weights.iter().copied().map(u128::from).sum();
    if sum == 0 {
        return (total == 0).then(|| vec![0; weights.len()]);
    }
    let mut parts = Vec::with_capacity(weights.len());
    let mut remainders = Vec::with_capacity(weights.len());
    let mut left = total;
    for (index, &weight) in weights.iter().enumerate() {
        let exact = u128::from(total) * u128::from(weight);
        let part = u64::try_from(exact / sum).expect("a part is never larger than the total");
        parts.push(part);
        remainders.push((exact % sum, index));
        left -= part;
    }
    remainders.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for &(_, index) in &remainders {
        if left == 0 {
            break;
        }
        parts[index] += 1;
        left -= 1;
    }
    Some(parts)
}

#[cfg(test)]
mod tests;
