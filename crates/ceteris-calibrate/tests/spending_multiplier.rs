//! What a government's purchases do to output on the CI pack, by the state of the economy (P5 PLAN C2, RFC 0617).

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;

use ceteris_calibrate::policy_shock::SECTIONS;
use ceteris_core::sim::Sim;
use ceteris_econ::fixture::made_up_government;
use ceteris_econ::sections::switch;
use ceteris_econ::systems::{SEED, price_levels, schedule};
use ceteris_econ::world::{EconWorld, MINOR_PER_UNIT};
use ceteris_econ::{EconInputs, EconParams};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;

/// Months before the purchases, and with them.
const BEFORE: u32 = 36;
const WITH: u32 = 12;

/// The employment rate of `country` before 1% of its GDP in purchases, and what they add to its output in the last month over what
/// they cost, where governments spend `spending` times the made-up government's.
fn measure(inputs: &EconInputs, country: usize, spending: f64) -> [f64; 2] {
    let mut inputs = inputs.clone();
    let mut government = made_up_government();
    government.spending = government.spending.map(|s| s * spending);
    inputs.fiscal = Some(Arc::new(vec![government; inputs.n_countries()]));
    let trade = inputs.trade_params();
    let mut w = EconWorld::new(Arc::new(inputs), EconParams::default(), trade);
    for s in ["section.consumption"]
        .iter()
        .chain(&SECTIONS)
        .chain(&["section.fiscal"])
    {
        switch(&mut w, s, 1.0).unwrap();
    }
    let mut sim = Sim::new(w, schedule(), SEED);
    sim.run_until(BEFORE).unwrap_or_else(|v| panic!("{v}"));
    let calm = sim.world().clone();
    let inp = calm.inputs().clone();
    let (gdp, price) = (inp.base_gdp()[country], price_levels(&calm)[country]);
    let shares = &inp.countries.gov[country];
    let mut bought = calm.clone();
    for (g, x) in shares.iter().enumerate() {
        let value = 0.01 * gdp * price * x / shares.iter().sum::<f64>();
        bought.set_final_demand(country, g, (value * MINOR_PER_UNIT).round() as i64);
    }
    let own = |e: &usize| inp.country_of(inp.enterprises.province[*e] as usize) == country;
    let output = |w: EconWorld| {
        let mut sim = Sim::new(w, schedule(), SEED);
        sim.run_until(WITH).unwrap_or_else(|v| panic!("{v}"));
        let made = &sim.world().output;
        let of = (0..made.len()).filter(own);
        of.map(|e| inp.enterprises.a_va[e] * made[e]).sum::<f64>()
    };
    let jobs = (0..inp.n_enterprises()).filter(own);
    let jobs: f64 = jobs.map(|e| calm.employment[e]).sum();
    let labour: f64 = (0..inp.n_provinces())
        .filter(|&i| inp.country_of(i) == country)
        .map(|i| calm.people.supply[i])
        .sum();
    let more = output(bought) - output(calm);
    [jobs / labour, more / (0.01 * gdp)]
}

/// Purchases add less to output where everyone has work than in a steady economy, and less there than in a slump with the
/// policy rate at 0. In the steady one they add part of what they cost.
#[test]
fn a_multiplier_is_larger_the_more_slack_there_is() {
    let Some(dir) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    let largest = |gdp: Vec<f64>| (0..gdp.len()).max_by(|&a, &b| gdp[a].total_cmp(&gdp[b]));
    let country = largest(inputs.base_gdp()).unwrap();
    let states: Vec<[f64; 2]> = std::thread::scope(|s| {
        let runs = [1.0, 0.85, 0.77].map(|x| {
            s.spawn({
                let inputs = &inputs;
                move || measure(inputs, country, x)
            })
        });
        runs.map(|r| r.join().unwrap()).to_vec()
    });
    println!("employment rate and multiplier: busy, steady, slump {states:.3?}");
    let [busy, steady, slump] = states[..] else {
        unreachable!()
    };
    assert!(busy[0] > steady[0] && steady[0] > slump[0]);
    assert!(busy[1] < steady[1] && steady[1] < slump[1]);
    assert!(busy[1] > 0.0 && steady[1] < 1.0);
}
