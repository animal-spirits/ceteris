#![allow(clippy::disallowed_methods)] // tests are not hashed
//! A calibration solved under the approved storage values (`TradeParams::with_storage`, the
//! storage-on half of the RFC 0286 screen): its static digest records them, so the calibrated
//! inputs run with storage on, and only under those values.

use std::path::Path;
use std::sync::Arc;

use ceteris_calibrate::{steady, write};
use ceteris_core::sim::Sim;
use ceteris_econ::fixture::small_world;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::CalibrationFiles;
use ceteris_econ_io::export::write_inputs;
use ceteris_reference::io;
use ceteris_trade::{Kernel, TradeParams};

/// The fixture exported under `trade` and calibrated, its tables written into `dir`.
fn calibrate_under(trade: &TradeParams, dir: &Path) {
    let export = tempfile::tempdir().unwrap();
    let inputs = small_world();
    let kernel = Kernel::build(&inputs.network, &inputs.weight, &inputs.wedges, trade);
    write_inputs(
        export.path(),
        &inputs,
        &kernel,
        &EconParams::default(),
        trade,
    )
    .unwrap();
    let inp = io::load(export.path()).unwrap();
    let s = steady::calibrate(&inp, &inp.u_star.clone(), &mut |_: &str| {}).unwrap();
    let provinces: Vec<usize> = (0..inp.n_provinces()).collect();
    write::write(dir, &inp, &s, &provinces).unwrap();
}

#[test]
fn storage_calibration_runs_with_storage_on() {
    let dir = tempfile::tempdir().unwrap();
    let on = TradeParams::default().with_storage();
    calibrate_under(&on, dir.path());
    let mut inputs = small_world();
    inputs.calibrate(dir.path()).unwrap();
    assert!(inputs.storage);
    let trade = inputs.trade_params();
    assert!((0..trade.goods.n()).any(|g| trade.stores(g)));
    assert_eq!(trade.speculation, on.speculation);
    assert_eq!(trade.storage_loss, on.storage_loss);
    let inputs = Arc::new(inputs);
    let mut sim = Sim::new(
        EconWorld::new(inputs.clone(), EconParams::default(), trade),
        schedule(),
        SEED,
    );
    sim.run_until(24).unwrap();
    // the storage-off parameters are not the ones the steady state was solved at
    let off = TradeParams {
        goods: inputs.goods.clone(),
        border_nu: inputs.border_nu.clone().unwrap(),
        ..TradeParams::default()
    };
    let refused =
        std::panic::catch_unwind(|| EconWorld::new(inputs.clone(), EconParams::default(), off));
    assert!(refused.is_err());
}

#[test]
fn default_calibration_runs_with_storage_off() {
    let mut inputs: EconInputs = small_world();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture");
    inputs.calibrate(&fixture.join("calibration")).unwrap();
    assert!(!inputs.storage);
    let trade = inputs.trade_params();
    assert!((0..trade.goods.n()).all(|g| !trade.stores(g)));
}

/// A calibration solved at the fitted good-2 theta (#667) runs at it, with and without storage;
/// the default one keeps the fixture's.
#[test]
fn fitted_calibration_runs_at_fitted_theta() {
    use ceteris_trade::params::{GOOD2_THETA, GOOD2_THETA_FITTED};
    for storage in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let base = TradeParams::fitted();
        let on = if storage {
            base.with_storage()
        } else {
            TradeParams::fitted()
        };
        calibrate_under(&on, dir.path());
        let mut inputs = small_world();
        inputs.calibrate(dir.path()).unwrap();
        assert!(inputs.fitted);
        assert_eq!(inputs.storage, storage);
        let trade = inputs.trade_params();
        assert_eq!(trade.theta[2], GOOD2_THETA_FITTED);
        let inputs = Arc::new(inputs);
        let mut sim = Sim::new(
            EconWorld::new(inputs.clone(), EconParams::default(), trade),
            schedule(),
            SEED,
        );
        sim.run_until(12).unwrap();
        // the default theta is not the one the steady state was solved at
        let off = TradeParams {
            goods: inputs.goods.clone(),
            border_nu: inputs.border_nu.clone().unwrap(),
            ..if storage {
                TradeParams::default().with_storage()
            } else {
                TradeParams::default()
            }
        };
        let refused =
            std::panic::catch_unwind(|| EconWorld::new(inputs.clone(), EconParams::default(), off));
        assert!(refused.is_err());
    }
    let mut inputs: EconInputs = small_world();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture");
    inputs.calibrate(&fixture.join("calibration")).unwrap();
    assert!(!inputs.fitted);
    assert_eq!(inputs.trade_params().theta[2], GOOD2_THETA);
}

/// A calibration solved under the storage switch (RFC 0419 D7): the export carries P189 and
/// P190, the block limits are the switch's, and the calibrated inputs run under the switch only;
/// a calibration without it refuses the switch.
#[test]
fn re_storage_calibration_runs_with_the_switch_on() {
    use ceteris_econ::edit::EditError;
    use ceteris_econ::sections::{self, RE_STORAGE};
    use ceteris_trade::ReStorage;

    let sigma = |inputs: &mut EconInputs| {
        inputs.supply_shock_sigma = Some(vec![0.0727; inputs.n_goods()]);
    };
    let mut base = small_world();
    sigma(&mut base);
    let storage = TradeParams::default().with_storage();
    let re = TradeParams {
        re_storage: Some(base.re_storage_params()),
        ..storage.clone()
    };
    assert_eq!(
        re.re_storage.as_ref().unwrap().normal_gain,
        ReStorage::NORMAL_GAIN
    );
    let calibrated = |trade: &TradeParams| {
        let dir = tempfile::tempdir().unwrap();
        calibrate_under(trade, dir.path());
        let mut inputs = small_world();
        sigma(&mut inputs);
        inputs.calibrate(dir.path()).unwrap();
        inputs
    };
    let (on, off) = (calibrated(&re), calibrated(&storage));
    assert!(on.re_storage && on.storage);
    assert!(!off.re_storage && off.storage);
    assert_eq!(on.trade_params(), re);
    // the block limits are computed under the switch: the stored markets' loops differ
    let limit = |i: &EconInputs| i.market_elasticity.as_ref().unwrap().limit.clone();
    assert_ne!(limit(&on), limit(&off));

    let on = Arc::new(on);
    let mut sim = Sim::new(
        EconWorld::new(on.clone(), EconParams::default(), on.trade_params()),
        schedule(),
        SEED,
    );
    sections::switch(sim.world_mut(), "section.re_storage", 1.0).unwrap();
    assert!(sim.world().markets.re.is_some());
    sim.run_until(24).unwrap();
    // the reverse: inputs calibrated under the switch refuse a world without it
    let without = TradeParams {
        re_storage: None,
        ..on.trade_params()
    };
    let refused =
        std::panic::catch_unwind(|| EconWorld::new(on.clone(), EconParams::default(), without));
    assert!(refused.is_err());

    let off = Arc::new(off);
    let mut w = EconWorld::new(off.clone(), EconParams::default(), off.trade_params());
    assert_eq!(
        sections::switch(&mut w, &format!("section.{RE_STORAGE}"), 1.0),
        Err(EditError::NotCalibratedUnder("section.re_storage".into()))
    );
    sections::switch(&mut w, "section.re_storage", 0.0).unwrap();
    assert!(w.trade().re_storage.is_none());
}

/// The CI pack's `econ_supply_shocks` (#960, ADR 0536) gives every stored good its P189, which an
/// export under the switch carries to the calibration with P190 (RFC 0419 D7); an export without
/// the switch carries neither.
#[test]
fn ci_pack_export_carries_the_switch() {
    use ceteris_calibrate::{StorageMode, export_pack};
    use ceteris_geo::graph::PathChoice;

    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pack-ci");
    let export = |mode| {
        let dir = tempfile::tempdir().unwrap();
        export_pack(&pack, dir.path(), mode, PathChoice::Freight).unwrap();
        io::load(dir.path()).unwrap()
    };
    let (sigma, normal_gain) = export(StorageMode::Re).storage.re.unwrap();
    assert_eq!(normal_gain, ceteris_trade::ReStorage::NORMAL_GAIN);
    let stored = TradeParams::fitted().with_storage();
    for (g, s) in sigma.iter().enumerate() {
        if stored.stores(g) {
            assert!(*s > 0.0 && s.is_finite(), "good {g}: sigma {s}");
        }
    }
    assert!(export(StorageMode::On).storage.re.is_none());
}
