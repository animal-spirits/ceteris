//! The data-source licence manifest check (Sections 2.5, 16, 22; ADRs 0005, 0050).
//!
//! `sources.toml` lists every source the pipeline may read. With a profile, the check also
//! covers the sources the pack build reads (`fetch.toml`, plus geoBoundaries when the county lock
//! exists): a research pack may read non-commercial and closed-source-only sources; a release
//! pack may read only sources whose licence allows commercial use on a confident reading. No
//! profile reads an excluded source. Files that only tests read (`validation.toml`) are not pack
//! sources; each must name a source with `use = "validation"`.
//!
//! Held-out register (RFC 0314): a validation source may carry `holdout = "H"` (independent of
//! every calibration source) or `"R"` (report-only, shares an upstream with one). A held-out
//! source may not be in `fetch.toml`; its `validation.toml` files name `read_by`, the only Rust
//! files that may mention the file name; an H source that is read needs an entry in `prereg.toml`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use toml::{Table, Value};

/// Where the pack configuration lives, relative to the workspace root.
pub const CONFIG_DIR: &str = "crates/ceteris-pack/config";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Research,
    Release,
}

impl Profile {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "research" => Some(Self::Research),
            "release" => Some(Self::Release),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Research => "research",
            Self::Release => "release",
        }
    }
}

/// One line of the check's output.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem(pub String);

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

pub struct Report {
    pub problems: Vec<Problem>,
    summary: String,
}

impl Report {
    /// The one-line stdout summary.
    pub fn summary(&self) -> &str {
        &self.summary
    }
}

#[derive(Clone, Copy)]
enum Kind {
    Str,
    Bool,
    Date,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Str => "str",
            Self::Bool => "bool",
            Self::Date => "date",
        }
    }

    fn matches(self, value: &Value) -> bool {
        match (self, value) {
            (Self::Str, Value::String(_)) | (Self::Bool, Value::Boolean(_)) => true,
            (Self::Date, Value::Datetime(d)) => d.date.is_some(),
            _ => false,
        }
    }
}

const REQUIRED: [(&str, Kind); 15] = [
    ("id", Kind::Str),
    ("name", Kind::Str),
    ("provider", Kind::Str),
    ("version", Kind::Str),
    ("role", Kind::Str),
    ("licence", Kind::Str),
    ("licence_url", Kind::Str),
    ("attribution", Kind::Str),
    ("commercial_use", Kind::Bool),
    ("share_alike", Kind::Bool),
    ("use", Kind::Str),
    ("policy", Kind::Str),
    ("reason", Kind::Str),
    ("checked", Kind::Date),
    ("confidence", Kind::Str),
];
const POLICIES: [&str; 4] = ["bundle", "bundle-aggregates", "fetch", "exclude"];
const DISTRIBUTIONS: [&str; 2] = ["closed", "open"];
// primary: feeds the pack; complement: fills gaps; fallback: used where no open source is
// adequate; validation: read outside every pack (`validation.toml`), by the scorer or, with no
// `holdout` class, by tests and by calibration where a licence keeps an input out of the pack
// (ADR 0798); rejected: audited and not used.
const USES: [&str; 5] = [
    "primary",
    "complement",
    "fallback",
    "validation",
    "rejected",
];
const CONFIDENCE: [&str; 3] = ["high", "medium", "low"];
const SHIPPED: [&str; 2] = ["bundle", "bundle-aggregates"];

fn text<'a>(source: &'a Table, key: &str) -> Option<&'a str> {
    source.get(key).and_then(Value::as_str)
}

fn flag(source: &Table, key: &str) -> bool {
    match source.get(key) {
        None => false,
        Some(Value::Boolean(b)) => *b,
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Integer(i)) => *i != 0,
        Some(Value::Float(f)) => *f != 0.0,
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Table(t)) => !t.is_empty(),
        Some(Value::Datetime(_)) => true,
    }
}

fn shown(value: Option<&str>) -> &str {
    value.unwrap_or("None")
}

fn is_shipped(source: &Table) -> bool {
    text(source, "policy").is_some_and(|p| SHIPPED.contains(&p))
}

fn source_problems(source: &Table, ids: &BTreeSet<&str>) -> Vec<String> {
    let sid = shown(text(source, "id").or(Some("?")));
    let mut found: Vec<String> = REQUIRED
        .iter()
        .filter(|(field, kind)| !source.get(*field).is_some_and(|v| kind.matches(v)))
        .map(|(field, kind)| format!("{sid}: field '{field}' missing or not {}", kind.name()))
        .collect();
    if !found.is_empty() {
        return found;
    }
    let get = |key: &str| text(source, key).unwrap_or_default();
    let (policy, usage, confidence) = (get("policy"), get("use"), get("confidence"));
    if !POLICIES.contains(&policy) {
        found.push(format!("{sid}: unknown policy '{policy}'"));
    }
    if !USES.contains(&usage) {
        found.push(format!("{sid}: unknown use '{usage}'"));
    }
    if let Some(class) = source.get("holdout") {
        if usage != "validation" {
            found.push(format!(
                "{sid}: holdout is set but use is '{usage}', not validation"
            ));
        }
        if !matches!(class.as_str(), Some("H" | "R")) {
            found.push(format!("{sid}: holdout must be 'H' or 'R'"));
        }
    }
    if usage == "rejected" && policy != "exclude" {
        found.push(format!("{sid}: rejected sources must have policy exclude"));
    }
    if !CONFIDENCE.contains(&confidence) {
        found.push(format!("{sid}: unknown confidence '{confidence}'"));
    }
    if !get("licence_url").starts_with("https://") {
        found.push(format!("{sid}: licence_url must be https"));
    }
    if SHIPPED.contains(&policy) {
        // Anything we redistribute must allow the commercial use our MIT/Apache licence permits.
        if !flag(source, "commercial_use") {
            found.push(format!("{sid}: shipped but commercial use not allowed"));
        }
        if confidence == "low" {
            found.push(format!(
                "{sid}: shipped on a low-confidence licence reading"
            ));
        }
        if flag(source, "share_alike") && source.get("shipped_under") != source.get("licence") {
            found.push(format!(
                "{sid}: share-alike data must set shipped_under = licence"
            ));
        }
    }
    if flag(source, "closed_source_only") && SHIPPED.contains(&policy) {
        found.push(format!("{sid}: closed-source-only data cannot be shipped"));
    }
    for link in ["replaces", "replaced_by"] {
        if let Some(target) = source.get(link) {
            let known = target.as_str().is_some_and(|t| ids.contains(t));
            if !known {
                let name = target
                    .as_str()
                    .map_or_else(|| target.to_string(), str::to_owned);
                found.push(format!("{sid}: {link} names unknown source '{name}'"));
            }
        }
    }
    found
}

/// The file name of the config file `stem` dated by the origin `year`: `{stem}_{year}.toml`
/// (ADR 0811).
pub fn dated_name(stem: &str, year: i64) -> String {
    format!("{stem}_{year}.toml")
}

/// Where the curated file `stem` for the origin `year` lies.
pub fn dated_path(root: &Path, stem: &str, year: i64) -> PathBuf {
    root.join(CONFIG_DIR).join(dated_name(stem, year))
}

/// The text of the config file `stem` dated by the origin `year` under `root`; a missing one
/// stops the build naming it, never falling back to another year (ADR 0811).
pub fn dated_config(root: &Path, stem: &str, year: i64) -> Result<String, String> {
    let path = dated_path(root, stem, year);
    fs::read_to_string(&path).map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            format!("{}: no {stem} config for origin {year}", path.display())
        } else {
            format!("{}: {e}", path.display())
        }
    })
}

pub(crate) fn read_table(path: &Path) -> Result<Table, String> {
    let body = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    body.parse().map_err(|e| format!("{}: {e}", path.display()))
}

fn file_sources(table: &Table) -> impl Iterator<Item = &str> {
    table
        .get("file")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|f| f.get("source").and_then(Value::as_str))
}

/// Ids of the sources the pack build reads.
pub fn pack_sources(root: &Path) -> Result<BTreeSet<String>, String> {
    let config = root.join(CONFIG_DIR);
    let mut used: BTreeSet<String> = file_sources(&read_table(&config.join("fetch.toml"))?)
        .map(str::to_owned)
        .collect();
    if config.join("counties.lock.toml").exists() {
        used.insert("geoboundaries".into());
    }
    if config.join("currencies.toml").exists() {
        used.extend(crate::econ::TYPED.map(|(_, source)| source.to_owned()));
    }
    Ok(used)
}

/// Rust files under `dir`, skipping build output.
fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for path in entries.flatten().map(|e| e.path()) {
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "target") {
                rust_files(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn strings(table: &Table, key: &str) -> Vec<String> {
    table
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|v| v.as_str().map(str::to_owned))
        .collect()
}

/// The crate whose code alone opens a held-out file (RFC 0314; #741).
pub const SCORER: &str = "crates/ceteris-score/src/";

/// The held-out register rules (RFC 0314): none in the pack build, files opened only by their
/// `read_by` paths, every one of them in the scorer (#741), a pre-registration for every H source
/// that is read, and an H source that moves to calibration names its replacement.
fn holdout_problems(root: &Path, by_id: &BTreeMap<&str, &Table>) -> Result<Vec<String>, String> {
    let config = root.join(CONFIG_DIR);
    let class = |id: &str| by_id.get(id).and_then(|s| text(s, "holdout"));
    let mut errors = Vec::new();

    for sid in pack_sources(root)? {
        if class(&sid).is_some() {
            errors.push(format!("{sid}: held out but read by the pack build"));
        }
    }
    for (id, source) in by_id {
        if flag(source, "was_holdout")
            && class(text(source, "replaces_holdout").unwrap_or("")) != Some("H")
        {
            errors.push(format!(
                "{id}: was held out; replaces_holdout must name an H source"
            ));
        }
    }

    let prereg_path = config.join("prereg.toml");
    let prereg = if prereg_path.exists() {
        read_table(&prereg_path)?
    } else {
        Table::new()
    };
    let entries: Vec<&Table> = prereg
        .get("entry")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table)
        .collect();
    for entry in &entries {
        let sid = shown(text(entry, "source"));
        if class(sid) != Some("H") {
            errors.push(format!(
                "{sid}: prereg.toml entry for a source that is not H"
            ));
        }
        for field in ["metric", "tolerance", "target_sha256"] {
            if text(entry, field).is_none_or(str::is_empty) {
                errors.push(format!("{sid}: prereg.toml entry lacks '{field}'"));
            }
        }
    }

    let validation = read_table(&config.join("validation.toml"))?;
    let files: Vec<&Table> = validation
        .get("file")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table)
        .collect();
    let mut sources = Vec::new();
    rust_files(&root.join("crates"), &mut sources);
    let sources: Vec<(String, String)> = sources
        .iter()
        .filter_map(|p| {
            let rel = p
                .strip_prefix(root)
                .unwrap_or(p)
                .to_string_lossy()
                .replace('\\', "/");
            Some((rel, fs::read_to_string(p).ok()?))
        })
        .collect();
    for file in files {
        let (Some(sid), Some(name)) = (text(file, "source"), text(file, "name")) else {
            continue;
        };
        let Some(kind) = class(sid) else { continue };
        let read_by = strings(file, "read_by");
        if read_by.is_empty() {
            errors.push(format!("{sid}: {name} is held out and needs read_by"));
        }
        for rel in read_by.iter().filter(|r| !r.starts_with(SCORER)) {
            errors.push(format!(
                "{sid}: {name} is held out and read_by {rel} is outside {SCORER}"
            ));
        }
        for (rel, code) in &sources {
            if code.contains(name) && !read_by.contains(rel) {
                errors.push(format!(
                    "{sid}: {rel} opens held-out {name} but is not in read_by"
                ));
            }
        }
        let scored = kind == "H" && !read_by.is_empty();
        let sha = text(file, "sha256").unwrap_or_default();
        let registered = entries
            .iter()
            .any(|e| text(e, "source") == Some(sid) && text(e, "target_sha256") == Some(sha));
        if scored && !registered {
            errors.push(format!(
                "{sid}: {name} is read but prereg.toml has no entry with its sha256"
            ));
        }
    }
    Ok(errors)
}

/// Files outside the pack must belong to validation-only sources, so the file list cannot hide a
/// pack input.
fn validation_problems(root: &Path, by_id: &BTreeMap<&str, &Table>) -> Result<Vec<String>, String> {
    let table = read_table(&root.join(CONFIG_DIR).join("validation.toml"))?;
    Ok(file_sources(&table)
        .filter_map(|id| match by_id.get(id) {
            None => Some(format!(
                "{id}: named in validation.toml but missing from sources.toml"
            )),
            Some(s) if text(s, "use") != Some("validation") => Some(format!(
                "{id}: in validation.toml but its use is '{}', not validation",
                shown(text(s, "use"))
            )),
            Some(_) => None,
        })
        .collect())
}

fn profile_problems(source: &Table, profile: Profile) -> Vec<String> {
    let sid = text(source, "id").unwrap_or_default();
    if text(source, "policy") == Some("exclude") {
        return vec![format!(
            "{sid}: excluded source read by the {} pack",
            profile.name()
        )];
    }
    if profile == Profile::Research {
        return Vec::new();
    }
    let mut found = Vec::new();
    if !flag(source, "commercial_use") {
        found.push(format!(
            "{sid}: release pack reads a source without commercial use"
        ));
    }
    if flag(source, "closed_source_only") {
        found.push(format!("{sid}: release pack reads closed-source-only data"));
    }
    if text(source, "confidence") == Some("low") {
        found.push(format!(
            "{sid}: release pack reads a source on a low-confidence licence reading"
        ));
    }
    found
}

/// Sources whose pinned files the release archive may carry (ADR 0215 `mirror_ok`): bundled whole
/// (`policy = "bundle"`) with nothing the release profile objects to.
pub fn mirror_ok(root: &Path) -> Result<BTreeSet<String>, String> {
    let manifest = read_table(&root.join(CONFIG_DIR).join("sources.toml"))?;
    Ok(manifest
        .get("source")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table)
        .filter(|s| text(s, "policy") == Some("bundle"))
        .filter(|s| profile_problems(s, Profile::Release).is_empty())
        .filter_map(|s| text(s, "id").map(str::to_owned))
        .collect())
}

/// Those of `ids` whose data may not be passed on (ADR 0213): sources the register neither
/// bundles nor bundles as aggregates, or that are closed-source only. An id the register in
/// `sources` lacks is an error.
pub fn restricted(sources: &str, ids: &BTreeSet<String>) -> Result<BTreeSet<String>, String> {
    let table: Table = sources.parse().map_err(|e| format!("sources.toml: {e}"))?;
    let entries: BTreeMap<&str, &Table> = table
        .get("source")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table)
        .filter_map(|s| text(s, "id").map(|id| (id, s)))
        .collect();
    let mut out = BTreeSet::new();
    for id in ids {
        let s = entries
            .get(id.as_str())
            .ok_or_else(|| format!("sources.toml lacks pack source {id}"))?;
        if !is_shipped(s) || flag(s, "closed_source_only") {
            out.insert(id.clone());
        }
    }
    Ok(out)
}

/// The sources a pack's tables derive from: the union of its manifest's `lineage` (ADR 0213),
/// or, for a pack built before lineage, every source its manifest names.
pub fn lineage_sources(pack: &Path) -> Result<BTreeSet<String>, String> {
    let path = pack.join("manifest.json");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    match json["lineage"].as_object() {
        Some(tables) => Ok(tables
            .values()
            .filter_map(serde_json::Value::as_array)
            .flatten()
            .filter_map(|s| s.as_str().map(str::to_owned))
            .collect()),
        None => manifest_sources(pack),
    }
}

/// Source ids named by a built or subset pack's `manifest.json`.
pub fn manifest_sources(pack: &Path) -> Result<BTreeSet<String>, String> {
    let path = pack.join("manifest.json");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(json["sources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| f["source"].as_str().map(str::to_owned))
        .collect())
}

/// Checks `sources.toml` under `root`, and the pack's sources too when a profile is given.
pub fn check(root: &Path, profile: Option<Profile>) -> Result<Report, String> {
    check_pack(root, profile, None)
}

/// As [`check`], reading the sources of the pack in `pack` (its `manifest.json`, as a subset
/// pack has, ADR 0374) instead of those of the pack build.
pub fn check_pack(
    root: &Path,
    profile: Option<Profile>,
    pack: Option<&Path>,
) -> Result<Report, String> {
    let manifest = read_table(&root.join(CONFIG_DIR).join("sources.toml"))?;
    let distribution = manifest
        .get("project")
        .and_then(|p| p.get("distribution"))
        .and_then(Value::as_str);
    let sources: Vec<&Table> = manifest
        .get("source")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table)
        .collect();
    let id_list: Vec<Option<&str>> = sources.iter().map(|s| text(s, "id")).collect();
    let ids: BTreeSet<&str> = id_list.iter().flatten().copied().collect();

    let mut errors: Vec<String> = ids
        .iter()
        .filter(|id| id_list.iter().filter(|i| i == &&Some(**id)).count() > 1)
        .map(|id| format!("duplicate id '{id}'"))
        .collect();
    if !distribution.is_some_and(|d| DISTRIBUTIONS.contains(&d)) {
        errors.push("project.distribution must be one of ['closed', 'open']".into());
    }
    for source in &sources {
        errors.extend(source_problems(source, &ids));
        // Opening the project requires every closed-source fallback to be resolved (ADR 0005).
        if distribution == Some("open") && flag(source, "closed_source_only") {
            errors.push(format!(
                "{}: closed-source-only data in an open distribution",
                shown(text(source, "id"))
            ));
        }
    }
    let by_id: BTreeMap<&str, &Table> = sources
        .iter()
        .filter_map(|s| text(s, "id").map(|id| (id, *s)))
        .collect();
    errors.extend(validation_problems(root, &by_id)?);
    errors.extend(holdout_problems(root, &by_id)?);
    if let Some(profile) = profile {
        let read = match pack {
            Some(dir) => manifest_sources(dir)?,
            None => pack_sources(root)?,
        };
        for sid in read {
            match by_id.get(sid.as_str()) {
                None => errors.push(format!(
                    "{sid}: read by the pack but missing from sources.toml"
                )),
                Some(s) if source_problems(s, &ids).is_empty() => {
                    errors.extend(profile_problems(s, profile));
                }
                Some(_) => {}
            }
        }
    }

    let shipped = sources.iter().filter(|s| is_shipped(s)).count();
    let closed = sources
        .iter()
        .filter(|s| flag(s, "closed_source_only"))
        .count();
    let pack = profile.map_or(String::new(), |p| format!(", {} pack", p.name()));
    let summary = format!(
        "{}{pack}: {} sources, {shipped} shippable, {closed} closed-source-only, {} problems",
        shown(distribution),
        sources.len(),
        errors.len()
    );
    Ok(Report {
        problems: errors.into_iter().map(Problem).collect(),
        summary,
    })
}

/// The problems `check` finds.
pub fn problems(root: &Path, profile: Option<Profile>) -> Result<Vec<Problem>, String> {
    check(root, profile).map(|r| r.problems)
}

/// The workspace root: the current directory when it holds the configuration; in a downloaded
/// build, the per-user install root (`install::root`, RFC 0404); else the checkout this crate was
/// built from.
pub fn workspace_root() -> PathBuf {
    static INSTALLED: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    let here = PathBuf::from(".");
    if here.join(CONFIG_DIR).join("sources.toml").exists() {
        return here;
    }
    INSTALLED
        .get_or_init(crate::install::root)
        .clone()
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
}
