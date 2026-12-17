//! Helpers of the scorer's real-file tests: the workspace, its fetch cache and the built pack.

#![allow(dead_code)]

use std::fs::File;
use std::path::{Path, PathBuf};

use arrow_array::cast::AsArray;
use arrow_array::types::Float64Type;
use arrow_ipc::reader::FileReader;
use ceteris_pack::fetch::CACHE_DIR;
use ceteris_score::heldout::Refusal;

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn cache() -> PathBuf {
    root().join(CACHE_DIR)
}

pub fn pack() -> PathBuf {
    std::env::var_os("CETERIS_PACK").map_or_else(|| root().join("data/packs/2000"), PathBuf::from)
}

/// A held-out read, or None (with a note) when the file is not in the cache: data tests skip
/// without it. Any other refusal (a moved digest, a missing pre-registration) fails the test.
pub fn fetched<T>(read: Result<T, Refusal>) -> Option<T> {
    match read {
        Ok(v) => Some(v),
        Err(Refusal::NotFetched(path)) => {
            eprintln!(
                "skipping: no {} in the cache; fetch it with `ceteris pack fetch`",
                path.display()
            );
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// A file of the fetch cache, or None (with a note) when it has not been fetched.
pub fn cached(name: &str) -> Option<PathBuf> {
    let path = cache().join(name);
    if path.exists() {
        Some(path)
    } else {
        eprintln!("skipping: no {name} in the cache; fetch it with `ceteris pack fetch`");
        None
    }
}

/// A table of the built pack, or None (with a note) when the pack has not been built.
pub fn pack_table(name: &str) -> Option<PathBuf> {
    let path = pack().join(name);
    if path.exists() {
        Some(path)
    } else {
        eprintln!(
            "skipping: no {name} in {}; build the pack first",
            pack().display()
        );
        None
    }
}

fn batches(path: &Path) -> Vec<arrow_array::RecordBatch> {
    FileReader::try_new(File::open(path).unwrap(), None)
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

/// A string column of an Arrow file, every batch in order.
pub fn strings(path: &Path, column: &str) -> Vec<String> {
    optional_strings(path, column)
        .into_iter()
        .map(Option::unwrap)
        .collect()
}

/// A string column with nulls, every batch in order.
pub fn optional_strings(path: &Path, column: &str) -> Vec<Option<String>> {
    batches(path)
        .iter()
        .flat_map(|b| {
            let a = b.column_by_name(column).unwrap().as_string::<i32>().clone();
            a.iter().map(|x| x.map(str::to_owned)).collect::<Vec<_>>()
        })
        .collect()
}

/// An f64 column of an Arrow file, every batch in order.
pub fn floats(path: &Path, column: &str) -> Vec<f64> {
    batches(path)
        .iter()
        .flat_map(|b| {
            b.column_by_name(column)
                .unwrap()
                .as_primitive::<Float64Type>()
                .values()
                .to_vec()
        })
        .collect()
}
