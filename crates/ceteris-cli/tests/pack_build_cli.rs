//! `pack build` opens the sealed window only under the sealed-gate flag (ADRs 0107, 0846): an
//! origin from 2019 to 2024 is refused without it, whole or `--econ-only`, and the flag is refused
//! for any other origin.

use std::process::Command;

fn build(args: &[&str]) -> String {
    let out = tempfile::tempdir().unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_ceteris"))
        .args(["pack", "build"])
        .args(args)
        .arg("--out")
        .arg(out.path())
        .output()
        .unwrap();
    assert!(!run.status.success());
    String::from_utf8_lossy(&run.stderr).into_owned()
}

#[test]
fn a_sealed_origin_needs_the_flag() {
    for y in ["2019", "2022"] {
        let err = build(&["--year", y]);
        assert!(err.contains("sealed window 2019-2024"), "{err}");
    }
}

#[test]
fn the_flag_is_refused_outside_the_window_and_alone() {
    let err = build(&[
        "--year",
        "2010",
        "--sealed-gate",
        "P9",
        "--date",
        "2026-12-19",
    ]);
    assert!(
        err.contains("for an origin from 2019 to 2024 only"),
        "{err}"
    );
    let err = build(&["--year", "2019", "--sealed-gate", "P9"]);
    assert!(err.contains("go together"), "{err}");
}

#[test]
fn a_build_that_cannot_run_opens_no_gate() {
    // with `geos` the build runs, and would open the gate
    if cfg!(feature = "geos") {
        return;
    }
    let changelog = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../CHANGELOG.md");
    let before = std::fs::read_to_string(&changelog).unwrap();
    let err = build(&[
        "--year",
        "2019",
        "--sealed-gate",
        "P9",
        "--date",
        "2026-12-19",
    ]);
    assert!(err.contains("geos"), "{err}");
    assert_eq!(std::fs::read_to_string(&changelog).unwrap(), before);
}

/// `pack build --econ-only` on a pack whose manifest records origin `year`.
fn econ_only(year: i64, args: &[&str]) -> String {
    let pack = tempfile::tempdir().unwrap();
    std::fs::write(
        pack.path().join("manifest.json"),
        format!("{{\"year\": {year}, \"config\": {{\"year\": {year}}}}}"),
    )
    .unwrap();
    let pack = pack.path().to_str().unwrap().to_owned();
    let mut all = vec!["--econ-only", "--pack", pack.as_str()];
    all.extend_from_slice(args);
    build(&all)
}

#[test]
fn an_econ_only_build_of_a_sealed_origin_needs_the_flag() {
    let err = econ_only(2019, &[]);
    assert!(err.contains("sealed window 2019-2024"), "{err}");
    let err = econ_only(2010, &["--sealed-gate", "P9", "--date", "2026-12-19"]);
    assert!(
        err.contains("for an origin from 2019 to 2024 only"),
        "{err}"
    );
    let err = econ_only(2022, &["--date", "2026-12-19"]);
    assert!(err.contains("go together"), "{err}");
}

/// The fifty goods are for the econ tables of a built pack, and no other number has a list.
#[test]
fn the_goods_of_an_econ_only_build_are_ten_or_fifty() {
    let err = build(&["--goods", "50"]);
    assert!(err.contains("--goods needs --econ-only"), "{err}");
    let err = econ_only(2000, &["--goods", "45"]);
    assert!(err.contains("10 or 50"), "{err}");
}
