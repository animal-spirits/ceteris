//! Nelder-Mead minimisation (Nelder and Mead 1965, the standard coefficients), used for the
//! emulator's hyperparameters. Deterministic: ties keep the lower index.

/// Minimises `f` from `x0` with initial steps `step`; returns the best point and its value.
pub fn minimise<F: Fn(&[f64]) -> f64>(
    f: F,
    x0: &[f64],
    step: f64,
    max_iter: usize,
) -> (Vec<f64>, f64) {
    let n = x0.len();
    let mut simplex: Vec<Vec<f64>> = vec![x0.to_vec()];
    for i in 0..n {
        let mut x = x0.to_vec();
        x[i] += step;
        simplex.push(x);
    }
    let mut fx: Vec<f64> = simplex.iter().map(|x| f(x)).collect();
    for _ in 0..max_iter {
        let mut order: Vec<usize> = (0..=n).collect();
        order.sort_by(|&a, &b| fx[a].total_cmp(&fx[b]).then(a.cmp(&b)));
        simplex = order.iter().map(|&i| simplex[i].clone()).collect();
        fx = order.iter().map(|&i| fx[i]).collect();
        if (fx[n] - fx[0]).abs() <= 1e-10 * (1.0 + fx[0].abs()) {
            break;
        }
        let centroid: Vec<f64> = (0..n)
            .map(|j| simplex[..n].iter().map(|x| x[j]).sum::<f64>() / n as f64)
            .collect();
        let along = |t: f64| -> Vec<f64> {
            (0..n)
                .map(|j| centroid[j] + t * (simplex[n][j] - centroid[j]))
                .collect()
        };
        let xr = along(-1.0);
        let fr = f(&xr);
        if fr < fx[0] {
            let xe = along(-2.0);
            let fe = f(&xe);
            (simplex[n], fx[n]) = if fe < fr { (xe, fe) } else { (xr, fr) };
        } else if fr < fx[n - 1] {
            (simplex[n], fx[n]) = (xr, fr);
        } else {
            let xc = if fr < fx[n] { along(-0.5) } else { along(0.5) };
            let fc = f(&xc);
            if fc < fx[n].min(fr) {
                (simplex[n], fx[n]) = (xc, fc);
            } else {
                for i in 1..=n {
                    simplex[i] = (0..n)
                        .map(|j| simplex[0][j] + 0.5 * (simplex[i][j] - simplex[0][j]))
                        .collect();
                    fx[i] = f(&simplex[i]);
                }
            }
        }
    }
    let best = (0..=n).fold(0, |b, i| if fx[i] < fx[b] { i } else { b });
    (simplex[best].clone(), fx[best])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_rosenbrock_minimum() {
        let f = |x: &[f64]| (1.0 - x[0]).powi(2) + 100.0 * (x[1] - x[0] * x[0]).powi(2);
        let (x, fx) = minimise(f, &[-1.2, 1.0], 0.5, 5000);
        assert!(fx < 1e-8, "{fx}");
        assert!(
            (x[0] - 1.0).abs() < 1e-3 && (x[1] - 1.0).abs() < 1e-3,
            "{x:?}"
        );
    }
}
