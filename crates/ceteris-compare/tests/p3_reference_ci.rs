//! P3 gate item 6 on the calibrated CI pack (C4 and J2; RFC 0434, ADRs 0581 to 0585): the
//! tariff experiment (US +25 points on manufactured imports from China) against the reference
//! equilibrium solved from the same data. First the frictionless nesting check from the
//! calibrated steady state, then the frictions-on K = 8 comparison graded at the settled horizon
//! (RFC 0441, ADRs 0606 to 0608), with month 48 (the short run) and the ten-year checkpoint
//! reported. Every pass number was fixed in an RFC before the run it grades; the reference is
//! solved at the drifted fundamentals of each tick read (RFC 0437, ADRs 0594, 0595).
//!
//! Needs `CETERIS_PACK` set to the calibrated CI pack (`scripts/pack-ci.sh`) or the calibrated
//! full pack (with `P3_GATE_K=32`); skips without it. Run with `--release`.

#[path = "../../ceteris-calibrate/tests/common/data.rs"]
mod data;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ceteris_calibrate::benchmark;
use ceteris_calibrate::shock;
use ceteris_compare::comparison::{
    self, BAND, CAP, Experiment, NESTING_TOL, OUTCOMES, Pair, Reading, SHORT_RUN, checkpoints,
    grade, nests,
};
use ceteris_core::rng::Seed;
use ceteris_core::sim::Sim;
use ceteris_econ::edit::tariff_inputs;
use ceteris_econ::ensemble::{Member, run_pair_at};
use ceteris_econ::systems::{SEED, drift_factors, schedule};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_run::effects::effect;
use ceteris_run::ensemble::register_priors;
use ceteris_run::{Edit, EditKind, EditOp, EditSource};
use tempfile::TempDir;

/// Month of the tariff edit, as gate item 3.
const SHOCK: u32 = 24;
/// The short run, two years after the edit, gate item 3's horizon.
const SHORT: u32 = SHOCK + SHORT_RUN;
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
    data::dir("CETERIS_PACK", "the calibrated CI pack")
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
    let solved = Experiment::new(tmp.path(), &dir, &worlds[1].inputs().wedges.tariff)
        .and_then(|mut e| e.at(&drift))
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

/// The reference pair alone, at every month the comparison can read (#1702): minutes where the
/// comparison takes hours, so a pack whose reference does not solve shows before the members run.
/// Prints the countries whose fixed factor grows most, and each month the least employed one.
#[test]
#[ignore = "the comparison below solves the same references; run before it on a new full pack"]
fn the_reference_solves_at_every_month_read() {
    let Some(dir) = pack() else { return };
    let pair = pair(&dir);
    let graph = Pack::load(&dir, &TransportParams::default()).unwrap();
    let inputs = EconInputs::from_pack(&graph, &dir).unwrap();
    let rate = f64::from(
        inputs
            .wedges
            .rate(pair.importer, pair.exporter, MANUFACTURED),
    );
    let shocked = tariff_inputs(&inputs, &[tariff(pair, rate + RISE)]).unwrap();
    let tmp = TempDir::new().unwrap();
    let mut experiment =
        Experiment::new(tmp.path(), &dir, &shocked.wedges.tariff).unwrap_or_else(|e| panic!("{e}"));
    let codes = benchmark::codes(&dir).unwrap();
    let drift = |month| drift_factors(&inputs, &EconParams::default(), month);
    let country = |c: usize, month| {
        let ([a, phi], s_l) = (drift(month)[c], inputs.countries.s_l[c]);
        format!(
            "{c} {} (alpha {:.3}, phi {phi:.4}, s_L {s_l:.3})",
            codes[c],
            a / phi
        )
    };
    let last = drift(CAP);
    let mut by_phi: Vec<usize> = (0..codes.len()).collect();
    by_phi.sort_by(|&a, &b| last[b][1].total_cmp(&last[a][1]));
    for &c in by_phi.iter().take(5) {
        eprintln!("largest phi at month {CAP}: country {}", country(c, CAP));
    }
    for month in std::iter::once(SHORT).chain(checkpoints(SHOCK)) {
        let start = std::time::Instant::now();
        let [r0, r1] = experiment
            .at(&drift(month))
            .unwrap_or_else(|e| panic!("month {month}: {e}"));
        let base = comparison::reference_base(&r0.eq);
        let effect: Vec<String> = comparison::reference(&r1.eq, &inputs, pair, &base)
            .iter()
            .zip(comparison::reference(&r0.eq, &inputs, pair, &base))
            .map(|(b, a)| format!("{:+.6e}", b - a))
            .collect();
        eprintln!(
            "month {month}: residuals {:.1e} {:.1e}, floors {} {}, effects {}, {:.0} s",
            r0.eq.info.residual,
            r1.eq.info.residual,
            r0.at_floor,
            r1.at_floor,
            effect.join(" "),
            start.elapsed().as_secs_f64()
        );
        let base = &experiment.baseline;
        let (mut employed, mut natural) = (vec![0.0; codes.len()], vec![0.0; codes.len()]);
        for (e, l) in r0.eq.employment.iter().enumerate() {
            employed[base.province_country[base.ent_province[e]]] += l;
        }
        for (p, n) in base.employed_supply().iter().enumerate() {
            natural[base.province_country[p]] += n;
        }
        let share = |c: usize| employed[c] / natural[c];
        let least = (0..codes.len())
            .filter(|&c| natural[c] > 0.0)
            .min_by(|&a, &b| share(a).total_cmp(&share(b)))
            .unwrap();
        eprintln!(
            "month {month}: least employed, {:.3e} of natural: country {}",
            share(least),
            country(least, month)
        );
    }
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

/// A member's outcomes at each month read.
type Reads = Vec<(u32, Vec<f64>)>;

/// ADRs 0582, 0584, 0585 and 0606 to 0608: frictions on, K members under CRN, the effect at
/// month 48 and at the ten-year checkpoint (reported), graded at the settled horizon against the
/// reference effect; every checkpoint read is printed.
#[test]
fn tariff_agrees_with_the_reference_at_the_settled_horizon_on_the_ci_pack() {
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
    let mut experiment =
        Experiment::new(tmp.path(), &dir, &shocked.wedges.tariff).unwrap_or_else(|e| panic!("{e}"));
    let mut reference_at = |ticks: u32| -> Vec<f64> {
        let [r0, r1] = experiment
            .at(&drift_factors(&inputs, &base.0, ticks))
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
    // the members run once to the cap, read at the short run and every checkpoint
    let months: Vec<u32> = std::iter::once(SHORT).chain(checkpoints(SHOCK)).collect();
    let seeds: Vec<u64> = (0..k).collect();
    let paths = run_pair_at(
        &inputs,
        &base,
        &register_priors(),
        (&[], &log),
        &seeds,
        &months,
        |w| comparison::agent(w, pair, &agent_base),
    )
    .unwrap_or_else(|e| panic!("{e:?}"));
    let col = |m: &[Member<Reads>], month: u32, i: usize| -> Vec<f64> {
        m.iter()
            .map(|m| {
                let (_, v) = m.outcome.iter().find(|(t, _)| *t == month).unwrap();
                v[i]
            })
            .collect()
    };
    let mut read = |month: u32| -> Result<Vec<Reading>, ()> {
        let reference = reference_at(month);
        Ok(OUTCOMES
            .iter()
            .enumerate()
            .map(|(o, name)| {
                let simulated = effect(
                    &col(&paths.branch, month, o),
                    &col(&paths.baseline, month, o),
                    Seed(7),
                )
                .interval;
                let r = Reading {
                    simulated,
                    reference: reference[o],
                };
                eprintln!(
                    "month {month} {name}: simulated {:+.6e} [{:+.6e}, {:+.6e}] reference \
                     {:+.6e} ratio {} gap {:+.4} agrees {}",
                    simulated.mean,
                    simulated.lo,
                    simulated.hi,
                    r.reference,
                    r.ratio().map_or("none".into(), |v| format!("{v:.4}")),
                    (simulated.mean - r.reference) / r.reference.abs(),
                    r.agrees()
                );
                r
            })
            .collect())
    };
    eprintln!("short run (month {SHORT}), reported with no criterion:");
    read(SHORT).unwrap();
    let graded = grade(SHOCK, read).unwrap();
    let (ten, ten_year) = graded.ten_year();
    let (month, at) = graded.graded();
    eprintln!(
        "graded at month {month} ({}); ten-year checkpoint month {ten}",
        if graded.settled {
            "settled"
        } else {
            "cap reached unsettled"
        }
    );
    let mut flagged = vec![];
    for (o, name) in OUTCOMES.iter().enumerate() {
        let ratio = |r: &Reading| r.ratio().map_or("none".into(), |v| format!("{v:.4}"));
        eprintln!(
            "{name}: ten-year ratio {} graded ratio {} agrees {}{}",
            ratio(&ten_year[o]),
            ratio(&at[o]),
            at[o].agrees(),
            if graded.still_adjusting()[o] {
                ", still adjusting at the ten-year mark"
            } else {
                ""
            }
        );
        if !at[o].agrees() {
            flagged.push(*name);
        }
    }
    assert!(
        flagged.is_empty(),
        "effect at the graded horizon (month {month}) outside the interval and {BAND} of the \
         reference on {flagged:?}"
    );
}
