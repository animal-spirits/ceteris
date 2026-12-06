//! The tariff experiment against the reference equilibrium (design 14.7; RFC 0434, ADRs 0581 to
//! 0585): the J2 outcomes over the world price index in both models, the reference's two
//! equilibria solved at a calibrated pack's own point, and the agreement test that raises the
//! 14.7 flag.

use std::path::Path;

use ceteris_econ::export::write_inputs;
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_geo::graph::TransportParams;
use ceteris_geo::pack::Pack;
use ceteris_reference::io;
use ceteris_reference::model::{self, Model};
use ceteris_reference::solve::{self, Equilibrium, Limits, TOL};
use ceteris_run::effects::Interval;
use ceteris_trade::{Kernel, TradeParams};

use crate::{StorageMode, write};

/// P195: months after the edit at which the long-run effect is read (ADR 0582).
pub const LONG_RUN: u32 = 120;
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

/// The importer, the exporter and the tariff group of the experiment, by index.
#[derive(Clone, Copy, Debug)]
pub struct Pair {
    pub importer: usize,
    pub exporter: usize,
    pub group: usize,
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
    pub eq: Equilibrium,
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

fn floor_count(m: &Model, eq: &Equilibrium) -> usize {
    let s = model::evaluate(&eq.x, m, &m.inp.ent_a);
    (0..m.inp.n_provinces())
        .filter(|&p| s.wage[p].ln() - m.ln_floor[p] - s.consumer_index[p].ln() <= 1e-9)
        .count()
}

/// The reference's equilibria of a calibrated `pack` without and with the tariffs `tariff`
/// (`wedges.tariff` of the shocked world): the baseline at the calibration's own point, border
/// friction and distance cost ([`write::read_reference`] of the pack's data state, exported as
/// `ceteris export --pack` does under the calibration's storage), the branch the same inputs with
/// the duties and kernel weights of the data state under `tariff`, solved from the baseline. Both
/// are solved at the drifted fundamentals of the tick read, `drift` being each country's
/// multipliers [A, L0] there (`systems::drift_factors`, ADRs 0594, 0595). The exports are written
/// under `dir`; an error names the stop.
pub fn solve_pair(
    dir: &Path,
    pack: &Path,
    tariff: &[f32],
    drift: &[[f64; 2]],
) -> Result<[Solved; 2], String> {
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
    let trade = crate::pack_trade(&data, storage)?;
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
    let (calibrated, x) = write::read_reference(pack, &base_io, &write::read_pack_provinces(&b)?)?;
    if drift.len() != calibrated.n_countries() {
        return Err("the drift multipliers are not the pack's countries".into());
    }
    let calibrated = ceteris_reference::path::at_drift(&calibrated, drift);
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
    let m0 = Model::new(&calibrated)?;
    let shift = model::evaluate(&x, &m0, &m0.inp.ent_a).index.ln();
    let x: Vec<f64> = x.iter().map(|v| v - shift).collect();
    // the solves' progress goes to stderr, so a failed solve shows where it stopped (#1037)
    let solve = |m: &Model, x0: &[f64], arm: &str| {
        eprintln!(
            "reference {arm}: start residual {:.4e}, worst markets {}",
            model::max_abs(&model::residual(x0, m)),
            solve::worst_markets(m, x0, solve::WORST_MARKETS)
        );
        solve::equilibrium_with(m, Some(x0), TOL, None, Limits::default(), &mut |line| {
            eprintln!("reference {arm}: {line}")
        })
        .map_err(|e| format!("no reference equilibrium for the {arm}: {e}"))
    };
    let e0 = solve(&m0, &x, "baseline")?;
    let m1 = Model::new(&shocked)?;
    let e1 = solve(&m1, &e0.x, "branch")?;
    Ok([
        Solved {
            at_floor: floor_count(&m0, &e0),
            eq: e0,
        },
        Solved {
            at_floor: floor_count(&m1, &e1),
            eq: e1,
        },
    ])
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
}
