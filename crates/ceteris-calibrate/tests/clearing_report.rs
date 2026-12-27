//! Clearing prices beside the stock-flow rule (S01, RFC 0465, #207): ensemble members in the sections of the rate-shock gate under
//! each, with no shock. It asserts nothing but the engine's invariants.
//!
//! `MEMBERS` (`0,3,22,29`) for `TICKS` (240) months. Needs `CETERIS_PACK` set to a calibrated pack. Run with
//! `--release --ignored --nocapture`.

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;
use std::time::Instant;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::policy_shock::SECTIONS;
use ceteris_econ::clearing::TOLERANCE;
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::sections::switch;
use ceteris_econ::systems::price_levels;
use ceteris_econ::{EconInputs, EconParams};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;

/// What a member's run did: each country's price level and real value added by month, and how it ended.
struct Run {
    prices: Vec<Vec<f64>>,
    output: Vec<Vec<f64>>,
    stopped: Option<String>,
    seconds: f64,
    /// Trials of all searches, months whose search did not end within the tolerance, and markets held at the bound.
    search: [u32; 3],
}

fn run(inputs: &Arc<EconInputs>, member: u64, clearing: bool, ticks: u32) -> Run {
    let params = EconParams {
        clearing_prices: clearing,
        ..EconParams::default()
    };
    let base = (params, inputs.trade_params());
    let mut sim = member_sim(inputs, &base, &register_priors(), member).unwrap();
    for s in SECTIONS {
        switch(sim.world_mut(), s, 1.0).unwrap();
    }
    let (start, mut prices, mut output) = (Instant::now(), Vec::new(), Vec::new());
    let (mut stopped, mut search) = (None, [0; 3]);
    for _ in 0..ticks {
        if let Err(v) = sim.step() {
            stopped = Some(v.to_string());
            break;
        }
        let w = sim.world();
        let found = w.scratch.clearing;
        search[0] += found.trials;
        search[1] += u32::from(found.gap > TOLERANCE);
        search[2] += found.bound;
        prices.push(price_levels(w));
        let mut made = vec![0.0; inputs.n_countries()];
        for (e, y) in w.output.iter().enumerate() {
            made[inputs.country_of(inputs.enterprises.province[e] as usize)] +=
                inputs.enterprises.a_va[e] * y;
        }
        output.push(made);
    }
    Run {
        prices,
        output,
        stopped,
        seconds: start.elapsed().as_secs_f64(),
        search,
    }
}

/// The standard deviation and the widest absolute value, in percent, of the changes over twelve months of `country` in
/// `months`; not a number where the run stopped before.
fn swings(path: &[Vec<f64>], country: usize, months: std::ops::Range<usize>) -> [f64; 2] {
    let change = |t: usize| 100.0 * libm::log(path[t][country] / path[t - 12][country]);
    if path.len() < months.end {
        return [f64::NAN; 2];
    }
    let x: Vec<f64> = months.map(change).collect();
    let n = x.len() as f64;
    let mean = x.iter().sum::<f64>() / n;
    let var = x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
    [var.sqrt(), x.iter().fold(0.0, |m, v| v.abs().max(m))]
}

#[test]
#[ignore = "minutes a member; the comparison of #207"]
fn clearing_prices_beside_the_rule() {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let env = |name: &str, or: &str| std::env::var(name).unwrap_or(or.into());
    let ticks: u32 = env("TICKS", "240").parse().unwrap();
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let inputs = Arc::new(EconInputs::from_pack(&graph, &dir).unwrap());
    let codes = benchmark::codes(&dir).unwrap();
    let who: Vec<usize> = ["USA", "DEU", "JPN", "GBR"]
        .iter()
        .filter_map(|c| codes.iter().position(|x| x == c))
        .collect();
    let half = ticks as usize / 2;
    println!(
        "member rule | months, seconds | per country: sd and widest inflation, sd and widest growth over a year (%), first half; second half"
    );
    for member in env("MEMBERS", "0,3,22,29").split(',') {
        let member: u64 = member.parse().unwrap();
        for clearing in [false, true] {
            let r = run(&inputs, member, clearing, ticks);
            let name = if clearing { "clearing" } else { "rule" };
            print!(
                "{member:>2} {name:<8} | {:>3} {:>4.0} |",
                r.prices.len(),
                r.seconds
            );
            for &c in &who {
                print!(" {}", codes[c]);
                for months in [24..half, half..ticks as usize] {
                    let ([a, b], [d, e]) = (
                        swings(&r.prices, c, months.clone()),
                        swings(&r.output, c, months),
                    );
                    print!(" {a:.2} {b:.1} {d:.2} {e:.1};");
                }
            }
            let widest = (0..inputs.n_countries())
                .map(|c| (swings(&r.prices, c, 24..ticks as usize)[1], c))
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .unwrap();
            println!(
                " | widest inflation {:.1} in {} | trials, not found, at the bound {:?} {}",
                widest.0,
                codes[widest.1],
                r.search,
                r.stopped.unwrap_or_default()
            );
        }
    }
}
