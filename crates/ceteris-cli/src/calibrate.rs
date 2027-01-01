//! `ceteris calibrate`, `gravity`, `scorecard` and `air-share`: calibration, its stability check and the fits it runs.

use super::*;
use ceteris_pack::cache::Cache;

/// `calibrate stability [--storage] [FIXTURE_DIR]`.
pub(crate) fn stability(args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    let mut args = args.peekable();
    let storage = args.next_if(|a| a == "--storage").is_some();
    let fixture = args.next().map_or_else(
        || sources::workspace_root().join("tests/golden/p2-fixture"),
        PathBuf::from,
    );
    if let Some(a) = args.next() {
        return Err(format!("unknown argument '{a}'"));
    }
    let rows = if storage {
        ceteris_calibrate::stability::storage_table(&fixture)?
    } else {
        ceteris_calibrate::stability::table(&fixture)?
    };
    for row in rows {
        println!("{row}");
    }
    Ok(ExitCode::SUCCESS)
}

/// `calibrate rho (--panel FILE | --baci ZIP --hs-key XLSX --tariffs CSV|--gtd-war CSV [--lines ISO3] [--write-panel FILE])
/// [--base YEAR] [--shock YEAR]`: P53 from local projections of a class, pair, year, flow, tariff
/// panel (ADR 0027), read from a file or extracted from BACI and an exporter, importer, year,
/// class, tariff file.
pub(crate) fn rho(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    use ceteris_inference::rho::{Design, estimate, parse_panel, report};
    use ceteris_inference::rho_panel::{Tariffs, extract, hs_classes, years};
    let (mut panel, mut baci, mut hs_key, mut tariffs, mut write_panel) =
        (None, None, None, None, None);
    let (mut gtd_war, mut lines) = (None, None::<String>);
    let mut design = Design {
        base: 2017,
        shock: 2019,
    };
    while let Some(a) = args.next() {
        let mut year = |name: &str| {
            args.next()
                .and_then(|v| v.parse::<i32>().ok())
                .ok_or(format!("{name} needs a year"))
        };
        match a.as_str() {
            "--panel" => panel = args.next().map(PathBuf::from),
            "--baci" => baci = args.next().map(PathBuf::from),
            "--hs-key" => hs_key = args.next().map(PathBuf::from),
            "--tariffs" => tariffs = args.next().map(PathBuf::from),
            "--gtd-war" => gtd_war = args.next().map(PathBuf::from),
            "--lines" => lines = args.next(),
            "--write-panel" => write_panel = args.next().map(PathBuf::from),
            "--base" => design.base = year("--base")?,
            "--shock" => design.shock = year("--shock")?,
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    let read =
        |p: &PathBuf| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let rows = match (panel, baci, hs_key, tariffs.is_some() != gtd_war.is_some()) {
        (Some(p), None, None, false) => parse_panel(&read(&p)?)?,
        (None, Some(b), Some(k), true) => {
            let (classes, years) = (hs_classes(&b, &k)?, years(design, 2024));
            let tariffs = match (&tariffs, &gtd_war) {
                (Some(t), _) => Tariffs::parse(&read(t)?)?,
                (_, Some(w)) => Tariffs::from_gtd_war(w, &classes, &years, lines.is_some())?,
                _ => unreachable!(),
            };
            let rows = extract(&b, &classes, &tariffs, &years, lines.as_deref())?;
            if let Some(out) = write_panel {
                let mut text = String::from("class,pair,year,flow,tariff\n");
                for r in &rows {
                    text += &format!(
                        "{},{},{},{},{}\n",
                        r.class, r.pair, r.year, r.flow, r.tariff
                    );
                }
                std::fs::write(&out, text).map_err(|e| format!("{}: {e}", out.display()))?;
            }
            rows
        }
        _ => {
            return Err(
                "give --panel, or --baci, --hs-key and one of --tariffs or --gtd-war together"
                    .into(),
            );
        }
    };
    let (fits, skipped) = estimate(&rows, design);
    print!("{}", report(&fits, &skipped));
    Ok(if fits.is_empty() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

/// `gravity [--pack DIR] [--write] [--out FILE]`: exit 1 when a stop rule fires.
pub(crate) fn gravity(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    let root = sources::workspace_root();
    let (mut pack, mut write, mut out) = (root.join("data/packs/2000"), false, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--pack" => pack = PathBuf::from(args.next().ok_or("--pack needs a directory")?),
            "--write" => write = true,
            "--out" => out = Some(PathBuf::from(args.next().ok_or("--out needs a file")?)),
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    let out = out.unwrap_or_else(|| root.join(sources::CONFIG_DIR).join("gravity_2000.toml"));
    let est = gravity::estimate(&pack, &Cache::workspace(&root)?)?;
    println!("{}", gravity::report(&est));
    println!("{}", est.notes.json().pretty());
    let fired = gravity::stop_rules(&est);
    for f in &fired {
        println!("stop rule: {f}");
    }
    if write && gravity::write_toml(&est, &out)? {
        println!("wrote {}", out.display());
    }
    Ok(if fired.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// `air-share [--pack DIR] [--data DIR] [--set pooled|us|eu] [--profile]`: the path-consistent
/// estimate of P04d / P04a (ADR 0277), or with `--profile` the grid it starts from.
/// `ceteris scorecard` (score SPEC, Scorecard; #1486): the model's ensemble forecasts against the
/// held-out outcomes of `--source`, opened through the register from the pack cache. Report-only:
/// a miss is a row, and the command exits 0 once the report is written.
pub(crate) fn scorecard(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    use ceteris_score::heldout::Register;
    use ceteris_score::sealed::SealedGate;
    use ceteris_score::vintage::Date;
    let root = sources::workspace_root();
    let mut cache = root.join(fetch::CACHE_DIR);
    let (mut ensembles, mut source, mut gate, mut date, mut out) = (None, None, None, None, None);
    while let Some(a) = args.next() {
        let mut value = |what: &str| args.next().ok_or(format!("{a} needs {what}"));
        match a.as_str() {
            "--ensembles" => ensembles = Some(PathBuf::from(value("a file")?)),
            "--source" => source = Some(value("a source id")?),
            "--cache" => cache = PathBuf::from(value("a directory")?),
            "--sealed-gate" => gate = Some(value("a gate name")?),
            "--date" => date = Some(Date::parse(&value("a date")?)?),
            "--out" => out = Some(PathBuf::from(value("a file")?)),
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    let ensembles = ensembles.ok_or("--ensembles is required")?;
    let source = source.ok_or("--source is required")?;
    let text =
        std::fs::read_to_string(&ensembles).map_err(|e| format!("{}: {e}", ensembles.display()))?;
    let ens = ceteris_score::external::parse(&text)
        .map_err(|e| format!("{}: {e}", ensembles.display()))?;
    let register = Register::load(&root).map_err(|e| e.to_string())?;
    let gate = match (gate, date) {
        (Some(g), Some(d)) => Some(SealedGate::open(&root.join("CHANGELOG.md"), &g, d)?),
        (None, None) => None,
        _ => return Err("--sealed-gate and --date go together".into()),
    };
    let report =
        ceteris_score::scorecard::scorecard(&ens, &register, &cache, &source, gate.as_ref());
    let md = report.markdown();
    match out {
        Some(path) => {
            std::fs::write(&path, md).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        None => print!("{md}"),
    }
    Ok(ExitCode::SUCCESS)
}

pub(crate) fn air_share(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    use ceteris_calibrate::air_share::{
        HS_1996, HS_2002, US_2000, US_2002, estimate, eu_hindcast, pack_countries, profile, trend,
        us_imports,
    };
    use ceteris_calibrate::costs::Transport;
    use ceteris_calibrate::gravity::N_TRADED;
    let root = sources::workspace_root();
    let (mut pack, mut data) = (
        root.join("data/packs/2000"),
        root.join("data/raw/air-shares-2000"),
    );
    let mut set = "pooled".to_owned();
    let mut want_profile = false;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--profile" => want_profile = true,
            "--pack" => pack = PathBuf::from(args.next().ok_or("--pack needs a directory")?),
            "--data" => data = PathBuf::from(args.next().ok_or("--data needs a directory")?),
            "--set" => set = args.next().ok_or("--set needs pooled, us or eu")?,
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    let cache = Cache::workspace(&root)?;
    let codes = pack_countries(&pack)?;
    let (us, us_notes) = us_imports(&data, US_2000, HS_1996, &cache, &codes)?;
    println!("us 2000 {us_notes:?}");
    let mut obs = Vec::new();
    if set != "eu" {
        obs.extend(us.iter().cloned());
    }
    if set != "us" {
        let (us02, notes02) = us_imports(&data, US_2002, HS_2002, &cache, &codes)?;
        println!("us 2002 {notes02:?}");
        let shift = trend(&us, &us02);
        println!("trend 2002 to 2000, log-odds by good {shift:?}");
        let (eu, eu_notes) = eu_hindcast(&data, &cache, &codes, &shift)?;
        println!("eu 2000 hindcast {eu_notes:?}");
        obs.extend(eu);
    }
    if !["pooled", "us", "eu"].contains(&set.as_str()) {
        return Err(format!("--set {set}: expected pooled, us or eu"));
    }
    println!("set {set}, cells {}", obs.len());
    let all = TradeParams::default().theta;
    let theta: [f64; N_TRADED] = std::array::from_fn(|g| all[g]);
    let base = Transport::default();
    if want_profile {
        for point in profile(&pack, &obs, &theta, &base)? {
            println!("{point:?}");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let est = estimate(&pack, &obs, &theta, &base)?;
    println!("{est:?}");
    println!(
        "P04d / P04a {:.4} (P04d {:.4} USD per tonne-km), se of ln r {:.4} (cluster bootstrap, \
         {} of {} replications at a bracket edge) and {:.4} (curvature), 90% interval {:.4} to {:.4}",
        est.ratio,
        est.ratio * base.per_tkm[0],
        est.se_ln_bootstrap,
        est.at_edge,
        ceteris_calibrate::air_share::BOOT_REPLICATIONS,
        est.se_ln_curvature,
        est.interval.0,
        est.interval.1
    );
    Ok(ExitCode::SUCCESS)
}

/// `calibrate --pack DIR [--no-border-fit] [--epsilon-from FILE [--refit-border]] | --inputs DIR
/// [--out DIR]`: exit 1 without a calibration.
pub(crate) fn calibrate(args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    let mut args = args.peekable();
    if args.peek().map(String::as_str) == Some("stability") {
        args.next();
        return stability(args);
    }
    if args.peek().map(String::as_str) == Some("rho") {
        args.next();
        return rho(args);
    }
    let (mut pack, mut inputs, mut out, mut fit_border) = (None, None, None, true);
    let (mut storage, mut fit_epsilon, mut epsilon_on) = (StorageMode::Off, false, true);
    let mut fit_cache = None;
    let mut epsilon_from: Option<PathBuf> = None;
    let mut refit_border = false;
    let mut fit_at: Option<f64> = None;
    let mut iceberg_paths = false;
    let mut limits = Limits::default();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--per-good-sinkhorn" => limits.accel = Accel::PerGood,
            "--outer-restart" => {
                let k = args.next().ok_or("--outer-restart needs a factor")?;
                limits.outer_restart =
                    Some(k.parse().map_err(|_| "--outer-restart needs a number")?);
            }
            "--fit-epsilon" => fit_epsilon = true,
            "--fit-at-epsilon" => {
                fit_epsilon = true;
                fit_at = Some(
                    args.next()
                        .and_then(|v| v.parse().ok())
                        .ok_or("--fit-at-epsilon needs a number")?,
                );
            }
            "--no-epsilon-fit" => epsilon_on = false,
            "--fit-cache" => {
                fit_cache = Some(PathBuf::from(
                    args.next().ok_or("--fit-cache needs a directory")?,
                ))
            }
            "--epsilon-from" => {
                epsilon_from = Some(PathBuf::from(
                    args.next().ok_or("--epsilon-from needs an epsilon.json")?,
                ))
            }
            "--refit-border" => refit_border = true,
            "--no-border-fit" => fit_border = false,
            "--storage" => storage = StorageMode::On,
            "--re-storage" => storage = StorageMode::Re,
            "--iceberg-paths" => iceberg_paths = true,
            "--pack" => {
                pack = Some(PathBuf::from(
                    args.next().ok_or("--pack needs a directory")?,
                ))
            }
            "--inputs" => {
                inputs = Some(PathBuf::from(
                    args.next().ok_or("--inputs needs a directory")?,
                ))
            }
            "--out" => out = Some(PathBuf::from(args.next().ok_or("--out needs a directory")?)),
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    // --refit-border replaces the nu of the fit --epsilon-from reads (RFC 0490 D1): without that
    // file, or with the border or the distance cost off, there is no file nu to replace
    if refit_border && (epsilon_from.is_none() || !fit_border || !epsilon_on || fit_epsilon) {
        return Err(
            "--refit-border needs --epsilon-from, with the border fit and the distance cost on"
                .into(),
        );
    }
    // the refit reads the pack's own ICIO targets: --inputs has none
    if refit_border && pack.is_none() {
        return Err("--refit-border needs --pack".into());
    }
    // The export of a pack lives until the reference has read it.
    let mut export = None;
    let (dir, u_star, pack_province, out, pack) = match (pack, inputs) {
        (Some(pack), None) => {
            let canonical =
                std::fs::canonicalize(&pack).map_err(|e| format!("{}: {e}", pack.display()))?;
            let name = canonical
                .file_name()
                .map(|n| n.to_owned())
                .ok_or("--pack names no directory")?;
            let out = out.unwrap_or_else(|| {
                sources::workspace_root()
                    .join("target/calibration")
                    .join(name)
            });
            if std::fs::canonicalize(&out).is_ok_and(|o| o == canonical) {
                return Err(
                    "--out is the pack: write the tables elsewhere and copy them in".into(),
                );
            }
            let tmp = tempfile::tempdir().map_err(|e| format!("temporary directory: {e}"))?;
            ceteris_calibrate::export_pack(&pack, tmp.path(), storage, paths(iceberg_paths))?;
            let pack_province = calibration::read_pack_provinces(tmp.path())?;
            let u_star = calibration::read_u_star(&pack)?;
            let dir = export.insert(tmp).path().to_owned();
            (dir, Some(u_star), Some(pack_province), out, Some(pack))
        }
        (None, Some(_)) if !fit_border => return Err("--no-border-fit needs --pack".into()),
        (None, Some(_)) if storage != StorageMode::Off || iceberg_paths => {
            return Err("--storage, --re-storage and --iceberg-paths need --pack".into());
        }
        (None, Some(inputs)) => (inputs, None, None, out.ok_or("--inputs needs --out")?, None),
        _ => return Err("choose one input with --pack or --inputs".into()),
    };
    let mut inp = reference_io::load(&dir)?;
    drop(export);
    if fit_epsilon {
        let pack = pack.as_ref().filter(|_| fit_border);
        let pack = pack.ok_or("--fit-epsilon needs --pack and the border fit")?;
        return fit_epsilon_driver(&inp, pack, &out, fit_cache.as_deref(), fit_at);
    }
    let u_star = u_star.unwrap_or_else(|| inp.u_star.clone());
    let pack_province = pack_province.unwrap_or_else(|| (0..inp.n_provinces()).collect());
    let mut progress = |line: &str| println!("{line}");
    // A pack's border friction is fitted to ICIO's cross-border shares (ADR 0092) before the
    // steady state; the fixture keeps its own.
    let mut distance = None;
    let icio = match &pack {
        Some(_) if !fit_border => {
            println!(
                "border friction: kept at {:?} (--no-border-fit)",
                inp.border_nu
            );
            None
        }
        Some(pack) if epsilon_on => {
            // ADR 0272: the dark distance cost and the border friction are fitted together
            let n_traded = inp.traded.iter().filter(|&&t| t).count();
            let groups = border::friction_groups(&inp.theta_class[..n_traded]);
            let (target, icio) = border::target_shares(pack, &groups)?;
            // epsilon, ln d_0 and nu of a fit written earlier by --fit-epsilon, or a fit now;
            // `file_fit` is the fit read, whose nu --refit-border replaces below
            let mut file_fit = None;
            let (epsilon, ln_d0, scale, nu, ln_d) = match &epsilon_from {
                Some(file) => {
                    let fit = epsilon::read_fit(file)?;
                    // the tables' static digest holds P01 at the inputs' theta: a fit made at
                    // another theta_2 belongs to other inputs
                    if let Some(t) = fit.theta2
                        && !epsilon::theta_matches(t, inp.theta[epsilon::THETA_GOOD])
                    {
                        return Err(theta_moved(file, t, inp.theta[epsilon::THETA_GOOD]));
                    }
                    let epsilon::FitFile {
                        epsilon,
                        ln_d0,
                        scale,
                        nu,
                        ..
                    } = file_fit.insert(fit).clone();
                    let data = ceteris_calibrate::epsilon::pack_data(
                        pack,
                        &Cache::workspace(&sources::workspace_root())?,
                    )?;
                    println!(
                        "distance cost: epsilon {epsilon} read from {}",
                        file.display()
                    );
                    (epsilon, ln_d0, scale, nu, data.ln_d)
                }
                None => {
                    let Some((fit, ln_d)) = run_epsilon_fit(
                        &inp,
                        pack,
                        fit_cache.as_deref(),
                        None,
                        limits,
                        None,
                        &mut progress,
                    )?
                    else {
                        return Ok(ExitCode::FAILURE);
                    };
                    let t = &fit.trial;
                    println!(
                        "distance cost: epsilon {} ({} trials), pooled coefficient {} against the data's {}, \
                         epsilon scale {:?}",
                        t.epsilon, fit.evaluations, t.pooled, fit.data_pooled, t.scale
                    );
                    // kept before anything else can fail, so the steady state can be solved again
                    // from it with --epsilon-from instead of a second fit
                    std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
                    let file = out.join("epsilon.json");
                    std::fs::write(&file, fit.json().pretty())
                        .map_err(|e| format!("{}: {e}", file.display()))?;
                    println!("wrote {}", file.display());
                    // the tables' static digest holds P01 at the inputs' theta_2, which the run
                    // takes (TradeParams::fitted): nu and s_c fitted at another theta_2 would be
                    // solved at a theta the run does not use
                    if !epsilon::theta_matches(t.theta2, inp.theta[epsilon::THETA_GOOD]) {
                        return Err(theta_moved(&file, t.theta2, inp.theta[epsilon::THETA_GOOD]));
                    }
                    (
                        t.epsilon,
                        t.ln_d0.clone(),
                        t.scale.clone(),
                        t.fit.nu.clone(),
                        ln_d,
                    )
                }
            };
            let d = calibration::Distance {
                epsilon,
                ln_d0,
                scale,
                ln_d,
            };
            inp = epsilon::at_distance(&inp, &d)?;
            // a fit read from a file gives its own nu, or with --refit-border its epsilon, ln d_0
            // and scale alone, nu fitted on this pack to its own ICIO shares (RFC 0490 D1)
            let nu = match &file_fit {
                Some(fit) => {
                    let refit = refit_border.then_some((&target[..], &icio[..]));
                    if refit_border {
                        println!(
                            "border friction: the file's nu {nu:?} is not applied \
                             (--refit-border); ICIO cross-border share by group {groups:?}: \
                             {target:?}"
                        );
                    }
                    match fit.border_nu(&inp, &groups, refit, limits, &mut progress) {
                        Ok(nu) => nu,
                        Err(e) => {
                            eprintln!("no calibration: {e}");
                            return Ok(ExitCode::FAILURE);
                        }
                    }
                }
                None => nu,
            };
            println!("border friction: nu {nu:?}");
            inp = border::at_border_nu(&inp, &border::nu_of_goods(&groups, &nu, &inp.border_nu))?;
            distance = (epsilon > 0.0).then_some(d);
            Some((icio, groups))
        }
        Some(pack) => {
            let n_traded = inp.traded.iter().filter(|&&t| t).count();
            let groups = border::friction_groups(&inp.theta_class[..n_traded]);
            let (target, icio) = border::target_shares(pack, &groups)?;
            println!("border friction: ICIO cross-border share by group {groups:?}: {target:?}");
            let fit =
                match border::fit_border_nu(&inp, &groups, &target, &icio, limits, &mut progress) {
                    Ok(fit) => fit,
                    Err(e) => {
                        eprintln!("no calibration: {e}");
                        return Ok(ExitCode::FAILURE);
                    }
                };
            println!(
                "border friction: nu {:?}, share {:?}, clamped at nu 0 {:?}, {} evaluations",
                fit.nu, fit.share, fit.clamped, fit.evaluations
            );
            inp = border::at_border_nu(&inp, &fit.nu_of_goods(&inp.border_nu))?;
            Some((icio, groups))
        }
        None => None,
    };
    let s = match ceteris_calibrate::run(&inp, &u_star, &pack_province, &out, limits, &mut progress)
    {
        Ok(s) => s,
        Err(e) => {
            eprintln!("no calibration: {e}");
            return Ok(ExitCode::FAILURE);
        }
    };
    match &distance {
        Some(d) => calibration::write_distance(&out, d)?,
        None => calibration::clear_distance(&out)?,
    }
    if let Some((icio, groups)) = icio {
        let mut spend = s.spend_hh.clone();
        for (a, b) in spend.data.iter_mut().zip(&s.spend_int.data) {
            *a += b;
        }
        let share = border::cross_border_shares(&inp, &s.price, &spend, &icio, &groups)?;
        println!("border friction at the steady state: cross-border share {share:?}");
    }
    println!("{}", summary::summary(&inp, &s).pretty());
    println!("wrote {}", out.display());
    Ok(ExitCode::SUCCESS)
}

/// The refusal of a fit in `file` whose theta_2 is not the inputs' own.
pub(crate) fn theta_moved(file: &Path, fitted: f64, inputs: f64) -> String {
    format!(
        "{}: fitted theta_2 {fitted} is not the inputs' {inputs}; set GOOD2_THETA_FITTED to it, \
         then calibrate again with --epsilon-from {} (scripts/flagship.sh resume)",
        file.display(),
        file.display()
    )
}

/// The dark distance cost of ADR 0272 fitted to the data's pooled distance coefficient, the
/// border friction refitted at each trial: the fit and the country-pair `ln d` it used.
pub(crate) fn run_epsilon_fit(
    inp: &reference_io::Inputs,
    pack: &Path,
    cache: Option<&Path>,
    fixed: Option<f64>,
    limits: Limits,
    log: Option<&ceteris_calibrate::run_log::RunLog>,
    progress: &mut dyn FnMut(&str),
) -> Result<Option<(ceteris_calibrate::epsilon::EpsilonFit, Vec<f64>)>, String> {
    use ceteris_calibrate::epsilon::{
        Targets, fit_epsilon_at, fit_epsilon_cached, fit_epsilon_logged, pack_data,
    };
    let n_traded = inp.traded.iter().filter(|&&t| t).count();
    let theta_class = &inp.theta_class[..n_traded];
    let groups = border::friction_groups(theta_class);
    let (nu_target, icio) = border::target_shares(pack, &groups)?;
    let data = pack_data(pack, &Cache::workspace(&sources::workspace_root())?)?;
    let t = Targets {
        // good 2 of the ten holds coal, ores and stone, which no class fits; of the fifty each has its own class (RFC 0711)
        theta_fit: inp.traded.len() == ceteris_pack::econ::goods::TEN.len(),
        nu_target: &nu_target,
        icio: &icio,
        theta_class,
        ln_d: &data.ln_d,
        gravity: &data.gravity,
        data_flows: &data.data_flows,
    };
    let fit = match (log, fixed) {
        (Some(l), _) => {
            // flushed per line: println! is line-buffered, so a redirected log grows live
            let live = |line: &str| println!("{line}");
            for line in ceteris_calibrate::epsilon::preflight(inp, &t)? {
                live(&line);
            }
            fit_epsilon_logged(inp, &t, limits, cache, fixed, l, &live)
        }
        (None, Some(e)) => fit_epsilon_at(inp, &t, e, limits, cache, progress),
        (None, None) => fit_epsilon_cached(inp, &t, limits, cache, progress),
    };
    match fit {
        Ok(fit) => {
            if !fit.at_zero {
                match ceteris_calibrate::epsilon::held_out_checks(
                    inp, &t, &fit.trial, &data, limits,
                ) {
                    Ok(h) => {
                        print!("{}", h.report());
                        if let Some(l) = log {
                            l.checkpoint("held_out_checks", h.json());
                        }
                    }
                    Err(e) => eprintln!("held-out checks failed: {e}"),
                }
            }
            Ok(Some((fit, data.ln_d)))
        }
        Err(e) => {
            eprintln!("no epsilon fit: {e}");
            if let Some(l) = log {
                l.finish(
                    false,
                    ceteris_calibrate::json::Json::Null,
                    &[format!("no epsilon fit: {e}")],
                );
            }
            Ok(None)
        }
    }
}

/// `calibrate --pack DIR --fit-epsilon`: only the epsilon fit, written as `epsilon.json` into the
/// output directory, no calibration tables.
pub(crate) fn fit_epsilon_driver(
    inp: &reference_io::Inputs,
    pack: &Path,
    out: &Path,
    cache: Option<&Path>,
    fixed: Option<f64>,
) -> Result<ExitCode, String> {
    let mut progress = |line: &str| println!("{line}");
    let log = ceteris_calibrate::run_log::RunLog::new(out)?;
    let probe = out.join(".preflight");
    std::fs::write(&probe, b"").map_err(|e| format!("preflight: {}: {e}", probe.display()))?;
    let _ = std::fs::remove_file(&probe);
    let Some((fit, _)) = run_epsilon_fit(
        inp,
        pack,
        cache,
        fixed,
        Limits::default(),
        Some(&log),
        &mut progress,
    )
    .inspect_err(|e| {
        log.finish(
            false,
            ceteris_calibrate::json::Json::Null,
            std::slice::from_ref(e),
        )
    })?
    else {
        return Ok(ExitCode::FAILURE);
    };
    let json = fit.json().pretty();
    println!("{json}");
    log.finish(true, fit.json(), &[]);
    let file = out.join("epsilon.json");
    std::fs::write(&file, json).map_err(|e| format!("{}: {e}", file.display()))?;
    println!("wrote {}", file.display());
    Ok(ExitCode::SUCCESS)
}
