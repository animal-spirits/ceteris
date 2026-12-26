//! The held-out H2 checks of ADR 0415 (RFC 0369 D1 A, #707): with s_c fitted to each class's own
//! distance coefficient, that coefficient is a target and no longer a test. Two checks replace it,
//! both on the model's country-pair values at the data state against the data:
//!
//! - per-class theta recovery on ln distw (ADR 0264): PPML of the flows valued at what the importer
//!   pays on ln(1 + tariff) and ln distw, exporter x good and importer x good effects;
//! - the Eaton and Kortum (2002) six distance intervals: PPML of the class's pair value on interval
//!   dummies, the model's profile against the data's.
//!
//! Tolerances are in `specs/econ/SPEC.md`, H2 per theta class, and were fixed before any result.

use ceteris_reference::ppml;

use crate::json::Json;

/// Eaton and Kortum's interval edges in miles; the sixth interval is open above.
const EDGES_MILES: [f64; 5] = [375.0, 750.0, 1500.0, 3000.0, 6000.0];
const KM_PER_MILE: f64 = 1.609_344;
pub const N_INTERVALS: usize = EDGES_MILES.len() + 1;
/// Classes whose theta recovery is gated (ADR 0272 D4): the classes the ln distw control spans.
pub const GATED_CLASSES: [usize; 2] = [0, 1];
/// Relative floor of the theta recovery band.
pub const THETA_REL_TOL: f64 = 0.01;
/// Standard errors in a band.
pub const SE_BAND: f64 = 2.0;

/// The pair values and tariffs of one regression, flat `(exporter * n_c + importer) * n_g + g`.
pub struct Panel<'a> {
    pub n_c: usize,
    pub n_g: usize,
    /// Natural log of the pair distance, row-major `n_c` squared, NaN where absent.
    pub ln_distw: &'a [f64],
    /// The importer's tariff rate on the exporter's good, exporter x importer x good.
    pub tariff: &'a [f64],
    pub theta_class: &'a [usize],
}

impl Panel<'_> {
    fn goods(&self, c: usize) -> Vec<usize> {
        (0..self.n_g)
            .filter(|&g| self.theta_class[g] == c)
            .collect()
    }

    fn linked(&self, e: usize, m: usize) -> bool {
        e != m && self.ln_distw[e * self.n_c + m].is_finite()
    }
}

/// One class's theta recovery.
#[derive(Clone, Debug, PartialEq)]
pub struct ThetaCheck {
    pub class: usize,
    pub theta_c: f64,
    pub theta: f64,
    pub se: f64,
    /// `max(2 se, 1% theta_c)`.
    pub tol: f64,
    pub within: bool,
    pub gated: bool,
}

/// PPML of each class's `pair_value` (as the fit's data-state pair values, FOB) valued at
/// `value * (1 + tariff)` on ln(1 + tariff) and ln distw, pair-clustered: minus the tariff
/// coefficient against the class's theta in `theta_c`. A class without goods or linked pairs is
/// skipped.
pub fn theta_recovery(
    p: &Panel,
    pair_value: &[f64],
    theta_c: &[f64],
) -> Result<Vec<ThetaCheck>, String> {
    let mut out = vec![];
    for (c, &theta_class) in theta_c.iter().enumerate() {
        let goods = p.goods(c);
        let rows: Vec<(usize, usize, usize)> = (0..p.n_c)
            .flat_map(|e| (0..p.n_c).map(move |m| (e, m)))
            .filter(|&(e, m)| p.linked(e, m))
            .flat_map(|(e, m)| goods.iter().map(move |&g| (e, m, g)))
            .collect();
        if rows.is_empty() {
            continue;
        }
        let at = |&(e, m, g): &(usize, usize, usize)| (e * p.n_c + m) * p.n_g + g;
        let tariff: Vec<f64> = rows.iter().map(|r| p.tariff[at(r)]).collect();
        let paid: Vec<f64> = rows
            .iter()
            .zip(&tariff)
            .map(|(r, t)| pair_value[at(r)] * (1.0 + t))
            .collect();
        let ln_d: Vec<f64> = rows
            .iter()
            .map(|&(e, m, _)| p.ln_distw[e * p.n_c + m])
            .collect();
        let fit = ppml::class_tariff_fit(&rows, &paid, &tariff, &[("ln_distw", &ln_d)], true)
            .map_err(|e| format!("theta recovery, class {c}: {e:?}"))?;
        let (theta, se) = (-fit.coef("ln_tariff"), fit.se("ln_tariff"));
        let tol = (SE_BAND * se).max(THETA_REL_TOL * theta_class);
        out.push(ThetaCheck {
            class: c,
            theta_c: theta_class,
            theta,
            se,
            tol,
            within: (theta - theta_class).abs() <= tol,
            gated: GATED_CLASSES.contains(&c),
        });
    }
    Ok(out)
}

/// One distance interval's coefficient, model against data, relative to the first populated one.
#[derive(Clone, Debug, PartialEq)]
pub struct IntervalCheck {
    pub class: usize,
    /// 0-based interval index, `0..N_INTERVALS`.
    pub interval: usize,
    pub model: f64,
    pub data: f64,
    pub data_se: f64,
    /// `|model - data| <= 2 data_se`.
    pub within: bool,
}

fn interval_of(ln_distw: f64) -> usize {
    let km = libm::exp(ln_distw);
    EDGES_MILES
        .iter()
        .take_while(|&&m| km >= m * KM_PER_MILE)
        .count()
}

/// Interval dummy coefficients of `value` (row-major `n_c` squared) with exporter and importer
/// effects, pair-clustered: `(interval, coef, se)` for every populated interval but the first.
fn profile(p: &Panel, value: &[f64]) -> Result<Vec<(usize, f64, f64)>, String> {
    let pairs: Vec<(usize, usize)> = (0..p.n_c)
        .flat_map(|e| (0..p.n_c).map(move |m| (e, m)))
        .filter(|&(e, m)| p.linked(e, m))
        .collect();
    let bin: Vec<usize> = pairs
        .iter()
        .map(|&(e, m)| interval_of(p.ln_distw[e * p.n_c + m]))
        .collect();
    let populated: Vec<usize> = (0..N_INTERVALS).filter(|k| bin.contains(k)).collect();
    if populated.len() < 2 {
        return Ok(vec![]);
    }
    let dummies: Vec<Vec<f64>> = populated[1..]
        .iter()
        .map(|&k| bin.iter().map(|&b| f64::from(u8::from(b == k))).collect())
        .collect();
    let names: Vec<String> = populated[1..].iter().map(|k| format!("d{k}")).collect();
    let regressors: Vec<(&str, &[f64])> = names
        .iter()
        .map(String::as_str)
        .zip(dummies.iter().map(Vec::as_slice))
        .collect();
    let v: Vec<f64> = pairs.iter().map(|&(e, m)| value[e * p.n_c + m]).collect();
    let (ex, im): (Vec<usize>, Vec<usize>) = pairs.iter().copied().unzip();
    let cluster: Vec<usize> = pairs
        .iter()
        .map(|&(e, m)| e.min(m) * p.n_c + e.max(m))
        .collect();
    let fit = ppml::fit_clustered(&v, &ex, &im, &regressors, &cluster)
        .map_err(|e| format!("interval profile: {e:?}"))?;
    Ok(populated[1..]
        .iter()
        .enumerate()
        .map(|(i, &k)| (k, fit.coef[i], fit.se[i]))
        .collect())
}

/// The six-interval profile of each class's flows, model against data: `model_value` and
/// `data_value` are `(exporter * n_c + importer) * n_g + g`. Reported, not gated: an interval
/// populated in the data and the model enters, within 2 data s.e. or not.
pub fn interval_check(
    p: &Panel,
    model_value: &[f64],
    data_value: &[f64],
    n_classes: usize,
) -> Result<Vec<IntervalCheck>, String> {
    let mut out = vec![];
    for c in 0..n_classes {
        let goods = p.goods(c);
        if goods.is_empty() {
            continue;
        }
        let sum = |v: &[f64]| -> Vec<f64> {
            (0..p.n_c * p.n_c)
                .map(|k| goods.iter().map(|&g| v[k * p.n_g + g]).sum())
                .collect()
        };
        let model = profile(p, &sum(model_value))?;
        let data = profile(p, &sum(data_value))?;
        for &(interval, m, _) in &model {
            if let Some(&(_, d, se)) = data.iter().find(|x| x.0 == interval) {
                out.push(IntervalCheck {
                    class: c,
                    interval,
                    model: m,
                    data: d,
                    data_se: se,
                    within: (m - d).abs() <= SE_BAND * se,
                });
            }
        }
    }
    Ok(out)
}

/// Both checks of one fit.
#[derive(Clone, Debug)]
pub struct HeldOut {
    pub theta: Vec<ThetaCheck>,
    pub intervals: Vec<IntervalCheck>,
}

impl HeldOut {
    /// Gated classes whose theta recovery missed its band.
    pub fn misses(&self) -> Vec<usize> {
        self.theta
            .iter()
            .filter(|t| t.gated && !t.within)
            .map(|t| t.class)
            .collect()
    }

    pub fn json(&self) -> Json {
        let flag = |b: bool| Json::Int(i64::from(b));
        let theta = Json::List(
            self.theta
                .iter()
                .map(|t| {
                    Json::object([
                        ("class", Json::Int(t.class as i64)),
                        ("theta_c", Json::Float(t.theta_c)),
                        ("theta", Json::Float(t.theta)),
                        ("se", Json::Float(t.se)),
                        ("tol", Json::Float(t.tol)),
                        ("within", flag(t.within)),
                        ("gated", flag(t.gated)),
                    ])
                })
                .collect(),
        );
        let intervals = Json::List(
            self.intervals
                .iter()
                .map(|i| {
                    Json::object([
                        ("class", Json::Int(i.class as i64)),
                        ("interval", Json::Int(i.interval as i64)),
                        ("model", Json::Float(i.model)),
                        ("data", Json::Float(i.data)),
                        ("data_se", Json::Float(i.data_se)),
                        ("within", flag(i.within)),
                    ])
                })
                .collect(),
        );
        Json::object([("theta_recovery", theta), ("intervals", intervals)])
    }

    pub fn report(&self) -> String {
        let mut s = String::new();
        for t in &self.theta {
            s += &format!(
                "theta recovery class {}: {:.4} against {:.4} (s.e. {:.4}, tolerance {:.4}){}{}\n",
                t.class,
                t.theta,
                t.theta_c,
                t.se,
                t.tol,
                if t.within { "" } else { " MISS" },
                if t.gated { "" } else { " (reported)" },
            );
        }
        for i in &self.intervals {
            s += &format!(
                "interval {} class {}: model {:.4}, data {:.4} (s.e. {:.4}){}\n",
                i.interval,
                i.class,
                i.model,
                i.data,
                i.data_se,
                if i.within { "" } else { " outside" },
            );
        }
        s
    }
}

/// Both checks: `theta_c` per class, the model's data-state `pair_value` and the data's flows,
/// each `(exporter * n_c + importer) * n_g + g`.
pub fn held_out(
    p: &Panel,
    pair_value: &[f64],
    data_flows: &[f64],
    theta_c: &[f64],
) -> Result<HeldOut, String> {
    Ok(HeldOut {
        theta: theta_recovery(p, pair_value, theta_c)?,
        intervals: interval_check(p, pair_value, data_flows, theta_c.len())?,
    })
}
