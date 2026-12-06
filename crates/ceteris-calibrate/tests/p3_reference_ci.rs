//! P3 gate item 6 on the calibrated CI pack (C4 and J2; RFC 0434, ADRs 0581 to 0585): the
//! tariff experiment (US +25 points on manufactured imports from China) against the reference
//! equilibrium solved from the same data. First the frictionless nesting check from the
//! calibrated steady state, then the frictions-on K = 8 comparison at the long run, ten years
//! after the edit, with month 48 reported as the short run. Every pass number was fixed in the
//! RFC before the first run; the reference is solved at the drifted fundamentals of each tick
//! read (RFC 0437, ADRs 0594, 0595).
//!
//! Needs `CETERIS_PACK` set to the calibrated CI pack (`scripts/pack-ci.sh`) or the calibrated
//! full pack (with `P3_GATE_K=32`); skips without it. Run with `--release`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::comparison::{
    self, BAND, LONG_RUN, NESTING_TOL, OUTCOMES, Pair, agrees, nests,
};
use ceteris_calibrate::shock;
use ceteris_core::rng::Seed;
use ceteris_core::sim::Sim;
use ceteris_econ::edit::tariff_inputs;
use ceteris_econ::ensemble::{Member, run};
use ceteris_econ::systems::{SEED, drift_factors, schedule};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::effects::effect;
use ceteris_run::ensemble::register_priors;
use ceteris_run::{Edit, EditKind, EditOp, EditSource};
use tempfile::TempDir;

/// Month of the tariff edit, as gate item 3.
const SHOCK: u32 = 24;
/// The short run, gate item 3's horizon.
const SHORT: u32 = 48;
/// Members per arm: 8 on the CI pack; `P3_GATE_K` sets it, 32 on the full pack (J2, #171).
fn k() -> u64 {
    std::env::var("P3_GATE_K")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8)
}
const MANUFACTURED: usize = 1;
const RISE: f64 = 0.25;
/// The benchmark harness's horizon (V1).
const NESTING_TICKS: u32 = 1_200;

fn pack() -> Option<PathBuf> {
    let dir = std::env::var_os("CETERIS_PACK").map(PathBuf::from);
    if dir.is_none() {
        eprintln!("skipping: CETERIS_PACK unset (the calibrated CI pack)");
    }
    dir
}

fn pair(dir: &Path) -> Pair {
    let codes = benchmark::codes(dir).unwrap();
    let country = |code: &str| {
        codes
            .iter()
            .position(|c| c == code)
            .unwrap_or_else(|| panic!("{code} not in the pack"))
    };
    Pair {
        importer: country("USA"),
        exporter: country("CHN"),
        group: MANUFACTURED,
    }
}

/// ADR 0583: the calibrated pack run frictionless from its steady state to the V1 horizon,
/// baseline and shocked, against the reference's two equilibria.
#[test]
fn frictionless_tariff_effect_nests_in_the_reference_on_the_ci_pack() {
    let Some(dir) = pack() else { return };
    let pair = pair(&dir);
    let codes = benchmark::codes(&dir).unwrap();
    let ng = benchmark::n_goods(&dir).unwrap();
    let shocks =
        shock::parse(&format!("tariff USA CHN {MANUFACTURED} {RISE}"), &codes, ng).unwrap();
    let tmp = TempDir::new().unwrap();
    let worlds = [
        benchmark::world(&dir, &[], None).unwrap(),
        benchmark::world(&dir, &shocks, None).unwrap(),
    ];
    let drift = drift_factors(worlds[0].inputs(), worlds[0].params(), NESTING_TICKS);
    let solved =
        comparison::solve_pair(tmp.path(), &dir, &worlds[1].inputs().wedges.tariff, &drift)
            .unwrap_or_else(|e| panic!("{e}"));
    let mut out = vec![];
    for ((name, world), reference) in ["baseline", "branch"].into_iter().zip(worlds).zip(solved) {
        let mut sim = Sim::new(world, schedule(), SEED);
        sim.run_until(NESTING_TICKS - benchmark::LAST)
            .unwrap_or_else(|v| panic!("{v}"));
        let before = sim.world().markets.price.clone();
        sim.run_until(NESTING_TICKS)
            .unwrap_or_else(|v| panic!("{v}"));
        eprintln!(
            "{name}: largest |d ln p| over the last {} ticks {:.3e}",
            benchmark::LAST,
            benchmark::max_dlnp(sim.world(), &before)
        );
        out.push((sim, reference));
    }
    let (agent_base, reference_base) = {
        let w = benchmark::world(&dir, &[], None).unwrap();
        (
            comparison::agent_base(&w),
            comparison::reference_base(&out[0].1.eq),
        )
    };
    let inp = out[0].0.world().inputs().clone();
    let agent: Vec<Vec<f64>> = out
        .iter()
        .map(|(s, _)| comparison::agent(s.world(), pair, &agent_base))
        .collect();
    let reference: Vec<Vec<f64>> = out
        .iter()
        .map(|(_, r)| comparison::reference(&r.eq, &inp, pair, &reference_base))
        .collect();
    eprintln!(
        "nesting (frictionless, {NESTING_TICKS} ticks): provinces at the floor {} and {}",
        out[0].1.at_floor, out[1].1.at_floor
    );
    let mut missed = vec![];
    for (o, name) in OUTCOMES.iter().enumerate() {
        let (sim, refe) = (agent[1][o] - agent[0][o], reference[1][o] - reference[0][o]);
        let miss = (sim - refe) / refe.abs();
        eprintln!(
            "{name}: simulated {sim:+.6e} reference {refe:+.6e} relative miss {miss:+.4} \
             (base levels {:.6e} and {:.6e})",
            agent[0][o], reference[0][o]
        );
        if !nests(sim, refe) {
            missed.push(*name);
        }
    }
    assert!(
        missed.is_empty(),
        "frictionless effect outside {NESTING_TOL} of the reference on {missed:?}"
    );
}

fn tariff(pair: Pair, value: f64) -> Edit {
    Edit {
        tick: SHOCK,
        source: EditSource::User,
        god: false,
        kind: EditKind::Policy,
        target: format!("tariff.{}.{}.{MANUFACTURED}", pair.importer, pair.exporter),
        value,
        op: EditOp::Set,
        query: None,
    }
}

/// ADRs 0582, 0584 and 0585: frictions on, K members under CRN, the effect at month 48 (reported)
/// and ten years after the edit (graded) against the reference effect.
#[test]
fn tariff_long_run_agrees_with_the_reference_on_the_ci_pack() {
    let Some(dir) = pack() else { return };
    let pair = pair(&dir);
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let inputs: EconInputs = EconInputs::from_pack(&graph, &dir).unwrap();
    assert!(inputs.steady.is_some(), "no calibrated steady state");
    let base = (EconParams::default(), inputs.trade_params());
    let inputs = Arc::new(inputs);
    let rate = f64::from(
        inputs
            .wedges
            .rate(pair.importer, pair.exporter, MANUFACTURED),
    );
    let log = [tariff(pair, rate + RISE)];

    let tmp = TempDir::new().unwrap();
    let shocked = tariff_inputs(&inputs, &log).unwrap();
    // ADRs 0594 and 0595: the reference at the drifted fundamentals of the tick read
    let reference_at = |ticks: u32| -> Vec<f64> {
        let drift = drift_factors(&inputs, &base.0, ticks);
        let [r0, r1] = comparison::solve_pair(
            &tmp.path().join(ticks.to_string()),
            &dir,
            &shocked.wedges.tariff,
            &drift,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        eprintln!(
            "reference at month {ticks}: provinces at the floor {} (baseline) and {} (branch)",
            r0.at_floor, r1.at_floor
        );
        let reference_base = comparison::reference_base(&r0.eq);
        comparison::reference(&r1.eq, &inputs, pair, &reference_base)
            .iter()
            .zip(comparison::reference(
                &r0.eq,
                &inputs,
                pair,
                &reference_base,
            ))
            .map(|(b, a)| b - a)
            .collect()
    };

    let agent_base = comparison::agent_base(&EconWorld::new(
        Arc::clone(&inputs),
        base.0.clone(),
        base.1.clone(),
    ));
    let k = k();
    eprintln!("{k} members per arm");
    let arm = |log: &[Edit], ticks: u32| -> Vec<Member<Vec<f64>>> {
        run(&inputs, &base, &register_priors(), log, 0..k, ticks, |w| {
            comparison::agent(w, pair, &agent_base)
        })
        .unwrap_or_else(|e| panic!("{e:?}"))
    };
    let col =
        |m: &[Member<Vec<f64>>], i: usize| -> Vec<f64> { m.iter().map(|m| m.outcome[i]).collect() };
    let mut flagged = vec![];
    for (label, ticks) in [("short run", SHORT), ("long run", SHOCK + LONG_RUN)] {
        let reference = reference_at(ticks);
        let (baseline, branch) = (arm(&[], ticks), arm(&log, ticks));
        for (o, name) in OUTCOMES.iter().enumerate() {
            let sim = effect(&col(&branch, o), &col(&baseline, o), Seed(7)).interval;
            let r = reference[o];
            let ok = agrees(&sim, r);
            eprintln!(
                "{label} (month {ticks}) {name}: simulated {:+.6e} [{:+.6e}, {:+.6e}] \
                 reference {r:+.6e} ratio {:.3} gap {:+.4} agrees {ok}",
                sim.mean,
                sim.lo,
                sim.hi,
                sim.mean / r,
                (sim.mean - r) / r.abs()
            );
            if ticks == SHOCK + LONG_RUN && !ok {
                flagged.push(*name);
            }
        }
    }
    assert!(
        flagged.is_empty(),
        "long-run effect outside the interval and {BAND} of the reference on {flagged:?}"
    );
}
