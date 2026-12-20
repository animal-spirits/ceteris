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

/// Anderson mixing (Walker and Ni 2011, type II) of a fixed-point map `x -> f(x)`: the last
/// `memory + 1` iterates `x` and residuals `g = f(x) - x`, oldest first.
#[derive(Clone, Debug)]
pub struct Anderson {
    memory: usize,
    xs: Vec<Vec<f64>>,
    gs: Vec<Vec<f64>>,
}

impl Anderson {
    /// An empty history that keeps `memory + 1` iterates, so `memory` differences.
    pub fn new(memory: usize) -> Self {
        Self {
            memory,
            xs: Vec::new(),
            gs: Vec::new(),
        }
    }

    /// Drops the history (a restart).
    pub fn clear(&mut self) {
        self.xs.clear();
        self.gs.clear();
    }

    /// Records the iterate `x` and its residual `g`, dropping the oldest pair once the history
    /// is full. With two or more pairs, the mixed point `f - (dX + dG) gamma`, `f` the map's
    /// value at `x` and `gamma` what `lstsq` gives for `dG gamma = g` (differences as columns);
    /// with one, `None`, the plain step being the caller's.
    pub fn step<E>(
        &mut self,
        x: Vec<f64>,
        g: Vec<f64>,
        f: &[f64],
        lstsq: impl FnOnce(&[Vec<f64>], &[f64]) -> Result<Vec<f64>, E>,
    ) -> Result<Option<Vec<f64>>, E> {
        if self.xs.len() > self.memory {
            self.xs.remove(0);
            self.gs.remove(0);
        }
        self.xs.push(x);
        self.gs.push(g);
        if self.gs.len() < 2 {
            return Ok(None);
        }
        let (dx, dg) = (diffs(&self.xs), diffs(&self.gs));
        let gamma = lstsq(&dg, self.gs.last().expect("pushed above"))?;
        Ok(Some(
            (0..f.len())
                .map(|i| {
                    let mut s = 0.0;
                    for (j, c) in gamma.iter().enumerate() {
                        s += (dx[j][i] + dg[j][i]) * c;
                    }
                    f[i] - s
                })
                .collect(),
        ))
    }
}

/// Successive differences of `history`, as columns.
fn diffs(history: &[Vec<f64>]) -> Vec<Vec<f64>> {
    history
        .windows(2)
        .map(|w| w[1].iter().zip(&w[0]).map(|(b, a)| b - a).collect())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anderson_solves_a_linear_fixed_point() {
        // x = A x + b with A = [[0.5, 0.2], [0.1, 0.3]]: Anderson on a linear map is exact once
        // the history spans the space.
        let map = |x: &[f64]| vec![0.5 * x[0] + 0.2 * x[1] + 1.0, 0.1 * x[0] + 0.3 * x[1] + 2.0];
        let mut h = Anderson::new(4);
        let mut x = vec![0.0, 0.0];
        for _ in 0..4 {
            let f = map(&x);
            let g: Vec<f64> = f.iter().zip(&x).map(|(f, x)| f - x).collect();
            x = h
                .step(x.clone(), g, &f, |c: &[Vec<f64>], b: &[f64]| {
                    least_squares(c, b)
                })
                .unwrap()
                .unwrap_or(f);
        }
        let f = map(&x);
        assert!((f[0] - x[0]).abs() < 1e-12 && (f[1] - x[1]).abs() < 1e-12);
    }

    #[test]
    fn anderson_keeps_memory_plus_one_iterates() {
        let mut h = Anderson::new(1);
        for k in 0..5 {
            let v = vec![k as f64];
            h.step(v.clone(), v.clone(), &v, |c: &[Vec<f64>], _: &[f64]| {
                assert!(c.len() <= 1);
                Ok::<_, ()>(vec![0.0; c.len()])
            })
            .unwrap();
        }
        assert_eq!(h.xs.len(), 2);
    }

    /// Normal-equations least squares for the tests' small, well-conditioned systems.
    fn least_squares(c: &[Vec<f64>], b: &[f64]) -> Result<Vec<f64>, ()> {
        let k = c.len();
        let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
        let mut m: Vec<Vec<f64>> = (0..k)
            .map(|i| {
                (0..k)
                    .map(|j| dot(&c[i], &c[j]))
                    .chain([dot(&c[i], b)])
                    .collect()
            })
            .collect();
        for p in 0..k {
            let pivot = m[p].clone();
            for row in &mut m[p + 1..] {
                let l = row[p] / pivot[p];
                for (x, y) in row[p..].iter_mut().zip(&pivot[p..]) {
                    *x -= l * y;
                }
            }
        }
        let mut x = vec![0.0; k];
        for i in (0..k).rev() {
            x[i] = (m[i][k] - (i + 1..k).map(|j| m[i][j] * x[j]).sum::<f64>()) / m[i][i];
        }
        Ok(x)
    }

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
