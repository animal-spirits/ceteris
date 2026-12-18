//! Tests of equal predictive accuracy between a model and a benchmark (spec 15.4;
//! PREREGISTRATION.md section 4). On one long loss series: the Diebold-Mariano test with the
//! Harvey, Leybourne and Newbold correction (ADR 0817) and the Giacomini-White conditional test
//! (ADR 0818), each taking the losses in time order, oldest first. On a panel of countries over a
//! few origins, the scorecard's tests (RFC 0526): the cross-section test of Qu, Timmermann and Zhu
//! (2023) per origin and the time-block t-test of Qu, Timmermann and Zhu (2024) across origins,
//! each taking the losses in the caller's country order. Every differential is
//! `d = model - benchmark`, negative where the model scores better, and sums run in input order.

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

/// The cross-section test of one origin's country losses against a benchmark's (RFC 0526 D1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrossSection {
    /// Countries scored.
    pub n: usize,
    /// Mean loss differential across countries, model minus benchmark.
    pub mean: f64,
    /// The statistic, referred to the standard normal.
    pub statistic: f64,
    /// Two-sided p-value.
    pub p_value: f64,
}

/// The time-block t-test of a panel's losses across origins (RFC 0526 D2).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeBlock {
    /// Origins, one block each.
    pub k: usize,
    /// Mean of the blocks' scaled means `R_j`.
    pub mean: f64,
    /// The statistic, referred to Student's t with `df` degrees of freedom.
    pub statistic: f64,
    /// Degrees of freedom, `K - 1`.
    pub df: f64,
    /// Two-sided p-value.
    pub p_value: f64,
}

/// Fewest countries the cross-section test scores, the smallest cross-section in the Monte Carlo
/// of Qu, Timmermann and Zhu (2023).
pub const MIN_COUNTRIES: usize = 10;

/// Cross-section test of equal expected loss across countries given the origin's realized common
/// shocks (Qu, Timmermann and Zhu 2023, eq. 10, `Q^e`), RFC 0526 D1. With `n` differentials `d_i`,
/// one per country, and mean `dbar`, the statistic is
/// `sqrt(n) dbar / sqrt(sum_i (d_i - dbar)^2 / n)`, referred to the standard normal. Refused
/// below [`MIN_COUNTRIES`] countries and where the differentials do not vary.
pub fn cross_section(model: &[f64], benchmark: &[f64]) -> Result<CrossSection, String> {
    let d = differentials(model, benchmark)?;
    let n = d.len();
    if n < MIN_COUNTRIES {
        return Err(format!(
            "{n} countries, fewer than the {MIN_COUNTRIES} the test needs"
        ));
    }
    let nf = n as f64;
    let mean = d.iter().sum::<f64>() / nf;
    let v = d.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / nf;
    if !(v > 0.0 && v.is_finite()) {
        return Err(format!("cross-section variance {v} is not positive"));
    }
    let statistic = nf.sqrt() * mean / v.sqrt();
    Ok(CrossSection {
        n,
        mean,
        statistic,
        p_value: libm::erfc(statistic.abs() / std::f64::consts::SQRT_2),
    })
}

/// Time-block t-test of equal expected loss across origins (Qu, Timmermann and Zhu 2024, eq. 9),
/// RFC 0526 D2, each origin one block. Block `j` gives `R_j = sqrt(n_j) dbar_j` from its
/// `(model, benchmark)` country losses; with `K` blocks, `Rbar` their mean and
/// `s^2 = sum_j (R_j - Rbar)^2 / (K - 1)`, the statistic `sqrt(K) Rbar / s` is referred to
/// Student's t with `K - 1` degrees of freedom. Refused with fewer than two blocks, an empty
/// block, or blocks that do not vary.
pub fn time_block(blocks: &[(&[f64], &[f64])]) -> Result<TimeBlock, String> {
    let k = blocks.len();
    if k < 2 {
        return Err(format!("{k} origins, fewer than the 2 the test needs"));
    }
    let mut r = Vec::with_capacity(k);
    for (j, (model, benchmark)) in blocks.iter().enumerate() {
        let d = differentials(model, benchmark)?;
        if d.is_empty() {
            return Err(format!("origin {j} has no countries"));
        }
        let nf = d.len() as f64;
        r.push(nf.sqrt() * d.iter().sum::<f64>() / nf);
    }
    let kf = k as f64;
    let mean = r.iter().sum::<f64>() / kf;
    let s2 = r.iter().map(|x| (x - mean) * (x - mean)).sum::<f64>() / (kf - 1.0);
    if !(s2 > 0.0 && s2.is_finite()) {
        return Err(format!("block variance {s2} is not positive"));
    }
    let statistic = kf.sqrt() * mean / s2.sqrt();
    let df = kf - 1.0;
    let p_value =
        statrs::function::beta::beta_reg(df / 2.0, 0.5, df / (df + statistic * statistic));
    Ok(TimeBlock {
        k,
        mean,
        statistic,
        df,
        p_value,
    })
}
