//! Numerical kernels written once and shared (#1465). The crate depends on no other Ceteris
//! crate, so `ceteris-reference` uses it and stays independent of the crates it checks.
//! Each kernel keeps the operation order of the copies it replaces, so results are bit for bit
//! those of before.

#![warn(missing_docs)]

/// `np.bincount(index, weights, n)`: `out[index[r]] += weights[r]`, in row order.
pub fn bincount(index: &[usize], weights: impl IntoIterator<Item = f64>, n: usize) -> Vec<f64> {
    let mut out = vec![0.0; n];
    for (&i, w) in index.iter().zip(weights) {
        out[i] += w;
    }
    out
}

/// The lower Cholesky factor of the symmetric `a` (row-major, `n` by `n`), written over its
/// lower triangle in place; the upper triangle is left as it was. `None` if a pivot is not
/// positive or is NaN.
pub fn cholesky(a: &mut [f64], n: usize) -> Option<()> {
    for j in 0..n {
        let mut d = a[j * n + j];
        for k in 0..j {
            d -= a[j * n + k] * a[j * n + k];
        }
        if d.is_nan() || d <= 0.0 {
            return None;
        }
        let d = d.sqrt();
        a[j * n + j] = d;
        for i in j + 1..n {
            let mut s = a[i * n + j];
            for k in 0..j {
                s -= a[i * n + k] * a[j * n + k];
            }
            a[i * n + j] = s / d;
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bincount_sums_weights_by_index() {
        assert_eq!(
            bincount(&[0, 2, 0], [1.0, 2.0, 3.0], 3),
            vec![4.0, 0.0, 2.0]
        );
    }

    #[test]
    fn cholesky_factors_a_positive_definite_matrix() {
        let mut a = vec![4.0, 2.0, 2.0, 3.0];
        cholesky(&mut a, 2).unwrap();
        assert_eq!((a[0], a[2], a[3]), (2.0, 1.0, 2f64.sqrt()));
        assert_eq!(a[1], 2.0);
        assert!(cholesky(&mut [1.0, 2.0, 2.0, 1.0], 2).is_none());
    }
}
