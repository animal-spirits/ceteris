//! The Credits screen's list (ADR 0217): the sources of the pack the app runs on, from its
//! manifest and the `sources.toml` built into the binary.

use std::path::Path;

use ceteris_pack::credits::{Credit, SOURCES_TOML, credits};
use ceteris_pack::sources::manifest_sources;

/// The credits of the pack at `pack` and a line saying what they cover. Without a readable
/// manifest, or with a source the register lacks, every source that can feed a pack is listed
/// and the line says why.
pub fn pack_credits(pack: &Path) -> (Vec<Credit>, String) {
    let all = || credits(SOURCES_TOML, None).unwrap_or_default();
    match manifest_sources(pack) {
        Ok(used) => match credits(SOURCES_TOML, Some(&used)) {
            Ok(c) => {
                let note = format!("The {} sources your data pack is built from.", c.len());
                (c, note)
            }
            Err(e) => (all(), format!("{e}. Listing every source a pack can use.")),
        },
        Err(_) => (
            all(),
            "No data pack manifest found. Listing every source a pack can use.".into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_lists_its_manifest_sources() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("manifest.json"),
            r#"{"sources": [{"source": "natural-earth-admin1", "name": "f", "sha256": "0"}]}"#,
        )
        .unwrap();
        let (c, note) = pack_credits(dir.path());
        assert_eq!(c.len(), 1);
        assert!(note.starts_with("The 1 sources"));
    }

    #[test]
    fn no_manifest_lists_every_feeding_source() {
        let dir = tempfile::tempdir().unwrap();
        let (c, note) = pack_credits(dir.path());
        assert!(c.len() > 50);
        assert!(note.starts_with("No data pack manifest"));
    }
}
