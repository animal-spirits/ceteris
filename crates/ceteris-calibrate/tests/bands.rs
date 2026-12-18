//! The gate bands file (`bands.toml`, #1456) and its consumers: every band parses, and a change
//! to a band reaches the Rust loader, `scripts/flagship_score.sh` and
//! `scripts/pack_validation_compare.py` (whose own tests run here, so CI runs them).

use std::path::{Path, PathBuf};
use std::process::Command;

use ceteris_calibrate::bands::{self, Band};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The bands file with F1's upper edge at -3%, which the fixture's -2.5% misses.
fn moved_f1() -> String {
    let moved = bands::TOML.replacen("max = -0.0133", "max = -0.03", 1);
    assert_ne!(moved, bands::TOML);
    moved
}

fn run(cmd: &mut Command) -> String {
    let out = cmd.output().unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn score(bands_file: Option<&Path>) -> String {
    let mut cmd = Command::new("bash");
    cmd.arg(root().join("scripts/flagship_score.sh"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/flagship-pass"))
        .env_remove("CETERIS_BANDS");
    if let Some(f) = bands_file {
        cmd.env("CETERIS_BANDS", f);
    }
    run(&mut cmd)
}

#[test]
fn every_band_parses_with_a_name() {
    let table: toml::Table = bands::TOML.parse().unwrap();
    assert!(table.len() >= 16, "{table:?}");
    for (id, t) in &table {
        bands::parse(bands::TOML, id).unwrap();
        assert!(t.get("name").and_then(|n| n.as_str()).is_some(), "{id}");
    }
}

#[test]
fn a_band_prints_as_its_bounds() {
    let b = |min, max, below| Band { min, max, below };
    assert_eq!(b(Some(0.8), Some(1.2), None).to_string(), "[0.8, 1.2]");
    assert_eq!(b(Some(3.0), None, None).to_string(), ">= 3");
    assert_eq!(b(None, None, Some(0.0)).to_string(), "< 0");
    assert!(!bands::band("F3").contains(0.0));
    assert!(!bands::band("theta_spread").contains(f64::NAN));
    assert!(bands::parse("[a]\nname = \"a\"\n", "a").is_err());
    assert!(bands::parse("[a]\nmin = 1\n", "a").is_err());
}

#[test]
fn a_band_change_reaches_every_consumer() {
    let moved = moved_f1();
    assert!(bands::band("F1").contains(-0.025));
    assert!(!bands::parse(&moved, "F1").unwrap().contains(-0.025));

    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("bands-moved-f1.toml");
    std::fs::write(&file, &moved).unwrap();
    let t = score(None);
    assert!(t.contains("Verdict: PASS (all 9 in band)"), "{t}");
    let t = score(Some(&file));
    assert!(
        t.contains("| F1 | Hard Brexit, UK welfare | [-4%, -3%] | -2.500% | miss |"),
        "{t}"
    );
    assert!(
        t.contains("Verdict: MISS (1 of 9 outside their bands)"),
        "{t}"
    );

    // the pack-validation scorer's tests include its own band change
    run(Command::new("python3")
        .args(["-m", "unittest", "scripts/test_pack_validation_compare.py"])
        .current_dir(root())
        .env_remove("CETERIS_BANDS"));
}

#[test]
fn a_missing_band_stops_the_flagship_score() {
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join("bands-no-x10-index.toml");
    std::fs::write(
        &file,
        bands::TOML.replacen("[x10_index]", "[x10_index_gone]", 1),
    )
    .unwrap();
    let out = Command::new("bash")
        .arg(root().join("scripts/flagship_score.sh"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/flagship-pass"))
        .env("CETERIS_BANDS", &file)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&out.stderr).contains("no band x10_index"));
}
