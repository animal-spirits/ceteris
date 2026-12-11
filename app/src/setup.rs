//! The first-run setup screen's model (ADR 0215, RFC 0333): a disk check, one row per source,
//! resumable downloads, manual files accepted by hash, and the schema-change rebuild notice.
//! Pure state; the fetch and build back end (#228) feeds `Source::state` and `Setup::free`.

use std::fmt::Write as _;
use std::io::{self, Read, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use sha2::{Digest, Sha256};

use crate::formats::size;
use crate::strings::tr;

/// What the cache holds for a source; mirrors `ceteris_pack::fetch::Status`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    Missing,
    /// An interrupted download keeps these bytes; the next fetch resumes from them.
    Partial(u64),
    Verified,
    /// The cached file does not match its pin; it is fetched again.
    Wrong,
}

/// A manual download: the provider's page and the exact file expected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manual {
    pub page: String,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub name: String,
    pub licence: String,
    pub bytes: u64,
    /// A source outside the prebuilt pack (RFC 0333): the fuller pack's upgrade.
    pub optional: bool,
    pub manual: Option<Manual>,
    pub state: State,
}

impl Source {
    /// Bytes still to download.
    pub fn remaining(&self) -> u64 {
        match self.state {
            State::Verified => 0,
            State::Partial(done) => self.bytes.saturating_sub(done),
            State::Missing | State::Wrong => self.bytes,
        }
    }

    /// One short line for the row.
    pub fn status(&self) -> String {
        match (&self.state, &self.manual) {
            (State::Verified, _) => tr("setup-ready", &[]),
            (State::Partial(done), _) => tr("setup-resumes", &[("size", &size(*done))]),
            (State::Wrong, Some(_)) => tr("setup-wrong-manual", &[]),
            (State::Wrong, None) => tr("setup-wrong", &[]),
            (State::Missing, Some(_)) => tr("setup-status-manual", &[]),
            (State::Missing, None) => tr("setup-waiting", &[]),
        }
    }
}

/// The pack format the app reads against the one on disk (`ceteris_geo::pack::PACK_FORMAT`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schema {
    pub needed: String,
    /// None when no pack is on disk.
    pub found: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Setup {
    pub sources: Vec<Source>,
    /// Free bytes where the cache and pack live.
    pub free: u64,
    /// Space the pack build needs on top of the downloads.
    pub build_bytes: u64,
    pub schema: Schema,
    /// Seconds a rebuild from cached sources is expected to take.
    pub rebuild_secs: u64,
}

impl Setup {
    /// Bytes the setup still has to write: downloads left plus the build.
    pub fn needed(&self) -> u64 {
        let downloads: u64 = self
            .sources
            .iter()
            .filter(|s| !s.optional)
            .map(Source::remaining)
            .sum();
        downloads + self.build_bytes
    }

    pub fn disk_ok(&self) -> bool {
        self.free >= self.needed()
    }

    pub fn disk_line(&self) -> String {
        let (need, free) = (size(self.needed()), size(self.free));
        let id = if self.disk_ok() {
            "setup-disk"
        } else {
            "setup-disk-short"
        };
        tr(id, &[("need", &need), ("free", &free)])
    }

    /// A pack of another format rebuilds from the cached sources, without downloading again. A
    /// first run, with no pack on disk, has nothing to rebuild.
    pub fn rebuild_notice(&self) -> Option<String> {
        let found = self.schema.found.as_ref()?;
        (*found != self.schema.needed).then(|| {
            let mins = self.rebuild_secs.div_ceil(60);
            tr("setup-rebuild", &[("minutes", &mins.to_string())])
        })
    }

    /// The build may start when the disk fits and every required source is verified.
    pub fn can_build(&self) -> bool {
        self.disk_ok()
            && self
                .sources
                .iter()
                .filter(|s| !s.optional)
                .all(|s| s.state == State::Verified)
    }

    /// The most bytes a file picked by hand can have: the largest manual source still to fetch.
    pub fn manual_limit(&self) -> u64 {
        self.sources
            .iter()
            .filter(|s| s.manual.is_some() && s.state != State::Verified)
            .map(|s| s.bytes)
            .max()
            .unwrap_or(0)
    }

    /// Accepts a file the person downloaded by hand: it must match a manual source's pin. A wrong
    /// file is refused with the names and sizes still expected; the file is not touched.
    pub fn accept(&mut self, digest: &str, bytes: u64) -> Result<String, String> {
        let hit = self.sources.iter_mut().find(|s| {
            s.state != State::Verified
                && s.bytes == bytes
                && s.manual.as_ref().is_some_and(|m| m.sha256 == digest)
        });
        if let Some(source) = hit {
            source.state = State::Verified;
            return Ok(source.name.clone());
        }
        let mut expected = String::new();
        for s in self
            .sources
            .iter()
            .filter(|s| s.manual.is_some() && s.state != State::Verified)
        {
            let _ = write!(expected, "\n{} ({})", s.name, size(s.bytes));
        }
        Err(tr(
            "setup-unexpected",
            &[("got", &size(bytes)), ("expected", &expected)],
        ))
    }
}

impl Setup {
    /// The cache state of every pack source under `root` (the repository), with the disk free where
    /// the cache lives. `found` is the format of the pack on disk, if there is one.
    pub fn load(root: &Path, found: Option<String>) -> Result<Self, String> {
        use ceteris_pack::fetch::{self, Status};
        let cache = fetch::workspace_cache(root)?;
        let rows = ceteris_pack::setup::plan(root, &cache)?;
        std::fs::create_dir_all(&cache).map_err(|e| format!("{}: {e}", cache.display()))?;
        let sources = rows
            .into_iter()
            .map(|r| {
                let e = r.entry;
                let manual = match (&e.sha256, e.manual) {
                    (Some(sha256), true) => Some(Manual {
                        page: e.url.clone(),
                        sha256: sha256.clone(),
                    }),
                    _ => None,
                };
                Source {
                    name: e.name,
                    licence: r.licence,
                    bytes: e.bytes.unwrap_or(0),
                    optional: e.optional,
                    manual,
                    state: match r.status {
                        Status::Verified | Status::Unpinned => State::Verified,
                        Status::Wrong { .. } => State::Wrong,
                        Status::Partial(n) => State::Partial(n),
                        Status::Missing => State::Missing,
                    },
                }
            })
            .collect();
        Ok(Self {
            sources,
            free: ceteris_pack::setup::free_bytes(&cache)?,
            build_bytes: ceteris_pack::setup::BUILD_BYTES,
            schema: Schema {
                needed: ceteris_geo::pack::PACK_FORMAT.into(),
                found,
            },
            rebuild_secs: 540,
        })
    }
}

/// Copies the file the person picked into a new private file in `cache`, hashing the bytes on
/// the way, and returns that copy, its SHA-256 (lower-case hex) and its length. What is checked
/// and what is then placed in the cache are the same bytes, read once. Only a regular file is
/// read, and no more than `limit` bytes; past that, or on any error, the copy is removed.
pub fn import_copy(
    source: &Path,
    cache: &Path,
    limit: u64,
) -> Result<(PathBuf, String, u64), String> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let shown = source.display().to_string();
    let io_err = |e: io::Error| format!("{shown}: {e}");
    let mut file = std::fs::File::open(source).map_err(io_err)?;
    if !file.metadata().map_err(io_err)?.is_file() {
        return Err(tr("setup-not-a-file", &[("file", &shown)]));
    }
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let copy = cache.join(format!(".manual-{}-{n}.part", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options
        .open(&copy)
        .map_err(|e| format!("{}: {e}", copy.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut bytes = 0u64;
    let copied = loop {
        let got = match file.read(&mut buf) {
            Ok(0) => break Ok(()),
            Ok(got) => got,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => break Err(io_err(e)),
        };
        bytes += got as u64;
        if bytes > limit {
            break Err(tr("setup-too-large", &[("file", &shown)]));
        }
        hasher.update(&buf[..got]);
        if let Err(e) = out.write_all(&buf[..got]) {
            break Err(format!("{}: {e}", copy.display()));
        }
    };
    drop(out);
    if let Err(e) = copied {
        let _ = std::fs::remove_file(&copy);
        return Err(e);
    }
    let hex = hasher.finalize().iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    });
    Ok((copy, hex, bytes))
}

/// The SHA-256 (lower-case hex) and length of a file.
pub fn digest(path: &Path) -> io::Result<(String, u64)> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let bytes = io::copy(&mut file, &mut hasher)?;
    let hex = hasher.finalize().iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    });
    Ok((hex, bytes))
}

/// A clean first run shaped like the real one (RFC 0333): the prebuilt pack's sources, one manual
/// download, one upgrade source. The back end replaces it (#228).
pub fn fixture() -> Setup {
    let source =
        |name: &str, licence: &str, bytes, optional, manual: Option<Manual>, state| Source {
            name: name.into(),
            licence: licence.into(),
            bytes,
            optional,
            manual,
            state,
        };
    Setup {
        sources: vec![
            source(
                "ne_10m_admin_0_countries.zip",
                "public domain",
                4_930_492,
                false,
                None,
                State::Verified,
            ),
            source(
                "ne_10m_railroads.zip",
                "public domain",
                15_116_579,
                false,
                None,
                State::Partial(6_000_000),
            ),
            source(
                "ne_10m_ports.zip",
                "public domain",
                2_000_000,
                false,
                None,
                State::Missing,
            ),
            source(
                "kummu_gdp.nc",
                "CC BY 4.0",
                480_000_000,
                true,
                Some(Manual {
                    page: "https://doi.org/10.5061/dryad.dk1j0".into(),
                    sha256: "0".repeat(64),
                }),
                State::Missing,
            ),
        ],
        free: 50_000_000_000,
        build_bytes: 3_000_000_000,
        schema: Schema {
            needed: "3".into(),
            found: Some("2".into()),
        },
        rebuild_secs: 540,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_reads_the_repository_sources_and_the_cache() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let s = Setup::load(&root, None).unwrap();
        assert!(!s.sources.is_empty());
        assert!(s.sources.iter().any(|r| !r.licence.is_empty()));
        assert!(s.free > 0);
        assert_eq!(s.schema.needed, ceteris_geo::pack::PACK_FORMAT);
        assert_eq!(s.rebuild_notice(), None);
    }

    #[test]
    fn disk_check_counts_remaining_required_bytes_and_the_build() {
        let mut s = fixture();
        assert_eq!(
            s.needed(),
            (15_116_579 - 6_000_000) + 2_000_000 + 3_000_000_000
        );
        assert!(s.disk_ok());
        s.free = s.needed() - 1;
        assert!(!s.disk_ok());
        assert!(s.disk_line().contains("only"));
    }

    #[test]
    fn build_waits_for_every_required_source() {
        let mut s = fixture();
        assert!(!s.can_build());
        for src in &mut s.sources {
            src.state = State::Verified;
        }
        assert!(s.can_build());
        s.free = 0;
        assert!(!s.can_build());
    }

    #[test]
    fn schema_mismatch_announces_a_rebuild_with_its_duration() {
        let mut s = fixture();
        assert!(s.rebuild_notice().unwrap().contains("about 9 min"));
        s.schema.found = Some(s.schema.needed.clone());
        assert_eq!(s.rebuild_notice(), None);
        // A pack older than the format field reads as "".
        s.schema.found = Some(String::new());
        assert!(s.rebuild_notice().is_some());
        // A first run has no pack to rebuild.
        s.schema.found = None;
        assert_eq!(s.rebuild_notice(), None);
    }

    #[test]
    fn manual_file_is_accepted_by_hash_and_size() {
        let mut s = fixture();
        s.sources[3].manual.as_mut().unwrap().sha256 = "ab".repeat(32);
        assert_eq!(
            s.accept(&"ab".repeat(32), 480_000_000),
            Ok("kummu_gdp.nc".into())
        );
        assert_eq!(s.sources[3].state, State::Verified);
    }

    #[test]
    fn wrong_manual_file_is_refused_with_the_expected_name_and_size() {
        let mut s = fixture();
        let err = s.accept(&"cd".repeat(32), 12).unwrap_err();
        assert!(err.contains("kummu_gdp.nc (480.0 MB)"), "{err}");
        assert_eq!(s.sources[3].state, State::Missing);
    }

    #[test]
    fn interrupted_download_resumes_from_the_kept_bytes() {
        let s = &fixture().sources[1];
        assert_eq!(s.remaining(), 15_116_579 - 6_000_000);
        assert_eq!(s.status(), "resumes at 6.0 MB");
    }

    #[test]
    fn an_import_copies_and_hashes_the_bytes_once_within_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f");
        std::fs::write(&path, b"abc").unwrap();
        let cache = dir.path().join("cache");
        std::fs::create_dir(&cache).unwrap();
        let (copy, hex, bytes) = import_copy(&path, &cache, 3).unwrap();
        assert_eq!((hex, bytes), digest(&path).unwrap());
        assert_eq!(std::fs::read(&copy).unwrap(), b"abc");
        // Past the limit, and anything but a regular file, is refused and leaves no copy.
        assert!(import_copy(&path, &cache, 2).is_err());
        assert!(import_copy(dir.path(), &cache, 3).is_err());
        assert_eq!(std::fs::read_dir(&cache).unwrap().count(), 1);
    }

    #[test]
    fn digest_matches_a_known_vector() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("f");
        std::fs::write(&path, b"abc").unwrap();
        assert_eq!(
            digest(&path).unwrap(),
            (
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into(),
                3
            )
        );
    }
}
