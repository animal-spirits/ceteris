//! `pack build` opens the sealed window only under the sealed-gate flag (ADRs 0107, 0846): an
//! origin from 2019 to 2024 is refused without it, and the flag is refused for any other origin.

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
    assert!(err.contains("for a --year from 2019 to 2024 only"), "{err}");
    let err = build(&["--year", "2019", "--sealed-gate", "P9"]);
    assert!(err.contains("go together"), "{err}");
}
