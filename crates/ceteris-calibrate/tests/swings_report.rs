#![allow(clippy::disallowed_methods)] // tests are not hashed
//! How far inflation, growth and policy rates move in twenty years without a shock, beside the record (#1848): the swings a run
//! makes of its own must be smaller than what the world, with its shocks, has seen. The run of the default parameters is held to
//! that for inflation (RFC 0648); the ignored report prints which draws are not and asserts nothing but the engine's invariants.
//!
//! The report: `MEMBERS` (4) runs of `YEARS` (20) in the sections of the rate-shock gate, with banks where `BANKS` is set, and
//! only member `MEMBER` where that is set; `SWINGS_EXTRA` names further sections, with commas between them, and `FAST_TRADE`
//! leaves out the slow change of suppliers that `section.export_prices` excludes. Needs `CETERIS_PACK` set to a calibrated pack. Run with `--release --ignored
//! --nocapture`.

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::policy_shock::{self, Gate};
use ceteris_core::schedule::SystemId;
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::events::LENDING_LIMIT;
use ceteris_econ::fixture::united_states_banks;
use ceteris_econ::sections::switch;
use ceteris_econ::systems::price_levels;
use ceteris_econ::{EconInputs, EconParams};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;

/// Standard deviation of consumer price inflation over a year, in points, by quarter from 1999 to 2018 (Balatti, ECB Working Paper
/// 2448, 2020, Table 1). The euro area's stands at Germany.
const INFLATION: [(&str, f64); 11] = [
    ("USA", 1.20),
    ("DEU", 0.91),
    ("JPN", 1.01),
    ("GBR", 0.86),
    ("CAN", 0.84),
    ("AUS", 1.12),
    ("KOR", 1.20),
    ("CHE", 0.88),
    ("SWE", 1.12),
    ("NOR", 1.06),
    ("NZL", 1.25),
];
/// Standard deviation of the growth of real product per person over four quarters, in points, 1990 to 2002 (Stock and Watson 2005,
/// Table 1).
const GROWTH: [(&str, f64); 7] = [
    ("USA", 1.47),
    ("DEU", 1.53),
    ("JPN", 2.08),
    ("GBR", 1.60),
    ("CAN", 2.24),
    ("FRA", 1.43),
    ("ITA", 1.30),
];
/// Standard deviation of the short-term interest rate at 8 to 32 quarters, in points, the mean of Australia, Canada, Germany,
/// Japan, the United Kingdom and the United States from 1960 to 2006 (Henriksen, Kydland and Sustek 2010, Section 2.1.1).
const RATE: f64 = 1.31;
/// Quarters left out while the sections that a run switches on settle.
const SETTLE: usize = 8;

/// One run's quarters by country: log price level, log real value added and the policy rate, all in percent.
#[derive(Default)]
struct Quarters {
    prices: Vec<Vec<f64>>,
    output: Vec<Vec<f64>>,
    rate: Vec<Vec<f64>>,
}

/// `years` of the run of `member`, or of the default parameters where there is none.
fn run(inputs: &Arc<EconInputs>, member: Option<u64>, years: usize, banks: bool) -> Quarters {
    let slow_trade = std::env::var_os("FAST_TRADE").is_none();
    let trade = if slow_trade {
        policy_shock::trade_params(inputs)
    } else {
        inputs.trade_params()
    };
    let base = (EconParams::default(), trade);
    let priors = member.map_or(vec![], |_| register_priors());
    let member = member.unwrap_or(0);
    let mut sim = member_sim(inputs, &base, &priors, member).unwrap();
    let extra = std::env::var("SWINGS_EXTRA").unwrap_or_default();
    let extra: Vec<&str> = extra.split(',').filter(|s| !s.is_empty()).collect();
    let gate = if banks { Gate::P5b } else { Gate::P5a };
    for s in policy_shock::sections(gate, &extra) {
        switch(sim.world_mut(), s, 1.0).unwrap();
    }
    let n = inputs.n_countries();
    let mut q = Quarters::default();
    let mut sum = vec![[0.0; 3]; n];
    for month in 1..=12 * years {
        if let Err(stop) = sim.step() {
            println!("member {member} stops in month {month}: {stop}");
            break;
        }
        let w = sim.world();
        if let Some((currency, _)) = w.first_to_drop_zeros() {
            println!(
                "member {member} stops in month {month}: prices ran away, currency {currency} drops zeros"
            );
            break;
        }
        let rates = &w.monetary.as_ref().expect("a gate section").rates;
        for (c, (sum, level)) in sum.iter_mut().zip(price_levels(w)).enumerate() {
            sum[0] += level;
            sum[2] += rates[c];
        }
        for (e, y) in w.output.iter().enumerate() {
            let c = inputs.country_of(inputs.enterprises.province[e] as usize);
            sum[c][1] += inputs.enterprises.a_va[e] * y;
        }
        if month % 3 == 0 {
            for (path, of) in [&mut q.prices, &mut q.output, &mut q.rate]
                .into_iter()
                .zip([0, 1, 2])
            {
                path.resize(n, Vec::new());
                for (path, sum) in path.iter_mut().zip(&sum) {
                    let x = if of == 2 { sum[2] / 3.0 } else { sum[of].ln() };
                    path.push(100.0 * x);
                }
            }
            sum.fill([0.0; 3]);
        }
    }
    let log = sim.world().events().events().iter();
    let moved: Vec<f64> = (log.filter(|e| e.kind == LENDING_LIMIT && e.system == SystemId(236)))
        .map(|e| e.value)
        .collect();
    if !moved.is_empty() {
        let tighter = moved.iter().filter(|v| **v > 0.0).count();
        println!(
            "member {member}: limits on mortgages tightened {tighter} times and loosened {} times in {} country-years",
            moved.len() - tighter,
            n * years
        );
    }
    q
}

fn deviation(x: &[f64]) -> f64 {
    let n = x.len() as f64;
    let mean = x.iter().sum::<f64>() / n;
    (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt()
}

/// The changes over four quarters, once a run has settled.
fn over_a_year(path: &[f64]) -> Vec<f64> {
    (SETTLE.max(4)..path.len())
        .map(|t| path[t] - path[t - 4])
        .collect()
}

/// The countries and decades in which a run's inflation moves more than the record's (RFC 0648, D1), each with its standard
/// deviation in points.
fn beyond_the_record(q: &Quarters, codes: &[String]) -> Vec<(&'static str, usize, f64)> {
    let mut beyond = vec![];
    for (code, seen) in INFLATION {
        let Some(c) = codes.iter().position(|x| x == code) else {
            continue;
        };
        for decade in 0..q.prices[c].len() / 40 {
            let path = &q.prices[c][..40 * (decade + 1)];
            let from = (40 * decade).saturating_sub(SETTLE.max(4));
            let swing = deviation(&over_a_year(path)[from..]);
            if swing > seen {
                beyond.push((code, decade + 1, swing));
            }
        }
    }
    beyond
}

/// The movements of `x` that last 8 to 32 quarters, by Christiano and Fitzgerald's (2003) filter for a random walk, its trend
/// line taken out first.
fn band(x: &[f64]) -> Vec<f64> {
    let n = x.len();
    let pi = std::f64::consts::PI;
    let (low, high) = (2.0 * pi / 32.0, 2.0 * pi / 8.0);
    let weight = |j: usize| match j {
        0 => (high - low) / pi,
        _ => ((j as f64 * high).sin() - (j as f64 * low).sin()) / (pi * j as f64),
    };
    let drift = (x[n - 1] - x[0]) / (n - 1) as f64;
    let x: Vec<f64> = (x.iter().enumerate())
        .map(|(t, v)| v - drift * t as f64)
        .collect();
    // the weight of an end that lies `k` away, which stands for all that lies beyond it
    let end = |k: usize| -weight(0) / 2.0 - (1..k).map(weight).sum::<f64>();
    (0..n)
        .map(|t| {
            let inner: f64 = (1..n.saturating_sub(1))
                .map(|s| weight(s.abs_diff(t)) * x[s])
                .sum();
            // at an end itself its own weight counts too
            let own = |k: usize| end(k) + if k == 0 { weight(0) } else { 0.0 };
            inner + own(t) * x[0] + own(n - 1 - t) * x[n - 1]
        })
        .collect()
}

fn middle(mut x: Vec<f64>) -> [f64; 3] {
    x.sort_by(f64::total_cmp);
    let n = x.len();
    [x[0], (x[(n - 1) / 2] + x[n / 2]) / 2.0, x[n - 1]]
}

/// The pack's inputs with banks, and its countries' codes; `None` without a pack.
fn load(banks: bool) -> Option<(Arc<EconInputs>, Vec<String>)> {
    let dir = data::dir("CETERIS_PACK", "a calibrated pack")?;
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let mut inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    if banks && inputs.banks.is_none() {
        println!("no bank data in the pack: every country takes the United States' ratios of 2000");
        inputs.banks = Some(Arc::new(vec![
            Some(united_states_banks());
            inputs.n_countries()
        ]));
    }
    Some((Arc::new(inputs), benchmark::codes(&dir).unwrap()))
}

/// RFC 0648, D3: with no shock, inflation moves less than in the record in every decade of twenty years.
#[test]
fn a_calm_run_is_calmer_than_the_record() {
    let Some((inputs, codes)) = load(true) else {
        return;
    };
    let q = run(&inputs, None, 20, true);
    assert_eq!(q.prices[0].len(), 80, "the run stopped");
    assert_eq!(beyond_the_record(&q, &codes), []);
}

/// The highest inflation of a year in any country with prices once the run has settled, with its country and quarter.
fn highest(q: &Quarters) -> (f64, usize, usize) {
    let years = |(c, path): (usize, &Vec<f64>)| {
        let rises = over_a_year(path).into_iter().enumerate();
        rises
            .map(|(t, x)| (x, c, SETTLE + t + 1))
            .filter(|(x, ..)| x.is_finite())
            .collect::<Vec<_>>()
    };
    let all = q.prices.iter().enumerate().flat_map(years);
    all.max_by(|a, b| a.0.total_cmp(&b.0)).expect("a run")
}

#[test]
#[ignore = "a minute a member; the report of #1848"]
fn swings_beside_the_record() {
    let banks = std::env::var_os("BANKS").is_some();
    let Some((inputs, codes)) = load(banks) else {
        return;
    };
    let number = |name: &str| {
        std::env::var(name)
            .ok()
            .map(|v| v.parse().expect("a number"))
    };
    let years = number("YEARS").unwrap_or(20) as usize;
    let seeds: Vec<u64> = match number("MEMBER") {
        Some(member) => vec![member],
        None => (0..number("MEMBERS").unwrap_or(4)).collect(),
    };
    let mut runs = Vec::new();
    for few in seeds.chunks(4) {
        runs.extend(std::thread::scope(|s| {
            let runs: Vec<_> = few
                .iter()
                .map(|&m| {
                    let inputs = &inputs;
                    s.spawn(move || (m, run(inputs, Some(m), years, banks)))
                })
                .collect();
            runs.into_iter()
                .map(|r| r.join().unwrap())
                .collect::<Vec<_>>()
        }));
    }
    runs.retain(|(_, r)| r.prices.first().is_some_and(|p| p.len() == 4 * years));
    for (m, r) in &runs {
        let (top, c, quarter) = highest(r);
        println!(
            "member {m}: prices rise most in {}, {top:.2} points in the year to quarter {quarter}",
            codes[c]
        );
        for (code, decade, swing) in beyond_the_record(r, &codes) {
            println!(
                "member {m}: {code}'s inflation beyond the record in decade {decade}, {swing:.2}"
            );
        }
    }
    println!(
        "{} runs of {years} years; standard deviations in points: least, middle, most over the runs",
        runs.len()
    );
    let table = |name: &str, data: &[(&str, f64)], of: &dyn Fn(&Quarters, usize) -> f64| {
        for (code, seen) in data {
            let Some(c) = codes.iter().position(|x| x == code) else {
                continue;
            };
            let [least, middle, most] = middle(runs.iter().map(|(_, r)| of(r, c)).collect());
            println!("{name} {code}: {least:.2} {middle:.2} {most:.2}, record {seen:.2}");
        }
    };
    table("inflation", &INFLATION, &|r, c| {
        deviation(&over_a_year(&r.prices[c]))
    });
    table("growth", &GROWTH, &|r, c| {
        deviation(&over_a_year(&r.output[c]))
    });
    let rates = ["USA", "DEU", "JPN", "GBR"].map(|c| (c, RATE));
    table("policy rate", &rates, &|r, c| {
        deviation(&band(&r.rate[c][SETTLE..]))
    });
}

/// The filter keeps a cycle of four years and drops one of a year, a trend and a level.
#[test]
fn the_band_keeps_business_cycles() {
    let wave = |quarters: f64| -> Vec<f64> {
        (0..160)
            .map(|t| (2.0 * std::f64::consts::PI * f64::from(t) / quarters).sin())
            .collect()
    };
    let kept = |x: &[f64]| deviation(&band(x)[40..120]) / deviation(&wave(16.0));
    let trend: Vec<f64> = (0..160).map(|t| 5.0 + 0.3 * f64::from(t)).collect();
    assert!(
        (kept(&wave(16.0)) - 1.0).abs() < 0.1,
        "{}",
        kept(&wave(16.0))
    );
    assert!(kept(&wave(4.0)) < 0.05, "{}", kept(&wave(4.0)));
    assert!(kept(&trend) < 1e-9);
}

/// A steady rise has no swing; one of 2 points either way in the second decade shows there alone.
#[test]
fn a_swing_shows_in_its_decade() {
    let price = |swing: f64| -> Vec<f64> {
        (0..80)
            .map(|t| {
                let wave = if t < 40 { 0.0 } else { swing };
                0.5 * f64::from(t) + wave * (std::f64::consts::PI * f64::from(t) / 4.0).sin()
            })
            .collect()
    };
    let of = |swing| Quarters {
        prices: vec![price(swing)],
        ..Quarters::default()
    };
    let codes = ["USA".to_string()];
    assert_eq!(beyond_the_record(&of(0.0), &codes), []);
    let found = beyond_the_record(&of(1.0), &codes);
    assert_eq!((found.len(), found[0].0, found[0].1), (1, "USA", 2));
    assert!(
        (found[0].2 - 2.0 / f64::sqrt(2.0)).abs() < 0.1,
        "{}",
        found[0].2
    );
}
