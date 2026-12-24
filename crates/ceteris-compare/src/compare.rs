//! A tariff branch against the reference model (design 14.7; ADRs 0581, 0584, 0606 to 0609): the
//! run that `ceteris explain --reference` writes as `reference_comparison` and the app shows as
//! its comparison flag (#1147), one code path so the two cannot disagree.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use ceteris_core::rng::Seed;
use ceteris_econ::edit::tariff_inputs;
use ceteris_econ::ensemble::{Member, run_pair_at};
use ceteris_econ::systems::drift_factors;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::export::write_inputs;
use ceteris_reference::model::Model;
use ceteris_reference::{io as reference_io, solve};
use ceteris_run::effects::effect;
use ceteris_run::ensemble::ParamPrior;
use ceteris_run::{Edit, EditKind};
use ceteris_trade::{Kernel, TradeParams};

use crate::comparison::{
    self, Experiment, LONG_RUN, PAIR_OUTCOMES, Pair, Reading, Row, SHORT_RUN, Solved, checkpoints,
    floor_count, grade,
};

/// ADR 0581: the importer, exporter and tariff group of the branch's own tariff edits, whose
/// outcomes the comparison reads; an error unless they name exactly one.
pub fn tariff_pair(own: &[&Edit]) -> Result<Pair, String> {
    let mut pairs = own
        .iter()
        .filter(|e| e.kind == EditKind::Policy && e.target.starts_with("tariff."))
        .map(|e| {
            let idx: Vec<usize> = e
                .target
                .split('.')
                .skip(1)
                .map(|s| {
                    s.parse()
                        .map_err(|_| format!("bad tariff target {}", e.target))
                })
                .collect::<Result<_, _>>()?;
            match idx[..] {
                [importer, exporter, group] => Ok((importer, exporter, group)),
                _ => Err(format!("bad tariff target {}", e.target)),
            }
        })
        .collect::<Result<Vec<_>, String>>()?;
    pairs.sort_unstable();
    pairs.dedup();
    match pairs[..] {
        [(importer, exporter, group)] => Ok(Pair {
            importer,
            exporter,
            group,
        }),
        [] => Err(
            "--reference compares a tariff (14.7): the branch has no tariff edit of its own".into(),
        ),
        _ => Err(
            "--reference compares the outcomes of one importer, exporter and tariff group \
             (ADR 0581): the branch's own tariff edits name more than one"
                .into(),
        ),
    }
}

/// ADR 0606: the month the comparison's horizons count from, the branch's last edit beyond its
/// baseline, or else `fork`, the month the branch forks at.
pub fn edit_month(baseline_log: &[Edit], branch_log: &[Edit], fork: Option<u32>) -> u32 {
    branch_log
        .iter()
        .filter(|e| !baseline_log.contains(e))
        .map(|e| e.tick)
        .max()
        .or(fork)
        .unwrap_or(0)
}

/// The tariff pair the comparison reads, checked with the rest of its arguments before any
/// member runs: one pair of the branch's own tariff edits inside the inputs, on a calibrated
/// `pack` logs the pack's data state can take, and checkpoints from `edit` inside the month
/// counter.
pub fn check(
    inputs: &EconInputs,
    (baseline_log, branch_log): (&[Edit], &[Edit]),
    edit: u32,
    pack: Option<&Path>,
) -> Result<Pair, String> {
    let own: Vec<&Edit> = branch_log
        .iter()
        .filter(|e| !baseline_log.contains(e))
        .collect();
    let pair = tariff_pair(&own)?;
    pair.check(inputs)?;
    let is_input = |e: &Edit| {
        e.kind == EditKind::Policy
            && ["tariff.", "ntb.", "export_tax."]
                .iter()
                .any(|t| e.target.starts_with(t))
    };
    if pack.is_some()
        && (baseline_log.iter().any(is_input)
            || branch_log.iter().any(|e| e.target.starts_with("ntb.")))
    {
        return Err(
            "--reference on a calibrated pack solves the pack's own data state under the \
             branch's tariffs and export taxes: the baseline must leave these and non-tariff \
             barriers as they are and the branch must leave non-tariff barriers"
                .into(),
        );
    }
    if edit.checked_add(LONG_RUN).is_none() {
        return Err(format!(
            "the branch's last edit at month {edit} puts its checkpoints past the last run month"
        ));
    }
    Ok(pair)
}

/// The reference's baseline and branch equilibria at the drifted fundamentals of run month
/// `month` (ADRs 0594, 0595), the exports written under `dir`: each log's tariff edits in force
/// from the start (14.7) on the run's own inputs, exported and solved cold. A calibrated pack's
/// are [`Experiment`]'s, as the P3 gate solves them.
fn solve_logs(
    inputs: &Arc<EconInputs>,
    base: &(EconParams, TradeParams),
    (baseline_log, branch_log): (&[Edit], &[Edit]),
    month: u32,
    dir: &Path,
) -> Result<[Solved; 2], String> {
    let drift = drift_factors(inputs, &base.0, month);
    let solve_log = |log: &[Edit], name: &str| -> Result<Solved, String> {
        let inp = tariff_inputs(inputs, log).map_err(|e| format!("{e:?}"))?;
        let kernel = Kernel::build(&inp.network, &inp.weight, &inp.wedges, &base.1);
        let dir = dir.join(name);
        write_inputs(&dir, &inp, &kernel, &base.0, &base.1).map_err(|e| e.to_string())?;
        let ref_inputs = ceteris_reference::path::at_drift(&reference_io::load(&dir)?, &drift);
        let model = Model::new(&ref_inputs)?;
        let eq = solve::equilibrium(&model, None, solve::TOL, None)
            .map_err(|e| format!("no equilibrium for {name}: {e}"))?;
        Ok(Solved {
            at_floor: floor_count(&model, &eq),
            eq,
        })
    };
    Ok([
        solve_log(baseline_log, "baseline")?,
        solve_log(branch_log, "branch")?,
    ])
}

/// A member's outcomes at each month read.
type Reads = Vec<(u32, Vec<f64>)>;

/// A branch and its baseline as the comparison runs them.
pub struct Request<'a> {
    /// The run's inputs.
    pub inputs: &'a Arc<EconInputs>,
    /// The run's base parameters.
    pub base: &'a (EconParams, TradeParams),
    /// The register priors drawn per member.
    pub priors: &'a [ParamPrior],
    /// (baseline, branch) edit logs.
    pub logs: (&'a [Edit], &'a [Edit]),
    /// The members' seeds.
    pub seeds: &'a [u64],
    /// The run's last tick, whose gap is reported first.
    pub ticks: u32,
    /// The branch's last edit beyond its baseline, or its fork tick: the horizons count from it.
    pub edit: u32,
    /// [`check`]'s pair.
    pub pair: Pair,
    /// The calibrated pack whose own point the reference is solved at, if any.
    pub pack: Option<&'a Path>,
}

/// The outcomes of the branch's own tariff pair over the world price index of the same state in
/// both models, as the P3 gate reads them (ADR 0581): the gap at the run's last tick, the
/// two-year effect, every checkpoint read, then the graded horizon beside the ten-year figure
/// (ADRs 0606 to 0608), as [`comparison::rows`]. The members run once to the last month read.
/// The reference exports go under `dir/reference`, and each line of the report goes to
/// `say` as it is read.
pub fn run(r: &Request, dir: &Path, say: &mut dyn FnMut(String)) -> Result<Vec<Row>, String> {
    let (inputs, base, pair, edit, ticks) = (r.inputs, r.base, r.pair, r.edit, r.ticks);
    let mut months: Vec<u32> = [ticks, edit + SHORT_RUN]
        .into_iter()
        .chain(checkpoints(edit))
        .collect();
    months.sort_unstable();
    months.dedup();
    let last = *months.last().expect("months are read");
    say(format!("reference: members run to month {last}"));

    let agent_base = comparison::agent_base(&EconWorld::new(
        Arc::clone(inputs),
        base.0.clone(),
        base.1.clone(),
    ));
    let paths = run_pair_at(inputs, base, r.priors, r.logs, r.seeds, &months, |w| {
        comparison::agent(w, pair, &agent_base)
    })
    .map_err(|e| format!("{e:?}"))?;
    let at = |arm: &[Member<Reads>], month: u32, o: usize| -> Vec<f64> {
        arm.iter()
            .filter_map(|m| m.outcome.iter().find(|(t, _)| *t == month))
            .map(|(_, v)| v[o])
            .collect()
    };
    let mut experiment = match r.pack {
        Some(pack) => {
            let shocked = tariff_inputs(inputs, r.logs.1).map_err(|e| format!("{e:?}"))?;
            let dir = dir.join("reference");
            Some(Experiment::new(&dir, pack, &shocked.wedges)?)
        }
        None => None,
    };
    let mut cache: BTreeMap<u32, Vec<Reading>> = BTreeMap::new();
    let mut read = |month: u32, say: &mut dyn FnMut(String)| -> Result<Vec<Reading>, String> {
        if let Some(r) = cache.get(&month) {
            return Ok(r.clone());
        }
        let [s0, s1] = match &mut experiment {
            Some(e) => e.at(&drift_factors(inputs, &base.0, month))?,
            None => {
                let dir = dir.join("reference").join(month.to_string());
                solve_logs(inputs, base, r.logs, month, &dir)?
            }
        };
        // ADR 0585: the wage floor's binds in each equilibrium
        say(format!(
            "wage floor {month}: baseline {} branch {} provinces",
            s0.at_floor, s1.at_floor
        ));
        let (r0, r1) = (s0.eq, s1.eq);
        let rb = comparison::reference_base(&r0);
        let reference: Vec<f64> = comparison::reference(&r1, inputs, pair, &rb)
            .iter()
            .zip(comparison::reference(&r0, inputs, pair, &rb))
            .map(|(b, a)| b - a)
            .collect();
        let readings: Vec<Reading> = (0..PAIR_OUTCOMES.len())
            .map(|o| Reading {
                simulated: effect(
                    &at(&paths.branch, month, o),
                    &at(&paths.baseline, month, o),
                    Seed(1),
                )
                .interval,
                reference: reference[o],
            })
            .collect();
        cache.insert(month, readings.clone());
        Ok(readings)
    };
    let ratio = |r: &Reading| r.ratio().map_or("none".into(), |v| format!("{v:.4}"));
    let show = |say: &mut dyn FnMut(String), label: &str, month: u32, readings: &[Reading]| {
        for (name, r) in PAIR_OUTCOMES.iter().zip(readings) {
            say(format!(
                "{label} {month} {name}: simulated {:+.6e} [{:+.6e}, {:+.6e}] \
                 reference {:+.6e} ratio {} agrees {}",
                r.simulated.mean,
                r.simulated.lo,
                r.simulated.hi,
                r.reference,
                ratio(r),
                r.agrees()
            ));
        }
    };
    let gap = read(ticks, say)?;
    for (name, r) in PAIR_OUTCOMES.iter().zip(&gap) {
        say(format!(
            "reference {name}: {:+.6e} simulated {:+.6e} gap {:+.6e}",
            r.reference,
            r.simulated.mean,
            r.simulated.mean - r.reference
        ));
    }
    let two_year = read(edit + SHORT_RUN, say)?;
    show(say, "two-year", edit + SHORT_RUN, &two_year);
    let graded = grade(edit, |month| {
        let r = read(month, say)?;
        show(say, comparison::horizon::CHECKPOINT, month, &r);
        Ok::<_, String>(r)
    })?;
    let (month, at_graded) = graded.graded();
    let (ten, ten_year) = graded.ten_year();
    let adjusting = graded.still_adjusting();
    let state = if graded.settled {
        "settled"
    } else {
        "cap reached unsettled"
    };
    for (o, name) in PAIR_OUTCOMES.iter().enumerate() {
        say(format!(
            "graded {name}: month {month} ({state}) ratio {} agrees {}, ten-year month {ten} \
             ratio {} agrees {}{}",
            ratio(&at_graded[o]),
            at_graded[o].agrees(),
            ratio(&ten_year[o]),
            ten_year[o].agrees(),
            if adjusting[o] {
                ", still adjusting"
            } else {
                ""
            }
        ));
    }
    Ok(comparison::rows(
        (ticks, &gap),
        (edit + SHORT_RUN, &two_year),
        &graded,
    ))
}
