#![allow(clippy::disallowed_methods)] // tests are not hashed
//! RFC 0438 (ADRs 0596, 0597): a run measures its blocks' limits at its own parameters from the
//! block map the calibration stores. At the calibration's parameters the run reads the stored
//! limits, which its own measurement reproduces bit for bit; off them its limits are the ones
//! the calibration crate measures at the same parameters, and every block is stable at the run's
//! gains. The CI-pack test needs `CETERIS_PACK` set to the calibrated CI pack
//! (`scripts/pack-ci.sh`); it skips otherwise. Run with `--release`.

#[path = "common/data.rs"]
mod data;

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use ceteris_calibrate::steady::{self, Steady};
use ceteris_calibrate::{block, write};
use ceteris_core::rng::Seed;
use ceteris_econ::block::{self as measure, Limit, Point};
use ceteris_econ::edit::member_params;
use ceteris_econ::fixture::small_world;
use ceteris_econ::world::{block_terms, good_gain_caps, price_gains, run_elasticity};
use ceteris_econ::{EconInputs, EconParams};
use ceteris_econ_io::CalibrationFiles;
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_reference::io::{self, Inputs, Mat};
use ceteris_reference::model::Model;
use ceteris_run::ensemble::{member_edits, register_priors};
use ceteris_trade::{PriceAnchor, TradeParams};

fn fixture() -> PathBuf {
    std::env::var_os("CETERIS_FIXTURE_DIR").map_or_else(
        || Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture"),
        PathBuf::from,
    )
}

/// The calibrated fixture: its reference inputs, its steady state and the econ inputs loaded
/// from the tables it writes.
fn calibrated() -> (Inputs, Steady, EconInputs) {
    let inp = io::load(fixture()).unwrap();
    let s = steady::calibrate(&inp, &inp.u_star.clone(), &mut |_: &str| {}).unwrap();
    let tmp = tempfile::tempdir().unwrap();
    let provinces: Vec<usize> = (0..inp.n_provinces()).collect();
    write::write(tmp.path(), &inp, &s, &provinces).unwrap();
    let mut econ = small_world();
    econ.calibrate(tmp.path()).unwrap();
    (inp, s, econ)
}

/// A (P, G) matrix as the run's province-major vector.
fn flat(m: &Mat) -> Vec<f64> {
    m.data.clone()
}

/// Bits of a vector, so that infinities and signed zeros compare exactly.
fn bits(v: &[f64]) -> Vec<u64> {
    v.iter().map(|x| x.to_bits()).collect()
}

/// `got` equals `want` bit for bit; a failure names how many cells differ and the first.
fn same(got: &[f64], want: &[f64], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: lengths");
    let differ: Vec<usize> = (0..got.len())
        .filter(|&i| got[i].to_bits() != want[i].to_bits())
        .collect();
    if let Some(&i) = differ.first() {
        panic!(
            "{what}: {} of {} cells differ, first cell {i}: {} against {}",
            differ.len(),
            got.len(),
            got[i],
            want[i]
        );
    }
}

/// At the calibration's parameters, in both modes and under both price rules, a run reads the
/// stored limits, and the run's own measurement at those parameters gives them bit for bit: the
/// goldens of calibrated runs do not move.
#[test]
fn at_the_calibration_point_the_run_reads_and_reproduces_the_stored_limits() {
    reproduces_the_stored_limits(&calibrated().2);
}

/// The same on the calibrated CI pack, which runs at the fitted good-2 theta (#667): the
/// money-anchored rule's own gain reads theta (ADR 0575), so the calibration measures the stored
/// limits at the run's theta (#1051).
#[test]
fn at_the_calibration_point_the_run_reproduces_the_stored_limits_on_the_ci_pack() {
    let Some(dir) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let econ = EconInputs::from_pack(&graph, &dir).unwrap();
    assert_eq!(
        econ.trade_params().theta,
        TradeParams::fitted().theta,
        "the CI pack runs at the fitted theta"
    );
    reproduces_the_stored_limits(&econ);
}

fn reproduces_the_stored_limits(econ: &EconInputs) {
    let m = econ.market_elasticity.as_ref().unwrap();
    let maps = &m.blocks.as_ref().expect("the block map").maps;
    assert!(!maps.is_empty());
    let base = econ.trade_params();
    for (mode, params) in [EconParams::default(), EconParams::frictionless()]
        .iter()
        .enumerate()
    {
        for anchor in [None, Some(PriceAnchor::default())] {
            for kappa2 in [0.0, 0.1] {
                let trade = TradeParams {
                    anchor,
                    kappa2,
                    ..base.clone()
                };
                assert!(matches!(
                    run_elasticity(econ, params, &trade, None),
                    Some(Cow::Borrowed(_))
                ));
            }
        }
        let terms = block_terms(econ, m, params, &base, None);
        let price = measure::limits(maps, &terms, params, &base).unwrap();
        same(&price, &m.limit[mode], &format!("price, mode {mode}"));
        let a = PriceAnchor::default();
        let anchored_trade = TradeParams {
            anchor: Some(a),
            ..base.clone()
        };
        let good_gain: Vec<f64> = good_gain_caps(econ, params, &anchored_trade, None)
            .into_iter()
            .map(|cap| a.kappa_b.min(cap))
            .collect();
        // the joint scan at P177, then kappa_m's limit at its caps (ADR 0841)
        let joint = measure::anchored_limits(maps, &terms, params, &base, &a, &good_gain).unwrap();
        same(
            &joint.own,
            &m.anchored_limit[mode],
            &format!("anchored, mode {mode}"),
        );
        same(
            &joint.good,
            &m.good_limit[mode],
            &format!("good, mode {mode}"),
        );
        let good_gain = measure::run_good_gains(&good_gain, &joint.good, base.gain_share);
        let nominal =
            measure::nominal_limits(maps, &terms, params, &base, &a, &good_gain, &joint.own)
                .unwrap();
        same(
            &nominal,
            &m.nominal_limit[mode],
            &format!("nominal, mode {mode}"),
        );
        // the anchored stock limits at kappa_m as run (#1052)
        let a = PriceAnchor {
            kappa_m: measure::nominal_gain(&nominal, base.gain_share, a.kappa_m),
            ..a
        };
        let anchored = joint.own;
        let stock = measure::stock_limits(maps, &terms, params, &base, &price, None);
        same(&stock, &m.stock[0][mode], &format!("stock, mode {mode}"));
        let stock = measure::stock_limits(
            maps,
            &terms,
            params,
            &base,
            &anchored,
            Some((&a, &good_gain)),
        );
        same(
            &stock,
            &m.stock[1][mode],
            &format!("anchored stock, mode {mode}"),
        );
    }
}

/// Off the calibration's parameters the run measures its limits (ADR 0596), and they are the
/// ones the calibration crate measures at the same parameters (`block::limits`); the run's
/// gains are capped at them, and every block is stable at the run's gains.
#[test]
fn off_the_calibration_point_the_run_measures_as_the_calibration_would() {
    let (inp, s, econ) = calibrated();
    let m = Model::physical(&inp).unwrap();
    let src = m.sourcing(&s.price);
    let s_l = inp.ent_s_l();
    let base = econ.trade_params();
    let params = EconParams {
        eta: 0.1,
        kappa_w: 0.3,
        ..EconParams::default()
    };
    let trade = TradeParams {
        kappa1: 0.5,
        ..base.clone()
    };
    let Some(Cow::Owned(run)) = run_elasticity(&econ, &params, &trade, None) else {
        panic!("the run measures its limits off the calibration's parameters");
    };
    let want = flat(&block::limits(&m, &src, &s, &s_l, &params, &trade).unwrap());
    assert_eq!(bits(&run.limit[0]), bits(&want));
    assert!(
        run.limit[0].iter().any(|l| l.is_finite()),
        "some block leaves its margin at these parameters"
    );
    let stored = econ.market_elasticity.as_ref().unwrap();
    assert_ne!(bits(&run.limit[0]), bits(&stored.limit[0]));

    let gains = price_gains(&econ, &params, &trade, None);
    for (i, &k) in gains.iter().enumerate() {
        let j = stored.j(i, params.eta, &trade, None);
        let want = trade.price_gain(j).min(trade.gain_share * run.limit[0][i]);
        assert_eq!(k.to_bits(), want.to_bits(), "cell {i}");
    }
    // every block at the run's gains is within the measurement's tolerance (P157)
    let (n_p, n_g) = (inp.n_provinces(), inp.n_goods());
    for (cells, b) in block::blocks(&m, &src, &s, &s_l, &params, &trade) {
        let gain = cells
            .iter()
            .map(|&j| gains[(j % n_p) * n_g + j / n_p])
            .collect();
        let b = measure::Block { gain, ..b };
        let r = b.spectral_radius(1.0, params.eta);
        assert!(
            r <= 1.0 + measure::TOLERANCE,
            "block of cell {}: radius {r}",
            cells[0]
        );
    }
}

/// Each limit is measured once per parameter set in a process.
#[test]
fn a_limit_is_measured_once_per_point() {
    let (_, _, econ) = calibrated();
    let map = econ
        .market_elasticity
        .as_ref()
        .unwrap()
        .blocks
        .as_ref()
        .unwrap();
    let point = Point::of(
        &EconParams::default(),
        &TradeParams {
            kappa1: 0.7,
            ..TradeParams::default()
        },
    );
    let calls = std::cell::Cell::new(0);
    let measure = |_: &[measure::Map]| {
        calls.set(calls.get() + 1);
        vec![1.0]
    };
    assert_eq!(map.measured(Limit::Price, point, measure), vec![1.0]);
    assert_eq!(map.measured(Limit::Price, point, measure), vec![1.0]);
    assert_eq!(calls.get(), 1);
    let other = Point {
        kappa1: 0.8,
        ..point
    };
    map.measured(Limit::Price, other, measure);
    map.measured(Limit::Anchored, point, measure);
    assert_eq!(calls.get(), 3);
}

/// Limits kept in a folder (#1884) are those that a run without one measures, bit for bit, when it writes them and when it reads
/// them back.
#[test]
fn kept_limits_are_the_measured_ones() {
    use ceteris_econ::world::run_elasticity_kept_in;
    let (_, _, econ) = calibrated();
    let folder = tempfile::tempdir().unwrap();
    let params = EconParams {
        eta: 0.4,
        ..EconParams::default()
    };
    let trade = TradeParams {
        kappa1: 0.7,
        ..TradeParams::default()
    };
    // each run with a map that has measured nothing yet, as a new process has
    let run = |folder: Option<&Path>| {
        let mut econ = econ.clone();
        let m = econ.market_elasticity.as_mut().unwrap();
        let maps = m.blocks.as_ref().unwrap().maps.clone();
        m.blocks = Some(std::sync::Arc::new(measure::BlockMap::new(maps)));
        let m = run_elasticity_kept_in(folder, &econ, &params, &trade, None).unwrap();
        m.unwrap().into_owned()
    };
    let measured = run(None);
    let written = run(Some(folder.path()));
    let files = || std::fs::read_dir(folder.path()).unwrap().count();
    let kept = files();
    let read = run(Some(folder.path()));
    assert!(kept > 0 && files() == kept);
    for (m, what) in [(&written, "written"), (&read, "read back")] {
        let vectors = |m: &ceteris_econ::inputs::MarketElasticity| {
            let all = m
                .limit
                .iter()
                .chain(&m.nominal_limit)
                .chain(&m.anchored_limit);
            all.chain(&m.good_limit)
                .chain(m.stock.iter().flatten())
                .flatten()
                .copied()
                .collect::<Vec<f64>>()
        };
        same(&vectors(m), &vectors(&measured), what);
    }
    assert_ne!(
        bits(&measured.limit[0]),
        bits(&econ.market_elasticity.as_ref().unwrap().limit[0])
    );
}

/// Which parameters leave the calibration's point (ADR 0596): kappa1, P03d, eta and the wage
/// rule's gains, the latter not frictionless, and the anchor's gains for its components only.
#[test]
fn the_calibration_point() {
    let at = |params: &EconParams, trade: &TradeParams, c: Limit| {
        Point::of(params, trade).is_calibrated(c)
    };
    let (d, f, t) = (
        EconParams::default(),
        EconParams::frictionless(),
        TradeParams::default(),
    );
    for c in [
        Limit::Price,
        Limit::Anchored,
        Limit::Stock(false),
        Limit::Stock(true),
    ] {
        assert!(at(&d, &t, c) || matches!(c, Limit::Anchored | Limit::Stock(true)));
        let anchored = TradeParams {
            anchor: Some(PriceAnchor::default()),
            ..t.clone()
        };
        assert!(at(&d, &anchored, c));
        assert!(at(&f, &anchored, c));
        assert!(!at(
            &EconParams {
                eta: 0.2,
                ..d.clone()
            },
            &anchored,
            c
        ));
        assert!(!at(
            &EconParams {
                kappa_w: 0.2,
                ..d.clone()
            },
            &anchored,
            c
        ));
        assert!(!at(
            &EconParams {
                delta_w: 0.2,
                ..d.clone()
            },
            &anchored,
            c
        ));
        // frictionless wages clear: the wage rule's gains do not reach the map
        assert!(at(
            &EconParams {
                kappa_w: 0.2,
                ..f.clone()
            },
            &anchored,
            c
        ));
        let kappa1 = TradeParams {
            kappa1: 0.06,
            ..anchored.clone()
        };
        assert!(!at(&d, &kappa1, c));
        let share = TradeParams {
            gain_share: 0.4,
            ..anchored.clone()
        };
        assert!(!at(&d, &share, c));
        let gains = TradeParams {
            anchor: Some(PriceAnchor {
                kappa_b: 0.2,
                ..PriceAnchor::default()
            }),
            ..t.clone()
        };
        assert_eq!(
            at(&d, &gains, c),
            matches!(c, Limit::Price | Limit::Stock(false))
        );
    }
}

/// RFC 0438's case (#1039): C4 member 3 on the calibrated CI pack, whose draws (kappa1, eta)
/// put two blocks outside their margin at the default limits, has every block within the
/// measurement's tolerance (P157) at its run's gains.
#[test]
fn member_3_blocks_are_stable_at_its_draws_on_the_ci_pack() {
    let Some(dir) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let econ = EconInputs::from_pack(&graph, &dir).unwrap();
    let base = (EconParams::default(), econ.trade_params());
    let edits = member_edits(Seed(3), &register_priors());
    let (params, trade) = member_params(&base, &edits).unwrap();
    let stored = econ.market_elasticity.as_ref().unwrap();
    let Some(run) = run_elasticity(&econ, &params, &trade, None) else {
        panic!("a calibrated pack");
    };
    let capped = run.limit[0]
        .iter()
        .zip(&stored.limit[0])
        .filter(|(r, s)| r.to_bits() != s.to_bits())
        .count();
    eprintln!(
        "member 3: kappa1 {} m {} eta {} kappa_w {}; {capped} cells' limits move",
        trade.kappa1, trade.gain_share, params.eta, params.kappa_w
    );
    assert!(
        capped > 0,
        "member 3's blocks leave their margin at its draws (#1039)"
    );
    let gains = price_gains(&econ, &params, &trade, None);
    let maps = &stored.blocks.as_ref().unwrap().maps;
    let terms = block_terms(&econ, stored, &params, &trade, None);
    let (n_p, n_g) = (econ.n_provinces(), econ.n_goods());
    for map in maps {
        let b = map.at(&terms, &params, &trade);
        let gain = map
            .cells
            .iter()
            .map(|&j| gains[(j % n_p) * n_g + j / n_p])
            .collect();
        let r = measure::Block { gain, ..b }.spectral_radius(1.0, params.eta);
        assert!(
            r <= 1.0 + measure::TOLERANCE,
            "block of cell {}: radius {r}",
            map.cells[0]
        );
    }
}

/// #1197: parameters under which a block has no stable gain scale are an error a caller can
/// report, from the limits up to the world and an ensemble member, not a panic; the failure is
/// not kept, and a world asked to move there keeps its parameters.
#[test]
fn limits_that_fail_at_a_runs_parameters_are_returned_as_an_error() {
    use std::sync::Arc;

    use ceteris_econ::ensemble::{MemberError, run_member};
    use ceteris_econ::world::{EconWorld, try_run_elasticity};

    let (_, _, econ) = calibrated();
    let trade = econ.trade_params();
    let params = EconParams {
        eta: 2.5,
        ..EconParams::default()
    };
    let err = try_run_elasticity(&econ, &params, &trade, None).unwrap_err();
    assert_eq!(err.block, "price", "{err}");
    assert_eq!(
        try_run_elasticity(&econ, &params, &trade, None).unwrap_err(),
        err,
        "a failed measurement is not kept"
    );
    let econ = Arc::new(econ);
    let failed = EconWorld::try_new(Arc::clone(&econ), params.clone(), trade.clone());
    assert_eq!(failed.err(), Some(err.clone()));

    let mut w = EconWorld::try_new(Arc::clone(&econ), EconParams::default(), trade.clone())
        .expect("the calibration's parameters are stable");
    let before = w.digest();
    assert_eq!(w.try_set_params(params.clone()), Err(err.clone()));
    assert_eq!(w.digest(), before, "the world keeps its parameters");
    let edit = ceteris_run::Edit {
        tick: 0,
        source: ceteris_run::EditSource::Cli,
        god: false,
        kind: ceteris_run::EditKind::Param,
        target: "econ.eta".into(),
        value: params.eta,
        op: ceteris_run::EditOp::Set,
        query: None,
    };
    assert_eq!(
        ceteris_econ::edit::apply_edit(&mut w, &edit),
        Err(ceteris_econ::edit::EditError::Limits {
            target: "econ.eta".into(),
            error: err.clone(),
        })
    );
    assert_eq!(w.digest(), before, "the edit is not applied");

    let base = (params, trade);
    match run_member(&econ, &base, &[], &[], 0, 1, |_| ()) {
        Err(MemberError::Limits(e)) => assert_eq!(e, err),
        other => panic!("the member reports its limits, got {other:?}"),
    }
}
