//! The workbench verbs over a scenario file (`ceteris_run::commands::REGISTRY`): new, fork, edit, diff, share, run FILE, fetch, bisect, ensemble, effects, blame, explain and serve.

use super::*;

/// The scenario-file verbs of the workbench registry (`ceteris_run::commands::REGISTRY`).
pub(crate) fn scenario_verb(verb: &str, args: Vec<String>) -> Result<ExitCode, String> {
    use ceteris_run::commands as c;
    let (operands, flags): (usize, &[&str]) = match verb {
        "new" => (1, &["--pack-hash", "--engine", "--start-year", "--seeds"]),
        "fork" => (1, &["--from", "--at", "--id"]),
        "edit" => (
            1,
            &[
                "--branch", "--at", "--kind", "--target", "--value", "--query",
            ],
        ),
        "rebase" => (1, &["--branch", "--onto", "--at"]),
        "cherry-pick" => (1, &["--from", "--onto", "--edits"]),
        "resimulate" => (1, &["--out", "--pack"]),
        "share" => (1, &["--branch", "--seed"]),
        _ => (3, &[]),
    };
    let mut takes: Vec<(&str, bool)> = flags.iter().map(|f| (*f, true)).collect();
    if verb == "resimulate" {
        takes.push(("--fixture", false));
    }
    strict(&args, operands, &takes)?;
    let file = args.first().ok_or("expected a scenario FILE")?;
    let flag = |name: &str| -> Option<&str> {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1).map(String::as_str)
    };
    let need = |name: &str| flag(name).ok_or(format!("missing {name}"));
    let num = |name: &str| -> Result<u32, String> {
        need(name)?
            .parse()
            .map_err(|_| format!("{name} wants a tick"))
    };
    let read = || -> Result<ceteris_run::Scenario, String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
        ceteris_run::Scenario::parse(&text).map_err(|e| e.to_string())
    };
    let write = |s: &ceteris_run::Scenario| {
        std::fs::write(file, s.to_toml()).map_err(|e| format!("{file}: {e}"))
    };
    match verb {
        "new" => {
            let seeds = match flag("--seeds") {
                Some(s) => s
                    .split(',')
                    .map(|s| s.parse().map_err(|_| "--seeds wants numbers".to_string()))
                    .collect::<Result<Vec<u64>, _>>()?,
                None => c::default_seeds(),
            };
            let start_year = match flag("--start-year") {
                Some(y) => y
                    .parse()
                    .map_err(|_| "--start-year wants a year".to_string())?,
                None => ceteris_run::FIXTURE_YEAR,
            };
            write(&c::new_scenario(
                need("--pack-hash")?,
                start_year,
                need("--engine")?,
                seeds,
            ))?;
        }
        "fork" => {
            let s = c::fork(&read()?, need("--from")?, num("--at")?, need("--id")?)
                .map_err(|e| e.to_string())?;
            write(&s)?;
        }
        "edit" => {
            let kind = need("--kind")?;
            let kind = ceteris_run::EditKind::from_name(kind)
                .ok_or(format!("unknown edit kind `{kind}`"))?;
            let value = need("--value")?
                .parse()
                .map_err(|_| "--value wants a number".to_string())?;
            let edit = c::user_edit(
                num("--at")?,
                kind,
                need("--target")?,
                value,
                flag("--query").map(String::from),
            );
            write(&c::add_edit(&read()?, need("--branch")?, edit).map_err(|e| e.to_string())?)?;
        }
        "rebase" => {
            let (s, skipped) =
                c::rebase(&read()?, need("--branch")?, need("--onto")?, num("--at")?)
                    .map_err(|e| e.to_string())?;
            write(&s)?;
            skipped.iter().for_each(|l| println!("{l}"));
        }
        "cherry-pick" => {
            let picks = need("--edits")?
                .split(',')
                .map(|s| s.parse().map_err(|_| "--edits wants indices".to_string()))
                .collect::<Result<Vec<usize>, _>>()?;
            let (s, skipped) = c::cherry_pick(&read()?, need("--from")?, need("--onto")?, &picks)
                .map_err(|e| e.to_string())?;
            write(&s)?;
            skipped.iter().for_each(|l| println!("{l}"));
        }
        "resimulate" => {
            let out = need("--out")?;
            let exists = || format!("{out}: exists; re-simulating never overwrites a file");
            if Path::new(out).symlink_metadata().is_ok() {
                return Err(exists());
            }
            let pack_hash = source_pack_hash(&source_flag(&args)?)?;
            let s = read()?.resimulated(&ceteris_run::engine_id(), &pack_hash);
            // Created new: an entry that appeared since the check above, a link included, is
            // refused, not written through.
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(out)
                .map_err(|e| match e.kind() {
                    std::io::ErrorKind::AlreadyExists => exists(),
                    _ => format!("{out}: {e}"),
                })?;
            std::io::Write::write_all(&mut file, s.to_toml().as_bytes())
                .map_err(|e| format!("{out}: {e}"))?;
            println!("{out}: engine {}, pack {pack_hash}", s.engine);
        }
        "share" => {
            let seed = need("--seed")?
                .parse()
                .map_err(|_| "--seed wants a number".to_string())?;
            println!(
                "{}",
                c::share(&read()?, need("--branch")?, seed).map_err(|e| e.to_string())?
            );
        }
        _ => {
            let (a, b) = (
                args.get(1).ok_or("expected two branches")?,
                args.get(2).ok_or("expected two branches")?,
            );
            for line in c::diff(&read()?, a, b).map_err(|e| e.to_string())? {
                println!("{line}");
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// `serve --scenario FILE --tables DIR --token-file F [--port P]`: the read-only API on
/// 127.0.0.1 (default port 7878). A missing token file is created with a random token (mode
/// 0600). Runs until killed and closes new connections when all 32 handlers are busy.
/// `api schema` prints the tables.
pub(crate) fn serve_verb(command: &str, args: Vec<String>) -> Result<ExitCode, String> {
    use std::io::Read;

    if command == "api" {
        strict(&args, 1, &[])?;
        if args.first().map(String::as_str) != Some("schema") {
            return Err("expected api schema".into());
        }
        for (table, cols) in ceteris_run::outputs::TABLES {
            let cols: Vec<String> = cols.iter().map(|(c, k)| format!("{c}:{k:?}")).collect();
            println!("{table}({})", cols.join(", "));
        }
        return Ok(ExitCode::SUCCESS);
    }
    let flag = |name: &str| -> Option<&str> {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1).map(String::as_str)
    };
    let need = |name: &str| flag(name).ok_or(format!("missing {name}"));
    strict(
        &args,
        0,
        &[
            ("--scenario", true),
            ("--tables", true),
            ("--token-file", true),
            ("--port", true),
        ],
    )?;
    let file = need("--scenario")?;
    let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let scenario = ceteris_run::Scenario::parse(&text).map_err(|e| e.to_string())?;
    let port: u16 = flag("--port")
        .unwrap_or("7878")
        .parse()
        .map_err(|_| "--port wants a number".to_string())?;
    let token_path = PathBuf::from(need("--token-file")?);
    let token = match std::fs::read_to_string(&token_path) {
        Ok(t) => t.trim().to_string(),
        Err(_) => {
            let mut raw = [0u8; 16];
            std::fs::File::open("/dev/urandom")
                .and_then(|mut f| f.read_exact(&mut raw))
                .map_err(|e| format!("cannot draw a token: {e}"))?;
            let token: String = raw.iter().map(|b| format!("{b:02x}")).collect();
            // Created new with mode 0600, so the token is never readable by others, and an
            // entry that appeared at the path meanwhile is refused rather than overwritten.
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
            let shown = |e: std::io::Error| format!("{}: {e}", token_path.display());
            let mut file = options.open(&token_path).map_err(shown)?;
            std::io::Write::write_all(&mut file, format!("{token}\n").as_bytes()).map_err(shown)?;
            token
        }
    };
    let server = Arc::new(ceteris_run::serve::Server::new(
        token,
        scenario,
        PathBuf::from(need("--tables")?),
    ));
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let listener = ceteris_run::serve::bind(addr).map_err(|e| e.to_string())?;
    println!(
        "listening on {}",
        listener.local_addr().map_err(|e| e.to_string())?
    );
    const MAX_CONNECTIONS: usize = 32;
    let mut workers: Vec<std::thread::JoinHandle<_>> = Vec::with_capacity(MAX_CONNECTIONS);
    for stream in listener.incoming().flatten() {
        workers.retain(|worker| !worker.is_finished());
        if workers.len() == MAX_CONNECTIONS {
            continue;
        }
        let server = Arc::clone(&server);
        // Failure to allocate a worker closes this connection without stopping the listener.
        if let Ok(worker) = std::thread::Builder::new().spawn(move || server.serve(stream)) {
            workers.push(worker);
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// One member of a scenario branch run to `ticks`: seed `seed`, the register priors drawn for it
/// and the branch's edit log, with the declared outcomes at the last tick.
pub(crate) fn scenario_member(
    scenario: &ceteris_run::Scenario,
    branch: &str,
    seed: u64,
    ticks: u32,
    source: &Source,
) -> Result<ceteris_econ::ensemble::Member<Vec<(&'static str, f64)>>, RunFailure> {
    use ceteris_econ::ensemble::{MemberError, outcomes, run_member};
    use ceteris_run::ensemble::register_priors;

    let inputs = source.load(true)?;
    let base = (EconParams::default(), inputs.trade_params());
    let log = inputs.scenario_log(scenario, branch)?;
    run_member(
        &Arc::new(inputs),
        &base,
        &register_priors(),
        &log,
        seed,
        ticks,
        outcomes,
    )
    .map_err(|e| match e {
        MemberError::Invariant(v) => RunFailure::Halt(v),
        e => RunFailure::Other(format!("{e:?}")),
    })
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The scenario `file`, pinned to this engine and to the pack `source` runs on (ADR 0440): a
/// scenario made with another engine or pack is refused with the mismatch, a template
/// (`UNPINNED`) takes this build. One whose `start_year` is not the pack's year is refused too
/// (ADR 0813).
pub(crate) fn open_scenario(file: &str, source: &Source) -> Result<ceteris_run::Scenario, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
    let mut scenario = ceteris_run::Scenario::parse(&text).map_err(|e| e.to_string())?;
    scenario
        .pin(&ceteris_run::engine_id(), &source_pack_hash(source)?)
        .map_err(|e| format!("{file}: {e}"))?;
    scenario
        .check_year(source_year(source)?)
        .map_err(|e| format!("{file}: {e}"))?;
    Ok(scenario)
}

/// The origin year of the pack `source` runs on: the manifest's, or the fixture's.
pub(crate) fn source_year(source: &Source) -> Result<u32, String> {
    match source {
        Source::Pack(dir) => {
            let year = ceteris_pack::manifest::year(dir)?;
            u32::try_from(year).map_err(|_| format!("{}: year {year} out of range", dir.display()))
        }
        Source::Fixture => Ok(ceteris_run::FIXTURE_YEAR),
    }
}

/// The pack hash a scenario pins: the pack's manifest hash, or [`ceteris_run::FIXTURE_PACK`] for
/// the built-in fixture.
pub(crate) fn source_pack_hash(source: &Source) -> Result<String, String> {
    match source {
        Source::Pack(dir) => ceteris_pack::manifest::pack_hash(dir),
        Source::Fixture => Ok(ceteris_run::FIXTURE_PACK.to_string()),
    }
}

/// `--fixture` or `--pack DIR` of a workbench verb.
pub(crate) fn source_flag(args: &[String]) -> Result<Source, String> {
    let pack = args
        .iter()
        .position(|a| a == "--pack")
        .and_then(|at| args.get(at + 1));
    match (pack, args.iter().any(|a| a == "--fixture")) {
        (Some(dir), false) => Ok(Source::Pack(PathBuf::from(dir))),
        (None, true) => Ok(Source::Fixture),
        _ => Err("choose an input with --fixture or --pack DIR".into()),
    }
}

/// `fetch HASH --scenario FILE --ticks N --fixture|--pack DIR`: finds the (branch, seed) of the
/// scenario file whose run hash is HASH, recomputes that member to `ticks` and prints its state
/// hash. Pulling chunks from a mirror is not built.
pub(crate) fn fetch_verb(args: Vec<String>) -> Result<ExitCode, String> {
    strict(
        &args,
        1,
        &[
            ("--scenario", true),
            ("--ticks", true),
            ("--pack", true),
            ("--fixture", false),
        ],
    )?;
    let hash = args.first().ok_or("expected a run HASH")?;
    let flag = |name: &str| -> Option<&str> {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1).map(String::as_str)
    };
    let need = |name: &str| flag(name).ok_or(format!("missing {name}"));
    let file = need("--scenario")?;
    let source = source_flag(&args)?;
    let scenario = open_scenario(file, &source)?;
    let ticks: u32 = need("--ticks")?
        .parse()
        .map_err(|_| "--ticks wants a count".to_string())?;
    let (branch, seed) = scenario
        .find_run(hash)
        .map_err(|e| e.to_string())?
        .ok_or("no branch and seed of the scenario has that run hash")?;
    let m = scenario_member(&scenario, branch, seed, ticks, &source).map_err(|e| match e {
        RunFailure::Halt(v) => v.to_string(),
        RunFailure::Other(e) => e,
    })?;
    println!(
        "{branch} seed {seed} tick {ticks} state {}",
        hex(&m.state_hash)
    );
    Ok(ExitCode::SUCCESS)
}

/// `run FILE --branch B --seed S --ticks N --fixture|--pack DIR [--inject-halt TICK] --out DIR`:
/// runs member S of a scenario branch, writes its declared outcomes at tick N to `outcomes.arrow`
/// (member is S's position in the scenario's seeds) and prints the run and state hashes. A halt
/// writes `OUT/bundle/` with a copy of the scenario file, which `replay` runs again (ADR 0214).
pub(crate) fn scenario_run_verb(args: Vec<String>) -> Result<ExitCode, String> {
    let pack_hash = source_flag(&args).ok().as_ref().and_then(pack_hash);
    match caught(|| scenario_run_core(&args)) {
        Ok(line) => {
            println!("{line}");
            Ok(ExitCode::SUCCESS)
        }
        Err(RunFailure::Other(e)) => Err(e),
        Err(RunFailure::Halt(v)) => {
            let at = args.iter().position(|a| a == "--out");
            let out = at.and_then(|i| args.get(i + 1)).ok_or("missing --out")?;
            let dir = Path::new(out).join("bundle");
            let file = PathBuf::from(&args[0]);
            let argv: Vec<String> = std::iter::once(SCENARIO_FILE.to_string())
                .chain(
                    (args.iter().enumerate().skip(1))
                        .filter(|(i, _)| at.is_none_or(|o| *i != o && *i != o + 1))
                        .map(|(_, a)| a.clone()),
                )
                .collect();
            write_bundle(&dir, pack_hash.as_deref(), &argv, Some(&file), &v)?;
            Err(format!("halted, bundle in {}: {v}", dir.display()))
        }
    }
}

/// [`scenario_run_verb`] up to the line it prints; a halt, `--inject-halt TICK` included, is
/// [`RunFailure::Halt`].
pub(crate) fn scenario_run_core(args: &[String]) -> Result<String, RunFailure> {
    strict(
        args,
        1,
        &[
            ("--branch", true),
            ("--seed", true),
            ("--ticks", true),
            ("--out", true),
            ("--pack", true),
            ("--fixture", false),
            ("--inject-halt", true),
        ],
    )?;
    use ceteris_run::outputs::{Column, batch, ipc};

    let file = args.first().ok_or("expected a scenario FILE")?;
    let flag = |name: &str| -> Option<&str> {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1).map(String::as_str)
    };
    let need = |name: &str| flag(name).ok_or(format!("missing {name}"));
    let source = source_flag(args)?;
    let scenario = open_scenario(file, &source)?;
    let branch = need("--branch")?;
    let seed: u64 = need("--seed")?
        .parse()
        .map_err(|_| "--seed wants a number".to_string())?;
    let member = scenario
        .seeds
        .iter()
        .position(|&s| s == seed)
        .ok_or(format!("seed {seed} is not one of the scenario's seeds"))?;
    let ticks: u32 = need("--ticks")?
        .parse()
        .map_err(|_| "--ticks wants a count".to_string())?;
    let out = PathBuf::from(need("--out")?);
    let inject: Option<u32> = flag("--inject-halt")
        .map(|n| n.parse().map_err(|_| format!("bad tick '{n}'")))
        .transpose()?;
    let run_hash =
        ceteris_run::commands::share(&scenario, branch, seed).map_err(|e| e.to_string())?;
    // An injected halt stops the healthy member at its tick, as in `ceteris run`.
    let stop = inject.map_or(ticks, |h| h.min(ticks));
    let m = scenario_member(&scenario, branch, seed, stop, &source)?;
    if inject == Some(stop) {
        return Err(RunFailure::Halt(Violation::new(
            stop,
            "injected",
            "--inject-halt".into(),
        )));
    }

    let rows = m.outcome.len();
    let table = batch(
        "outcomes",
        vec![
            Column::Text(vec![branch.to_string(); rows]),
            Column::Tick(vec![member as u32; rows]),
            Column::Tick(vec![ticks; rows]),
            Column::Text(m.outcome.iter().map(|(o, _)| (*o).to_string()).collect()),
            Column::Real(m.outcome.iter().map(|(_, v)| *v).collect()),
        ],
    )
    .map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    notice(&source, &out)?;
    let path = out.join("outcomes.arrow");
    std::fs::write(&path, ipc(&table).map_err(|e| e.to_string())?)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(format!(
        "{branch} seed {seed} tick {ticks} run {run_hash} state {}",
        hex(&m.state_hash)
    ))
}

/// `bisect FILE --good A --bad B --ticks N --fixture|--pack DIR [--seed S] [--tol T]`: finds the
/// first of B's own edits after which a declared outcome of member S (the scenario's first seed
/// by default) differs from A's by more than the relative tolerance T (default 1e-9). A must be
/// B's parent: the branch with none of its own edits is then A itself.
pub(crate) fn bisect_verb(args: Vec<String>) -> Result<ExitCode, String> {
    strict(
        &args,
        1,
        &[
            ("--good", true),
            ("--bad", true),
            ("--ticks", true),
            ("--seed", true),
            ("--tol", true),
            ("--pack", true),
            ("--fixture", false),
        ],
    )?;
    use ceteris_econ::ensemble::{outcomes, run_member};
    use ceteris_run::ensemble::register_priors;

    let file = args.first().ok_or("expected a scenario FILE")?;
    let flag = |name: &str| -> Option<&str> {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1).map(String::as_str)
    };
    let need = |name: &str| flag(name).ok_or(format!("missing {name}"));
    let source = source_flag(&args)?;
    let scenario = open_scenario(file, &source)?;
    let (good, bad) = (need("--good")?, need("--bad")?);
    if scenario
        .branch(bad)
        .map_err(|e| e.to_string())?
        .parent
        .as_deref()
        != Some(good)
    {
        return Err(format!("--good must be the parent of {bad}"));
    }
    let ticks: u32 = need("--ticks")?
        .parse()
        .map_err(|_| "--ticks wants a count".to_string())?;
    let seed: u64 = match flag("--seed") {
        Some(s) => s.parse().map_err(|_| "--seed wants a number".to_string())?,
        None => *scenario.seeds.first().ok_or("the scenario has no seeds")?,
    };
    let tol: f64 = match flag("--tol") {
        Some(t) => t.parse().map_err(|_| "--tol wants a number".to_string())?,
        None => 1e-9,
    };
    let inputs = source.load(true)?;
    let base = (EconParams::default(), inputs.trade_params());
    let inputs = Arc::new(inputs);
    let priors = register_priors();
    let run = |s: &ceteris_run::Scenario, branch: &str| -> Result<Vec<f64>, String> {
        let log = inputs.scenario_log(s, branch)?;
        let m = run_member(&inputs, &base, &priors, &log, seed, ticks, |w| {
            outcomes(w)
                .into_iter()
                .map(|(_, v)| v)
                .collect::<Vec<f64>>()
        })
        .map_err(|e| format!("{e:?}"))?;
        Ok(m.outcome)
    };
    let reference = run(&scenario, good)?;
    let mut failure = None;
    let found = ceteris_run::vcs::bisect(&scenario, bad, seed, |cut, id| match run(cut, id) {
        Ok(v) => v
            .iter()
            .zip(&reference)
            .any(|(a, b)| (a - b).abs() > tol * b.abs().max(f64::MIN_POSITIVE)),
        Err(e) => {
            failure = Some(e);
            false
        }
    })
    .map_err(|e| e.to_string())?;
    if let Some(e) = failure {
        return Err(e);
    }
    match found.culprit {
        Some(i) => {
            let e = &scenario.branch(bad).map_err(|e| e.to_string())?.edits[i];
            println!(
                "edit {i}: {} {:?} {} = {} ({} probes)",
                e.tick, e.kind, e.target, e.value, found.probes
            );
        }
        None => println!(
            "no edit of {bad} moves an outcome beyond {tol:e} ({} probes)",
            found.probes
        ),
    }
    Ok(ExitCode::SUCCESS)
}

/// `ensemble` and `effects`: run a branch (and its baseline) over the scenario's seeds, with
/// the register priors drawn per member, and write the `outcomes` and `effects` tables, and
/// `shipping_density` where the network has sea paths (ADR 0654).
pub(crate) fn ensemble_verb(verb: &str, args: Vec<String>) -> Result<ExitCode, String> {
    let mut flags = vec![
        ("--branch", true),
        ("--baseline", true),
        ("--ticks", true),
        ("--pack", true),
        ("--fixture", false),
    ];
    if verb != "blame" {
        flags.push(("--out", true));
    }
    if verb == "explain" {
        flags.push(("--reference", false));
    }
    strict(&args, 1, &flags)?;
    use ceteris_econ::ensemble::{Member, outcomes, province_outcomes, run_pair, sea_tonne_km};
    use ceteris_run::effects::effect;
    use ceteris_run::ensemble::register_priors;
    use ceteris_run::outputs::{Column, batch, ipc, masks, quantiles, shipping_density};

    let file = args.first().ok_or("expected a scenario FILE")?;
    let flag = |name: &str| -> Option<&str> {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1).map(String::as_str)
    };
    let need = |name: &str| flag(name).ok_or(format!("missing {name}"));
    let source = source_flag(&args)?;
    let scenario = open_scenario(file, &source)?;
    let branch = need("--branch")?;
    let baseline = match flag("--baseline") {
        Some(b) => Some(b.to_string()),
        None if verb != "ensemble" => scenario
            .branch(branch)
            .map_err(|e| e.to_string())?
            .parent
            .clone(),
        None => None,
    };
    let baseline = match (verb, baseline) {
        ("effects" | "explain", None) => {
            return Err(format!(
                "{verb} needs --baseline (the branch has no parent)"
            ));
        }
        (_, b) => b,
    };
    let ticks: u32 = need("--ticks")?
        .parse()
        .map_err(|_| "--ticks wants a count".to_string())?;
    let out = if verb == "blame" {
        PathBuf::new()
    } else {
        PathBuf::from(need("--out")?)
    };

    let inputs = source.load(true)?;
    let base = (EconParams::default(), inputs.trade_params());
    let inputs = Arc::new(inputs);
    let branch_log = inputs.scenario_log(&scenario, branch)?;
    let baseline_log = match &baseline {
        Some(b) => inputs.scenario_log(&scenario, b)?,
        None => Vec::new(),
    };
    let priors = register_priors();
    if verb == "blame" {
        let own: Vec<usize> = (0..branch_log.len())
            .filter(|&i| !baseline_log.contains(&branch_log[i]))
            .collect();
        let edits = (&branch_log[..], &own[..]);
        return blame(&inputs, &base, &priors, edits, &scenario.seeds, ticks);
    }
    if verb == "explain" {
        // ADR 0606: horizons count from the branch's last edit beyond its baseline, or its fork
        let reference = args.iter().any(|a| a == "--reference").then(|| {
            ceteris_compare::compare::edit_month(
                &baseline_log,
                &branch_log,
                scenario.branch(branch).ok().and_then(|b| b.fork_tick),
            )
        });
        let code = explain(
            &inputs,
            &base,
            &priors,
            (&baseline_log, &branch_log),
            &scenario.seeds,
            ticks,
            (branch, baseline.as_deref().expect("explain has a baseline")),
            &out,
            reference,
            &source,
        )?;
        return Ok(code);
    }
    let pair = run_pair(
        &inputs,
        &base,
        &priors,
        (&baseline_log, &branch_log),
        &scenario.seeds,
        ticks,
        |w| (outcomes(w), province_outcomes(w), sea_tonne_km(w)),
    )
    .map_err(|e| format!("{e:?}"))?;

    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    notice(&source, &out)?;
    let (mut who, mut member, mut name, mut value) = (vec![], vec![], vec![], vec![]);
    let mut members = vec![(branch.to_string(), &pair.branch)];
    if let Some(b) = &baseline {
        members.push((b.clone(), &pair.baseline));
    }
    for (id, ms) in &members {
        for (k, m) in ms.iter().enumerate() {
            for (o, v) in &m.outcome.0 {
                who.push(id.clone());
                member.push(k as u32);
                name.push((*o).to_string());
                value.push(*v);
            }
        }
    }
    let rows = who.len();
    let table = batch(
        "outcomes",
        vec![
            Column::Text(who),
            Column::Tick(member),
            Column::Tick(vec![ticks; rows]),
            Column::Text(name),
            Column::Real(value),
        ],
    )
    .map_err(|e| e.to_string())?;
    let write = |name: &str, bytes: Vec<u8>| {
        let path = out.join(name);
        std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    };
    write("outcomes.arrow", ipc(&table).map_err(|e| e.to_string())?)?;
    let mut bands = Vec::new();
    for (id, ms) in &members {
        for (i, (o, _)) in ms[0].outcome.0.iter().enumerate() {
            bands.push((
                id.as_str(),
                *o,
                ms.iter().map(|m| m.outcome.0[i].1).collect(),
            ));
        }
    }
    let table = quantiles(ticks, &bands).map_err(|e| e.to_string())?;
    write("quantiles.arrow", ipc(&table).map_err(|e| e.to_string())?)?;
    if !pair.branch[0].outcome.2.is_empty() {
        let sea: Vec<_> = members
            .iter()
            .map(|(id, ms)| {
                (
                    id.as_str(),
                    ms.iter().map(|m| m.outcome.2.clone()).collect(),
                )
            })
            .collect();
        let table = shipping_density(ticks, &sea).map_err(|e| e.to_string())?;
        write(
            "shipping_density.arrow",
            ipc(&table).map_err(|e| e.to_string())?,
        )?;
    } else {
        // a network without sea paths: no table, and none left from an earlier run
        let stale = out.join("shipping_density.arrow");
        if stale.exists() {
            std::fs::remove_file(&stale).map_err(|e| format!("{}: {e}", stale.display()))?;
        }
    }

    let Some(baseline) = baseline else {
        return Ok(ExitCode::SUCCESS);
    };
    let field = |ms: &[Member<Outcomes>], i: usize| -> Vec<Vec<f64>> {
        ms.iter().map(|m| m.outcome.1[i].1.clone()).collect()
    };
    let fields: Vec<_> = (0..pair.branch[0].outcome.1.len())
        .map(|i| {
            (
                pair.branch[0].outcome.1[i].0,
                field(&pair.branch, i),
                field(&pair.baseline, i),
            )
        })
        .collect();
    let table = masks((branch, &baseline), ticks, &fields).map_err(|e| e.to_string())?;
    write("masks.arrow", ipc(&table).map_err(|e| e.to_string())?)?;
    let n_out = pair.branch[0].outcome.0.len();
    let cols: [Vec<f64>; 7] = Default::default();
    let [
        mut mean,
        mut lo,
        mut hi,
        mut p05,
        mut p50,
        mut p95,
        mut sign,
    ] = cols;
    let mut names = vec![];
    for i in 0..n_out {
        let pick =
            |ms: &[Member<Outcomes>]| ms.iter().map(|m| m.outcome.0[i].1).collect::<Vec<f64>>();
        let e = effect(&pick(&pair.branch), &pick(&pair.baseline), Seed(1));
        let label = pair.branch[0].outcome.0[i].0;
        println!(
            "{label}: {:+.6e} [{:+.6e}, {:+.6e}] sign share {:.2}",
            e.interval.mean, e.interval.lo, e.interval.hi, e.sign_share
        );
        names.push(label.to_string());
        mean.push(e.interval.mean);
        lo.push(e.interval.lo);
        hi.push(e.interval.hi);
        p05.push(e.p05);
        p50.push(e.p50);
        p95.push(e.p95);
        sign.push(e.sign_share);
    }
    let table = batch(
        "effects",
        vec![
            Column::Text(vec![branch.to_string(); n_out]),
            Column::Text(vec![baseline; n_out]),
            Column::Text(names),
            Column::Tick(vec![ticks; n_out]),
            Column::Real(mean),
            Column::Real(lo),
            Column::Real(hi),
            Column::Real(p05),
            Column::Real(p50),
            Column::Real(p95),
            Column::Real(sign),
        ],
    )
    .map_err(|e| e.to_string())?;
    write("effects.arrow", ipc(&table).map_err(|e| e.to_string())?)?;
    Ok(ExitCode::SUCCESS)
}

/// `blame`: the edits at `own` of a branch's log, those beyond its baseline, ranked by their
/// leave-one-out effect with the whole log in every run, averaged over the seeds, per outcome.
pub(crate) fn blame(
    inputs: &Arc<ceteris_econ::inputs::EconInputs>,
    base: &(EconParams, ceteris_trade::TradeParams),
    priors: &[ceteris_run::ensemble::ParamPrior],
    (edits, own): (&[ceteris_run::Edit], &[usize]),
    seeds: &[u64],
    ticks: u32,
) -> Result<ExitCode, String> {
    use ceteris_econ::ensemble::{OUTCOME_NAMES, edit_effects, outcomes};
    use ceteris_run::attribution::blame;

    let all = |w: &ceteris_econ::world::EconWorld| -> Vec<f64> {
        outcomes(w).into_iter().map(|(_, v)| v).collect()
    };
    let per_seed = seeds
        .iter()
        .map(|&k| edit_effects(inputs, base, priors, (edits, own), k, ticks, all))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("{e:?}"))?;
    for (o, name) in OUTCOME_NAMES.iter().enumerate() {
        let mean: Vec<f64> = (0..own.len())
            .map(|i| per_seed.iter().map(|m| m[i][o]).sum::<f64>() / per_seed.len() as f64)
            .collect();
        for i in blame(&mean) {
            let e = &edits[own[i]];
            println!(
                "{name} {:+.6e} edit {i}: {} {:?} {} = {}",
                mean[i], e.tick, e.kind, e.target, e.value
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// `explain --reference` (14.7): [`ceteris_compare::compare::run`], printed as it reads, and
/// the report written as `reference_comparison.arrow` (ADR 0609). The reference exports go under
/// `out/reference/MONTH`.
pub(crate) fn reference_comparison(
    request: &ceteris_compare::compare::Request,
    (branch, baseline): (&str, &str),
    out: &Path,
) -> Result<(), String> {
    use ceteris_compare::comparison::Row;
    use ceteris_run::outputs::{Column, batch, ipc};

    let rows = ceteris_compare::compare::run(request, out, &mut |line| println!("{line}"))?;
    // ADR 0609: the report as the workbench table, horizon by horizon
    let n = rows.len();
    let real = |f: fn(&Row) -> f64| Column::Real(rows.iter().map(f).collect());
    let table = batch(
        "reference_comparison",
        vec![
            Column::Text(vec![branch.to_string(); n]),
            Column::Text(vec![baseline.to_string(); n]),
            Column::Text(rows.iter().map(|r| r.outcome.to_string()).collect()),
            Column::Text(rows.iter().map(|r| r.horizon.to_string()).collect()),
            Column::Tick(rows.iter().map(|r| r.month).collect()),
            real(|r| r.reading.simulated.mean),
            real(|r| r.reading.simulated.lo),
            real(|r| r.reading.simulated.hi),
            real(|r| r.reading.reference),
            Column::Text(rows.iter().map(|r| r.verdict.to_string()).collect()),
        ],
    )
    .map_err(|e| e.to_string())?;
    let path = out.join("reference_comparison.arrow");
    std::fs::write(&path, ipc(&table).map_err(|e| e.to_string())?)
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// `explain`: the Shapley split of the paired effect over the shut-able channels (prices,
/// wages), per member, with bootstrap intervals over members, written as `channel_shares`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn explain(
    inputs: &Arc<ceteris_econ::inputs::EconInputs>,
    base: &(EconParams, ceteris_trade::TradeParams),
    priors: &[ceteris_run::ensemble::ParamPrior],
    logs: (&[ceteris_run::Edit], &[ceteris_run::Edit]),
    seeds: &[u64],
    ticks: u32,
    (branch, baseline): (&str, &str),
    out: &std::path::Path,
    reference: Option<u32>,
    source: &Source,
) -> Result<ExitCode, String> {
    use ceteris_econ::ensemble::{channel_shares, outcomes};
    use ceteris_run::effects::bootstrap_mean;
    use ceteris_run::outputs::{Column, batch, ipc};

    // a calibrated pack's reference is solved at the calibration's own point (#1135)
    let pack = match source {
        Source::Pack(dir) if inputs.steady.is_some() => Some(dir.as_path()),
        _ => None,
    };
    // a bad --reference is refused before any member runs (#1144)
    let reference = reference
        .map(|edit| {
            ceteris_compare::compare::check(inputs, logs, edit, pack).map(|pair| (edit, pair))
        })
        .transpose()?;
    let all = |w: &ceteris_econ::world::EconWorld| -> Vec<f64> {
        outcomes(w).into_iter().map(|(_, v)| v).collect()
    };
    let per_member = seeds
        .iter()
        .map(|&k| channel_shares(inputs, base, priors, logs, k, ticks, all))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("{e:?}"))?;
    let (mut outcome, mut channel) = (vec![], vec![]);
    let (mut share, mut lo, mut hi) = (vec![], vec![], vec![]);
    for (o, name) in ceteris_econ::ensemble::OUTCOME_NAMES.iter().enumerate() {
        let mut rows: Vec<(String, Vec<f64>)> = vec![("direct".into(), vec![])];
        rows.extend(
            ceteris_econ::ensemble::CHANNELS
                .iter()
                .map(|c| (format!("{c:?}").to_lowercase(), vec![])),
        );
        for m in &per_member {
            rows[0].1.push(m[o].direct);
            for (i, (_, v)) in m[o].shares.iter().enumerate() {
                rows[i + 1].1.push(*v);
            }
        }
        for (c, xs) in rows {
            let i = bootstrap_mean(&xs, Seed(1), 1000, 0.9);
            println!("{name} {c}: {:+.6e} [{:+.6e}, {:+.6e}]", i.mean, i.lo, i.hi);
            outcome.push((*name).to_string());
            channel.push(c);
            share.push(i.mean);
            lo.push(i.lo);
            hi.push(i.hi);
        }
    }
    let rows = outcome.len();
    let table = batch(
        "channel_shares",
        vec![
            Column::Text(vec![branch.to_string(); rows]),
            Column::Text(outcome),
            Column::Text(channel),
            Column::Real(share),
            Column::Real(lo),
            Column::Real(hi),
        ],
    )
    .map_err(|e| e.to_string())?;
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;
    // a comparison an earlier run left here is not this run's: only `--reference` writes one
    let stale = out.join("reference_comparison.arrow");
    match std::fs::remove_file(&stale) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("{}: {e}", stale.display()));
        }
        _ => {}
    }
    let path = out.join("channel_shares.arrow");
    std::fs::write(&path, ipc(&table).map_err(|e| e.to_string())?)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    notice(source, out)?;
    // after the channel shares are written, which stand without the reference
    if let Some((edit, pair)) = reference {
        let request = ceteris_compare::compare::Request {
            inputs,
            base,
            priors,
            logs,
            seeds,
            ticks,
            edit,
            pair,
            pack,
        };
        reference_comparison(&request, (branch, baseline), out)?;
    }
    Ok(ExitCode::SUCCESS)
}
