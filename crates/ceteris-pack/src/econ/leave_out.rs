//! Leave-one-out check of the IO imputation (specs/econ/SPEC.md, Economies outside ICIO): each
//! ICIO economy is imputed by the production procedure from the other ICIO economies and scored
//! against its own table, beside the mean over every other donor it could have copied.

use std::collections::BTreeMap;
use std::path::Path;

use super::build::{ADMIN0, BACI, HS_KEY, strings};
use super::goods::Goods;
use super::icio::{ICIO, INSIDE, REGIONS, Rules, impute};
use crate::numeric::median;
use crate::read::baci::{Trade, read_hs_cpa, trade_by_good};
use crate::read::icio::{CountryIo, Wdi, aggregate, load_wdi};
use crate::read::natural_earth::read_codes;
use crate::read::people::{Observed, load_observed, parts};
use crate::read::wdi::Names;

/// The four errors, in this order everywhere.
pub const METRICS: [&str; 4] = ["coefficients", "multipliers", "va_shares", "openness"];
/// One-sided sign-test level of the pass rule.
pub const ALPHA: f64 = 0.05;

/// One held-out ICIO economy.
#[derive(Clone, Debug, PartialEq)]
pub struct HeldOut {
    /// Pack code.
    pub code: String,
    /// The donor the production procedure picked from the other economies.
    pub donor: String,
    /// GDP per person the donor search ranked by (PWT, else WDI), for the income terciles.
    pub income: Option<f64>,
    /// `errors` of the production imputation; NaN where undefined.
    pub imputed: [f64; 4],
    /// Mean `errors` over every other eligible donor the procedure accepts as the only one.
    pub any_donor: [f64; 4],
    pub donors: usize,
}

/// The pass rule on one metric.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    pub metric: &'static str,
    pub median_imputed: f64,
    pub median_any_donor: f64,
    /// Economies where the production imputation beats the any-donor mean; ties and NaN dropped.
    pub wins: usize,
    pub n: usize,
    /// One-sided sign test: P(Binomial(n, 1/2) >= wins).
    pub p: f64,
    pub pass: bool,
}

/// `[coefficients, multipliers, va_shares, openness]` of `got` against `truth`:
/// - coefficients: sum |a_hat - a| X / sum a X, X the true output (weighted absolute difference);
/// - multipliers: mean relative error of the output multipliers 1'(I - A)^-1, goods with output;
/// - va_shares: half the L1 distance of the VA composition by good;
/// - openness: absolute error of the import share M / (X + M - E) over all goods, BACI trade with
///   the imputed against the true output; NaN without trade.
pub fn errors(truth: &CountryIo, got: &CountryIo, trade: Option<&Trade>) -> [f64; 4] {
    let n = truth.output.len();
    let (mut diff, mut flow) = (0.0, 0.0);
    for k in 0..n {
        for g in 0..n {
            diff += (got.io[k][g] - truth.io[k][g]).abs() * truth.output[g];
            flow += truth.io[k][g] * truth.output[g];
        }
    }
    let (m_true, m_got) = (multipliers(&truth.io), multipliers(&got.io));
    let produced: Vec<usize> = (0..n).filter(|&g| truth.output[g] > 0.0).collect();
    let multiplier = produced
        .iter()
        .map(|&g| (m_got[g] - m_true[g]).abs() / m_true[g])
        .sum::<f64>()
        / produced.len() as f64;
    let (va_true, va_got) = (shares(&truth.va), shares(&got.va));
    let va = 0.5 * (0..n).map(|g| (va_got[g] - va_true[g]).abs()).sum::<f64>();
    let openness = trade.map_or(f64::NAN, |t| {
        (import_share(&got.output, t) - import_share(&truth.output, t)).abs()
    });
    [diff / flow, multiplier, va, openness]
}

fn shares(x: &[f64]) -> Vec<f64> {
    let total: f64 = x.iter().sum();
    x.iter().map(|v| v / total).collect()
}

/// Imports over domestic use X + M - E, all goods, million USD; NaN without domestic use.
fn import_share(output: &[f64], t: &Trade) -> f64 {
    let m: f64 = t.imports.iter().sum::<f64>() / 1e6;
    let e: f64 = t.exports.iter().sum::<f64>() / 1e6;
    let used = output.iter().sum::<f64>() + m - e;
    if used > 0.0 { m / used } else { f64::NAN }
}

/// Column sums of (I - A)^-1: solves (I - A)' m = 1 by Gaussian elimination, partial pivoting.
fn multipliers(a: &[Vec<f64>]) -> Vec<f64> {
    let n = a.len();
    let mut m: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            let of = |j: usize| f64::from(u8::from(i == j)) - a[j][i];
            (0..n).map(of).chain([1.0]).collect()
        })
        .collect();
    for c in 0..n {
        let p = (c..n)
            .max_by(|&x, &y| m[x][c].abs().total_cmp(&m[y][c].abs()))
            .unwrap_or(c);
        m.swap(c, p);
        let pivot = m[c].clone();
        for row in &mut m[c + 1..] {
            let f = row[c] / pivot[c];
            for (x, p) in row.iter_mut().zip(&pivot).skip(c) {
                *x -= f * p;
            }
        }
    }
    let mut x = vec![0.0; n];
    for r in (0..n).rev() {
        let s: f64 = (r + 1..n).map(|j| m[r][j] * x[j]).sum();
        x[r] = (m[r][n] - s) / m[r][r];
    }
    x
}

/// Holds out each pack country that is an eligible ICIO economy (WDI GDP and population; not an
/// aggregate), imputes it by `impute` from the rest, and scores it. The any-donor mean runs the
/// same procedure with each other eligible economy as the only one; a donor the procedure
/// refuses (no income in the ranking source) is left out of the mean.
#[allow(clippy::too_many_arguments)]
pub fn leave_one_out(
    goods: &Goods,
    countries: &[(String, String)],
    icio: &BTreeMap<String, CountryIo>,
    wdi: &Wdi,
    obs: &Observed,
    iso: &Names,
    trade: &BTreeMap<String, Trade>,
    rules: &Rules,
) -> Result<Vec<HeldOut>, String> {
    let eligible = |c: &str| wdi.gdp.contains_key(c) && obs.population.contains_key(c);
    let none = BTreeMap::new();
    let mut out = Vec::new();
    for (code, sovereign) in countries {
        let own = iso.get(code).unwrap_or(code);
        let Some(truth) = icio.get(own) else { continue };
        if !eligible(own) {
            continue;
        }
        let one = [(code.clone(), sovereign.clone())];
        let without: BTreeMap<String, CountryIo> = icio
            .iter()
            .filter(|(c, _)| *c != own)
            .map(|(c, v)| (c.clone(), v.clone()))
            .collect();
        let e = impute(goods, &one, &without, wdi, obs, iso, &none, trade, rules)?
            .remove(code)
            .ok_or_else(|| format!("{code}: not imputed"))?;
        let t = trade.get(code);
        let imputed = errors(truth, &e.table, t);
        let mut sums = [0.0; 4];
        let mut counts = [0usize; 4];
        let mut donors = 0;
        for (d, table) in without.iter().filter(|(d, _)| eligible(d)) {
            let only = BTreeMap::from([(d.clone(), table.clone())]);
            let Ok(mut got) = impute(goods, &one, &only, wdi, obs, iso, &none, trade, rules) else {
                continue;
            };
            let Some(got) = got.remove(code) else {
                continue;
            };
            donors += 1;
            for (i, v) in errors(truth, &got.table, t).into_iter().enumerate() {
                if v.is_finite() {
                    sums[i] += v;
                    counts[i] += 1;
                }
            }
        }
        out.push(HeldOut {
            code: code.clone(),
            donor: e.donor.unwrap_or_default(),
            income: obs
                .gdp_per_capita
                .get(own)
                .or_else(|| wdi.income.get(own))
                .copied(),
            imputed,
            any_donor: std::array::from_fn(|i| sums[i] / counts[i] as f64),
            donors,
        });
    }
    Ok(out)
}

/// The pass rule on each metric: the production imputation beats the any-donor mean in more
/// than half the economies where both are finite and unequal, at one-sided sign-test p < `ALPHA`.
pub fn verdicts(rows: &[HeldOut]) -> Vec<Verdict> {
    METRICS
        .iter()
        .enumerate()
        .map(|(i, &metric)| {
            let pairs: Vec<(f64, f64)> = rows
                .iter()
                .map(|r| (r.imputed[i], r.any_donor[i]))
                .filter(|(a, b)| a.is_finite() && b.is_finite())
                .collect();
            let decided: Vec<bool> = pairs
                .iter()
                .filter(|(a, b)| a != b)
                .map(|(a, b)| a < b)
                .collect();
            let (wins, n) = (decided.iter().filter(|w| **w).count(), decided.len());
            let p = sign_test(wins, n);
            Verdict {
                metric,
                median_imputed: median(pairs.iter().map(|p| p.0).collect()).unwrap_or(f64::NAN),
                median_any_donor: median(pairs.iter().map(|p| p.1).collect()).unwrap_or(f64::NAN),
                wins,
                n,
                p,
                pass: 2 * wins > n && p < ALPHA,
            }
        })
        .collect()
}

/// P(Binomial(n, 1/2) >= k).
pub fn sign_test(k: usize, n: usize) -> f64 {
    let ln_choose = |i: usize| {
        libm::lgamma(n as f64 + 1.0)
            - libm::lgamma(i as f64 + 1.0)
            - libm::lgamma((n - i) as f64 + 1.0)
    };
    (k..=n)
        .map(|i| libm::exp(ln_choose(i) - n as f64 * std::f64::consts::LN_2))
        .sum::<f64>()
        .min(1.0)
}

/// Income tercile (0 low, 1 middle, 2 high) of each row by `income`, ranked among the rows that
/// have one, the earlier code on a tie; None without an income.
pub fn terciles(rows: &[HeldOut]) -> Vec<Option<usize>> {
    let mut ranked: Vec<(f64, usize)> = rows
        .iter()
        .enumerate()
        .filter_map(|(i, r)| r.income.map(|x| (x, i)))
        .collect();
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let n = ranked.len();
    let mut out = vec![None; rows.len()];
    for (rank, (_, i)) in ranked.into_iter().enumerate() {
        out[i] = Some(3 * rank / n);
    }
    out
}

/// `leave_one_out` on the sources in `cache` at the origin year of `pack` (its manifest's
/// `config.year`) for its countries, with the pack's rules and BACI trade, as the pack build
/// reads them.
pub fn from_cache(
    goods: &Goods,
    pack: &Path,
    cache: &crate::cache::Cache,
) -> Result<Vec<HeldOut>, String> {
    let year = crate::manifest::config_year(pack)?;
    let [codes, sovereign] = strings(&pack.join("countries.arrow"), ["code", "sovereign"])?;
    let admin0 = cache.open(ADMIN0)?;
    let (iso, _) = read_codes(&admin0)?;
    let obs = load_observed(cache, &admin0, year)?;
    let wdi = load_wdi(cache, year)?;
    let hs = read_hs_cpa(&cache.open(HS_KEY)?)?;
    let trade = trade_by_good(
        &cache.open(BACI)?,
        &goods.hs(&hs),
        goods.len(),
        &iso,
        &codes,
        year,
    )?;
    let real = aggregate(goods, &cache.open(ICIO)?, year)?;
    let countries: Vec<(String, String)> = codes.into_iter().zip(sovereign).collect();
    let parts_of = |c: &str| parts(c, &iso);
    let rules = Rules {
        parts: &parts_of,
        inside: &INSIDE,
        regions: &REGIONS,
    };
    leave_one_out(goods, &countries, &real, &wdi, &obs, &iso, &trade, &rules)
}
