//! Largest-remainder (Hamilton) rounding of a whole number of persons over weights: the one
//! routine the pack build and the population module split person counts with (#1629).

/// Splits exactly `total` persons over `out` in proportion to `weights`, which must be finite,
/// non-negative and of a positive sum (or `total` zero): each cell takes the floor of its exact
/// share `total * w / sum`, and the rest go one each to the largest remainders, the earlier index
/// on a tie. Above 2^53 persons the shares round and their floors can exceed `total`; the
/// smallest remainders then give back the surplus. `out` has the length of `weights`.
pub fn largest_remainder(total: u64, weights: &[f64], out: &mut [u64]) {
    assert_eq!(
        weights.len(),
        out.len(),
        "largest_remainder: lengths differ"
    );
    if total == 0 {
        out.fill(0);
        return;
    }
    let sum: f64 = weights.iter().sum();
    assert!(
        sum > 0.0 && sum.is_finite(),
        "largest_remainder: weights sum to {sum}"
    );
    let share = |k: usize| total as f64 * weights[k] / sum;
    let frac = |k: usize| share(k) - libm::floor(share(k));
    for (k, o) in out.iter_mut().enumerate() {
        let x = share(k);
        *o = if x >= total as f64 { total } else { x as u64 };
    }
    let mut order: Vec<usize> = (0..weights.len()).collect();
    order.sort_by(|&i, &j| frac(j).total_cmp(&frac(i)).then(i.cmp(&j)));
    let given: u64 = out.iter().sum();
    let mut over = given.saturating_sub(total);
    while over > 0 {
        for &k in order.iter().rev() {
            if over == 0 {
                break;
            }
            if out[k] > 0 {
                out[k] -= 1;
                over -= 1;
            }
        }
    }
    let mut left = total.saturating_sub(given);
    while left > 0 {
        for &k in &order {
            if left == 0 {
                break;
            }
            out[k] += 1;
            left -= 1;
        }
    }
    debug_assert_eq!(out.iter().sum::<u64>(), total);
}

#[cfg(test)]
mod tests {
    use super::largest_remainder;

    fn split(total: u64, w: &[f64]) -> Vec<u64> {
        let mut out = vec![0; w.len()];
        largest_remainder(total, w, &mut out);
        out
    }

    #[test]
    fn remainders_go_to_the_largest_then_the_earliest() {
        assert_eq!(split(7, &[0.2, 0.4, 0.36, 0.04]), [1, 3, 3, 0]);
        assert_eq!(split(10, &[1.0, 1.0, 1.0]), [4, 3, 3]);
        assert_eq!(split(7, &[0.5, 0.25, 0.25]), [3, 2, 2]);
        assert_eq!(split(0, &[0.0, 0.0]), [0, 0]);
    }

    #[test]
    fn a_count_past_two_to_the_53_still_sums_to_its_total() {
        let big = (1u64 << 60) + 3;
        assert_eq!(split(big, &[0.25; 4]).iter().sum::<u64>(), big);
    }
}
