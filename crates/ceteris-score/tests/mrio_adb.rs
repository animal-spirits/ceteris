#![allow(clippy::disallowed_methods)] // tests are not hashed
//! The ADB MRIO 62-economy table of 2000 (validation.toml, source `adb-mrio`): the reader
//! accepts the real file. Skipped when the file is not in the fetch cache.

use std::collections::BTreeSet;
use std::fs::File;
use std::path::{Path, PathBuf};

use arrow_array::cast::AsArray;
use arrow_ipc::reader::FileReader;
use ceteris_score::mrio;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn pack() -> PathBuf {
    std::env::var_os("CETERIS_PACK").map_or_else(|| root().join("data/packs/2000"), PathBuf::from)
}

/// ISO codes of the pack's countries table, `None` without a pack.
fn pack_countries() -> Option<BTreeSet<String>> {
    let file = File::open(pack().join("countries.arrow")).ok()?;
    let mut codes = BTreeSet::new();
    for batch in FileReader::try_new(file, None).ok()? {
        let batch = batch.ok()?;
        let column = batch.column_by_name("code")?;
        codes.extend(
            column
                .as_string::<i32>()
                .iter()
                .flatten()
                .map(str::to_owned),
        );
    }
    Some(codes)
}

#[test]
fn reads_the_real_2000_table() {
    let path = root().join("data/cache/ADB-MRIO-2000_Mar2022-3.xlsx");
    if !path.exists() {
        return;
    }
    let table = mrio::read(&path).unwrap();
    // 62 economies and the rest of the world, which ADB labels `RoW`.
    assert_eq!(table.uses.len(), 63, "{:?}", table.uses.keys());
    assert_eq!(table.io.len(), 63);
    let countries = pack_countries();
    assert!(
        countries.is_some() || !pack().exists(),
        "countries table unreadable"
    );
    let mut unmapped = Vec::new();
    for (code, use_) in &table.uses {
        assert!(use_.total.iter().sum::<f64>() > 0.0, "{code}: no use");
        assert!(use_.home.iter().sum::<f64>() > 0.0, "{code}: no home use");
        let output_seen = table.io[code].iter().flatten().any(|a| a.is_finite());
        assert!(output_seen, "{code}: no output");
        if countries.as_ref().is_some_and(|c| !c.contains(code)) {
            unmapped.push(code.clone());
        }
    }
    // The rest of the world has no pack country; every other code must map.
    unmapped.retain(|c| c != "RoW");
    assert!(unmapped.is_empty(), "not in the pack: {unmapped:?}");
}
