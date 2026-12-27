//! What moves the effective exchange rate in the policy-rate shock of RFC 0451 (#1433),
//! report-only: the response split by the terms of system 231, on the pack's largest floating
//! economy.
//!
//! The rule sets `ln e_j(t) = ln m_j(t-1) + g_j - g* - Gamma_j Q_j(t)` with `g` what the banks' stances are expected to earn (RFC 0624), so with
//! `neer = sum_j w_j (ln e_c - ln e_j)` the shock's response is the sum of three responses: the
//! expectation's, the stances' and the financier's premium's. A held peg takes its
//! anchor's rate, so its gap to the rule is reported apart.
//!
//! Needs `CETERIS_PACK` set to a calibrated pack; skips without it. `POLICY_SHOCK_SEEDS=0,1`
//! picks the members (0 by default). Run with `--release --ignored --nocapture`.

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;

use ceteris_calibrate::policy_shock::{self, HORIZON, SHOCK_MONTH};
use ceteris_econ::edit::apply_edit;
use ceteris_econ::ensemble::run_pair_path;
use ceteris_econ::world::to_numeraire_wide;
use ceteris_econ::{EconInputs, EconParams, EconWorld, fx};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;

/// Per country, its currency's terms at one tick, in logs, and its trade with `country`.
#[derive(Clone, Debug, Default)]
struct Terms {
    e: Vec<f64>,
    m: Vec<f64>,
    rate: Vec<f64>,
    premium: Vec<f64>,
    exports: Vec<f64>,
    imports: Vec<f64>,
    level: Vec<f64>,
    annual: Vec<f64>,
    gdp: Vec<f64>,
}

fn read(w: &EconWorld, country: usize) -> Terms {
    let inp = w.inputs();
    let nc = inp.n_countries();
    let Some((cur, p)) = w.currencies.as_ref().zip(w.monetary.as_ref()) else {
        return Terms::default();
    };
    let y = fx::nominal_output(w);
    let gamma = cur.fx.as_ref().map_or(0.0, |f| f.gamma);
    let bank = cur.bank_country();
    let pull_star = fx::pull(p, bank[cur.numeraire as usize]);
    let of = |f: &dyn Fn(usize) -> f64| -> Vec<f64> {
        (0..nc).map(|c| f(cur.of_country[c] as usize)).collect()
    };
    let ng = inp.n_goods();
    let flows = w.scratch.flows.mean();
    let pair = |i: usize, j: usize| -> f64 {
        if flows.pair_value.is_empty() {
            return 0.0;
        }
        (0..ng)
            .map(|g| flows.pair_value[(i * nc + j) * ng + g])
            .sum()
    };
    Terms {
        e: of(&|x| libm::log(cur.e[x])),
        m: of(&|x| libm::log(cur.m[x])),
        rate: of(&|x| fx::pull(p, bank[x]) - pull_star),
        premium: of(&|x| {
            if x == cur.numeraire as usize {
                0.0
            } else {
                gamma / y[x] * to_numeraire_wide(w.ledger.money_wide(cur.financier[x]))
            }
        }),
        exports: (0..nc).map(|j| pair(country, j)).collect(),
        imports: (0..nc).map(|j| pair(j, country)).collect(),
        level: ceteris_econ::systems::price_levels(w)
            .iter()
            .map(|&x| libm::log(x))
            .collect(),
        annual: p.rates.clone(),
        gdp: of(&|x| y[x]),
    }
}

#[test]
#[ignore = "diagnosis: run by hand with --release --nocapture on a calibrated pack (#1433)"]
fn the_effective_rate_response_by_term() {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    let base = (EconParams::default(), inputs.trade_params());
    let inputs = Arc::new(inputs);
    let mut w = EconWorld::new(Arc::clone(&inputs), base.0.clone(), base.1.clone());
    for e in &policy_shock::logs(0, policy_shock::Gate::P5a, &[]).0 {
        apply_edit(&mut w, e).unwrap();
    }
    let country = policy_shock::largest_floating(&w).expect("a floating economy");
    let numeraire = w.currencies.as_ref().unwrap().numeraire;
    let regimes: Vec<String> = w
        .monetary
        .as_ref()
        .unwrap()
        .banks
        .iter()
        .map(|b| format!("{:?}", b.regime).chars().take(28).collect())
        .collect();
    eprintln!("country {country}, numeraire currency {numeraire}");
    let seeds: Vec<u64> = std::env::var("POLICY_SHOCK_SEEDS").map_or(vec![0], |s| {
        s.split(',')
            .map(|x| x.trim().parse().expect("a seed"))
            .collect()
    });
    let (baseline, branch) = policy_shock::logs(country, policy_shock::Gate::P5a, &[]);
    let first = (SHOCK_MONTH + 1) as usize;
    for seed in seeds {
        let pair = run_pair_path(
            &inputs,
            &base,
            &register_priors(),
            (&baseline, &branch),
            &[seed],
            (first as u32 + HORIZON as u32, 1),
            |w| read(w, country),
        )
        .unwrap();
        let (b, s) = (&pair.baseline[0].outcome, &pair.branch[0].outcome);
        let (b, s): (Vec<&Terms>, Vec<&Terms>) = (
            b.iter().map(|x| &x.1).collect(),
            s.iter().map(|x| &x.1).collect(),
        );
        let nc = inputs.n_countries();
        let mut weights: Vec<f64> = (0..nc)
            .map(|j| b[first - 1].exports[j] + b[first - 1].imports[j])
            .collect();
        weights[country] = 0.0;
        let total: f64 = weights.iter().sum();
        weights.iter_mut().for_each(|x| *x /= total);
        // response of the weighted mean of (own less partner's) of one term
        let resp = |f: &dyn Fn(&[&Terms], usize) -> f64| -> f64 {
            (0..nc)
                .map(|j| weights[j] * ((f(&s, country) - f(&b, country)) - (f(&s, j) - f(&b, j))))
                .sum::<f64>()
        };
        eprintln!("seed {seed}: responses in 1e-6 log points");
        eprintln!(
            "  h     neer  expect.  rate dif  premium  peg gap | own price  own rate bp | trade balance, base, change (share of GDP)"
        );
        for h in 0..=HORIZON {
            let t = first + h;
            let e = resp(&|a, c| a[t].e[c]);
            let m = resp(&|a, c| a[t - 1].m[c]);
            let r = resp(&|a, c| a[t].rate[c]);
            let q = -resp(&|a, c| a[t].premium[c]);
            let bal = |a: &[&Terms]| {
                (a[t].exports.iter().sum::<f64>() - a[t].imports.iter().sum::<f64>()) * 12.0
                    / a[t].gdp[country]
            };
            eprintln!(
                "  {h:<3} {:>7.0} {:>8.0} {:>9.0} {:>8.0} {:>8.0} | {:>8.0} {:>8.2} | {:>9.5} {:>9.6}",
                e * 1e6,
                m * 1e6,
                r * 1e6,
                q * 1e6,
                (e - m - r - q) * 1e6,
                (s[t].level[country] - b[t].level[country]) * 1e6,
                (s[t].annual[country] - b[t].annual[country]) * 1e4,
                bal(&b),
                bal(&s) - bal(&b),
            );
        }
        let mut order: Vec<usize> = (0..nc).collect();
        order.sort_by(|&a, &c| weights[c].total_cmp(&weights[a]));
        for &j in order.iter().take(10) {
            eprintln!("  partner {j} weight {:.3} {}", weights[j], regimes[j]);
            for h in [0, 1, 2, 3, 6, 12, 24, 36, 48] {
                let t = first + h;
                let d = |f: &dyn Fn(&Terms) -> f64| (f(s[t]) - f(b[t])) * 1e6;
                eprintln!(
                    "    h {h:<2} d ln e {:>7.0} d rate dif {:>7.0} d premium {:>7.0} | base: ln e {:>7.4} premium {:>8.4} rate {:>7.4} own {:>7.4}",
                    d(&|x| x.e[j]),
                    d(&|x| x.rate[j]),
                    d(&|x| x.premium[j]),
                    b[t].e[j],
                    b[t].premium[j],
                    b[t].annual[j],
                    b[t].annual[country],
                );
            }
        }
    }
}
