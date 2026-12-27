//! The pack build: its configuration, the country names it writes, and the invariants and
//! pinned digests of the pack's tables.

mod common;

use std::collections::BTreeSet;
use std::fs::File;
use std::path::Path;

use arrow_array::cast::AsArray;
use arrow_array::types::{Float64Type, UInt32Type};
use arrow_array::{ArrowPrimitiveType, RecordBatch};
use arrow_ipc::reader::FileReader;
use ceteris_pack::build::country_names;
use ceteris_pack::econ::build::TABLES;
use ceteris_pack::econ::monetary;
use ceteris_pack::geo::disputed;
use ceteris_pack::geo::provinces::{BORDERS, borders};
use ceteris_pack::read::natural_earth::ADMIN0;
use ceteris_pack::sources::{dated_config, workspace_root};
use common::{cached, pack_table, strings};

const GOLDEN_P1: &str = "tests/golden/p1-pack.txt";

fn column<T: ArrowPrimitiveType>(path: &Path, name: &str) -> Vec<T::Native> {
    let reader = FileReader::try_new(File::open(path).unwrap(), None).unwrap();
    let batches: Vec<RecordBatch> = reader.map(Result::unwrap).collect();
    batches
        .iter()
        .flat_map(|b| {
            b.column_by_name(name)
                .unwrap()
                .as_primitive::<T>()
                .values()
                .to_vec()
        })
        .collect()
}

#[test]
fn the_2000_borders_remap_successor_states() {
    let b = borders(2000).unwrap();
    assert_eq!(b.country["SDS"], "SDN");
    assert_eq!(b.country["MNE"], "YUG");
    assert_eq!(b.province["RUS-283"], "UKR");
    assert_eq!(b.names["YUG"], "Yugoslavia");
    assert_eq!(b.names["SWZ"], "Swaziland");
}

/// Serbia and Montenegro keeps Yugoslavia's code at 2005 under its 2003 name; at 2010 Serbia,
/// Montenegro and Kosovo take Natural Earth's codes and sovereigns; South Sudan stays in Sudan and
/// the Netherlands Antilles stand at both origins (ADR 0816).
#[test]
fn the_2005_and_2010_borders_follow_the_states_of_their_origin() {
    let b = borders(2005).unwrap();
    assert_eq!(b.country["SRB"], "YUG");
    assert_eq!(b.country["MNE"], "YUG");
    assert_eq!(b.names["YUG"], "Serbia and Montenegro");
    assert_eq!(b.sovereign["KOS"], "YUG");
    assert!(!b.sovereign.contains_key("TLS"));
    assert_eq!(b.names["TLS"], "Timor-Leste");
    let b = borders(2010).unwrap();
    for code in ["SRB", "MNE", "YUG"] {
        assert!(!b.country.contains_key(code), "{code}");
        assert!(!b.names.contains_key(code), "{code}");
    }
    assert!(!b.sovereign.contains_key("KOS"));
    for b in [borders(2005).unwrap(), b] {
        assert_eq!(b.country["SDS"], "SDN");
        assert_eq!(b.country["CUW"], "ANT");
        assert_eq!(b.province["RUS-283"], "UKR");
        assert_eq!(b.sovereign["ANT"], "NLD");
        assert_eq!(b.names["SWZ"], "Swaziland");
    }
}

/// At 2019 and 2022 South Sudan, Curacao and Sint Maarten stand as Natural Earth has them, and
/// Crimea stays in Russia, which administered it; North Macedonia keeps its old name at 2019 only
/// (ADR 0847).
#[test]
fn the_2019_and_2022_borders_follow_the_states_of_their_origin() {
    for year in [2019, 2022] {
        let b = borders(year).unwrap();
        for code in ["SDS", "CUW", "SXM"] {
            assert!(!b.country.contains_key(code), "{code} {year}");
        }
        assert!(!b.province.contains_key("RUS-283"), "{year}");
        assert!(!b.sovereign.contains_key("ANT"), "{year}");
        assert_eq!(b.names["SWZ"], "Eswatini");
        assert_eq!(b.country["KAB"], "KAZ");
    }
    assert_eq!(borders(2019).unwrap().names["MKD"], "Macedonia");
    assert!(!borders(2022).unwrap().names.contains_key("MKD"));
}

/// An origin with no dated config stops the build naming the file, never falling back to 2000
/// (ADR 0811).
#[test]
fn an_origin_without_its_dated_configs_fails_naming_each_file() {
    let root = workspace_root();
    for stem in [BORDERS, disputed::STEM, monetary::RULES] {
        let err = dated_config(&root, stem, 1999).unwrap_err();
        assert!(err.contains(&format!("{stem}_1999.toml")), "{err}");
        assert!(dated_config(&root, stem, 2000).is_ok(), "{stem}");
    }
    assert!(borders(1999).unwrap_err().contains("borders_1999.toml"));
    assert!(
        disputed::table(1999)
            .unwrap_err()
            .contains("disputed_1999.toml")
    );
}

/// Names that states took after 1 January 2000, which a 2000 pack must not show (ADR 0143).
const LATER_NAMES: [&str; 7] = [
    "Czechia",
    "eSwatini",
    "Eswatini",
    "North Macedonia",
    "Türkiye",
    "Cabo Verde",
    "Timor-Leste",
];

/// W7 (ADR 0143): every state the pack names, as a country or a sovereign, has a short name that
/// is not its bare code, on the committed CI pack and on the built pack where there is one. The
/// built pack also shows no name taken after 2000; the CI pack takes the names at its next
/// regeneration (ADR 0370).
#[test]
fn every_state_has_a_short_name() {
    let ci = workspace_root().join("tests/fixtures/pack-ci/countries.arrow");
    let built = pack_table("countries.arrow");
    for path in std::iter::once(&ci).chain(&built) {
        for (code, name) in [("code", "name"), ("sovereign", "sovereign_name")] {
            let codes = strings(path, code);
            let names = strings(path, name);
            assert_eq!(codes.len(), names.len());
            for (c, n) in codes.iter().zip(&names) {
                assert!(
                    !n.trim().is_empty() && n != c,
                    "{}: {c} has no short name ({n:?})",
                    path.display()
                );
            }
        }
    }
    if let Some(path) = &built {
        let names = strings(path, "name");
        let later: Vec<_> = names
            .iter()
            .filter(|n| LATER_NAMES.contains(&n.as_str()))
            .collect();
        assert!(later.is_empty(), "names from after 2000: {later:?}");
    }
}

#[test]
fn countries_are_named_from_admin_0_and_the_borders() {
    let Some(admin0) = cached(ADMIN0) else {
        return;
    };
    let names = country_names(&admin0, &borders(2000).unwrap().names).unwrap();
    assert_eq!(names["FRA"].as_deref(), Some("France"));
    assert_eq!(names["YUG"].as_deref(), Some("Yugoslavia"));
    assert_eq!(names["CZE"].as_deref(), Some("Czech Republic"));
}

#[test]
fn the_pack_tables_hold_their_invariants() {
    let (Some(provinces), Some(counties)) =
        (pack_table("provinces.arrow"), pack_table("counties.arrow"))
    else {
        return;
    };
    let ids = strings(&provinces, "id");
    assert_eq!(ids.iter().collect::<BTreeSet<_>>().len(), ids.len());
    let area = column::<Float64Type>(&provinces, "area_km2");
    let total: f64 = area.iter().sum();
    assert!((total - 134.5e6).abs() <= 0.01 * 134.5e6, "{total}");
    let home = column::<UInt32Type>(&counties, "province");
    assert!(home.iter().all(|&h| (h as usize) < ids.len()));
    assert!(home.windows(2).all(|w| w[0] <= w[1]));

    let Some(manifest) = pack_table("manifest.json") else {
        return;
    };
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(manifest).unwrap()).unwrap();
    let stats = &manifest["stats"];
    assert!(stats["county_area_outside_province"].as_f64().unwrap() < 0.05);
}

/// The P1 table digests the manifest records (all but the econ tables). Regenerate deliberately
/// with `CETERIS_BLESS=1` after rebuilding, and say why in the commit.
#[test]
fn pack_tables_match_golden() {
    let Some(manifest) = pack_table("manifest.json") else {
        return;
    };
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(manifest).unwrap()).unwrap();
    let mut lines = vec!["# P1 pack 2000: table sha256 from manifest.json".to_owned()];
    for (name, digest) in manifest["tables"].as_object().unwrap() {
        if !TABLES.contains(&name.as_str()) {
            lines.push(format!("{name} {}", digest.as_str().unwrap()));
        }
    }
    let actual = lines.join("\n") + "\n";
    let golden = workspace_root().join(GOLDEN_P1);
    if std::env::var_os("CETERIS_BLESS").is_some() {
        std::fs::write(&golden, actual).unwrap();
        return;
    }
    assert_eq!(std::fs::read_to_string(golden).unwrap(), actual);
}

/// The SHA-256 of every file under `dir` but `web/map.pmtiles`, by path relative to `dir`.
#[cfg(feature = "geos")]
fn digests(dir: &Path) -> std::collections::BTreeMap<String, String> {
    use sha2::{Digest, Sha256};
    let mut out = std::collections::BTreeMap::new();
    let mut todo = vec![dir.to_owned()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap() {
            let path = e.unwrap().path();
            if path.is_dir() {
                todo.push(path);
                continue;
            }
            let name = path
                .strip_prefix(dir)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            if name != "web/map.pmtiles" {
                let digest = Sha256::digest(std::fs::read(&path).unwrap());
                out.insert(name, format!("{digest:x}"));
            }
        }
    }
    out
}

/// Two builds of the whole pack write the same bytes: every file, the manifest with its
/// digests among them, but the tiles archive, whose tiles tippecanoe writes in a varying order
/// (the manifest pins each layer's GeoJSON instead).
#[cfg(feature = "geos")]
#[test]
#[cfg_attr(
    debug_assertions,
    ignore = "builds the whole pack twice; run with --release"
)]
fn two_builds_write_the_same_bytes() {
    use ceteris_pack::build::build;
    use ceteris_pack::fetch;

    let missing: Vec<String> = fetch::entries(&workspace_root())
        .unwrap()
        .into_iter()
        .filter(|e| !e.optional && !fetch::path_of(&e.name).exists())
        .map(|e| e.name)
        .collect();
    if !missing.is_empty() {
        eprintln!("skipping: {} files not in the fetch cache", missing.len());
        return;
    }
    if std::process::Command::new("tippecanoe")
        .arg("--version")
        .output()
        .is_err()
    {
        eprintln!("skipping: no tippecanoe on PATH");
        return;
    }
    let dirs = [tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap()];
    let built: Vec<_> = dirs
        .iter()
        .map(|d| build(d.path(), None).unwrap())
        .collect();
    assert_eq!(built[0].tables, built[1].tables);
    let (a, b) = (digests(dirs[0].path()), digests(dirs[1].path()));
    assert!(a.contains_key("manifest.json") && a.contains_key("web/counties.fill"));
    assert_eq!(a, b);
    // Each file the manifest lists carries that file's digest; a tile layer's is its GeoJSON's.
    let text = std::fs::read_to_string(dirs[0].path().join("manifest.json")).unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&text).unwrap();
    let tables = manifest["tables"].as_object().unwrap();
    assert_eq!(tables.len(), built[0].tables.len());
    for (name, digest) in tables {
        if !name.starts_with("web/map.pmtiles:") {
            assert_eq!(digest.as_str(), Some(a[name].as_str()), "{name}");
        }
    }
}
