//! Tests of equal predictive accuracy between a model and a benchmark (spec 15.4;
//! PREREGISTRATION.md section 4): the Diebold-Mariano test with the Harvey, Leybourne and Newbold
//! correction (ADR 0817) and the Giacomini-White conditional test (ADR 0818). Each takes the two
//! loss series in time order, oldest first, so its differential `d_t = model_t - benchmark_t` is
//! negative where the model scores better. Sums run in time order.

/// A Diebold-Mariano test of one loss series against another (ADR 0817).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DieboldMariano {
    /// Mean loss differential, model minus benchmark.
    pub mean: f64,
    /// The corrected statistic, referred to Student's t with `df` degrees of freedom.
    pub statistic: f64,
    /// Degrees of freedom, `T - 1`.
    pub df: f64,
    /// Two-sided p-value.
    pub p_value: f64,
}

/// A Giacomini-White conditional test of one loss series against another (ADR 0818).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GiacominiWhite {
    /// Pairs scored, `T - tau`.
    pub n: usize,
    /// The Wald statistic, referred to chi-square with 2 degrees of freedom.
    pub statistic: f64,
    /// p-value, `exp(-statistic / 2)`.
    pub p_value: f64,
}

fn differentials(model: &[f64], benchmark: &[f64]) -> Result<Vec<f64>, String> {
    if model.len() != benchmark.len() {
        return Err(format!(
            "{} model losses against {} benchmark losses",
            model.len(),
            benchmark.len()
        ));
    }
    let d: Vec<f64> = model.iter().zip(benchmark).map(|(m, b)| m - b).collect();
    match d.iter().position(|v| !v.is_finite()) {
        Some(t) => Err(format!("loss differential {t} is not finite")),
        None => Ok(d),
    }
}

/// Diebold-Mariano test at horizon `h` (Diebold and Mariano 1995) with the small-sample
/// correction of Harvey, Leybourne and Newbold (1997), ADR 0817. With `T` differentials `d`,
/// mean `dbar` and autocovariances `g_k = sum_{t > k} (d_t - dbar)(d_{t-k} - dbar) / T`, the
/// long-run variance is `V = g_0 + 2 sum_{k=1}^{h-1} g_k` (an `h`-step forecast error is at most
/// MA(h - 1)), the statistic `dbar / sqrt(V / T)` times
/// `sqrt((T + 1 - 2h + h (h - 1) / T) / T)`, referred to Student's t with `T - 1` degrees of
/// freedom. Refused, never patched, where `V` is not positive (the truncated sum can be negative)
/// or the correction's radicand is not.
pub fn diebold_mariano(
    model: &[f64],
    benchmark: &[f64],
    h: usize,
) -> Result<DieboldMariano, String> {
    let d = differentials(model, benchmark)?;
    if h == 0 {
        return Err("the horizon must be at least 1".into());
    }
    let t = d.len();
    if t < 2 || h >= t {
        return Err(format!("{t} differentials cannot test horizon {h}"));
    }
    let n = t as f64;
    let mean = d.iter().sum::<f64>() / n;
    let gamma = |k: usize| -> f64 {
        (k..t)
            .map(|i| (d[i] - mean) * (d[i - k] - mean))
            .sum::<f64>()
            / n
    };
    let v = gamma(0) + 2.0 * (1..h).map(gamma).sum::<f64>();
    if !(v > 0.0 && v.is_finite()) {
        return Err(format!("long-run variance {v} is not positive"));
    }
    let hf = h as f64;
    let radicand = (n + 1.0 - 2.0 * hf + hf * (hf - 1.0) / n) / n;
    if radicand <= 0.0 {
        return Err(format!("{t} differentials are too few for horizon {h}"));
    }
    let statistic = mean / (v / n).sqrt() * radicand.sqrt();
    let df = n - 1.0;
    // P(|T_df| > s) = I_{df / (df + s^2)}(df / 2, 1 / 2), the regularized incomplete beta.
    let p_value =
        statrs::function::beta::beta_reg(df / 2.0, 0.5, df / (df + statistic * statistic));
    Ok(DieboldMariano {
        mean,
        statistic,
        df,
        p_value,
    })
}

/// Giacomini-White conditional test at horizon `tau` (Giacomini and White 2006, Theorem 1),
/// ADR 0818. The test function is `(1, d_{s-tau})`, a constant and the last differential known
/// when the forecast scored at `s` was made, so each `s` from `tau + 1` to `T` gives
/// `z_s = (d_s, d_{s-tau} d_s)`, `n = T - tau` pairs. With `zbar` their mean and uncentred
/// `G_j = sum_{s > j} z_s z_{s-j}' / n`, `Omega = G_0 + sum_{j=1}^{tau-1} (1 - j / tau) (G_j + G_j')`
/// (Newey and West 1987, lag `tau - 1`); the statistic `n zbar' Omega^-1 zbar` is referred to
/// chi-square with 2 degrees of freedom. Refused where `Omega` is not positive definite.
pub fn giacomini_white(
    model: &[f64],
    benchmark: &[f64],
    tau: usize,
) -> Result<GiacominiWhite, String> {
    let d = differentials(model, benchmark)?;
    if tau == 0 {
        return Err("the horizon must be at least 1".into());
    }
    if d.len() <= tau + 1 {
        return Err(format!(
            "{} differentials cannot test horizon {tau}",
            d.len()
        ));
    }
    let z: Vec<[f64; 2]> = (tau..d.len()).map(|s| [d[s], d[s - tau] * d[s]]).collect();
    let n = z.len();
    let nf = n as f64;
    let zbar = [
        z.iter().map(|v| v[0]).sum::<f64>() / nf,
        z.iter().map(|v| v[1]).sum::<f64>() / nf,
    ];
    let lagged = |j: usize| -> [[f64; 2]; 2] {
        let mut g = [[0.0; 2]; 2];
        for s in j..n {
            for (a, row) in g.iter_mut().enumerate() {
                for (b, cell) in row.iter_mut().enumerate() {
                    *cell += z[s][a] * z[s - j][b];
                }
            }
        }
        g.map(|row| row.map(|c| c / nf))
    };
    let mut omega = lagged(0);
    for j in 1..tau {
        let g = lagged(j);
        let w = 1.0 - j as f64 / tau as f64;
        for (a, row) in omega.iter_mut().enumerate() {
            for (b, cell) in row.iter_mut().enumerate() {
                *cell += w * (g[a][b] + g[b][a]);
            }
        }
    }
    let det = omega[0][0] * omega[1][1] - omega[0][1] * omega[1][0];
    if !(omega[0][0] > 0.0 && det > 0.0 && det.is_finite()) {
        return Err(format!(
            "the moment variance is not positive definite (determinant {det})"
        ));
    }
    let quad = (omega[1][1] * zbar[0] * zbar[0] - (omega[0][1] + omega[1][0]) * zbar[0] * zbar[1]
        + omega[0][0] * zbar[1] * zbar[1])
        / det;
    let statistic = nf * quad;
    Ok(GiacominiWhite {
        n,
        statistic,
        p_value: libm::exp(-statistic / 2.0),
    })
}
