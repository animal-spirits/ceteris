//! The mortality tables of the 2000 population (RFC 0547, ADRs 0895 to 0898; RFC 0483's ADR
//! 0723; RFC 0489's and RFC 0493's fallbacks): per country and sex a standard survivorship on
//! the edges x = 0, 5, ..., 100 under the Brass relational model
//! logit(1 - l_x) = alpha + beta logit(1 - l_x^std), logit(p) = ln(p / (1 - p)).
//!
//! The standard is the country's own WPP 2024 abridged table for 2000 to age 15 and, above, a
//! reference table solved together with the levels by education (ADR 0896): education 0 at
//! alpha 0, education 1 to 3 at the levels whose e15 (sexes weighted by the 2000 persons aged 15
//! and over) is 1, 3 and 5 years above it, and the reference's edges from 20 to 100 such that the
//! 2000 cohorts' education mix dies at the national table's monthly risk in every band from
//! 15-19 to 95-99, iterated to a fixed point. beta is 1 and the national alpha 0, which bands
//! below 15 die at (ADR 0895). The build stops unless the identities hold (ADR 0898).

use std::collections::BTreeMap;
use std::sync::Arc;

use arrow_array::{ArrayRef, Float64Array, UInt8Array, UInt32Array};

use super::cohorts::Country;
use crate::read::wpp::{BANDS, BySexBand, EDGES, Infant, InfantRows, LifeTables, Table};

/// Each country's standard by sex and age (ADR 0897).
pub const TABLE: &str = "econ_mortality_standard.arrow";
/// Each country's slope, levels, e100 and rate gap (ADR 0897).
pub const COUNTRY_TABLE: &str = "econ_mortality.arrow";
/// The edge of age 15, where the education differentials start; the bands below it die at the
/// national level.
pub const AGE_15: usize = 3;
/// Years of life expectancy at 15 above education 0, for education 0 to 3 (KC et al. 2010;
/// Lutz et al. 2007).
pub const E15_GAP: [f64; 4] = [0.0, 1.0, 3.0, 5.0];
/// ADR 0898: each band's 2000 monthly risk by sex, education mix on the cohorts, equals the
/// national table's within this relative gap.
pub const RISK_TOLERANCE: f64 = 1e-9;
/// ADR 0898: the e15 gaps hold within this many years.
pub const E15_TOLERANCE: f64 = 1e-9;
/// ADR 0896: the fixed point stops once no level moves by more than this, in logit units.
pub const LEVEL_TOLERANCE: f64 = 1e-10;
/// Rounds of the fixed point before the build stops.
const ROUNDS: usize = 200;
/// Halvings of a bisection at most; each stops earlier once its bracket is one float wide.
const BISECTIONS: usize = 2000;
/// Months of a five-year band.
const MONTHS: f64 = 60.0;
/// A level's bracket, either side of 0, in logit units.
const LEVEL_BRACKET: f64 = 20.0;
/// How far above the band's start edge, in logit units, a reference edge is searched.
const EDGE_REACH: f64 = 1000.0;
/// The kernel's age groups below the open one (RFC 0556, ADR 0919): 0, 1 to 4, then the
/// five-year bands 5-9 to 95-99; these age on, the open group 100 and over does not.
pub const GROUPS: usize = EDGES;
/// The kernel's age groups, the open one included: what the rate factor is kept for.
pub const KERNEL_GROUPS: usize = GROUPS + 1;
/// Years of each kernel age group below the open one: 1, 4, then 5.
pub const fn group_years(g: usize) -> f64 {
    match g {
        0 => 1.0,
        1 => 4.0,
        _ => 5.0,
    }
}
/// The sexes as the column names spell them.
pub const SEXES: [&str; 2] = ["male", "female"];

/// A life table the model can use: l starts at 1, falls and stays positive, e is finite and
/// positive and m finite and not negative.
pub fn valid(name: &str, tables: &[Table; 2]) -> Result<(), String> {
    for (s, t) in tables.iter().enumerate() {
        let ok = t.l[0] == 1.0
            && t.l.windows(2).all(|p| p[1] <= p[0])
            && t.l.iter().all(|&l| l > 0.0)
            && t.e.iter().all(|&e| e.is_finite() && e > 0.0)
            && t.m.iter().all(|&m| m.is_finite() && m >= 0.0);
        if !ok {
            return Err(format!("WPP 2000 life table of {name}, sex {s}: {t:?}"));
        }
    }
    Ok(())
}

/// The World's tables by sex: the line of a country with neither rows of its own nor a country
/// to take them from (ADR 0735).
pub fn world(tables: &LifeTables) -> Result<&[Table; 2], String> {
    let world = tables
        .world
        .as_ref()
        .ok_or("WPP life tables: no World table")?;
    valid("World", world)?;
    Ok(world)
}

/// One line: e0 and e15 of the World table by sex, the fallback line.
pub fn report(world: &[Table; 2]) -> String {
    format!(
        "mortality fallback line (WPP World 2000, ADR 0735): e0 {:.2} / {:.2}, e15 {:.2} / {:.2} \
         (male / female)",
        world[0].e[0], world[1].e[0], world[0].e[3], world[1].e[3]
    )
}

/// A country's rows of `econ_mortality_standard` and `econ_mortality` (ADR 0897).
#[derive(Debug, Clone, PartialEq)]
pub struct CountryMortality {
    /// l of the standard by sex at the edges, radix 1: the national table to 15, the reference
    /// table above.
    pub standard: [[f64; EDGES]; 2],
    /// WPP's national life expectancy at each edge by sex (reference only: the open band
    /// closes on `e100`).
    pub e: [[f64; EDGES]; 2],
    /// Brass slope, 1 (ADR 0895).
    pub beta: f64,
    /// National level, which bands below 15 die at: 0 (ADR 0895).
    pub alpha: f64,
    /// Level by education 0 to 3, from 15 (ADR 0896).
    pub alpha_edu: [f64; 4],
    /// Life expectancy at 100, male and female (ADR 0723).
    pub e100: [f64; 2],
    /// The largest relative gap of the kernel's 2000 death rates against WPP's (ADR 0958;
    /// [`rate_gap`]).
    pub rate_gap: f64,
    /// The life table's rates and exits by kernel age group, the rows of ages 0 and 1 and the
    /// 2000 births (RFC 0556; [`life`]).
    pub life: Life,
}

/// A country's life-table flows (RFC 0556), by sex (0 male, 1 female) and kernel age group
/// (group 0 age 0, group 1 ages 1 to 4, group g >= 2 the band from edge g - 1, group 21 the open
/// one), from the national WPP 2000 table, not the education-adjusted standard.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Life {
    /// ADR 0917: the national 2000 table's death rate m over the hazard h of its Brass monthly
    /// risk ([`hazard`]): groups 0 and 1 WPP's `m_0` and `m_{1-4}` over band 0-4's h, group g
    /// band g - 1's m over its h, the open group 1 (its h is its m, `1 / e100`); 1 where both m
    /// and h are zero (equal survivorship at both edges). The kernel's cell dies at its own
    /// hazard times this.
    pub factor: [[f64; KERNEL_GROUPS]; 2],
    /// ADR 0918: the life table's exit rate a year of each group below the open one,
    /// `l_{x+n} / L_x`, `L_x = d_x / m_x`, or `n l_x` where m is zero (so `1 / n`): group 0
    /// `l_1 / L_0`, group 1 `l_5 / L_{1-4}`, group g the band from edge g - 1's.
    pub exit: [[f64; GROUPS]; 2],
    /// WPP's rows of ages 0 and 1 by sex (ADRs 0919, 0920).
    pub infant: [Infant; 2],
    /// The 2000 births (ADR 0919): those of the WPP rows the country's cohorts use, times its
    /// share of those rows' persons aged 0 to 4 ([`births_share`]).
    pub births: f64,
}

/// The hazard a year of the monthly risk of band `a` of the life table `l`,
/// `-12 ln(1 - q)`; the open band's is `1 / e100`.
pub fn hazard(l: &[f64; EDGES], e100: f64, a: usize) -> f64 {
    if a == EDGES - 1 {
        return 1.0 / e100;
    }
    -12.0 * libm::log1p(-national_risk(l, e100, a))
}

/// The life-table flows of the national tables `national` by sex with their rows of ages 0 and
/// 1 `infant` and `births` (RFC 0556, ADRs 0917 to 0919); an error for a band without deaths or
/// person-years, or an infant row that is not a life table's.
pub fn life(national: &[Table; 2], infant: &[Infant; 2], births: f64) -> Result<Life, String> {
    if !(births.is_finite() && births >= 0.0) {
        return Err(format!("births {births}"));
    }
    let mut out = Life {
        factor: [[1.0; KERNEL_GROUPS]; 2],
        exit: [[0.0; GROUPS]; 2],
        infant: *infant,
        births,
    };
    for (s, (t, r)) in national.iter().zip(infant).enumerate() {
        let ok = r.m0.is_finite()
            && r.m0 >= 0.0
            && r.m1.is_finite()
            && r.m1 >= 0.0
            && r.l1 > 0.0
            && r.l1 <= 1.0
            && r.big_l0 > 0.0
            && r.big_l0.is_finite()
            && r.big_l1 > 0.0
            && r.big_l1.is_finite();
        if !ok {
            return Err(format!("sex {s}: rows of ages 0 and 1 {r:?}"));
        }
        let e100 = t.e[EDGES - 1];
        for g in 0..GROUPS {
            let band = g.saturating_sub(1);
            let h = hazard(&t.l, e100, band);
            let m = match g {
                0 => r.m0,
                1 => r.m1,
                _ => t.m[band],
            };
            // ADRs 0917, 0918: a group without deaths (equal survivorship at both edges) dies
            // at nothing whatever its factor, which is 1, and lives `n l_x`
            out.factor[s][g] = match (h > 0.0, m > 0.0) {
                (true, _) => m / h,
                (false, false) => 1.0,
                (false, true) => {
                    return Err(format!(
                        "sex {s} group {g}: death rate {m} where the band's survival gives no \
                         hazard"
                    ));
                }
            };
            out.exit[s][g] = if m > 0.0 {
                match g {
                    0 => r.l1 / r.big_l0,
                    1 => t.l[1] / r.big_l1,
                    _ => t.l[band + 1] * t.m[band] / (t.l[band] - t.l[band + 1]),
                }
            } else {
                1.0 / group_years(g)
            };
            if !(out.factor[s][g].is_finite()
                && out.factor[s][g] >= 0.0
                && out.exit[s][g].is_finite()
                && out.exit[s][g] >= 0.0)
            {
                return Err(format!(
                    "sex {s} group {g}: rate over hazard {}, exit {}",
                    out.factor[s][g], out.exit[s][g]
                ));
            }
        }
    }
    Ok(out)
}

/// ADR 0919's births of a pack country: `births`, those of the WPP rows its cohorts use (summed
/// over a `PARTS` country's parts, ADR 0920), times the country's persons aged 0 to 4,
/// `persons_0`, over those rows' persons aged 0 to 4, `rows_0`: a country with the rows to
/// itself takes their births, and countries that share rows (ADRs 0728, 0742) share them as
/// they share the rows' persons. 0 where the rows have no persons aged 0 to 4.
pub fn births_share(births: f64, persons_0: f64, rows_0: f64) -> f64 {
    if rows_0 > 0.0 {
        births * persons_0 / rows_0
    } else {
        0.0
    }
}

fn logit_death(l: f64) -> f64 {
    libm::log((1.0 - l) / l)
}

/// Survivorship at Brass level `alpha` and slope `beta` over `standard` at edge `i`, with the
/// kernel's arithmetic (`ceteris_econ::pop::Brass`); edge 0 is 1.
fn transformed(standard: &[f64; EDGES], alpha: f64, beta: f64, i: usize) -> f64 {
    if i == 0 {
        return 1.0;
    }
    let y = alpha + beta * logit_death(standard[i]);
    1.0 / (1.0 + libm::exp(y))
}

/// The open band's monthly risk at the life-table rate `1 / e100` (ADR 0723).
fn open_risk(e100: f64) -> f64 {
    1.0 - libm::exp(-1.0 / (12.0 * e100))
}

/// Monthly risk of band `a` at level `alpha` and slope `beta` over `standard`, the kernel's
/// `monthly_q` at one level: the band's survival spread over 60 months; the open band at
/// `1 - exp(-1 / (12 e100))` whatever the level.
pub fn risk(standard: &[f64; EDGES], alpha: f64, beta: f64, e100: f64, a: usize) -> f64 {
    if a == EDGES - 1 {
        return open_risk(e100);
    }
    let ratio = transformed(standard, alpha, beta, a + 1) / transformed(standard, alpha, beta, a);
    1.0 - libm::pow(ratio.clamp(0.0, 1.0), 1.0 / MONTHS)
}

/// The monthly risk of band `a` of the life table `l`: its survival over the band spread over
/// 60 months; the open band at `1 - exp(-1 / (12 e100))`.
pub fn national_risk(l: &[f64; EDGES], e100: f64, a: usize) -> f64 {
    if a == EDGES - 1 {
        return open_risk(e100);
    }
    1.0 - libm::pow((l[a + 1] / l[a]).clamp(0.0, 1.0), 1.0 / MONTHS)
}

/// The level that education `e` dies at in band `a` of `row`: the national level below 15.
fn level(row: &CountryMortality, a: usize, e: usize) -> f64 {
    if a < AGE_15 {
        row.alpha
    } else {
        row.alpha_edu[e]
    }
}

/// The monthly risk of band `a` and sex `s` of `row`, education mix of `cohorts` in that band,
/// as the kernel applies it (persons-weighted mean of each level's risk); `None` for a band
/// without persons.
pub fn mix_risk(row: &CountryMortality, cohorts: &Country, s: usize, a: usize) -> Option<f64> {
    let n = &cohorts.counts[s][a];
    let total: u64 = n.iter().sum();
    if total == 0 {
        return None;
    }
    let deaths: f64 = n
        .iter()
        .enumerate()
        .map(|(e, &k)| {
            k as f64 * risk(&row.standard[s], level(row, a, e), row.beta, row.e100[s], a)
        })
        .sum();
    Some(deaths / total as f64)
}

/// The monthly risk of band `a` and sex `s` of `row` at the education shares `shares`: the
/// shares-weighted mean of each level's risk, the mix [`reference`] solves a band for. With
/// [`shares`]' entry for a band without persons, it is the risk the builder gives that band.
pub fn shares_risk(row: &CountryMortality, shares: &[f64; 4], s: usize, a: usize) -> f64 {
    shares
        .iter()
        .enumerate()
        .map(|(e, &w)| w * risk(&row.standard[s], level(row, a, e), row.beta, row.e100[s], a))
        .sum()
}

/// Survivors of the Brass table at `alpha`, `beta` over `standard`; l_0 stays 1.
pub fn survivors(alpha: f64, beta: f64, standard: &[f64; EDGES]) -> [f64; EDGES] {
    let mut l = [1.0; EDGES];
    for (v, &s) in l.iter_mut().zip(standard).skip(1) {
        *v = 1.0 / (1.0 + libm::exp(alpha + beta * logit_death(s)));
    }
    l
}

/// Life expectancy at 15: person-years by the trapezoid over each five-year interval to 100,
/// then `l_100 e100`, over `l_15`.
pub fn e15(l: &[f64; EDGES], e100: f64) -> f64 {
    let years: f64 = (AGE_15..EDGES - 1)
        .map(|i| 2.5 * (l[i] + l[i + 1]))
        .sum::<f64>()
        + l[EDGES - 1] * e100;
    years / l[AGE_15]
}

/// e15 at level `alpha` and slope 1 over `standard` by sex, averaged over sexes by `w`.
fn mean_e15(standard: &[[f64; EDGES]; 2], alpha: f64, e100: [f64; 2], w: [f64; 2]) -> f64 {
    (0..2)
        .map(|s| w[s] * e15(&survivors(alpha, 1.0, &standard[s]), e100[s]))
        .sum()
}

/// The share of each sex among `cohorts`' persons aged 15 and over.
pub fn adult_weights(cohorts: &Country) -> Result<[f64; 2], String> {
    let by_sex = cohorts.counts.map(|bands| {
        bands[AGE_15..]
            .iter()
            .flatten()
            .map(|&n| n as f64)
            .sum::<f64>()
    });
    let adults = by_sex[0] + by_sex[1];
    if adults <= 0.0 {
        return Err("no persons aged 15 and over".into());
    }
    Ok(by_sex.map(|n| n / adults))
}

/// Whether `cohorts` has anyone aged 15 and over, so [`country`] can weigh its levels.
pub fn has_adults(cohorts: &Country) -> bool {
    adult_weights(cohorts).is_ok()
}

/// The education shares of each band from 15 by sex. A band without persons of that sex takes
/// the shares of the nearest band below it with some, else education 0 alone: such a band has
/// no deaths in 2000, so its shares only place the reference there.
pub fn shares(cohorts: &Country) -> [[[f64; 4]; EDGES]; 2] {
    let mut out = [[[1.0, 0.0, 0.0, 0.0]; EDGES]; 2];
    for (s, bands) in cohorts.counts.iter().enumerate() {
        let mut last = [1.0, 0.0, 0.0, 0.0];
        for a in AGE_15..EDGES {
            let total: u64 = bands[a].iter().sum();
            if total > 0 {
                last = bands[a].map(|n| n as f64 / total as f64);
            }
            out[s][a] = last;
        }
    }
    out
}

/// Bisection of `f`, increasing, for `target` on `[lo, hi]` (`f(lo) <= target <= f(hi)`) until
/// the bracket is one float wide; the end nearer the target.
fn bisect(f: impl Fn(f64) -> f64, target: f64, mut lo: f64, mut hi: f64) -> f64 {
    for _ in 0..BISECTIONS {
        let mid = 0.5 * (lo + hi);
        if mid <= lo || mid >= hi {
            break;
        }
        if f(mid) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    if (f(lo) - target).abs() <= (f(hi) - target).abs() {
        lo
    } else {
        hi
    }
}

/// The reference table of one sex (ADR 0896): `national` to 15; above, edge a + 1 such that the
/// education mix `shares[a]` at the levels `alpha_edu` dies at the national table's monthly risk
/// in band a, band by band from 15-19 to 95-99, each edge by bisection on its logit.
pub fn reference(
    national: &[f64; EDGES],
    alpha_edu: &[f64; 4],
    shares: &[[f64; 4]; EDGES],
) -> Result<[f64; EDGES], String> {
    let mut r = *national;
    for a in AGE_15..EDGES - 1 {
        let target = national_risk(national, 1.0, a);
        let start = logit_death(r[a]);
        let mix = |z: f64| -> f64 {
            let mut t = r;
            t[a + 1] = 1.0 / (1.0 + libm::exp(z));
            shares[a]
                .iter()
                .zip(alpha_edu)
                .map(|(w, &alpha)| w * risk(&t, alpha, 1.0, 1.0, a))
                .sum()
        };
        let mut hi = start + 1.0;
        while mix(hi) < target {
            hi = start + 2.0 * (hi - start);
            if hi - start > EDGE_REACH {
                return Err(format!(
                    "band {a}: no reference edge gives the national monthly risk {target}"
                ));
            }
        }
        let z = bisect(mix, target, start, hi);
        r[a + 1] = (1.0 / (1.0 + libm::exp(z))).min(r[a]);
        if r[a + 1] <= 0.0 {
            return Err(format!("band {a}: the reference edge underflows"));
        }
    }
    Ok(r)
}

/// The levels by education on `reference` (ADR 0896): education 0 at 0, education e at the
/// level whose e15 (sexes weighted by `w`) is [`E15_GAP`][e] years above education 0's, by
/// bisection, e15 falling in alpha.
pub fn levels(
    reference: &[[f64; EDGES]; 2],
    e100: [f64; 2],
    w: [f64; 2],
) -> Result<[f64; 4], String> {
    let at = |alpha: f64| mean_e15(reference, alpha, e100, w);
    let base = at(0.0);
    let mut out = [0.0; 4];
    for (e, alpha) in out.iter_mut().enumerate().skip(1) {
        let target = base + E15_GAP[e];
        let (lo, hi) = (-LEVEL_BRACKET, LEVEL_BRACKET);
        if !(at(lo) >= target && target >= at(hi)) {
            return Err(format!(
                "education {e}: e15 {target} outside the Brass range [{}, {}]",
                at(hi),
                at(lo)
            ));
        }
        // e15 falls in alpha: bisect its negative, which rises
        *alpha = bisect(|x| -at(x), -target, lo, hi);
    }
    Ok(out)
}

/// The reference table by sex and the levels of one country, with the rounds the fixed point
/// took (ADR 0896).
#[derive(Debug, Clone, PartialEq)]
pub struct Solved {
    /// l of the reference table by sex: the national table to 15, solved above.
    pub reference: [[f64; EDGES]; 2],
    /// The levels of education 0 to 3, education 0 at 0.
    pub alpha_edu: [f64; 4],
    /// Rounds of the fixed point.
    pub rounds: usize,
}

/// ADR 0896's fixed point on the national survivorship `national` by sex with life expectancy
/// at 100 `e100` and the 2000 `cohorts`: the levels on the national table first, then the
/// reference for the levels and the levels on the reference in turn, until no level moves by
/// more than [`LEVEL_TOLERANCE`]; the reference is solved once more for the last levels.
pub fn solve(
    national: &[[f64; EDGES]; 2],
    e100: [f64; 2],
    cohorts: &Country,
) -> Result<Solved, String> {
    let w = adult_weights(cohorts)?;
    let shares = shares(cohorts);
    let refs = |alpha: &[f64; 4]| -> Result<[[f64; EDGES]; 2], String> {
        Ok([
            reference(&national[0], alpha, &shares[0]).map_err(|e| format!("sex 0, {e}"))?,
            reference(&national[1], alpha, &shares[1]).map_err(|e| format!("sex 1, {e}"))?,
        ])
    };
    let mut alpha = levels(national, e100, w)?;
    for rounds in 1..=ROUNDS {
        let next = levels(&refs(&alpha)?, e100, w)?;
        let moved = (0..4)
            .map(|e| (next[e] - alpha[e]).abs())
            .fold(0.0, f64::max);
        alpha = next;
        if moved <= LEVEL_TOLERANCE {
            return Ok(Solved {
                reference: refs(&alpha)?,
                alpha_edu: alpha,
                rounds,
            });
        }
    }
    Err(format!(
        "the levels by education reach no fixed point within {LEVEL_TOLERANCE} in {ROUNDS} rounds"
    ))
}

/// What ADR 0898's checks measured on one country: the largest relative gap of a band's
/// monthly risk against the national table's, the largest e15 gap error in years, and the
/// rounds of the fixed point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Checked {
    /// The largest relative gap of a band's monthly risk against the national table's.
    pub risk: f64,
    /// The largest error of an e15 gap, years.
    pub e15: f64,
    /// Rounds of the fixed point.
    pub rounds: usize,
}

/// ADR 0898's identities of `row` against the national survivorship `national` by sex on
/// `cohorts`: every band and sex with persons dies at the national table's monthly risk within
/// [`RISK_TOLERANCE`] relative, and the e15 gaps hold within [`E15_TOLERANCE`] years.
pub fn check(
    row: &CountryMortality,
    national: &[[f64; EDGES]; 2],
    cohorts: &Country,
) -> Result<Checked, String> {
    let mut worst = (0.0, 0, 0, 0.0, 0.0);
    for (s, l) in national.iter().enumerate() {
        for a in 0..EDGES {
            let Some(q) = mix_risk(row, cohorts, s, a) else {
                continue;
            };
            let want = national_risk(l, row.e100[s], a);
            let gap = if want > 0.0 {
                (q / want - 1.0).abs()
            } else if q == 0.0 {
                0.0
            } else {
                f64::INFINITY
            };
            if gap.is_nan() || gap > worst.0 {
                worst = (gap, s, a, q, want);
            }
        }
    }
    let (risk_gap, s, a, q, want) = worst;
    if risk_gap.is_nan() || risk_gap > RISK_TOLERANCE {
        return Err(format!(
            "band {a}, sex {s}: monthly risk {q:e} on the cohorts against the national {want:e}, \
             relative gap {risk_gap:e} above {RISK_TOLERANCE:e} (ADR 0898)"
        ));
    }
    let w = adult_weights(cohorts)?;
    let at = |alpha: f64| mean_e15(&row.standard, alpha, row.e100, w);
    let base = at(row.alpha_edu[0]);
    let mut e15_gap = 0.0;
    for (e, (&alpha, gap_years)) in row.alpha_edu.iter().zip(E15_GAP).enumerate().skip(1) {
        let gap = (at(alpha) - base - gap_years).abs();
        if gap.is_nan() || gap > E15_TOLERANCE {
            return Err(format!(
                "education {e}: e15 gap off by {gap:e} years, above {E15_TOLERANCE:e} (ADR 0898)"
            ));
        }
        e15_gap = f64::max(e15_gap, gap);
    }
    Ok(Checked {
        risk: risk_gap,
        e15: e15_gap,
        rounds: 0,
    })
}

/// The band rate of a monthly risk: twelve months of it, deaths per person-year.
pub fn band_rate(monthly_risk: f64) -> f64 {
    12.0 * monthly_risk
}

/// The kernel's annual death rate of its age group `g` and sex `s` in `row` (ADR 0917): the mean
/// over the persons `n` by education of each level's Brass hazard, times the group's
/// [`Life::factor`]; `None` without persons.
fn group_rate(row: &CountryMortality, n: &[u64; 4], s: usize, g: usize) -> Option<f64> {
    let band = g.saturating_sub(1);
    let total: u64 = n.iter().sum();
    let hazards: f64 = n
        .iter()
        .enumerate()
        .map(|(e, &k)| {
            let q = risk(
                &row.standard[s],
                level(row, band, e),
                row.beta,
                row.e100[s],
                band,
            );
            k as f64 * -12.0 * libm::log1p(-q)
        })
        .sum();
    (total > 0).then(|| row.life.factor[s][g] * hazards / total as f64)
}

/// ADR 0958's `rate_gap`: the largest relative gap of the kernel's 2000 death rates by age group
/// and sex ([`group_rate`] on the cohorts, groups 0 and 1 on band 0-4's) against WPP's, the `m` of
/// `national` and of its rows of ages 0 and 1 `infant`, over the groups with persons; 0 where there
/// is none.
pub fn rate_gap(
    row: &CountryMortality,
    national: &[Table; 2],
    infant: &[Infant; 2],
    cohorts: &Country,
) -> f64 {
    let mut gap: f64 = 0.0;
    for (s, (table, young)) in national.iter().zip(infant).enumerate() {
        for g in 0..KERNEL_GROUPS {
            let wpp = match g {
                0 => young.m0,
                1 => young.m1,
                _ => table.m[g - 1],
            };
            if let Some(m) = group_rate(row, &cohorts.counts[s][g.saturating_sub(1)], s, g) {
                gap = gap.max(relative_gap(m, wpp));
            }
        }
    }
    gap
}

fn relative_gap(model: f64, wpp: f64) -> f64 {
    if wpp > 0.0 {
        (model / wpp - 1.0).abs()
    } else if model == 0.0 {
        0.0
    } else {
        f64::INFINITY
    }
}

/// One country's rows from its national tables by sex, their rows of ages 0 and 1 `infant`,
/// its 2000 `births` and its 2000 cohorts (ADRs 0895 to 0898, 0917 to 0919): beta 1, national
/// alpha 0, the reference and levels of [`solve`], WPP's e100 by sex, the [`rate_gap`] against
/// the tables' m, the [`life`] flows, and what the checks measured; an error if a check fails.
pub fn country(
    national: &[Table; 2],
    infant: &[Infant; 2],
    births: f64,
    cohorts: &Country,
) -> Result<(CountryMortality, Checked), String> {
    valid("the country", national)?;
    let l = [national[0].l, national[1].l];
    let e100 = [national[0].e[EDGES - 1], national[1].e[EDGES - 1]];
    let solved = solve(&l, e100, cohorts)?;
    let mut row = CountryMortality {
        standard: solved.reference,
        e: [national[0].e, national[1].e],
        beta: 1.0,
        alpha: 0.0,
        alpha_edu: solved.alpha_edu,
        e100,
        rate_gap: 0.0,
        life: life(national, infant, births)?,
    };
    let checked = Checked {
        rounds: solved.rounds,
        ..check(&row, &l, cohorts)?
    };
    row.rate_gap = rate_gap(&row, national, infant, cohorts);
    Ok((row, checked))
}

/// The World line (ADR 0735): the World table as the standard at slope 1 and level 0 at every
/// education, its e100; its [`rate_gap`] at that one level; its
/// [`life`] flows from the World table and the World's rows of ages 0 and 1 `infant`, births 0
/// (each country's are set from its own persons, [`births_share`]).
pub fn world_row(world: &[Table; 2], infant: &[Infant; 2]) -> Result<CountryMortality, String> {
    let e100 = [world[0].e[EDGES - 1], world[1].e[EDGES - 1]];
    let mut row = CountryMortality {
        standard: [world[0].l, world[1].l],
        e: [world[0].e, world[1].e],
        beta: 1.0,
        alpha: 0.0,
        alpha_edu: [0.0; 4],
        e100,
        rate_gap: 0.0,
        life: life(world, infant, 0.0).map_err(|e| format!("World: {e}"))?,
    };
    let one_level = Country {
        counts: [[[1, 0, 0, 0]; BANDS]; 2],
        donor: None,
    };
    row.rate_gap = rate_gap(&row, world, infant, &one_level);
    Ok(row)
}

/// ADR 0944: the builder refuses a split country whose e0 is off the e0 its own l and m
/// imply by more than this many years.
pub const E0_IDENTITY_TOLERANCE: f64 = 1e-9;

/// The e0 that the life table `t` implies from its own l and m, `sum_b (l_b - l_{b+1}) / m_b +
/// l_100 e_100`, a band without deaths living `5 l_b`: the stationary e0 of its death rates and
/// of the exits `l_{b+1} m_b / (l_b - l_{b+1})` (ADRs 0918, 0923, 0944).
pub fn implied_e0(t: &Table) -> f64 {
    let mut e = 0.0;
    for b in 0..EDGES - 1 {
        e += if t.m[b] > 0.0 {
            (t.l[b] - t.l[b + 1]) / t.m[b]
        } else {
            5.0 * t.l[b]
        };
    }
    e + t.l[EDGES - 1] * t.e[EDGES - 1]
}

/// The rates of one band pooled over a split country's parts (ADR 0941): `sum_k w_k r_k / sum_k
/// w_k` of each part's `(death rate, exit rate)`.
fn pooled(parts: &[(f64, f64, f64)]) -> (f64, f64) {
    let w: f64 = parts.iter().map(|p| p.0).sum();
    let m = parts.iter().map(|p| p.0 * p.1).sum::<f64>() / w;
    let x = parts.iter().map(|p| p.0 * p.2).sum::<f64>() / w;
    (m, x)
}

/// A part's exit rate from band `b` of its table `t` (ADRs 0918, 0941): `l_{b+1} m_b / (l_b -
/// l_{b+1})`, `1 / 5` where `m_b` is zero, an error where `m_b` is positive and l does not fall.
fn band_exit(t: &Table, b: usize) -> Result<f64, String> {
    let d = t.l[b] - t.l[b + 1];
    match (t.m[b] > 0.0, d > 0.0) {
        (false, _) => Ok(0.2),
        (true, true) => Ok(t.l[b + 1] * t.m[b] / d),
        (true, false) => Err(format!(
            "band {b}: death rate {} where survivorship does not fall",
            t.m[b]
        )),
    }
}

/// The life tables and rows of ages 0 and 1 of a pack country's source economies `parts`, by
/// sex over the parts with a table, rows and persons (RFC 0564). One part keeps its l, e and
/// rows, and its m through the expression below, bit for bit (ADR 0943). Two or more take the
/// life table of their pooled rates (ADRs 0941, 0942): each band's death rate and exit rate to
/// the next band averaged over the parts by their WPP 2000 persons of the sex in the band (of
/// the sex where no part has any there), ages 0 and 1 to 4 over band 0-4's persons split in the
/// ratio of each part's `L_0` to `L_{1-4}`; then `l_{b+1} = l_b x / (m + x)`, `L_b = l_b / (m +
/// x)`, the open band `L = l / m`, `e_100 = 1 / m`, `e_x = T_x / l_x`, band 0-4's rate `(1 -
/// l_5) / (L_0 + L_{1-4})` (ADR 0897). An error where a part's table or rows are not a life
/// table's, or the result misses the e0 identity by more than [`E0_IDENTITY_TOLERANCE`] (ADR
/// 0944).
pub fn country_tables(
    parts: &[String],
    tables: &LifeTables,
    rows: &InfantRows,
    population: &BTreeMap<String, BySexBand>,
) -> Result<([Table; 2], [Infant; 2]), String> {
    let found: Vec<(&[Table; 2], &[Infant; 2], &BySexBand)> = parts
        .iter()
        .filter_map(|p| {
            Some((
                tables.countries.get(p)?,
                rows.countries.get(p)?,
                population.get(p)?,
            ))
        })
        .collect();
    if found.is_empty() {
        return Err(format!(
            "no WPP 2000 life table, rows of ages 0 and 1 and population for {parts:?}"
        ));
    }
    let mut out = [0, 1].map(|_| Table {
        l: [0.0; EDGES],
        e: [0.0; EDGES],
        m: [0.0; EDGES],
    });
    let mut infant = *found[0].1;
    for (s, o) in out.iter_mut().enumerate() {
        let total: f64 = found.iter().map(|(_, _, p)| p[s].iter().sum::<f64>()).sum();
        if total <= 0.0 {
            return Err(format!("{parts:?}: no population of sex {s}"));
        }
        // each part's weight in band i: its persons there, else its persons of the sex
        let weights = |i: usize| -> Vec<f64> {
            let band: f64 = found.iter().map(|(_, _, p)| p[s][i]).sum();
            found
                .iter()
                .map(|(_, _, p)| {
                    if band > 0.0 {
                        p[s][i]
                    } else {
                        p[s].iter().sum::<f64>()
                    }
                })
                .collect()
        };
        // ADR 0941's m, which is the expression of ADR 0913 kept bit for bit (ADR 0943)
        for i in 0..EDGES {
            let band: f64 = found.iter().map(|(_, _, p)| p[s][i]).sum();
            o.m[i] = if band > 0.0 {
                found
                    .iter()
                    .map(|(t, _, p)| p[s][i] * t[s].m[i])
                    .sum::<f64>()
                    / band
            } else {
                found
                    .iter()
                    .map(|(t, _, p)| p[s].iter().sum::<f64>() / total * t[s].m[i])
                    .sum()
            };
        }
        if let [(t, r, _)] = found[..] {
            o.l = t[s].l;
            o.e = t[s].e;
            infant[s] = r[s];
            continue;
        }
        let name = |e: String| format!("{parts:?} sex {s}: {e}");
        // ADR 0942: ages 0 and 1 to 4 over band 0-4's persons split by each part's L_0 : L_1-4
        let w0 = weights(0);
        let mut age0 = Vec::with_capacity(found.len());
        let mut age1 = Vec::with_capacity(found.len());
        for ((t, r, _), &w) in found.iter().zip(&w0) {
            let r = r[s];
            let young = r.big_l0 + r.big_l1;
            if !(r.big_l0 > 0.0 && r.big_l1 > 0.0 && young.is_finite() && r.l1 > 0.0) {
                return Err(name(format!("rows of ages 0 and 1 {r:?}")));
            }
            age0.push((w * r.big_l0 / young, r.m0, r.l1 / r.big_l0));
            age1.push((w * r.big_l1 / young, r.m1, t[s].l[1] / r.big_l1));
        }
        let (m0, x0) = pooled(&age0);
        let big_l0 = 1.0 / (m0 + x0);
        let l1 = x0 * big_l0;
        let (m1, x1) = pooled(&age1);
        let big_l1 = l1 / (m1 + x1);
        let l5 = x1 * big_l1;
        infant[s] = Infant {
            m0,
            l1,
            big_l0,
            m1,
            big_l1,
        };
        let mut big_l = [0.0; EDGES];
        o.l[0] = 1.0;
        o.l[1] = l5;
        big_l[0] = big_l0 + big_l1;
        o.m[0] = (1.0 - l5) / big_l[0];
        // ADR 0941: bands 5-9 to 95-99, then the open band
        for (b, lived) in big_l.iter_mut().enumerate().take(EDGES - 1).skip(1) {
            let w = weights(b);
            let mut band = Vec::with_capacity(found.len());
            for ((t, _, _), &w) in found.iter().zip(&w) {
                band.push((w, t[s].m[b], band_exit(&t[s], b).map_err(name)?));
            }
            let x = pooled(&band).1;
            let out_rate = o.m[b] + x;
            o.l[b + 1] = o.l[b] * x / out_rate;
            *lived = o.l[b] / out_rate;
        }
        let open = o.m[EDGES - 1];
        if open.is_nan() || open <= 0.0 {
            return Err(name(format!("open band death rate {open}")));
        }
        big_l[EDGES - 1] = o.l[EDGES - 1] / open;
        let mut lived = 0.0;
        for i in (0..EDGES).rev() {
            lived += big_l[i];
            o.e[i] = lived / o.l[i];
        }
        o.e[EDGES - 1] = 1.0 / open;
        let gap = o.e[0] - implied_e0(o);
        if gap.is_nan() || gap.abs() > E0_IDENTITY_TOLERANCE {
            return Err(name(format!(
                "e0 {} is {gap} years off the e0 of its own l and m",
                o.e[0]
            )));
        }
    }
    Ok((out, infant))
}

/// One row per country of `codes` (ADRs 0734, 0735, 0742): its own, else that of the country
/// whose WPP rows it uses (`rows_of`), else the [`world_row`].
pub fn rows(
    codes: &[String],
    rows_of: impl Fn(&str) -> String,
    built: &BTreeMap<String, CountryMortality>,
    world: &CountryMortality,
) -> Vec<CountryMortality> {
    codes
        .iter()
        .map(|code| {
            built
                .get(code)
                .or_else(|| built.get(&rows_of(code)))
                .unwrap_or(world)
                .clone()
        })
        .collect()
}

/// `econ_mortality_standard.arrow`: country (in `econ_countries` order), sex (0 male, 1
/// female), age x, l of the standard at x and WPP's national e at x.
pub fn columns(rows: &[CountryMortality]) -> Vec<(String, ArrayRef)> {
    let keys = || {
        (0..rows.len()).flat_map(|c| (0..2).flat_map(move |s| (0..EDGES).map(move |i| (c, s, i))))
    };
    vec![
        (
            "country".into(),
            Arc::new(UInt32Array::from_iter_values(
                keys().map(|(c, ..)| c as u32),
            )),
        ),
        (
            "sex".into(),
            Arc::new(UInt8Array::from_iter_values(
                keys().map(|(_, s, _)| s as u8),
            )),
        ),
        (
            "age".into(),
            Arc::new(UInt8Array::from_iter_values(
                keys().map(|(.., i)| 5 * i as u8),
            )),
        ),
        (
            "l".into(),
            Arc::new(
                keys()
                    .map(|(c, s, i)| rows[c].standard[s][i])
                    .collect::<Float64Array>(),
            ),
        ),
        (
            "e".into(),
            Arc::new(
                keys()
                    .map(|(c, s, i)| rows[c].e[s][i])
                    .collect::<Float64Array>(),
            ),
        ),
    ]
}

/// `econ_mortality.arrow`: one row per pack country in `econ_countries` order: slope, levels,
/// e100 by sex and `rate_gap`, then by sex (`male`, `female`) the [`Life`] flows,
/// `m_over_h_{sex}_{g}` for kernel groups g = 0..21 and `exit_{sex}_{g}` for g = 0..20, and the
/// rows of ages 0 and 1 `m0_{sex}`, `l1_{sex}`, `big_l0_{sex}` (`L_0`, which the run's age-0
/// start reads), `m1_{sex}`, `big_l1_{sex}`; then `births`.
pub fn country_columns(rows: &[CountryMortality]) -> Vec<(String, ArrayRef)> {
    let f = |g: &dyn Fn(&CountryMortality) -> f64| -> ArrayRef {
        Arc::new(rows.iter().map(g).collect::<Float64Array>())
    };
    let mut cols: Vec<(String, ArrayRef)> = vec![
        (
            "country".into(),
            Arc::new(UInt32Array::from_iter_values(0..rows.len() as u32)),
        ),
        ("beta".into(), f(&|r| r.beta)),
        ("alpha".into(), f(&|r| r.alpha)),
        ("alpha_edu0".into(), f(&|r| r.alpha_edu[0])),
        ("alpha_edu1".into(), f(&|r| r.alpha_edu[1])),
        ("alpha_edu2".into(), f(&|r| r.alpha_edu[2])),
        ("alpha_edu3".into(), f(&|r| r.alpha_edu[3])),
        ("e100_male".into(), f(&|r| r.e100[0])),
        ("e100_female".into(), f(&|r| r.e100[1])),
        ("rate_gap".into(), f(&|r| r.rate_gap)),
    ];
    for (s, sex) in SEXES.iter().enumerate() {
        for g in 0..KERNEL_GROUPS {
            cols.push((format!("m_over_h_{sex}_{g}"), f(&|r| r.life.factor[s][g])));
        }
        for g in 0..GROUPS {
            cols.push((format!("exit_{sex}_{g}"), f(&|r| r.life.exit[s][g])));
        }
        cols.push((format!("m0_{sex}"), f(&|r| r.life.infant[s].m0)));
        cols.push((format!("l1_{sex}"), f(&|r| r.life.infant[s].l1)));
        cols.push((format!("big_l0_{sex}"), f(&|r| r.life.infant[s].big_l0)));
        cols.push((format!("m1_{sex}"), f(&|r| r.life.infant[s].m1)));
        cols.push((format!("big_l1_{sex}"), f(&|r| r.life.infant[s].big_l1)));
    }
    cols.push(("births".into(), f(&|r| r.life.births)));
    cols
}

/// One line: how many countries are on their own tables, on another's WPP rows, on another
/// country's row and on the World line; the largest gaps the checks measured and the rounds the
/// fixed point took; and the largest `rate_gap` with its country (ADR 0898's log).
pub fn country_report(
    codes: &[String],
    rows_of: impl Fn(&str) -> String,
    rows: &[CountryMortality],
    checked: &BTreeMap<String, Checked>,
) -> String {
    let (mut own, mut via, mut taken, mut world) = (0, 0, 0, 0);
    for code in codes {
        let of = rows_of(code);
        match (checked.contains_key(code), of == *code) {
            (true, true) => own += 1,
            (true, false) => via += 1,
            (false, _) if checked.contains_key(&of) => taken += 1,
            (false, _) => world += 1,
        }
    }
    let risk = checked.values().map(|c| c.risk).fold(0.0, f64::max);
    let e15 = checked.values().map(|c| c.e15).fold(0.0, f64::max);
    let rounds = checked.values().map(|c| c.rounds).max().unwrap_or(0);
    let worst = rows
        .iter()
        .zip(codes)
        .max_by(|a, b| a.0.rate_gap.total_cmp(&b.0.rate_gap));
    let gap = match worst {
        Some((r, c)) => format!("largest rate_gap {:.4} ({c})", r.rate_gap),
        None => "no countries".into(),
    };
    format!(
        "mortality (own WPP 2000 tables, RFC 0547): {} countries, {own} on their own WPP rows, \
         {via} on another's (ADRs 0734, 0742), {taken} on another country's row and {world} on \
         the World line (ADR 0735); band risk within {risk:.1e}, e15 gaps within {e15:.1e} years, \
         fixed point in at most {rounds} rounds; {gap}",
        rows.len()
    )
}
