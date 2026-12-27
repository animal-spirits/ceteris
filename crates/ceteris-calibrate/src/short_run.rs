//! How fast sourcing adjusts to a tariff (RFC 0435, ADRs 0586 to 0590, #200): Boehm, Levchenko
//! and Pandalai-Nayar's (2023) local projection run on the model's own flows after small
//! discriminatory tariff changes, and the one rate rho for every theta class (P53) whose
//! one-year over ten-year elasticity equals theirs (P198).

use std::sync::Arc;

use ceteris_core::entity::{EntityId, Kind};
use ceteris_core::rng::Seed;
use ceteris_core::schedule::SystemId;
use ceteris_econ::ensemble::run_pair_path;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_run::ensemble::ParamPrior;
use ceteris_run::{Edit, EditKind, EditOp, EditSource};
use ceteris_trade::{N_CLASSES, TradeParams};

/// P198: BLP-N's one-year over ten-year elasticity, 0.76 / 2.12 (Figure 2, labelled in the text).
pub const P198: f64 = 0.76 / 2.12;
/// P199: half-width of the uniform tariff draw.
pub const P199: f64 = 0.05;
/// Month of the tariff change, the first month of year 2.
pub const SHOCK: u32 = 24;
/// Horizons h = 0 to 10, h = 0 the year of the change.
pub const HORIZONS: usize = 11;
/// BLP-N's impulse response, h = 0 to 10 (Figure 2; h = 2 to 9 read from the bar labels).
pub const BLPN: [f64; HORIZONS] = [
    0.26, 0.76, 0.85, 1.02, 1.02, 1.24, 1.30, 2.06, 1.90, 1.93, 2.12,
];
/// Each importer's largest exporters in a good, dropped from that importer's sample.
const TOP: usize = 10;
/// The one fixed draw.
const DRAW_SEED: u64 = 0x0435;
/// The half-life bracket in months, and the bisection's resolution.
pub const BRACKET: (f64, f64) = (1.0, 240.0);
pub const RESOLUTION: f64 = 0.5;

/// Monthly rate of half-life `months`.
pub fn rho_of_half_life(months: f64) -> f64 {
    1.0 - libm::exp2(-1.0 / months)
}

/// `trade` with every class adjusting at `rho`.
pub fn with_rho(trade: &TradeParams, rho: f64) -> TradeParams {
    TradeParams {
        rho: [rho; N_CLASSES],
        ..trade.clone()
    }
}

/// Countries with at least one province.
fn with_provinces(inputs: &EconInputs) -> Vec<bool> {
    let mut has = vec![false; inputs.n_countries()];
    for i in 0..inputs.n_provinces() {
        has[inputs.country_of(i)] = true;
    }
    has
}

/// The fixed draw: at [`SHOCK`], every (importer, exporter, tariff group) rate between two
/// countries with provinces moves by a draw uniform on [-P199, P199], floored at 0.
pub fn draw(inputs: &EconInputs) -> Vec<Edit> {
    let nc = inputs.n_countries();
    let has = with_provinces(inputs);
    let mut s = Seed(DRAW_SEED).stream(0, SystemId::OFF_TICK, Kind(0), EntityId(0));
    let mut out = Vec::new();
    for i in (0..nc).filter(|&i| has[i]) {
        for e in (0..nc).filter(|&e| e != i && has[e]) {
            for group in 0..2 {
                let u = P199 * (2.0 * s.uniform() - 1.0);
                let rate = f64::from(inputs.wedges.rate(i, e, group));
                out.push(Edit {
                    tick: SHOCK,
                    source: EditSource::User,
                    god: false,
                    kind: EditKind::Policy,
                    target: format!("tariff.{i}.{e}.{group}"),
                    value: (rate + u).max(0.0),
                    op: EditOp::Set,
                    query: None,
                });
            }
        }
    }
    out
}

/// The realised change in ln(1 + tau) of each (importer, exporter, group), `[(i * nc + e) * 2 +
/// group]`, as the tariffs are stored.
fn regressor(inputs: &EconInputs, edits: &[Edit]) -> Result<Vec<f64>, String> {
    let shocked = ceteris_econ::edit::tariff_inputs(inputs, edits).map_err(|e| format!("{e:?}"))?;
    Ok(inputs
        .wedges
        .tariff
        .iter()
        .zip(&shocked.wedges.tariff)
        .map(|(&a, &b)| libm::log1p(f64::from(b)) - libm::log1p(f64::from(a)))
        .collect())
}

/// One member's annual ex-tariff values at origin prices, `[(e * nc + i) * n_traded + g]`, of
/// year `y` read at tick `12 (y + 1)`.
fn annual(w: &EconWorld) -> Vec<f64> {
    let inp = w.inputs();
    let (ng, nt) = (inp.goods.n(), inp.goods.traded);
    let mean = w.scratch.flows.mean();
    mean.pair_value
        .chunks(ng)
        .flat_map(|c| c[..nt].iter().map(|v| 12.0 * v))
        .collect()
}

/// The model's impulse response: the elasticity (minus the coefficient) at each horizon, and the
/// observations it rests on.
#[derive(Debug, Clone)]
pub struct Response {
    pub elasticity: [f64; HORIZONS],
    pub n: [usize; HORIZONS],
}

impl Response {
    /// One-year over ten-year elasticity.
    pub fn ratio(&self) -> f64 {
        self.elasticity[1] / self.elasticity[HORIZONS - 1]
    }

    /// 15.7's free moment: the one-year elasticity in [0.5, 1.5], and the ten-year over the
    /// one-year at least 1.5.
    pub fn free_moment(&self) -> (bool, bool) {
        let (sr, lr) = (self.elasticity[1], self.elasticity[HORIZONS - 1]);
        ((0.5..=1.5).contains(&sr), lr / sr >= 1.5)
    }
}

/// ADR 0587's measurement at `trade`'s rates: `seeds` members per arm under common random
/// numbers, the baseline against the branch with `edits` (from [`draw`]).
pub fn measure(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    priors: &[ParamPrior],
    edits: &[Edit],
    seeds: &[u64],
) -> Result<Response, String> {
    let nc = inputs.n_countries();
    let nt = inputs.goods.traded;
    let x = regressor(inputs, edits)?;
    let ticks = SHOCK + 12 * HORIZONS as u32;
    let cells = nc * nc * nt;
    // year 1 (the year before the change) baseline, and sums over members of the log difference
    let mut before = vec![0.0; cells];
    let mut diff = vec![[0.0; HORIZONS]; cells];
    let mut positive = vec![[true; HORIZONS]; cells];
    for &seed in seeds {
        let pair = run_pair_path(
            inputs,
            base,
            priors,
            (&[], edits),
            &[seed],
            (ticks, 12),
            annual,
        )
        .map_err(|e| format!("member {seed}: {e:?}"))?;
        let (b, s) = (&pair.baseline[0].outcome, &pair.branch[0].outcome);
        let at = |path: &[(u32, Vec<f64>)], tick: u32| -> Result<Vec<f64>, String> {
            path.iter()
                .find(|(t, _)| *t == tick)
                .map(|(_, v)| v.clone())
                .ok_or_else(|| format!("no record at tick {tick}"))
        };
        for (c, v) in at(b, SHOCK)?.into_iter().enumerate() {
            before[c] += v;
        }
        for h in 0..HORIZONS {
            let tick = SHOCK + 12 * (h as u32 + 1);
            let (vb, vs) = (at(b, tick)?, at(s, tick)?);
            for c in 0..cells {
                if vb[c] > 0.0 && vs[c] > 0.0 && vb[c].is_finite() && vs[c].is_finite() {
                    diff[c][h] += libm::log(vs[c]) - libm::log(vb[c]);
                } else {
                    positive[c][h] = false;
                }
            }
        }
    }
    let k = seeds.len() as f64;
    // each importer's top exporters in each good in the year before
    let mut dropped = vec![false; cells];
    for i in 0..nc {
        for g in 0..nt {
            let mut by: Vec<(usize, f64)> = (0..nc)
                .filter(|&e| e != i)
                .map(|e| (e, before[(e * nc + i) * nt + g]))
                .collect();
            by.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            for &(e, _) in by.iter().take(TOP) {
                dropped[(e * nc + i) * nt + g] = true;
            }
        }
    }
    let has = with_provinces(inputs);
    let mut elasticity = [0.0; HORIZONS];
    let mut n = [0; HORIZONS];
    for h in 0..HORIZONS {
        let mut rows = Vec::new();
        for e in (0..nc).filter(|&e| has[e]) {
            for i in (0..nc).filter(|&i| i != e && has[i]) {
                for g in 0..nt {
                    let c = (e * nc + i) * nt + g;
                    if dropped[c] || !positive[c][h] {
                        continue;
                    }
                    let group = inputs.goods.tariff_group(g);
                    rows.push(Row {
                        a: i * nt + g,
                        b: e * nt + g,
                        x: x[(i * nc + e) * 2 + group],
                        y: diff[c][h] / k,
                    });
                }
            }
        }
        n[h] = rows.len();
        elasticity[h] = -two_way_slope(&rows, nc * nt)
            .ok_or_else(|| format!("h = {h}: no variation in the regressor"))?;
    }
    Ok(Response { elasticity, n })
}

/// One observation with its two fixed-effect cells.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    pub a: usize,
    pub b: usize,
    pub x: f64,
    pub y: f64,
}

/// OLS slope of y on x with fixed effects for cells `a` and `b` (each below `cells`), by
/// Frisch-Waugh-Lovell with alternating projections; `None` if x has no variation left.
pub fn two_way_slope(rows: &[Row], cells: usize) -> Option<f64> {
    let mut x: Vec<f64> = rows.iter().map(|r| r.x).collect();
    let mut y: Vec<f64> = rows.iter().map(|r| r.y).collect();
    let mut count_a = vec![0.0; cells];
    let mut count_b = vec![0.0; cells];
    for r in rows {
        count_a[r.a] += 1.0;
        count_b[r.b] += 1.0;
    }
    let sweep = |v: &mut [f64], cell: fn(&Row) -> usize, count: &[f64]| -> f64 {
        let mut mean = vec![0.0; cells];
        for (r, &u) in rows.iter().zip(v.iter()) {
            mean[cell(r)] += u;
        }
        let mut moved: f64 = 0.0;
        for (r, u) in rows.iter().zip(v.iter_mut()) {
            let m = mean[cell(r)] / count[cell(r)];
            *u -= m;
            moved = moved.max(m.abs());
        }
        moved
    };
    for _ in 0..10_000 {
        let moved = sweep(&mut x, |r| r.a, &count_a)
            .max(sweep(&mut x, |r| r.b, &count_b))
            .max(sweep(&mut y, |r| r.a, &count_a))
            .max(sweep(&mut y, |r| r.b, &count_b));
        if moved < 1e-14 {
            break;
        }
    }
    let sxx: f64 = x.iter().map(|v| v * v).sum();
    let sxy: f64 = x.iter().zip(&y).map(|(a, b)| a * b).sum();
    (sxx > 1e-24).then(|| sxy / sxx)
}

/// ADR 0589's fit.
#[derive(Debug, Clone)]
pub struct Fit {
    /// Each half-life tried and the model's ratio there, in order.
    pub tried: Vec<(f64, f64)>,
    /// The half-life in months where the ratio crosses P198, the bracket's midpoint; `None` when
    /// it does not cross in [`BRACKET`].
    pub half_life: Option<f64>,
}

/// Bisection on the half-life for the root of `ratio(half_life) - P198`, to [`RESOLUTION`].
pub fn fit(mut ratio: impl FnMut(f64) -> Result<f64, String>) -> Result<Fit, String> {
    let (mut lo, mut hi) = BRACKET;
    let mut tried = Vec::new();
    let mut at = |h: f64, tried: &mut Vec<(f64, f64)>| -> Result<f64, String> {
        let r = ratio(h)?;
        tried.push((h, r));
        Ok(r - P198)
    };
    let f_lo = at(lo, &mut tried)?;
    let f_hi = at(hi, &mut tried)?;
    if f_lo.signum() == f_hi.signum() || !f_lo.is_finite() || !f_hi.is_finite() {
        return Ok(Fit {
            tried,
            half_life: None,
        });
    }
    while hi - lo > RESOLUTION {
        let mid = 0.5 * (lo + hi);
        if at(mid, &mut tried)?.signum() == f_lo.signum() {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(Fit {
        tried,
        half_life: Some(0.5 * (lo + hi)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_life_maps_to_rate() {
        assert!((rho_of_half_life(1.0) - 0.5).abs() < 1e-15);
        let r = rho_of_half_life(24.0);
        assert!(((1.0 - r).powi(24) - 0.5).abs() < 1e-12);
    }

    #[test]
    fn target_is_the_labelled_ratio() {
        assert_eq!(P198, BLPN[1] / BLPN[10]);
    }

    #[test]
    fn two_way_slope_recovers_beta_under_both_effects() {
        let (na, nb) = (7, 5);
        let mut s = Seed(9).stream(0, SystemId::OFF_TICK, Kind(0), EntityId(0));
        let fa: Vec<f64> = (0..na).map(|_| s.normal()).collect();
        let fb: Vec<f64> = (0..nb).map(|_| s.normal()).collect();
        let mut rows = Vec::new();
        for (a, &ea) in fa.iter().enumerate() {
            for (b, &eb) in fb.iter().enumerate() {
                if (a + b) % 3 == 0 {
                    continue;
                }
                // x correlated with both effects, so a pooled slope is biased
                let x = 0.5 * ea - 0.3 * eb + s.normal();
                rows.push(Row {
                    a,
                    b: na + b,
                    x,
                    y: -1.7 * x + 2.0 * ea + 3.0 * eb,
                });
            }
        }
        let beta = two_way_slope(&rows, na + nb).unwrap();
        assert!((beta + 1.7).abs() < 1e-9, "{beta}");
    }

    #[test]
    fn two_way_slope_needs_variation() {
        let rows = [Row {
            a: 0,
            b: 1,
            x: 0.3,
            y: 1.0,
        }; 3];
        assert_eq!(two_way_slope(&rows, 2), None);
    }

    #[test]
    fn bisection_finds_the_half_life_of_a_monotone_ratio() {
        // the closed-form share response averaged over the months of year 1 over year 10
        let ratio = |h: f64| -> Result<f64, String> {
            let r = rho_of_half_life(h);
            let year = |y: i32| -> f64 {
                (0..12)
                    .map(|m| 1.0 - (1.0 - r).powi(12 * y + m + 1))
                    .sum::<f64>()
                    / 12.0
            };
            Ok(year(1) / year(10))
        };
        let fit = fit(ratio).unwrap();
        let h = fit.half_life.unwrap();
        assert!(fit.tried.len() <= 2 + 9, "{}", fit.tried.len());
        assert!((ratio(h).unwrap() - P198).abs() < 0.01, "{h}");
        assert!((ratio(h - 1.0).unwrap() - P198) * (ratio(h + 1.0).unwrap() - P198) < 0.0);
    }

    #[test]
    fn fit_fails_when_the_ratio_does_not_cross() {
        let fit = fit(|_| Ok(0.9)).unwrap();
        assert_eq!(fit.half_life, None);
        assert_eq!(fit.tried, vec![(1.0, 0.9), (240.0, 0.9)]);
    }
}
