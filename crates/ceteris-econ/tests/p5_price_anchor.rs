//! P5 Branch E1: the money-anchored price rule (ADR 0338, trade SPEC Money-anchored rule).
#[path = "common/x10_ensemble.rs"]
mod x10_ensemble;

use std::path::Path;
use std::sync::Arc;

use ceteris_core::sim::Sim;
use ceteris_econ::equilibrium::Equilibrium;
use ceteris_econ::fixture::small_world;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::{EconParams, EconWorld};
use ceteris_econ_io::CalibrationFiles;
use ceteris_econ_io::EquilibriumFile;
use ceteris_trade::{PriceAnchor, TradeParams};

fn settled(params: EconParams) -> EconWorld {
    settled_with(params, PriceAnchor::default())
}

fn settled_with(params: EconParams, anchor: PriceAnchor) -> EconWorld {
    let trade = TradeParams {
        anchor: Some(anchor),
        ..TradeParams::default()
    };
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture/reference");
    let mut w = EconWorld::new(Arc::new(small_world()), params, trade);
    w.settle(&Equilibrium::read(&dir).unwrap());
    w
}

#[test]
fn anchor_is_off_by_default() {
    assert!(TradeParams::default().anchor.is_none());
}

#[test]
fn fixture_steady_state_unchanged() {
    for params in [EconParams::frictionless(), EconParams::default()] {
        let mut sim = Sim::new(settled(params), schedule(), SEED);
        let i0 = sim.world().world_price_index();
        sim.run_until(120).unwrap();
        let drift = libm::log(sim.world().world_price_index() / i0).abs();
        assert!(
            drift < 1e-6,
            "index drifted {drift:e} from the settled state"
        );
    }
}

#[test]
fn nominal_shock_returns_within_30_ticks() {
    let mut w = settled(EconParams::frictionless());
    let (i0, m0) = (w.world_price_index(), w.money_issued());
    w.anchor_base = Some((i0, m0));
    let acc = w.layout().accounts.clone();
    for &k in &acc.pop {
        let b = w.ledger.money(k);
        if b > 0 {
            w.ledger.transfer(
                ceteris_econ::world::MINT,
                acc.mint,
                k,
                (b as f64 * 0.05) as i64,
            );
        }
    }
    let target = i0 * w.money_issued() / m0;
    let mut sim = Sim::new(w, schedule(), SEED);
    sim.run_until(30).unwrap();
    let off = libm::log(sim.world().world_price_index() / target).abs();
    assert!(
        off < 0.01,
        "index {off:.4} log points from the new level at tick 30"
    );
}

/// ADR 0340: with the Q-floor gap one origin at Q near 0 set the good and world means and every
/// price stepped at -c_max, the index reaching 1e-4 by tick 100. Output still collapses at x10
/// (task E3, ADR 0341); this checks only the nominal level.
#[test]
fn x10_border_shock_keeps_the_index_off_the_bound() {
    let mut w = settled(EconParams::frictionless());
    let i0 = w.world_price_index();
    let mut wedges = ceteris_trade::network::Wedges::none(w.inputs().n_countries());
    wedges.ntb = vec![10.0; wedges.tariff.len()];
    w.set_wedges(wedges);
    let mut sim = Sim::new(w, schedule(), SEED);
    for t in 1..=200 {
        sim.run_until(t).unwrap();
        let off = libm::log(sim.world().world_price_index() / i0).abs();
        assert!(off < 0.25, "index {off:.3} log points off I0 at tick {t}");
    }
}

const E3: PriceAnchor = PriceAnchor {
    kappa_r_traded: 0.25,
    kappa_r_local: 0.05,
    kappa_b: 0.3,
    kappa_m: 0.2,
    e3: true,
};

#[test]
fn e3_is_off_by_default() {
    assert!(!PriceAnchor::default().e3);
}

#[test]
fn e3_steady_state_unchanged() {
    let mut sim = Sim::new(
        settled_with(EconParams::frictionless(), E3),
        schedule(),
        SEED,
    );
    let i0 = sim.world().world_price_index();
    sim.run_until(120).unwrap();
    let drift = libm::log(sim.world().world_price_index() / i0).abs();
    assert!(drift < 1e-6, "index drifted {drift:e}");
}

#[test]
fn e3_nominal_shock_returns_within_30_ticks() {
    let mut w = settled_with(EconParams::frictionless(), E3);
    let (i0, m0) = (w.world_price_index(), w.money_issued());
    w.anchor_base = Some((i0, m0));
    let acc = w.layout().accounts.clone();
    for &k in &acc.pop {
        let b = w.ledger.money(k);
        if b > 0 {
            w.ledger.transfer(
                ceteris_econ::world::MINT,
                acc.mint,
                k,
                (b as f64 * 0.05) as i64,
            );
        }
    }
    let target = i0 * w.money_issued() / m0;
    let mut sim = Sim::new(w, schedule(), SEED);
    sim.run_until(30).unwrap();
    let off = libm::log(sim.world().world_price_index() / target).abs();
    assert!(off < 0.01, "index {off:.4} log points off the new level");
}

fn e3_world() -> EconWorld {
    settled_with(EconParams::frictionless(), E3)
}

/// ADR 0571 (RFC 0430, withdrawing ADR 0344's credit line): under E3 an enterprise far past its
/// loss cap orders the same traded inputs as one with cash; its stocks are emptied first so the
/// orders are a full input cover.
#[test]
fn e3_input_orders_are_not_limited_by_cash() {
    let orders = |debt: bool| {
        let mut w = e3_world();
        let (ent, pop) = (
            w.layout().accounts.enterprise[0],
            w.layout().accounts.pop[0],
        );
        for k in 0..w.inputs().goods.traded {
            let held = w.ledger.goods(ent, k);
            w.ledger.ship(ent, pop, k, held);
        }
        if debt {
            let owed = w.ledger.money(ent) + 10 * w.layout().ent_loss_cap[0];
            w.ledger
                .transfer(ceteris_econ::world::TRANSFER, ent, pop, owed);
        }
        ceteris_econ::systems::demand(&mut w);
        let ng = w.inputs().n_goods();
        (w.scratch.ent_order[..ng].to_vec(), w.inputs().goods.traded)
    };
    let ((cash, nt), (debt, _)) = (orders(false), orders(true));
    assert!(cash[..nt].iter().any(|&o| o > 1.0), "{cash:?}");
    assert_eq!(debt, cash);
}

/// RFC 0378 D3: the E3-alone ensemble's counts of members meeting C1 (RFC 0342 go number) and C2
/// (ADR 0228 gate numbers), in bands fixed before the first run; C1's band re-fixed by the same
/// rule under one price clip (RFC 0420, 0 of 32; it was 3 to 24), both re-fixed by the same rule
/// under the same-tick local chain cap (RFC 0423, 32 of 32 each). A count outside its band means
/// the x10 path changed: record it (`docs/calibration-tolerances.md`); a band moves only by RFC.
#[test]
fn e3_x10_ensemble_record() {
    let members = x10_ensemble::run(x10_ensemble::K, e3_world);
    let c1 = x10_ensemble::count(&members, x10_ensemble::Member::c1);
    let c2 = x10_ensemble::count(&members, x10_ensemble::Member::gate);
    eprintln!("C1 {c1} of 32, C2 {c2} of 32");
    assert!(
        (27..=32).contains(&c1),
        "C1 met by {c1} of 32, band 27 to 32"
    );
    assert!(
        (27..=32).contains(&c2),
        "C2 met by {c2} of 32, band 27 to 32"
    );
}

/// RFC 0378 D2: the RFC 0342 go number holds when every member meets it.
#[test]
#[ignore = "met 32 of 32 under RFC 0423, held by the record test; on demand, CETERIS_X10_K sets K"]
fn e3_x10_go_number_holds_on_the_ensemble() {
    let members = x10_ensemble::run(x10_ensemble::k_from_env(), e3_world);
    let n = x10_ensemble::count(&members, x10_ensemble::Member::c1);
    assert_eq!(n, members.len(), "C1 met by {n} of {}", members.len());
}

/// RFC 0378 D2: the ADR 0228 gate numbers hold for the E3 package alone when every member meets
/// them.
#[test]
#[ignore = "met 32 of 32 under RFC 0423, held by the record test; on demand, CETERIS_X10_K sets K"]
fn e3_x10_gate_numbers_hold_on_the_ensemble() {
    let members = x10_ensemble::run(x10_ensemble::k_from_env(), e3_world);
    let n = x10_ensemble::count(&members, x10_ensemble::Member::gate);
    assert_eq!(n, members.len(), "C2 met by {n} of {}", members.len());
}

/// The chain, the consignments and the flag are state: a restored world replays the run.
#[test]
fn e3_snapshot_replays() {
    let mut w = settled_with(EconParams::frictionless(), E3);
    let mut wedges = ceteris_trade::network::Wedges::none(w.inputs().n_countries());
    wedges.ntb = vec![10.0; wedges.tariff.len()];
    w.set_wedges(wedges);
    let mut sim = Sim::new(w, schedule(), SEED);
    sim.run_until(40).unwrap();
    let h = sim.state_hash();
    sim.seek(14).unwrap();
    sim.run_until(40).unwrap();
    assert_eq!(sim.state_hash(), h);
}

/// Trade SPEC Money-anchored rule: the anchored means are serial sums, so a run under the border
/// shock, where every anchored term moves, is the same bits at one and at eight threads.
#[test]
fn anchored_run_is_identical_at_one_and_eight_threads() {
    let run = |threads: usize| {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| {
            let mut w = settled_with(EconParams::frictionless(), PriceAnchor::default());
            let mut wedges = ceteris_trade::network::Wedges::none(w.inputs().n_countries());
            wedges.ntb = vec![10.0; wedges.tariff.len()];
            w.set_wedges(wedges);
            let mut sim = Sim::new(w, schedule(), SEED);
            sim.run_until(40).unwrap();
            (sim.snapshot_hashes(), sim.state_hash())
        })
    };
    assert_eq!(run(1), run(8));
}

/// ADRs 0562, 0563, 0591: without a calibration neither anchored gain is capped; on the
/// calibrated fixture a_o's cap is the share P03d of the tighter of each market's J2 limit 2 / J
/// and its block's limit gain under the anchored rule, and kappa_b's cap of each good lies between the share P03d of 2 / J at
/// the good's stiffest and loosest markets with steady volume.
#[test]
fn anchored_gain_caps_share_the_stability_limits() {
    use ceteris_econ::world::{anchor_gain_caps, good_gain_caps};
    let (params, trade) = (EconParams::default(), TradeParams::default());
    let mut inp = small_world();
    assert!(
        anchor_gain_caps(&inp, &params, &trade, None)
            .iter()
            .all(|c| c.is_infinite())
    );
    assert!(
        good_gain_caps(&inp, &params, &trade, None)
            .iter()
            .all(|c| c.is_infinite())
    );
    let dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture/calibration");
    inp.calibrate(&dir).unwrap();
    let (m, s) = (
        inp.market_elasticity.as_ref().unwrap(),
        inp.steady.as_ref().unwrap(),
    );
    let share = trade.gain_share;
    let cap = anchor_gain_caps(&inp, &params, &trade, None);
    for (i, &c) in cap.iter().enumerate() {
        let j2 = 2.0 * share / m.j(i, params.eta, &trade, None);
        let block = share * m.anchored_limit[0][i];
        assert_eq!(c, j2.min(block), "cell {i}");
    }
    let ng = inp.n_goods();
    let good = good_gain_caps(&inp, &params, &trade, None);
    for (g, &c) in good.iter().enumerate() {
        let j: Vec<f64> = (g..cap.len())
            .step_by(ng)
            .filter(|&i| s.price[i] * (s.supply[i] + s.demand[i]) > 0.0)
            .map(|i| m.j(i, params.eta, &trade, None))
            .collect();
        if j.is_empty() {
            assert!(c.is_infinite(), "good {g}");
            continue;
        }
        let (lo, hi) = j
            .iter()
            .fold((f64::INFINITY, 0.0_f64), |(a, b), &x| (a.min(x), b.max(x)));
        let tol = 1e-12 * c;
        assert!(
            c >= 2.0 * share / hi - tol && c <= 2.0 * share / lo + tol,
            "good {g}: {c}"
        );
    }
}
