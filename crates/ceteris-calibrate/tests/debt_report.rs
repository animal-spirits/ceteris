//! What governments come to owe on the CI pack, and what they pay on it (RFC 0654, #217), reported.

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::policy_shock::{BANKS, SECTIONS};
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::events::SOVEREIGN_DEFAULT;
use ceteris_econ::fixture::{made_up_government, united_states_banks};
use ceteris_econ::sections::switch;
use ceteris_econ::systems::price_levels;
use ceteris_econ::{EconInputs, EconParams};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;

/// By year and country, debt over GDP and the interest rate on it; the defaults, country and year; and for each default the business
/// loans of the country's banks a year after it over those of the month before it, and the government's spending at constant prices
/// over the year after it, over that of the year before.
type Run = (Vec<Vec<[f64; 2]>>, Vec<(usize, u32)>, Vec<[f64; 2]>);

/// Members 0 to `MEMBERS` (4) for `YEARS` (50): one made-up government everywhere, which owes `DEBT` (60) percent of
/// GDP at first and takes `SURPLUS` (0) thousandths of GDP a year more than it spends before interest.
/// `BANKS=1` adds banks and what follows from them.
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
    let banks = env("BANKS", 0) != 0;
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
    if banks && inputs.banks.is_none() {
        println!("no bank data in the pack: every country takes the United States' ratios of 2000");
        inputs.banks = Some(Arc::new(vec![
            Some(united_states_banks());
            inputs.n_countries()
        ]));
    }
    let codes = benchmark::codes(&dir).unwrap();
    let inputs = Arc::new(inputs);
    let run = |member: u64| {
        let base = (EconParams::default(), inputs.trade_params());
        let mut sim = member_sim(&inputs, &base, &register_priors(), member).unwrap();
        for s in SECTIONS
            .iter()
            .chain(BANKS.iter().filter(|_| banks))
            .chain(&["section.risk_appetite", "section.fiscal"])
        {
            switch(sim.world_mut(), s, 1.0).unwrap();
        }
        let (mut rows, mut loans, mut spent) = (Vec::new(), Vec::new(), Vec::new());
        for month in 1..=12 * years {
            if let Err(stop) = sim.step() {
                println!("member {member} stops in month {month}: {stop}");
                break;
            }
            let books = sim.world().banks.iter().flat_map(|b| &b.books);
            let lent = books.map(|b| b.as_ref().map_or(0, |b| b.loans.iter().sum::<i128>()) as f64);
            loans.push(lent.collect::<Vec<_>>());
            let budgets = sim.world().scratch.fiscal.budgets.iter();
            let real = budgets.zip(price_levels(sim.world()));
            spent.push(real.map(|(b, p)| b.spending as f64 / p).collect::<Vec<_>>());
            if month % 12 == 0 {
                let g = sim.world().fiscal.as_ref().unwrap();
                let of = g.rule.iter().zip(&g.interest_rate);
                rows.push(of.map(|(r, i)| [r.owed, 12.0 * i]).collect::<Vec<_>>());
            }
        }
        let log = sim.world().events().events().iter();
        let defaults = log.filter(|e| e.kind == SOVEREIGN_DEFAULT && e.system.0 == 232);
        let (mut years, mut credit) = (Vec::new(), Vec::new());
        for e in defaults {
            let (c, t) = (e.subject.0 as usize, e.tick as usize);
            years.push((c, 2000 + e.tick / 12));
            let at = |t: usize| loans.get(t).and_then(|x| x.get(c)).copied();
            let before = t.checked_sub(1).and_then(at);
            let credit_left = before.zip(at(t + 12)).map_or(f64::NAN, |(x, y)| y / x);
            let year = |from: Option<usize>| -> f64 {
                let months = from.and_then(|f| spent.get(f..f + 12));
                months.map_or(f64::NAN, |m| m.iter().map(|x| x[c]).sum())
            };
            credit.push([credit_left, year(Some(t)) / year(t.checked_sub(12))]);
        }
        (rows, years, credit)
    };
    let runs: Vec<Run> = std::thread::scope(|s| {
        let runs: Vec<_> = (0..members).map(|m| s.spawn(move || run(m))).collect();
        runs.into_iter().map(|r| r.join().unwrap()).collect()
    });
    for (m, (rows, defaults, credit)) in runs.iter().enumerate() {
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
        if banks {
            let of = defaults.iter().zip(credit);
            let of: Vec<String> = of
                .map(|((c, y), x)| format!("{} {y} {:.3}", codes[*c], x[0]))
                .collect();
            println!("  loans a year after a default: {}", of.join(", "));
        }
        let kept: Vec<f64> = (credit.iter().map(|x| x[1]))
            .filter(|x| x.is_finite())
            .collect();
        println!(
            "  spending in the year after a default over the year before: mean {:.3} of {}",
            kept.iter().sum::<f64>() / kept.len() as f64,
            kept.len()
        );
        let last = rows.iter().rev().take(10).flatten();
        let dearest = last.map(|x| x[1]).fold(0.0, f64::max);
        println!(
            "  dearest debt of the last ten years: {:.1}",
            100.0 * dearest
        );
    }
}
