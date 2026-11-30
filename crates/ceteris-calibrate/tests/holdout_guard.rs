//! C7 guard (RFC 0314): no held-out source is read by the pack build or by calibration code
//! outside its `read_by` scorer, and every scored H source is pre-registered.

use ceteris_pack::sources;

#[test]
fn holdout_guard_clean() {
    let problems = sources::problems(&sources::workspace_root(), None).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn iea_balances_never_calibrate() {
    let root = sources::workspace_root();
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap();
    let declared = read("crates/ceteris-pack/config/sources.toml");
    let entry = declared
        .split("[[source]]")
        .find(|s| s.contains("id = \"iea-balances\""))
        .unwrap();
    assert!(entry.contains("use = \"validation\"") && entry.contains("holdout = \"H\""));
    assert!(!read("crates/ceteris-pack/config/fetch.toml").contains("iea-balances"));
}

/// ADB MRIO (#500) is a report-only cross-check: registered for validation, outside the pack
/// build, named by no pack or calibration source file, and its reader is in a crate calibration
/// does not link.
#[test]
fn adb_mrio_never_calibrates() {
    let root = sources::workspace_root();
    let read = |p: &str| std::fs::read_to_string(root.join(p)).unwrap();
    let declared = read("crates/ceteris-pack/config/sources.toml");
    let entry = declared
        .split("[[source]]")
        .find(|s| s.contains("id = \"adb-mrio\""))
        .unwrap();
    assert!(entry.contains("use = \"validation\"") && entry.contains("holdout = \"R\""));
    assert!(!read("crates/ceteris-pack/config/fetch.toml").contains("adb-mrio"));
    assert!(!read("crates/ceteris-calibrate/Cargo.toml").contains("ceteris-score"));
    for dir in ["crates/ceteris-pack/src", "crates/ceteris-calibrate/src"] {
        let mut stack = vec![root.join(dir)];
        while let Some(path) = stack.pop() {
            if path.is_dir() {
                stack.extend(std::fs::read_dir(&path).unwrap().map(|e| e.unwrap().path()));
            } else if path.extension().is_some_and(|e| e == "rs") {
                let code = std::fs::read_to_string(&path).unwrap();
                assert!(
                    !code.contains("adb-mrio") && !code.contains("mrio::"),
                    "{} names ADB MRIO",
                    path.display()
                );
            }
        }
    }
}
