//! `ceteris export|run|pack`: Arrow export of a P2 world and of a run from its data state, and
//! pack tools.
//!
//! ```text
//! ceteris pack compare A B [--iterative] [--table NAME]
//! ceteris pack check-sources --profile research|release [--pack DIR]
//! ceteris pack credits [--pack DIR]
//! ceteris pack fetch [--record]
//! ceteris pack record-counties
//! ceteris pack build [--year Y [--sealed-gate NAME --date YYYY-MM-DD]] [--out DIR]
//! ceteris pack subset --pack DIR [--config FILE] (--out DIR | --schema)
//! ceteris pack archive-stage DIR [--source ID]...
//! ceteris pack build --econ-only [--pack DIR] [--sealed-gate NAME --date YYYY-MM-DD] [--out DIR] [--goods 10|50]
//! ceteris pack impute-check [--pack DIR]
//! ceteris reference solve --inputs DIR --out DIR [--from DIR]
//! ceteris calibrate --pack DIR [--no-border-fit] [--storage|--re-storage] [--iceberg-paths] [--fit-cache DIR] [--epsilon-from FILE [--refit-border]] | --inputs DIR [--out DIR]
//! ceteris calibrate stability [--storage] [FIXTURE_DIR]
//! ceteris calibrate rho (--panel FILE | --baci ZIP --hs-key XLSX --tariffs CSV|--gtd-war CSV [--lines ISO3] [--write-panel FILE])
//!     [--base Y] [--shock Y]
//! ceteris gravity [--pack DIR] [--write] [--out FILE]
//! ceteris air-share [--pack DIR] [--data DIR] [--set pooled|us|eu] [--profile]
//! ceteris scorecard --ensembles FILE --source ID [--cache DIR] [--sealed-gate NAME --date YYYY-MM-DD] [--out FILE]
//! ceteris export --fixture|--pack DIR [--storage|--re-storage] [--iceberg-paths] --out DIR
//! ceteris run --fixture|--pack DIR --ticks N [--frictionless] [--no-drift] [--from-equilibrium DIR]
//!     [--data-state] [--perturb SEED] [--history [--history-every N] [--history-format arrow|csv]]
//!     [--timing] [--inject-halt TICK] [--price-anchor off|e1|e3] [--switch SECTION]... --out DIR
//! ceteris replay BUNDLE [--out DIR]
//! ceteris v5 series --fixture|--pack DIR [--ticks N] --out FILE
//! ceteris v5 blind --model FILE --observed FILE --seed N [--per-series N] --out DIR
//! ```
//!
//! A halt (an invariant violation, a panic, or `--inject-halt TICK`, which halts a healthy run
//! at that tick) writes a repro bundle, `OUT/bundle/bundle.txt` (ADR 0214): the engine version,
//! the build, the hash of the pack's `manifest.json` (as the app's bundle records it), the
//! arguments of the run and the halt record. A panic is a halt of kind `panic` at the tick the
//! run last started. A halt of `run FILE` also copies the scenario file into the bundle.
//! `replay` runs it again and exits 0 when the same halt recurs.
//!
//! What `export`, `run`, `run FILE`, `ensemble`, `effects` and `explain` write from a pack
//! carries `NOTICE.txt`, the credits of the pack's lineage and the sources whose derived tick-0
//! and input tables stay for local use (RFC 0403).
//!
//! `--pack` loads the 2000 world of a built pack (`EconInputs::from_pack`) instead of the
//! generated fixture: `run` starts from its calibrated steady state when the pack holds the
//! calibration tables (ADR 0089), `export` writes its uncalibrated data state, which the
//! calibration starts from. `--from-equilibrium` starts the run from a GE reference solution
//! (`ceteris reference solve --out DIR`) instead of the data state. `--data-state`
//! starts a calibrated pack from the data state of its calibrated inputs (prices 1, base
//! wages and employment, input stocks at the order-up-to level, nothing in flight) instead of the
//! steady state. `--perturb SEED` moves the start by `EconWorld::perturb` (10%, ADR 0089) and
//! prints the factors' range. `--no-drift` turns the initial drift off (S23, ADR 0103), as the
//! P2 gate runs. `--history` also writes the per-tick series of
//! `ceteris_econ_io::history`, every N ticks (default 1), as Arrow with zstd compression or, with
//! `--history-format csv`, as CSV. `--timing` records wall-time spans (`ceteris_core::timing`:
//! the tick, each system, the T2b phases and each good's T2b task) into `timing.csv` and prints
//! each span's median per tick; the run's state is the same as without it (ADR 0294).
//! `--price-anchor` picks the price rule (`ceteris_calibrate::benchmark::price_anchor`): `off`
//! (the default), `e1` the anchored rule (ADRs 0338, 0340) or `e3` with ADR 0343's package.
//!
//! `reference solve` solves the GE reference of a `ceteris export` directory and writes it with
//! the column layout of the run export (`prices`, `wages`, `enterprises`, `flows`, `home`) plus
//! `solution.json`, printing the solve's summary. `--from DIR` reaches it by continuation from
//! the equilibrium of another export that differs only in its crossings, productivity or wage
//! floors (ADRs 0565, 0922), for shocks that Newton from the data state cannot reach.
//!
//! `calibrate --pack DIR` exports the pack's data state to a temporary directory, calibrates it
//! as the steady state (ADR 0089) at the pack's u* and writes the six calibration tables into
//! `--out` (default `target/calibration/<pack name>`, never the pack), printing one line per
//! pass and the summary. Copying the tables into the pack installs them: `EconInputs::from_pack`
//! loads them at their `calibration_format` and the static digest of the export they were
//! solved from. Before the steady state it fits the border friction per friction group to ICIO's
//! cross-border shares (ADRs 0092, 0276) and reports the shares at the steady state;
//! `--no-border-fit` keeps the default instead, for comparisons, and reads no ICIO shares.
//! `--epsilon-from FILE` applies the epsilon, ln d_0, scale and nu of an `epsilon.json` a fit wrote
//! instead of fitting; with `--refit-border` it keeps the file's epsilon, ln d_0 and scale and
//! fits nu on this pack to its own ICIO shares, for a pack that reads another pack's fit
//! (RFC 0490 D1, ADR 0736).
//! `--storage` exports and calibrates under the approved storage values
//! (`TradeParams::with_storage`): the tables' static digest records it, and a run of a pack
//! holding them has storage on (RFC 0286 screen). `--re-storage` does the same under the
//! rational-expectations storage switch as well, sigma_g (P189) from the pack's
//! `econ_supply_shocks` (RFC 0419 D7): the block limits are the switch's, and a run of a pack
//! holding them needs `--switch re_storage`, which a pack calibrated without it refuses.
//! `export --pack DIR --storage` writes the
//! export such a calibration is solved from, the V1 reference's inputs.
//! `--iceberg-paths` exports and calibrates on least-iceberg legs per good (ADR 0279,
//! `PathChoice::Iceberg`) in place of the freight legs: the static digest records the legs, a
//! run of a pack holding such tables is built on them and needs `--switch iceberg_paths`, which a
//! pack calibrated on freight legs refuses. With `--fit-epsilon` the fit is made on those legs.
//! `--inputs DIR` calibrates an export directory at its own u* and border friction, its
//! provinces serving as their own pack provinces, and needs `--out` (not `--no-border-fit`).
//!
//! `calibrate stability` prints the stability table of the stock-flow price rule for the
//! fixture in FIXTURE_DIR (default `tests/golden/p2-fixture`); `--storage` prints the storage
//! loop's table instead: per storable good the kappa1 limit of the storage loop and the psi
//! limit, at the fixture's storage values or, where storage is off, the approved ones (ADR 0091).
//!
//! `gravity` estimates theta by class, the border friction and the mode cost ratios by PPML
//! structural gravity on 2000 BACI and the pack's least-cost costs (`--pack`, default
//! `data/packs/2000`; the sources from the fetch cache), printing the table of estimates, the
//! sample counts and any stop rule that fires; it exits 1 when one fires. `--write` writes the
//! estimates as TOML into `--out` (default `crates/ceteris-pack/config/gravity_2000.toml`, beside
//! the pack configuration) when no stop rule fires.
//!
//! `air-share` fits P04d to the air share of 2000 imports by importer, origin and traded good
//! (ADR 0277) through the kernel's gateway-pair sum on the pack (`--pack`): US 2000, EU15 2002
//! hindcast to 2000, or both pooled (`--set`, default pooled), from the files in `--data`
//! (default `data/raw/air-shares-2000`), printing the readers' notes and each outer step. It
//! exits 1 when the fit stops.

/// mimalloc as global allocator (ADR 0297): allocation never touches results.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use ceteris_calibrate::steady::{Accel, Limits};
use ceteris_calibrate::summary;
use ceteris_calibrate::write as calibration;
use ceteris_calibrate::{StorageMode, benchmark, border, epsilon, gravity};
use ceteris_core::invariant::Violation;
use ceteris_core::rng::Seed;
use ceteris_core::sim::Sim;
use ceteris_core::timing;
use ceteris_econ::equilibrium::Equilibrium;
use ceteris_econ::fixture::small_world;
use ceteris_econ::sections::{ICEBERG_PATHS, RE_STORAGE};
use ceteris_econ::systems::{SEED, schedule};
use ceteris_econ::{EconInputs, EconParams, EconWorld};
use ceteris_econ_io::PackInputs;
use ceteris_econ_io::export::{write_inputs, write_run};
use ceteris_econ_io::history::{Format, run_recorded};
use ceteris_geo::graph::{PathChoice, TransportParams};
use ceteris_geo::pack::Pack;
use ceteris_pack::compare::{self, Tolerance};
use ceteris_pack::econ;
use ceteris_pack::fetch;
use ceteris_pack::json::Json;
use ceteris_pack::sources::{self, Profile};
use ceteris_reference::model::Model;
use ceteris_reference::{continuation, io as reference_io, output, solve};
use ceteris_trade::{Kernel, PriceAnchor, TradeParams};

mod calibrate;
mod pack;
mod reference;
mod run;
mod scenario;
mod v5;

use calibrate::*;
use pack::*;
use reference::*;
use run::*;
use scenario::*;
use v5::*;

const USAGE: &str = "usage:
  ceteris pack compare A B [--iterative] [--table NAME]
  ceteris pack check-sources [--profile research|release [--pack DIR]]
  ceteris pack credits [--pack DIR]
  ceteris setup [--from DIR]
  ceteris pack fetch [--record]
  ceteris pack record-counties
  ceteris pack build [--year Y [--sealed-gate NAME --date YYYY-MM-DD]] [--out DIR]
  ceteris pack subset --pack DIR [--config FILE] (--out DIR | --schema)
  ceteris pack archive-stage DIR [--source ID]...
  ceteris pack build --econ-only [--pack DIR] [--sealed-gate NAME --date YYYY-MM-DD] [--out DIR] [--goods 10|50]
  ceteris pack impute-check [--pack DIR]
  ceteris reference solve --inputs DIR --out DIR [--from DIR]
  ceteris calibrate --pack DIR [--no-border-fit] [--storage|--re-storage] [--iceberg-paths] [--fit-cache DIR] [--epsilon-from FILE [--refit-border]] | --inputs DIR [--out DIR]
  ceteris calibrate stability [--storage] [FIXTURE_DIR]
  ceteris calibrate rho (--panel FILE | --baci ZIP --hs-key XLSX --tariffs CSV|--gtd-war CSV [--lines ISO3] [--write-panel FILE])
    [--base YEAR] [--shock YEAR]
  ceteris gravity [--pack DIR] [--write] [--out FILE]
  ceteris air-share [--pack DIR] [--data DIR] [--set pooled|us|eu] [--profile]
  ceteris scorecard --ensembles FILE --source ID [--cache DIR] [--sealed-gate NAME --date YYYY-MM-DD] [--out FILE]
  ceteris export --fixture|--pack DIR [--storage|--re-storage] [--iceberg-paths] --out DIR
  ceteris run --fixture|--pack DIR --ticks N [--frictionless] [--no-drift] [--from-equilibrium DIR]
    [--data-state] [--perturb SEED] [--history [--history-every N] [--history-format arrow|csv]]
    [--timing] [--inject-halt TICK] [--price-anchor off|e1|e3] [--switch SECTION]... --out DIR
  ceteris replay BUNDLE [--out DIR]
  ceteris v5 series --fixture|--pack DIR [--ticks N] --out FILE
  ceteris v5 blind --model FILE --observed FILE --seed N [--per-series N] --out DIR
  ceteris api schema";

/// [`USAGE`] followed by the scenario-file verbs of the workbench registry, so the two cannot
/// disagree (#1460).
fn usage() -> String {
    let mut text = USAGE.to_string();
    for c in ceteris_run::commands::REGISTRY {
        text.push_str(&format!("\n  ceteris {}", c.usage));
    }
    text
}

/// Refuses an argument a verb does not take (#1460). The first `operands` arguments are its
/// operands, read by position as the verb reads them, and the first of them may not be a flag;
/// the rest are flags of `flags` (name, whether it takes a value), and a value may not be one of
/// those flags.
fn strict(args: &[String], operands: usize, flags: &[(&str, bool)]) -> Result<(), String> {
    let known = |a: &str| flags.iter().find(|(name, _)| *name == a);
    if args.len() < operands
        || args
            .first()
            .is_some_and(|a| operands > 0 && a.starts_with("--"))
    {
        return Err(format!("expected {operands} operand(s) before the flags"));
    }
    let mut i = operands;
    while i < args.len() {
        let a = args[i].as_str();
        match known(a) {
            Some((_, true)) => match args.get(i + 1) {
                Some(v) if known(v).is_none() => i += 2,
                _ => return Err(format!("{a} needs a value")),
            },
            Some((_, false)) => i += 1,
            None => return Err(format!("unknown argument '{a}'")),
        }
    }
    Ok(())
}

/// Size of the `--perturb` draw: the 10% of ADR 0089's V1 test.
const PERTURBATION: f64 = 0.1;

/// Where the inputs of a world come from.
enum Source {
    Fixture,
    Pack(PathBuf),
}

impl Source {
    /// The world's inputs: calibrated when the pack holds calibration tables, or the data
    /// state (`calibrated` false, as `export` writes it for the calibration).
    fn load(&self, calibrated: bool) -> Result<EconInputs, String> {
        match self {
            Source::Fixture => Ok(small_world()),
            Source::Pack(dir) => {
                let pack =
                    Pack::load(dir, &TransportParams::default()).map_err(|e| e.to_string())?;
                let inputs = if calibrated {
                    EconInputs::from_pack(&pack, dir)
                } else {
                    EconInputs::from_pack_data(&pack, dir)
                };
                inputs.map_err(|e| e.to_string())
            }
        }
    }
}

fn main() -> ExitCode {
    let mut argv = std::env::args().skip(1);
    let command = argv.next().unwrap_or_default();
    if [
        "new",
        "fork",
        "edit",
        "diff",
        "share",
        "rebase",
        "cherry-pick",
        "resimulate",
    ]
    .contains(&command.as_str())
    {
        return scenario_verb(&command, argv.collect()).unwrap_or_else(|e| {
            eprintln!("ceteris: {e}");
            ExitCode::FAILURE
        });
    }
    if command == "serve" || command == "api" {
        return serve_verb(&command, argv.collect()).unwrap_or_else(|e| {
            eprintln!("ceteris: {e}");
            ExitCode::FAILURE
        });
    }
    if command == "scorecard" {
        return scorecard(argv).unwrap_or_else(|e| {
            eprintln!("ceteris: {e}\n{}", usage());
            ExitCode::FAILURE
        });
    }
    if command == "replay" {
        return replay(argv).unwrap_or_else(|e| {
            eprintln!("ceteris: {e}");
            ExitCode::FAILURE
        });
    }
    if command == "setup" {
        return setup_verb(argv.collect()).unwrap_or_else(|e| {
            eprintln!("ceteris: {e}");
            ExitCode::FAILURE
        });
    }
    if command == "bisect" {
        return bisect_verb(argv.collect()).unwrap_or_else(|e| {
            eprintln!("ceteris: {e}");
            ExitCode::FAILURE
        });
    }
    if command == "v5" {
        return face_verb(argv.collect()).unwrap_or_else(|e| {
            eprintln!("ceteris: {e}");
            ExitCode::FAILURE
        });
    }
    if command == "fetch" {
        return fetch_verb(argv.collect()).unwrap_or_else(|e| {
            eprintln!("ceteris: {e}");
            ExitCode::FAILURE
        });
    }
    if ["ensemble", "effects", "explain", "blame"].contains(&command.as_str()) {
        return ensemble_verb(&command, argv.collect()).unwrap_or_else(|e| {
            eprintln!("ceteris: {e}");
            ExitCode::FAILURE
        });
    }
    if ["pack", "reference", "calibrate", "gravity", "air-share"].contains(&command.as_str()) {
        let result = match command.as_str() {
            "pack" => pack(argv),
            "reference" => reference(argv),
            "gravity" => gravity(argv),
            "air-share" => air_share(argv),
            _ => calibrate(argv),
        };
        return result.unwrap_or_else(|e| {
            eprintln!("ceteris: {e}\n{}", usage());
            ExitCode::FAILURE
        });
    }
    let mut argv = argv.peekable();
    if command == "run" && argv.peek().is_some_and(|a| !a.starts_with("--")) {
        return scenario_run_verb(argv.collect()).unwrap_or_else(|e| {
            eprintln!("ceteris: {e}");
            ExitCode::FAILURE
        });
    }
    let result = match command.as_str() {
        "export" | "run" => parse(argv).and_then(|args| {
            if command == "export" {
                export(&args)
            } else {
                run(&args)
            }
        }),
        _ => Err(
            "expected a command, export, run, pack, reference, calibrate, gravity or air-share"
                .into(),
        ),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ceteris: {e}\n{}", usage());
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each verb that looks its flags up by position refuses one it does not take (#1460).
    #[test]
    fn a_misspelt_flag_is_refused_by_every_verb() {
        let v = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let cases: Vec<(&str, Result<ExitCode, String>)> = vec![
            (
                "new",
                scenario_verb("new", v(&["f.toml", "--pack-hsh", "h"])),
            ),
            (
                "fork",
                scenario_verb("fork", v(&["f.toml", "--frm", "main"])),
            ),
            (
                "edit",
                scenario_verb("edit", v(&["f.toml", "--brnch", "b"])),
            ),
            (
                "diff",
                scenario_verb("diff", v(&["f.toml", "a", "b", "--x"])),
            ),
            (
                "rebase",
                scenario_verb("rebase", v(&["f.toml", "--ontoo", "o"])),
            ),
            (
                "cherry-pick",
                scenario_verb("cherry-pick", v(&["f.toml", "--edit", "0"])),
            ),
            (
                "resimulate",
                scenario_verb("resimulate", v(&["f.toml", "--fixtur"])),
            ),
            (
                "share",
                scenario_verb("share", v(&["f.toml", "--sed", "1"])),
            ),
            ("serve", serve_verb("serve", v(&["--scenari", "f.toml"]))),
            ("api", serve_verb("api", v(&["schema", "--x"]))),
            ("fetch", fetch_verb(v(&["hash", "--tick", "3"]))),
            (
                "run FILE",
                scenario_run_verb(v(&["f.toml", "--seeds", "1"])),
            ),
            ("bisect", bisect_verb(v(&["f.toml", "--goood", "a"]))),
            ("v5", face_verb(v(&["series", "--fixtures"]))),
            (
                "ensemble",
                ensemble_verb("ensemble", v(&["f.toml", "--baselin", "a"])),
            ),
            (
                "explain",
                ensemble_verb("explain", v(&["f.toml", "--referenc"])),
            ),
        ];
        for (verb, got) in cases {
            let e = got.expect_err(verb);
            assert!(e.starts_with("unknown argument"), "{verb}: {e}");
        }
    }

    #[test]
    fn a_flag_without_its_value_is_refused() {
        let e = strict(&["f".into(), "--ticks".into()], 1, &[("--ticks", true)]).unwrap_err();
        assert_eq!(e, "--ticks needs a value");
        assert!(
            strict(
                &["f".into(), "--fixture".into()],
                1,
                &[("--fixture", false)]
            )
            .is_ok()
        );
    }

    /// A verb's own flag on a verb that does not read it, a missing FILE and a flag in a value's
    /// place are refused; a signed number and an operand that looks like a flag are not (#1460).
    #[test]
    fn operands_and_values_are_read_as_the_verb_reads_them() {
        let v = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        let refused = [
            scenario_verb("new", v(&["--pack-hash", "h", "--engine", "e"])),
            face_verb(v(&["series", "--fixture", "--seed", "7"])),
            face_verb(v(&["blind", "--ticks", "3"])),
            ensemble_verb("ensemble", v(&["f.toml", "--reference"])),
            ensemble_verb("blame", v(&["f.toml", "--out", "d"])),
        ];
        for (k, got) in refused.into_iter().enumerate() {
            assert!(got.is_err(), "case {k}");
        }
        let flags = [("--out", true), ("--fixture", false), ("--value", true)];
        assert_eq!(
            strict(&v(&["f", "--out", "--fixture"]), 1, &flags).unwrap_err(),
            "--out needs a value"
        );
        assert!(strict(&v(&["f", "--value", "-0.1"]), 1, &flags).is_ok());
        assert!(strict(&v(&["f", "--a", "b"]), 3, &[]).is_ok());
    }

    /// The usage lists every verb of the workbench registry, by its registry usage line (#1460).
    #[test]
    fn usage_lists_every_registry_verb() {
        let text = usage();
        for c in ceteris_run::commands::REGISTRY {
            assert!(text.contains(&format!("ceteris {}", c.usage)), "{}", c.name);
        }
        for line in text.lines().skip(1) {
            assert!(
                line.starts_with("  ceteris ") || line.starts_with("    "),
                "{line}"
            );
        }
    }
}
