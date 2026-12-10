//! First-run setup (ADR 0215, RFC 0333): what the cache holds per source, the disk check, the
//! downloads, and the manual files the user drops in.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write;
use std::path::Path;

use toml::Value;

use crate::fetch::{self, Entry, FetchError, Status};
use crate::sources::{CONFIG_DIR, read_table};

/// Space the pack build needs beyond the downloads. An estimate until measured on the Mac
/// (RFC 0333, open points).
pub const BUILD_BYTES: u64 = 4 << 30;

/// One source file and what the cache holds for it.
pub struct Row {
    pub entry: Entry,
    pub licence: String,
    pub status: Status,
}

impl Row {
    fn present(&self) -> bool {
        matches!(self.status, Status::Verified | Status::Unpinned)
    }
}

fn licences(root: &Path) -> Result<Vec<(String, String)>, String> {
    let manifest = read_table(&root.join(CONFIG_DIR).join("sources.toml"))?;
    Ok(manifest
        .get("source")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|s| {
            let text = |k: &str| s.get(k).and_then(Value::as_str);
            Some((text("id")?.to_owned(), text("licence")?.to_owned()))
        })
        .collect())
}

/// One row per required pack source (optional entries are left out unless cached).
pub fn plan(root: &Path, cache: &Path) -> Result<Vec<Row>, String> {
    let licences = licences(root)?;
    let mut rows = Vec::new();
    for entry in fetch::entries(root)? {
        let status = fetch::status(&entry, cache).map_err(|e| format!("{}: {e}", entry.name))?;
        if entry.optional && matches!(status, Status::Missing | Status::Partial(_)) {
            continue;
        }
        let licence = licences
            .iter()
            .find(|(id, _)| *id == entry.source)
            .map(|(_, l)| l.clone())
            .unwrap_or_default();
        rows.push(Row {
            entry,
            licence,
            status,
        });
    }
    Ok(rows)
}

/// Bytes still to download, plus the build space.
pub fn bytes_needed(rows: &[Row], build_bytes: u64) -> u64 {
    let download: u64 = rows
        .iter()
        .filter(|r| !r.present())
        .map(|r| {
            let kept = if let Status::Partial(n) = r.status {
                n
            } else {
                0
            };
            r.entry.bytes.unwrap_or(0).saturating_sub(kept)
        })
        .sum();
    download + build_bytes
}

/// Free bytes on the volume holding `path`, which must exist.
pub fn free_bytes(path: &Path) -> Result<u64, String> {
    let stat = rustix::fs::statvfs(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(stat.f_bavail * stat.f_frsize)
}

fn mib(bytes: u64) -> u64 {
    bytes.div_ceil(1 << 20)
}

fn state(status: &Status) -> String {
    match status {
        Status::Verified => "ok".into(),
        Status::Unpinned => "present, not pinned".into(),
        Status::Wrong { sha256, bytes } => format!("WRONG FILE ({bytes} bytes, sha256 {sha256})"),
        Status::Partial(n) => format!("partial, {} MiB kept", mib(*n)),
        Status::Missing => "missing".into(),
    }
}

/// Runs setup: lists the sources, checks the disk, downloads what is missing (upstream, then the
/// mirror), and accepts matching manual files found in `from`. Returns whether every required
/// file is now in the cache and verified. Safe to repeat: finished files are kept, interrupted
/// downloads resume.
pub fn run(
    root: &Path,
    from: Option<&Path>,
    build_bytes: u64,
    out: &mut impl Write,
) -> Result<bool, String> {
    let w = |e: std::io::Error| e.to_string();
    let cache = fetch::workspace_cache(root)?;
    let mut rows = plan(root, &cache)?;
    fs::create_dir_all(&cache).map_err(|e| format!("{}: {e}", cache.display()))?;
    let cache = cache.canonicalize().map_err(|e| e.to_string())?;
    for r in &rows {
        let size = r
            .entry
            .bytes
            .map_or("?".into(), |b| format!("{} MiB", mib(b)));
        let kind = if r.entry.manual { "manual" } else { "fetch" };
        writeln!(
            out,
            "{:<48} {:>9}  {:<6} {:<28} {}",
            r.entry.name,
            size,
            kind,
            r.licence,
            state(&r.status)
        )
        .map_err(w)?;
    }
    let (needed, free) = (bytes_needed(&rows, build_bytes), free_bytes(&cache)?);
    writeln!(
        out,
        "disk: need about {} MiB, {} MiB free",
        mib(needed),
        mib(free)
    )
    .map_err(w)?;
    if free < needed {
        return Err(format!(
            "not enough disk space in {}: need about {} MiB, {} MiB free",
            cache.display(),
            mib(needed),
            mib(free)
        ));
    }
    for r in &mut rows {
        if r.present() {
            continue;
        }
        let result = if r.entry.manual {
            // `--from` is a read-only source the user chose; only the cache is checked for links.
            let path = from.map(|d| d.join(&r.entry.name)).filter(|p| p.is_file());
            match path {
                Some(p) => fetch::accept(&r.entry, &p, &cache).map(|_| ()),
                None => Err(manual_hint(&r.entry, &cache)),
            }
        } else {
            if let Status::Wrong { .. } = r.status {
                fetch::remove_cached(&r.entry, &cache).map_err(|e| e.to_string())?;
            }
            fetch::fetch(&r.entry, &cache)
                .map(|_| ())
                .map_err(|e| e.to_string())
        };
        match result {
            Ok(()) => {
                r.status = fetch::status(&r.entry, &cache).map_err(|e| e.to_string())?;
                writeln!(out, "{}: {}", r.entry.name, state(&r.status)).map_err(w)?;
            }
            Err(message) => writeln!(out, "{message}").map_err(w)?,
        }
    }
    let todo: Vec<&Row> = rows.iter().filter(|r| !r.present()).collect();
    writeln!(
        out,
        "{} of {} files ready",
        rows.len() - todo.len(),
        rows.len()
    )
    .map_err(w)?;
    if !todo.is_empty() {
        writeln!(
            out,
            "rerun `ceteris setup` to retry; manual files can go in {} or a --from folder",
            cache.display()
        )
        .map_err(w)?;
    }
    Ok(todo.is_empty())
}

fn manual_hint(entry: &Entry, cache: &Path) -> String {
    FetchError::Manual {
        name: entry.name.clone(),
        url: entry.url.clone(),
        cache: cache.to_owned(),
        bytes: entry.bytes,
    }
    .to_string()
}

/// Copies the cached files the release archive may carry (`mirror_ok` sources, ADR 0215) into
/// `dir`, the input of `scripts/publish_pack_zenodo.sh`, with a `NOTICE.txt` crediting their
/// sources (ADR 0217). A non-empty `only` limits the archive to those sources, each of which must
/// be `mirror_ok`. Every staged file the pack build reads must be in the cache and match its pin.
/// Returns the number of files and bytes staged, the notice left out.
pub fn stage_archive(
    root: &Path,
    cache: &Path,
    dir: &Path,
    only: &BTreeSet<String>,
) -> Result<(usize, u64), String> {
    let mut ok = crate::sources::mirror_ok(root)?;
    if !only.is_empty() {
        let refused: Vec<&str> = only.difference(&ok).map(String::as_str).collect();
        if !refused.is_empty() {
            return Err(format!(
                "not redistributable or not in sources.toml: {}",
                refused.join(", ")
            ));
        }
        ok = only.clone();
    }
    let rows: Vec<Row> = plan(root, cache)?
        .into_iter()
        .filter(|r| ok.contains(&r.entry.source))
        .collect();
    let unready: Vec<String> = rows
        .iter()
        .filter(|r| r.status != Status::Verified)
        .map(|r| format!("{}: {}", r.entry.name, state(&r.status)))
        .collect();
    if !unready.is_empty() {
        return Err(format!(
            "{} archive files not verified in {}:\n{}",
            unready.len(),
            cache.display(),
            unready.join("\n")
        ));
    }
    let mut names = std::collections::BTreeMap::new();
    for r in &rows {
        let name = archive_name(&r.entry.name);
        if let Some(other) = names.insert(name.clone(), &r.entry.name) {
            return Err(format!(
                "{other} and {} share the archive name {name}",
                r.entry.name
            ));
        }
    }
    if names.contains_key(NOTICE) {
        return Err(format!(
            "a cached file is named {NOTICE}, which the archive keeps for credits"
        ));
    }
    let staged: BTreeSet<String> = rows.iter().map(|r| r.entry.source.clone()).collect();
    let sources = fs::read_to_string(root.join(CONFIG_DIR).join("sources.toml"))
        .map_err(|e| format!("sources.toml: {e}"))?;
    let notice = crate::credits::text(&crate::credits::credits(&sources, Some(&staged))?);
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut bytes = 0;
    for (name, file) in names {
        let to = dir.join(name);
        bytes += fs::copy(cache.join(file), &to).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    fs::write(dir.join(NOTICE), notice).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok((rows.len(), bytes))
}

/// The credits file of the source archive.
pub const NOTICE: &str = "NOTICE.txt";

/// The file name of a cached file in the flat source archive, which the `mirror` URL in
/// `fetch.toml` ends with (RFC 0404 D3): subdirectories joined by `__`.
pub fn archive_name(name: &str) -> String {
    name.replace('/', "__")
}
