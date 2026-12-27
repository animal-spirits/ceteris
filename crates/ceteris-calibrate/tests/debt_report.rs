//! What governments come to owe on the CI pack, and what they pay on it (RFC 0654, #217), reported.

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::policy_shock::SECTIONS;
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::events::SOVEREIGN_DEFAULT;
use ceteris_econ::fixture::made_up_government;
use ceteris_econ::sections::switch;
use ceteris_econ::{EconInputs, EconParams};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;

/// By year and country, debt over GDP and the interest rate on it, and the defaults: country and year.
type Run = (Vec<Vec<[f64; 2]>>, Vec<(usize, u32)>);

/// Members 0 to `MEMBERS` (4) for `YEARS` (50): one made-up government everywhere, which owes `DEBT` (60) percent of
/// GDP at first and takes `SURPLUS` (0) thousandths of GDP a year more than it spends before interest.
#[test]
#[ignore = "minutes; a report (#217)"]
fn what_governments_owe() {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let env = |name: &str, default: i64| {
        std::env::var(name).map_or(default, |v| v.parse().expect("a number"))
    };
    let (members, years) = (env("MEMBERS", 4) as u64, env("YEARS", 50) as u64);
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let mut inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    let mut government = made_up_government();
    government.debt = env("DEBT", 60) as f64 / 100.0;
    let taken =
        government.revenue.iter().map(|r| r.revenue).sum::<f64>() + government.other_revenue;
    let spent: f64 = government.spending.iter().sum();
    let spending = taken * (1.0 - env("SURPLUS", 0) as f64 / 1000.0 / taken) / spent;
    government.spending = government.spending.map(|x| x * spending);
    inputs.fiscal = Some(Arc::new(vec![government; inputs.n_countries()]));
    let codes = benchmark::codes(&dir).unwrap();
    let inputs = Arc::new(inputs);
    let run = |member: u64| {
        let base = (EconParams::default(), inputs.trade_params());
        let mut sim = member_sim(&inputs, &base, &register_priors(), member).unwrap();
        for s in SECTIONS
            .iter()
            .chain(&["section.risk_appetite", "section.fiscal"])
        {
            switch(sim.world_mut(), s, 1.0).unwrap();
        }
        let mut rows = Vec::new();
        for month in 1..=12 * years {
            if let Err(stop) = sim.step() {
                println!("member {member} stops in month {month}: {stop}");
                break;
            }
            if month % 12 == 0 {
                let g = sim.world().fiscal.as_ref().unwrap();
                let of = g.rule.iter().zip(&g.interest_rate);
                rows.push(of.map(|(r, i)| [r.owed, 12.0 * i]).collect::<Vec<_>>());
            }
        }
        let log = sim.world().events().events().iter();
        let defaults = log.filter(|e| e.kind == SOVEREIGN_DEFAULT && e.system.0 == 232);
        let defaults: Vec<(usize, u32)> = defaults
            .map(|e| (e.subject.0 as usize, 2000 + e.tick / 12))
            .collect();
        (rows, defaults)
    };
    let runs: Vec<Run> = std::thread::scope(|s| {
        let runs: Vec<_> = (0..members).map(|m| s.spawn(move || run(m))).collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    for (m, (rows, defaults)) in runs.iter().enumerate() {
        println!(
            "member {m}: debt over GDP and the interest rate on it, percent, and the years of its defaults"
        );
        for (c, code) in codes.iter().enumerate() {
            let at = |y: usize| rows.get(y - 1).map_or([f64::NAN; 2], |r| r[c]);
            let line: Vec<String> = [1, 5, 10, 20, 30, 50, 75, 100]
                .into_iter()
                .filter(|&y| y <= rows.len())
                .map(|y| at(y).map(|x| format!("{:.1}", 100.0 * x)).join("/"))
                .collect();
            let years = defaults.iter().filter(|(k, _)| *k == c);
            let years: Vec<String> = years.map(|(_, y)| y.to_string()).collect();
            println!("  {code} {} {}", line.join(" "), years.join(" "));
        }
        let last = rows.iter().rev().take(10).flatten();
        let dearest = last.map(|x| x[1]).fold(0.0, f64::max);
        println!(
            "  dearest debt of the last ten years: {:.1}",
            100.0 * dearest
        );
    }
}
