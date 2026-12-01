//! The branch caches on disk (ADRs 0211, 0212): one chunk store per engine build under a root,
//! their sizes, the disk budgets, and the removal of stores left by other builds, which
//! the user is offered and never done automatically.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Disk budgets of ADR 0212, bytes: one interactive run to 2150, an ensemble of 32 to 2050.
pub const RUN_BUDGET: u64 = 20_000_000_000;
pub const ENSEMBLE_BUDGET: u64 = 50_000_000_000;

/// The folder holding one store per engine: the platform's cache folder.
pub fn default_root() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let xdg = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from);
    let base = match (cfg!(target_os = "macos"), home, xdg) {
        (true, Some(h), _) => h.join("Library/Caches/Ceteris"),
        (_, _, Some(x)) => x.join("ceteris"),
        (_, Some(h), _) => h.join(".cache/ceteris"),
        _ => std::env::temp_dir().join("ceteris-cache"),
    };
    base.join("branches")
}

/// The store of `engine` under `root`.
pub fn store_dir(root: &Path, engine: &str) -> PathBuf {
    root.join(engine)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cache {
    /// The engine that wrote it, from its `ENGINE` stamp.
    pub engine: String,
    pub dir: PathBuf,
    pub bytes: u64,
}

fn engine_of(dir: &Path) -> Option<String> {
    fs::read_to_string(dir.join("ENGINE")).ok()
}

fn bytes_under(dir: &Path) -> u64 {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => bytes_under(&e.path()),
            Ok(_) => e.metadata().map_or(0, |m| m.len()),
            Err(_) => 0,
        })
        .sum()
}

/// Every store under `root`, by engine. A folder without an `ENGINE` stamp is not a store and
/// is not listed; a missing root lists none.
pub fn list(root: &Path) -> io::Result<Vec<Cache>> {
    let entries = match fs::read_dir(root) {
        Ok(r) => r,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut out: Vec<Cache> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| {
            let dir = e.path();
            let engine = engine_of(&dir)?;
            Some(Cache {
                engine,
                bytes: bytes_under(&dir),
                dir,
            })
        })
        .collect();
    out.sort_by(|a, b| a.engine.cmp(&b.engine));
    Ok(out)
}

/// The stores under `root` written by an engine other than `current`.
pub fn others(root: &Path, current: &str) -> io::Result<Vec<Cache>> {
    Ok(list(root)?
        .into_iter()
        .filter(|c| c.engine != current)
        .collect())
}

/// Deletes `cache` and returns the bytes it held. Refused for the `current` engine's store and
/// for a folder whose stamp no longer names the engine it was listed with.
pub fn remove(cache: &Cache, current: &str) -> Result<u64, String> {
    let shown = cache.dir.display();
    if cache.engine == current {
        return Err(format!("{shown} is this build's cache"));
    }
    if engine_of(&cache.dir).as_deref() != Some(cache.engine.as_str()) {
        return Err(format!(
            "{shown} is no longer the cache of {}",
            cache.engine
        ));
    }
    fs::remove_dir_all(&cache.dir).map_err(|e| format!("{shown}: {e}"))?;
    Ok(cache.bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::ChunkStore;

    fn store(root: &Path, engine: &str, bytes: usize) {
        let s = ChunkStore::open(store_dir(root, engine), engine).unwrap();
        fs::write(s.dir().join("chunks").join("blob"), vec![0u8; bytes]).unwrap();
    }

    #[test]
    fn others_lists_stores_of_other_engines_with_their_size() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("branches");
        assert_eq!(list(&root).unwrap(), []);
        store(&root, "0.1+a", 1000);
        store(&root, "0.1+b", 10);
        fs::create_dir_all(root.join("not-a-store")).unwrap();
        let o = others(&root, "0.1+b").unwrap();
        assert_eq!(o.len(), 1);
        assert_eq!(o[0].engine, "0.1+a");
        assert_eq!(o[0].bytes, 1000 + "0.1+a".len() as u64);
        assert_eq!(list(&root).unwrap().len(), 2);
    }

    #[test]
    fn remove_deletes_only_another_engines_store() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("branches");
        store(&root, "old", 100);
        store(&root, "new", 100);
        let all = list(&root).unwrap();
        let (new, old) = (&all[0], &all[1]);
        assert!(remove(new, "new").unwrap_err().contains("this build"));
        let mut moved = old.clone();
        moved.engine = "other".into();
        assert!(remove(&moved, "new").is_err());
        assert_eq!(remove(old, "new").unwrap(), old.bytes);
        assert!(!old.dir.exists() && new.dir.exists());
    }
}
