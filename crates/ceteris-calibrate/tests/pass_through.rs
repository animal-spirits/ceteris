//! How much of a move in the dollar reaches import prices on the CI pack, by the currency that the goods are priced in
//! (DESIGN 8.8 and 15.7; RFC 0625), report-only.
//!
//! Needs `CETERIS_PACK` set to a calibrated pack; skips without it. Run with `--release --ignored --nocapture`.

#[path = "common/data.rs"]
mod data;

use std::collections::BTreeMap;
use std::sync::Arc;

use ceteris_calibrate::policy_shock::SECTIONS;
use ceteris_core::sim::Sim;
use ceteris_econ::sections::switch;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::world::EconWorld;
use ceteris_econ::{EconInputs, EconParams};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;

/// Months before the dollar rises.
const BEFORE: u32 = 24;
/// The rise of every other currency against the dollar, a log difference.
const MOVE: f64 = -0.1;

/// Units and numeraire value that crossed the border this month, per (exporter, importer, good).
fn trade(w: &EconWorld) -> BTreeMap<[usize; 3], [f64; 2]> {
    let mut sum = BTreeMap::new();
    let gate = &w.inputs().network.gateway_country;
    for (g, r) in w.scratch.sourced.iter().enumerate() {
        let crossings = &w.kernel().good(g).crossings;
        for (a, &from) in gate.iter().enumerate() {
            for j in crossings.row(a) {
                let to = usize::from(crossings.country()[j]);
                let cell = sum.entry([usize::from(from), to, g]).or_insert([0.0; 2]);
                cell[0] += r.crossing_units[j];
                cell[1] += r.crossing_value[j];
            }
        }
    }
    sum
}

/// Each country's rate, a log.
fn rates(w: &EconWorld) -> Vec<f64> {
    let cur = w.currencies.as_ref().unwrap();
    cur.of_country
        .iter()
        .map(|&k| libm::log(cur.e[k as usize]))
        .collect()
}

/// Months after the rise that are printed.
const MONTHS: [u32; 6] = [1, 3, 6, 12, 18, 24];

/// Per month of [`MONTHS`], how much of the dollar's rise reaches the prices of what the United States buys in dollars and in
/// euros, and of what the euro area buys from the United States, each price in the buyer's currency and weighted by the value
/// without the rise. Without posted prices every good counts as priced in its exporter's currency.
fn pass_through(inputs: &EconInputs, posted: bool) -> Vec<[f64; 3]> {
    let mut w = EconWorld::new(
        Arc::new(inputs.clone()),
        EconParams::default(),
        inputs.trade_params(),
    );
    let layer = ["section.export_prices"];
    for s in SECTIONS.iter().chain(layer.iter().filter(|_| posted)) {
        switch(&mut w, s, 1.0).unwrap();
    }
    let mut sim = Sim::new(w, schedule(), SEED);
    sim.run_until(BEFORE).unwrap_or_else(|v| panic!("{v}"));
    let calm = sim.world().clone();
    let area = calm.currencies.as_ref().unwrap().of_country.clone();
    let invoice = (calm.export_prices.as_ref()).map_or_else(|| area.clone(), |x| x.invoice.clone());
    let mut dear = calm.clone();
    let cur = dear.currencies.as_mut().unwrap();
    let dollar = cur.numeraire;
    let mut output = vec![0.0; cur.e.len()];
    for (gdp, &k) in inputs
        .base_gdp()
        .iter()
        .zip(&area)
        .filter(|(_, k)| **k != dollar)
    {
        output[k as usize] += gdp;
    }
    let euro = (0..output.len()).max_by(|&a, &b| output[a].total_cmp(&output[b]));
    let euro = euro.unwrap() as u32;
    for k in (0..cur.e.len()).filter(|&k| k != dollar as usize) {
        cur.e[k] *= libm::exp(MOVE);
        cur.m[k] *= libm::exp(MOVE);
    }
    let [mut a, mut b] = [calm, dear].map(|w| Sim::new(w, schedule(), SEED));
    let mut out = Vec::new();
    for month in MONTHS {
        a.run_until(month).unwrap_or_else(|v| panic!("{v}"));
        b.run_until(month).unwrap_or_else(|v| panic!("{v}"));
        let (ta, tb) = (trade(a.world()), trade(b.world()));
        let (ra, rb) = (rates(a.world()), rates(b.world()));
        let moved = |c: usize| rb[c] - ra[c];
        let mut sum = [[0.0; 2]; 3];
        for (key, &[units, value]) in &ta {
            let [x, m, _] = *key;
            let group = match (area[x], area[m]) {
                (x, m) if x == m => continue,
                (_, m) if m == dollar => usize::from(invoice[x] != dollar),
                (x, m) if x == dollar && m == euro => 2,
                _ => continue,
            };
            let [units_b, value_b] = tb.get(key).copied().unwrap_or_default();
            if units > 0.0 && units_b > 0.0 {
                let price = libm::log(value_b / units_b / (value / units)) - moved(m);
                sum[group][0] += value * price;
                sum[group][1] += value * (moved(x) - moved(m));
            }
        }
        out.push(sum.map(|[price, rate]| price / rate));
    }
    out
}

/// Prints the shares beside those of Gopinath (2015) for the United States: 0.3% in the quarter and 20% after two years for
/// goods priced in dollars, close to all for the rest.
#[test]
#[ignore = "report-only: needs CETERIS_PACK"]
fn how_much_of_a_dearer_dollar_reaches_import_prices() {
    let Some(dir) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    for posted in [false, true] {
        println!(
            "posted prices {posted}: into the United States priced in dollars, in other currencies; from it to the euro area"
        );
        // without posted prices nothing from abroad is priced in dollars
        for (month, [dollars, others, back]) in MONTHS.iter().zip(pass_through(&inputs, posted)) {
            println!("month {month:2}: {dollars:.2} {others:.2} {back:.2}");
        }
    }
}
