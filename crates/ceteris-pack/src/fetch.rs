//! Downloads the pack's source files into the cache and verifies their checksums (Section 16.1).
//!
//! `fetch.toml` lists the files the pack build reads, the county lock adds one geoBoundaries file
//! per country, and `validation.toml` lists files only tests read. An entry with `manual = true`
//! is saved into the cache by hand (its host rejects scripted downloads) and is only verified. An
//! entry with `optional = true` is skipped unless it is in the cache.

use std::fmt;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use sha2::{Digest, Sha256};
use toml::{Table, Value};

use crate::sources::{CONFIG_DIR, read_table, workspace_root};

/// The cache directory, relative to the workspace root.
pub const CACHE_DIR: &str = "data/cache";

const USER_AGENT: &str = "ceteris-packs";
const CHUNK: usize = 1 << 20;
/// Longest wait for a connection (ADR 0864).
const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);
/// Longest wait for the response or for each read of its body; a transfer has no total limit,
/// so a large file takes as long as it takes (ADR 0864).
const READ_TIMEOUT: Duration = Duration::from_secs(120);
/// The waits before the second and third attempts at a URL (ADR 0864).
const RETRY_WAITS: [Duration; 2] = [Duration::from_secs(5), Duration::from_secs(30)];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub source: String,
    pub name: String,
    pub sha256: Option<String>,
    pub bytes: Option<u64>,
    pub url: String,
    /// The release archive's copy, tried when the upstream URL fails or serves the wrong bytes
    /// (ADR 0215).
    pub mirror: Option<String>,
    pub optional: bool,
    pub manual: bool,
}

#[derive(Debug)]
pub enum FetchError {
    /// A manual entry is absent from the cache.
    Manual {
        name: String,
        url: String,
        cache: PathBuf,
        bytes: Option<u64>,
    },
    /// The downloaded file does not match the pinned digest or size; it was discarded.
    Mismatch {
        name: String,
        sha256: String,
        bytes: u64,
    },
    Other(String),
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Manual {
                name,
                url,
                cache,
                bytes,
            } => {
                write!(
                    f,
                    "{name}: the host rejects scripted downloads; save {url} into {} as {name}",
                    cache.display()
                )?;
                match bytes {
                    Some(n) => write!(f, " ({n} bytes) in a browser"),
                    None => f.write_str(" in a browser"),
                }
            }
            Self::Mismatch {
                name,
                sha256,
                bytes,
            } => write!(f, "{name}: checksum mismatch, got {sha256} ({bytes} bytes)"),
            Self::Other(message) => f.write_str(message),
        }
    }
}

fn io(path: &Path, e: std::io::Error) -> FetchError {
    FetchError::Other(format!("{}: {e}", path.display()))
}

pub fn path_of(name: &str) -> PathBuf {
    workspace_root().join(CACHE_DIR).join(name)
}

fn validate_name(name: &str) -> std::io::Result<()> {
    if name.contains(['\\', ':', '\0'])
        || name
            .split('/')
            .any(|segment| matches!(segment, "" | "." | ".."))
    {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("invalid cache name {name:?}: expected a relative file path"),
        ));
    }
    Ok(())
}

fn metadata(path: &Path, directory: bool) -> std::io::Result<Option<fs::Metadata>> {
    // Unlike metadata(), this sees dangling links and does not follow the last component.
    match fs::symlink_metadata(path) {
        Ok(m) if (directory && m.is_dir()) || (!directory && m.is_file()) => Ok(Some(m)),
        Ok(_) => Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!(
                "{}: expected {} without links",
                path.display(),
                if directory {
                    "a directory"
                } else {
                    "a regular file"
                }
            ),
        )),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

// Walk a validated name in order, refusing linked ancestors before inspecting their children.
// These checks assume the caller controls the base and no other writer swaps components
// between the check and use.
fn checked_path(
    base: &Path,
    name: &str,
    directory: bool,
) -> std::io::Result<(PathBuf, Option<fs::Metadata>)> {
    let mut path = base.to_owned();
    let mut segments = name.split('/').peekable();
    while let Some(segment) = segments.next() {
        path.push(segment);
        if segments.peek().is_none() {
            let found = metadata(&path, directory)?;
            return Ok((path, found));
        }
        metadata(&path, true)?;
    }
    unreachable!("validated names contain a file name")
}

/// The workspace cache path, rejecting links in `data/cache` below the workspace root.
/// The cache need not exist yet.
pub fn workspace_cache(root: &Path) -> Result<PathBuf, String> {
    checked_path(root, CACHE_DIR, true)
        .map(|(path, _)| path)
        .map_err(|e| e.to_string())
}

pub(crate) fn checked_file(
    base: &Path,
    name: &str,
) -> std::io::Result<(PathBuf, Option<fs::Metadata>)> {
    validate_name(name)?;
    metadata(base, true)?;
    checked_path(base, name, false)
}

pub(crate) fn remove_cached(entry: &Entry, cache: &Path) -> std::io::Result<()> {
    let (path, _) = checked_file(cache, &entry.name)?;
    fs::remove_file(path)
}

fn entry_of(file: &Table) -> Entry {
    let text = |key: &str| file.get(key).and_then(Value::as_str);
    let flag = |key: &str| file.get(key).and_then(Value::as_bool).unwrap_or(false);
    Entry {
        source: text("source").unwrap_or_default().to_owned(),
        name: text("name").unwrap_or_default().to_owned(),
        sha256: text("sha256").map(str::to_owned),
        bytes: file
            .get("bytes")
            .and_then(Value::as_integer)
            .and_then(|b| u64::try_from(b).ok()),
        url: text("url").unwrap_or_default().to_owned(),
        mirror: text("mirror").map(str::to_owned),
        optional: flag("optional"),
        manual: flag("manual"),
    }
}

fn files(table: &Table) -> Vec<Table> {
    table
        .get("file")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|f| f.as_table().cloned())
        .collect()
}

/// Entries must name a source in `sources.toml`; the error lists the unknown ones as a Python list.
fn known(root: &Path, entries: Vec<Entry>, file: &str) -> Result<Vec<Entry>, String> {
    let manifest = read_table(&root.join(CONFIG_DIR).join("sources.toml"))?;
    let ids: Vec<&str> = manifest
        .get("source")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|s| s.get("id").and_then(Value::as_str))
        .collect();
    let unknown: Vec<String> = entries
        .iter()
        .filter(|e| !ids.contains(&e.source.as_str()))
        .map(|e| format!("'{}'", e.name))
        .collect();
    if unknown.is_empty() {
        for entry in &entries {
            validate_name(&entry.name).map_err(|e| format!("{file}: {e}"))?;
        }
        Ok(entries)
    } else {
        Err(format!(
            "{file} names sources missing from sources.toml: [{}]",
            unknown.join(", ")
        ))
    }
}

/// Files the pack build reads: `fetch.toml` then the county lock.
pub fn entries(root: &Path) -> Result<Vec<Entry>, String> {
    let config = root.join(CONFIG_DIR);
    let mut found: Vec<Entry> = files(&read_table(&config.join("fetch.toml"))?)
        .iter()
        .map(entry_of)
        .collect();
    let lock = config.join("counties.lock.toml");
    if lock.exists() {
        let table = read_table(&lock)?;
        let countries = table.get("country").and_then(Value::as_array);
        for country in countries.into_iter().flatten().filter_map(Value::as_table) {
            let text = |key: &str| country.get(key).and_then(Value::as_str).unwrap_or_default();
            let mut entry = entry_of(country);
            entry.source = "geoboundaries".into();
            entry.name = crate::geo::counties::cache_name(text("iso"), text("level"))?;
            found.push(entry);
        }
    }
    known(root, found, "fetch.toml")
}

/// Files only tests and diagnostics read (ADR 0050); never fetched by a pack build.
pub fn validation_entries(root: &Path) -> Result<Vec<Entry>, String> {
    let table = read_table(&root.join(CONFIG_DIR).join("validation.toml"))?;
    known(
        root,
        files(&table).iter().map(entry_of).collect(),
        "validation.toml",
    )
}

/// The digest and size of a file.
pub fn digest(path: &Path) -> std::io::Result<(String, u64)> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0; CHUNK];
    let mut size = 0;
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            return Ok((format!("{:x}", hasher.finalize()), size));
        }
        hasher.update(&buffer[..n]);
        size += n as u64;
    }
}

/// Why an attempt at a URL failed: worth another attempt (a timeout, a dropped connection, a
/// server error) or not (any other status, a local file error).
enum Failure {
    Transient(FetchError),
    Final(FetchError),
}

/// Appends the response for `url` to `part`, resuming from its current size when the server
/// honours a range request; nothing is created for an error status. A transient failure is
/// tried again after each of `RETRY_WAITS`, resuming from what the earlier attempt kept.
fn download(url: &str, part: &Path) -> Result<(), FetchError> {
    let mut waits = RETRY_WAITS.iter();
    loop {
        match attempt(url, part) {
            Ok(()) => return Ok(()),
            Err(Failure::Final(e)) => return Err(e),
            Err(Failure::Transient(e)) => match waits.next() {
                Some(wait) => {
                    eprintln!("{e}; trying again in {} s", wait.as_secs());
                    std::thread::sleep(*wait);
                }
                None => return Err(e),
            },
        }
    }
}

fn attempt(url: &str, part: &Path) -> Result<(), Failure> {
    let net = |e: reqwest::Error| {
        let transient = e.is_timeout()
            || e.is_connect()
            || e.is_body()
            || e.is_request()
            || e.status().is_some_and(|s| s.is_server_error());
        let e = FetchError::Other(format!("{url}: {e}"));
        if transient {
            Failure::Transient(e)
        } else {
            Failure::Final(e)
        }
    };
    let local = |e: std::io::Error| Failure::Final(io(part, e));
    let client = reqwest::blocking::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(READ_TIMEOUT)
        .build()
        .map_err(|e| Failure::Final(FetchError::Other(e.to_string())))?;
    let have = fs::metadata(part).map_or(0, |m| m.len());
    let mut request = client.get(url);
    if have > 0 {
        request = request.header("Range", format!("bytes={have}-"));
    }
    let response = request.send().map_err(net)?;
    if have > 0 && response.status() == reqwest::StatusCode::RANGE_NOT_SATISFIABLE {
        // The partial file is already as long as the resource or longer: start again.
        fs::remove_file(part).map_err(local)?;
        return attempt(url, part);
    }
    let mut response = response.error_for_status().map_err(net)?;
    let resumed = have > 0 && response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    let mut out = if resumed {
        fs::OpenOptions::new().append(true).open(part)
    } else {
        File::create(part)
    }
    .map_err(local)?;
    let mut buffer = vec![0; CHUNK];
    loop {
        // A body read that fails or times out keeps what was written for the next attempt.
        let n = response
            .read(&mut buffer)
            .map_err(|e| Failure::Transient(FetchError::Other(format!("{url}: {e}"))))?;
        if n == 0 {
            return out.flush().map_err(local);
        }
        out.write_all(&buffer[..n]).map_err(local)?;
    }
}

/// Downloads from `url` into `part` and renames it to `path` once it matches the pin. A failed
/// transfer keeps the partial file for the next run; a wrong file is discarded.
fn download_checked(entry: &Entry, url: &str, part: &Path, path: &Path) -> Result<(), FetchError> {
    eprintln!("fetching {url}");
    download(url, part)?;
    let (sha256, bytes) = digest(part).map_err(|e| io(part, e))?;
    if let Some(pinned) = &entry.sha256
        && (pinned != &sha256 || entry.bytes != Some(bytes))
    {
        let _ = fs::remove_file(part);
        return Err(FetchError::Mismatch {
            name: entry.name.clone(),
            sha256,
            bytes,
        });
    }
    fs::rename(part, path).map_err(|e| io(path, e))
}

/// Ensures the entry is in `cache` and returns its path. A file already there is returned
/// unverified; a download is checked against the pinned digest and size before it is renamed
/// into place. The upstream URL is tried first, then the mirror. Nothing is downloaded for an
/// optional or manual entry.
pub fn fetch(entry: &Entry, cache: &Path) -> Result<PathBuf, FetchError> {
    let (path, present) = checked_file(cache, &entry.name).map_err(|e| io(cache, e))?;
    if present.is_some() || entry.optional {
        return Ok(path);
    }
    if entry.manual {
        return Err(FetchError::Manual {
            name: entry.name.clone(),
            url: entry.url.clone(),
            cache: cache.to_owned(),
            bytes: entry.bytes,
        });
    }
    let part = part_of(&path);
    metadata(&part, false).map_err(|e| io(&part, e))?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
    }
    let upstream = download_checked(entry, &entry.url, &part, &path);
    let Some(mirror) = entry.mirror.as_deref() else {
        return upstream.map(|()| path);
    };
    let Err(first) = upstream else {
        return Ok(path);
    };
    // A partial upstream file is not a prefix of the mirror's copy by assumption.
    let _ = fs::remove_file(&part);
    download_checked(entry, mirror, &part, &path)
        .map(|()| path)
        .map_err(|second| FetchError::Other(format!("{first}; mirror: {second}")))
}

fn part_of(path: &Path) -> PathBuf {
    let mut part = path.to_owned().into_os_string();
    part.push(".part");
    PathBuf::from(part)
}

/// What the cache holds for an entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    /// The file is there and matches its pin.
    Verified,
    /// The file is there and the entry has no pin to check it against.
    Unpinned,
    /// The file is there and does not match its pin.
    Wrong {
        sha256: String,
        bytes: u64,
    },
    /// A download was interrupted; this many bytes are kept.
    Partial(u64),
    Missing,
}

/// Checks the cached file for `entry` against its pin.
pub fn status(entry: &Entry, cache: &Path) -> std::io::Result<Status> {
    let (path, present) = checked_file(cache, &entry.name)?;
    let partial = metadata(&part_of(&path), false)?;
    if present.is_none() {
        return Ok(partial.map_or(Status::Missing, |m| Status::Partial(m.len())));
    }
    let Some(pinned) = &entry.sha256 else {
        return Ok(Status::Unpinned);
    };
    let (sha256, bytes) = digest(&path)?;
    Ok(if pinned == &sha256 && entry.bytes == Some(bytes) {
        Status::Verified
    } else {
        Status::Wrong { sha256, bytes }
    })
}

/// Checks every file of `entries` that is in `cache` against its pin, before a build reads it:
/// the manifest records the pins, so a file without one or with other bytes would build a pack
/// that names a source it did not read. A file not in the cache fails at the step that reads
/// it. The error names every unpinned or wrong file.
pub fn verify_cached(entries: &[Entry], cache: &Path) -> Result<(), String> {
    let mut bad = Vec::new();
    for entry in entries {
        match status(entry, cache).map_err(|e| format!("{}: {e}", entry.name))? {
            Status::Verified => crate::cache::mark_verified(cache, entry),
            Status::Missing | Status::Partial(_) => {}
            Status::Unpinned => bad.push(format!("{}: no pinned sha256", entry.name)),
            Status::Wrong { sha256, bytes } => bad.push(format!(
                "{}: {sha256} ({bytes} bytes), pinned {} ({} bytes)",
                entry.name,
                entry.sha256.as_deref().unwrap_or_default(),
                entry.bytes.map_or("?".into(), |b| b.to_string())
            )),
        }
    }
    if bad.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{} cached source file(s) do not match their pins in {}; `ceteris setup` replaces a \
         wrong download:\n{}",
        bad.len(),
        cache.display(),
        bad.join("\n")
    ))
}

/// Copies a file the user downloaded by hand into the cache when it matches the pin. A wrong
/// file is refused with the name and size the entry expects; `source` is left untouched.
pub fn accept(entry: &Entry, source: &Path, cache: &Path) -> Result<PathBuf, String> {
    validate_name(&entry.name).map_err(|e| e.to_string())?;
    let pin = entry.sha256.as_deref().zip(entry.bytes);
    install(&entry.name, source, cache, pin).map_err(|got| {
        let expected = entry
            .bytes
            .map_or("unknown size".to_owned(), |n| format!("{n} bytes"));
        match got {
            Refused::Io(e) => e,
            Refused::Wrong { bytes } => format!(
                "{}: not the expected file (got {bytes} bytes); expected {} ({expected})",
                source.display(),
                entry.name
            ),
        }
    })
}

/// Copies a manual file into the cache as `name` when the copy has digest `sha256` and size
/// `bytes` (the digest the caller matched it by): the bytes checked are the bytes installed.
pub fn copy_into_cache(
    name: &str,
    source: &Path,
    cache: &Path,
    sha256: &str,
    bytes: u64,
) -> Result<PathBuf, String> {
    install(name, source, cache, Some((sha256, bytes))).map_err(|got| match got {
        Refused::Io(e) => e,
        Refused::Wrong { bytes: got } => format!(
            "{}: changed while it was imported (now {got} bytes); import it again",
            source.display()
        ),
    })
}

enum Refused {
    Io(String),
    Wrong { bytes: u64 },
}

/// Copies `source` beside the cache entry `name`, checks the copy against `pin` and only then
/// renames it into place; a copy that does not match is removed.
fn install(
    name: &str,
    source: &Path,
    cache: &Path,
    pin: Option<(&str, u64)>,
) -> Result<PathBuf, Refused> {
    let io = |p: &Path, e: std::io::Error| Refused::Io(format!("{}: {e}", p.display()));
    let (path, _) = checked_file(cache, name).map_err(|e| Refused::Io(e.to_string()))?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
    }
    // Copy beside the target, then rename: a hard-linked target is replaced, not written through.
    let part = part_of(&path);
    metadata(&part, false).map_err(|e| io(&part, e))?;
    fs::copy(source, &part)
        .map_err(|e| Refused::Io(format!("{} to {}: {e}", source.display(), part.display())))?;
    let checked = match digest(&part) {
        Ok((sha256, bytes)) if pin == Some((sha256.as_str(), bytes)) => Ok(()),
        Ok((_, bytes)) => Err(Refused::Wrong { bytes }),
        Err(e) => Err(io(&part, e)),
    };
    if let Err(e) = checked {
        let _ = fs::remove_file(&part);
        return Err(e);
    }
    fs::rename(&part, &path).map_err(|e| io(&path, e))?;
    Ok(path)
}

/// `pack fetch [--record]`: fetches and verifies every entry. Returns whether all were pinned and
/// matching; with `record`, unpinned entries print their checksums to stdout instead of failing.
pub fn run(root: &Path, record: bool) -> Result<bool, String> {
    let mut all = entries(root)?;
    all.extend(validation_entries(root)?);
    // The manual-download message names the cache by its absolute path.
    let root = root.canonicalize().unwrap_or(root.to_owned());
    let cache = workspace_cache(&root)?;
    let mut bad = 0;
    for entry in &all {
        let path = match fetch(entry, &cache) {
            Ok(path) => path,
            Err(e @ FetchError::Mismatch { .. }) => {
                eprintln!("{e}");
                bad += 1;
                continue;
            }
            Err(e) => return Err(e.to_string()),
        };
        if entry.optional && !path.exists() {
            continue;
        }
        let (sha256, bytes) = digest(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        match &entry.sha256 {
            None if record => println!("{}\nsha256 = \"{sha256}\"\nbytes = {bytes}\n", entry.name),
            None => {
                eprintln!("{}: not pinned (run with --record)", entry.name);
                bad += 1;
            }
            Some(pinned) if (pinned, Some(bytes)) != (&sha256, entry.bytes) => {
                eprintln!(
                    "{}: checksum mismatch, got {sha256} ({bytes} bytes)",
                    entry.name
                );
                bad += 1;
            }
            Some(_) => {}
        }
    }
    Ok(bad == 0)
}
