//! A pack a test reads from an environment variable. Unset, the test notes it and returns; with
//! `CETERIS_REQUIRE_DATA` set, which the pack jobs set (`scripts/pack-ci.sh`), it fails instead,
//! so a job that is meant to supply the pack cannot pass by skipping (#1454).

use std::path::PathBuf;

/// The directory `var` names, `what` saying what it should hold.
pub fn dir(var: &str, what: &str) -> Option<PathBuf> {
    if let Some(p) = std::env::var_os(var) {
        return Some(PathBuf::from(p));
    }
    assert!(
        std::env::var_os("CETERIS_REQUIRE_DATA").is_none(),
        "{var} unset ({what}) where CETERIS_REQUIRE_DATA requires it"
    );
    eprintln!("skipping: {var} unset ({what})");
    None
}
