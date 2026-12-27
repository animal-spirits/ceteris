#![allow(clippy::disallowed_methods)] // tests are not hashed
//! How strongly the model's investment follows the growth of an industry, beside Wurgler (2000), for the fit of P11 (ADR 0695, #1328):
//! per country, the slope of the yearly log change of an industry's orders on that of its value added, both in dollars, with an
//! intercept (his equation 1). A change of either beyond one, or an industry below a thousandth of its country's value added, is left
//! out, as he does.
//!
//! The report prints the mean over his countries for each scale in `P11` (0), over `YEARS` (10) of the default parameters, beside his
//! own mean over those that the pack has: 0.429 over all 65, and more on the small pack, which holds the rich ones. Needs
//! `CETERIS_PACK` set to a calibrated pack. Run with `--release --ignored --nocapture`.

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::policy_shock::{self, SECTIONS};
use ceteris_econ::EconWorld;
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::investment_rule::{MEAN_ELASTICITY, dispersions};
use ceteris_econ::sections::switch;
use ceteris_econ::{EconInputs, EconParams};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_pack::econ::elasticities;

/// One year of one industry of a country: its log investment and value added, and the latter's share of the country's.
type Year = (f64, f64, f64);

/// The slope of the regression over the industries' years, with the number of changes it rests on.
fn elasticity(industries: &[Vec<Year>]) -> Option<(f64, usize)> {
    let mut points = vec![];
    for years in industries {
        for w in years.windows(2) {
            let (di, dv) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
            if di.abs() <= 1.0 && dv.abs() <= 1.0 && w[1].2 >= 0.001 {
                points.push((dv, di));
            }
        }
    }
    let n = points.len() as f64;
    let mean = |f: fn(&(f64, f64)) -> f64| points.iter().map(f).sum::<f64>() / n;
    let (x, y) = (mean(|p| p.0), mean(|p| p.1));
    let var: f64 = points.iter().map(|p| (p.0 - x).powi(2)).sum();
    let cov: f64 = points.iter().map(|p| (p.0 - x) * (p.1 - y)).sum();
    (var > 0.0).then_some((cov / var, points.len()))
}

/// The month's orders and value added of each country and good, in dollars, added to `sum`.
fn add(w: &EconWorld, sum: &mut [[f64; 2]]) {
    let inputs = w.inputs();
    let (ng, capital) = (inputs.n_goods(), w.capital.as_ref().expect("a section"));
    let currencies = w.currencies.as_ref().expect("a section");
    for e in 0..inputs.n_enterprises() {
        let (p, g) = (
            inputs.enterprises.province[e] as usize,
            usize::from(inputs.enterprises.good[e]),
        );
        let c = inputs.country_of(p);
        let dollars = currencies.e[currencies.of_country[c] as usize];
        let made = inputs.enterprises.a_va[e] * w.output[e] * w.markets.price[p * ng + g]
            / inputs.base_output_price(e);
        let ordered: f64 = (e * capital.classes..(e + 1) * capital.classes)
            .map(|j| {
                let price = &w.price_index[p * ng..(p + 1) * ng];
                let unit: f64 = (capital.mix[j].iter().zip(price))
                    .filter(|(_, p)| p.is_finite())
                    .map(|(m, p)| m * p)
                    .sum();
                capital.order[j] * unit
            })
            .sum();
        let s = &mut sum[c * ng + g];
        s[0] += dollars * ordered;
        s[1] += dollars * made;
    }
}

/// The years of each industry, `[country * goods + good]`, of a run of `years` with the scale `p11` and each country's `own` elasticity.
fn run(inputs: &Arc<EconInputs>, own: &[f64], p11: f64, years: usize) -> Vec<Vec<Year>> {
    let base = (EconParams::default(), policy_shock::trade_params(inputs));
    let mut sim = member_sim(inputs, &base, &[], 0).unwrap();
    for s in SECTIONS {
        switch(sim.world_mut(), s, 1.0).unwrap();
    }
    let (nc, ng) = (inputs.n_countries(), inputs.n_goods());
    let rule = (sim.world_mut().capital.as_mut()).and_then(|c| c.rule.as_mut());
    rule.expect("a section").beta = dispersions(p11, own);
    let mut out = vec![vec![]; nc * ng];
    for _ in 0..years {
        let mut sum = vec![[0.0; 2]; nc * ng];
        for _ in 0..12 {
            if let Err(stop) = sim.step() {
                println!("P11 {p11} stops: {stop}");
                return out;
            }
            add(sim.world(), &mut sum);
        }
        for (k, s) in sum.iter().enumerate() {
            let country = &sum[k / ng * ng..(k / ng + 1) * ng];
            let all: f64 = country.iter().map(|s| s[1]).sum();
            if s[0] > 0.0 && s[1] > 0.0 {
                out[k].push((s[0].ln(), s[1].ln(), s[1] / all));
            }
        }
    }
    out
}

#[test]
fn the_slope_of_a_made_up_panel_is_found() {
    // two industries whose investment moves by 0.4 of what value added does, on a trend of its own, and a jump that is left out
    let path = |g: [f64; 3]| {
        let mut v = 0.0;
        let mut years = vec![(0.0, 0.0, 0.5)];
        for (t, g) in g.into_iter().enumerate() {
            v += g;
            years.push((0.4 * v + 0.03 * (t + 1) as f64, v, 0.5));
        }
        years
    };
    let (eta, n) = elasticity(&[path([0.1, -0.2, 0.05]), path([0.0, 0.3, 2.0])]).unwrap();
    assert!((eta - 0.4).abs() < 1e-12, "{eta}");
    assert_eq!(n, 5);
    assert_eq!(elasticity(&[]), None);
}

#[test]
#[ignore = "a report: ten years for each scale, needs CETERIS_PACK"]
fn elasticity_report() {
    let dir = data::dir("CETERIS_PACK", "a calibrated pack").unwrap();
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let inputs = Arc::new(EconInputs::from_pack(&graph, &dir).unwrap());
    let codes = benchmark::codes(&dir).unwrap();
    // from the table itself, since a pack cut before #1329 has none
    let table = elasticities::parse(elasticities::CONFIG).unwrap();
    let all: Vec<f64> = (codes.iter())
        .map(|c| table.get(c).copied().unwrap_or(MEAN_ELASTICITY))
        .collect();
    let years = std::env::var("YEARS").map_or(10, |v| v.parse().unwrap());
    let scales: Vec<f64> = std::env::var("P11")
        .unwrap_or_else(|_| "0".into())
        .split(',')
        .map(|x| x.parse().unwrap())
        .collect();
    let ng = inputs.n_goods();
    std::thread::scope(|s| {
        for p11 in scales {
            let (inputs, codes, table, all) = (&inputs, &codes, &table, &all);
            s.spawn(move || {
                let industries = run(inputs, all, p11, years);
                let own: Vec<(&String, f64, usize)> = (codes.iter().enumerate())
                    .filter(|(_, code)| table.contains_key(*code))
                    .filter_map(|(c, code)| {
                        let (eta, n) = elasticity(&industries[c * ng..(c + 1) * ng])?;
                        Some((code, eta, n))
                    })
                    .collect();
                let n = own.len() as f64;
                let mean = own.iter().map(|x| x.1).sum::<f64>() / n;
                let his = own.iter().map(|x| table[x.0]).sum::<f64>() / n;
                let list: Vec<String> = (own.iter())
                    .map(|(code, eta, n)| format!("{code} {eta:.2}/{:.2} ({n})", table[*code]))
                    .collect();
                println!(
                    "P11 {p11}: mean {mean:.3}, his {his:.3}, over {} countries\n  {}",
                    own.len(),
                    list.join(", ")
                );
            });
        }
    });
}
