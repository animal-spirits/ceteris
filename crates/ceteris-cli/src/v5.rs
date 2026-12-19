//! `ceteris v5`: the V5 face-validity files (`specs/inference/V5.md`, #782).

use super::*;

/// `v5 series` and `v5 blind`: the V5 face-validity files (`specs/inference/V5.md`, #782). `series`
/// runs the baseline from January 2000 and writes its annual country series; `blind` pairs them
/// with an observed file of the same format, withholds the countries and writes the reviewers'
/// file and its key.
pub(crate) fn face_verb(args: Vec<String>) -> Result<ExitCode, String> {
    let flags: &[(&str, bool)] = match args.first().map(String::as_str) {
        Some("blind") => &[
            ("--model", true),
            ("--observed", true),
            ("--seed", true),
            ("--per-series", true),
            ("--out", true),
        ],
        _ => &[
            ("--ticks", true),
            ("--out", true),
            ("--pack", true),
            ("--fixture", false),
        ],
    };
    strict(&args, 1, flags)?;
    use ceteris_calibrate::face::{self, YEARS};
    use ceteris_calibrate::speed_series::Month;

    let flag = |name: &str| -> Option<&str> {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1).map(String::as_str)
    };
    let need = |name: &str| flag(name).ok_or(format!("missing {name}"));
    let count = |name: &str, default: u32| -> Result<u32, String> {
        flag(name).map_or(Ok(default), |v| {
            v.parse().map_err(|_| format!("{name} wants a count"))
        })
    };
    let read = |name: &str| -> Result<Vec<face::Point>, String> {
        let path = need(name)?;
        let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
        face::parse_csv(&text).map_err(|e| format!("{path}: {e}"))
    };
    match args.first().map(String::as_str) {
        Some("series") => {
            let source = match (flag("--pack"), args.iter().any(|a| a == "--fixture")) {
                (Some(dir), false) => Source::Pack(PathBuf::from(dir)),
                (None, true) => Source::Fixture,
                _ => return Err("choose an input with --fixture or --pack DIR".into()),
            };
            let out = need("--out")?;
            let ticks = count("--ticks", 12 * (YEARS.end() - 2000 + 1) as u32)?;
            let inputs = source.load(true)?;
            let codes = match &source {
                Source::Pack(dir) => ceteris_calibrate::benchmark::codes(dir)?,
                Source::Fixture => (0..inputs.n_countries()).map(|c| format!("C{c}")).collect(),
            };
            let trade = inputs.trade_params();
            let mut sim = EconWorld::sim(Arc::new(inputs), EconParams::default(), trade);
            let months = (0..ticks)
                .map(|_| {
                    sim.step().map_err(|v| v.to_string())?;
                    Ok(Month::read(sim.world()))
                })
                .collect::<Result<Vec<_>, String>>()?;
            let panel = face::panel(&months, &codes, 2000);
            std::fs::write(out, face::to_csv(&panel)).map_err(|e| format!("{out}: {e}"))?;
            println!("{} points, {} countries, {out}", panel.len(), codes.len());
        }
        Some("blind") => {
            let (model, observed) = (read("--model")?, read("--observed")?);
            let seed: u64 = need("--seed")?
                .parse()
                .map_err(|_| "--seed wants a number".to_string())?;
            let per_series = count("--per-series", 10)? as usize;
            let out = PathBuf::from(need("--out")?);
            let b = face::blind(&model, &observed, YEARS, per_series, seed)?;
            std::fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
            for (name, text) in [("review.csv", &b.review), ("key.csv", &b.key)] {
                let path = out.join(name);
                std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
            }
            println!("{} cases, {}", b.cases, out.display());
        }
        _ => {
            return Err(
                "usage: ceteris v5 series --fixture|--pack DIR [--ticks N] --out FILE\n       ceteris v5 blind --model FILE --observed FILE --seed N [--per-series N] --out DIR"
                    .into(),
            );
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// A member's declared outcomes, per-province outcomes and tonne-km per sea zone.
pub(crate) type Outcomes = (
    Vec<(&'static str, f64)>,
    Vec<(&'static str, Vec<f64>)>,
    Vec<f64>,
);
