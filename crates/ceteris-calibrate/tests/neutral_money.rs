//! V1's second half (RFCs 0019 and 0733, #2060): banks that aim for more inflation from some month on, and for good, leave what is
//! made alone once the change has passed.
//!
//! Needs `CETERIS_PACK` set to a calibrated pack; skips without it. About two minutes with `--release`.

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::policy_shock::{self, Gate};
use ceteris_core::sim::Sim;
use ceteris_econ::edit::apply_edit;
use ceteris_econ::monetary::Regime;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;

/// When the banks change their target, in months, and how long the two runs are then compared.
const CHANGE: u32 = 24;
const YEARS: usize = 20;
/// By how much they raise it, a year.
const MORE: f64 = 0.02;

/// The pack in the sections of the P5b gate. Every country has the United States' bank ratios where the pack has none.
fn world() -> Option<(EconWorld, Vec<String>)> {
    let dir = data::dir("CETERIS_PACK", "a calibrated pack")?;
    let codes = benchmark::codes(&dir).unwrap();
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let mut inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    if inputs.banks.is_none() {
        let banks = ceteris_econ::fixture::united_states_banks();
        inputs.banks = Some(Arc::new(vec![Some(banks); inputs.n_countries()]));
    }
    let trade = policy_shock::trade_params(&inputs);
    let mut w = EconWorld::new(Arc::new(inputs), EconParams::default(), trade);
    for e in &policy_shock::logs(0, Gate::P5b, &[]).0 {
        apply_edit(&mut w, e).unwrap();
    }
    Some((w, codes))
}

/// Every bank aims for `by` more, and its rate of the month is that much higher.
fn aim_higher(w: &mut EconWorld, by: f64) {
    let policy = w.monetary.as_mut().unwrap();
    for bank in &mut policy.banks {
        if let Regime::Float(rule) | Regime::HardPeg { fallback: rule, .. } = &mut bank.regime {
            rule.pi_star += by;
        }
    }
    policy.rates.iter_mut().for_each(|r| *r += by);
}

/// What each country makes, at base prices.
fn made(w: &EconWorld) -> Vec<f64> {
    let inp = w.inputs();
    let mut by = vec![0.0; inp.n_countries()];
    for (e, q) in w.output.iter().enumerate() {
        by[inp.country_of(inp.enterprises.province[e] as usize)] += q * inp.enterprises.a_va[e];
    }
    by
}

#[test]
fn a_higher_target_leaves_output_alone() {
    let Some((w, codes)) = world() else {
        return;
    };
    let mut calm = Sim::new(w, schedule(), SEED);
    calm.run_until(CHANGE).unwrap();
    // both runs start anew here, so that their chances are the same
    let start = || Sim::new(calm.world().clone(), schedule(), SEED);
    let (mut same, mut more) = (start(), start());
    aim_higher(more.world_mut(), MORE);
    let usa = codes.iter().position(|c| c == "USA").unwrap();
    let rate = |s: &Sim<EconWorld>| s.world().monetary.as_ref().unwrap().rates[usa];
    for year in 1..=YEARS {
        for _ in 0..12 {
            same.step().unwrap();
            more.step().unwrap();
        }
        let (a, b) = (made(same.world()), made(more.world()));
        let world = b.iter().sum::<f64>() / a.iter().sum::<f64>() - 1.0;
        let (far, code) = (a.iter().zip(&b).zip(&codes))
            .map(|((x, y), code)| (y / x - 1.0, code))
            .max_by(|x, y| x.0.abs().total_cmp(&y.0.abs()))
            .unwrap();
        println!(
            "year {year}: world {world:+.5}, farthest {code} {far:+.4}; United States' rate {:.4} and {:.4}",
            rate(&same),
            rate(&more)
        );
        if year == YEARS {
            assert!(far.abs() < 0.01, "{code}: {far}");
            let gap = rate(&more) - rate(&same);
            assert!((gap - MORE).abs() < 0.005, "{gap}");
        }
    }
}
