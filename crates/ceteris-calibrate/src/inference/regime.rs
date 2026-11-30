//! Regime scans (ADR 0053; Gualdi et al. 2015): each run is classed crisis-prone, cyclical or
//! stable, and posterior mass near a regime boundary in the design is flagged.

use ceteris_core::reduce::fixed_sum;

/// Crisis-prone above this many crisis or clip-binding episodes per decade.
pub const CRISES_PER_DECADE: f64 = 1.0;
/// Significance of Fisher's g test for a cycle.
pub const CYCLE_SIGNIFICANCE: f64 = 0.01;
/// Periods, in years, that count as a cycle.
pub const CYCLE_YEARS: (f64, f64) = (2.0, 12.0);

/// A run's regime.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Regime {
    /// Neither crisis-prone nor cyclical.
    Stable,
    /// A significant cycle in `CYCLE_YEARS`, below the crisis rate.
    Cyclical,
    /// Above `CRISES_PER_DECADE`.
    CrisisProne,
}

/// Largest periodogram ordinate with a period in `CYCLE_YEARS`, as a share of all ordinates, of
/// log `output` detrended by an OLS line; `per_year` points per year.
pub fn cycle_share(output: &[f64], per_year: f64) -> Result<f64, String> {
    let n = output.len();
    if n < 4 || output.iter().any(|y| y.is_nan() || *y <= 0.0) {
        return Err("need 4 or more positive output values".into());
    }
    let y: Vec<f64> = output.iter().map(|v| libm::log(*v)).collect();
    let t: Vec<f64> = (0..n).map(|i| i as f64).collect();
    let (mt, my) = (fixed_sum(&t) / n as f64, fixed_sum(&y) / n as f64);
    let sxy: Vec<f64> = t.iter().zip(&y).map(|(a, b)| (a - mt) * (b - my)).collect();
    let sxx: Vec<f64> = t.iter().map(|a| (a - mt) * (a - mt)).collect();
    let slope = fixed_sum(&sxy) / fixed_sum(&sxx);
    let e: Vec<f64> = (0..n).map(|i| y[i] - my - slope * (t[i] - mt)).collect();
    let m = n / 2;
    let ordinates: Vec<f64> = (1..=m)
        .map(|j| {
            let w = 2.0 * core::f64::consts::PI * j as f64 / n as f64;
            let c: Vec<f64> = (0..n).map(|i| e[i] * libm::cos(w * i as f64)).collect();
            let s: Vec<f64> = (0..n).map(|i| e[i] * libm::sin(w * i as f64)).collect();
            let (c, s) = (fixed_sum(&c), fixed_sum(&s));
            c * c + s * s
        })
        .collect();
    let total = fixed_sum(&ordinates);
    if total <= 0.0 {
        return Ok(0.0);
    }
    let peak = (1..=m)
        .filter(|&j| {
            let years = n as f64 / j as f64 / per_year;
            (CYCLE_YEARS.0..=CYCLE_YEARS.1).contains(&years)
        })
        .map(|j| ordinates[j - 1])
        .fold(0.0, f64::max);
    Ok(peak / total)
}

/// Fisher's g critical value at `CYCLE_SIGNIFICANCE` for `m` ordinates (Fisher 1929).
pub fn cycle_threshold(m: usize) -> f64 {
    let m = m as f64;
    1.0 - libm::pow(CYCLE_SIGNIFICANCE / m, 1.0 / (m - 1.0))
}

/// Regime of a run with `episodes` crisis or clip-binding episodes and real `output` at
/// `per_year` points per year.
pub fn classify(episodes: u32, output: &[f64], per_year: f64) -> Result<Regime, String> {
    let years = output.len() as f64 / per_year;
    if f64::from(episodes) * 10.0 / years > CRISES_PER_DECADE {
        return Ok(Regime::CrisisProne);
    }
    if cycle_share(output, per_year)? > cycle_threshold(output.len() / 2) {
        return Ok(Regime::Cyclical);
    }
    Ok(Regime::Stable)
}

/// Summed weight of the particles whose box of half-width `spacing` holds design points of two or
/// more regimes.
pub fn boundary_mass(
    design: &[Vec<f64>],
    regimes: &[Regime],
    spacing: &[f64],
    particles: &[Vec<f64>],
    weights: &[f64],
) -> f64 {
    let near: Vec<f64> = particles
        .iter()
        .zip(weights)
        .map(|(p, &w)| {
            let mut seen: Option<Regime> = None;
            let mixed = design.iter().zip(regimes).any(|(x, &r)| {
                let inside = x
                    .iter()
                    .zip(p)
                    .zip(spacing)
                    .all(|((a, b), h)| (a - b).abs() <= *h);
                inside && *seen.get_or_insert(r) != r
            });
            if mixed { w } else { 0.0 }
        })
        .collect();
    fixed_sum(&near)
}
