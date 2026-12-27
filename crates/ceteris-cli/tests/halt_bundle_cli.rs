//! An injected halt writes a repro bundle that `ceteris replay` reproduces (ADR 0214).

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

fn ceteris(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ceteris"))
        .args(args)
        .output()
        .unwrap()
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ceteris-halt-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

#[test]
fn injected_halt_writes_a_bundle_that_replays() {
    let out = scratch("run");
    let o = ceteris(&[
        "run",
        "--fixture",
        "--ticks",
        "24",
        "--inject-halt",
        "7",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert!(!o.status.success());
    let bundle = out.join("bundle");
    let text = fs::read_to_string(bundle.join("bundle.txt")).unwrap();
    assert!(text.contains("halt-tick=7\n") && text.contains("halt-invariant=injected\n"));
    assert!(text.contains("\nbuild=") && !text.contains("pack-hash="));
    assert!(!text.contains("--out"));

    let r = ceteris(&["replay", bundle.to_str().unwrap()]);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    assert!(String::from_utf8_lossy(&r.stdout).contains("reproduced"));
}

#[test]
fn replay_of_a_run_that_no_longer_halts_fails() {
    let out = scratch("tampered");
    ceteris(&[
        "run",
        "--fixture",
        "--ticks",
        "24",
        "--inject-halt",
        "7",
        "--out",
        out.to_str().unwrap(),
    ]);
    let file = out.join("bundle/bundle.txt");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(
        &file,
        text.replace("arg=--inject-halt\narg=7\n", "")
            .replace("arg=--inject-halt", ""),
    )
    .unwrap();
    let r = ceteris(&["replay", out.join("bundle").to_str().unwrap()]);
    assert!(!r.status.success());
}

/// A halt of `run FILE` copies the scenario into its bundle, and `replay` runs that copy (#1448).
#[test]
fn a_scenario_member_halt_bundles_the_scenario_and_replays() {
    let dir = scratch("scenario");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("s.toml");
    let f = file.to_str().unwrap();
    let engine = ceteris_run::engine_id();
    let o = ceteris(&[
        "new",
        f,
        "--pack-hash",
        ceteris_run::FIXTURE_PACK,
        "--engine",
        &engine,
        "--seeds",
        "1",
    ]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let out = dir.join("out");
    let o = ceteris(&[
        "run",
        f,
        "--branch",
        "main",
        "--seed",
        "1",
        "--ticks",
        "6",
        "--fixture",
        "--inject-halt",
        "4",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert!(!o.status.success());
    let bundle = out.join("bundle");
    let text = fs::read_to_string(bundle.join("bundle.txt")).unwrap();
    assert!(text.contains("\nscenario=scenario.toml\narg=scenario.toml\narg=--branch\n"));
    assert!(text.contains("halt-tick=4\n") && !text.contains("--out"));
    assert_eq!(
        fs::read(bundle.join("scenario.toml")).unwrap(),
        fs::read(&file).unwrap()
    );
    fs::remove_file(&file).unwrap();

    let r = ceteris(&["replay", bundle.to_str().unwrap()]);
    assert!(r.status.success(), "{}", String::from_utf8_lossy(&r.stderr));
    assert!(String::from_utf8_lossy(&r.stdout).contains("reproduced"));
}
