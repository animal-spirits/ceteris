//! `ceteris export`, `ceteris run` and `ceteris replay`: the run arguments, the run, its halt bundle and its replay (ADR 0214).

use super::*;
use ceteris_econ_io::EquilibriumFile;

pub(crate) struct Args {
    pub(crate) source: Source,
    pub(crate) out: PathBuf,
    pub(crate) ticks: Option<u32>,
    pub(crate) frictionless: bool,
    pub(crate) no_drift: bool,
    pub(crate) equilibrium: Option<PathBuf>,
    pub(crate) data_state: bool,
    pub(crate) perturb: Option<u64>,
    pub(crate) history: bool,
    pub(crate) history_every: Option<u32>,
    pub(crate) history_format: Option<Format>,
    pub(crate) timing: bool,
    pub(crate) inject_halt: Option<u32>,
    pub(crate) anchor: Option<PriceAnchor>,
    pub(crate) storage: StorageMode,
    /// Least-iceberg legs (ADR 0279), which an export is made on and a run takes from its
    /// calibration.
    pub(crate) iceberg_paths: bool,
    /// Sections switched on at tick 0 (`section.<name>`, ADR 0417).
    pub(crate) switches: Vec<String>,
    /// The arguments without `--out`, as a bundle records them.
    pub(crate) argv: Vec<String>,
}

pub(crate) fn parse(args: impl Iterator<Item = String>) -> Result<Args, String> {
    let all: Vec<String> = args.collect();
    let mut argv = Vec::new();
    let mut it = all.iter();
    while let Some(a) = it.next() {
        if a == "--out" {
            it.next();
        } else {
            argv.push(a.clone());
        }
    }
    let mut args = all.into_iter();
    let mut inject_halt = None;
    let (mut source, mut out, mut ticks, mut frictionless) = (None, None, None, false);
    let (mut equilibrium, mut no_drift) = (None, false);
    let (mut data_state, mut perturb) = (false, None);
    let (mut history, mut history_every, mut history_format) = (false, None, None);
    let mut timing = false;
    let mut anchor = None;
    let mut storage = StorageMode::Off;
    let mut iceberg_paths = false;
    let mut switches = Vec::new();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--fixture" => source = Some(Source::Fixture),
            "--pack" => {
                let dir = args.next().ok_or("--pack needs a directory")?;
                source = Some(Source::Pack(PathBuf::from(dir)));
            }
            "--frictionless" => frictionless = true,
            "--no-drift" => no_drift = true,
            "--from-equilibrium" => {
                let dir = args.next().ok_or("--from-equilibrium needs a directory")?;
                equilibrium = Some(PathBuf::from(dir));
            }
            "--data-state" => data_state = true,
            "--perturb" => {
                let n = args.next().ok_or("--perturb needs a seed")?;
                perturb = Some(n.parse().map_err(|_| format!("bad seed '{n}'"))?);
            }
            "--price-anchor" => {
                let name = args.next().ok_or("--price-anchor needs off, e1 or e3")?;
                anchor = benchmark::price_anchor(&name)?;
            }
            "--storage" => storage = StorageMode::On,
            "--re-storage" => storage = StorageMode::Re,
            "--iceberg-paths" => iceberg_paths = true,
            "--switch" => switches.push(args.next().ok_or("--switch needs a section name")?),
            "--history" => history = true,
            "--timing" => timing = true,
            "--inject-halt" => {
                let n = args.next().ok_or("--inject-halt needs a tick")?;
                inject_halt = Some(n.parse().map_err(|_| format!("bad tick '{n}'"))?);
            }
            "--history-every" => {
                let n = args.next().ok_or("--history-every needs a count")?;
                match n.parse::<u32>() {
                    Ok(v) if v > 0 => history_every = Some(v),
                    _ => return Err(format!("bad sampling interval '{n}'")),
                }
            }
            "--history-format" => {
                history_format = Some(match args.next().as_deref() {
                    Some("arrow") => Format::Arrow,
                    Some("csv") => Format::Csv,
                    _ => return Err("--history-format needs arrow or csv".into()),
                });
            }
            "--out" => out = Some(PathBuf::from(args.next().ok_or("--out needs a directory")?)),
            "--ticks" => {
                let n = args.next().ok_or("--ticks needs a count")?;
                ticks = Some(n.parse().map_err(|_| format!("bad tick count '{n}'"))?);
            }
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    Ok(Args {
        source: source.ok_or("choose an input with --fixture or --pack")?,
        out: out.ok_or("--out is required")?,
        ticks,
        frictionless,
        no_drift,
        equilibrium,
        data_state,
        perturb,
        history,
        history_every,
        history_format,
        timing,
        inject_halt,
        anchor,
        storage,
        iceberg_paths,
        switches,
        argv,
    })
}

pub(crate) fn export(args: &Args) -> Result<(), String> {
    if args.ticks.is_some()
        || args.frictionless
        || args.no_drift
        || args.equilibrium.is_some()
        || args.data_state
        || args.perturb.is_some()
        || args.history
        || args.history_every.is_some()
        || args.history_format.is_some()
        || args.timing
        || args.inject_halt.is_some()
        || args.anchor.is_some()
        || !args.switches.is_empty()
    {
        return Err(
            "--ticks, --frictionless, --no-drift, --from-equilibrium, --data-state, --perturb, --history, \
             --history-every, --history-format, --timing, --inject-halt, --price-anchor and --switch belong to run"
                .into(),
        );
    }
    if let Source::Pack(dir) = &args.source {
        ceteris_calibrate::export_pack(dir, &args.out, args.storage, paths(args.iceberg_paths))?;
        return notice(&args.source, &args.out);
    }
    if args.storage != StorageMode::Off || args.iceberg_paths {
        return Err("--storage, --re-storage and --iceberg-paths need --pack".into());
    }
    let inputs = args.source.load(false)?;
    let (params, trade) = (EconParams::default(), TradeParams::default());
    let kernel = Kernel::build(&inputs.network, &inputs.weight, &inputs.wedges, &trade);
    write_inputs(&args.out, &inputs, &kernel, &params, &trade).map_err(|e| e.to_string())
}

/// Writes the export notice (ADR 0213) into `out` when the verb read a pack; the fixture is
/// synthetic and credits no source.
/// The legs an export is made on: least-iceberg with `--iceberg-paths` (ADR 0279), else freight.
pub(crate) fn paths(iceberg: bool) -> PathChoice {
    if iceberg {
        PathChoice::Iceberg
    } else {
        PathChoice::Freight
    }
}

pub(crate) fn notice(source: &Source, out: &Path) -> Result<(), String> {
    match source {
        Source::Pack(dir) => ceteris_pack::notice::write(dir, out),
        Source::Fixture => Ok(()),
    }
}

pub(crate) enum RunFailure {
    Halt(Violation),
    Other(String),
}

impl From<String> for RunFailure {
    fn from(e: String) -> Self {
        Self::Other(e)
    }
}

impl From<&str> for RunFailure {
    fn from(e: &str) -> Self {
        Self::Other(e.into())
    }
}

/// Runs, and on a halt writes the repro bundle beside the run's output. The pack's hash is taken
/// before the run loads it, so the bundle names the pack the run read even if the folder changes
/// while it runs (#1448).
pub(crate) fn run(args: &Args) -> Result<(), String> {
    let pack_hash = pack_hash(&args.source);
    match caught(|| run_core(args)) {
        Ok(()) => Ok(()),
        Err(RunFailure::Other(e)) => Err(e),
        Err(RunFailure::Halt(v)) => {
            let dir = args.out.join("bundle");
            write_bundle(&dir, pack_hash.as_deref(), &args.argv, None, &v)?;
            Err(format!("halted, bundle in {}: {v}", dir.display()))
        }
    }
}

/// `f`'s outcome, with a panic turned into a halt of kind `panic` at the tick the run last
/// started (ADR 0214).
pub(crate) fn caught<T>(f: impl FnOnce() -> Result<T, RunFailure>) -> Result<T, RunFailure> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|p| {
        let detail = p
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| p.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "non-string panic payload".into());
        Err(RunFailure::Halt(Violation::new(
            timing::tick(),
            "panic",
            detail,
        )))
    })
}

pub(crate) const BUNDLE_FILE: &str = "bundle.txt";

/// The hash of the pack `source` runs on, `None` for the fixture. The halt is the record: a pack
/// whose manifest cannot be read gives `unknown`, as the app's bundle does, and the bundle is
/// still written.
pub(crate) fn pack_hash(source: &Source) -> Option<String> {
    match source {
        Source::Pack(pack) => Some(
            fetch::digest(&pack.join("manifest.json"))
                .map_or_else(|_| "unknown".into(), |(h, _)| h),
        ),
        Source::Fixture => None,
    }
}

/// The copy of a scenario file in a bundle, which the bundle's first argument names.
pub(crate) const SCENARIO_FILE: &str = "scenario.toml";

/// Writes `bundle.txt`, and with `scenario` its copy beside it. The CLI keeps no log, so a bundle
/// has no log tail; a `ceteris run`'s arguments are its whole input and a `ceteris run FILE`'s
/// are its arguments and the scenario file (ADR 0214).
pub(crate) fn write_bundle(
    dir: &Path,
    pack_hash: Option<&str>,
    argv: &[String],
    scenario: Option<&Path>,
    v: &Violation,
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    if let Some(file) = scenario {
        let to = dir.join(SCENARIO_FILE);
        std::fs::copy(file, &to).map_err(|e| format!("{}: {e}", file.display()))?;
    }
    let mut text = format!(
        "ceteris-bundle 1\nengine={}\nbuild={}\n",
        env!("CARGO_PKG_VERSION"),
        ceteris_run::engine_id()
    );
    if let Some(hash) = pack_hash {
        text.push_str(&format!("pack-hash={hash}\n"));
    }
    if scenario.is_some() {
        text.push_str(&format!("scenario={SCENARIO_FILE}\n"));
    }
    for a in argv {
        text.push_str(&format!("arg={}\n", a.replace('\n', " ")));
    }
    text.push_str(&format!(
        "halt-tick={}\nhalt-invariant={}\nhalt-detail={}\n",
        v.tick,
        v.invariant,
        v.detail.replace('\n', " ")
    ));
    let file = dir.join(BUNDLE_FILE);
    std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))
}

/// `replay BUNDLE [--out DIR]`: exit 0 when the bundle's halt recurs, 1 otherwise.
pub(crate) fn replay(args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    let mut args = args;
    let (mut bundle, mut out) = (None, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--out" => out = Some(PathBuf::from(args.next().ok_or("--out needs a directory")?)),
            _ if bundle.is_none() => bundle = Some(PathBuf::from(a)),
            _ => return Err(format!("unknown argument '{a}'")),
        }
    }
    let bundle = bundle.ok_or("replay needs a bundle directory")?;
    let file = if bundle.is_dir() {
        bundle.join(BUNDLE_FILE)
    } else {
        bundle
    };
    let text = std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let mut lines = text.lines();
    if lines.next() != Some("ceteris-bundle 1") {
        return Err(format!("{}: not a version 1 bundle", file.display()));
    }
    let (mut argv, mut halt, mut scenario) = (Vec::new(), [None, None, None], None);
    for line in lines {
        match line.split_once('=') {
            Some(("arg", v)) => argv.push(v.to_string()),
            Some(("scenario", v)) => scenario = Some(v.to_string()),
            Some(("halt-tick", v)) => halt[0] = Some(v.to_string()),
            Some(("halt-invariant", v)) => halt[1] = Some(v.to_string()),
            Some(("halt-detail", v)) => halt[2] = Some(v.to_string()),
            _ => {}
        }
    }
    let [Some(tick), Some(invariant), Some(detail)] = halt else {
        return Err(format!("{}: no halt record", file.display()));
    };
    let scratch;
    let out = match out {
        Some(o) => o,
        None => {
            scratch = tempfile::tempdir().map_err(|e| format!("temporary directory: {e}"))?;
            scratch.path().to_owned()
        }
    };
    argv.extend(["--out".into(), out.display().to_string()]);
    let outcome = match scenario {
        // The bundle's first argument names its copy of the scenario file.
        Some(name) => {
            let dir = file.parent().unwrap_or(Path::new("."));
            match argv.first_mut() {
                Some(first) if *first == name => *first = dir.join(&name).display().to_string(),
                _ => {
                    return Err(format!(
                        "{}: scenario={name} is not the first argument",
                        file.display()
                    ));
                }
            }
            caught(|| scenario_run_core(&argv).map(drop))
        }
        None => {
            let args = parse(argv.into_iter())?;
            caught(|| run_core(&args))
        }
    };
    match outcome {
        Err(RunFailure::Halt(v))
            if v.tick.to_string() == tick
                && v.invariant == invariant
                && v.detail.replace('\n', " ") == detail =>
        {
            println!("reproduced: {v}");
            Ok(ExitCode::SUCCESS)
        }
        Err(RunFailure::Halt(v)) => {
            eprintln!("different halt: {v}");
            Ok(ExitCode::FAILURE)
        }
        Err(RunFailure::Other(e)) => Err(e),
        Ok(()) => {
            eprintln!("no halt: the run completed");
            Ok(ExitCode::FAILURE)
        }
    }
}

pub(crate) fn run_core(args: &Args) -> Result<(), RunFailure> {
    let ticks = args.ticks.ok_or("--ticks is required")?;
    if args.storage != StorageMode::Off {
        return Err(
            "--storage belongs to export, as --re-storage does: a run takes storage from the \
             pack's calibration"
                .into(),
        );
    }
    if args.iceberg_paths {
        return Err(
            "--iceberg-paths belongs to export and calibrate: a run takes its legs from the \
             pack's calibration, with --switch iceberg_paths"
                .into(),
        );
    }
    if args.history_every.is_some() && !args.history {
        return Err("--history-every needs --history".into());
    }
    if args.history_format.is_some() && !args.history {
        return Err("--history-format needs --history".into());
    }
    let params = EconParams {
        drift: !args.no_drift,
        ..if args.frictionless {
            EconParams::frictionless()
        } else {
            EconParams::default()
        }
    };
    if args.data_state && args.equilibrium.is_some() {
        return Err("--data-state and --from-equilibrium choose different starts".into());
    }
    if args.data_state && matches!(args.source, Source::Fixture) {
        return Err("--data-state needs --pack: the fixture has no calibrated steady state".into());
    }
    let mut inputs = args.source.load(true)?;
    if args.data_state && inputs.steady.take().is_none() {
        return Err(
            "--data-state needs a calibrated pack: this one has no calibration tables and \
             starts from its data state already"
                .into(),
        );
    }
    // the storage switch starts the world under the calibration's block limits, so it pairs
    // with a calibration under it, both ways (RFC 0419 D7)
    match (
        args.switches.iter().any(|s| s == RE_STORAGE),
        inputs.re_storage,
    ) {
        (true, false) => {
            return Err(
                "--switch re_storage needs a pack calibrated under it (`calibrate --re-storage`)"
                    .into(),
            );
        }
        (false, true) => {
            return Err(
                "the pack is calibrated under the storage switch: run it with --switch \
                 re_storage, or recalibrate without --re-storage"
                    .into(),
            );
        }
        _ => {}
    }
    // least-iceberg legs are part of the calibrated state as well (ADR 0279), so the switch pairs
    // with a calibration on them, both ways
    match (
        args.switches.iter().any(|s| s == ICEBERG_PATHS),
        inputs.network.good_legs.is_some(),
    ) {
        (true, false) => {
            return Err(
                "--switch iceberg_paths needs a pack calibrated on least-iceberg legs \
                 (`calibrate --iceberg-paths`)"
                    .into(),
            );
        }
        (false, true) => {
            return Err(
                "the pack is calibrated on least-iceberg legs: run it with --switch \
                 iceberg_paths, or recalibrate without --iceberg-paths"
                    .into(),
            );
        }
        _ => {}
    }
    let trade = TradeParams {
        anchor: args.anchor,
        ..inputs.trade_params()
    };
    let inputs = Arc::new(inputs);
    let mut world = match &args.equilibrium {
        Some(dir) => {
            let solution = Equilibrium::read(dir).map_err(|e| e.to_string())?;
            EconWorld::from_equilibrium(inputs, params, trade, &solution)
        }
        None => EconWorld::new(inputs, params, trade),
    };
    for name in &args.switches {
        let edit = ceteris_run::Edit {
            tick: 0,
            source: ceteris_run::EditSource::Cli,
            god: false,
            kind: ceteris_run::EditKind::Switch,
            target: format!("section.{name}"),
            value: 1.0,
            op: ceteris_run::EditOp::Set,
            query: None,
        };
        ceteris_econ::edit::apply_edit(&mut world, &edit).map_err(|e| e.to_string())?;
    }
    for note in world.start_notes() {
        println!("section.fiscal: {note}");
    }
    if let Some(seed) = args.perturb {
        let f = world.perturb(seed, PERTURBATION);
        let (lo, hi) = f.iter().fold((f64::INFINITY, 0.0f64), |(lo, hi), &x| {
            (lo.min(x), hi.max(x))
        });
        let mean = f.iter().sum::<f64>() / f.len() as f64;
        println!(
            "perturbed {} values (seed {seed}, size {PERTURBATION}): factors {lo} to {hi}, mean {mean}",
            f.len()
        );
    }
    let mut sim = Sim::new(world, schedule(), SEED);
    let w = sim.world();
    ceteris_econ::systems::check_calendar_blind(w.inputs(), w.params(), sim.tick() + 1)
        .map_err(|e| e.to_string())?;
    if args.timing {
        timing::enable();
    }
    let people = |sim: &Sim<EconWorld>| sim.world().pop.as_ref().map(|(_, c)| c.total());
    let first = people(&sim);
    // The months run on a thread of the pool, where each parallel step starts at once: from a thread outside, every one of
    // them would wake the pool and put the caller to sleep.
    // An injected halt stops the healthy run at its tick; later ticks are never run.
    let stop = args.inject_halt.map_or(ticks, |h| h.min(ticks));
    if args.history {
        let every = args.history_every.unwrap_or(1);
        let history =
            rayon::scope(|_| run_recorded(&mut sim, stop, every)).map_err(RunFailure::Halt)?;
        inject(args, stop)?;
        write_run(&args.out, sim.world()).map_err(|e| e.to_string())?;
        history
            .write(&args.out, args.history_format.unwrap_or(Format::Arrow))
            .map_err(|e| e.to_string())?;
    } else {
        rayon::scope(|_| sim.run_until(stop)).map_err(RunFailure::Halt)?;
        inject(args, stop)?;
        write_run(&args.out, sim.world()).map_err(|e| e.to_string())?;
    }
    if args.timing {
        write_timing(&args.out, &timing::take()).map_err(|e| e.to_string())?;
    }
    println!("{stop} months run; every month's money and goods add up");
    if let (Some(first), Some(last)) = (first, people(&sim)) {
        println!(
            "so do its births, deaths and moves: {first} people at the start, {last} at the end"
        );
    }
    notice(&args.source, &args.out)?;
    Ok(())
}

pub(crate) fn inject(args: &Args, tick: u32) -> Result<(), RunFailure> {
    match args.inject_halt {
        Some(h) if h == tick => Err(RunFailure::Halt(Violation::new(
            tick,
            "injected",
            "--inject-halt".into(),
        ))),
        _ => Ok(()),
    }
}

/// `timing.csv`, one row per span, and each span's median per tick in ms on stdout: spans of
/// one name in one tick add up, except `t2b.good`, which is the tick's slowest good.
pub(crate) fn write_timing(out: &Path, spans: &[timing::Span]) -> std::io::Result<()> {
    let mut csv = String::from("tick,name,good,thread,start_ns,end_ns\n");
    let mut per_tick: BTreeMap<(&str, u32), f64> = BTreeMap::new();
    for s in spans {
        let field = |v: u32| {
            if v == timing::NONE {
                String::new()
            } else {
                v.to_string()
            }
        };
        csv += &format!(
            "{},{},{},{},{},{}\n",
            s.tick,
            s.name,
            field(s.good),
            field(s.thread),
            s.start,
            s.end
        );
        let ms = (s.end - s.start) as f64 / 1e6;
        let slot = per_tick.entry((s.name, s.tick)).or_default();
        *slot = if s.name == "t2b.good" {
            slot.max(ms)
        } else {
            *slot + ms
        };
    }
    std::fs::create_dir_all(out)?;
    std::fs::write(out.join("timing.csv"), csv)?;
    let mut by_name: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for ((name, _), ms) in per_tick {
        by_name.entry(name).or_default().push(ms);
    }
    for (name, mut ms) in by_name {
        ms.sort_by(f64::total_cmp);
        println!(
            "{name:18} median {:8.3} ms over {} ticks",
            ms[ms.len() / 2],
            ms.len()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_without_a_readable_manifest_still_gets_its_bundle() {
        let pack = tempfile::tempdir().unwrap();
        let out = tempfile::tempdir().unwrap();
        let halt = Violation::new(3, "injected", "--inject-halt".into());
        let source = Source::Pack(pack.path().to_owned());
        let hash = pack_hash(&source);
        write_bundle(out.path(), hash.as_deref(), &["run".into()], None, &halt).unwrap();
        let text = std::fs::read_to_string(out.path().join(BUNDLE_FILE)).unwrap();
        assert!(text.contains("pack-hash=unknown\n") && text.contains("halt-tick=3\n"));
    }

    #[test]
    fn the_bundle_names_the_pack_as_the_run_found_it() {
        let pack = tempfile::tempdir().unwrap();
        let out = tempfile::tempdir().unwrap();
        let manifest = pack.path().join("manifest.json");
        std::fs::write(&manifest, b"{\"tables\": 1}").unwrap();
        let source = Source::Pack(pack.path().to_owned());
        let before = pack_hash(&source).unwrap();
        // the folder changes while the run is under way
        std::fs::write(&manifest, b"{\"tables\": 2}").unwrap();
        let halt = Violation::new(3, "injected", "--inject-halt".into());
        write_bundle(out.path(), Some(&before), &["run".into()], None, &halt).unwrap();
        let text = std::fs::read_to_string(out.path().join(BUNDLE_FILE)).unwrap();
        assert!(text.contains(&format!("pack-hash={before}\n")));
        assert_ne!(pack_hash(&source).unwrap(), before);
    }

    #[test]
    fn a_panic_is_a_halt_of_kind_panic_at_the_tick_the_run_last_started() {
        let outcome: Result<(), RunFailure> = caught(|| {
            timing::set_tick(5);
            panic!("payment does not fit the ledger")
        });
        let Err(RunFailure::Halt(v)) = outcome else {
            panic!("a panic must halt the run");
        };
        assert_eq!(
            (v.tick, v.invariant, v.detail.as_str()),
            (5, "panic", "payment does not fit the ledger")
        );
    }
}
