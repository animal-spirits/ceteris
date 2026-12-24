//! The fetch cache as the readers see it: every reader opens a cached file through
//! [`Cache::open`], which checks a pinned file's digest and size the first time the process
//! opens it (ADR 0863) and records the file, so the manifest lists the files the build opened
//! (ADR 0859), and which tables each file feeds (RFC 0568).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::fetch::{self, Entry, Status};

/// The cached files this process has checked against their pins, by path, pinned digest and
/// size. A file is hashed once per process whichever check reached it first.
static VERIFIED: Mutex<BTreeSet<(PathBuf, String, u64)>> = Mutex::new(BTreeSet::new());

/// Marks `entry`'s cached file as checked against its pin.
pub(crate) fn mark_verified(cache: &Path, entry: &Entry) {
    if let (Some(sha), Some(bytes)) = (&entry.sha256, entry.bytes) {
        VERIFIED.lock().expect("verified set").insert((
            cache.join(&entry.name),
            sha.clone(),
            bytes,
        ));
    }
}

fn verified(path: &Path, entry: &Entry) -> bool {
    match (&entry.sha256, entry.bytes) {
        (Some(sha), Some(bytes)) => {
            VERIFIED
                .lock()
                .expect("verified set")
                .contains(&(path.to_owned(), sha.clone(), bytes))
        }
        _ => false,
    }
}

/// The tables a file feeds: those named, or, with `None`, any table built after it.
type Feeds = Option<BTreeSet<String>>;

/// What each opened file feeds, by name, and the tables of the [`Cache::only_for`] running.
#[derive(Default)]
struct Reads {
    feeds: BTreeMap<String, Feeds>,
    scope: Feeds,
}

/// A fetch cache directory and the entries pinned for it.
pub struct Cache {
    dir: PathBuf,
    pins: Option<BTreeMap<String, Entry>>,
    opened: Mutex<BTreeMap<String, Entry>>,
    reads: Mutex<Reads>,
}

impl Cache {
    /// The cache in `dir`, whose readable files are `entries`.
    pub fn new(dir: impl Into<PathBuf>, entries: &[Entry]) -> Self {
        Self {
            dir: dir.into(),
            pins: Some(
                entries
                    .iter()
                    .map(|e| (e.name.clone(), e.clone()))
                    .collect(),
            ),
            opened: Mutex::default(),
            reads: Mutex::default(),
        }
    }

    /// The workspace's cache, whose readable files are the pack build's (`fetch.toml` and the
    /// county lock) and the validation files (`validation.toml`).
    pub fn workspace(root: &Path) -> Result<Self, String> {
        let mut entries = fetch::entries(root)?;
        entries.extend(fetch::validation_entries(root)?);
        Ok(Self::new(fetch::workspace_cache(root)?, &entries))
    }

    /// A cache of hand-made files, for tests: any name opens, unchecked and unrecorded.
    pub fn fixture(dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: dir.into(),
            pins: None,
            opened: Mutex::default(),
            reads: Mutex::default(),
        }
    }

    /// The directory, for the fetch steps that write it; readers use [`Cache::open`].
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The path of the cached file `name`, once it is known to be the pinned file: a pinned
    /// file is checked the first time this process opens it, and a wrong one is an error naming
    /// the file and both digests. The file is recorded as opened. A missing file is recorded and
    /// left for the reader to report.
    pub fn open(&self, name: impl AsRef<str>) -> Result<PathBuf, String> {
        self.open_if(name.as_ref(), false)
            .map(|p| p.expect("a required file has a path"))
    }

    /// As [`Cache::open`] for a file the build may do without: `None`, and nothing recorded,
    /// when it is not in the cache.
    pub fn open_optional(&self, name: impl AsRef<str>) -> Result<Option<PathBuf>, String> {
        self.open_if(name.as_ref(), true)
    }

    /// As [`Cache::open_optional`] for files the build uses only together, such as a pair of
    /// workbooks: their paths when every one is in the cache, else `None` and nothing recorded.
    pub fn open_together(&self, names: &[&str]) -> Result<Option<Vec<PathBuf>>, String> {
        for &name in names {
            let present = match &self.pins {
                None => self.dir.join(name).exists(),
                Some(_) => fetch::checked_file(&self.dir, name)
                    .map_err(|e| format!("{name}: {e}"))?
                    .1
                    .is_some(),
            };
            if !present {
                return Ok(None);
            }
        }
        names
            .iter()
            .map(|n| self.open(n))
            .collect::<Result<_, _>>()
            .map(Some)
    }

    /// Runs `read`, whose result goes into the tables `tables` and no other: a file opened only
    /// inside such calls feeds only their tables, one opened anywhere else feeds every table
    /// (RFC 0568).
    pub fn only_for<T>(&self, tables: &[&str], read: impl FnOnce() -> T) -> T {
        let scope = Some(tables.iter().map(|&t| t.to_owned()).collect());
        let outer = std::mem::replace(&mut self.reads.lock().expect("reads").scope, scope);
        assert!(outer.is_none(), "one table scope at a time");
        let out = read();
        self.reads.lock().expect("reads").scope = None;
        out
    }

    /// The names of the files opened so far that feed `table`.
    pub fn files_of(&self, table: &str) -> BTreeSet<String> {
        self.reads
            .lock()
            .expect("reads")
            .feeds
            .iter()
            .filter(|(_, f)| f.as_ref().is_none_or(|t| t.contains(table)))
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// The sources of the files opened so far that feed `table`.
    pub fn sources_of(&self, table: &str) -> BTreeSet<String> {
        let files = self.files_of(table);
        self.opened()
            .into_iter()
            .filter(|e| files.contains(&e.name))
            .map(|e| e.source)
            .collect()
    }

    fn record(&self, name: &str) {
        let mut reads = self.reads.lock().expect("reads");
        let scope = reads.scope.clone();
        reads
            .feeds
            .entry(name.to_owned())
            .and_modify(|f| match (f.as_mut(), &scope) {
                (Some(f), Some(s)) => f.extend(s.iter().cloned()),
                _ => *f = None,
            })
            .or_insert(scope);
    }

    fn open_if(&self, name: &str, optional: bool) -> Result<Option<PathBuf>, String> {
        let Some(pins) = &self.pins else {
            let path = self.dir.join(name);
            let opens = !optional || path.exists();
            if opens {
                self.record(name);
            }
            return Ok(opens.then_some(path));
        };
        let entry = pins.get(name).ok_or_else(|| {
            format!(
                "{name}: not a fetched file of {}; a reader opens only files the fetch lists",
                self.dir.display()
            )
        })?;
        let (path, present) =
            fetch::checked_file(&self.dir, name).map_err(|e| format!("{name}: {e}"))?;
        if present.is_none() {
            if optional {
                return Ok(None);
            }
        } else if !verified(&path, entry) {
            match fetch::status(entry, &self.dir).map_err(|e| format!("{name}: {e}"))? {
                Status::Verified => mark_verified(&self.dir, entry),
                Status::Wrong { sha256, bytes } => {
                    return Err(format!(
                        "{}: {sha256} ({bytes} bytes), pinned {} ({} bytes); `ceteris setup` \
                         replaces a wrong download",
                        path.display(),
                        entry.sha256.as_deref().unwrap_or_default(),
                        entry.bytes.map_or("?".into(), |b| b.to_string())
                    ));
                }
                Status::Unpinned | Status::Missing | Status::Partial(_) => {}
            }
        }
        self.opened
            .lock()
            .expect("opened set")
            .insert(name.to_owned(), entry.clone());
        self.record(name);
        Ok(Some(path))
    }

    /// The files opened so far, by name.
    pub fn opened(&self) -> Vec<Entry> {
        self.opened
            .lock()
            .expect("opened set")
            .values()
            .cloned()
            .collect()
    }

    /// The sources of the files opened so far.
    pub fn sources_opened(&self) -> BTreeSet<String> {
        self.opened
            .lock()
            .expect("opened set")
            .values()
            .map(|e| e.source.clone())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, body: &[u8]) -> Entry {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("f");
        std::fs::write(&p, body).unwrap();
        let (sha, bytes) = fetch::digest(&p).unwrap();
        Entry {
            source: "src".into(),
            name: name.into(),
            sha256: Some(sha),
            bytes: Some(bytes),
            url: String::new(),
            mirror: None,
            optional: false,
            manual: false,
        }
    }

    #[test]
    fn a_reader_opens_only_listed_files_and_each_is_recorded() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.csv"), b"a").unwrap();
        let cache = Cache::new(dir.path(), &[entry("a.csv", b"a"), entry("b.csv", b"b")]);
        assert_eq!(cache.open("a.csv").unwrap(), dir.path().join("a.csv"));
        assert!(
            cache
                .open("c.csv")
                .unwrap_err()
                .contains("not a fetched file")
        );
        assert_eq!(cache.open_optional("b.csv").unwrap(), None);
        let names: Vec<String> = cache.opened().into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["a.csv"]);
        assert_eq!(cache.sources_opened(), BTreeSet::from(["src".to_owned()]));
        // a pair with one file absent records neither
        assert_eq!(cache.open_together(&["a.csv", "b.csv"]).unwrap(), None);
        assert_eq!(cache.opened().len(), 1);
    }

    /// RFC 0568: a file opened only for named tables feeds those alone, one also opened outside
    /// such a call feeds every table, whichever came first.
    #[test]
    fn a_file_feeds_the_tables_it_is_opened_for() {
        let dir = tempfile::tempdir().unwrap();
        let entries: Vec<Entry> = ["a", "b", "c", "d"]
            .iter()
            .map(|n| {
                std::fs::write(dir.path().join(n), n.as_bytes()).unwrap();
                Entry {
                    source: format!("s-{n}"),
                    ..entry(n, n.as_bytes())
                }
            })
            .collect();
        let cache = Cache::new(dir.path(), &entries);
        cache.open("a").unwrap();
        cache.only_for(&["t"], || {
            cache
                .open("a")
                .and(cache.open("b"))
                .and(cache.open("c"))
                .unwrap()
        });
        cache.only_for(&["u"], || cache.open("c").and(cache.open("d")).unwrap());
        cache.open("d").unwrap();
        let of = |t: &str| cache.sources_of(t).into_iter().collect::<Vec<_>>();
        assert_eq!(of("t"), ["s-a", "s-b", "s-c", "s-d"]);
        assert_eq!(of("u"), ["s-a", "s-c", "s-d"]);
        assert_eq!(of("v"), ["s-a", "s-d"]);
    }

    #[test]
    fn a_wrong_file_is_refused_with_both_digests() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.csv"), b"not a").unwrap();
        let pinned = entry("a.csv", b"a");
        let cache = Cache::new(dir.path(), std::slice::from_ref(&pinned));
        let err = cache.open("a.csv").unwrap_err();
        assert!(err.contains(pinned.sha256.as_deref().unwrap()), "{err}");
        assert!(err.contains("(5 bytes)"), "{err}");
        assert!(cache.opened().is_empty());
    }
}
