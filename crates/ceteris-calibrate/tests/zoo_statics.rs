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
//! - Z3 gravity (Eaton and Kortum 2002; Head and Mayer 2014): on six countries of one province
//!   on a line, every pair joined directly, PPML of the run's country-pair trade values on the
//!   log route cost with exporter and importer effects recovers theta, and on the log distance
//!   of the ADR 0272 dark cost recovers its epsilon. The route cost is recomputed from the legs:
//!   tau of a leg is 1 + c w + lambda h / 24, and a pair's cost the CES aggregate over its
//!   gateway paths with the gateway masses (trade SPEC, Kernel). Pass number: each coefficient
//!   within 1e-3 of its value, fixed before the first run.
//!
//! - Z6 specific factors (Jones 1971): value added is a CES over mobile labour and one fixed
//!   factor per enterprise, so to first order each sector's fixed-factor return moves by
//!   r^ = p^ + s_L / (1 - s_L) (p^ - w^), s_L its labour share: magnified above its price where
//!   the price rises more than the wage, below it where less. A tariff in a two-country toy with
//!   no intermediates is graded on the profits the ledger records, against that form from the
//!   run's prices, wage and base labour shares (SMALL and LARGE of the largest predicted move),
//!   and on Jones's ordering: the top sector's return rises more than every price, the bottom
//!   sector's less than every price.
//! - Z7 transfer problem (Keynes 1929, Ohlin 1929; Dekle, Eaton and Kortum 2008): two countries
//!   of one province, one paying the other a transfer of r of its income (ADR 0100), calibrated
//!   to that steady state; the transfer is then removed. With home bias (here a local good and
//!   trade costs) the recipient's relative wage falls, the orthodox sign; the number is the
//!   reference model's (DEK's exact hat algebra in levels) from the same calibration with the
//!   transfer at 0. Graded on the change in the log relative wage at r = 1% and 10% of income
//!   (SMALL and LARGE of the reference's), and on its sign in both models.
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
use ceteris_reference::io::{self, Inputs};
use ceteris_reference::model::Model;
use ceteris_reference::{ppml, solve};
use ceteris_trade::{Kernel, Leg, N_CLASSES, PairDistance, TradeParams};

/// Ticks per run, as the benchmark tests.
const TICKS: u32 = 1_200;
/// Largest relative miss of a closed form at a 1% shock, where it holds to first order.
const SMALL: f64 = 0.02;
/// Largest relative miss at a 10% shock.
const LARGE: f64 = 0.10;

/// `toy` calibrated to its steady state: the inputs a pack calibration writes and loads back,
/// and the trade parameters both hold under.
fn calibrated(toy: &ToyWorld) -> (EconInputs, TradeParams) {
    let (econ, trade) = toy.build();
    steady_state(econ, trade)
}

/// `econ` built under `trade`, calibrated to its steady state as [`calibrated`].
fn steady_state(econ: EconInputs, trade: TradeParams) -> (EconInputs, TradeParams) {
    let (econ, trade, _) = steady_with_reference(econ, trade);
    (econ, trade)
}

/// [`steady_state`] and the reference model's inputs and point at the calibration.
fn steady_with_reference(
    mut econ: EconInputs,
    trade: TradeParams,
) -> (EconInputs, TradeParams, (Inputs, Vec<f64>)) {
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
    let reference = (
        steady::reference_inputs(&inp, &s),
        steady::reference_point(&inp, &s),
    );
    (econ, trade, reference)
}

/// The run of `inputs` under `shocks`, frictionless from its steady state with the drift off,
/// as [`benchmark::run`].
fn run(inputs: &EconInputs, trade: &TradeParams, shocks: &[Shock]) -> Outcome {
    run_world(inputs, trade, shocks).0
}

/// [`run`] and the world it ends in.
fn run_world(inputs: &EconInputs, trade: &TradeParams, shocks: &[Shock]) -> (Outcome, EconWorld) {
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
    (o, w.clone())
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

/// Countries of Z3's line.
const LINE: usize = 6;
/// The dark cost's distance elasticity and reference distance in Z3.
const EPSILON: f64 = 1.0;
const D0_KM: f64 = 200.0;

#[test]
fn z3_gravity_ppml_recovers_theta_and_the_distance_elasticity() {
    // one province per country, so province c is country c; freight at 1 USD per tonne-km puts
    // a crossing's tau between about 1.2 and 2.2
    let toy = ToyWorld::new(LINE, 1, ToyWorld::goods(3, 2))
        .population(1e9)
        .cost_per_tkm(1.0)
        .all_crossings();
    let (mut econ, trade) = toy.build();
    // provinces sit 200 km apart (the builder's spacing)
    let ln_rel: Vec<f64> = (0..LINE * LINE)
        .map(|i| {
            let km = D0_KM * (i / LINE).abs_diff(i % LINE) as f64;
            if km > 0.0 { (km / D0_KM).ln() } else { 0.0 }
        })
        .collect();
    econ.network.pair_distance = Some(PairDistance {
        epsilon: EPSILON,
        ln_rel: vec![ln_rel.clone(); N_CLASSES],
    });
    let net = econ.network.clone();
    let (inputs, trade) = steady_state(econ, trade);
    let flows = run_world(&inputs, &trade, &[]).1.scratch.flows.mean();
    let ng = inputs.n_goods();

    for g in 0..toy.goods.traded {
        let theta = trade.theta[g] * trade.theta_scale;
        let tau =
            |l: &Leg| 1.0 + l.cost_per_t * toy.weight[g] + trade.time_cost[g] * l.hours / 24.0;
        let border = 1.0 + trade.border_nu_of(g);
        let (mut value, mut exporter, mut importer, mut ln_tau, mut ln_d) =
            (vec![], vec![], vec![], vec![], vec![]);
        for ex in 0..LINE {
            for im in (0..LINE).filter(|&im| im != ex) {
                let mut phi = 0.0;
                for out in net.access.iter().filter(|l| l.from as usize == ex) {
                    for x in net.crossings.iter().filter(|l| l.from == out.to) {
                        for inn in net
                            .access
                            .iter()
                            .filter(|l| l.from as usize == im && l.to == x.to)
                        {
                            let (a, b) = (out.to as usize, x.to as usize);
                            let path = tau(out) * tau(x) * border * tau(inn);
                            phi += net.gateway_mass[a] * net.gateway_mass[b] * path.powf(-theta);
                        }
                    }
                }
                value.push(flows.pair_value[(ex * LINE + im) * ng + g]);
                exporter.push(ex);
                importer.push(im);
                ln_tau.push(-phi.ln() / theta);
                ln_d.push(ln_rel[im * LINE + ex]);
            }
        }
        let coef = ppml::fit(
            &value,
            &exporter,
            &importer,
            &[("ln_tau", &ln_tau), ("ln_distance", &ln_d)],
        )
        .unwrap();
        let (theta_hat, epsilon_hat) = (-coef[0], -coef[1]);
        eprintln!(
            "Z3 good {g}: theta {theta} estimated {theta_hat}, epsilon {EPSILON} estimated {epsilon_hat}"
        );
        assert!(
            miss(theta_hat, theta) <= 1e-3,
            "good {g}: theta {theta_hat} vs {theta}"
        );
        assert!(
            miss(epsilon_hat, EPSILON) <= 1e-3,
            "good {g}: epsilon {epsilon_hat} vs {EPSILON}"
        );
    }
}

/// (price, labour share, profit) of the one enterprise of each good of province `i` (one
/// province per country), and the province's wage.
fn sectors(w: &EconWorld, i: usize) -> (Vec<[f64; 3]>, f64) {
    let inp = w.inputs();
    let ng = inp.n_goods();
    let ent = &inp.enterprises;
    let rows = (0..ng)
        .map(|g| {
            let e = (0..inp.n_enterprises())
                .find(|&e| ent.province[e] as usize == i && usize::from(ent.good[e]) == g)
                .unwrap();
            let p = w.markets.price[i * ng + g];
            let s_l = w.wage[i] * w.employment[e] / (p * w.output[e]);
            [p, s_l, w.profit[e]]
        })
        .collect();
    (rows, w.wage[i])
}

#[test]
fn z6_specific_factor_returns_are_magnified_price_changes() {
    let toy = ToyWorld::new(2, 1, ToyWorld::goods(3, 2))
        .population(1e9)
        .io(0, 0, 0.0)
        .io(1, 1, 0.0)
        .io(2, 2, 0.0);
    let (inputs, trade) = calibrated(&toy);
    let (base, base_w) = sectors(&run_world(&inputs, &trade, &[]).1, 1);
    for (add, tol) in [(0.01, SMALL), (0.1, LARGE)] {
        let tariff = Shock::Tariff {
            importer: 1,
            exporter: 0,
            group: None,
            add,
        };
        let (shocked, shocked_w) = sectors(&run_world(&inputs, &trade, &[tariff]).1, 1);
        let w_hat = (shocked_w / base_w).ln();
        let hats: Vec<[f64; 3]> = base
            .iter()
            .zip(&shocked)
            .map(|(b, s)| {
                let p_hat = (s[0] / b[0]).ln();
                let want = p_hat + b[1] / (1.0 - b[1]) * (p_hat - w_hat);
                [p_hat, (s[2] / b[2]).ln(), want]
            })
            .collect();
        let scale = hats.iter().map(|h| h[2].abs()).fold(0.0, f64::max);
        for (g, [p_hat, r_hat, want]) in hats.iter().enumerate() {
            let m = (r_hat - want).abs() / scale;
            eprintln!(
                "Z6 +{add} good {g}: p^ {p_hat:e}, w^ {w_hat:e}, r^ {r_hat:e}, Jones {want:e}, miss {m:.4}"
            );
            assert!(m <= tol, "+{add} good {g}: r^ {r_hat} vs {want}");
        }
        let (lo, hi) = hats.iter().fold((f64::MAX, f64::MIN), |(lo, hi), h| {
            (lo.min(h[0]), hi.max(h[0]))
        });
        let top = hats.iter().max_by(|a, b| a[0].total_cmp(&b[0])).unwrap();
        let bottom = hats.iter().min_by(|a, b| a[0].total_cmp(&b[0])).unwrap();
        assert!(
            hi > w_hat && w_hat > lo,
            "+{add}: w^ {w_hat} outside [{lo}, {hi}]"
        );
        assert!(top[1] > hi && bottom[1] < lo, "+{add}: {hats:?}");
    }
}

/// The log of country 0's wage over country 1's, one province each.
fn ln_relative_wage(wage: &[f64]) -> f64 {
    (wage[0] / wage[1]).ln()
}

#[test]
fn z7_removing_a_transfer_lowers_the_recipients_relative_wage() {
    for (r, tol) in [(0.01, SMALL), (0.1, LARGE)] {
        let (mut econ, trade) = ToyWorld::new(2, 1, ToyWorld::goods(3, 2))
            .population(1e9)
            .io(0, 0, 0.0)
            .io(1, 1, 0.0)
            .io(2, 2, 0.0)
            .build();
        econ.countries.transfer = vec![r, -r];
        let (inputs, trade, (paid, x)) = steady_with_reference(econ, trade);
        let mut removed = inputs.clone();
        removed.countries.transfer = vec![0.0; 2];
        let base = ln_relative_wage(&run_world(&inputs, &trade, &[]).1.wage);
        let sim = ln_relative_wage(&run_world(&removed, &trade, &[]).1.wage) - base;

        let m0 = Model::new(&paid).unwrap();
        let e0 = solve::equilibrium(&m0, Some(&x), solve::TOL, None).unwrap();
        let mut unpaid = paid.clone();
        unpaid.transfer = vec![0.0; 2];
        let m1 = Model::new(&unpaid).unwrap();
        let e1 = solve::equilibrium(&m1, Some(&e0.x), solve::TOL, None).unwrap();
        let want = ln_relative_wage(&e1.wage) - ln_relative_wage(&e0.wage);

        let m = miss(sim, want);
        eprintln!("Z7 r {r}: d ln(w0 / w1) simulated {sim:e}, reference {want:e}, miss {m:.4}");
        assert!(
            want < 0.0 && sim < 0.0,
            "r {r}: {sim} and {want} not both negative"
        );
        assert!(m <= tol, "r {r}: {sim} vs {want}");
    }
}
