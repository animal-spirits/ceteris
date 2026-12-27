//! Small-pack goldens (RFC 0353 item 3, ADR 0372): the CI pack calibrated as `scripts/pack-ci.sh`
//! calibrates it, run frictionless from its steady state; the state hash at every snapshot
//! against `tests/golden/pack-ci-state.txt`. Its own set, apart from the full pack's: a move is a
//! reviewed re-bless, `CETERIS_BLESS=1` with `CETERIS_PACK` at the calibrated CI pack.
//! Skips when `CETERIS_PACK` is unset or its source tables are not the CI pack's
//! (`tests/golden/pack-ci.txt`). Run with `--release`.

#[path = "common/data.rs"]
mod data;

use std::path::{Path, PathBuf};

use ceteris_calibrate::benchmark;
use ceteris_core::sim::Sim;
use ceteris_core::snapshot::hex;
use ceteris_econ::systems::{SEED, schedule};
use sha2::{Digest, Sha256};

const TICKS: u32 = 120;
const HEADER: &str = "# CI pack (tests/fixtures/pack-ci) calibrated by scripts/pack-ci.sh \
     (--no-epsilon-fit), frictionless from its steady state, seed 42, 120 ticks. Lines: tick \
     state-hash";

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The first source table of `pack` whose sha256 is not the CI pack's, if any.
fn not_ci_pack(pack: &Path) -> Option<String> {
    let golden = std::fs::read_to_string(root().join("tests/golden/pack-ci.txt")).unwrap();
    golden
        .lines()
        .filter(|l| !l.starts_with('#'))
        .find_map(|l| {
            let (name, want) = l.split_once(' ').unwrap();
            let have = std::fs::read(pack.join(name))
                .map(|b| format!("{:x}", Sha256::digest(b)))
                .unwrap_or_default();
            (have != want).then(|| name.to_string())
        })
}

#[test]
fn ci_pack_run_matches_golden_hashes() {
    let Some(pack) = data::dir("CETERIS_PACK", "the calibrated CI pack") else {
        return;
    };
    if let Some(table) = not_ci_pack(&pack) {
        assert!(
            std::env::var_os("CETERIS_REQUIRE_DATA").is_none(),
            "{} is not the CI pack where CETERIS_REQUIRE_DATA requires it",
            pack.display()
        );
        eprintln!(
            "skipping: {} is not the CI pack ({table} differs from tests/golden/pack-ci.txt)",
            pack.display()
        );
        return;
    }
    let mut sim = Sim::new(
        benchmark::world(&pack, &[], None).unwrap(),
        schedule(),
        SEED,
    );
    sim.run_until(TICKS).unwrap_or_else(|v| panic!("{v}"));
    let mut actual = String::from(HEADER);
    for (tick, hash) in sim.snapshot_hashes() {
        actual.push_str(&format!("\n{tick} {}", hex(&hash)));
    }
    actual.push('\n');

    let golden = root().join("tests/golden/pack-ci-state.txt");
    if std::env::var_os("CETERIS_BLESS").is_some() {
        std::fs::write(&golden, &actual).unwrap();
        return;
    }
    let expected =
        std::fs::read_to_string(&golden).expect("golden file missing; run with CETERIS_BLESS=1");
    let first_diff = expected.lines().zip(actual.lines()).find(|(e, a)| e != a);
    assert!(
        first_diff.is_none() && expected == actual,
        "golden mismatch, first differing line: {first_diff:?}"
    );
}
