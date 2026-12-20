//! ADRs 0307, 0308: sector labour shares and dividends by wealth. The GE reference reads the
//! labour share of every enterprise and the dividend share of every pop the simulator exports,
//! and the calibrated steady state of a fixture with both is the run's.

use std::sync::{Arc, OnceLock};

use ceteris_calibrate::{steady, write};
use ceteris_core::rows::Rows;
use ceteris_core::sim::Sim;
use ceteris_econ::block as measure;
use ceteris_econ::fixture::small_world;
use ceteris_econ::world::{block_terms, good_gain_caps, nominal_gain};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::CalibrationFiles;
use ceteris_econ_io::export::write_inputs;
use ceteris_reference::io::{self, Inputs};
use ceteris_trade::{Kernel, PriceAnchor, TradeParams};
use tempfile::TempDir;

/// The fixture with a labour share per good and WID-like wealth shares in every country.
fn factored() -> &'static EconInputs {
    static INPUTS: OnceLock<EconInputs> = OnceLock::new();
    INPUTS.get_or_init(|| {
        let mut inputs = small_world();
        let (nc, ng) = (inputs.n_countries(), inputs.n_goods());
        inputs.countries.s_l_good = Rows::from_flat(
            (0..nc * ng)
                .map(|x| 0.25 + 0.5 * ((x * 7) % ng) as f64 / ng as f64)
                .collect(),
            ng,
        );
        inputs.countries.wealth = Rows::from_flat(
            (0..nc)
                .flat_map(|c| [0.04 + 0.01 * c as f64, 0.36, 0.6 - 0.01 * c as f64])
                .collect(),
            3,
        );
        let params = EconParams::default();
        inputs.set_base_point(&params.edu_eff);
        inputs.set_dividend_shares(&params);
        inputs.validate();
        inputs
    })
}

fn exported() -> &'static Inputs {
    static INPUTS: OnceLock<Inputs> = OnceLock::new();
    INPUTS.get_or_init(|| {
        let dir = TempDir::new().unwrap();
        let (params, trade) = (EconParams::default(), TradeParams::default());
        let inputs = factored();
        let kernel = Kernel::build(&inputs.network, &inputs.weight, &inputs.wedges, &trade);
        write_inputs(dir.path(), inputs, &kernel, &params, &trade).unwrap();
        io::load(dir.path()).unwrap()
    })
}

/// The factor-shares world calibrated from its export.
fn calibrated() -> &'static EconInputs {
    static INPUTS: OnceLock<EconInputs> = OnceLock::new();
    INPUTS.get_or_init(|| {
        let inp = exported();
        let s = steady::calibrate(inp, &inp.u_star.clone(), &mut |_: &str| {}).unwrap();
        let dir = TempDir::new().unwrap();
        let provinces: Vec<usize> = (0..inp.n_provinces()).collect();
        write::write(dir.path(), inp, &s, &provinces).unwrap();
        let mut econ = factored().clone();
        econ.calibrate(dir.path()).unwrap();
        econ
    })
}

fn rel(got: f64, want: f64) -> f64 {
    (got / want - 1.0).abs()
}

#[test]
fn reference_reads_the_factor_shares() {
    let (econ, inp) = (factored(), exported());
    let s_l = inp.ent_s_l();
    for (e, &s) in s_l.iter().enumerate() {
        assert_eq!(s, econ.ent_s_l(e), "enterprise {e}");
    }
    assert_eq!(inp.pop_dividend, econ.pops.dividend);
    let params = EconParams::default();
    let (want, got) = (
        ceteris_econ::world::pop_base_income(econ, &params),
        inp.pop_base_income(),
    );
    for k in 0..want.len() {
        assert!(
            rel(got[k], want[k]) <= 1e-14,
            "pop {k}: {} vs {}",
            got[k],
            want[k]
        );
    }
}

/// From the calibration tables, 120 ticks with every friction on keep every active price and
/// wage at its calibrated value to 1e-9.
#[test]
fn calibrated_factor_shares_world_is_stationary() {
    let econ = calibrated().clone();
    let trade = econ.trade_params();
    let mut sim = Sim::new(
        EconWorld::new(Arc::new(econ), EconParams::default(), trade),
        ceteris_econ::systems::schedule(),
        ceteris_econ::systems::SEED,
    );
    let (start_price, start_wage) = (sim.world().markets.price.clone(), sim.world().wage.clone());
    sim.run_until(120).unwrap_or_else(|v| panic!("{v}"));
    let w = sim.world();
    let mut worst: f64 = 0.0;
    for c in (0..start_price.len()).filter(|&c| w.markets.active[c]) {
        worst = worst.max(rel(w.markets.price[c], start_price[c]));
    }
    for (i, &wage) in w.wage.iter().enumerate() {
        worst = worst.max(rel(wage, start_wage[i]));
    }
    println!("largest relative move of a price or wage over 120 ticks: {worst:e}");
    assert!(worst <= 1e-9, "{worst}");
}

/// #1052, #1561: in this world three of the money-anchored rule's four blocks leave the region
/// at P177 (radius 1.016 at the rule's own gains), which no cap from above on a_o alone mends.
/// The anchored map's scale multiplies the whole step (ADR 0840), so the joint scan at P177
/// stores finite limits of a_o and kappa_b in the blocks that need them, each run gain of a good
/// sits at or below its cap and some strictly below, and kappa_m as run is capped further; the
/// nominal limits then check every block at the run's gains. At kappa_m 0 there is no gain to
/// cap, and every limit of kappa_m is infinite (#1181).
#[test]
fn the_anchored_rule_caps_kappa_m_where_its_blocks_need_it() {
    let econ = calibrated();
    let m = econ.market_elasticity.as_ref().unwrap();
    let maps = &m.blocks.as_ref().unwrap().maps;
    let a = PriceAnchor::default();
    let trade = TradeParams {
        anchor: Some(a),
        ..econ.trade_params()
    };
    for params in [EconParams::default(), EconParams::frictionless()] {
        let run = nominal_gain(econ, &params, &trade, None);
        assert!(run > 0.0 && run < 0.5 * a.kappa_m, "kappa_m as run {run}");
        let terms = block_terms(econ, m, &params, &trade, None);
        let good_gain: Vec<f64> = good_gain_caps(econ, &params, &trade, None)
            .into_iter()
            .map(|cap| a.kappa_b.min(cap))
            .collect();
        let joint =
            measure::anchored_limits(maps, &terms, &params, &trade, &a, &good_gain).unwrap();
        assert!(joint.own.iter().any(|l| l.is_finite()));
        assert!(joint.good.iter().any(|l| l.is_finite()));
        let run_good = measure::run_good_gains(&good_gain, &joint.good, trade.gain_share);
        assert!(run_good.iter().zip(&good_gain).all(|(r, c)| r <= c));
        assert!(run_good.iter().zip(&good_gain).any(|(r, c)| r < c));
        let limits =
            measure::nominal_limits(maps, &terms, &params, &trade, &a, &run_good, &joint.own);
        assert!(limits.unwrap().iter().any(|l| l.is_finite()));
        let off = PriceAnchor { kappa_m: 0.0, ..a };
        let none =
            measure::nominal_limits(maps, &terms, &params, &trade, &off, &run_good, &joint.own);
        assert!(none.unwrap().iter().all(|l| l.is_infinite()));
    }
}
