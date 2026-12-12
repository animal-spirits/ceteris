//! Content-addressed snapshot store (Section 14.3; ADRs 0002, 0211).
//!
//! A snapshot is a manifest of chunk hashes over the canonical bytes of ADR 0002, cut at
//! fixed offsets and stored as zstd files named by the BLAKE3 hash of their raw bytes. The
//! state hash stays over the canonical bytes, so moving to chunks re-blesses nothing. The
//! store is a cache keyed by engine: another engine's directory is refused, never misread.

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use ceteris_core::snapshot::{Hash, hex, state_hash};

pub const CHUNK_BYTES: usize = 64 * 1024;
const ZSTD_LEVEL: i32 = 1;

#[derive(Debug)]
pub enum StoreError {
    Io(io::Error),
    /// The directory was written by another engine version ("cache from another version").
    OtherEngine {
        found: String,
        wanted: String,
    },
    MissingChunk(String),
    Corrupt(String),
    BadManifest(String),
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "store: {e}"),
            Self::OtherEngine { found, wanted } => {
                write!(
                    f,
                    "store: cache from another version ({found}, this build is {wanted})"
                )
            }
            Self::MissingChunk(h) => write!(f, "store: missing chunk {h}"),
            Self::Corrupt(m) => write!(f, "store: corrupt: {m}"),
            Self::BadManifest(m) => write!(f, "store: bad manifest: {m}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<io::Error> for StoreError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    pub state_hash: Hash,
    pub len: u64,
    pub chunks: Vec<Hash>,
}

impl Manifest {
    pub fn to_text(&self) -> String {
        let mut s = format!("{}\n{}\n", hex(&self.state_hash), self.len);
        for c in &self.chunks {
            s.push_str(&hex(c));
            s.push('\n');
        }
        s
    }

    pub fn from_text(text: &str) -> Result<Self, StoreError> {
        let bad = |m: &str| StoreError::BadManifest(m.to_string());
        let mut lines = text.lines();
        let state_hash = unhex(lines.next().ok_or_else(|| bad("empty"))?)?;
        let len = lines
            .next()
            .and_then(|l| l.parse().ok())
            .ok_or_else(|| bad("length"))?;
        let chunks = lines.map(unhex).collect::<Result<_, _>>()?;
        Ok(Self {
            state_hash,
            len,
            chunks,
        })
    }
}

fn unhex(s: &str) -> Result<Hash, StoreError> {
    let bad = || StoreError::BadManifest(format!("hash `{s}`"));
    if s.len() != 64 {
        return Err(bad());
    }
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(s.get(2 * i..2 * i + 2).ok_or_else(bad)?, 16).map_err(|_| bad())?;
    }
    Ok(out)
}

/// Decompresses one chunk file, refusing one that inflates past `CHUNK_BYTES`, the most raw
/// bytes `put` writes to a chunk.
fn unpack(packed: &[u8], h: &Hash) -> Result<Vec<u8>, StoreError> {
    let mut raw = Vec::new();
    zstd::stream::read::Decoder::new(packed)?
        .take(CHUNK_BYTES as u64 + 1)
        .read_to_end(&mut raw)?;
    if raw.len() > CHUNK_BYTES {
        return Err(StoreError::Corrupt(format!(
            "chunk {} is larger than {CHUNK_BYTES} bytes",
            hex(h)
        )));
    }
    Ok(raw)
}

/// Writes `bytes` to `path` through a temporary file created new beside it, then renames it
/// into place. The temporary name is unique to this process and call, and an entry already
/// there, a link included, is an error rather than written through.
fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    write_via(
        &path.with_extension(format!("{}.{n}.tmp", std::process::id())),
        path,
        bytes,
    )
}

fn write_via(tmp: &Path, path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(tmp)?;
    let written = file.write_all(bytes);
    drop(file);
    match written.and_then(|()| fs::rename(tmp, path)) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = fs::remove_file(tmp);
            Err(e)
        }
    }
}

pub struct ChunkStore {
    dir: PathBuf,
}

impl ChunkStore {
    /// Opens or creates the store for `engine`.
    pub fn open(dir: impl Into<PathBuf>, engine: &str) -> Result<Self, StoreError> {
        let dir = dir.into();
        fs::create_dir_all(dir.join("chunks"))?;
        let stamp = dir.join("ENGINE");
        match fs::read_to_string(&stamp) {
            Ok(found) if found != engine => {
                return Err(StoreError::OtherEngine {
                    found,
                    wanted: engine.to_string(),
                });
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => fs::write(&stamp, engine)?,
            Err(e) => return Err(e.into()),
        }
        Ok(Self { dir })
    }

    fn chunk_path(&self, h: &Hash) -> PathBuf {
        let name = hex(h);
        self.dir.join("chunks").join(&name[..2]).join(name)
    }

    /// Writes each chunk not already present and returns the manifest.
    pub fn put(&self, canonical: &[u8]) -> Result<Manifest, StoreError> {
        let mut chunks = Vec::new();
        for raw in canonical.chunks(CHUNK_BYTES) {
            let h = *blake3::hash(raw).as_bytes();
            let path = self.chunk_path(&h);
            if !path.exists() {
                fs::create_dir_all(path.parent().expect("chunk path has a parent"))?;
                let packed = zstd::encode_all(raw, ZSTD_LEVEL)?;
                write_new(&path, &packed)?;
            }
            chunks.push(h);
        }
        Ok(Manifest {
            state_hash: state_hash(canonical),
            len: canonical.len() as u64,
            chunks,
        })
    }

    /// Rebuilds the canonical bytes and checks them against the manifest's state hash.
    pub fn get(&self, m: &Manifest) -> Result<Vec<u8>, StoreError> {
        // Every chunk but the last holds `CHUNK_BYTES`, so a longer length cannot be rebuilt.
        let most = (m.chunks.len() as u64).saturating_mul(CHUNK_BYTES as u64);
        if m.len > most {
            return Err(StoreError::BadManifest(format!(
                "length {} for {} chunks",
                m.len,
                m.chunks.len()
            )));
        }
        let mut out = Vec::new();
        out.try_reserve_exact(usize::try_from(m.len).unwrap_or(usize::MAX))
            .map_err(|e| StoreError::BadManifest(format!("length {}: {e}", m.len)))?;
        for h in &m.chunks {
            let packed = fs::read(self.chunk_path(h)).map_err(|e| match e.kind() {
                io::ErrorKind::NotFound => StoreError::MissingChunk(hex(h)),
                _ => e.into(),
            })?;
            let raw = unpack(&packed, h)?;
            if blake3::hash(&raw).as_bytes() != h {
                return Err(StoreError::Corrupt(format!("chunk {}", hex(h))));
            }
            out.extend_from_slice(&raw);
        }
        if out.len() as u64 != m.len || state_hash(&out) != m.state_hash {
            return Err(StoreError::Corrupt("state hash mismatch".into()));
        }
        Ok(out)
    }

    /// Copies each chunk of `m` this store lacks from the store in `mirror`, checking its raw
    /// bytes against the chunk hash first, and returns how many it copied. A URL mirror is not
    /// built.
    pub fn pull(&self, mirror: &Path, m: &Manifest) -> Result<usize, StoreError> {
        let mirror = Self::open(mirror, &fs::read_to_string(self.dir.join("ENGINE"))?)?;
        let mut copied = 0;
        for h in &m.chunks {
            let path = self.chunk_path(h);
            if path.exists() {
                continue;
            }
            let packed = fs::read(mirror.chunk_path(h)).map_err(|e| match e.kind() {
                io::ErrorKind::NotFound => StoreError::MissingChunk(hex(h)),
                _ => e.into(),
            })?;
            if blake3::hash(&unpack(&packed, h)?).as_bytes() != h {
                return Err(StoreError::Corrupt(format!("chunk {}", hex(h))));
            }
            fs::create_dir_all(path.parent().expect("chunk path has a parent"))?;
            write_new(&path, &packed)?;
            copied += 1;
        }
        Ok(copied)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Bytes the chunks occupy on disk.
    pub fn disk_bytes(&self) -> u64 {
        fs::read_dir(self.dir.join("chunks"))
            .into_iter()
            .flatten()
            .flatten()
            .flat_map(|d| fs::read_dir(d.path()).into_iter().flatten().flatten())
            .filter_map(|f| f.metadata().ok())
            .map(|m| m.len())
            .sum()
    }

    /// Bytes one chunk occupies on disk; 0 when it is absent.
    pub fn chunk_bytes(&self, h: &Hash) -> u64 {
        fs::metadata(self.chunk_path(h)).map_or(0, |m| m.len())
    }

    /// Deletes chunks and returns the bytes freed. An absent chunk is skipped.
    pub fn remove(&self, chunks: impl IntoIterator<Item = Hash>) -> Result<u64, StoreError> {
        let mut freed = 0;
        for h in chunks {
            let bytes = self.chunk_bytes(&h);
            match fs::remove_file(self.chunk_path(&h)) {
                Ok(()) => freed += bytes,
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(freed)
    }

    /// The hashes of the chunks on disk; a file not named by a hash is not a chunk.
    pub fn hashes(&self) -> BTreeSet<Hash> {
        fs::read_dir(self.dir.join("chunks"))
            .into_iter()
            .flatten()
            .flatten()
            .flat_map(|d| fs::read_dir(d.path()).into_iter().flatten().flatten())
            .filter_map(|f| unhex(f.file_name().to_str()?).ok())
            .collect()
    }

    pub fn chunk_count(&self) -> usize {
        fs::read_dir(self.dir.join("chunks"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|d| fs::read_dir(d.path()).map_or(0, |r| r.flatten().count()))
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ceteris_core::rng::Seed;
    use ceteris_core::snapshot::{canonical, decode_canonical};
    use ceteris_core::toy::Toy;

    const ENGINE: &str = "test+1";

    fn store(dir: &tempfile::TempDir) -> ChunkStore {
        ChunkStore::open(dir.path().join("cache"), ENGINE).unwrap()
    }

    fn big_toy() -> Toy {
        Toy::new(6000)
    }

    #[test]
    fn chunk_store_restore_equals_canonical() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        let bytes = canonical(0, &big_toy());
        assert!(bytes.len() > 3 * CHUNK_BYTES);
        let m = s.put(&bytes).unwrap();
        assert_eq!(m.state_hash, state_hash(&bytes));
        assert_eq!(s.get(&m).unwrap(), bytes);
        let m2 = Manifest::from_text(&m.to_text()).unwrap();
        assert_eq!(m, m2);
        let (tick, _toy): (u32, Toy) = decode_canonical(&s.get(&m2).unwrap()).unwrap();
        assert_eq!(tick, 0);
    }

    #[test]
    fn pull_fills_a_store_from_a_mirror_and_refuses_damage() {
        let dir = tempfile::tempdir().unwrap();
        let mirror = ChunkStore::open(dir.path().join("mirror"), ENGINE).unwrap();
        let bytes = canonical(0, &big_toy());
        let m = mirror.put(&bytes).unwrap();
        let local = store(&dir);
        assert_eq!(local.pull(mirror.dir(), &m).unwrap(), mirror.chunk_count());
        assert_eq!(local.get(&m).unwrap(), bytes);
        assert_eq!(local.pull(mirror.dir(), &m).unwrap(), 0);

        let other = ChunkStore::open(dir.path().join("other"), ENGINE).unwrap();
        let bad = mirror.chunk_path(&m.chunks[0]);
        let swapped = zstd::encode_all(&b"damaged"[..], ZSTD_LEVEL).unwrap();
        fs::write(&bad, swapped).unwrap();
        assert!(matches!(
            other.pull(mirror.dir(), &m),
            Err(StoreError::Corrupt(_))
        ));
    }

    #[test]
    fn a_chunk_that_inflates_past_the_chunk_size_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let mirror = ChunkStore::open(dir.path().join("mirror"), ENGINE).unwrap();
        let raw = vec![7u8; 4 * CHUNK_BYTES];
        let h = *blake3::hash(&raw).as_bytes();
        let path = mirror.chunk_path(&h);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, zstd::encode_all(raw.as_slice(), ZSTD_LEVEL).unwrap()).unwrap();
        let m = Manifest {
            state_hash: state_hash(&raw),
            len: raw.len() as u64,
            chunks: vec![h],
        };
        let local = store(&dir);
        assert!(matches!(
            local.pull(mirror.dir(), &m),
            Err(StoreError::Corrupt(_))
        ));
        let m = Manifest {
            len: CHUNK_BYTES as u64,
            ..m
        };
        assert!(matches!(mirror.get(&m), Err(StoreError::Corrupt(_))));
    }

    #[test]
    fn a_manifest_longer_than_its_chunks_is_refused_before_reading() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        let m = s.put(&canonical(0, &big_toy())).unwrap();
        for len in [m.chunks.len() as u64 * CHUNK_BYTES as u64 + 1, u64::MAX] {
            let bad = Manifest { len, ..m.clone() };
            assert!(matches!(s.get(&bad), Err(StoreError::BadManifest(_))));
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_at_the_temporary_name_is_not_written_through() {
        let dir = tempfile::tempdir().unwrap();
        let victim = dir.path().join("victim");
        fs::write(&victim, b"keep").unwrap();
        let tmp = dir.path().join("chunk.tmp");
        std::os::unix::fs::symlink(&victim, &tmp).unwrap();
        let path = dir.path().join("chunk");
        assert!(write_via(&tmp, &path, b"new").is_err());
        assert_eq!(fs::read(&victim).unwrap(), b"keep");
        assert!(!path.exists());
        let s = store(&dir);
        let m = s.put(b"chunk bytes").unwrap();
        assert_eq!(s.get(&m).unwrap(), b"chunk bytes");
    }

    #[test]
    fn unchanged_tables_share_chunks_across_branches() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        let parent = big_toy();
        let mut child = big_toy();
        child.price[0] *= 1.25;
        let mp = s.put(&canonical(0, &parent)).unwrap();
        let before = s.chunk_count();
        let mc = s.put(&canonical(0, &child)).unwrap();
        assert_ne!(mp.state_hash, mc.state_hash);
        let added = s.chunk_count() - before;
        assert!(
            added >= 1 && added * 4 <= mc.chunks.len(),
            "added {added} of {}",
            mc.chunks.len()
        );
    }

    #[test]
    fn cache_from_another_engine_is_decode_error() {
        let dir = tempfile::tempdir().unwrap();
        store(&dir);
        let err = ChunkStore::open(dir.path().join("cache"), "test+2")
            .err()
            .unwrap();
        assert!(matches!(err, StoreError::OtherEngine { .. }));
        assert!(err.to_string().contains("cache from another version"));
    }

    #[test]
    fn deleting_the_cache_and_replaying_reproduces_hashes() {
        let dir = tempfile::tempdir().unwrap();
        let run = |s: &ChunkStore| {
            let mut sim = Toy::sim(40, Seed(7));
            let mut out = Vec::new();
            for _ in 0..24 {
                sim.step().unwrap();
                let m = s.put(&canonical(sim.tick(), sim.world())).unwrap();
                out.push((m.state_hash, s.get(&m).unwrap().len()));
            }
            out
        };
        let first = run(&store(&dir));
        fs::remove_dir_all(dir.path().join("cache")).unwrap();
        assert_eq!(run(&store(&dir)), first);
    }

    #[test]
    fn missing_or_corrupt_chunk_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let s = store(&dir);
        let m = s.put(&canonical(0, &big_toy())).unwrap();
        let path = s.chunk_path(&m.chunks[0]);
        fs::write(&path, zstd::encode_all(&b"tampered"[..], 1).unwrap()).unwrap();
        assert!(matches!(s.get(&m), Err(StoreError::Corrupt(_))));
        fs::remove_file(&path).unwrap();
        assert!(matches!(s.get(&m), Err(StoreError::MissingChunk(_))));
    }
}
