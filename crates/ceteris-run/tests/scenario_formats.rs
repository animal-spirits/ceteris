//! ADR 0211's compatibility promise (RFC 0383): a scenario written by build N opens in build
//! N+1. `tests/fixtures/scenario-format/` keeps one file per released format, as written, with
//! the run hashes recorded at its release; this build must open every one and reproduce them.

use std::path::{Path, PathBuf};

use ceteris_run::{FORMAT, Scenario, commands};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/scenario-format")
}

fn fixture(format: u32) -> String {
    let path = dir().join(format!("{format}.toml"));
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("format {format} has no fixture at {}: {e}", path.display()))
}

fn recorded() -> toml::Table {
    let text = std::fs::read_to_string(dir().join("hashes.toml")).unwrap();
    toml::from_str(&text).unwrap()
}

#[test]
fn every_format_has_a_fixture_and_nothing_else_is_there() {
    let mut found: Vec<String> = std::fs::read_dir(dir())
        .unwrap()
        .map(|f| f.unwrap().file_name().into_string().unwrap())
        .filter(|n| n != "hashes.toml")
        .collect();
    found.sort_by_key(|n| {
        n.trim_end_matches(".toml")
            .parse::<u32>()
            .unwrap_or(u32::MAX)
    });
    let want: Vec<String> = (1..=FORMAT).map(|n| format!("{n}.toml")).collect();
    assert_eq!(found, want);
    let formats: Vec<String> = recorded().keys().cloned().collect();
    let want: Vec<String> = (1..=FORMAT).map(|n| n.to_string()).collect();
    assert_eq!(formats, want, "hashes.toml has one table per format");
}

#[test]
fn every_released_format_opens_and_reproduces_its_run_hashes() {
    let recorded = recorded();
    for format in 1..=FORMAT {
        let s = Scenario::parse(&fixture(format))
            .unwrap_or_else(|e| panic!("format {format} no longer opens: {e}"));
        assert_eq!(s.format, format);
        let hashes = recorded[&format.to_string()].as_table().unwrap();
        let mut seen = 0;
        for b in &s.branches {
            for seed in &s.seeds {
                let key = format!("{}.{seed}", b.id);
                let want = hashes[&key].as_str().unwrap();
                assert_eq!(
                    commands::share(&s, &b.id, *seed).unwrap(),
                    want,
                    "format {format}, {key}: the run hash moved"
                );
                seen += 1;
            }
        }
        assert_eq!(
            seen,
            hashes.len(),
            "format {format}: a recorded run is missing"
        );
    }
}

#[test]
fn an_old_format_rewritten_by_this_build_keeps_its_runs() {
    for format in 1..=FORMAT {
        let old = Scenario::parse(&fixture(format)).unwrap();
        let new = Scenario::parse(
            &Scenario {
                format: FORMAT,
                ..old.clone()
            }
            .to_toml(),
        )
        .unwrap();
        assert_eq!(new.format, FORMAT);
        for b in &old.branches {
            for seed in &old.seeds {
                assert_eq!(
                    old.run_hash(&b.id, *seed).unwrap(),
                    new.run_hash(&b.id, *seed).unwrap()
                );
            }
        }
    }
}
