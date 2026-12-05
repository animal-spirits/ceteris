#![allow(clippy::disallowed_methods)] // tests are not hashed
//! The agent model's wage floor, frictionless (RFC 0428 D4, #996) and with frictions on (#997),
//! against the reference's labour closure (ADRs 0566 to 0568): on the P2 fixture with one
//! province's productivity cut to a fifth, the run settles where the reference's root is, that
//! province at its floor with unemployment above u*, within V1's 1%.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ceteris_core::sim::Sim;
use ceteris_econ::fixture::small_world;
use ceteris_econ::{EconParams, EconWorld};
use ceteris_reference::io;
use ceteris_reference::model::{self, Model};
use ceteris_reference::solve::{self, TOL};
use ceteris_trade::TradeParams;

const TICKS: u32 = 1200;
/// V1's 1% (Equilibrium nesting).
const V1_TOL: f64 = 0.01;
const CUT: f64 = 0.2;

fn fixture() -> PathBuf {
    std::env::var_os("CETERIS_FIXTURE_DIR").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture"),
        PathBuf::from,
    )
}

fn rel(got: f64, want: f64) -> f64 {
    (got - want).abs() / want.abs()
}

#[test]
fn frictionless_run_reaches_the_reference_floor() {
    reaches_the_reference_floor(EconParams::frictionless());
}

#[test]
fn frictions_on_run_reaches_the_reference_floor() {
    reaches_the_reference_floor(EconParams::default());
}

fn reaches_the_reference_floor(params: EconParams) {
    let mut inp = io::load(fixture()).unwrap();
    let dropped = Model::new(&inp).unwrap().dropped_market() / inp.n_goods();
    let hit = usize::from(dropped == 0);
    for (e, a) in inp.ent_a.iter_mut().enumerate() {
        if inp.ent_province[e] == hit {
            *a *= CUT;
        }
    }
    let m = Model::new(&inp).unwrap();
    let eq = solve::equilibrium(&m, None, TOL, None).unwrap();
    let s = model::evaluate(&eq.x, &m, &inp.ent_a);

    let mut world = small_world();
    let ent = &mut world.enterprises;
    assert_eq!(ent.a.len(), inp.ent_a.len());
    for e in 0..ent.a.len() {
        assert_eq!(ent.province[e] as usize, inp.ent_province[e]);
        if inp.ent_province[e] == hit {
            ent.a[e] *= CUT;
        }
    }
    let mut sim = Sim::new(
        EconWorld::new(Arc::new(world), params, TradeParams::default()),
        ceteris_econ::systems::schedule(),
        ceteris_econ::systems::SEED,
    );
    sim.run_until(TICKS).unwrap_or_else(|v| panic!("{v}"));
    let w = sim.world();
    let index = w.world_price_index();

    let n_p = inp.n_provinces();
    let mut employed = vec![0.0; n_p];
    for (e, l) in w.employment.iter().enumerate() {
        employed[inp.ent_province[e]] += l;
    }
    let mut report = Vec::new();
    let mut worst: f64 = 0.0;
    for (p, &l) in employed.iter().enumerate() {
        let (dw, dl) = (
            rel(w.wage[p] / index, s.wage[p]),
            rel(l, s.labour_demand[p]),
        );
        worst = worst.max(dw).max(dl);
        let n = m.employed_supply[p];
        report.push(format!(
            "province {p}: wage {dw:.2e}, employment {dl:.2e}, unemployment above u* {:.4} \
             (reference {:.4})",
            (n - l) / n,
            (n - s.labour_demand[p]) / n
        ));
    }
    let report = report.join("\n");
    let above = s.wage[hit].ln() - m.ln_floor[hit] - s.consumer_index[hit].ln();
    assert!(above.abs() <= 1e-9, "reference: {above}\n{report}");
    let n = m.employed_supply[hit];
    assert!(
        (n - employed[hit]) / n > 0.05,
        "the hit province takes unemployment above u*\n{report}"
    );
    assert!(worst < V1_TOL, "{report}");
}
