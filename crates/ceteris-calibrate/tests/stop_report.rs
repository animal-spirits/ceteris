#![allow(clippy::disallowed_methods)] // tests are not hashed
//! Where a calm run of `swings_report` runs away: member `MEMBER` (3) for `YEARS` (20), once for each of `VARIANTS`, all at once.
//! A variant is a name and what it changes, `name=change+change`, where a change is `-section`, `+section` off or on, or `gain:x`
//! for P45. Prints the countries and markets whose prices have risen most each year, each month in the last year before a stop, and the stop.
use std::collections::VecDeque;
use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::policy_shock::{self, BANKS, SECTIONS};
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::fixture::united_states_banks;
use ceteris_econ::sections::switch;
use ceteris_econ::systems::price_levels;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;

struct Start {
    level: Vec<f64>,
    price: Vec<f64>,
    wage: Vec<f64>,
}

fn largest(x: impl Iterator<Item = f64>, n: usize) -> Vec<(usize, f64)> {
    let mut x: Vec<(usize, f64)> = x.enumerate().filter(|x| x.1.is_finite()).collect();
    x.sort_by(|a, b| b.1.total_cmp(&a.1));
    x.truncate(n);
    x
}

/// The five countries whose consumer prices have risen most, in logs, each with its wages, its money, what its firms owe, the
/// inflation it expects a year, its policy rate and its exchange rate; and the five markets whose prices have.
fn line(w: &EconWorld, s: &Start, codes: &[String]) -> String {
    let inp = w.inputs();
    let (np, ng) = (inp.n_provinces(), inp.n_goods());
    let ln = |a: f64, b: f64| libm::log(a / b);
    let level = price_levels(w);
    let mut out = String::new();
    for (c, x) in largest(level.iter().zip(&s.level).map(|(a, b)| ln(*a, *b)), 5) {
        let own = |i: usize| inp.country_of(i) == c;
        let of: Vec<usize> = (0..np).filter(|&i| own(i)).collect();
        let wage = of.iter().map(|&i| ln(w.wage[i], s.wage[i])).sum::<f64>() / of.len() as f64;
        let acc = &w.layout().accounts;
        let (mut held, mut owed) = (0.0, 0.0);
        for (k, &a) in acc.pop.iter().enumerate() {
            if own(inp.pops.province[k] as usize) {
                held += w.ledger.money(a) as f64;
            }
        }
        for (e, &a) in acc.enterprise.iter().enumerate() {
            if own(inp.enterprises.province[e] as usize) {
                owed += (-w.ledger.money(a)).max(0) as f64;
            }
        }
        let rate = w.monetary.as_ref().map_or(0.0, |m| m.rates[c]);
        let cur = w.currencies.as_ref().expect("a gate section");
        let a = cur.of_country[c] as usize;
        out += &format!(
            " {} {x:.2} (wages {wage:.2}, held {held:.1e}, firms owe {owed:.1e}, expects {:.1}%, rate {:.1}%, currency {} at {:.2}, {} provinces)",
            codes[c],
            1200.0 * cur.expected_inflation[a],
            100.0 * rate,
            codes[cur.bank[a] as usize],
            cur.e[a],
            of.len()
        );
    }
    out += " | markets";
    let m = &w.markets;
    let far = m.price.iter().zip(&s.price).enumerate();
    let far = far.map(|(j, (a, b))| if m.active[j] { ln(*a, *b) } else { f64::NAN });
    for (j, x) in largest(far, 5) {
        out += &format!(
            " {} {} good {} {x:.2} (made {:.1e}, sold {:.1e})",
            codes[inp.country_of(j / ng)],
            j / ng,
            j % ng,
            m.supply[j],
            m.sales[j]
        );
    }
    out
}

#[test]
#[ignore = "minutes; owner-side"]
fn where_a_run_runs_away() {
    let env = |n: &str, d: &str| std::env::var(n).unwrap_or_else(|_| d.to_string());
    let dir = std::path::PathBuf::from(std::env::var("CETERIS_PACK").expect("a calibrated pack"));
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let mut inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    if inputs.banks.is_none() {
        let banks = vec![Some(united_states_banks()); inputs.n_countries()];
        inputs.banks = Some(Arc::new(banks));
    }
    let (codes, inputs) = (benchmark::codes(&dir).unwrap(), Arc::new(inputs));
    let (member, years) = (env("MEMBER", "3"), env("YEARS", "20"));
    let (member, years): (u64, usize) = (member.parse().unwrap(), years.parse().unwrap());
    let variants = env("VARIANTS", "asis=");
    std::thread::scope(|s| {
        for variant in variants.split(',') {
            let (inputs, codes) = (&inputs, &codes);
            s.spawn(move || {
                let (name, changes) = variant.split_once('=').expect("name=changes");
                let mut base = (EconParams::default(), policy_shock::trade_params(inputs));
                let mut on: Vec<(String, f64)> = (SECTIONS.iter().chain(&BANKS))
                    .map(|s| (s.to_string(), 1.0))
                    .collect();
                for change in changes.split('+').filter(|c| !c.is_empty()) {
                    if let Some(g) = change.strip_prefix("gain:") {
                        base.1.expectation_gain = g.parse().unwrap();
                    } else if let Some(off) = change.strip_prefix('-') {
                        on.retain(|(s, _)| s != off);
                        on.push((off.to_string(), 0.0));
                    } else {
                        on.push((change.to_string(), 1.0));
                    }
                }
                let mut sim = member_sim(inputs, &base, &register_priors(), member).unwrap();
                for (s, v) in &on {
                    switch(sim.world_mut(), s, *v).unwrap_or_else(|e| panic!("{name}: {s}: {e:?}"));
                }
                let w = sim.world();
                let start = Start {
                    level: price_levels(w),
                    price: w.markets.price.clone(),
                    wage: w.wage.clone(),
                };
                let mut last = VecDeque::new();
                for month in 1..=12 * years {
                    if let Err(e) = sim.step() {
                        last.iter().for_each(|l| println!("{l}"));
                        println!("{name} STOPS in month {month}: {e}");
                        return;
                    }
                    let l = format!("{name} {month}:{}", line(sim.world(), &start, codes));
                    if month % 12 == 0 {
                        println!("{l}");
                    }
                    last.push_back(l);
                    if last.len() > 12 {
                        last.pop_front();
                    }
                }
                println!("{name} FINISHED {years} years");
            });
        }
    });
}
