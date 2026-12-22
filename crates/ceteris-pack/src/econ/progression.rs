//! Education progression of the 2000 population (RFC 0483 D5, ADR 0720; RFC 0488, ADRs 0730,
//! 0731): per country and sex, the five-year ratios of the Wittgenstein reconstruction's 1995 to
//! 2000 cohort change, the yearly rates fitted so the kernel's step reproduces that change, and
//! the split of the 10-14 outflow on entry to 15-19.
//!
//! The fit runs on real-valued shares. The kernel's integer step differs from it by the
//! rounding of its apportionment.

use std::sync::Arc;

use arrow_array::{ArrayRef, Float64Array, UInt8Array, UInt32Array};

use super::mortality::{self, CountryMortality};
use crate::read::people::{COHORT_EDU, CohortCells};
use crate::read::wpp::BANDS;

pub const TABLE: &str = "econ_progression.arrow";
/// The start band of the entry split, 10-14.
pub const ENTRY: usize = 2;
/// The first band whose education progresses, 15-19.
pub const FIRST: usize = 3;
/// Bands 15-19 to 30-34.
pub const PROGRESS: usize = 4;
/// Transitions k - 1 -> k, k = 1..3.
pub const STEPS: usize = COHORT_EDU - 1;
/// Years between the reconstruction's rows, and of a band.
const YEARS: usize = 5;
const BISECTIONS: usize = 60;
/// A target further than this beyond what a rate in [0, 1] reaches counts as out of reach.
pub const REACH: f64 = 1e-12;

/// Persons, or shares, by education.
pub type Levels = [f64; COHORT_EDU];
/// One sex's stock by band and education.
pub type Stock = [Levels; BANDS];
/// Yearly rates into education 1, 2, 3.
pub type Rates = [f64; STEPS];
/// Five-year survival from start band 15-19 .. 30-34 into the next, by education.
pub type Survival = [Levels; PROGRESS];

/// Shares at education k or above, k = 0..3; `None` for an empty stock.
pub fn at_or_above(levels: &Levels) -> Option<Levels> {
    let total: f64 = levels.iter().sum();
    if total <= 0.0 || !total.is_finite() {
        return None;
    }
    let mut out = [0.0; COHORT_EDU];
    let mut above = 0.0;
    for k in (0..COHORT_EDU).rev() {
        above += levels[k];
        out[k] = above / total;
    }
    out[0] = 1.0;
    Some(out)
}

/// Five-year survival by education of sex `s` under `row`'s Brass tables (its own standard,
/// ADRs 0895, 0896), band a into a + 1 as the ratio of their person-years, each the trapezoid
/// of its edges.
///
/// Estimate: ADR 0720 names the tables of 2000, so 2000 survival stands for 1995 to 2000, and
/// the person-years rule is the one the tables' e15 uses.
pub fn survival(row: &CountryMortality, s: usize) -> Survival {
    let l = row
        .alpha_edu
        .map(|alpha| mortality::survivors(alpha, row.beta, &row.standard[s]));
    std::array::from_fn(|i| {
        let a = FIRST + i;
        std::array::from_fn(|e| (l[e][a + 1] + l[e][a + 2]) / (l[e][a] + l[e][a + 1]))
    })
}

/// The five-year ratios of one sex (ADR 0720), with the number clamped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ratios {
    /// Start band 10-14, then 15-19 .. 30-34.
    pub rho: [Rates; PROGRESS + 1],
    /// Ratios outside [0, 1] before the clamp.
    pub clamped: usize,
}

/// ADR 0720: for start band a in 15-19 .. 30-34, rho_k is the cohort's gain in the share at k
/// or above from `y1995` band a to `y2000` band a + 1, each 2000 count divided by its
/// education's survival, over the 1995 share at exactly k - 1; for 10-14 it is S_k / S_{k-1} of
/// the 2000 15-19 stock. Clamped to [0, 1]; zero where the denominator, or either stock, is
/// zero.
pub fn ratios(y1995: &Stock, y2000: &Stock, survival: &Survival) -> Ratios {
    let mut out = Ratios {
        rho: [[0.0; STEPS]; PROGRESS + 1],
        clamped: 0,
    };
    if let Some(s) = at_or_above(&y2000[FIRST]) {
        for k in 1..COHORT_EDU {
            if s[k - 1] > 0.0 {
                out.rho[0][k - 1] = s[k] / s[k - 1];
            }
        }
    }
    for (i, survival) in survival.iter().enumerate() {
        let a = FIRST + i;
        let alive: Levels = std::array::from_fn(|e| y2000[a + 1][e] / survival[e]);
        let (Some(from), Some(to)) = (at_or_above(&y1995[a]), at_or_above(&alive)) else {
            continue;
        };
        for k in 1..COHORT_EDU {
            let below = from[k - 1] - from[k];
            if below <= 0.0 {
                continue;
            }
            let raw = (to[k] - from[k]) / below;
            if !(0.0..=1.0).contains(&raw) {
                out.clamped += 1;
            }
            out.rho[i + 1][k - 1] = raw.clamp(0.0, 1.0);
        }
    }
    out
}

/// One band's yearly progression, from the top level down: the share `m[k - 1]` of education
/// k - 1 moves to k, so nobody moves twice.
pub fn progress(levels: &mut Levels, m: &Rates) {
    for k in (1..COHORT_EDU).rev() {
        let moved = m[k - 1] * levels[k - 1];
        levels[k - 1] -= moved;
        levels[k] += moved;
    }
}

/// The kernel's ageing tick without deaths, on shares: progression in bands 15-19 .. 30-34 at
/// `rates`, then a fifth of every band but the last moves up (ADR 0722).
pub fn step(stock: &mut Stock, rates: &[Rates; PROGRESS]) {
    for (levels, m) in stock[FIRST..].iter_mut().zip(rates) {
        progress(levels, m);
    }
    for b in (0..BANDS - 1).rev() {
        let (lower, upper) = stock.split_at_mut(b + 1);
        for (from, to) in lower[b].iter_mut().zip(&mut upper[0]) {
            let out = *from / YEARS as f64;
            *from -= out;
            *to += out;
        }
    }
}

/// Shares at k or above of the stock `levels` of band `a`, five ageing ticks later, wherever
/// it has aged to.
pub fn five_years_on(levels: &Levels, a: usize, rates: &[Rates; PROGRESS]) -> Option<Levels> {
    let mut stock: Stock = [[0.0; COHORT_EDU]; BANDS];
    stock[a] = *levels;
    for _ in 0..YEARS {
        step(&mut stock, rates);
    }
    let mut sum = [0.0; COHORT_EDU];
    for levels in &stock {
        for (t, v) in sum.iter_mut().zip(levels) {
            *t += v;
        }
    }
    at_or_above(&sum)
}

/// The 2000 attainment the ratios imply for a 1995 stock with shares `from` at k or above:
/// `T_k = S_k + rho_k (S_{k-1} - S_k)`.
pub fn targets(from: &Levels, rho: &Rates) -> Levels {
    let mut t = *from;
    for k in 1..COHORT_EDU {
        t[k] = from[k] + rho[k - 1] * (from[k - 1] - from[k]);
    }
    t
}

/// The x in [0, 1] where the rising `f` meets `target`, by bisection; the nearer bound, and
/// `true`, where no x does.
fn solve(mut f: impl FnMut(f64) -> f64, target: f64) -> (f64, bool) {
    let low = f(0.0);
    if low >= target - REACH {
        return (0.0, low > target + REACH);
    }
    let high = f(1.0);
    if high <= target + REACH {
        return (1.0, high < target - REACH);
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..BISECTIONS {
        let mid = 0.5 * (lo + hi);
        if f(mid) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    (0.5 * (lo + hi), false)
}

/// ADR 0730: the yearly rates of bands 15-19 .. 30-34 under which [`step`], run five years on
/// each 1995 band stock of `y1995`, gives [`targets`] at every k, with the number of targets
/// out of reach. A band's stock ages through older bands only and its share at k or above
/// depends on the rates into 1..k only, so the bands solve from 30-34 down and each from k = 1
/// up.
pub fn fit_rates(y1995: &Stock, rho: &[Rates; PROGRESS]) -> ([Rates; PROGRESS], usize) {
    let mut rates = [[0.0; STEPS]; PROGRESS];
    let mut out_of_reach = 0;
    for i in (0..PROGRESS).rev() {
        let a = FIRST + i;
        let Some(from) = at_or_above(&y1995[a]) else {
            continue;
        };
        let target = targets(&from, &rho[i]);
        let shares: Levels =
            std::array::from_fn(|e| from[e] - from.get(e + 1).copied().unwrap_or(0.0));
        for k in 1..COHORT_EDU {
            let (m, missed) = solve(
                |m| {
                    let mut trial = rates;
                    trial[i][k - 1] = m;
                    five_years_on(&shares, a, &trial).map_or(0.0, |s| s[k])
                },
                target[k],
            );
            rates[i][k - 1] = m;
            out_of_reach += usize::from(missed);
        }
    }
    (rates, out_of_reach)
}

/// Shares by education of the entrants to 15-19 under the split `r`: `1 - r1`, `r1 (1 - r2)`,
/// `r1 r2 (1 - r3)`, `r1 r2 r3`.
pub fn entry_shares(r: &Rates) -> Levels {
    let mut out = [0.0; COHORT_EDU];
    let mut reach = 1.0;
    for k in 1..COHORT_EDU {
        out[k - 1] = reach * (1.0 - r[k - 1]);
        reach *= r[k - 1];
    }
    out[COHORT_EDU - 1] = reach;
    out
}

/// ADR 0731: the split `r` under which the stationary 15-19 stock has the shares `at` at k or
/// above (the reconstruction's 2000 15-19 stock), with the number of targets out of reach. The
/// stationary stock under a constant inflow, the rates `m` and the ageing of a fifth satisfies
/// `c_k = 4/5 (c_k + m_k (c_{k-1} - c_k)) + 1/5 E_k`, E the entrants' shares at k or above.
///
/// Estimate: the stock is the one just after an ageing tick, the state the model holds between
/// ticks.
pub fn fit_entry(at: &Levels, m: &Rates) -> (Rates, usize) {
    let mut r = [0.0; STEPS];
    let mut out_of_reach = 0;
    // entrants' and the stock's shares at k - 1 or above
    let (mut entering, mut below) = (1.0, 1.0);
    for k in 1..COHORT_EDU {
        let rate = m[k - 1];
        let stock = |x: f64| (4.0 * rate * below + entering * x) / (1.0 + 4.0 * rate);
        let (x, missed) = solve(stock, at[k]);
        r[k - 1] = x;
        out_of_reach += usize::from(missed);
        below = stock(x);
        entering *= x;
    }
    (r, out_of_reach)
}

/// One sex of a country's rows: start band 10-14 (the entry split), then 15-19 .. 30-34.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BySex {
    pub rho: [Rates; PROGRESS + 1],
    pub rate: [Rates; PROGRESS + 1],
}

/// A country's rows of `econ_progression`, male then female.
#[derive(Debug, Clone, PartialEq)]
pub struct CountryProgression {
    pub sexes: [BySex; 2],
    /// Ratios clamped to [0, 1].
    pub clamped: usize,
    /// Rates and entry shares at a bound short of their target.
    pub out_of_reach: usize,
}

/// The ratios, fitted rates and entry split of the country whose reconstruction rows are
/// `y1995` and `y2000`, with five-year survival `survival` by sex.
pub fn country(
    y1995: &CohortCells,
    y2000: &CohortCells,
    survival: &[Survival; 2],
) -> CountryProgression {
    let (mut clamped, mut out_of_reach) = (0, 0);
    let sexes = std::array::from_fn(|s| {
        let ratios = ratios(&y1995[s], &y2000[s], &survival[s]);
        let rho: [Rates; PROGRESS] = std::array::from_fn(|i| ratios.rho[i + 1]);
        let (rates, missed) = fit_rates(&y1995[s], &rho);
        let (entry, entry_missed) = match at_or_above(&y2000[s][FIRST]) {
            Some(at) => fit_entry(&at, &rates[0]),
            None => ([0.0; STEPS], 0),
        };
        clamped += ratios.clamped;
        out_of_reach += missed + entry_missed;
        BySex {
            rho: ratios.rho,
            rate: std::array::from_fn(|b| if b == 0 { entry } else { rates[b - 1] }),
        }
    });
    CountryProgression {
        sexes,
        clamped,
        out_of_reach,
    }
}

/// `econ_progression.arrow`: per pack country in `econ_countries` order, sex (0 male, 1 female)
/// and start band 2..6, the ratios `rho_1..3` and the rates `rate_1..3` (band 2 the entry
/// split).
pub fn columns(rows: &[CountryProgression]) -> Result<Vec<(String, ArrayRef)>, String> {
    let cells = || {
        (0..rows.len())
            .flat_map(|c| (0..2).flat_map(move |s| (0..=PROGRESS).map(move |b| (c, s, b))))
    };
    let country = |c: usize| u32::try_from(c).map_err(|_| "too many countries for uint32");
    let mut out: Vec<(String, ArrayRef)> = vec![
        (
            "country".into(),
            Arc::new(
                cells()
                    .map(|(c, ..)| country(c))
                    .collect::<Result<UInt32Array, _>>()?,
            ),
        ),
        (
            "sex".into(),
            Arc::new(UInt8Array::from_iter_values(
                cells().map(|(_, s, _)| s as u8),
            )),
        ),
        (
            "band".into(),
            Arc::new(UInt8Array::from_iter_values(
                cells().map(|(.., b)| (ENTRY + b) as u8),
            )),
        ),
    ];
    for k in 0..STEPS {
        out.push((
            format!("rho_{}", k + 1),
            Arc::new(
                cells()
                    .map(|(c, s, b)| rows[c].sexes[s].rho[b][k])
                    .collect::<Float64Array>(),
            ),
        ));
    }
    for k in 0..STEPS {
        out.push((
            format!("rate_{}", k + 1),
            Arc::new(
                cells()
                    .map(|(c, s, b)| rows[c].sexes[s].rate[b][k])
                    .collect::<Float64Array>(),
            ),
        ));
    }
    Ok(out)
}

/// One line: the clamped ratios and the rates and entry shares at a bound short of their
/// target.
pub fn report(rows: &[CountryProgression]) -> String {
    let clamped: usize = rows.iter().map(|r| r.clamped).sum();
    let out_of_reach: usize = rows.iter().map(|r| r.out_of_reach).sum();
    let cells = rows.len() * 2 * PROGRESS * STEPS;
    format!(
        "progression (WIC reconstruction 1995 to 2000): {} countries, {clamped} of {cells} \
         ratios clamped to [0, 1], {out_of_reach} of {} rates and entry shares at a bound short \
         of their target",
        rows.len(),
        rows.len() * 2 * (PROGRESS + 1) * STEPS
    )
}
