//! `ceteris v5 series` writes a run's 2001 to 2010 country series, and `ceteris v5 blind` turns
//! them and an observed file into a review set whose key says which path is observed
//! (`specs/inference/V5.md`, #782).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn ceteris(args: &[&str], out: &Path) {
    let status = Command::new(env!("CARGO_BIN_EXE_ceteris"))
        .args(args)
        .arg("--out")
        .arg(out)
        .status()
        .unwrap();
    assert!(status.success(), "{args:?}");
}

fn rows(path: &Path) -> Vec<Vec<String>> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .skip(1)
        .map(|l| l.split(',').map(String::from).collect())
        .collect()
}

#[test]
fn blind_set_is_reproducible_and_its_key_names_the_observed_path() {
    let dir: PathBuf = std::env::temp_dir().join(format!("ceteris-cli-{}-v5", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let model = dir.join("model.csv");
    ceteris(&["v5", "series", "--fixture"], &model);
    let model_rows = rows(&model);
    let series: Vec<&str> = model_rows.iter().map(|r| r[1].as_str()).collect();
    for s in ["gdp_growth", "inflation", "unemployment"] {
        let years: Vec<i32> = model_rows
            .iter()
            .filter(|r| r[1] == s && r[0] == "C0")
            .map(|r| r[2].parse().unwrap())
            .collect();
        assert!(series.contains(&s));
        assert!(
            years.contains(&2001) && years.contains(&2010),
            "{s}: {years:?}"
        );
    }
    // observed: the model's path shifted by a known amount, so a and b are told apart by value
    let observed = dir.join("observed.csv");
    let mut text = String::from("country,series,year,value\n");
    for r in &model_rows {
        let v: f64 = r[3].parse().unwrap();
        text += &format!("{},{},{},{}\n", r[0], r[1], r[2], v + 1000.0);
    }
    fs::write(&observed, text).unwrap();
    let blind = |name: &str, seed: &str| -> PathBuf {
        let out = dir.join(name);
        ceteris(
            &[
                "v5",
                "blind",
                "--model",
                model.to_str().unwrap(),
                "--observed",
                observed.to_str().unwrap(),
                "--seed",
                seed,
                "--per-series",
                "2",
            ],
            &out,
        );
        out
    };
    let (one, two) = (blind("one", "7"), blind("two", "7"));
    for f in ["review.csv", "key.csv"] {
        assert_eq!(
            fs::read(one.join(f)).unwrap(),
            fs::read(two.join(f)).unwrap(),
            "{f}"
        );
    }
    let key: BTreeMap<String, String> = rows(&one.join("key.csv"))
        .into_iter()
        .map(|r| (r[0].clone(), r[3].clone()))
        .collect();
    assert!(!key.is_empty() && key.len() <= 6);
    let review = rows(&one.join("review.csv"));
    assert_eq!(review.len(), key.len() * 10);
    assert!(review.iter().all(|r| !r.iter().any(|c| c.starts_with('C'))));
    for r in &review {
        let (a, b): (f64, f64) = (r[3].parse().unwrap(), r[4].parse().unwrap());
        let real = if a > b { "a" } else { "b" };
        assert_eq!(key[&r[0]], real, "case {}", r[0]);
    }
}
