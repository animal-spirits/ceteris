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
//! - Z10 Lerner symmetry (Lerner 1936): with balanced trade an import tariff and an export tax
//!   at the same rate have the same real effects. Two countries of one province and three
//!   traded goods: country 1's tariff on its imports against its export tax on its exports
//!   (ADR 0908), graded on every real outcome at the last tick, the largest |ln q_A - ln q_B|
//!   over the largest |ln q_A - ln q_0| (SMALL at 1%, LARGE at 10%).
//! - Z17 quantity-theory neutrality (Hume 1752; Patinkin 1965; Lucas 1996): a proportional
//!   scale of every nominal stock (`money_scale`, ADR 0909) under the anchored rule moves every
//!   price and wage by ln lambda and no real outcome, each within SMALL or LARGE of ln lambda.
//! - Z19 the Leontief multiplier (Leontief 1936; Miller and Blair 2009): at fixed prices with
//!   demand-led output (ADR 0911) and fixed Leontief technology, a government purchase of every
//!   good (ADR 0910) moves gross output by (I - A)^-1 df, df all measured final demand, the
//!   largest miss over the largest predicted move within SMALL at 1% and LARGE at 10%. It runs
//!   as Godley and Lavoie's SIM economy (RFC 0560): an income tax balances a standing purchase,
//!   the shock raises the purchase by 1% and 10%, and the runs are read once output is steady.
//!
//! The welfare measure is [`benchmark::welfare`]: exact to first order, so each closed form is
//! graded at a 1% shock to 2% and at a 10% shock to 10%. Run with `--release`.

#[path = "common/zoo.rs"]
mod zoo;

use std::sync::Arc;

use ceteris_calibrate::benchmark::{self, LAST, Outcome};
use ceteris_calibrate::shock::{self, Shock};
use ceteris_core::sim::Sim;
use ceteris_econ::edit::apply_due;
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::toy::ToyWorld;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_reference::model::Model;
use ceteris_reference::{ppml, solve};
use ceteris_run::{Edit, EditKind, EditOp, EditSource};
use ceteris_trade::{Leg, N_CLASSES, PairDistance, PriceAnchor, TradeParams};
use zoo::{calibrated, steady_state, steady_with_reference, two_islands};

/// Ticks per run, as the benchmark tests.
const TICKS: u32 = 1_200;
/// Largest relative miss of a closed form at a 1% shock, where it holds to first order.
const SMALL: f64 = 0.02;
/// Largest relative miss at a 10% shock.
const LARGE: f64 = 0.10;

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

/// #1163: a sole origin of a traded good sells every unit its buyers take, Pi 1, so its demand
/// elasticity is exactly 0 (trade SPEC, Per-market gain); it rounded below 0 and the
/// calibration failed to load.
#[test]
fn a_sole_origin_has_demand_elasticity_zero() {
    let (inputs, _) = calibrated(&two_islands());
    let e = &inputs.market_elasticity.as_ref().unwrap().demand;
    let ng = inputs.n_goods();
    for (province, good) in [(0, 0), (1, 1)] {
        assert_eq!(
            e[province * ng + good],
            0.0,
            "province {province} good {good}"
        );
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

/// An edit of `kind` at `tick`.
fn edit(tick: u32, kind: EditKind, target: &str, value: f64) -> Edit {
    Edit {
        tick,
        source: EditSource::User,
        god: kind == EditKind::State,
        kind,
        target: target.into(),
        value,
        op: EditOp::Set,
        query: None,
    }
}

/// The run of `w` with `edits` applied at their ticks, to [`TICKS`], and its outcome after the
/// steadiness check of [`run_world`].
fn run_edited(w: EconWorld, edits: &[Edit]) -> (Outcome, EconWorld) {
    let mut sim = Sim::new(w, schedule(), SEED);
    let mut before = Vec::new();
    while sim.tick() < TICKS {
        let t = sim.tick();
        apply_due(sim.world_mut(), edits, t).unwrap_or_else(|e| panic!("tick {t}: {e}"));
        if t == TICKS - LAST {
            before = sim.world().markets.price.clone();
        }
        sim.step().unwrap_or_else(|v| panic!("{v}"));
    }
    let w = sim.world();
    let o = benchmark::outcome(w, benchmark::max_dlnp(w, &before), sim.tick());
    benchmark::base_scorable(o.max_dlnp_last).unwrap();
    (o, w.clone())
}

/// The frictionless world of `inputs` with the drift off, as [`run_world`] builds it.
fn frictionless(inputs: &EconInputs, trade: &TradeParams) -> EconWorld {
    let params = EconParams {
        drift: false,
        ..EconParams::frictionless()
    };
    EconWorld::new(Arc::new(inputs.clone()), params, trade.clone())
}

/// The real outcomes of D1's test, as levels: each enterprise's output and employment, each
/// pop's units bought of each good at E3 (the units that arrive at its buyer prices, ADR 0200),
/// and each country pair's units shipped per good. Real income is graded beside them through
/// [`benchmark::welfare`].
fn real_levels(o: &Outcome, w: &EconWorld) -> Vec<f64> {
    let mut v = w.output.clone();
    v.extend(&w.employment);
    v.extend(&w.scratch.pop_demand);
    v.extend(&o.pair_units);
    v
}

/// The largest |ln (x / y)| over the outcomes positive in both; an outcome positive in one run
/// and not the other is an infinite gap.
fn largest_log_gap(x: &[f64], y: &[f64]) -> f64 {
    x.iter()
        .zip(y)
        .filter(|(a, b)| **a != 0.0 || **b != 0.0)
        .map(|(&a, &b)| {
            if a > 0.0 && b > 0.0 {
                (a / b).ln().abs()
            } else {
                f64::INFINITY
            }
        })
        .fold(0.0, f64::max)
}

#[test]
fn z10_an_export_tax_has_the_real_effects_of_the_import_tariff() {
    let toy = ToyWorld::new(2, 1, ToyWorld::goods(3, 3)).population(1e9);
    let (inputs, trade) = calibrated(&toy);
    let run = |edits: &[Edit]| run_edited(frictionless(&inputs, &trade), edits);
    let (base, base_w) = run(&[]);
    let base_q = real_levels(&base, &base_w);
    for (t, tol) in [(0.01, SMALL), (0.1, LARGE)] {
        let on = |head: &str| -> Vec<Edit> {
            (0..2)
                .map(|g| edit(0, EditKind::Policy, &format!("{head}.1.0.{g}"), t))
                .collect()
        };
        let (a, a_w) = run(&on("tariff"));
        let (b, b_w) = run(&on("export_tax"));
        let (qa, qb) = (real_levels(&a, &a_w), real_levels(&b, &b_w));
        let real = |x: &Outcome, y: &Outcome| {
            benchmark::welfare(x, y)
                .iter()
                .map(|d| d.abs())
                .fold(0.0, f64::max)
        };
        let gap = largest_log_gap(&qa, &qb).max(real(&b, &a));
        let moved = largest_log_gap(&qa, &base_q).max(real(&base, &a));
        let m = gap / moved;
        let wage = |w: &EconWorld| (w.wage[1] / w.wage[0]).ln();
        eprintln!(
            "Z10 t {t}: largest A-B gap {gap:e}, largest move {moved:e}, ratio {m:.4}; \
             ln(w1/w0) A less B {:e} against ln(1 + t) {:e}",
            wage(&a_w) - wage(&b_w),
            f64::ln_1p(t)
        );
        assert!(moved > 0.0, "t {t}: the tariff moved nothing");
        assert!(m <= tol, "t {t}: {gap} over {moved}");
    }
}

#[test]
fn z17_a_money_scale_moves_prices_and_wages_by_lambda_and_nothing_real() {
    let (inputs, mut trade) = calibrated(&two_countries(0.0));
    trade.anchor = Some(PriceAnchor::default());
    let run = |edits: &[Edit]| run_edited(frictionless(&inputs, &trade), edits);
    let (base, base_w) = run(&[]);
    let base_q = real_levels(&base, &base_w);
    for (lambda, tol) in [(1.01, SMALL), (1.1, LARGE), (2.0, LARGE)] {
        let scale = [edit(1, EditKind::State, "money_scale.0", lambda)];
        let (o, w) = run(&scale);
        let ln_l = f64::ln(lambda);
        let active = |i: usize| base_w.markets.active[i] && w.markets.active[i];
        let price = (0..w.markets.price.len())
            .filter(|&i| active(i))
            .map(|i| ((w.markets.price[i] / base_w.markets.price[i]).ln() - ln_l).abs())
            .fold(0.0, f64::max);
        let wage = (w.wage.iter().zip(&base_w.wage))
            .map(|(x, y)| ((x / y).ln() - ln_l).abs())
            .fold(0.0, f64::max);
        let real = largest_log_gap(&real_levels(&o, &w), &base_q).max(
            benchmark::welfare(&base, &o)
                .iter()
                .map(|d| d.abs())
                .fold(0.0, f64::max),
        );
        eprintln!(
            "Z17 lambda {lambda}: price miss {:e}, wage miss {:e}, real move {:e} of ln lambda",
            price / ln_l,
            wage / ln_l,
            real / ln_l
        );
        assert!(price <= tol * ln_l, "lambda {lambda}: prices miss {price}");
        assert!(wage <= tol * ln_l, "lambda {lambda}: wages miss {wage}");
        assert!(
            real <= tol * ln_l,
            "lambda {lambda}: real outcomes move {real}"
        );
    }
}

/// Z19's government (RFC 0560 D1, ADR 0925): the personal income tax at `theta` on wage
/// income (informality 0, capacity 1, compliance 1), every other rate, every spending share and
/// interest 0, so it collects the tax and buys, and pays out nothing.
fn sim_fiscal(n_countries: usize, theta: f64) -> ceteris_econ::fiscal::Government {
    use ceteris_econ::fiscal::PERSONAL_INCOME;
    use ceteris_econ::fiscal::{Fiscal, Government, Instrument, N_REVENUE, N_SPENDING};
    let mut instruments = [Instrument {
        rate: 0.0,
        base: 0,
        informality: 0.0,
        capacity: 1.0,
    }; N_REVENUE];
    instruments[PERSONAL_INCOME].rate = theta;
    let fiscal = Fiscal {
        instruments,
        compliance: 1.0,
        depreciation: 0.0,
        build_rate: 0.0,
    };
    Government::uniform(
        n_countries,
        fiscal,
        [0.0; N_SPENDING],
        [0.0; N_REVENUE],
        0.0,
    )
}

/// The wage income of a run: each enterprise's employment at its province's wage.
fn wage_income(w: &EconWorld) -> f64 {
    let inp = w.inputs();
    (0..inp.n_enterprises())
        .map(|e| w.wage[inp.enterprises.province[e] as usize] * w.employment[e])
        .sum()
}

/// The run of `w` with `edits` applied at their ticks to `ticks`, read only when settled (RFC
/// 0560 D3, ADR 0927): every enterprise with output within [`benchmark::STATIONARY_TOL`] in log
/// of its output [`LAST`] ticks before, and every province below its labour supply.
fn run_settled(w: EconWorld, edits: &[Edit], ticks: u32, what: &str) -> EconWorld {
    let mut sim = Sim::new(w, schedule(), SEED);
    let mut before = Vec::new();
    while sim.tick() < ticks {
        let t = sim.tick();
        apply_due(sim.world_mut(), edits, t).unwrap_or_else(|e| panic!("tick {t}: {e}"));
        if t + LAST == ticks {
            before = sim.world().output.clone();
        }
        sim.step().unwrap_or_else(|v| panic!("{v}"));
    }
    let w = sim.world().clone();
    let steady = w
        .output
        .iter()
        .zip(&before)
        .filter(|&(&x, _)| x > 0.0)
        .map(|(x, b)| (x / b).ln().abs())
        .fold(0.0, f64::max);
    eprintln!("Z19 {what}: largest |d ln x| over the last {LAST} ticks {steady:e}");
    assert!(
        steady <= benchmark::STATIONARY_TOL,
        "{what}: output not steady, {steady:e}"
    );
    for i in 0..w.inputs().n_provinces() {
        let employed: f64 = w.layout().enterprises(i).map(|e| w.employment[e]).sum();
        assert!(
            employed < w.layout().labour_supply[i] * (1.0 - 1e-9),
            "{what}: province {i} at its labour supply"
        );
    }
    w
}

/// Per good of one country: gross output, the sum of its enterprises' output, and final
/// demand, the household-class units sold at the origin markets of a traded good (households'
/// own, the ADR 0099 government and investment shares, and a government purchase) and the
/// units households and the government buy of a local good at its posted price.
#[allow(clippy::needless_range_loop)] // goods and cells by index, as the formulas read
fn output_and_final(w: &EconWorld) -> (Vec<f64>, Vec<f64>) {
    let inp = w.inputs();
    let (ng, nt) = (inp.n_goods(), inp.goods.traded);
    let mut x = vec![0.0; ng];
    for e in 0..inp.n_enterprises() {
        x[usize::from(inp.enterprises.good[e])] += w.output[e];
    }
    let mut f = vec![0.0; ng];
    for i in 0..inp.n_provinces() {
        for g in 0..ng {
            let cell = i * ng + g;
            f[g] += if g < nt {
                w.markets.demand_hh[cell] * w.scratch.fill[cell][1]
            } else {
                let pops: f64 = w
                    .layout()
                    .pops(i)
                    .map(|k| w.scratch.pop_demand[k * ng + g])
                    .sum();
                let gov = w
                    .scratch
                    .gov_spend
                    .get(cell)
                    .map_or(0.0, |v| v / w.markets.price[cell]);
                pops + gov
            };
        }
    }
    (x, f)
}

/// Z19 runs as Godley and Lavoie's SIM economy (RFC 0560, ADRs 0925 to 0927): a borrowed
/// purchase has a stationary state only with a leakage on income, at `theta W = G`. The run
/// without purchase or tax gives each good's final demand f0 and price p and the wage income
/// W0 at tick 20; the base run buys `G0_g = 0.05 f0_g p_g` from tick 0 under the income tax
/// `theta = G0 / W0` with `section.consumption` at its literature start, and the shocked run
/// sets each purchase to `(1 + s) G0_g` at tick 1. Both are read at tick 1,200 when settled
/// ([`run_settled`]). RFC 0553's setup, with no tax, revenue paid back and spend-all pops, had
/// no stationary state and failed (#1711).
#[test]
#[allow(clippy::needless_range_loop)] // the matrix A and the elimination by index
fn z19_gross_output_moves_by_the_leontief_inverse_of_final_demand() {
    // one country of two provinces, three traded goods and a local one, every good using
    // every other a little: A's column sums are at most 0.3, so its spectral radius is too
    let mut toy = ToyWorld::new(1, 2, ToyWorld::goods(4, 3)).population(1e9);
    for k in 0..4 {
        for g in (0..4).filter(|&g| g != k) {
            toy = toy.io(k, g, 0.05);
        }
    }
    // room for the 10% move in employment (ADR 0927)
    toy.unemployment = 0.20;
    let (inputs, trade) = calibrated(&toy);
    let ng = inputs.n_goods();
    let params = EconParams {
        drift: false,
        ..EconParams::default()
    };
    let world = |theta: f64| {
        EconWorld::new(Arc::new(inputs.clone()), params.clone(), trade.clone())
            .with_fiscal(sim_fiscal(1, theta))
    };
    let start = vec![
        edit(0, EditKind::Switch, "econ.fixed_prices", 1.0),
        edit(0, EditKind::Switch, "econ.technology", 1.0),
        edit(0, EditKind::Param, "econ.eta", 1.0),
    ];
    // each good's final demand in money, the units at its posted prices, which fixed prices
    // hold, the mean over provinces
    let price = |w: &EconWorld, g: usize| {
        let np = w.inputs().n_provinces();
        (0..np).map(|i| w.markets.price[i * ng + g]).sum::<f64>() / np as f64
    };
    let pre = {
        let mut sim = Sim::new(world(0.0), schedule(), SEED);
        while sim.tick() < 20 {
            let t = sim.tick();
            apply_due(sim.world_mut(), &start, t).unwrap_or_else(|e| panic!("tick {t}: {e}"));
            sim.step().unwrap_or_else(|v| panic!("{v}"));
        }
        sim.world().clone()
    };
    let (_, f_pre) = output_and_final(&pre);
    let g0: Vec<f64> = (0..ng).map(|g| 0.05 * f_pre[g] * price(&pre, g)).collect();
    let g0_total: f64 = g0.iter().sum();
    let theta = g0_total / wage_income(&pre);
    assert!(theta > 0.0 && theta < 1.0, "theta {theta}");
    let mut base_edits = start.clone();
    base_edits.push(edit(0, EditKind::Switch, "section.consumption", 1.0));
    for g in 0..ng {
        base_edits.push(edit(
            0,
            EditKind::Policy,
            &format!("final_demand.0.{g}"),
            g0[g],
        ));
    }
    let base = run_settled(world(theta), &base_edits, TICKS, "base");
    let (x0, f0) = output_and_final(&base);
    // the input coefficients of each good, the same in both provinces
    let lay = base.layout();
    let ent_of = |g: usize| {
        (0..inputs.n_enterprises())
            .find(|&e| usize::from(inputs.enterprises.good[e]) == g)
            .unwrap()
    };
    let a: Vec<Vec<f64>> = (0..ng)
        .map(|k| (0..ng).map(|g| lay.coef[ent_of(g)][k]).collect())
        .collect();
    for e in 0..inputs.n_enterprises() {
        let g = usize::from(inputs.enterprises.good[e]);
        for k in 0..ng {
            assert!((lay.coef[e][k] - a[k][g]).abs() <= 1e-12 * a[k][g].max(1e-300));
        }
    }
    for (s, tol) in [(0.01, SMALL), (0.1, LARGE)] {
        let mut edits = base_edits.clone();
        for g in 0..ng {
            let v = (1.0 + s) * g0[g];
            edits.push(edit(1, EditKind::Policy, &format!("final_demand.0.{g}"), v));
        }
        let w = run_settled(world(theta), &edits, TICKS, &format!("{s}"));
        let (x1, f1) = output_and_final(&w);
        let df: Vec<f64> = f1.iter().zip(&f0).map(|(a, b)| a - b).collect();
        let dx: Vec<f64> = x1.iter().zip(&x0).map(|(a, b)| a - b).collect();
        // (I - A) y = df by Gauss-Jordan elimination with partial pivots
        let mut m: Vec<Vec<f64>> = (0..ng)
            .map(|k| {
                let mut row: Vec<f64> = (0..ng)
                    .map(|g| f64::from(u8::from(k == g)) - a[k][g])
                    .collect();
                row.push(df[k]);
                row
            })
            .collect();
        for c in 0..ng {
            let p = (c..ng)
                .max_by(|&i, &j| m[i][c].abs().total_cmp(&m[j][c].abs()))
                .unwrap();
            m.swap(c, p);
            for r in (0..ng).filter(|&r| r != c) {
                let f = m[r][c] / m[c][c];
                for j in c..=ng {
                    m[r][j] -= f * m[c][j];
                }
            }
        }
        let want: Vec<f64> = (0..ng).map(|g| m[g][ng] / m[g][g]).collect();
        let scale = want.iter().map(|y| y.abs()).fold(0.0, f64::max);
        let miss = dx
            .iter()
            .zip(&want)
            .map(|(d, y)| (d - y).abs())
            .fold(0.0, f64::max)
            / scale;
        // reported, not graded: SIM's theta dW / dG, 1 at its stationary state, and the output
        // multiplier
        let dw = wage_income(&w) - wage_income(&base);
        let paid = s * g0_total;
        let gross: f64 = (0..ng).map(|g| dx[g] * price(&base, g)).sum();
        eprintln!(
            "Z19 {s}: dx {dx:?}, (I - A)^-1 df {want:?}, miss {miss:.5}; theta {theta:.5}, \
             dW / W {:.5}, theta dW / dG {:.5}, output multiplier {:.4}",
            dw / wage_income(&base),
            theta * dw / paid,
            gross / paid
        );
        assert!(scale > 0.0, "{s}: no predicted move");
        assert!(miss <= tol, "{s}: dx {dx:?} vs {want:?}");
    }
}
