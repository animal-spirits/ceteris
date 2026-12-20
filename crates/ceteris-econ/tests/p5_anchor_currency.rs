//! The money anchor per currency (RFC 0366; ADR 0404, trade SPEC Money-anchored rule): each
//! currency anchors on its own money stock and local index.

use std::path::Path;
use std::sync::Arc;

use ceteris_core::sim::Sim;
use ceteris_econ::equilibrium::Equilibrium;
use ceteris_econ::fixture::small_world;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::world::MINT;
use ceteris_econ::{EconParams, EconWorld};
use ceteris_econ_io::EquilibriumFile;
use ceteris_trade::{PriceAnchor, TradeParams};

pub const E3: PriceAnchor = PriceAnchor {
    kappa_r_traded: 0.25,
    kappa_r_local: 0.05,
    kappa_b: 0.3,
    kappa_m: 0.2,
    e3: true,
};

fn settled(of_country: Option<Vec<u32>>) -> EconWorld {
    let trade = TradeParams {
        anchor: Some(E3),
        ..TradeParams::default()
    };
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture/reference");
    let mut w = EconWorld::new(Arc::new(small_world()), EconParams::frictionless(), trade);
    w.settle(&Equilibrium::read(&dir).unwrap());
    match of_country {
        Some(c) => w.with_currencies(c),
        None => w,
    }
}

/// With one currency for every country the layer changes nothing real.
#[test]
fn one_currency_anchors_as_without_the_layer() {
    let run = |w: EconWorld| {
        let mut s = Sim::new(w, schedule(), SEED);
        s.run_until(40).unwrap();
        s
    };
    let (off, on) = (run(settled(None)), run(settled(Some(vec![0; 4]))));
    let (a, b) = (off.world(), on.world());
    assert_eq!(a.output, b.output);
    assert_eq!(a.price_index, b.price_index);
    assert_eq!(a.wage, b.wage);
    assert_eq!(a.world_price_index(), b.world_price_index());
}

/// Money added in every currency by the same share moves each currency's local index to
/// its own new level (the rates, held at 1, stay where they are).
#[test]
fn a_nominal_shock_returns_each_currency_to_its_own_level() {
    let w = settled(Some(vec![1, 1, 0, 2]));
    let inp = w.inputs().clone();
    let (ng, cur) = (inp.n_goods(), w.currencies.clone().expect("on"));
    let local = |w: &EconWorld, c: u32| {
        let (mut num, mut den) = (0.0, 0.0);
        for (cell, (&a, &p)) in w
            .layout()
            .index_weights
            .iter()
            .zip(&w.price_index)
            .enumerate()
        {
            if p.is_finite() && cur.of_country[inp.country_of(cell / ng)] == c {
                num += a * p;
                den += a;
            }
        }
        num / den
    };
    let money = |w: &EconWorld, c: usize| {
        let mint = w.currencies.as_ref().expect("on").mint[c];
        -ceteris_econ::world::to_numeraire_wide(w.ledger.money_wide(mint))
    };
    // the first repricing fixes (I0, M0); step once before the shock
    let mut sim = Sim::new(w, schedule(), SEED);
    sim.run_until(1).unwrap();
    let mut w = sim.world().clone();
    let (i0, m0): (Vec<f64>, Vec<f64>) =
        (0..3).map(|c| (local(&w, c as u32), money(&w, c))).unzip();
    let acc = w.layout().accounts.clone();
    for &pop in &acc.pop {
        let c = w.currencies.as_ref().expect("on").of_account[pop.0 as usize] as usize;
        let mint = w.currencies.as_ref().expect("on").mint[c];
        let b = w.ledger.money(pop);
        if b > 0 {
            w.ledger.transfer(MINT, mint, pop, (b as f64 * 0.05) as i64);
        }
    }
    let target: Vec<f64> = (0..3).map(|c| i0[c] * money(&w, c) / m0[c]).collect();
    assert!((0..3).all(|c| money(&w, c) > m0[c]));
    let mut sim = Sim::new(w, schedule(), SEED);
    sim.run_until(60).unwrap();
    for (c, &t) in target.iter().enumerate() {
        let off = libm::log(local(sim.world(), c as u32) / t).abs();
        assert!(
            off < 0.02,
            "currency {c} index {off:.4} log points off its level"
        );
    }
}
