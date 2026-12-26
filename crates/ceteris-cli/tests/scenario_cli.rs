//! `ceteris new | fork | edit | diff` write and read scenario files; the run hash is stable.

use std::process::Command;
use std::sync::LazyLock;

/// Scenarios that run here are made with this build, which the verbs pin to (ADR 0440).
static ENGINE: LazyLock<String> = LazyLock::new(ceteris_run::engine_id);

fn ceteris(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ceteris"))
        .args(args)
        .output()
        .expect("runs");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
    )
}

#[test]
fn new_fork_edit_diff_write_the_expected_scenario() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("s.toml");
    let f = file.to_str().unwrap();
    for args in [
        vec![
            "new",
            f,
            "--pack-hash",
            "abc",
            "--engine",
            "test+1",
            "--seeds",
            "1,2",
        ],
        vec!["fork", f, "--from", "main", "--at", "12", "--id", "tariff"],
        vec![
            "edit",
            f,
            "--branch",
            "tariff",
            "--at",
            "13",
            "--kind",
            "policy",
            "--target",
            "tariff.0.1.0",
            "--value",
            "0.25",
        ],
    ] {
        assert!(ceteris(&args).0, "{args:?}");
    }
    let text = std::fs::read_to_string(&file).unwrap();
    let s = ceteris_run::Scenario::parse(&text).unwrap();
    assert_eq!(s.seeds, [1, 2]);
    assert_eq!(s.branch("tariff").unwrap().edits.len(), 1);
    assert_eq!(text, s.to_toml(), "files are canonical");
    let (ok, out) = ceteris(&["diff", f, "main", "tariff"]);
    assert!(ok);
    assert_eq!(out.trim(), "+ 13 Policy tariff.0.1.0 = 0.25");
    let share = |branch, seed| ceteris(&["share", f, "--branch", branch, "--seed", seed]);
    let (ok, hash) = share("tariff", "1");
    assert!(ok);
    assert_eq!(hash.trim().len(), 64);
    assert_ne!(hash, share("main", "1").1);
    assert_ne!(hash, share("tariff", "2").1);
    assert_eq!(hash, share("tariff", "1").1);
    assert!(!share("nope", "1").0);
    assert!(!ceteris(&["fork", f, "--from", "nope", "--at", "1", "--id", "x"]).0);
}

/// Spec 14.1: an ensemble is a branch times K seeds, default K = 32.
#[test]
fn new_without_seeds_writes_the_default_ensemble_of_32() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("s.toml");
    let f = file.to_str().unwrap();
    assert!(ceteris(&["new", f, "--pack-hash", "abc", "--engine", "t+1"]).0);
    let s = ceteris_run::Scenario::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(s.seeds, (1..=32).collect::<Vec<u64>>());
}

#[test]
fn rebase_and_cherry_pick_rewrite_the_scenario_and_report_skips() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("s.toml");
    let f = file.to_str().unwrap();
    for args in [
        vec!["new", f, "--pack-hash", "abc", "--engine", "t+1"],
        vec!["fork", f, "--from", "main", "--at", "12", "--id", "a"],
        vec!["fork", f, "--from", "main", "--at", "12", "--id", "b"],
        vec![
            "edit", f, "--branch", "a", "--at", "13", "--kind", "policy", "--target", "x",
            "--value", "1",
        ],
        vec![
            "edit", f, "--branch", "a", "--at", "20", "--kind", "policy", "--target", "y",
            "--value", "2",
        ],
    ] {
        assert!(ceteris(&args).0, "{args:?}");
    }
    let (ok, out) = ceteris(&[
        "cherry-pick",
        f,
        "--from",
        "a",
        "--onto",
        "b",
        "--edits",
        "0,1",
    ]);
    assert!(ok);
    assert!(out.is_empty());
    let (ok, out) = ceteris(&["rebase", f, "--branch", "a", "--onto", "b", "--at", "15"]);
    assert!(ok);
    assert_eq!(out.trim(), "skipped BeforeFork: 13 Policy x = 1");
    let s = ceteris_run::Scenario::parse(&std::fs::read_to_string(&file).unwrap()).unwrap();
    assert_eq!(s.branch("a").unwrap().parent.as_deref(), Some("b"));
    assert_eq!(s.branch("a").unwrap().edits.len(), 1);
    assert_eq!(s.branch("b").unwrap().edits.len(), 2);
    assert!(!ceteris(&["rebase", f, "--branch", "a", "--onto", "nope", "--at", "1"]).0);
}

#[test]
fn explain_writes_channel_shares_for_every_outcome() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("s.toml");
    let f = file.to_str().unwrap();
    let out = dir.path().join("out");
    let o = out.to_str().unwrap();
    for args in [
        vec![
            "new",
            f,
            "--pack-hash",
            ceteris_run::FIXTURE_PACK,
            "--engine",
            &ENGINE,
            "--seeds",
            "1,2",
        ],
        vec!["fork", f, "--from", "main", "--at", "3", "--id", "tariff"],
        vec![
            "edit",
            f,
            "--branch",
            "tariff",
            "--at",
            "4",
            "--kind",
            "policy",
            "--target",
            "tariff.0.1.0",
            "--value",
            "0.25",
        ],
    ] {
        assert!(ceteris(&args).0, "{args:?}");
    }
    // a comparison an earlier `--reference` run left in the directory is not this run's
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("reference_comparison.arrow"), b"earlier run").unwrap();
    let (ok, stdout) = ceteris(&[
        "explain",
        f,
        "--branch",
        "tariff",
        "--baseline",
        "main",
        "--ticks",
        "8",
        "--fixture",
        "--out",
        o,
    ]);
    assert!(ok);
    assert!(!out.join("reference_comparison.arrow").exists());
    assert_eq!(stdout.lines().count(), 8, "{stdout}");
    assert!(stdout.contains("world_price_index prices:"));
    assert!(
        std::fs::metadata(out.join("channel_shares.arrow"))
            .unwrap()
            .len()
            > 0
    );
}

#[test]
fn blame_ranks_the_edits_of_a_branch() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("s.toml");
    let f = file.to_str().unwrap();
    for args in [
        vec![
            "new",
            f,
            "--pack-hash",
            ceteris_run::FIXTURE_PACK,
            "--engine",
            &ENGINE,
            "--seeds",
            "1",
        ],
        vec!["fork", f, "--from", "main", "--at", "2", "--id", "b"],
        vec![
            "edit",
            f,
            "--branch",
            "b",
            "--at",
            "2",
            "--kind",
            "param",
            "--target",
            "econ.kappa_w",
            "--value",
            "0.0751",
        ],
        vec![
            "edit",
            f,
            "--branch",
            "b",
            "--at",
            "3",
            "--kind",
            "policy",
            "--target",
            "tariff.0.1.0",
            "--value",
            "0.4",
        ],
    ] {
        assert!(ceteris(&args).0, "{args:?}");
    }
    let (ok, out) = ceteris(&[
        "blame",
        f,
        "--branch",
        "b",
        "--baseline",
        "main",
        "--ticks",
        "8",
        "--fixture",
    ]);
    assert!(ok);
    let first = out.lines().next().unwrap();
    assert!(first.starts_with("world_price_index"), "{out}");
    assert!(first.contains("edit 1:"), "{out}");
    assert_eq!(out.lines().count(), 4, "{out}");
}

/// The baseline's edits are in every run of `blame`: here the branch sets a parameter of a section that its parent switched on.
#[test]
fn blame_keeps_the_edits_of_the_baseline() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("s.toml");
    let f = file.to_str().unwrap();
    let edit = |branch: &str, at: &str, kind: &str, target: &str, value: &str| {
        let args = [
            "edit", f, "--branch", branch, "--at", at, "--kind", kind, "--target", target,
            "--value", value,
        ];
        assert!(ceteris(&args).0, "{args:?}");
    };
    let new = [
        "new",
        f,
        "--pack-hash",
        ceteris_run::FIXTURE_PACK,
        "--engine",
        &ENGINE,
        "--seeds",
        "1",
    ];
    assert!(ceteris(&new).0);
    edit("main", "0", "switch", "section.consumption", "1");
    assert!(ceteris(&["fork", f, "--from", "main", "--at", "2", "--id", "b"]).0);
    edit("b", "2", "param", "econ.consume.lambda", "0.5");
    let args = [
        "blame",
        f,
        "--branch",
        "b",
        "--baseline",
        "main",
        "--ticks",
        "6",
        "--fixture",
    ];
    let (ok, out) = ceteris(&args);
    assert!(ok, "{out}");
    assert_eq!(out.lines().count(), 2, "{out}");
    assert!(
        out.lines().all(|l| l.contains("econ.consume.lambda")),
        "{out}"
    );
}

#[test]
fn bisect_names_the_edit_that_moves_an_outcome() {
    // edit 0 lands after the run ends, so only edit 1 can move an outcome
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("s.toml");
    let f = file.to_str().unwrap();
    for args in [
        vec![
            "new",
            f,
            "--pack-hash",
            ceteris_run::FIXTURE_PACK,
            "--engine",
            &ENGINE,
            "--seeds",
            "1",
        ],
        vec!["fork", f, "--from", "main", "--at", "2", "--id", "b"],
        vec![
            "edit",
            f,
            "--branch",
            "b",
            "--at",
            "50",
            "--kind",
            "param",
            "--target",
            "econ.kappa_w",
            "--value",
            "0.2501",
        ],
        vec![
            "edit",
            f,
            "--branch",
            "b",
            "--at",
            "3",
            "--kind",
            "policy",
            "--target",
            "tariff.0.1.0",
            "--value",
            "0.4",
        ],
    ] {
        assert!(ceteris(&args).0, "{args:?}");
    }
    let bisect = |good: &str, tol: &str| {
        ceteris(&[
            "bisect",
            f,
            "--good",
            good,
            "--bad",
            "b",
            "--ticks",
            "8",
            "--fixture",
            "--tol",
            tol,
        ])
    };
    let (ok, out) = bisect("main", "0");
    assert!(ok);
    assert!(
        out.starts_with("edit 1: 3 Policy tariff.0.1.0 = 0.4"),
        "{out}"
    );
    let (ok, out) = bisect("main", "1e6");
    assert!(ok);
    assert!(out.starts_with("no edit of b"), "{out}");
    assert!(!bisect("b", "0").0, "good must be the parent");
}

/// A scenario whose branch `tariff` forks main at month 3 and sets `target` to 0.25 at month 4.
fn tariff_scenario(dir: &std::path::Path, target: &str) -> String {
    let f = dir.join("s.toml").to_str().unwrap().to_string();
    for args in [
        vec![
            "new",
            &f,
            "--pack-hash",
            ceteris_run::FIXTURE_PACK,
            "--engine",
            &ENGINE,
            "--seeds",
            "1",
        ],
        vec!["fork", &f, "--from", "main", "--at", "3", "--id", "tariff"],
        vec![
            "edit", &f, "--branch", "tariff", "--at", "4", "--kind", "policy", "--target", target,
            "--value", "0.25",
        ],
    ] {
        assert!(ceteris(&args).0, "{args:?}");
    }
    f
}

#[test]
fn explain_reference_reports_the_long_run_gap() {
    let dir = tempfile::tempdir().unwrap();
    let f = tariff_scenario(dir.path(), "tariff.0.1.0");
    let out = dir.path().join("out");
    let o = out.to_str().unwrap();
    let (ok, stdout) = ceteris(&[
        "explain",
        &f,
        "--branch",
        "tariff",
        "--baseline",
        "main",
        "--ticks",
        "8",
        "--fixture",
        "--out",
        o,
        "--reference",
    ]);
    assert!(ok, "{stdout}");
    let refs: Vec<&str> = stdout
        .lines()
        .filter(|l| l.starts_with("reference "))
        .collect();
    // ADR 0581: the outcomes of the branch's own tariff pair, over the world price index
    assert_eq!(refs.len(), 5, "{stdout}");
    assert!(refs[0].contains("importer_output") && refs[0].contains("gap"));
    assert!(
        stdout
            .lines()
            .any(|l| l == "reference: members run to month 504"),
        "{stdout}"
    );
    // ADR 0585: the wage floor's binds in each equilibrium read
    assert!(
        stdout
            .lines()
            .any(|l| l.starts_with("wage floor 8: baseline ")),
        "{stdout}"
    );
    // ADR 0606: the edit at month 4 puts the checkpoints at months 64 (predecessor), 124, ...
    let graded: Vec<&str> = stdout
        .lines()
        .filter(|l| l.starts_with("graded "))
        .collect();
    assert_eq!(graded.len(), 5, "{stdout}");
    assert!(graded[0].contains("ten-year month 124"), "{stdout}");
    assert!(
        stdout.lines().any(|l| l.starts_with("checkpoint 64 ")),
        "{stdout}"
    );
    // ADR 0609: the same report as the reference_comparison table
    use arrow_array::{Array, StringArray, UInt32Array};
    let bytes = std::fs::read(out.join("reference_comparison.arrow")).unwrap();
    let batch = arrow_ipc::reader::StreamReader::try_new(&bytes[..], None)
        .unwrap()
        .next()
        .unwrap()
        .unwrap();
    let text = |n: &str| {
        let c = batch.column_by_name(n).unwrap();
        let c = c.as_any().downcast_ref::<StringArray>().unwrap();
        (0..c.len())
            .map(|i| c.value(i).to_string())
            .collect::<Vec<_>>()
    };
    let month = batch.column_by_name("month").unwrap().clone();
    let month = month.as_any().downcast_ref::<UInt32Array>().unwrap();
    let (horizon, verdict, outcome) = (text("horizon"), text("verdict"), text("outcome"));
    assert!(text("branch").iter().all(|b| b == "tariff"));
    assert!(text("baseline").iter().all(|b| b == "main"));
    assert!(
        verdict
            .iter()
            .all(|v| ["agrees", "flagged", "still_adjusting"].contains(&v.as_str()))
    );
    let horizons = &horizon;
    let at = |h: &'static str| (0..batch.num_rows()).filter(move |&i| horizons[i] == h);
    assert_eq!(
        at("last_tick").map(|i| month.value(i)).collect::<Vec<_>>(),
        [8; 5]
    );
    assert_eq!(
        at("ten_year").map(|i| month.value(i)).collect::<Vec<_>>(),
        [124; 5]
    );
    // each graded row carries the verdict printed on its outcome's graded line
    let graded_rows: Vec<usize> = at("graded").chain(at("cap_unsettled")).collect();
    assert_eq!(graded_rows.len(), 5, "{horizon:?}");
    for (line, &i) in graded.iter().zip(&graded_rows) {
        assert!(line.starts_with(&format!("graded {}: month {} ", outcome[i], month.value(i))));
        let agrees = line.split(" agrees ").nth(1).unwrap().starts_with("true");
        assert_eq!(agrees, verdict[i] == "agrees", "{line}");
    }
}

#[test]
fn explain_reference_refuses_a_pair_outside_the_inputs() {
    for (target, says) in [
        ("tariff.0.99.0", "the tariff names country 0 or 99"),
        ("tariff.0.1.9", "tariff group 9 has no traded good"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let f = tariff_scenario(dir.path(), target);
        let out = dir.path().join("out");
        let (ok, stderr) = ceteris_err(&[
            "explain",
            &f,
            "--branch",
            "tariff",
            "--baseline",
            "main",
            "--ticks",
            "2",
            "--fixture",
            "--out",
            out.to_str().unwrap(),
            "--reference",
        ]);
        assert!(!ok && stderr.contains(says), "{target}: {stderr}");
        // refused before the channel-share members run (#1144)
        assert!(!out.join("channel_shares.arrow").exists(), "{target}");
    }
}

#[test]
fn fetch_recomputes_state_hashes() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("s.toml");
    let f = file.to_str().unwrap();
    for args in [
        vec![
            "new",
            f,
            "--pack-hash",
            ceteris_run::FIXTURE_PACK,
            "--engine",
            &ENGINE,
            "--seeds",
            "1,2",
        ],
        vec!["fork", f, "--from", "main", "--at", "3", "--id", "tariff"],
        vec![
            "edit",
            f,
            "--branch",
            "tariff",
            "--at",
            "4",
            "--kind",
            "policy",
            "--target",
            "tariff.0.1.0",
            "--value",
            "0.25",
        ],
    ] {
        assert!(ceteris(&args).0, "{args:?}");
    }
    let hash = |seed| ceteris(&["share", f, "--branch", "tariff", "--seed", seed]).1;
    let fetch = |h: &str| {
        ceteris(&[
            "fetch",
            h.trim(),
            "--scenario",
            f,
            "--ticks",
            "6",
            "--fixture",
        ])
    };
    let (ok, a) = fetch(&hash("1"));
    assert!(ok);
    assert!(a.starts_with("tariff seed 1 tick 6 state "), "{a}");
    assert_eq!(a, fetch(&hash("1")).1, "recomputation is deterministic");
    assert_ne!(a, fetch(&hash("2")).1, "members differ");
    assert!(!fetch("00").0, "unknown hash is an error");
}

#[test]
fn api_schema_lists_every_table() {
    let (ok, out) = ceteris(&["api", "schema"]);
    assert!(ok);
    for t in ["outcomes(", "effects(", "channel_shares("] {
        assert!(out.contains(t), "{out}");
    }
}

#[test]
fn run_writes_one_members_outcomes_and_matches_fetch() {
    use arrow_array::{StringArray, UInt32Array};

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("s.toml");
    let f = file.to_str().unwrap();
    let out = dir.path().join("out");
    let o = out.to_str().unwrap();
    for args in [
        vec![
            "new",
            f,
            "--pack-hash",
            ceteris_run::FIXTURE_PACK,
            "--engine",
            &ENGINE,
            "--seeds",
            "1,2",
        ],
        vec!["fork", f, "--from", "main", "--at", "3", "--id", "tariff"],
        vec![
            "edit",
            f,
            "--branch",
            "tariff",
            "--at",
            "4",
            "--kind",
            "policy",
            "--target",
            "tariff.0.1.0",
            "--value",
            "0.25",
        ],
    ] {
        assert!(ceteris(&args).0, "{args:?}");
    }
    let run = |seed| {
        ceteris(&[
            "run",
            f,
            "--branch",
            "tariff",
            "--seed",
            seed,
            "--ticks",
            "6",
            "--fixture",
            "--out",
            o,
        ])
    };
    let (ok, line) = run("2");
    assert!(ok, "{line}");
    let hash = ceteris(&["share", f, "--branch", "tariff", "--seed", "2"]).1;
    assert!(line.contains(&format!("run {} ", hash.trim())), "{line}");
    let (_, fetched) = ceteris(&[
        "fetch",
        hash.trim(),
        "--scenario",
        f,
        "--ticks",
        "6",
        "--fixture",
    ]);
    let state = |l: &str| l.split(" state ").nth(1).unwrap().trim().to_string();
    assert_eq!(state(&line), state(&fetched), "run and fetch agree");
    assert_eq!(line, run("2").1, "a rerun is identical");

    let bytes = std::fs::read(out.join("outcomes.arrow")).unwrap();
    let mut reader = arrow_ipc::reader::StreamReader::try_new(&bytes[..], None).unwrap();
    let batch = reader.next().unwrap().unwrap();
    assert_eq!(batch.num_rows(), 2);
    let col = |n: &str| batch.column_by_name(n).unwrap().clone();
    let member = col("member");
    let member = member.as_any().downcast_ref::<UInt32Array>().unwrap();
    assert!(member.iter().all(|m| m == Some(1)), "seed 2 is member 1");
    let names = col("outcome");
    let names = names.as_any().downcast_ref::<StringArray>().unwrap();
    assert_eq!(names.value(0), "world_price_index");
    assert!(!run("3").0, "a seed outside the scenario is refused");
}

/// P3 plan F1: new, fork, edit, ensemble, effects on the fixture write the tables, and the run
/// hash and the tables are stable.
#[test]
fn new_fork_edit_ensemble_effects_write_stable_tables() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("s.toml");
    let f = file.to_str().unwrap();
    for args in [
        vec![
            "new",
            f,
            "--pack-hash",
            ceteris_run::FIXTURE_PACK,
            "--engine",
            &ENGINE,
            "--seeds",
            "1,2",
        ],
        vec!["fork", f, "--from", "main", "--at", "3", "--id", "tariff"],
        vec![
            "edit",
            f,
            "--branch",
            "tariff",
            "--at",
            "4",
            "--kind",
            "policy",
            "--target",
            "tariff.0.1.0",
            "--value",
            "0.25",
        ],
    ] {
        assert!(ceteris(&args).0, "{args:?}");
    }
    let tables = |out: &str| {
        for verb in ["ensemble", "effects"] {
            let (ok, stdout) = ceteris(&[
                verb,
                f,
                "--branch",
                "tariff",
                "--ticks",
                "6",
                "--fixture",
                "--out",
                out,
            ]);
            assert!(ok, "{verb}: {stdout}");
        }
        [
            "outcomes.arrow",
            "effects.arrow",
            "quantiles.arrow",
            "masks.arrow",
        ]
        .map(|t| std::fs::read(std::path::Path::new(out).join(t)).unwrap())
    };
    let a = dir.path().join("a");
    let b = dir.path().join("b");
    let first = tables(a.to_str().unwrap());
    assert_eq!(
        first,
        tables(b.to_str().unwrap()),
        "tables are reproducible"
    );

    let rows = |bytes: &[u8]| {
        arrow_ipc::reader::StreamReader::try_new(bytes, None)
            .unwrap()
            .map(|b| b.unwrap().num_rows())
            .sum::<usize>()
    };
    // Two branches, two members, two outcomes; one effect row per outcome.
    assert_eq!(rows(&first[0]), 8);
    assert_eq!(rows(&first[1]), 2);
    // One band per branch and outcome; the sign field of the wage per province.
    assert_eq!(rows(&first[2]), 4);
    assert!(rows(&first[3]) > 0);
    let share = || ceteris(&["share", f, "--branch", "tariff", "--seed", "1"]).1;
    assert_eq!(share(), share(), "the run hash is stable");
}

/// Re-simulating writes a copy pinned to this build beside the file it reads (RFC 0383).
#[test]
fn resimulate_writes_a_pinned_copy_and_leaves_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("s.toml");
    let new = dir.path().join("s-here.toml");
    let (f, n) = (file.to_str().unwrap(), new.to_str().unwrap());
    let pack = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/fixtures/pack-ci");
    assert!(ceteris(&["new", f, "--pack-hash", "old", "--engine", "0.0.1+old"]).0);
    assert!(ceteris(&["fork", f, "--from", "main", "--at", "12", "--id", "a"]).0);
    let before = std::fs::read_to_string(&file).unwrap();
    let (ok, out) = ceteris(&["resimulate", f, "--pack", pack, "--out", n]);
    assert!(ok, "{out}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), before);
    let old = ceteris_run::Scenario::parse(&before).unwrap();
    let mut s = ceteris_run::Scenario::parse(&std::fs::read_to_string(&new).unwrap()).unwrap();
    let pack_hash = ceteris_pack::manifest::pack_hash(std::path::Path::new(pack)).unwrap();
    assert_eq!(s.pack_hash, pack_hash);
    assert_eq!(s.branches, old.branches);
    assert_eq!(s.pin(&s.engine.clone(), &pack_hash), Ok(()));
    assert!(old.clone().pin(&s.engine, &pack_hash).is_err());
    assert!(
        !ceteris(&["resimulate", f, "--pack", pack, "--out", n]).0,
        "never overwrites"
    );
    // A link at the output, even one to no file yet, is an existing entry and is left alone.
    #[cfg(unix)]
    {
        let link = dir.path().join("link.toml");
        let target = dir.path().join("target.toml");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        let l = link.to_str().unwrap();
        assert!(!ceteris(&["resimulate", f, "--pack", pack, "--out", l]).0);
        assert!(!target.exists());
    }
}

/// Exit status and standard error.
fn ceteris_err(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ceteris"))
        .args(args)
        .output()
        .expect("runs");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn fetch_replays_the_last_branch_matching_a_shared_run_hash() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("scenario.toml");
    let f = file.to_str().unwrap();
    let s = ceteris_run::commands::new_scenario(
        ceteris_run::FIXTURE_PACK,
        ceteris_run::FIXTURE_YEAR,
        &ENGINE,
        vec![1, 2, 1],
    );
    let s = ceteris_run::commands::fork(&s, "main", 1, "first").unwrap();
    let s = ceteris_run::commands::fork(&s, "main", 1, "last").unwrap();
    std::fs::write(&file, s.to_toml()).unwrap();
    let (ok, shared) = ceteris(&["share", f, "--branch", "first", "--seed", "1"]);
    assert!(ok);
    let (ok, fetched) = ceteris(&[
        "fetch",
        shared.trim(),
        "--scenario",
        f,
        "--ticks",
        "1",
        "--fixture",
    ]);
    assert!(ok);
    let out = dir.path().join("out");
    let (ok, direct) = ceteris(&[
        "run",
        f,
        "--branch",
        "last",
        "--seed",
        "1",
        "--ticks",
        "1",
        "--fixture",
        "--out",
        out.to_str().unwrap(),
    ]);
    assert!(ok);
    let (_, state_hash) = direct.trim().rsplit_once(" state ").unwrap();
    assert_eq!(
        fetched.trim(),
        format!("last seed 1 tick 1 state {state_hash}")
    );
}

#[test]
fn running_verbs_refuse_a_scenario_from_another_build() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    let o = out.to_str().unwrap();
    let scenario = |name: &str, pack: &str, engine: &str| {
        let f = dir.path().join(name).to_str().unwrap().to_string();
        assert!(ceteris(&["new", &f, "--pack-hash", pack, "--engine", engine]).0);
        assert!(ceteris(&["fork", &f, "--from", "main", "--at", "1", "--id", "b"]).0);
        f
    };
    let other_engine = scenario("engine.toml", ceteris_run::FIXTURE_PACK, "0.0.1+old");
    let other_pack = scenario("pack.toml", "abc", &ENGINE);
    let hash = "0".repeat(64);
    let verbs = |f: &str| -> Vec<Vec<String>> {
        let run = |words: &[&str]| words.iter().map(|w| w.to_string()).collect();
        vec![
            run(&[
                "run",
                f,
                "--branch",
                "b",
                "--seed",
                "1",
                "--ticks",
                "2",
                "--fixture",
                "--out",
                o,
            ]),
            run(&["fetch", &hash, "--scenario", f, "--ticks", "2", "--fixture"]),
            run(&[
                "ensemble",
                f,
                "--branch",
                "b",
                "--ticks",
                "2",
                "--fixture",
                "--out",
                o,
            ]),
            run(&[
                "effects",
                f,
                "--branch",
                "b",
                "--ticks",
                "2",
                "--fixture",
                "--out",
                o,
            ]),
            run(&[
                "explain",
                f,
                "--branch",
                "b",
                "--ticks",
                "2",
                "--fixture",
                "--out",
                o,
            ]),
            run(&[
                "bisect",
                f,
                "--good",
                "main",
                "--bad",
                "b",
                "--ticks",
                "2",
                "--fixture",
            ]),
        ]
    };
    for (f, named) in [
        (&other_engine, "engine 0.0.1+old (this is "),
        (&other_pack, "pack abc (this is fixture)"),
    ] {
        for args in verbs(f) {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let (ok, err) = ceteris_err(&args);
            assert!(!ok, "{args:?} ran");
            assert!(
                err.contains(named) && err.contains("re-simulate"),
                "{args:?}: {err}"
            );
        }
    }

    let run = |f: &str| {
        ceteris_err(&[
            "run",
            f,
            "--branch",
            "b",
            "--seed",
            "1",
            "--ticks",
            "2",
            "--fixture",
            "--out",
            o,
        ])
    };
    let template = scenario(
        "template.toml",
        ceteris_run::UNPINNED,
        ceteris_run::UNPINNED,
    );
    let (ok, err) = run(&template);
    assert!(ok, "a template runs on any build: {err}");
    let here = dir.path().join("here.toml");
    let h = here.to_str().unwrap();
    assert!(ceteris(&["resimulate", &other_pack, "--fixture", "--out", h]).0);
    let (ok, err) = run(h);
    assert!(ok, "the re-simulated copy runs: {err}");
}

/// `serve` creates a missing token file readable by its owner only, from the moment it exists.
#[cfg(unix)]
#[test]
fn serve_creates_the_token_file_private_and_never_overwrites_one() {
    use std::io::BufRead;
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("s.toml");
    let token = dir.path().join("token");
    let (f, t) = (file.to_str().unwrap(), token.to_str().unwrap());
    assert!(ceteris(&["new", f, "--pack-hash", "abc", "--engine", "test+1"]).0);
    let mut child = Command::new(env!("CARGO_BIN_EXE_ceteris"))
        .args([
            "serve",
            "--scenario",
            f,
            "--tables",
            dir.path().to_str().unwrap(),
        ])
        .args(["--token-file", t, "--port", "0"])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("runs");
    let mut line = String::new();
    std::io::BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    child.kill().unwrap();
    child.wait().unwrap();
    assert!(line.starts_with("listening on"), "{line}");
    let mode = std::fs::metadata(&token).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    assert_eq!(std::fs::read_to_string(&token).unwrap().trim().len(), 32);

    // A token file that cannot be read is an error, never replaced by a new token.
    let link = dir.path().join("dangling");
    std::os::unix::fs::symlink(dir.path().join("nowhere"), &link).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ceteris"))
        .args([
            "serve",
            "--scenario",
            f,
            "--tables",
            dir.path().to_str().unwrap(),
        ])
        .args(["--token-file", link.to_str().unwrap(), "--port", "0"])
        .output()
        .expect("runs");
    assert!(!out.status.success());
    assert!(!dir.path().join("nowhere").exists());
}

#[test]
fn a_scenario_starting_off_its_packs_year_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("s.toml");
    let f = file.to_str().unwrap();
    let o = dir.path().join("out");
    let new = |year: &str| {
        ceteris(&[
            "new",
            f,
            "--pack-hash",
            ceteris_run::FIXTURE_PACK,
            "--engine",
            &ENGINE,
            "--start-year",
            year,
            "--seeds",
            "1",
        ])
        .0
    };
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_ceteris"))
            .args(["run", f, "--branch", "main", "--seed", "1", "--ticks", "1"])
            .args(["--fixture", "--out", o.to_str().unwrap()])
            .output()
            .expect("runs")
    };
    assert!(new("2005"));
    let out = run();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success());
    assert!(err.contains("2005") && err.contains("2000"), "{err}");
    assert!(new("2000"));
    assert!(run().status.success());
    assert!(
        !ceteris(&[
            "new",
            f,
            "--pack-hash",
            "abc",
            "--engine",
            "t+1",
            "--start-year",
            "x"
        ])
        .0
    );
}

/// ADR 0821: a branch that switches S11 to proportional rationing at tick 0 runs to another
/// state than main, one that picks the default runs to main's, and a value outside S11's row
/// is refused.
#[test]
fn a_tick_zero_switch_edit_picks_a_section_17_2_alternative() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("s.toml");
    let f = file.to_str().unwrap();
    let o = dir.path().join("out");
    let o = o.to_str().unwrap();
    let edit = |branch, value| {
        vec![
            "edit",
            f,
            "--branch",
            branch,
            "--at",
            "0",
            "--kind",
            "switch",
            "--target",
            "econ.rationing",
            "--value",
            value,
        ]
    };
    for args in [
        vec![
            "new",
            f,
            "--pack-hash",
            ceteris_run::FIXTURE_PACK,
            "--engine",
            &ENGINE,
            "--seeds",
            "1",
        ],
        vec!["fork", f, "--from", "main", "--at", "0", "--id", "prop"],
        edit("prop", "1"),
        vec!["fork", f, "--from", "main", "--at", "0", "--id", "same"],
        edit("same", "0"),
        vec!["fork", f, "--from", "main", "--at", "0", "--id", "bad"],
        edit("bad", "3"),
    ] {
        assert!(ceteris(&args).0, "{args:?}");
    }
    let run = |branch| {
        ceteris(&[
            "run",
            f,
            "--branch",
            branch,
            "--seed",
            "1",
            "--ticks",
            "36",
            "--fixture",
            "--out",
            o,
        ])
    };
    let state = |l: &str| l.split(" state ").nth(1).unwrap().trim().to_string();
    let (ok, main) = run("main");
    assert!(ok, "{main}");
    let (ok, prop) = run("prop");
    assert!(ok, "{prop}");
    assert_ne!(state(&main), state(&prop));
    assert_eq!(
        state(&main),
        state(&run("same").1),
        "0 is the default, priority"
    );
    assert!(!run("bad").0);
}
