//! `ceteris pack`: source checks, credits, fetch, setup, archive staging, county records, subset, build and imputation checks.

use super::*;

/// `pack check-sources [--profile research|release [--pack DIR]]`: exit 1 when the manifest has
/// problems; `--pack` reads the sources of a built or subset pack's `manifest.json`.
pub(crate) fn check_sources(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    let mut profile = None;
    let mut pack = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--profile" => {
                let name = args.next().ok_or("--profile needs research or release")?;
                profile =
                    Some(Profile::parse(&name).ok_or("--profile must be research or release")?);
            }
            "--pack" => {
                pack = Some(PathBuf::from(
                    args.next().ok_or("--pack needs a directory")?,
                ))
            }
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    if pack.is_some() && profile.is_none() {
        return Err("--pack needs --profile".into());
    }
    let report = sources::check_pack(&sources::workspace_root(), profile, pack.as_deref())?;
    for problem in &report.problems {
        eprintln!("{problem}");
    }
    println!("{}", report.summary());
    Ok(if report.problems.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// `pack credits [--pack DIR]`: the data credits (ADR 0217) of a built or subset pack's
/// sources, or of every source that can feed a pack, as plain text on stdout.
pub(crate) fn credits(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    let mut pack = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--pack" => {
                pack = Some(PathBuf::from(
                    args.next().ok_or("--pack needs a directory")?,
                ))
            }
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    let used = pack.map(|p| sources::manifest_sources(&p)).transpose()?;
    let list = ceteris_pack::credits::credits(ceteris_pack::credits::SOURCES_TOML, used.as_ref())?;
    print!("{}", ceteris_pack::credits::text(&list));
    Ok(ExitCode::SUCCESS)
}

/// `pack fetch [--record]`: exit 1 when a file is unpinned or does not match its pin.
pub(crate) fn fetch_sources(args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    let mut record = false;
    for a in args {
        match a.as_str() {
            "--record" => record = true,
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    // Failures carry the message Python printed; no usage text follows them.
    match fetch::run(&sources::workspace_root(), record) {
        Ok(true) => Ok(ExitCode::SUCCESS),
        Ok(false) => Ok(ExitCode::FAILURE),
        Err(message) => {
            eprintln!("{message}");
            Ok(ExitCode::FAILURE)
        }
    }
}

/// `setup [--from DIR]`: the first-run path (ADR 0215): lists the sources, checks the disk,
/// downloads what is missing and takes manual files from DIR. Exit 1 until every file verifies.
pub(crate) fn setup_verb(args: Vec<String>) -> Result<ExitCode, String> {
    let from = match args.as_slice() {
        [] => None,
        [flag, dir] if flag == "--from" => Some(PathBuf::from(dir)),
        _ => return Err("usage: ceteris setup [--from DIR]".into()),
    };
    let done = ceteris_pack::setup::run(
        &sources::workspace_root(),
        from.as_deref(),
        ceteris_pack::setup::BUILD_BYTES,
        &mut std::io::stdout(),
    )?;
    Ok(if done {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// `pack archive-stage DIR [--source ID]...`: copies the cached files of the `mirror_ok` sources,
/// or of the named ones, into DIR for the source archive (ADR 0215;
/// `scripts/publish_pack_zenodo.sh DIR` uploads them).
pub(crate) fn archive_stage(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    let usage = || "usage: ceteris pack archive-stage DIR [--source ID]...".to_owned();
    let (mut dir, mut only) = (None, std::collections::BTreeSet::new());
    while let Some(a) = args.next() {
        match a.as_str() {
            "--source" => {
                only.insert(args.next().ok_or("--source needs a source id")?);
            }
            _ if a.starts_with('-') || dir.is_some() => return Err(usage()),
            _ => dir = Some(a),
        }
    }
    let dir = dir.ok_or_else(usage)?;
    let root = sources::workspace_root();
    let (files, bytes) = ceteris_pack::setup::stage_archive(
        &root,
        &fetch::workspace_cache(&root)?,
        Path::new(&dir),
        &only,
    )?;
    println!("{files} files, {bytes} bytes staged in {dir}");
    Ok(ExitCode::SUCCESS)
}

/// `pack record-counties`: rewrites `counties.lock.toml` from the geoBoundaries API, downloading
/// the chosen files into the cache.
pub(crate) fn record_counties(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    if let Some(a) = args.next() {
        return Err(format!("unknown argument '{a}'"));
    }
    ceteris_pack::geo::counties::record(&sources::workspace_root())?;
    Ok(ExitCode::SUCCESS)
}

/// `pack subset --pack DIR [--config FILE] --out DIR`: the small CI pack of RFC 0353 from an
/// uncalibrated pack. `--schema` instead prints every table and column of DIR and exits 1 when
/// the config has no aggregation rule for one.
pub(crate) fn subset(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    let (mut pack, mut config, mut out, mut schema) = (None, None, None, false);
    while let Some(a) = args.next() {
        let mut dir = |what: &str| {
            args.next()
                .map(PathBuf::from)
                .ok_or(format!("{what} needs a value"))
        };
        match a.as_str() {
            "--pack" => pack = Some(dir("--pack")?),
            "--config" => config = Some(dir("--config")?),
            "--out" => out = Some(dir("--out")?),
            "--schema" => schema = true,
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    let pack = pack.ok_or("pack subset needs --pack")?;
    let config = config.unwrap_or_else(|| {
        sources::workspace_root().join("crates/ceteris-pack/config/subset_ci.toml")
    });
    let text =
        std::fs::read_to_string(&config).map_err(|e| format!("{}: {e}", config.display()))?;
    let config = ceteris_pack::subset::Config::parse(&text)?;
    if schema {
        let (lines, missing) = ceteris_pack::subset::schema(&pack, &config)?;
        lines.iter().for_each(|l| println!("{l}"));
        missing.iter().for_each(|m| eprintln!("no rule: {m}"));
        return Ok(if missing.is_empty() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }
    let out = out.ok_or("pack subset needs --out or --schema")?;
    let report = ceteris_pack::subset::subset(&pack, &config, &out)?;
    println!(
        "{} provinces, {} countries, {} tables, {} bytes",
        report.provinces,
        report.countries,
        report.tables.len(),
        report.bytes
    );
    Ok(ExitCode::SUCCESS)
}

/// `pack build [--year Y] [--out DIR]`: the whole pack from the fetch cache into DIR (default
/// `data/packs/<year>`), on the owner-side `geos` feature; prints the build stats. `--year`
/// replaces `pack.toml`'s origin year for this build (ADR 0811). An origin in the sealed window
/// (2019 to 2024) reads releases from inside it, so it builds only under the sealed-gate flag,
/// which writes its changelog entry first (ADRs 0107, 0846).
///
/// `pack build --econ-only [--pack DIR] [--out DIR] [--goods 10|50]`: the econ tables of a pack's P1 tables, from
/// the fetch cache once its files match their pins, at the pack's origin; a sealed-window origin
/// needs the sealed-gate flag here too, opened once the cache and manifest check out. Built in place (no `--out`), the pack's
/// `manifest.json` takes the new econ tables, sources, lineage and econ stats; an `--out` that
/// holds another pack's manifest is refused. Prints the summaries to stderr, then each table's
/// SHA-256 and the build stats as JSON. `--goods 50` gives the tables one good for each industry of ICIO (RFC 0711); without it the tables keep the pack's goods, or get the ten.
pub(crate) fn build(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    use ceteris_score::sealed::SealedGate;
    use ceteris_score::vintage::Date;
    let (mut econ_only, mut pack, mut out, mut year) = (false, None, None, None);
    let (mut gate, mut date, mut goods) = (None, None, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--econ-only" => econ_only = true,
            "--sealed-gate" => gate = Some(args.next().ok_or("--sealed-gate needs a gate name")?),
            "--date" => date = Some(Date::parse(&args.next().ok_or("--date needs a date")?)?),
            "--pack" => {
                pack = Some(PathBuf::from(
                    args.next().ok_or("--pack needs a directory")?,
                ))
            }
            "--out" => out = Some(PathBuf::from(args.next().ok_or("--out needs a directory")?)),
            "--goods" => {
                let n = args.next().ok_or("--goods needs 10 or 50")?;
                let n = n
                    .parse()
                    .map_err(|_| format!("--goods: not a number: {n}"))?;
                goods = Some(econ::goods::Goods::of_count(n)?);
            }
            "--year" => {
                let y = args.next().ok_or("--year needs a year")?;
                year = Some(
                    y.parse::<i64>()
                        .map_err(|_| format!("--year: not a year: {y}"))?,
                );
            }
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    if !econ_only {
        if pack.is_some() {
            return Err("--pack needs --econ-only".into());
        }
        if goods.is_some() {
            return Err("--goods needs --econ-only".into());
        }
        // the origin the build will use: `--year`, or `pack.toml`'s
        let origin = match year {
            Some(y) => y,
            None => ceteris_pack::build::configured_year(&sources::workspace_root())?,
        };
        if let Some((g, d)) = sealed_gate(origin, gate, date)? {
            // a build that cannot run opens no gate
            if !cfg!(feature = "geos") {
                return Err(
                    "pack build needs the owner-side `geos` feature, or --econ-only".into(),
                );
            }
            SealedGate::open(&sources::workspace_root().join("CHANGELOG.md"), &g, d)?;
        }
        return build_pack(out, year);
    }
    if year.is_some() {
        return Err("--year builds a whole pack; --econ-only takes the pack's year".into());
    }
    let pack = match pack {
        Some(pack) => pack,
        None => ceteris_pack::build::default_out(&sources::workspace_root())?,
    };
    let out = out.unwrap_or_else(|| pack.clone());
    let in_place = out == pack
        || matches!((pack.canonicalize(), out.canonicalize()), (Ok(p), Ok(o)) if p == o);
    if !in_place && out.join("manifest.json").exists() {
        return Err(format!(
            "{} holds another pack's manifest.json: build in place or into a new directory",
            out.display()
        ));
    }
    let root = sources::workspace_root();
    let cache = fetch::workspace_cache(&root)?;
    let entries = fetch::entries(&root)?;
    fetch::verify_cached(&entries, &cache)?;
    let cache = ceteris_pack::cache::Cache::new(cache, &entries);
    // the econ tables are built at the pack's origin
    let gate = sealed_gate(ceteris_pack::manifest::config_year(&pack)?, gate, date)?;
    // checked before a table is rewritten, written after
    let manifest = in_place
        .then(|| ceteris_pack::manifest::EconRefresh::read(&pack, &entries))
        .transpose()?;
    if let Some((g, d)) = gate {
        SealedGate::open(&root.join("CHANGELOG.md"), &g, d)?;
    }
    let goods = match goods {
        Some(goods) => goods,
        // tables built again keep the pack's goods
        None if pack.join("econ_goods.arrow").exists() => {
            econ::goods::Goods::of_count(ceteris_calibrate::benchmark::n_goods(&pack)?)?
        }
        None => &econ::goods::TEN,
    };
    let report = econ::build::build(goods, &pack, &out, &cache)?;
    if let Some(manifest) = manifest {
        let econ = report
            .tables
            .iter()
            .map(|(name, d)| (name.clone(), ceteris_pack::table::hex(d)))
            .collect();
        manifest.write(&cache.opened(), &econ, &report.lineage, report.stats.json())?;
    }
    let tables = Json::object(
        report
            .tables
            .iter()
            .map(|(name, d)| (name, Json::Str(ceteris_pack::table::hex(d)))),
    );
    for line in &report.summary {
        eprintln!("{line}");
    }
    println!(
        "{}",
        Json::object([("tables", tables), ("stats", report.stats.json())]).text()
    );
    Ok(ExitCode::SUCCESS)
}

/// The sealed gate a build at `origin` opens: none outside the sealed window, and inside it the
/// name and date `--sealed-gate` and `--date` give, which it needs (ADRs 0107, 0846).
pub(crate) fn sealed_gate(
    origin: i64,
    gate: Option<String>,
    date: Option<ceteris_score::vintage::Date>,
) -> Result<Option<(String, ceteris_score::vintage::Date)>, String> {
    use ceteris_score::sealed::SEALED;
    let sealed = i32::try_from(origin).ok().filter(|y| SEALED.contains(y));
    match (gate, date, sealed) {
        (Some(g), Some(d), Some(_)) => Ok(Some((g, d))),
        (Some(_), Some(_), None) => Err(format!(
            "--sealed-gate opens the sealed window for an origin from {} to {} only",
            SEALED.start(),
            SEALED.end()
        )),
        (None, None, Some(y)) => Err(format!(
            "origin {y} is in the sealed window {}-{}: build it only under \
             --sealed-gate NAME --date YYYY-MM-DD (ADR 0107)",
            SEALED.start(),
            SEALED.end()
        )),
        (None, None, None) => Ok(None),
        _ => Err("--sealed-gate and --date go together".into()),
    }
}

#[cfg(feature = "geos")]
pub(crate) fn build_pack(out: Option<PathBuf>, year: Option<i64>) -> Result<ExitCode, String> {
    let root = sources::workspace_root();
    let out = match (out, year) {
        (Some(out), _) => out,
        (None, Some(y)) => ceteris_pack::build::out_for(&root, y),
        (None, None) => ceteris_pack::build::default_out(&root)?,
    };
    let built = ceteris_pack::build::build(&out, year)?;
    println!("{}", built.stats.pretty());
    Ok(ExitCode::SUCCESS)
}

#[cfg(not(feature = "geos"))]
pub(crate) fn build_pack(_: Option<PathBuf>, _: Option<i64>) -> Result<ExitCode, String> {
    Err("pack build needs the owner-side `geos` feature, or --econ-only".into())
}

/// `pack impute-check [--pack DIR]`: the leave-one-out check of the IO imputation on the 2000
/// sources in the fetch cache. One CSV row per held-out ICIO economy on stdout; the pass rule
/// over all of them and the medians by income tercile on stderr; exit 1 when a metric fails.
pub(crate) fn impute_check(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    use ceteris_pack::econ::leave_out::{METRICS, from_cache, terciles, verdicts};
    let mut pack = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--pack" => {
                pack = Some(PathBuf::from(
                    args.next().ok_or("--pack needs a directory")?,
                ))
            }
            other => return Err(format!("unknown argument '{other}'")),
        }
    }
    let pack = match pack {
        Some(pack) => pack,
        None => ceteris_pack::build::default_out(&sources::workspace_root())?,
    };
    let rows = from_cache(
        &ceteris_pack::econ::goods::TEN,
        &pack,
        &ceteris_pack::cache::Cache::workspace(&sources::workspace_root())?,
    )?;
    let groups = terciles(&rows);
    let names = METRICS.join(",");
    println!(
        "code,donor,income,tercile,donors,{names},{}",
        METRICS.map(|m| format!("any_{m}")).join(",")
    );
    for (r, t) in rows.iter().zip(&groups) {
        let nums = |x: &[f64; 4]| x.map(|v| v.to_string()).join(",");
        println!(
            "{},{},{},{},{},{},{}",
            r.code,
            r.donor,
            r.income.map_or(String::new(), |x| x.to_string()),
            t.map_or(String::new(), |t| t.to_string()),
            r.donors,
            nums(&r.imputed),
            nums(&r.any_donor),
        );
    }
    let all = verdicts(&rows);
    for v in &all {
        eprintln!(
            "{}: median {:.4} vs any donor {:.4}, wins {} of {}, p {:.4}, {}",
            v.metric,
            v.median_imputed,
            v.median_any_donor,
            v.wins,
            v.n,
            v.p,
            if v.pass { "pass" } else { "FAIL" }
        );
    }
    for tercile in 0..3 {
        let part: Vec<_> = rows
            .iter()
            .zip(&groups)
            .filter(|(_, t)| **t == Some(tercile))
            .map(|(r, _)| r.clone())
            .collect();
        for v in verdicts(&part) {
            eprintln!(
                "tercile {tercile} {}: median {:.4} vs any donor {:.4}, wins {} of {}",
                v.metric, v.median_imputed, v.median_any_donor, v.wins, v.n
            );
        }
    }
    Ok(if all.iter().all(|v| v.pass) {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

/// `pack compare A B [--iterative] [--table NAME]`: exit 1 when the directories differ.
pub(crate) fn pack(mut args: impl Iterator<Item = String>) -> Result<ExitCode, String> {
    match args.next().as_deref() {
        Some("compare") => {}
        Some("check-sources") => return check_sources(args),
        Some("credits") => return credits(args),
        Some("fetch") => return fetch_sources(args),
        Some("record-counties") => return record_counties(args),
        Some("build") => return build(args),
        Some("subset") => return subset(args),
        Some("archive-stage") => return archive_stage(args),
        Some("impute-check") => return impute_check(args),
        _ => {
            return Err(
                "expected a pack command, compare, check-sources, credits, fetch, record-counties, build, subset, archive-stage or impute-check"
                    .into(),
            );
        }
    }
    let (mut dirs, mut tolerance, mut only) = (Vec::new(), Tolerance::DEFAULT, None);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--iterative" => tolerance = Tolerance::ITERATIVE,
            "--table" => only = Some(args.next().ok_or("--table needs a name")?),
            other if other.starts_with("--") => return Err(format!("unknown argument '{other}'")),
            dir => dirs.push(PathBuf::from(dir)),
        }
    }
    let [a, b] = dirs.as_slice() else {
        return Err("pack compare needs two directories".into());
    };
    let report = compare::tables_named(a, b, tolerance, only.as_deref())?;
    for line in report.lines() {
        println!("{line}");
    }
    Ok(if report.ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
