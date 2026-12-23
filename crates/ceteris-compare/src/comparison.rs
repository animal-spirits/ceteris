//! The tariff experiment against the reference equilibrium (design 14.7; RFC 0434, ADRs 0581 to
//! 0585): the J2 outcomes over the world price index in both models, the reference's two
//! equilibria solved at a calibrated pack's own point, the agreement test that raises the 14.7
//! flag, and the settled horizon it is graded at (RFC 0441, ADRs 0606 to 0608).

use std::path::Path;

use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::export::write_inputs;
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_reference::continuation;
use ceteris_reference::io;
use ceteris_reference::model::{self, Model};
use ceteris_reference::path;
use ceteris_reference::solve::{Equilibrium, TOL};
use ceteris_run::effects::Interval;
use ceteris_trade::{Kernel, TradeParams};

use ceteris_calibrate::{StorageMode, write};
use ceteris_econ_io::PackInputs;

/// Months after the edit of the short-run effect, reported (ADRs 0582, 0608).
pub const SHORT_RUN: u32 = 24;
/// P195: months after the edit of the ten-year effect, reported, and of the settled horizon's
/// first checkpoint (ADRs 0582, 0606).
pub const LONG_RUN: u32 = 120;
/// P200: months between the settled horizon's checkpoints (ADR 0606).
pub const SPACING: u32 = 60;
/// P201: largest move of a settled ratio since the previous checkpoint (ADR 0607).
pub const SETTLE_TOL: f64 = BAND / 4.0;
/// P202: least distance of a settled ratio from each band edge, in its last moves (ADR 0607).
pub const EDGE_MARGIN: f64 = 1.54;
/// P203: run month at which an unsettled comparison is graded (ADR 0606).
pub const CAP: u32 = 504;
/// P196: largest relative miss of the frictionless effect against the reference's (ADR 0583).
pub const NESTING_TOL: f64 = 0.10;
/// P197: largest relative gap, signs agreeing, before an outcome is flagged (ADR 0584).
pub const BAND: f64 = 0.125;

/// The compared outcomes, in [`agent`] and [`reference`] order (ADR 0581).
pub const OUTCOMES: [&str; 5] = [
    "us_manufacturing_output",
    "china_manufacturing_output",
    "china_to_us_manufactured_flow",
    "us_manufactured_price",
    "mean_wage",
];

/// [`OUTCOMES`] named for any [`Pair`], in the same order: the outcomes `ceteris explain
/// --reference` reads for the branch's own tariff pair.
pub const PAIR_OUTCOMES: [&str; 5] = [
    "importer_output",
    "exporter_output",
    "exporter_to_importer_flow",
    "importer_price",
    "mean_wage",
];

/// The importer, the exporter and the tariff group of the experiment, by index.
#[derive(Clone, Copy, Debug)]
pub struct Pair {
    /// The country that raises the tariff.
    pub importer: usize,
    /// The country whose goods it falls on.
    pub exporter: usize,
    /// The tariff group of those goods.
    pub group: usize,
}

impl Pair {
    /// An error unless the importer and exporter are countries of `inp` and the group
    /// holds a traded good, whose outcomes the comparison reads.
    pub fn check(self, inp: &EconInputs) -> Result<(), String> {
        let n = inp.n_countries();
        if self.importer >= n || self.exporter >= n {
            return Err(format!(
                "the tariff names country {} or {}, of {n} countries",
                self.importer, self.exporter
            ));
        }
        if goods(inp, self.group).is_empty() {
            return Err(format!(
                "tariff group {} has no traded good, whose outcomes the comparison reads",
                self.group
            ));
        }
        Ok(())
    }
}

/// The base state's posted prices over its world price index, at which output is valued.
pub struct Base(pub Vec<f64>);

fn goods(inp: &EconInputs, group: usize) -> Vec<usize> {
    (0..inp.goods.traded)
        .filter(|&g| inp.goods.tariff_group(g) == group)
        .collect()
}

fn provinces(inp: &EconInputs, c: usize) -> impl Iterator<Item = usize> + '_ {
    (0..inp.n_provinces()).filter(move |&i| inp.country_of(i) == c)
}

/// The outcomes from per-cell supply, a buyer price per cell, the pair flows and the wages, all
/// over the world price index of their own state.
#[allow(clippy::too_many_arguments)]
fn outcomes(
    inp: &EconInputs,
    pair: Pair,
    base: &Base,
    supply: impl Fn(usize) -> f64,
    buyer: impl Fn(usize) -> f64,
    pair_value: &[f64],
    wage: &[f64],
    index: f64,
) -> Vec<f64> {
    let (ng, nc) = (inp.n_goods(), inp.n_countries());
    let group = goods(inp, pair.group);
    let output = |c: usize| -> f64 {
        provinces(inp, c)
            .flat_map(|i| group.iter().map(move |&g| i * ng + g))
            .map(|k| supply(k) * base.0[k])
            .filter(|v| v.is_finite())
            .sum()
    };
    let flow: f64 = group
        .iter()
        .map(|&g| pair_value[(pair.exporter * nc + pair.importer) * ng + g])
        .sum::<f64>()
        / index;
    let (mut num, mut den) = (0.0, 0.0);
    for i in provinces(inp, pair.importer) {
        let pop = inp.provinces.population[i];
        for &g in &group {
            let q = buyer(i * ng + g);
            if q.is_finite() && q > 0.0 {
                num += pop * libm::log(q / index);
                den += pop;
            }
        }
    }
    let n = wage.len() as f64;
    vec![
        output(pair.importer),
        output(pair.exporter),
        flow,
        num / den,
        wage.iter().sum::<f64>() / n / index,
    ]
}

/// The base prices of the agent model: `w`'s posted prices over its world price index.
pub fn agent_base(w: &EconWorld) -> Base {
    let index = w.world_price_index();
    Base(w.markets.price.iter().map(|p| p / index).collect())
}

/// The outcomes of an agent world; the flow is the mean over the flow window.
pub fn agent(w: &EconWorld, pair: Pair, base: &Base) -> Vec<f64> {
    let mean = w.scratch.flows.mean();
    outcomes(
        w.inputs(),
        pair,
        base,
        |k| w.markets.supply[k],
        |k| w.price_index[k],
        &mean.pair_value,
        &w.wage,
        w.world_price_index(),
    )
}

/// The base prices of the reference: the equilibrium's posted prices over its index.
pub fn reference_base(eq: &Equilibrium) -> Base {
    Base(eq.price.data.iter().map(|p| p / eq.price_index).collect())
}

/// The outcomes of a reference equilibrium of `inp` (the world whose export it solved).
pub fn reference(eq: &Equilibrium, inp: &EconInputs, pair: Pair, base: &Base) -> Vec<f64> {
    outcomes(
        inp,
        pair,
        base,
        |k| eq.supply.data[k],
        |k| eq.consumer_price.data[k],
        &eq.flows_by_country_pair_good,
        &eq.wage,
        eq.price_index,
    )
}

/// A reference equilibrium and the number of provinces whose wage is at its floor (ADR 0585).
pub struct Solved {
    /// The equilibrium.
    pub eq: Equilibrium,
    /// The provinces whose wage is at its floor.
    pub at_floor: usize,
}

fn export(
    dir: &Path,
    inputs: &EconInputs,
    params: &EconParams,
    trade: &TradeParams,
) -> Result<io::Inputs, String> {
    let kernel = Kernel::build(&inputs.network, &inputs.weight, &inputs.wedges, trade);
    write_inputs(dir, inputs, &kernel, params, trade).map_err(|e| e.to_string())?;
    io::load(dir)
}

/// The number of provinces of `m` whose real wage is at its floor in `eq` (ADR 0585).
pub fn floor_count(m: &Model, eq: &Equilibrium) -> usize {
    let s = model::evaluate(&eq.x, m, &m.inp.ent_a);
    (0..m.inp.n_provinces())
        .filter(|&p| libm::log(s.wage[p]) - m.ln_floor[p] - libm::log(s.consumer_index[p]) <= 1e-9)
        .count()
}

/// First homotopy step from one solved reference economy to a near one: the next month's drift,
/// or the baseline's tariffs to the branch's.
const NEAR_STEP: f64 = 0.25;

/// The tariff experiment's reference on a calibrated pack, solved month by month
/// ([`Experiment::at`]).
pub struct Experiment {
    /// The calibrated pack's own economy, undrifted.
    pub baseline: io::Inputs,
    /// The same with the branch's duties and kernel weights.
    pub branch: io::Inputs,
    /// The last baseline solved, or the start of the first, and its root.
    from: (io::Inputs, Vec<f64>),
    first: f64,
}

impl Experiment {
    /// The baseline alone at `drift`, `x` its root where one is given (temporary, #1702).
    pub fn baseline_at(
        &mut self,
        drift: &[[f64; 2]],
        x: Option<Vec<f64>>,
    ) -> Result<Vec<f64>, String> {
        let baseline = path::at_drift(&self.baseline, drift);
        let x = match x {
            Some(x) => x,
            None => {
                let (from, x0) = &self.from;
                let mut say = |line: &str| eprintln!("{line}");
                continuation::equilibrium(
                    from,
                    &baseline,
                    Some(x0),
                    self.first,
                    TOL,
                    None,
                    &mut say,
                )
                .map_err(|e| e.to_string())?
                .x
            }
        };
        self.from = (baseline, x.clone());
        self.first = NEAR_STEP;
        Ok(x)
    }

    /// The reference economies of a calibrated `pack` without and with the tariffs `tariff`
    /// (`wedges.tariff` of the shocked world): the baseline at the calibration's own point,
    /// border friction and distance cost ([`write::read_reference`] of the pack's data state,
    /// exported as `ceteris export --pack` does under the calibration's storage), the branch the
    /// same inputs with the duties and kernel weights of the data state under `tariff`. The
    /// exports are written under `dir`.
    pub fn new(dir: &Path, pack: &Path, tariff: &[f32]) -> Result<Experiment, String> {
        let graph = Pack::load(pack, &TransportParams::default()).map_err(|e| e.to_string())?;
        let calibrated = EconInputs::from_pack(&graph, pack).map_err(|e| e.to_string())?;
        let storage = if calibrated.re_storage {
            StorageMode::Re
        } else if calibrated.storage {
            StorageMode::On
        } else {
            StorageMode::Off
        };
        let data = EconInputs::from_pack_data(&graph, pack).map_err(|e| e.to_string())?;
        if data.wedges.tariff.len() != tariff.len() {
            return Err("the branch's tariffs are not the pack's".into());
        }
        let mut shocked = data.clone();
        shocked.wedges.tariff = tariff.to_vec();
        let trade = ceteris_calibrate::pack_trade(&data, storage)?;
        let params = EconParams::default();
        let (b, s) = (dir.join("baseline"), dir.join("branch"));
        let (base_io, branch_io) = (
            export(&b, &data, &params, &trade)?,
            export(&s, &shocked, &params, &trade)?,
        );
        let (c0, c1) = (&base_io.crossing, &branch_io.crossing);
        let same = [
            ("good", c0.good == c1.good),
            ("row", c0.row == c1.row),
            ("col", c0.col == c1.col),
            ("inv_loss", c0.inv_loss == c1.inv_loss),
            ("lag", c0.lag == c1.lag),
        ];
        if let Some((field, _)) = same.iter().find(|(_, s)| !s) {
            return Err(format!(
                "the branch differs from the baseline in more than its tariffs: crossing {field}"
            ));
        }
        let (calibrated, x) =
            write::read_reference(pack, &base_io, &write::read_pack_provinces(&b)?)?;
        // the calibration scales each crossing's k by factors of its good and pair alone (border
        // friction, distance), so the tariff's change to k (route choice prices the duty) carries
        // over as a ratio; base prices and Gamma stay the calibration's, as in the agent model
        let mut shocked = calibrated.clone();
        shocked.crossing.inv_duty.clone_from(&c1.inv_duty);
        for (j, k) in shocked.crossing.k.iter_mut().enumerate() {
            if c0.k[j] != c1.k[j] {
                if c0.k[j] == 0.0 {
                    return Err(format!("crossing {j}: k opens from 0 under the tariff"));
                }
                *k *= c1.k[j] / c0.k[j];
            }
        }
        // the calibration clears every market with employment at the natural rate, so with its
        // floors slack its own prices and wages are a root: every solve continues from there
        let m = Model::new(&calibrated)?;
        let shift = libm::log(model::evaluate(&x, &m, &calibrated.ent_a).index);
        let x: Vec<f64> = x.iter().map(|v| v - shift).collect();
        let start = continuation::with_slack_floors(&calibrated, &x)?;
        let off = model::max_abs(&model::residual(&x, &Model::new(&start)?));
        eprintln!("reference: the calibration's own point has residual {off:.3e}");
        Ok(Experiment {
            baseline: calibrated,
            branch: shocked,
            from: (start, x),
            first: continuation::FIRST_STEP,
        })
    }

    /// The baseline's and the branch's equilibria at the drifted fundamentals of the tick read,
    /// `drift` being each country's multipliers [A, L0] there (`systems::drift_factors`, ADRs
    /// 0594, 0595): the baseline by continuation from the last one solved, the first from the
    /// calibration's own point, and the branch from the baseline. An error names the stop.
    pub fn at(&mut self, drift: &[[f64; 2]]) -> Result<[Solved; 2], String> {
        if drift.len() != self.baseline.n_countries() {
            return Err("the drift multipliers are not the pack's countries".into());
        }
        let baseline = path::at_drift(&self.baseline, drift);
        let branch = path::at_drift(&self.branch, drift);
        // the solves' progress goes to stderr, so a failed solve shows where it stopped (#1037)
        let solve = |from: &io::Inputs, x: &[f64], to: &io::Inputs, first: f64, arm: &str| {
            let eq = continuation::equilibrium(from, to, Some(x), first, TOL, None, &mut |line| {
                eprintln!("reference {arm}: {line}")
            })
            .map_err(|e| format!("no reference equilibrium for the {arm}: {e}"))?;
            Ok::<_, String>(Solved {
                at_floor: floor_count(&Model::new(to)?, &eq),
                eq,
            })
        };
        let e0 = solve(
            &self.from.0,
            &self.from.1,
            &baseline,
            self.first,
            "baseline",
        )?;
        let e1 = solve(&baseline, &e0.eq.x, &branch, NEAR_STEP, "branch")?;
        self.from = (baseline, e0.eq.x.clone());
        self.first = NEAR_STEP;
        Ok([e0, e1])
    }
}

/// ADR 0583: the frictionless effect within [`NESTING_TOL`] of the reference's.
pub fn nests(simulated: f64, reference: f64) -> bool {
    (simulated - reference).abs() <= NESTING_TOL * reference.abs()
}

/// ADR 0584: the reference effect in the simulated interval, or the signs agreeing and the gap
/// within [`BAND`] of the reference effect. An outcome that fails is flagged.
pub fn agrees(simulated: &Interval, reference: f64) -> bool {
    let inside = simulated.lo <= reference && reference <= simulated.hi;
    let same_sign = simulated.mean.signum() == reference.signum();
    inside || (same_sign && (simulated.mean - reference).abs() <= BAND * reference.abs())
}

/// One outcome at one checkpoint: the simulated paired effect's interval and the reference's.
#[derive(Clone, Copy, Debug)]
pub struct Reading {
    /// The simulated paired effect's interval.
    pub simulated: Interval,
    /// The reference effect.
    pub reference: f64,
}

impl Reading {
    /// The ensemble mean paired effect over the reference effect; none for a zero reference.
    pub fn ratio(&self) -> Option<f64> {
        (self.reference != 0.0).then(|| self.simulated.mean / self.reference)
    }

    /// ADR 0584's verdict.
    pub fn agrees(&self) -> bool {
        agrees(&self.simulated, self.reference)
    }
}

/// ADR 0606: the run months read for a branch whose last edit beyond its baseline (or fork tick)
/// is `edit`: the P195 checkpoint's predecessor, read for the settledness test only, then every
/// checkpoint, each [`SPACING`] after the last, up to the cap.
pub fn checkpoints(edit: u32) -> Vec<u32> {
    let first = edit + LONG_RUN;
    let cap = CAP.max(first);
    let mut months = vec![first - SPACING];
    months.extend((first..cap).step_by(SPACING as usize));
    months.push(cap);
    months
}

/// ADR 0607: an outcome has settled at `now` when its ratio moved by at most [`SETTLE_TOL`]
/// since `prev` and lies at least [`EDGE_MARGIN`] times that move from each band edge; without
/// a ratio at either, when ADR 0584's verdict is the same at both.
pub fn settled(prev: &Reading, now: &Reading) -> bool {
    match (prev.ratio(), now.ratio()) {
        (Some(a), Some(b)) => {
            let moved = (b - a).abs();
            let edge = (b - (1.0 - BAND)).abs().min((b - (1.0 + BAND)).abs());
            moved <= SETTLE_TOL && edge >= EDGE_MARGIN * moved
        }
        _ => prev.agrees() == now.agrees(),
    }
}

/// The comparison read along [`checkpoints`] (ADRs 0606, 0608).
#[derive(Debug)]
pub struct Graded {
    /// Every month read, the predecessor first, with each outcome's reading; the last is the
    /// graded horizon.
    pub reads: Vec<(u32, Vec<Reading>)>,
    /// Whether every outcome settled there; false when the cap was reached unsettled.
    pub settled: bool,
}

impl Graded {
    /// The graded horizon and its readings.
    pub fn graded(&self) -> (u32, &[Reading]) {
        let (month, r) = self.reads.last().expect("a graded comparison has reads");
        (*month, r)
    }

    /// The P195 checkpoint and its readings, the ten-year effect.
    pub fn ten_year(&self) -> (u32, &[Reading]) {
        let (month, r) = &self.reads[1];
        (*month, r)
    }

    /// ADR 0608: per outcome, whether it agrees at the graded horizon but not at the P195
    /// checkpoint, "still adjusting" at the ten-year mark.
    pub fn still_adjusting(&self) -> Vec<bool> {
        let (_, graded) = self.graded();
        let (_, ten) = self.ten_year();
        graded
            .iter()
            .zip(ten)
            .map(|(g, t)| g.agrees() && !t.agrees())
            .collect()
    }
}

/// ADR 0606: reads the comparison at each of `edit`'s [`checkpoints`] in order, `read` giving
/// each outcome's reading at a run month, and stops at the first checkpoint where every outcome
/// has [`settled`], or at the cap.
pub fn grade<E>(
    edit: u32,
    mut read: impl FnMut(u32) -> Result<Vec<Reading>, E>,
) -> Result<Graded, E> {
    let months = checkpoints(edit);
    let mut reads = vec![(months[0], read(months[0])?)];
    for &month in &months[1..] {
        let now = read(month)?;
        let prev = &reads.last().expect("the predecessor is read").1;
        let done = prev.iter().zip(&now).all(|(p, n)| settled(p, n));
        reads.push((month, now));
        if done {
            return Ok(Graded {
                reads,
                settled: true,
            });
        }
    }
    Ok(Graded {
        reads,
        settled: false,
    })
}

/// The horizons of a [`Row`] (ADR 0609), in the table's order.
pub mod horizon {
    /// The run's last tick.
    pub const LAST_TICK: &str = "last_tick";
    /// The two-year effect.
    pub const TWO_YEAR: &str = "two_year";
    /// The P195 checkpoint's predecessor, read for the settledness test only.
    pub const PREDECESSOR: &str = "predecessor";
    /// A checkpoint the grading read.
    pub const CHECKPOINT: &str = "checkpoint";
    /// The P195 checkpoint, the ten-year effect.
    pub const TEN_YEAR: &str = "ten_year";
    /// The graded horizon, where every outcome settled.
    pub const GRADED: &str = "graded";
    /// The graded horizon when the cap was reached unsettled (ADR 0608).
    pub const CAP_UNSETTLED: &str = "cap_unsettled";
}

/// The verdicts of a [`Row`] (ADRs 0584, 0608).
pub mod verdict {
    /// The outcome agrees with the reference.
    pub const AGREES: &str = "agrees";
    /// The outcome does not agree.
    pub const FLAGGED: &str = "flagged";
    /// At the ten-year mark, an outcome that agrees at the graded horizon but not there.
    pub const STILL_ADJUSTING: &str = "still_adjusting";
}

/// One row of the `reference_comparison` table (ADR 0609): an outcome's reading at one month
/// of the comparison, with the horizon it reads for and ADR 0584's verdict there.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    /// The outcome's name.
    pub outcome: &'static str,
    /// `last_tick`, `two_year`, `predecessor`, `checkpoint`, `ten_year`, then `graded`, or
    /// `cap_unsettled` when the cap was reached unsettled (ADR 0608).
    pub horizon: &'static str,
    /// The month of the comparison read.
    pub month: u32,
    /// The outcome's reading at that month.
    pub reading: Reading,
    /// `agrees` or `flagged` (ADR 0584); the ten-year row of an outcome that agrees at the graded
    /// horizon but not there reads `still_adjusting` (ADR 0608).
    pub verdict: &'static str,
}

/// ADR 0609: the comparison's report as rows, horizon by horizon, each with every outcome in
/// [`PAIR_OUTCOMES`] order: the run's last tick, the two-year effect, every month the grading
/// read, then the ten-year and graded horizons.
pub fn rows(last: (u32, &[Reading]), two_year: (u32, &[Reading]), graded: &Graded) -> Vec<Row> {
    let verdict = |r: &Reading| {
        if r.agrees() {
            verdict::AGREES
        } else {
            verdict::FLAGGED
        }
    };
    let adjusting = &graded.still_adjusting();
    let (ten, ten_year) = graded.ten_year();
    let (month, at) = graded.graded();
    let mut horizons = vec![(horizon::LAST_TICK, last), (horizon::TWO_YEAR, two_year)];
    for (i, (m, r)) in graded.reads.iter().enumerate() {
        let label = if i == 0 {
            horizon::PREDECESSOR
        } else {
            horizon::CHECKPOINT
        };
        horizons.push((label, (*m, r.as_slice())));
    }
    horizons.push((horizon::TEN_YEAR, (ten, ten_year)));
    let label = if graded.settled {
        horizon::GRADED
    } else {
        horizon::CAP_UNSETTLED
    };
    horizons.push((label, (month, at)));
    horizons
        .into_iter()
        .flat_map(|(horizon, (month, readings))| {
            PAIR_OUTCOMES
                .iter()
                .zip(readings)
                .enumerate()
                .map(move |(o, (outcome, r))| Row {
                    outcome,
                    horizon,
                    month,
                    reading: *r,
                    verdict: if horizon == horizon::TEN_YEAR && adjusting[o] {
                        verdict::STILL_ADJUSTING
                    } else {
                        verdict(r)
                    },
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn interval(mean: f64, lo: f64, hi: f64) -> Interval {
        Interval { mean, lo, hi }
    }

    #[test]
    fn agreement_takes_the_interval_or_the_band_with_the_sign() {
        assert!(agrees(&interval(1.0, 0.9, 1.1), 1.05));
        assert!(agrees(&interval(1.0, 0.99, 1.01), 1.12));
        assert!(!agrees(&interval(1.0, 0.99, 1.01), 1.2));
        assert!(agrees(&interval(-1e-9, -1e-6, 1e-6), 2e-9));
        assert!(!agrees(&interval(-0.1, -0.11, -0.09), 0.1));
    }

    #[test]
    fn nesting_is_relative_to_the_reference() {
        assert!(nests(1.09, 1.0));
        assert!(!nests(1.11, 1.0));
        assert!(!nests(1e-3, 0.0));
    }

    fn path(edit: u32, ratio: impl Fn(u32) -> f64) -> Graded {
        grade::<()>(edit, |m| {
            let r = ratio(m);
            Ok(vec![Reading {
                simulated: interval(r, r - 0.01, r + 0.01),
                reference: 1.0,
            }])
        })
        .unwrap()
    }

    fn months(g: &Graded) -> Vec<u32> {
        g.reads.iter().map(|(m, _)| *m).collect()
    }

    #[test]
    fn checkpoints_run_from_the_edit_to_the_cap() {
        assert_eq!(checkpoints(24), [84, 144, 204, 264, 324, 384, 444, 504]);
        assert_eq!(checkpoints(0), [60, 120, 180, 240, 300, 360, 420, 480, 504]);
        assert_eq!(checkpoints(400), [460, 520]);
    }

    #[test]
    fn geometric_decay_settles_at_the_expected_checkpoint() {
        // the slowest decay the CI pack shows (RFC 0441): moves 0.0715, 0.0435, then 0.0264
        let g = path(24, |m| 1.0 + 0.3 * libm::exp(-0.0083 * f64::from(m - 24)));
        assert!(g.settled);
        assert_eq!(months(&g), [84, 144, 204, 264]);
        assert_eq!(g.graded().0, 264);
        assert_eq!(g.ten_year().0, 144);
    }

    #[test]
    fn a_path_still_moving_is_graded_at_the_cap_unsettled() {
        let g = path(24, |m| 0.5 + 0.002 * f64::from(m));
        assert!(!g.settled);
        assert_eq!(g.graded().0, CAP);
        assert_eq!(months(&g).len(), checkpoints(24).len());
    }

    #[test]
    fn a_constant_ratio_on_a_band_edge_settles() {
        let g = path(24, |_| 1.0 + BAND);
        assert!(g.settled);
        assert_eq!(g.graded().0, 144);
    }

    #[test]
    fn a_zero_reference_settles_when_its_verdict_repeats() {
        let zero = |lo: f64, hi: f64| Reading {
            simulated: interval((lo + hi) / 2.0, lo, hi),
            reference: 0.0,
        };
        // agrees at 84, not at 144 (the interval leaves zero), not at 204: settles at 204
        let g = grade::<()>(24, |m| {
            Ok(vec![match m {
                84 => zero(-1.0, 1.0),
                _ => zero(0.5, 1.5),
            }])
        })
        .unwrap();
        assert!(g.settled);
        assert_eq!(g.graded().0, 204);
        assert!(!g.graded().1[0].agrees());
        let same = grade::<()>(24, |_| Ok(vec![zero(-1.0, 1.0)])).unwrap();
        assert_eq!(same.graded().0, 144);
        assert!(same.graded().1[0].ratio().is_none());
    }

    #[test]
    fn still_adjusting_marks_agreement_reached_after_ten_years() {
        let g = path(24, |m| 1.0 + 0.3 * libm::exp(-0.0083 * f64::from(m - 24)));
        // 1.11 at month 144 is inside the band (agrees), so not still adjusting
        assert_eq!(g.still_adjusting(), [false]);
        let late = path(24, |m| match m {
            84 => 1.6,
            144 => 1.4,
            _ => 1.0,
        });
        assert_eq!(late.graded().0, 264);
        assert_eq!(late.still_adjusting(), [true]);
    }

    #[test]
    fn rows_report_each_horizon_with_its_verdict() {
        // outcome 0 agrees throughout; outcome 1 closes from 1.6 to 1.0 by month 264, so it is
        // still adjusting at ten years; outcome 2 is flagged at every checkpoint
        let reading = |r: f64| Reading {
            simulated: interval(r, r - 0.01, r + 0.01),
            reference: 1.0,
        };
        let g = grade::<()>(24, |m| {
            let closing = match m {
                84 => 1.6,
                144 => 1.4,
                204 => 1.2,
                _ => 1.0,
            };
            Ok([1.0, closing, 2.0].map(reading).to_vec())
        })
        .unwrap();
        let (last, two) = ([reading(1.0); 3], [reading(3.0); 3]);
        let rows = rows((30, &last), (48, &two), &g);
        let pick = |horizon: &str, o: usize| {
            rows.iter()
                .filter(|r| r.horizon == horizon && r.outcome == PAIR_OUTCOMES[o])
                .map(|r| (r.month, r.verdict))
                .collect::<Vec<_>>()
        };
        assert_eq!(months(&g), [84, 144, 204, 264, 324]);
        assert_eq!(pick("last_tick", 0), [(30, "agrees")]);
        assert_eq!(pick("two_year", 0), [(48, "flagged")]);
        assert_eq!(pick("predecessor", 1), [(84, "flagged")]);
        assert_eq!(pick("checkpoint", 2).len(), 4);
        assert_eq!(pick("ten_year", 0), [(144, "agrees")]);
        assert_eq!(pick("ten_year", 1), [(144, "still_adjusting")]);
        assert_eq!(pick("ten_year", 2), [(144, "flagged")]);
        assert_eq!(pick("graded", 1), [(324, "agrees")]);
        assert_eq!(pick("graded", 2), [(324, "flagged")]);
        assert_eq!(rows.len(), 3 * (2 + 5 + 2));
        // a comparison still moving at the cap is graded there and says so
        let moving = path(24, |m| if (m / 60) % 2 == 0 { 1.0 } else { 1.1 });
        let one = [reading(1.0)];
        let rows = super::rows((30, &one), (48, &one), &moving);
        let last = rows.last().unwrap();
        assert_eq!((last.horizon, last.month), ("cap_unsettled", 504));
    }
}
