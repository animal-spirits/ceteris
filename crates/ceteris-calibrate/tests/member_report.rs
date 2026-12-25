//! #1188: ensemble members whose gate run stops on an overflow, month by month, with parts of the
//! gate's model switched. Owner-side on the full pack; it asserts nothing but the engine's
//! invariants.

#[path = "common/data.rs"]
mod data;

use std::fmt::Write as _;
use std::sync::Arc;

use ceteris_calibrate::policy_shock::SECTIONS;
use ceteris_econ::banks::{CountryBanks, Terms};
use ceteris_econ::ensemble::member_sim;
use ceteris_econ::sections::switch;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::ensemble::register_priors;

/// The United States' banks of 2000, as in the tests of RFC 0589.
fn united_states() -> CountryBanks {
    let row = |share, capital, loan_rate, funding_rate, cost_rate| Terms {
        share,
        capital,
        loan_rate,
        funding_rate,
        cost_rate,
    };
    CountryBanks {
        loans: 0.16,
        archetypes: [
            row(0.52, 0.1148, 0.082, 0.0446, 0.0091),
            row(0.10, 0.1281, 0.0848, 0.042, 0.014),
            row(0.13, 0.1488, 0.0849, 0.0397, 0.0228),
            Terms::default(),
            row(0.25, 0.1281, 0.0848, 0.042, 0.014),
        ],
    }
}

/// The three largest absolute steps from `last` to `now`, where both are positive.
fn steepest(last: &[f64], now: &[f64]) -> Vec<(usize, f64)> {
    let mut steps: Vec<(usize, f64)> = (last.iter().zip(now).enumerate())
        .filter(|(_, (a, b))| **a > 0.0 && **b > 0.0)
        .map(|(k, (a, b))| (k, libm::log(b / a)))
        .collect();
    steps.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    steps.truncate(3);
    steps
}

/// Money held and owed, pops and enterprises, over what they held at the start.
fn balances(w: &EconWorld) -> [f64; 2] {
    let accounts = &w.layout().accounts;
    let mut out = [0.0; 2];
    for &a in accounts.pop.iter().chain(&accounts.enterprise) {
        let x = w.ledger.money(a) as f64;
        out[usize::from(x < 0.0)] += x.abs();
    }
    out
}

/// One member's run of `ticks` months with `sections` on: a line each month from `from`.
fn report(
    name: &str,
    inputs: &Arc<EconInputs>,
    (member, sections): (u64, &[&str]),
    (from, ticks): (u32, u32),
) -> String {
    let base = (EconParams::default(), inputs.trade_params());
    let mut sim = member_sim(inputs, &base, &register_priors(), member).unwrap();
    for s in sections {
        switch(sim.world_mut(), s, 1.0).unwrap();
    }
    let mut out = String::new();
    let start = sim.world().world_price_index();
    let money = balances(sim.world())[0];
    let ng = inputs.n_goods();
    let read = |w: &EconWorld| {
        let cur = w.currencies.as_ref();
        (
            w.markets.price.clone(),
            cur.map_or_else(Vec::new, |c| c.e.clone()),
            ceteris_econ::systems::price_levels(w),
        )
    };
    let mut last = read(sim.world());
    for t in 1..=ticks {
        if let Err(v) = sim.step() {
            writeln!(out, "{name} {t} stopped: {v}").unwrap();
            return out;
        }
        let now = read(sim.world());
        if t >= from || t.is_multiple_of(12) {
            let [held, owed] = balances(sim.world());
            let list = |x: Vec<(usize, f64)>, of: &dyn Fn(usize) -> String| {
                (x.iter().map(|(k, d)| format!("{}:{d:+.2}", of(*k))))
                    .collect::<Vec<_>>()
                    .join(" ")
            };
            writeln!(
                out,
                "{name} {t} index {:.3} money {:.2} debt {:.2} | markets {} | levels {} | currencies {}",
                sim.world().world_price_index() / start,
                held / money,
                owed / money,
                list(steepest(&last.0, &now.0), &|k| format!(
                    "c{}p{}g{}",
                    inputs.country_of(k / ng),
                    k / ng,
                    k % ng
                )),
                list(steepest(&last.2, &now.2), &|k| format!("c{k}")),
                list(steepest(&last.1, &now.1), &|k| format!("e{k}")),
            )
            .unwrap();
        }
        last = now;
    }
    out
}

/// Members `MEMBERS` (`1,27`) for `TICKS` (61) months: the gate's sections, the same without the investment rule, and
/// with gradual refills, markdowns, banks and the last two. Months from `FROM` (45), and each year's end before.
#[test]
#[ignore = "minutes on the full pack; owner-side (#1188)"]
fn members_that_stop_with_parts_switched() {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let env = |name: &str, default: &str| std::env::var(name).unwrap_or(default.into());
    let months = (
        env("FROM", "45").parse().unwrap(),
        env("TICKS", "61").parse().unwrap(),
    );
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let mut inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    if inputs.banks.is_none() {
        println!("no bank data in the pack: every country takes the United States' ratios of 2000");
        inputs.banks = Some(Arc::new(vec![Some(united_states()); inputs.n_countries()]));
    }
    let inputs = Arc::new(inputs);
    let with = |more: &[&'static str]| [&SECTIONS[..], more].concat();
    let variants = [
        ("gate", with(&[])),
        ("fixed", SECTIONS[..4].to_vec()),
        ("refill", with(&["section.local_refill"])),
        ("markdowns", with(&["section.markdowns"])),
        ("banks", with(&["section.banks"])),
        ("both", with(&["section.markdowns", "section.banks"])),
    ];
    for member in env("MEMBERS", "1,27").split(',') {
        let member: u64 = member.trim().parse().unwrap();
        let texts: Vec<String> = std::thread::scope(|s| {
            let runs: Vec<_> = variants
                .iter()
                .map(|(name, sections)| {
                    let name = format!("m{member} {name}");
                    let inputs = &inputs;
                    s.spawn(move || report(&name, inputs, (member, sections), months))
                })
                .collect();
            runs.into_iter().map(|r| r.join().unwrap()).collect()
        });
        texts.iter().for_each(|t| print!("{t}"));
    }
}
