//! Every reader of a cached source file opens it through `Cache::open` (ADRs 0859, 0863): the
//! files `cache.rs`, `fetch.rs` and `setup.rs` write the cache and may join paths onto it; any
//! other join onto a cache directory outside a test module is a reader that skips the digest check
//! and the manifest record. The held-out files of `ceteris-score` are opened through its register,
//! which checks their digests (ADR 0312), and are not pack sources.

use std::path::{Path, PathBuf};

const CRATES: [&str; 4] = [
    "ceteris-pack",
    "ceteris-calibrate",
    "ceteris-cli",
    "ceteris-econ",
];
const WRITERS: [&str; 3] = ["cache.rs", "fetch.rs", "setup.rs"];

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn no_reader_joins_a_path_onto_the_cache() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut files = Vec::new();
    for c in CRATES {
        sources(&crates.join(c).join("src"), &mut files);
    }
    let mut found = Vec::new();
    for file in files {
        if file.parent().unwrap().ends_with("ceteris-pack/src")
            && WRITERS.iter().any(|w| file.ends_with(w))
        {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        let body = text.split("#[cfg(test)]\nmod tests").next().unwrap();
        for (i, line) in body.lines().enumerate() {
            if line.contains("cache.join(") || line.contains("cache_dir.join(") {
                found.push(format!("{}:{}: {}", file.display(), i + 1, line.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "readers outside the opener:\n{}",
        found.join("\n")
    );
}
