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
    // geoBoundaries is fetched by each user, never bundled: its derived tables stay local
    let (_, kept) = notice.split_once("Keep them for your own use:\n").unwrap();
    assert!(kept.starts_with("  geoBoundaries gbOpen"), "{kept}");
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
