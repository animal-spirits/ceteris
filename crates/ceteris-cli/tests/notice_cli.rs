//! Every export from a pack carries `NOTICE.txt` with the credits of its lineage (ADR 0213).

use std::path::PathBuf;
use std::process::Command;

fn pack() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/pack-ci")
}

#[test]
fn an_export_carries_the_notice_of_its_pack() {
    let out = tempfile::tempdir().unwrap();
    let run = Command::new(env!("CARGO_BIN_EXE_ceteris"))
        .args(["export", "--pack"])
        .arg(pack())
        .arg("--out")
        .arg(out.path())
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let notice = std::fs::read_to_string(out.path().join("NOTICE.txt")).unwrap();
    let used = ceteris_pack::sources::lineage_sources(&pack()).unwrap();
    let credits =
        ceteris_pack::credits::credits(ceteris_pack::credits::SOURCES_TOML, Some(&used)).unwrap();
    assert_eq!(credits.len(), used.len());
    for c in &credits {
        assert!(notice.contains(&c.attribution), "{}", c.id);
    }
    // the sources fetched by each user and never bundled keep the derived tables local: the
    // notice names exactly those of the lineage (geoBoundaries among them), in credit order
    let (_, kept) = notice.split_once("Keep them for your own use:\n").unwrap();
    let (kept, _) = kept.split_once("\nSources\n").unwrap();
    let restricted =
        ceteris_pack::sources::restricted(ceteris_pack::credits::SOURCES_TOML, &used).unwrap();
    let expected: String = credits
        .iter()
        .filter(|c| restricted.contains(&c.id))
        .map(|c| format!("  {} ({})\n", c.name, c.licence))
        .collect();
    assert_eq!(kept, expected);
    assert!(kept.contains("  geoBoundaries gbOpen"), "{kept}");
}

#[test]
fn a_fixture_run_credits_no_source() {
    let out = tempfile::tempdir().unwrap();
    let status = Command::new(env!("CARGO_BIN_EXE_ceteris"))
        .args(["run", "--fixture", "--ticks", "2", "--out"])
        .arg(out.path())
        .status()
        .unwrap();
    assert!(status.success());
    assert!(!out.path().join("NOTICE.txt").exists());
}
