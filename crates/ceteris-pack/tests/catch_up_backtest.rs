//! Which rule for the catch-up of productivity (ADR 0108, #220) predicts what it did next against
//! the United States', on origins whose outcomes end by 2000. The decade after 2000 is printed for every rule once the
//! choice is made, and chooses nothing.
//!
//! At an origin t0 a rule predicts `r(t0 + T) - r(t0)`, r the log of an economy's TFP over the United States' (PWT 11
//! rtfpna, constant prices), from its level R at t0 (ctfp, current PPPs) and its schooling at t0 (hc, an index of
//! years and their pay). Rates are a year's:
//!
//! - `none`: no change.
//! - `drift`: as built (ADR 0103), the trend of the five years to t0 less the United States', shrunk to the mean of
//!   all economies by empirical Bayes and fading at P153's start (7 years).
//! - `published`: the logistic rule of Benhabib and Spiegel (2005, table 3, model 4: 84 economies, 1960 to 1995),
//!   `0.0159 ln S - 0.0122 ln S R` less the same for the United States, S the years of schooling.
//! - `schooled`: that rule with its two coefficients fitted on the other origins.
//! - `converge`: `-b ln R`, b fitted on the other origins (at least 0).
//! - `linear`: `-b ln R + l ln(h / h_US)`, both fitted on the other origins (Castello-Climent and Domenech 2022 fit it on GDP
//!   per person: 1.36 and 4.20% a year in the 2000s).
//! - the last four with `+`: the rule, and the as-built drift less the rule's first rate, fading as it does (ADR 0108: the
//!   drift is what is left after the catch-up).
//!
//! Criterion, fixed on 2026-12-29 before any run on PWT: the score of a rule is its root mean square error over all (economy,
//! origin) pairs, at T = 10 and at T = 20, unweighted and weighted by the origin's GDP (each origin's weights summing to
//! 1), the United States left out. A rule is eligible if it beats both `none` and `drift` on all four. The eligible rule
//! with the lowest mean of the four, each over `none`'s, is taken; with none eligible the catch-up is not built.

use std::collections::BTreeMap;

use ceteris_pack::econ::drift::log_trend;
use ceteris_pack::read::ByYear;
use ceteris_pack::read::people::read_pwt;

type Series = BTreeMap<String, ByYear>;

const LEADER: &str = "USA";
const H: f64 = 7.0;
const HORIZONS: [i64; 2] = [10, 20];
/// Origins every five years whose outcomes end by 2000.
const ORIGINS: [i64; 7] = [1960, 1965, 1970, 1975, 1980, 1985, 1990];
const END: i64 = 2000;
const RULES: [&str; 10] = [
    "none",
    "drift",
    "published",
    "schooled",
    "converge",
    "linear",
    "published+",
    "schooled+",
    "converge+",
    "linear+",
];

struct Data(BTreeMap<&'static str, Series>);

impl Data {
    fn at(&self, name: &str, e: &str, year: i64) -> Option<f64> {
        let x = self.0.get(name)?.get(e)?.get(&year).copied()?;
        (x > 0.0).then_some(x)
    }

    /// ln TFP over the leader's, up to a constant of the economy.
    fn relative(&self, e: &str, year: i64) -> Option<f64> {
        let own = self.at("rtfpna", e, year)?;
        Some(libm::log(own / self.at("rtfpna", LEADER, year)?))
    }
}

/// Years of schooling behind PWT's human capital index: its log rises 0.134 a year to four years, 0.101 to eight and
/// 0.068 after (Caselli 2005).
fn years(hc: f64) -> f64 {
    let x = libm::log(hc);
    let (four, eight) = (4.0 * 0.134, 4.0 * 0.134 + 4.0 * 0.101);
    if x < four {
        x / 0.134
    } else if x < eight {
        4.0 + (x - four) / 0.101
    } else {
        8.0 + (x - eight) / 0.068
    }
}

/// One economy at one origin.
#[derive(Clone, Debug)]
struct Row {
    economy: String,
    origin: i64,
    gdp: f64,
    /// ln R.
    gap: f64,
    /// ln S and the leader's.
    ln_s: [f64; 2],
    /// ln(h / h_leader).
    ln_h: f64,
    drift: f64,
}

fn rows(d: &Data, origin: i64) -> Vec<Row> {
    let trends: BTreeMap<&str, (f64, f64)> = d.0["rtfpna"]
        .iter()
        .filter_map(|(e, s)| Some((e.as_str(), log_trend(s, origin)?)))
        .collect();
    let (Some(leader), Some(h_leader)) = (trends.get(LEADER).copied(), d.at("hc", LEADER, origin))
    else {
        return Vec::new();
    };
    let n = trends.len() as f64;
    let mean = trends.values().map(|(g, _)| g).sum::<f64>() / n;
    let noise = trends.values().map(|(_, se2)| se2).sum::<f64>() / n;
    let spread = trends
        .values()
        .map(|(g, _)| (g - mean).powi(2))
        .sum::<f64>()
        / n;
    let tau2 = (spread - noise).max(0.0);
    let shrunk = |(g, se2): (f64, f64)| {
        let b = if tau2 > 0.0 { tau2 / (tau2 + se2) } else { 0.0 };
        mean + b * (g - mean)
    };
    trends
        .iter()
        .filter(|(e, _)| **e != LEADER)
        .filter_map(|(&e, &t)| {
            let hc = d.at("hc", e, origin)?;
            // below a tenth of a year of schooling the logarithm is no rate
            let ln = |h: f64| libm::log(years(h).max(0.1));
            Some(Row {
                economy: e.to_owned(),
                origin,
                gdp: d.at("rgdpna", e, origin)?,
                gap: libm::log(d.at("ctfp", e, origin)?),
                ln_s: [ln(hc), ln(h_leader)],
                ln_h: libm::log(hc / h_leader),
                drift: shrunk(t) - shrunk(leader),
            })
        })
        .collect()
}

/// A rule's yearly rate at the log level `gap`: linear in two coefficients.
type Terms = fn(&Row, f64) -> [f64; 2];

fn logistic(r: &Row, gap: f64) -> [f64; 2] {
    let [own, leader] = r.ln_s;
    [own - leader, own * libm::exp(gap) - leader]
}
fn converge(_: &Row, gap: f64) -> [f64; 2] {
    [-gap, 0.0]
}
fn linear(r: &Row, gap: f64) -> [f64; 2] {
    [-gap, r.ln_h]
}
/// Benhabib and Spiegel's coefficients on [`logistic`].
const PUBLISHED: [f64; 2] = [0.0159, -0.0122];

/// The change of the log level over `t` years under `terms` at `c`, from the level at the origin, with a drift of `d` a year at
/// first that fades.
fn path(r: &Row, terms: Terms, c: [f64; 2], keep_drift: bool, t: i64) -> f64 {
    let rate = |gap: f64| {
        let x = terms(r, gap);
        c[0] * x[0] + c[1] * x[1]
    };
    let left = if keep_drift {
        r.drift - rate(r.gap)
    } else {
        0.0
    };
    let (mut gap, mut total) = (r.gap, 0.0);
    for year in 0..t {
        let step = rate(gap) + left * libm::exp2(-(year as f64 + 0.5) / H);
        gap += step;
        total += step;
    }
    total
}

/// Least squares through zero of the yearly change on `terms` at the origin's level; a single term's coefficient, and that
/// on the gap, is at least 0.
fn fit(pairs: &[(Row, f64)], terms: Terms, t: i64, leave: i64) -> [f64; 2] {
    let (mut a, mut b, mut c, mut p, mut q) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (r, moved) in pairs.iter().filter(|(r, _)| r.origin != leave) {
        let ([x, y], z) = (terms(r, r.gap), moved / t as f64);
        a += x * x;
        b += x * y;
        c += y * y;
        p += x * z;
        q += y * z;
    }
    let det = a * c - b * b;
    if c == 0.0 || det <= 1e-12 * a * c {
        return [if a > 0.0 { (p / a).max(0.0) } else { 0.0 }, 0.0];
    }
    [(p * c - q * b) / det, (a * q - b * p) / det]
}

/// The change that `rule` predicts for `r` over `t` years, its coefficients fitted on `pairs` without `r`'s origin.
fn predict(rule: &str, r: &Row, pairs: &[(Row, f64)], t: i64) -> f64 {
    let base = rule.trim_end_matches('+');
    let (terms, c): (Terms, [f64; 2]) = match base {
        "none" => return 0.0,
        "drift" => return path(r, converge, [0.0; 2], true, t),
        "published" => (logistic, PUBLISHED),
        "schooled" => (logistic, fit(pairs, logistic, t, r.origin)),
        "converge" => (converge, fit(pairs, converge, t, r.origin)),
        _ => (linear, fit(pairs, linear, t, r.origin)),
    };
    path(r, terms, c, rule.ends_with('+'), t)
}

fn pairs(d: &Data, origins: &[i64], t: i64, end: i64) -> Vec<(Row, f64)> {
    let ends = |o: &&i64| **o + t <= end;
    let all = origins.iter().filter(ends).flat_map(|&o| rows(d, o));
    all.filter_map(|r| {
        let moved = d.relative(&r.economy, r.origin + t)? - d.relative(&r.economy, r.origin)?;
        Some((r, moved))
    })
    .collect()
}

/// `[unweighted, weighted]` root mean square error of `rule` on `scored`, fitted on `fitted`.
fn score(rule: &str, scored: &[(Row, f64)], fitted: &[(Row, f64)], t: i64) -> [f64; 2] {
    let mut total: BTreeMap<i64, f64> = BTreeMap::new();
    for (r, _) in scored {
        *total.entry(r.origin).or_default() += r.gdp;
    }
    let (mut plain, mut weighted) = (0.0, 0.0);
    for (r, moved) in scored {
        let miss = moved - predict(rule, r, fitted, t);
        plain += miss * miss;
        weighted += miss * miss * r.gdp / total[&r.origin];
    }
    [
        libm::sqrt(plain / scored.len() as f64),
        libm::sqrt(weighted / total.len() as f64),
    ]
}

/// The rule the criterion takes, `None` for no catch-up, printing the scores.
fn choose(d: &Data) -> Option<&'static str> {
    let mut all: Vec<Vec<f64>> = vec![Vec::new(); RULES.len()];
    for t in HORIZONS {
        let p = pairs(d, &ORIGINS, t, END);
        eprintln!("T = {t}: {} pairs", p.len());
        for (terms, name) in [
            (logistic as Terms, "schooled"),
            (converge, "converge"),
            (linear, "linear"),
        ] {
            eprintln!(
                "  {name} on every origin: {:.4?}",
                fit(&p, terms, t, i64::MIN)
            );
        }
        for (s, rule) in all.iter_mut().zip(RULES) {
            let x = score(rule, &p, &p, t);
            eprintln!(
                "  {rule:<10} rmse {:.4} unweighted, {:.4} by GDP",
                x[0], x[1]
            );
            s.extend(x);
        }
    }
    let over_none = |i: usize| all[i].iter().zip(&all[0]).map(|(x, n)| x / n).sum::<f64>();
    let beats = |i: usize, j: usize| all[i].iter().zip(&all[j]).all(|(x, y)| x < y);
    let taken = (2..RULES.len())
        .filter(|&i| beats(i, 0) && beats(i, 1))
        .min_by(|&a, &b| over_none(a).total_cmp(&over_none(b)))
        .map(|i| RULES[i]);
    eprintln!("taken: {}", taken.unwrap_or("none, no catch-up"));
    taken
}

/// The backtest on PWT 11, then the decade after 2000.
/// `CETERIS_PWT=<cache>/pwt110.xlsx cargo test --release -p ceteris-pack --test catch_up_backtest -- --ignored --nocapture`
#[test]
#[ignore = "owner-side: reads PWT 11"]
fn the_catch_up_rules_against_what_followed() {
    let path = std::env::var_os("CETERIS_PWT").expect("CETERIS_PWT: path of pwt110.xlsx");
    let d = Data(read_pwt(path.as_ref(), 2000).unwrap().drift);
    let taken = choose(&d);
    let (after, before) = (pairs(&d, &[2000], 10, 2010), pairs(&d, &ORIGINS, 10, END));
    eprintln!(
        "2000 to 2010, not used for the choice: {} economies",
        after.len()
    );
    for rule in RULES {
        let x = score(rule, &after, &before, 10);
        eprintln!(
            "  {rule:<10} rmse {:.4} unweighted, {:.4} by GDP",
            x[0], x[1]
        );
    }
    let mut largest = after.clone();
    largest.sort_by(|a, b| b.0.gdp.total_cmp(&a.0.gdp));
    let rule = taken.unwrap_or("published");
    eprintln!("economy R years drift | change 2000 to 2010, {rule}");
    for (r, moved) in largest.iter().take(40) {
        eprintln!(
            "{} {:.2} {:.1} {:+.4} | {moved:+.3} {:+.3}",
            r.economy,
            libm::exp(r.gap),
            libm::exp(r.ln_s[0]),
            r.drift,
            predict(rule, r, &before, 10)
        );
    }
}

/// How far off the productivity of 2000 is that `econ_catch_up` gives an economy that PWT has none of (RFC 0691), each economy
/// that has one left out in turn: by its GDP per person, as the table does, and by the mean of the others, which has to be off by
/// a quarter more.
#[test]
#[ignore = "owner-side: reads PWT 11"]
fn productivity_that_pwt_lacks_follows_from_income() {
    use ceteris_pack::econ::catch_up::{by_income, levels};
    let path = std::env::var_os("CETERIS_PWT").expect("CETERIS_PWT: path of pwt110.xlsx");
    let pwt = read_pwt(path.as_ref(), 2000).unwrap();
    let mut series = pwt.drift;
    series.insert("pop", pwt.population);
    let l = levels(&series, 2000).unwrap();
    let mut off = [0.0; 2];
    let known: Vec<(&String, f64, f64)> = (l.gap.iter())
        .filter_map(|(e, gap)| Some((e, *gap, *l.income.get(e)?)))
        .collect();
    let n = known.len() as f64;
    let total: f64 = known.iter().map(|k| k.1).sum();
    for (e, gap, income) in &known {
        let [level, slope] = by_income(&l, e).unwrap();
        let guesses = [level + slope * income, (total - gap) / (n - 1.0)];
        for (sum, guess) in off.iter_mut().zip(guesses) {
            *sum += (guess - gap).powi(2) / n;
        }
    }
    let off = off.map(f64::sqrt);
    eprintln!(
        "{n} economies: productivity off by {:.3} by income, {:.3} by the mean; fit {:.3?}",
        off[0],
        off[1],
        by_income(&l, "").unwrap()
    );
    let lacking = l.income.keys().filter(|e| !l.gap.contains_key(*e)).count();
    eprintln!("{lacking} economies have GDP and no productivity");
    assert!(off[0] < 0.8 * off[1], "{off:?}");
}

/// Economies that follow `law` (a yearly rate at the log level), 30 of them with different schooling, from 1950 to 2000.
fn made_up(law: impl Fn(&Row, f64) -> f64) -> Data {
    let mut d: BTreeMap<&'static str, Series> = BTreeMap::new();
    let mut put = |name, e: &str, year, v| {
        let of = d.entry(name).or_default().entry(e.to_owned()).or_default();
        of.insert(year, v);
    };
    let leader = 2.8_f64;
    for k in 0..31 {
        let name = if k == 30 {
            LEADER.to_owned()
        } else {
            format!("E{k:02}")
        };
        let hc = if k == 30 {
            leader
        } else {
            1.3 + 0.045 * f64::from(k)
        };
        let row = Row {
            economy: name.clone(),
            origin: 0,
            gdp: 1.0,
            gap: 0.0,
            ln_s: [hc, leader].map(|h| libm::log(years(h))),
            ln_h: libm::log(hc / leader),
            drift: 0.0,
        };
        let mut gap = if k == 30 {
            0.0
        } else {
            -0.2 - 0.07 * f64::from((k * 7) % 30)
        };
        for year in 1950..=2000 {
            let world = libm::exp(0.01 * (year - 1950) as f64);
            // spells of three years that say nothing of the next ones and add to nothing in the long run
            let good = ((year / 3) * 7 + i64::from(k) * 11) % 5 < 2;
            let spell = if good { 0.015 } else { -0.01 };
            put("rtfpna", &name, year, world * libm::exp(gap));
            put("ctfp", &name, year, libm::exp(gap));
            put("hc", &name, year, hc);
            put("rgdpna", &name, year, 1.0 + f64::from(k));
            if k != 30 {
                gap += law(&row, gap) + spell;
            }
        }
    }
    Data(d)
}

/// The criterion takes the rule that made the data, and none where productivity only drifts back and forth.
#[test]
fn the_backtest_takes_the_rule_that_made_the_data() {
    let of = |terms: Terms, c: [f64; 2]| {
        made_up(move |r, gap| {
            let x = terms(r, gap);
            c[0] * x[0] + c[1] * x[1]
        })
    };
    let taken = |d: &Data| choose(d).map(|r| r.trim_end_matches('+'));
    let published = taken(&of(logistic, PUBLISHED));
    assert!(
        matches!(published, Some("published" | "schooled")),
        "{published:?}"
    );
    assert_eq!(taken(&of(linear, [0.02, 0.05])), Some("linear"));
    assert_eq!(taken(&of(converge, [0.0; 2])), None);
}

/// The index of 8 and 12 years of schooling gives them back.
#[test]
fn years_invert_the_index() {
    for (s, x) in [(2.0, 0.268), (8.0, 0.94), (12.0, 1.212)] {
        assert!((years(libm::exp(x)) - s).abs() < 1e-9);
    }
}
