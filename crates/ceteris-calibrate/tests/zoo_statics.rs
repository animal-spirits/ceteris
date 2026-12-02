#![allow(clippy::disallowed_methods)] // tests are not hashed
//! Toy zoo batch 1, comparative statics (#474; `reports/toy-models-and-literature-baseline-
//! 2026-11-11.md` section 2): a [`ToyWorld`] calibrated to its steady state (stages 1 to 5, as a
//! pack), run frictionless from it like the benchmark harness, shocked, and graded against the
//! toy's closed form. Every pass number was fixed in this file before the first run; a change
//! after seeing a result goes in a comment with the old value.
//!
//! - Z2 Armington (Armington 1969; Arkolakis, Costinot and Rodriguez-Clare 2012): with no
//!   intermediates, the real income change of a border cost shock is the ACR formula
//!   -sum_g Omega_g / theta_g d ln lambda_g.
//! - Z5 roundabout production (Caliendo and Parro 2015; Costinot and Rodriguez-Clare 2014,
//!   section 3.4): with own-good input share a, it is -Omega' (I - A')^-1 diag(1/theta)
//!   d ln lambda, ACR scaled by 1 / (1 - a) here.
//! - Z20 Hulten (Hulten 1978): in a closed economy, the first-order real income change of a
//!   value-added-augmenting productivity shock to one sector is the sector's value added over
//!   GDP times d ln A (the Domar weight times the sector's value-added share of its sales).
//!
//! The welfare measure is [`benchmark::welfare`]: exact to first order, so each closed form is
//! graded at a 1% shock to 2% and at a 10% shock to 10%. Run with `--release`.

use std::sync::Arc;

use ceteris_calibrate::benchmark::{self, LAST, Outcome};
use ceteris_calibrate::shock::{self, Shock};
use ceteris_calibrate::{steady, write};
use ceteris_core::sim::Sim;
use ceteris_econ::export::write_inputs;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::toy::ToyWorld;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_reference::io;
use ceteris_trade::{Kernel, TradeParams};

/// Ticks per run, as the benchmark tests.
const TICKS: u32 = 1_200;
/// Largest relative miss of a closed form at a 1% shock, where it holds to first order.
const SMALL: f64 = 0.02;
/// Largest relative miss at a 10% shock.
const LARGE: f64 = 0.10;

/// `toy` calibrated to its steady state: the inputs a pack calibration writes and loads back,
/// and the trade parameters both hold under.
fn calibrated(toy: &ToyWorld) -> (EconInputs, TradeParams) {
    let (mut econ, trade) = toy.build();
    let params = EconParams::default();
    let dir = tempfile::tempdir().unwrap();
    let kernel = Kernel::build(&econ.network, &econ.weight, &econ.wedges, &trade);
    write_inputs(dir.path(), &econ, &kernel, &params, &trade).unwrap();
    let inp = io::load(dir.path()).unwrap();
    let s = steady::calibrate(&inp, &inp.u_star.clone(), &mut |_: &str| {}).unwrap();
    let cal = dir.path().join("calibration");
    let provinces: Vec<usize> = (0..inp.n_provinces()).collect();
    write::write(&cal, &inp, &s, &provinces).unwrap();
    econ.calibrate(&cal).unwrap();
    assert!(econ.steady.is_some());
    (econ, trade)
}

/// The run of `inputs` under `shocks`, frictionless from its steady state with the drift off,
/// as [`benchmark::run`].
fn run(inputs: &EconInputs, trade: &TradeParams, shocks: &[Shock]) -> Outcome {
    let mut inputs = inputs.clone();
    shock::apply(&mut inputs, shocks, trade);
    let trade = shock::trade_params(&inputs, trade.clone());
    let params = EconParams {
        drift: false,
        ..EconParams::frictionless()
    };
    let w = EconWorld::new(Arc::new(inputs), params, trade);
    let mut sim = Sim::new(w, schedule(), SEED);
    sim.run_until(TICKS - LAST).unwrap();
    let before = sim.world().markets.price.clone();
    sim.run_until(TICKS).unwrap();
    let w = sim.world();
    let o = benchmark::outcome(w, benchmark::max_dlnp(w, &before), sim.tick());
    benchmark::base_scorable(o.max_dlnp_last).unwrap();
    o
}

/// Two identical countries of two provinces, two traded goods and one local, own-good input
/// share `a` on the traded goods and none on the local good. A billion people per province:
/// incomes are held in money minor units, which at the builder's million (income 60 a month)
/// are 1.7e-6 of income, 1.7% of a 1% shock's welfare change. The first run used a million and
/// missed Z2 at x1.01 by 1.7% and 3.0% (identical countries, incomes one minor unit apart);
/// the pass numbers did not change.
fn two_countries(a: f64) -> ToyWorld {
    ToyWorld::new(2, 2, ToyWorld::goods(3, 2))
        .population(1e9)
        .io(0, 0, a)
        .io(1, 1, a)
        .io(2, 2, 0.0)
}

fn border(factor: f64) -> Vec<Shock> {
    vec![Shock::Border { factor, good: None }]
}

/// Relative miss of `got` against `want`, which must be nonzero.
fn miss(got: f64, want: f64) -> f64 {
    assert!(want != 0.0 && want.is_finite(), "closed form {want}");
    (got / want - 1.0).abs()
}

#[test]
fn calibrated_toys_hold_their_steady_state() {
    for toy in [
        two_countries(0.0),
        two_countries(0.3),
        ToyWorld::new(1, 2, ToyWorld::goods(3, 2)),
    ] {
        let (inputs, trade) = calibrated(&toy);
        // `run` asserts the stationarity the benchmark harness scores on
        run(&inputs, &trade, &[]);
    }
}

#[test]
fn z2_armington_welfare_is_the_acr_formula() {
    let (inputs, trade) = calibrated(&two_countries(0.0));
    let base = run(&inputs, &trade, &[]);
    for (factor, tol) in [(1.01, SMALL), (1.1, LARGE)] {
        let shocked = run(&inputs, &trade, &border(factor));
        let (w, acr) = (
            benchmark::welfare(&base, &shocked),
            benchmark::acr(&base, &shocked, &trade.theta),
        );
        for c in 0..2 {
            assert!(acr[c] < 0.0, "x{factor} country {c}: acr {}", acr[c]);
            let m = miss(w[c], acr[c]);
            eprintln!(
                "Z2 x{factor} country {c}: welfare {:e}, acr {:e}, miss {m:.4}",
                w[c], acr[c]
            );
            assert!(
                m <= tol,
                "x{factor} country {c}: welfare {} vs acr {}",
                w[c],
                acr[c]
            );
        }
    }
}

#[test]
fn z5_roundabout_welfare_is_acr_scaled_by_the_leontief_inverse() {
    const A: f64 = 0.3;
    let (inputs, trade) = calibrated(&two_countries(A));
    let base = run(&inputs, &trade, &[]);
    for (factor, tol) in [(1.01, SMALL), (1.1, LARGE)] {
        let shocked = run(&inputs, &trade, &border(factor));
        let w = benchmark::welfare(&base, &shocked);
        let acr = benchmark::acr(&base, &shocked, &trade.theta);
        let io = benchmark::acr_io(&base, &shocked, &trade.theta, &inputs.countries.io);
        for c in 0..2 {
            let m = miss(w[c], io[c]);
            eprintln!(
                "Z5 x{factor} country {c}: welfare {:e}, acr_io {:e}, acr {:e}, miss {m:.4}",
                w[c], io[c], acr[c]
            );
            assert!(
                m <= tol,
                "x{factor} country {c}: welfare {} vs acr_io {}",
                w[c],
                io[c]
            );
            // the amplification is visible: welfare is not the plain formula
            assert!(
                miss(w[c], acr[c] / (1.0 - A)) <= tol,
                "x{factor} country {c}: welfare {} vs acr / (1 - a) {}",
                w[c],
                acr[c] / (1.0 - A)
            );
        }
    }
}

#[test]
fn z20_hulten_real_income_moves_by_the_value_added_share() {
    const GOOD: usize = 0;
    let (inputs, trade) = calibrated(&ToyWorld::new(1, 2, ToyWorld::goods(3, 2)));
    let ent = &inputs.enterprises;
    let gdp: f64 = ent.va0.iter().sum();
    let sector: f64 = (0..inputs.n_enterprises())
        .filter(|&e| usize::from(ent.good[e]) == GOOD)
        .map(|e| ent.va0[e])
        .sum();
    let base = run(&inputs, &trade, &[]);
    for (factor, tol) in [(1.01, SMALL), (1.1, LARGE)] {
        let prod = Shock::Prod {
            country: 0,
            good: GOOD,
            factor,
        };
        let w = benchmark::welfare(&base, &run(&inputs, &trade, &[prod]))[0];
        let want = sector / gdp * f64::ln(factor);
        let m = miss(w, want);
        eprintln!("Z20 x{factor}: welfare {w:e}, Hulten {want:e}, miss {m:.4}");
        assert!(m <= tol, "x{factor}: welfare {w} vs Hulten {want}");
    }
}

/// RFC 0411 switch-on: in the Armington toy a tariff of country 1 on country 0 moves country 0's
/// border price by less than the tariff, so the pass-through into country 1's tariff-inclusive
/// price lies in (0, 1]; the untaxed direction scores nothing. Bounds fixed before the first run.
#[test]
fn a_tariff_passes_through_to_the_border_price_by_at_most_its_size() {
    let (inputs, trade) = calibrated(&two_countries(0.0));
    let base = run(&inputs, &trade, &[]);
    let tariff = Shock::Tariff {
        importer: 1,
        exporter: 0,
        group: None,
        add: 0.1,
    };
    let shocked = run(&inputs, &trade, &[tariff]);
    let pt = benchmark::border_pass_through(&base, &shocked, 0, 1);
    eprintln!("Armington toy border pass-through {pt}");
    assert!(pt > 0.0 && pt <= 1.0 + 1e-9, "{pt}");
    assert!(benchmark::border_pass_through(&base, &shocked, 1, 0).is_nan());
}
