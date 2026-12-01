//! The start-up offer to delete branch caches left by other builds (ADRs 0211, 0212; #796).
//! Never done without the user's press: results are recomputable from their scenarios, but a
//! user may keep an old build's cache to open its results read-only.

use std::path::Path;

use ceteris_run::cache::{self, Cache};

use crate::formats::size;
use crate::strings::tr;

#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub caches: Vec<Cache>,
    pub text: String,
}

/// The caches of other engines under `root` that the user has not chosen to keep, and the line
/// that offers them; None when there are none.
pub fn offer(root: &Path, engine: &str, kept: &[String]) -> Result<Option<Offer>, String> {
    let caches: Vec<Cache> = cache::others(root, engine)
        .map_err(|e| format!("{}: {e}", root.display()))?
        .into_iter()
        .filter(|c| !kept.contains(&c.engine))
        .collect();
    if caches.is_empty() {
        return Ok(None);
    }
    let bytes = caches.iter().map(|c| c.bytes).sum();
    let text = tr(
        "caches-offer",
        &[
            ("one", if caches.len() == 1 { "yes" } else { "no" }),
            ("count", &caches.len().to_string()),
            ("size", &size(bytes)),
        ],
    );
    Ok(Some(Offer { caches, text }))
}

/// Deletes every cache of `offer`; returns the bytes freed and the first failure, if any.
pub fn delete(offer: &Offer, engine: &str) -> (u64, Option<String>) {
    let mut freed = 0;
    let mut failure = None;
    for c in &offer.caches {
        match cache::remove(c, engine) {
            Ok(b) => freed += b,
            Err(e) => {
                failure.get_or_insert(e);
            }
        }
    }
    (freed, failure)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceteris_run::store::ChunkStore;

    #[test]
    fn offers_other_builds_not_kept_and_deletes_only_them() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for e in ["old", "older", "now"] {
            ChunkStore::open(cache::store_dir(root, e), e).unwrap();
        }
        assert_eq!(offer(&dir.path().join("none"), "now", &[]).unwrap(), None);
        let o = offer(root, "now", &["older".into()]).unwrap().unwrap();
        assert_eq!(o.caches.len(), 1);
        assert!(
            o.text
                .starts_with("Branch caches from another build use 3 B.")
        );
        let (freed, failure) = delete(&o, "now");
        assert_eq!((freed, failure), (3, None));
        let left: Vec<String> = cache::list(root)
            .unwrap()
            .into_iter()
            .map(|c| c.engine)
            .collect();
        assert_eq!(left, ["now", "older"]);
        assert_eq!(offer(root, "now", &["older".into()]).unwrap(), None);
    }
}
