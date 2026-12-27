//! The notice beside every export (ADR 0213): the credit of each source in the lineage of the
//! pack the export was written from, and the sources whose derived data may not be passed on.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

use crate::credits::{self, SOURCES_TOML};
use crate::sources;

/// The notice's file name in an export folder.
pub const FILE: &str = "NOTICE.txt";

/// The notice of an export derived from the sources in `lineage`, as the register in `sources`
/// credits them.
pub fn text(sources: &str, lineage: &BTreeSet<String>) -> Result<String, String> {
    let credits = credits::credits(sources, Some(lineage))?;
    let restricted = sources::restricted(sources, lineage)?;
    let mut s = String::from(
        "Ceteris Paribus export notice\n\n\
         The files in this folder were written by Ceteris Paribus from a data pack built from \
         the sources below. Simulated results after the first tick are model output and may be \
         published with these credits.\n",
    );
    if !restricted.is_empty() {
        s.push_str(
            "\nThe initial state (tick 0) and the input tables in this folder derive from sources \
             whose terms do not allow redistribution. Keep them for your own use:\n",
        );
        for c in credits.iter().filter(|c| restricted.contains(&c.id)) {
            let _ = writeln!(s, "  {} ({})", c.name, c.licence);
        }
    }
    s.push_str("\nSources\n");
    s.push_str(&credits::blocks(&credits));
    Ok(s)
}

/// Writes the notice of the pack in `pack` into the export folder `out`.
pub fn write(pack: &Path, out: &Path) -> Result<(), String> {
    let lineage = sources::lineage_sources(pack)?;
    let path = out.join(FILE);
    std::fs::write(&path, text(SOURCES_TOML, &lineage)?)
        .map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOML: &str = r#"
[[source]]
id = "open"
name = "Open data"
provider = "P"
licence = "CC-BY-4.0"
licence_url = "https://o"
attribution = "Credit open"
use = "primary"
policy = "bundle"

[[source]]
id = "fetched"
name = "Fetched data"
provider = "Q"
licence = "CC-BY-NC-4.0"
licence_url = "https://f"
attribution = "Credit fetched"
use = "primary"
policy = "fetch"

[[source]]
id = "closed"
name = "Closed data"
provider = "R"
licence = "CC-BY-4.0"
licence_url = "https://c"
attribution = "Credit closed"
use = "primary"
policy = "bundle-aggregates"
closed_source_only = true
"#;

    fn ids(v: &[&str]) -> BTreeSet<String> {
        v.iter().map(|&s| s.to_owned()).collect()
    }

    #[test]
    fn the_notice_credits_every_source_of_the_lineage_and_no_other() {
        let t = text(TOML, &ids(&["open", "fetched"])).unwrap();
        assert!(t.contains("Credit open") && t.contains("Credit fetched"));
        assert!(!t.contains("Credit closed"));
    }

    #[test]
    fn sources_that_bar_redistribution_are_named() {
        let t = text(TOML, &ids(&["open", "fetched", "closed"])).unwrap();
        let (_, kept) = t.split_once("Keep them for your own use:\n").unwrap();
        let (kept, _) = kept.split_once("\nSources\n").unwrap();
        assert_eq!(
            kept,
            "  Closed data (CC-BY-4.0)\n  Fetched data (CC-BY-NC-4.0)\n"
        );
        let open = text(TOML, &ids(&["open"])).unwrap();
        assert!(!open.contains("Keep them"));
    }

    /// RFC 0568 D2: FAOSTAT and the New York Fed's estimates are credited as their terms ask and
    /// are not among the sources to keep for one's own use.
    #[test]
    fn the_registered_faostat_and_new_york_fed_credits_travel_with_an_export() {
        let used = ids(&["faostat", "geoboundaries", "ny-fed-hlw"]);
        let t = text(SOURCES_TOML, &used).unwrap();
        let (_, kept) = t.split_once("Keep them for your own use:\n").unwrap();
        let (kept, credits) = kept.split_once("\nSources\n").unwrap();
        assert!(kept.starts_with("  geoBoundaries gbOpen"), "{kept}");
        assert_eq!(kept.lines().count(), 1, "{kept}");
        for line in [
            "Licence: CC-BY-4.0. Changed:",
            "(c) 2026 Federal Reserve Bank of New York. Content from the New York Fed subject to \
             the Terms of Use at newyorkfed.org.",
            "Available under the same Terms of Use.",
        ] {
            assert!(credits.contains(line), "{line}");
        }
    }

    #[test]
    fn a_source_missing_from_the_register_is_refused() {
        assert!(text(TOML, &ids(&["x"])).unwrap_err().contains('x'));
    }

    #[test]
    fn a_pack_without_lineage_is_credited_by_its_manifest_sources() {
        let pack = tempfile::tempdir().unwrap();
        std::fs::write(
            pack.path().join("manifest.json"),
            r#"{"sources": [{"source": "natural-earth"}, {"source": "baci"}]}"#,
        )
        .unwrap();
        let out = tempfile::tempdir().unwrap();
        write(pack.path(), out.path()).unwrap();
        let t = std::fs::read_to_string(out.path().join(FILE)).unwrap();
        assert!(t.contains("Natural Earth") && t.contains("BACI"));
    }

    #[test]
    fn a_pack_with_lineage_is_credited_by_it() {
        let pack = tempfile::tempdir().unwrap();
        std::fs::write(
            pack.path().join("manifest.json"),
            r#"{"sources": [{"source": "natural-earth"}, {"source": "baci"}],
                "lineage": {"cells.arrow": ["natural-earth"]}}"#,
        )
        .unwrap();
        let used = sources::lineage_sources(pack.path()).unwrap();
        assert_eq!(used, ids(&["natural-earth"]));
    }
}
