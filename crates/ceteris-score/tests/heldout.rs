//! The scorer is the reader of validation sources (RFC 0314; #246).

use std::fs;
use std::path::Path;

use ceteris_pack::fetch;
use ceteris_pack::sources::{CONFIG_DIR, workspace_root};
use ceteris_score::heldout::{Class, Refusal, Register, open};
use ceteris_score::report::{Report, Row};

const SOURCES: &str = r#"
[[source]]
id = "held"
use = "validation"
holdout = "H"

[[source]]
id = "cross"
use = "validation"
holdout = "R"

[[source]]
id = "unregistered"
use = "validation"
holdout = "H"

[[source]]
id = "input"
use = "primary"
"#;

fn workspace(dir: &Path, sha: &str) {
    let config = dir.join(CONFIG_DIR);
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("sources.toml"), SOURCES).unwrap();
    fs::write(
        config.join("validation.toml"),
        format!(
            r#"
[[file]]
source = "held"
name = "held.csv"
sha256 = "{sha}"

[[file]]
source = "cross"
name = "cross.csv"
sha256 = "{sha}"

[[file]]
source = "unregistered"
name = "unregistered.csv"
sha256 = "{sha}"
"#
        ),
    )
    .unwrap();
    fs::write(
        config.join("prereg.toml"),
        format!(
            r#"
[[entry]]
source = "held"
metric = "ratio"
tolerance = "70% in band"
target_sha256 = "{sha}"
"#
        ),
    )
    .unwrap();
}

fn fixture(body: &str) -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("held.csv");
    fs::write(&file, body).unwrap();
    let (sha, _) = fetch::digest(&file).unwrap();
    workspace(dir.path(), &sha);
    (dir, sha)
}

#[test]
fn a_preregistered_h_file_opens_with_its_metric_and_tolerance() {
    let (dir, sha) = fixture("a,1\n");
    let register = Register::load(dir.path()).unwrap();
    let target = register.target("held", "held.csv").unwrap();
    assert_eq!(target.class, Some(Class::H));
    assert_eq!(target.sha256, sha);
    assert!(target.independent());
    let pre = target.prereg.as_ref().unwrap();
    assert_eq!(
        (pre.metric.as_str(), pre.tolerance.as_str()),
        ("ratio", "70% in band")
    );
    assert_eq!(
        open(&target, dir.path()).unwrap(),
        dir.path().join("held.csv")
    );
}

#[test]
fn a_source_that_is_not_validation_is_refused() {
    let (dir, _) = fixture("a,1\n");
    let register = Register::load(dir.path()).unwrap();
    assert_eq!(
        register.target("input", "held.csv"),
        Err(Refusal::NotValidation {
            source: "input".into(),
            usage: "primary".into()
        })
    );
}

#[test]
fn an_h_file_without_a_preregistration_is_refused() {
    let (dir, _) = fixture("a,1\n");
    let register = Register::load(dir.path()).unwrap();
    assert!(matches!(
        register.target("unregistered", "unregistered.csv"),
        Err(Refusal::NotPreregistered { .. })
    ));
}

#[test]
fn a_file_outside_validation_toml_is_refused() {
    let (dir, _) = fixture("a,1\n");
    let register = Register::load(dir.path()).unwrap();
    assert!(matches!(
        register.target("held", "other.csv"),
        Err(Refusal::UnknownFile { .. })
    ));
}

#[test]
fn a_file_whose_digest_moved_is_refused() {
    let (dir, _) = fixture("a,1\n");
    let target = Register::load(dir.path())
        .unwrap()
        .target("held", "held.csv")
        .unwrap();
    fs::write(dir.path().join("held.csv"), "a,2\n").unwrap();
    assert!(matches!(
        open(&target, dir.path()),
        Err(Refusal::Digest { .. })
    ));
    fs::remove_file(dir.path().join("held.csv")).unwrap();
    assert!(matches!(
        open(&target, dir.path()),
        Err(Refusal::NotFetched(_))
    ));
}

#[test]
fn an_r_source_is_a_cross_check_not_an_independent_pass() {
    let (dir, _) = fixture("a,1\n");
    let target = Register::load(dir.path())
        .unwrap()
        .target("cross", "cross.csv")
        .unwrap();
    assert_eq!(target.class, Some(Class::R));
    assert!(!target.independent());
    assert!(Row::preregistered(&target, "1.0".into(), true).is_none());
}

#[test]
fn a_miss_is_a_row_in_the_report_not_an_error() {
    let (dir, _) = fixture("a,1\n");
    let target = Register::load(dir.path())
        .unwrap()
        .target("held", "held.csv")
        .unwrap();
    let report = Report {
        rows: vec![Row::preregistered(&target, "0.42 within".into(), false).unwrap()],
    };
    let table = report.markdown();
    assert!(table.contains("report-only until P9"));
    assert!(table.contains("| held | H | ratio | 70% in band | 0.42 within | miss |"));
}

#[test]
fn every_held_out_file_in_the_real_register_resolves() {
    let root = workspace_root();
    let register = Register::load(&root).unwrap();
    let files = fetch::validation_entries(&root).unwrap();
    let mut held = 0;
    for f in &files {
        let target = register.target(&f.source, &f.name).unwrap();
        if target.class.is_some() {
            held += 1;
        }
    }
    assert!(held > 0, "no held-out file in validation.toml");
    let wid = files.iter().find(|f| f.source == "wid").unwrap();
    let target = register.target("wid", &wid.name).unwrap();
    assert!(target.independent() && target.prereg.is_some());
}

#[test]
fn a_pack_source_in_the_real_register_is_refused() {
    let root = workspace_root();
    let pack = fetch::entries(&root).unwrap();
    let input = pack.first().unwrap();
    assert!(matches!(
        Register::load(&root)
            .unwrap()
            .target(&input.source, &input.name),
        Err(Refusal::NotValidation { .. })
    ));
}

/// RFC 0314 D2's end state: calibration and the pack build cannot link the reader of held-out
/// files. Only the CLI may depend on the scorer.
#[test]
fn no_crate_but_the_cli_depends_on_the_scorer() {
    let crates = workspace_root().join("crates");
    let mut linked = Vec::new();
    for entry in fs::read_dir(&crates).unwrap() {
        let dir = entry.unwrap().path();
        let name = dir.file_name().unwrap().to_string_lossy().into_owned();
        let Ok(manifest) = fs::read_to_string(dir.join("Cargo.toml")) else {
            continue;
        };
        let manifest: toml::Table = manifest.parse().unwrap();
        let depends = ["dependencies", "dev-dependencies", "build-dependencies"]
            .iter()
            .filter_map(|k| manifest.get(*k).and_then(toml::Value::as_table))
            .any(|deps| deps.contains_key("ceteris-score"));
        if depends && name != "ceteris-cli" {
            linked.push(name);
        }
    }
    assert!(linked.is_empty(), "{linked:?} depend on ceteris-score");
}
