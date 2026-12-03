//! RFC 0373 switch-on tests: each model section can be turned on from a run by a tick-0
//! module-switch edit `section.<name>` (ADR 0417), built from the CI pack (ADR 0418), and moves
//! the economy (ADR 0419: a state-hash change alone does not count, since an on section adds
//! snapshot bytes). A section that has not landed fails at the edit (unknown target) and stays
//! ignored; landing removes the `ignore`, and may replace the market observable with a sharper
//! one where the section does not feed back into the real economy. Needs
//! `CETERIS_PACK` set to the calibrated CI pack (`scripts/pack-ci.sh`); run with `--release`.

use std::path::PathBuf;

use ceteris_calibrate::benchmark;
use ceteris_core::sim::Sim;
use ceteris_econ::edit::apply_edit;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::world::EconWorld;
use ceteris_run::{Edit, EditKind, EditOp, EditSource};

const TICKS: u32 = 24;

fn switch(target: &str) -> Edit {
    Edit {
        tick: 0,
        source: EditSource::Cli,
        god: false,
        kind: EditKind::Switch,
        target: target.to_string(),
        value: 1.0,
        op: EditOp::Set,
        query: None,
    }
}

fn markets_after(world: EconWorld) -> (Vec<f64>, Vec<f64>) {
    let mut sim = Sim::new(world, schedule(), SEED);
    for _ in 0..TICKS {
        sim.step().expect("invariants hold");
    }
    let m = &sim.world().markets;
    (m.price.clone(), m.supply.clone())
}

/// Switches `targets` on in order (a section's prerequisites first) and requires prices or
/// quantities after `TICKS` ticks to differ from the run with every section off.
fn switch_on_moves_the_economy(targets: &[&str]) {
    let Some(pack) = std::env::var_os("CETERIS_PACK").map(PathBuf::from) else {
        eprintln!("skipping: CETERIS_PACK unset (the calibrated CI pack)");
        return;
    };
    let off = markets_after(benchmark::world(&pack, &[], None).unwrap());
    let mut world = benchmark::world(&pack, &[], None).unwrap();
    for t in targets {
        apply_edit(&mut world, &switch(t)).unwrap_or_else(|e| panic!("{t}: {e}"));
    }
    let on = markets_after(world);
    assert_ne!(
        on, off,
        "{targets:?} on leaves prices and quantities unchanged"
    );
}

/// Monetary policy (system 230) sets rates and leaves the real economy as it is, so its behaviour
/// is the rule's response: every country gets a rate, and rates move off r* + pi* with inflation
/// and the employment gap.
#[test]
fn monetary_switches_on() {
    let Some(pack) = std::env::var_os("CETERIS_PACK").map(PathBuf::from) else {
        eprintln!("skipping: CETERIS_PACK unset (the calibrated CI pack)");
        return;
    };
    let mut world = benchmark::world(&pack, &[], None).unwrap();
    let nc = world.inputs().n_countries();
    apply_edit(&mut world, &switch("section.monetary")).unwrap();
    let mut sim = Sim::new(world, schedule(), SEED);
    for _ in 0..TICKS {
        sim.step().expect("invariants hold");
    }
    let m = sim
        .world()
        .monetary
        .as_ref()
        .expect("section.monetary is on");
    assert_eq!(m.rates.len(), nc);
    assert!(m.rates.iter().all(|r| r.is_finite() && *r >= 0.0));
    assert!(
        m.rates.iter().any(|&r| r != 0.04),
        "every rate still at r* + pi*"
    );
}

macro_rules! section_test {
    ($name:ident, $issue:literal, [$($t:literal),+]) => {
        #[test]
        #[ignore = concat!("RFC 0373: unknown switch target at main; remove when the section lands (", $issue, ")")]
        fn $name() {
            switch_on_moves_the_economy(&[$($t),+]);
        }
    };
}

section_test!(wage_grid_switches_on, "#733", ["section.wage_grid"]);
section_test!(fx_switches_on, "#734", ["section.currencies", "section.fx"]);
section_test!(capital_switches_on, "#534", ["section.capital"]);
section_test!(population_switches_on, "#729", ["section.population"]);
section_test!(
    migration_switches_on,
    "#730",
    ["section.population", "section.migration"]
);
section_test!(
    disease_switches_on,
    "#731",
    ["section.population", "section.disease"]
);
section_test!(
    settlement_switches_on,
    "#732",
    [
        "section.population",
        "section.migration",
        "section.settlement"
    ]
);
section_test!(fiscal_switches_on, "#629", ["section.fiscal"]);
section_test!(energy_policy_switches_on, "#629", ["section.energy_policy"]);
section_test!(state_cells_switches_on, "#629", ["section.state_cells"]);
