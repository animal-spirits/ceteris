//! P5a gate item 1 on a calibrated pack (RFC 0453, ADRs 0623 to 0626, #1196): every state's
//! matrices, derived from the ledger and its journal, close across rows and columns every tick
//! and equal the sum of its agents' claims, in the release configuration and with the sections of each P5 gate on.
//!
//! Needs `CETERIS_PACK` set to a calibrated pack; skips without it. `SFC_TICKS` sets the months
//! per run ([`TICKS`] by default). Run with `--release`.

#[path = "common/data.rs"]
mod data;

use std::sync::Arc;
use std::time::Instant;

use ceteris_calibrate::policy_shock::{self, Gate};
use ceteris_core::sim::Sim;
use ceteris_econ::edit::apply_edit;
use ceteris_econ::fixture::united_states_banks;
use ceteris_econ::sfc::{BalanceSheets, CURRENCY, LedgerView};
use ceteris_econ::systems::{self, SEED};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;

const TICKS: u32 = 24;

fn check(label: &str, w: EconWorld, ticks: u32) {
    let t = Instant::now();
    let mut view = LedgerView::new(&w);
    let mut sim = Sim::new(w, systems::schedule(), SEED);
    for tick in 1..=ticks {
        sim.step().unwrap_or_else(|v| panic!("{label}: {v}"));
        let w = sim.world();
        let matrices = view.tick(w).expect("no account opened in the run");
        for (c, m) in matrices.iter().enumerate() {
            assert!(m.closes(), "{label}: state {c}, tick {tick}: {m:?}");
            let claims = BalanceSheets::from_claims(&view.claims(&w.ledger, c));
            assert_eq!(
                claims.positions[CURRENCY], m.after.positions[CURRENCY],
                "{label}: state {c}, tick {tick}"
            );
        }
    }
    eprintln!(
        "{label}: {} states close every tick over {ticks} months ({:.0} s)",
        sim.world().inputs().n_countries(),
        t.elapsed().as_secs_f64()
    );
}

#[test]
fn pack_matrices_close_every_tick() {
    let Some(dir) = data::dir("CETERIS_PACK", "a calibrated pack") else {
        return;
    };
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let mut inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    assert!(inputs.steady.is_some(), "no calibrated steady state");
    if inputs.banks.is_none() {
        // no bank data in the CI pack: every country takes the United States' ratios of 2000
        let banks = vec![Some(united_states_banks()); inputs.n_countries()];
        inputs.banks = Some(Arc::new(banks));
    }
    let trade = inputs.trade_params();
    let inputs = Arc::new(inputs);
    let ticks = std::env::var("SFC_TICKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(TICKS);
    let world = || EconWorld::new(Arc::clone(&inputs), EconParams::default(), trade.clone());
    check("release", world(), ticks);
    // the gate configurations' sections at tick 0, as in the policy-shock baseline
    for (label, gate) in [("P5a sections", Gate::P5a), ("P5b sections", Gate::P5b)] {
        let mut w = world();
        for e in &policy_shock::logs(0, gate, &[]).0 {
            apply_edit(&mut w, e).unwrap();
        }
        check(label, w, ticks);
    }
}
