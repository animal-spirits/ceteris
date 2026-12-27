//! Which rule for the initial capital drift (ADR 0103) predicts what capital-output ratios did next,
//! on origins whose outcomes end by 2000 (#1715). Nothing after 2000 is read for a score.
//!
//! At an origin t0 the rule predicts `ln(K/Y)(t0 + T) - ln(K/Y)(t0) = gap (1 - 2^(-T / h))`, `gap =
//! ln(s / (n + g + delta)) - ln(K/Y)(t0)` from the six years to t0, h P153's start (7 years):
//!
//! - `none`: no capital drift.
//! - `own`: g the economy's own trend of GDP per person, as built.
//! - `world`: g the GDP-weighted mean trend of all economies, the growth an economy is left with
//!   once its own TFP drift has faded.
//! - `shrunk`: `world` times the slope of outcome on prediction over the other origins (through
//!   zero, at least 0), the noise in measured capital and in s.
//!
//! Criterion, fixed on 2026-12-24 before any run on PWT: the score of a rule is its root mean
//! square error over all (economy, origin) pairs, at T = 10 and at T = 20, unweighted and weighted
//! by the origin's GDP (each origin's weights summing to 1). A rule is eligible if it beats `none`
//! on all four. The eligible rule with the lowest mean of the four, each over `none`'s, is taken;
//! with none eligible the capital drift is dropped (f = 0).

use std::collections::BTreeMap;

use ceteris_pack::econ::drift::{log_trend, window};
use ceteris_pack::read::ByYear;
use ceteris_pack::read::people::read_pwt;

type Series = BTreeMap<String, ByYear>;

const H: f64 = 7.0;
const HORIZONS: [i64; 2] = [10, 20];
/// Origins every five years whose outcomes end by 2000.
const ORIGINS: [i64; 7] = [1960, 1965, 1970, 1975, 1980, 1985, 1990];
const RULES: [&str; 4] = ["none", "own", "world", "shrunk"];

/// PWT's drift series and population.
struct Data {
    drift: BTreeMap<&'static str, Series>,
    pop: Series,
}

impl Data {
    fn at(&self, name: &str, e: &str, year: i64) -> Option<f64> {
        self.drift.get(name)?.get(e)?.get(&year).copied()
    }

    fn ln_ky(&self, e: &str, year: i64) -> Option<f64> {
        let (k, y) = (self.at("rnna", e, year)?, self.at("rgdpna", e, year)?);
        (k > 0.0 && y > 0.0).then(|| libm::log(k / y))
    }

    fn mean(&self, name: &str, e: &str, year: i64) -> Option<f64> {
        let v: Vec<f64> = window(year)
            .map(|y| self.at(name, e, y))
            .collect::<Option<_>>()?;
        Some(v.iter().sum::<f64>() / v.len() as f64)
    }

    /// Trends of ln population and ln GDP per person over the window.
    fn growth(&self, e: &str, year: i64) -> Option<(f64, f64)> {
        let pop = self.pop.get(e)?;
        let gdp = self.drift.get("rgdpna")?.get(e)?;
        let per_person: ByYear = gdp
            .iter()
            .filter_map(|(y, v)| Some((*y, v / pop.get(y).filter(|p| **p > 0.0)?)))
            .collect();
        Some((log_trend(pop, year)?.0, log_trend(&per_person, year)?.0))
    }
}

/// One economy at one origin.
#[derive(Clone, Debug)]
struct Row {
    economy: String,
    origin: i64,
    gdp: f64,
    s: f64,
    delta: f64,
    n: f64,
    g: f64,
    g_world: f64,
    ln_ky: f64,
}

impl Row {
    /// ln(K/Y* / K/Y) at the growth rate `g`, `None` where n + g + delta is not positive.
    fn gap(&self, g: f64) -> Option<f64> {
        let rate = self.n + g + self.delta;
        (rate > 0.0).then(|| libm::log(self.s / rate) - self.ln_ky)
    }
}

fn rows(d: &Data, origin: i64) -> Vec<Row> {
    let mut out: Vec<Row> = d
        .pop
        .keys()
        .filter_map(|e| {
            let (n, g) = d.growth(e, origin)?;
            Some(Row {
                economy: e.clone(),
                origin,
                gdp: d.at("rgdpna", e, origin)?,
                s: d.mean("csh_i", e, origin).filter(|s| *s > 0.0)?,
                delta: d.mean("delta", e, origin)?,
                n,
                g,
                g_world: 0.0,
                ln_ky: d.ln_ky(e, origin)?,
            })
        })
        .collect();
    let gdp: f64 = out.iter().map(|r| r.gdp).sum();
    let g_world = out.iter().map(|r| r.g * r.gdp).sum::<f64>() / gdp;
    for r in &mut out {
        r.g_world = g_world;
    }
    // both rules are scored on the same pairs
    out.retain(|r| r.gap(r.g).is_some() && r.gap(g_world).is_some());
    out
}

fn fade(t: i64) -> f64 {
    1.0 - libm::exp2(-(t as f64) / H)
}

/// Each rule's scores at `t`: `[unweighted, weighted]` root mean square errors, the pairs scored,
/// and the pooled slope of the outcome on `world`'s prediction.
fn score(d: &Data, t: i64) -> (Vec<[f64; 2]>, usize, f64) {
    let pairs: Vec<(Row, f64)> = ORIGINS
        .iter()
        .filter(|&&o| o + t <= 2000)
        .flat_map(|&o| rows(d, o))
        .filter_map(|r| {
            let moved = d.ln_ky(&r.economy, r.origin + t)? - r.ln_ky;
            Some((r, moved))
        })
        .collect();
    let world = |r: &Row| r.gap(r.g_world).expect("kept") * fade(t);
    // through zero, over the pairs `keep` names
    let slope = |keep: &dyn Fn(&Row) -> bool| {
        let (mut xy, mut xx) = (0.0, 0.0);
        for (r, moved) in pairs.iter().filter(|(r, _)| keep(r)) {
            xy += world(r) * moved;
            xx += world(r) * world(r);
        }
        if xx > 0.0 { (xy / xx).max(0.0) } else { 0.0 }
    };
    let mut total: BTreeMap<i64, f64> = BTreeMap::new();
    for (r, _) in &pairs {
        *total.entry(r.origin).or_default() += r.gdp;
    }
    let shrink: BTreeMap<i64, f64> = total
        .keys()
        .map(|&o| (o, slope(&|r: &Row| r.origin != o)))
        .collect();
    let scores = RULES
        .iter()
        .map(|rule| {
            let (mut plain, mut weighted) = (0.0, 0.0);
            for (r, moved) in &pairs {
                let predicted = match *rule {
                    "none" => 0.0,
                    "own" => r.gap(r.g).expect("kept") * fade(t),
                    "world" => world(r),
                    _ => world(r) * shrink[&r.origin],
                };
                let miss2 = (moved - predicted) * (moved - predicted);
                plain += miss2;
                weighted += miss2 * r.gdp / total[&r.origin];
            }
            [
                libm::sqrt(plain / pairs.len() as f64),
                libm::sqrt(weighted / total.len() as f64),
            ]
        })
        .collect();
    (scores, pairs.len(), slope(&|_: &Row| true))
}

/// The rule the criterion takes, `None` for no capital drift, printing the scores.
fn choose(d: &Data) -> Option<&'static str> {
    let mut over_none = vec![Vec::new(); RULES.len()];
    for t in HORIZONS {
        let (scores, n, slope) = score(d, t);
        eprintln!(
            "T = {t}: {n} pairs, slope of the outcome on `world` over all origins {slope:.3}"
        );
        for (i, (rule, s)) in RULES.iter().zip(&scores).enumerate() {
            eprintln!(
                "  {rule:<7} rmse {:.4} unweighted, {:.4} by GDP",
                s[0], s[1]
            );
            over_none[i].extend([s[0] / scores[0][0], s[1] / scores[0][1]]);
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let taken = (1..RULES.len())
        .filter(|&i| over_none[i].iter().all(|&x| x < 1.0))
        .min_by(|&a, &b| mean(&over_none[a]).total_cmp(&mean(&over_none[b])))
        .map(|i| RULES[i]);
    eprintln!("taken: {}", taken.unwrap_or("none, the drift is dropped"));
    taken
}

/// ln(F / F0) that moves K/Y by `gap` in logs at fixed A and L: Cobb-Douglas, and CES at
/// `sigma` with labour share `s_l`, `None` where no F reaches the gap.
fn ln_f(gap: f64, s_l: f64, sigma: f64) -> (f64, Option<f64>) {
    let rho = (sigma - 1.0) / sigma;
    let g = libm::exp(rho * gap);
    let d = 1.0 - (1.0 - s_l) * g;
    (gap / s_l, (d > 0.0).then(|| libm::log(s_l * g / d) / rho))
}

/// The backtest on PWT 11, then the 2000 origin's inputs for its extremes and the largest
/// economies, with no outcome after 2000.
/// `CETERIS_PWT=<cache>/pwt110.xlsx cargo test --release -p ceteris-pack --test drift_backtest -- --ignored --nocapture`
#[test]
#[ignore = "owner-side: reads PWT 11"]
fn the_capital_drift_rules_against_what_followed() {
    let path = std::env::var_os("CETERIS_PWT").expect("CETERIS_PWT: path of pwt110.xlsx");
    let p = read_pwt(path.as_ref(), 2000).unwrap();
    let share = |e: &str| p.labour_share.get(e)?.get(&2000).copied();
    let d = Data {
        drift: p.drift.clone(),
        pop: p.population.clone(),
    };
    choose(&d);
    let mut at_2000 = rows(&d, 2000);
    at_2000.sort_by(|a, b| a.gap(a.g).unwrap().total_cmp(&b.gap(b.g).unwrap()));
    let n = at_2000.len();
    let largest = {
        let mut g: Vec<f64> = at_2000.iter().map(|r| r.gdp).collect();
        g.sort_by(|a, b| b.total_cmp(a));
        g[14.min(n - 1)]
    };
    eprintln!("2000: {n} economies, world g {:.4}", at_2000[0].g_world);
    eprintln!("economy s delta n g K/Y | gap own, world | ln F own CD, CES, world CD, CES");
    for (i, r) in at_2000.iter().enumerate() {
        if i >= 10 && i + 10 < n && r.gdp < largest {
            continue;
        }
        let (own, world) = (r.gap(r.g).unwrap(), r.gap(r.g_world).unwrap());
        let f = share(&r.economy).map(|s| (ln_f(own, s, 0.8), ln_f(world, s, 0.8)));
        eprintln!(
            "{} {:.3} {:.3} {:.4} {:.4} {:.2} | {own:.2} {world:.2} | {f:.2?}",
            r.economy,
            r.s,
            r.delta,
            r.n,
            r.g,
            libm::exp(r.ln_ky)
        );
    }
}

/// Solow economies on one world growth rate, each from its own K/Y, with a TFP spell in the window
/// that ends at the origin: the outcome follows the world's growth rate, so the criterion takes a
/// rule that uses it.
#[test]
fn the_backtest_takes_the_rule_that_made_the_data() {
    const ALPHA: f64 = 0.4;
    let (mut drift, mut pop): (BTreeMap<&'static str, Series>, Series) = Default::default();
    for e in 0..40 {
        let name = format!("E{e:02}");
        let (s, delta, n) = (0.15 + 0.005 * f64::from(e), 0.05, 0.01);
        // half the economies grow fast in the window before every other origin
        let spell = if e % 2 == 0 { 0.05 } else { -0.01 };
        let (mut ln_a, mut l) = (0.0_f64, 1.0 + f64::from(e));
        let mut k = l * (0.5 + 0.15 * f64::from(e));
        for year in 1950..=2000 {
            let y = libm::pow(k, ALPHA) * libm::pow(libm::exp(ln_a) * l, 1.0 - ALPHA);
            for (series, v) in [("rnna", k), ("rgdpna", y), ("csh_i", s), ("delta", delta)] {
                drift
                    .entry(series)
                    .or_default()
                    .entry(name.clone())
                    .or_default()
                    .insert(year, v);
            }
            pop.entry(name.clone()).or_default().insert(year, l);
            k += s * y - delta * k;
            l *= libm::exp(n);
            ln_a += 0.02 + if (year / 5) % 2 == 0 { spell } else { -spell };
        }
    }
    let taken = choose(&Data { drift, pop }).expect("a rule");
    assert!(taken == "world" || taken == "shrunk", "{taken}");
}

/// The CES inverse moves K/Y by the gap, falls to Cobb-Douglas at sigma near 1, and has no F
/// below the least K/Y a CES at sigma < 1 reaches.
#[test]
fn the_ces_inverse_closes_the_gap() {
    for (gap, s_l) in [(1.5, 0.5), (-0.8, 0.6), (0.3, 0.7)] {
        let (cd, ces) = ln_f(gap, s_l, 0.8);
        let (k, rho) = (libm::exp(ces.unwrap()), -0.25);
        let y = libm::pow((1.0 - s_l) * libm::pow(k, rho) + s_l, 1.0 / rho);
        assert!((libm::log(k / y) - gap).abs() < 1e-12);
        let (_, near) = ln_f(gap, s_l, 1.0 - 1e-7);
        assert!((near.unwrap() - cd).abs() < 1e-5);
    }
    // K/Y tends to s_K^4 as F tends to 0
    assert_eq!(ln_f(4.0 * libm::log(0.5) - 0.01, 0.5, 0.8).1, None);
}
