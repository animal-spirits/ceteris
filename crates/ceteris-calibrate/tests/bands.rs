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
    assert!(bands::parse("[a]\nmin = inf\n", "a").is_err());
    assert!(bands::parse("[a]\nmin = 1.0\nmax_ = 2.0\n", "a").is_err());
    assert!(bands::parse("[a]\nname = 1.0\nmin = 1.0\n", "a").is_err());
    assert_eq!(
        bands::parse("[a]\nmin=2_000.0\n", "a").unwrap().min,
        Some(2000.0)
    );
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

/// The flagship score's exit code, stdout and stderr with `text` as the bands file.
fn score_with(name: &str, text: &str) -> (Option<i32>, String, String) {
    let file = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&file, text).unwrap();
    let out = Command::new("bash")
        .arg(root().join("scripts/flagship_score.sh"))
        .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/flagship-pass"))
        .env("CETERIS_BANDS", &file)
        .output()
        .unwrap();
    let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
    (out.status.code(), text(out.stdout), text(out.stderr))
}

/// RFC 0532: each per-H term of the US-China case is scored, here the revenue change.
#[test]
fn a_us_china_component_out_of_band_misses_the_case() {
    let moved = bands::TOML.replacen("min = 0.41\nmax = 1.62", "min = 0.9\nmax = 1.62", 1);
    assert_ne!(moved, bands::TOML);
    let (code, t, err) = score_with("bands-moved-revenue.toml", &moved);
    assert_eq!(code, Some(0), "{err}");
    assert!(
        t.contains("per H: US welfare -0.160, buyer loss 1.200, revenue 0.810 | miss |"),
        "{t}"
    );
    assert!(
        t.contains("Verdict: MISS (1 of 9 outside their bands)"),
        "{t}"
    );
}

#[test]
fn a_missing_band_stops_the_flagship_score() {
    let (code, _, err) = score_with(
        "bands-no-x10-index.toml",
        &bands::TOML.replacen("[x10_index]", "[x10_index_gone]", 1),
    );
    assert_eq!(code, Some(2));
    assert!(err.contains("no band x10_index"), "{err}");
}

/// The shell reader takes what `bands::parse` takes, at the same value, and refuses what it
/// refuses (#1534).
#[test]
fn the_flagship_score_reads_the_bands_file_as_rust_does() {
    let x10 = "min = 1500.0";
    assert!(bands::TOML.contains(x10));
    let pass = "| 1500 ticks, index 1.0300, welfare / ACR 0.950 | pass |";
    let miss = "| 1500 ticks, index 1.0300, welfare / ACR 0.950 | miss |";
    for (i, (edit, id, out)) in [
        ("min=1500.0", "x10_ticks", Ok(pass)),
        ("min = 1_500.0 # same", "x10_ticks", Ok(pass)),
        ("min = 1_501.0", "x10_ticks", Ok(miss)),
        (
            "min = 1500",
            "x10_ticks",
            Err("x10_ticks.min is not a finite float"),
        ),
        (
            "min = inf",
            "x10_ticks",
            Err("x10_ticks.min is not a finite float"),
        ),
        (
            "mni = 1500.0",
            "x10_ticks",
            Err("x10_ticks.mni is not a band key"),
        ),
        (
            "min = 1500.0\n[z]\nname = \"z\"",
            "z",
            Err("z has no bound"),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let text = bands::TOML.replacen(x10, edit, 1);
        let (code, stdout, err) = score_with(&format!("bands-reader-{i}.toml"), &text);
        match out {
            Ok(row) => {
                bands::parse(&text, id).unwrap();
                assert_eq!(code, Some(0), "{edit}: {err}");
                assert!(stdout.contains(row), "{edit}: {stdout}");
            }
            Err(why) => {
                assert!(bands::parse(&text, id).is_err(), "{edit}");
                assert_eq!(code, Some(2), "{edit}");
                assert!(err.contains(why), "{edit}: {err}");
            }
        }
    }
}
