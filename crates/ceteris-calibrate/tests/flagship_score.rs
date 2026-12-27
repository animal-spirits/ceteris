//! `scripts/flagship_score.sh` on fixed logs (`tests/data/flagship-score`, lines from a CI-pack
//! dry run of the post-fit steps, 2026-12-02): the hard gates of spec 15.7 are read from the
//! lines the tests print for them, whatever order the parallel tests print in, and the RFC 0372
//! D1 class follows its fixed rule.

use std::path::Path;
use std::process::Command;

fn score(fixture: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let out = Command::new("bash")
        .arg(root.join("../../scripts/flagship_score.sh"))
        .arg(root.join("tests/data").join(fixture))
        .env_remove("CETERIS_BANDS")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn row<'a>(table: &'a str, id: &str) -> &'a str {
    let start = format!("| {id} |");
    table.lines().find(|l| l.starts_with(&start)).unwrap()
}

#[test]
fn each_band_is_scored_from_its_own_line() {
    let t = score("flagship-score");
    // the openness test's class groups only, not the per-class record or the traded aggregate
    assert!(
        row(&t, "G2").contains("0.442 to 1.000, 1 of 5 outside | miss"),
        "{t}"
    );
    // the province form of acr_formula_holds_under_costlier_borders, though the record's
    // province line comes after it in the log
    assert!(
        row(&t, "G3").contains("0 wrong, median 1.152, corr 0.947 | pass"),
        "{t}"
    );
    assert!(row(&t, "G1").contains("-0.8412 | pass"), "{t}");
    assert!(row(&t, "F1").contains("-1.114% | miss"), "{t}");
    // two tests print this case, the second without GBR: values are read by their labels
    assert!(
        row(&t, "F3").contains("JPN -0.666%, EU27 -2.943% | pass"),
        "{t}"
    );
    // the dry run's x10 panicked: a run that does not survive misses, it is not void
    assert!(
        row(&t, "x10").contains("did not survive: the run panicked (above) | miss"),
        "{t}"
    );
    // the dry run predates RFC 0532's per-H line: the case is void, not scored in percent of GDP
    assert!(
        row(&t, "USC").contains("pass-through 0.920; per H not printed | void"),
        "{t}"
    );
    assert!(row(&t, "PPML").contains("5.811 | pass"), "{t}");
    assert!(row(&t, "SR").ends_with("| not scored |"), "{t}");
    assert!(
        t.contains("Verdict: VOID (1 of 9 moment(s) not scorable; see the logs)"),
        "{t}"
    );
    assert!(t.contains("- US-China 2018 USA terms (RFC 0372):"), "{t}");
    assert!(
        t.contains(
            "- RFC 0372 D1: T 1.203443e-04, welfare + 0.015% 1.854880e-04: horizon mismatch"
        ),
        "{t}"
    );
}

// gawk reads NaN as 0 and mawk as a value every comparison accepts
#[test]
fn a_nan_is_never_in_band() {
    let t = score("flagship-score-nan");
    assert!(row(&t, "G3").ends_with("corr 0.950 | miss |"), "{t}");
    assert!(row(&t, "G2").ends_with("| miss |"), "{t}");
}

// libtest on one thread (`--test-threads=1`, `RUST_TEST_THREADS=1`) prints a test's first output
// line after "test NAME ... ", so the same lines with that prefix score the same table
#[test]
fn one_thread_libtest_prefix_scores_the_same() {
    assert_eq!(score("flagship-score-serial"), score("flagship-score"));
}
