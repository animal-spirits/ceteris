#![allow(clippy::disallowed_methods)] // offline owner-side fitting: its output is shipped as pack data, never recomputed by a run
//! Steady-state calibration of the 2000 data state (ADR 0089): [`steady`] solves it from a
//! `ceteris export` read by the reference model's reader, [`write`] writes the tables that
//! `EconInputs::from_pack` loads; [`benchmark`] runs a calibrated pack under [`shock`]s and
//! measures welfare (ADRs 0200, 0207).

pub mod air_share;
pub mod balance;
pub mod bands;
pub mod benchmark;
pub mod block;
pub mod border;
pub mod compare;
pub mod comparison;
pub mod costs;
pub mod dta;
pub mod elasticity;
pub mod epsilon;
pub mod face;
pub mod fit_cache;
pub mod gravity;
pub mod held_out;
pub mod inference;
pub mod json;
pub mod newton;
pub mod policy_shock;
pub mod pyfmt;
pub mod radius;
pub mod rho;
pub mod rho_panel;
pub mod run_log;
pub mod shock;
pub mod short_run;
pub mod speed_search;
pub mod speed_series;
pub mod speed_shocks;
pub mod speeds;
pub mod stability;
pub mod steady;
pub mod summary;
pub mod write;
pub mod yotov;

use std::path::Path;

use ceteris_econ::export::write_inputs;
use ceteris_econ::{EconInputs, EconParams};
use ceteris_geo::graph::{PathChoice, TransportParams};
use ceteris_geo::pack::Pack;
use ceteris_reference::io::Inputs;
use ceteris_trade::{Kernel, TradeParams};

use steady::{CalibrationError, Limits, Steady};

/// The storage an export is made under, which a calibration of the export then carries in its
/// static digest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StorageMode {
    #[default]
    Off,
    /// The approved storage values (`TradeParams::with_storage`, RFC 0286 screen).
    On,
    /// Those values under the rational-expectations switch, sigma_g from the pack (RFC 0419).
    Re,
}

/// Exports the data state of the pack in `pack` into `out`, as `ceteris export --pack` does,
/// under `storage`, on the legs `paths` chooses (ADR 0279; the static digest records them, so a
/// calibration of the export carries the choice).
pub fn export_pack(
    pack: &Path,
    out: &Path,
    storage: StorageMode,
    paths: PathChoice,
) -> Result<(), String> {
    let params = TransportParams {
        path_choice: paths,
        ..TransportParams::default()
    };
    let graph = Pack::load(pack, &params).map_err(|e| e.to_string())?;
    let inputs = EconInputs::from_pack_data(&graph, pack).map_err(|e| e.to_string())?;
    let trade = pack_trade(&inputs, storage)?;
    let kernel = Kernel::build(&inputs.network, &inputs.weight, &inputs.wedges, &trade);
    write_inputs(out, &inputs, &kernel, &EconParams::default(), &trade).map_err(|e| e.to_string())
}

/// The trade parameters a pack's data state `inputs` is exported and calibrated under, with
/// `storage`.
pub fn pack_trade(inputs: &EconInputs, storage: StorageMode) -> Result<TradeParams, String> {
    // the pack's tables are solved at the fitted good-2 theta (#667)
    let trade = match storage {
        StorageMode::Off => TradeParams::fitted(),
        StorageMode::On => TradeParams::fitted().with_storage(),
        StorageMode::Re => TradeParams {
            re_storage: Some(inputs.re_storage_params()),
            ..TradeParams::fitted().with_storage()
        },
    };
    trade.check_storage()?;
    Ok(trade)
}

/// Calibrates `inp` at `u_star` and writes the tables into `out`, keyed by `pack_province`;
/// nothing is written when the calibration fails.
pub fn run(
    inp: &Inputs,
    u_star: &[f64],
    pack_province: &[usize],
    out: &Path,
    limits: Limits,
    progress: &mut dyn FnMut(&str),
) -> Result<Steady, CalibrationError> {
    let s = steady::calibrate_with(inp, u_star, limits, progress)?;
    write::write(out, inp, &s, pack_province)?;
    Ok(s)
}
