//! The scorecard (#1486): every row of one variable against a hand computation, and the misses.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use ceteris_pack::fetch;
use ceteris_pack::sources::CONFIG_DIR;
use ceteris_score::benchmark;
use ceteris_score::external;
use ceteris_score::heldout::{Class, Register};
use ceteris_score::scorecard::scorecard;

const K: usize = 4;

/// Members of one forecast: spread about `centre`.
fn members(centre: f64) -> [f64; K] {
    [centre - 1.5, centre - 0.25, centre + 0.5, centre + 2.0]
}

/// History of AAA's GDP growth by period, one release a year after the period.
fn history(p: i32) -> f64 {
    2.0 + 0.6 * f64::from((p * 7) % 5) - 0.3 * f64::from(p % 3)
}

/// First and latest releases of the scored years; 2017 is never released.
const OUTCOMES: [(i32, f64, f64); 4] = [
    (2011, 1.8, 2.1),
    (2012, 9.0, 8.5),
    (2015, 2.4, 2.2),
    (2016, -3.0, -2.0),
];

fn centre(origin: u16, year: u16) -> f64 {
    1.0 + 0.1 * f64::from(year - origin) + 0.01 * f64::from(origin - 2000)
}

fn ensembles() -> String {
    let mut out = String::from(external::HEADER);
    out.push('\n');
    let mut add =
        |origin: u16, country: &str, variable: &str, years: std::ops::RangeInclusive<u16>| {
            for year in years {
                for (m, v) in members(centre(origin, year)).iter().enumerate() {
                    writeln!(out, "{origin},{country},{variable},{year},{},{v}", m + 1).unwrap();
                }
            }
        };
    add(2000, "AAA", "gdp_growth", 2000..=2005);
    add(2010, "AAA", "gdp_growth", 2010..=2012);
    add(2015, "AAA", "gdp_growth", 2015..=2017);
    add(2010, "BBB", "inflation", 2010..=2012);
    out
}

fn vintages() -> String {
    let mut out = String::from("period,released,value\n");
    for p in 1990..=2014 {
        writeln!(out, "{p},{}-03-01,{}", p + 1, history(p)).unwrap();
    }
    for (p, first, latest) in OUTCOMES {
        // a year of the history has its first release there; a revision follows
        if p > 2014 {
            writeln!(out, "{p},{}-03-01,{first}", p + 1).unwrap();
        }
        writeln!(out, "{p},{}-09-01,{latest}", p + 2).unwrap();
    }
    out
}

/// A register with source `macro` (class R) holding `AAA_gdp_growth.csv`, its cache and the
/// ensembles.
fn workspace(dir: &Path) {
    let config = dir.join(CONFIG_DIR);
    fs::create_dir_all(&config).unwrap();
    let cache = dir.join("cache");
    fs::create_dir_all(&cache).unwrap();
    let file = cache.join("AAA_gdp_growth.csv");
    fs::write(&file, vintages()).unwrap();
    let (sha, _) = fetch::digest(&file).unwrap();
    fs::write(
        config.join("sources.toml"),
        "[[source]]\nid = \"macro\"\nuse = \"validation\"\nholdout = \"R\"\n",
    )
    .unwrap();
    fs::write(
        config.join("validation.toml"),
        format!(
            "[[file]]\nsource = \"macro\"\nname = \"AAA_gdp_growth.csv\"\nsha256 = \"{sha}\"\n"
        ),
    )
    .unwrap();
}

/// The fair CRPS by its definition, every pair summed.
fn crps(x: &[f64], y: f64) -> f64 {
    let m = x.len() as f64;
    let near: f64 = x.iter().map(|v| (v - y).abs()).sum::<f64>() / m;
    let spread: f64 = x
        .iter()
        .flat_map(|a| x.iter().map(move |b| (a - b).abs()))
        .sum::<f64>();
    near - spread / (2.0 * m * (m - 1.0))
}

#[test]
fn scorecard_rows_match_a_hand_computation_and_misses_are_rows() {
    let dir = tempfile::tempdir().unwrap();
    workspace(dir.path());
    // the 2011 and 2012 outcomes take the history's release as their first
    let first = |p: i32| match p {
        2011 | 2012 => history(p),
        _ => OUTCOMES.iter().find(|o| o.0 == p).unwrap().1,
    };
    let ens = external::parse(&ensembles()).unwrap();
    let register = Register::load(dir.path()).unwrap();
    let report = scorecard(&ens, &register, &dir.path().join("cache"), "macro", None);

    // the scored forecasts: origin 2010 at 2011 and 2012, origin 2015 at 2015 and 2016
    let scored: Vec<(u16, u16)> = vec![(2010, 2011), (2010, 2012), (2015, 2015), (2015, 2016)];
    let (mut inside, mut c_first, mut c_latest, mut pit) = (0, 0.0, 0.0, 0.0);
    for &(origin, year) in &scored {
        let x = members(centre(origin, year));
        let y = first(i32::from(year));
        let latest = OUTCOMES.iter().find(|o| o.0 == i32::from(year)).unwrap().2;
        // type 7 quantiles of four sorted members at 0.05 and 0.95
        let (lo, hi) = (x[0] + 0.15 * (x[1] - x[0]), x[2] + 0.85 * (x[3] - x[2]));
        inside += usize::from(lo <= y && y <= hi);
        c_first += crps(&x, y);
        c_latest += crps(&x, latest);
        pit += x.iter().filter(|v| **v < y).count() as f64 / K as f64;
    }
    let n = scored.len() as f64;
    let p = inside as f64 / n;
    // what the 2015 origin reads: the last release of each period by 1 January 2015, the
    // revisions of 2011 and 2012 among them
    let hist: Vec<f64> = (1990..=2013)
        .map(|p| match OUTCOMES.iter().find(|o| o.0 == p) {
            Some(o) => o.2,
            None => history(p),
        })
        .collect();
    // the last period read is 2013, so 2015 is two years ahead of it
    let ar1 = benchmark::ar1(&hist, 2).unwrap();
    let relative = crps(&members(centre(2015, 2015)), first(2015)) / ar1.crps(first(2015));

    let row = |metric: &str| {
        report
            .rows
            .iter()
            .find(|r| r.metric == format!("S gdp_growth: {metric}"))
            .unwrap_or_else(|| panic!("no row {metric}: {:#?}", report.rows))
    };
    let value = |metric: &str| -> f64 {
        row(metric)
            .value
            .split_whitespace()
            .next()
            .unwrap()
            .parse()
            .unwrap()
    };
    let cov = row("pooled coverage of the 90% band, horizons 1 to 3");
    assert_eq!(cov.class, Some(Class::R));
    assert!((value("pooled coverage of the 90% band, horizons 1 to 3") - p).abs() < 1e-4);
    assert!(
        cov.value.ends_with(&format!("n {})", scored.len())),
        "{}",
        cov.value
    );
    assert_eq!(cov.pass, (0.80..=0.97).contains(&p));
    let rel = row("median CRPS over the AR(1) benchmark's, horizon 1");
    assert!((value("median CRPS over the AR(1) benchmark's, horizon 1") - relative).abs() < 1e-4);
    assert_eq!(rel.pass, relative < 1.0);
    assert!((value("mean CRPS, first release") - c_first / n).abs() < 1e-4);
    assert!((value("mean CRPS, latest release") - c_latest / n).abs() < 1e-4);
    assert!((value("mean PIT") - pit / n).abs() < 1e-4);

    // misses: 2017 has no release, BBB's inflation target is not in the register
    let misses: Vec<&str> = report
        .rows
        .iter()
        .filter(|r| !r.pass && r.tolerance != "[0.80, 0.97]" && r.tolerance != "below 1")
        .map(|r| r.metric.as_str())
        .collect();
    assert_eq!(
        misses,
        [
            "AAA gdp_growth 2017 (origin 2015)",
            "BBB inflation: target BBB_inflation.csv"
        ],
        "{:#?}",
        report.rows
    );
    // nothing of the 2000 origin, or of 2010 at horizon 1, is scored: four forecasts only
    assert!(report.markdown().contains("| miss |"));
}
