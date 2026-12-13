//! `ceteris calibrate`: the calibration of an export directory, written and printed, and the
//! stability table.

use std::path::{Path, PathBuf};
use std::process::Command;

use ceteris_pack::compare::{self, Tolerance};

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/golden/p2-fixture")
}

fn ceteris(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ceteris"))
        .args(args)
        .output()
        .unwrap()
}

fn path(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// One line per pass, the summary as indented JSON, then where the tables went; the tables are
/// the committed fixture calibration within the tolerance of an iterative solve.
#[test]
fn calibrate_writes_and_reports_the_fixture_calibration() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("calibration");
    let run = ceteris(&[
        "calibrate",
        "--inputs",
        path(&fixture()),
        "--out",
        path(&out),
    ]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let stdout = String::from_utf8(run.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    let open = lines.iter().position(|l| *l == "{").unwrap();
    assert!(open > 0 && lines[..open].iter().all(|l| l.starts_with("pass ")));
    assert_eq!(lines[lines.len() - 2], "}");
    assert_eq!(lines[lines.len() - 1], format!("wrote {}", out.display()));
    let summary: serde_json::Value =
        serde_json::from_str(&lines[open..lines.len() - 1].join("\n")).unwrap();
    assert_eq!(summary["passes"].as_u64().unwrap() as usize, open);
    for key in [
        "column_factor",
        "pass_history",
        "local_va_gap_quantiles",
        "ln_a_quantiles_traded",
        "within_sigma_zero",
    ] {
        assert!(!summary[key].is_null(), "{key}");
    }
    let report =
        compare::tables(&fixture().join("calibration"), &out, Tolerance::ITERATIVE).unwrap();
    assert!(report.ok, "{:#?}", report.lines());
}

#[test]
fn calibrate_needs_one_input() {
    let fixture = fixture();
    let tmp = tempfile::tempdir().unwrap();
    let never = tmp.path().join("calibration");
    for (args, message) in [
        (
            vec!["calibrate"],
            "choose one input with --pack or --inputs",
        ),
        (
            vec!["calibrate", "--inputs", path(&fixture)],
            "--inputs needs --out",
        ),
        (
            vec![
                "calibrate",
                "--inputs",
                path(&fixture),
                "--pack",
                path(&fixture),
            ],
            "choose one input with --pack or --inputs",
        ),
        (
            vec!["calibrate", "--ticks", "3"],
            "unknown argument '--ticks'",
        ),
        (
            vec![
                "calibrate",
                "--inputs",
                path(&fixture),
                "--no-border-fit",
                "--out",
                path(&never),
            ],
            "--no-border-fit needs --pack",
        ),
        (
            vec![
                "calibrate",
                "--pack",
                path(&fixture),
                "--out",
                path(&fixture),
            ],
            "--out is the pack",
        ),
        // RFC 0490 D1: the flag replaces the nu of a fit file, so it needs one, and a border
        // fit and a distance cost to refit under
        (
            vec!["calibrate", "--pack", path(&fixture), "--refit-border"],
            "--refit-border needs --epsilon-from",
        ),
        (
            vec![
                "calibrate",
                "--pack",
                path(&fixture),
                "--epsilon-from",
                path(&never),
                "--refit-border",
                "--no-epsilon-fit",
            ],
            "--refit-border needs --epsilon-from",
        ),
        (
            vec![
                "calibrate",
                "--inputs",
                path(&fixture),
                "--out",
                path(&never),
                "--epsilon-from",
                path(&never),
                "--refit-border",
            ],
            "--refit-border needs --pack",
        ),
    ] {
        let run = ceteris(&args);
        assert!(!run.status.success(), "{args:?}");
        let stderr = String::from_utf8_lossy(&run.stderr);
        assert!(stderr.contains(message), "{args:?}: {stderr}");
    }
    assert!(!never.exists());
}

/// The stability table of the fixture.
#[test]
fn calibrate_stability_prints_the_fixture_table() {
    let run = ceteris(&["calibrate", "stability", path(&fixture())]);
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        String::from_utf8(run.stdout).unwrap(),
        "\
| 0 Agriculture | 7.68 | 3 | 0.222 / 0.191 | 0.152 / 0.141 | 0.179 / 0.172 |
| 1 Crude oil, gas and refined fuels | 16.91 | 1 | 0.110 / 0.102 | 0.040 / 0.037 | 0.016 / 0.058 |
| 2 Coal and other mining | 9.27 | 2 | 0.189 / 0.165 | 0.114 / 0.105 | 0.040 / 0.132 |
| 3 Food | 2.91 | 2 | 0.473 / 0.349 | 0.360 / 0.321 | 0.040 / 0.353 |
| 4 Light manufacturing | 7.68 | 2 | 0.222 / 0.191 | 0.142 / 0.130 | 0.040 / 0.158 |
| 5 Chemicals and metals | 2.91 | 2 | 0.458 / 0.307 | 0.109 / 0.302 | 0.031 / 0.337 |
| 6 Machinery, electronics, vehicles | 4.14 | 2 | 0.366 / 0.287 | 0.265 / 0.240 | 0.040 / 0.270 |
"
    );
}
