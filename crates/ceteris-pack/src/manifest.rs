//! `manifest.json`, and `pack.toml` in it as `json.dumps` writes what `tomllib` parses.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use sha2::{Digest, Sha256};
use toml::Spanned;
use toml::de::{DeString, DeTable, DeValue};

use crate::fetch::Entry;
use crate::json::Json;
use crate::table::PACK_FORMAT;

/// A TOML document as `json.dumps` writes what `tomllib` parses: tables as objects with their
/// keys in the order they appear, TOML types as their JSON counterparts. Datetimes, which
/// `json.dumps` cannot write, are an error.
pub fn toml_json(text: &str) -> Result<Json, String> {
    let values: toml::Table = text.parse().map_err(|e: toml::de::Error| e.to_string())?;
    let order = DeTable::parse(text).map_err(|e| e.to_string())?;
    table_json(&values, order.get_ref())
}

/// Where a key first appears: its own span, or that of a key inside it, as a dotted header
/// (`[a.b]`) creates `a` before any `[a]`.
fn first(key: &Spanned<DeString>, value: &DeValue) -> usize {
    let inner = match value {
        DeValue::Table(t) => t.iter().map(|(k, v)| first(k, v.get_ref())).min(),
        DeValue::Array(a) => a
            .iter()
            .filter_map(|v| match v.get_ref() {
                DeValue::Table(t) => t.iter().map(|(k, v)| first(k, v.get_ref())).min(),
                _ => None,
            })
            .min(),
        _ => None,
    };
    inner.map_or(key.span().start, |i| i.min(key.span().start))
}

fn table_json(values: &toml::Table, order: &DeTable) -> Result<Json, String> {
    let mut keys: Vec<_> = order.iter().collect();
    keys.sort_by_key(|(k, v)| first(k, v.get_ref()));
    keys.into_iter()
        .map(|(k, v)| {
            let key: &str = k.get_ref();
            let value = values
                .get(key)
                .ok_or_else(|| format!("no value for {key}"))?;
            Ok((key.to_owned(), value_json(value, v.get_ref())?))
        })
        .collect::<Result<_, String>>()
        .map(Json::Fields)
}

fn value_json(value: &toml::Value, order: &DeValue) -> Result<Json, String> {
    use toml::Value;
    Ok(match (value, order) {
        (Value::String(s), _) => Json::Str(s.clone()),
        (Value::Integer(i), _) => Json::Int(*i),
        (Value::Float(x), _) => Json::Float(*x),
        (Value::Boolean(b), _) => Json::Bool(*b),
        (Value::Datetime(d), _) => return Err(format!("{d}: json.dumps writes no datetime")),
        (Value::Array(a), DeValue::Array(o)) => Json::List(
            a.iter()
                .zip(o.iter())
                .map(|(v, o)| value_json(v, o.get_ref()))
                .collect::<Result<_, _>>()?,
        ),
        (Value::Table(t), DeValue::Table(o)) => table_json(t, o)?,
        (v, _) => return Err(format!("{v}: parsed two ways")),
    })
}

/// Each written file's lineage (ADR 0213, RFC 0568) over the files the build opened: an econ
/// table, built on the world, derives from `world`, the sources the world stage opened, and from
/// its own in `econ` ([`crate::econ::build::BuildReport`]); every other file from `world`. An
/// upper bound on each table's sources, never a lower one. `sources` are those the pack records.
pub fn lineage<'a>(
    tables: impl IntoIterator<Item = &'a String>,
    world: &BTreeSet<String>,
    econ: &BTreeMap<String, BTreeSet<String>>,
    sources: &BTreeSet<String>,
) -> Result<BTreeMap<String, Vec<String>>, String> {
    if let Some(missing) = world
        .iter()
        .chain(econ.values().flatten())
        .find(|s| !sources.contains(*s))
    {
        return Err(format!(
            "the build reads {missing}, which the pack does not record"
        ));
    }
    tables
        .into_iter()
        .map(|t| {
            let mut of = world.clone();
            if crate::econ::build::is_table(t) {
                of.extend(
                    econ.get(t)
                        .ok_or_else(|| format!("{t}: the econ build gives no lineage"))?
                        .iter()
                        .cloned(),
                );
            }
            Ok((t.clone(), of.into_iter().collect()))
        })
        .collect()
}

/// `manifest.json` (before `json.dumps(indent=2)`): the pack format,
/// year and configuration of `pack.toml` (its text), each opened file's source, name and
/// SHA-256 by name (ADR 0859), each written file's SHA-256 by path, each written file's lineage, and the build
/// stats.
pub fn manifest(
    config: &str,
    sources: &[Entry],
    tables: &BTreeMap<String, String>,
    lineage: &BTreeMap<String, Vec<String>>,
    extra: Extra,
    stats: Json,
) -> Result<Json, String> {
    assemble(toml_json(config)?, sources, tables, lineage, extra, stats)
}

/// The manifest's `tools` and `imputation` objects ([`tools`], [`imputation`]).
pub struct Extra {
    /// The `tools` object.
    pub tools: Json,
    /// The `imputation` object.
    pub imputation: Json,
}

/// The field `key` of a JSON object.
fn field<'a>(object: &'a Json, key: &str) -> Option<&'a Json> {
    match object {
        Json::Fields(f) => f.iter().find(|(k, _)| k == key).map(|(_, v)| v),
        _ => None,
    }
}

/// The integer `year` of a JSON object: a manifest's own or its configuration's.
fn year_of(object: &Json) -> Option<i64> {
    match field(object, "year") {
        Some(Json::Int(y)) => Some(*y),
        _ => None,
    }
}

/// The `manifest.json` of `pack` and its path.
fn read_manifest(pack: &Path) -> Result<(Json, std::path::PathBuf), String> {
    let path = pack.join("manifest.json");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let m = crate::json::parse_ordered(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((m, path))
}

/// The origin year of the pack at `pack` (RFC 0518, ADR 0811): `config.year` of its
/// `manifest.json`, the `year` of the `pack.toml` it was built from.
pub fn config_year(pack: &Path) -> Result<i64, String> {
    let (m, path) = read_manifest(pack)?;
    let config = field(&m, "config").ok_or_else(|| format!("{}: no config", path.display()))?;
    year_of(config).ok_or_else(|| format!("{}: config: no year", path.display()))
}

/// The origin year a pack's `manifest.json` records at its top level, which every pack carries:
/// a full pack's equals its `config.year`, and a subset keeps its input's (RFC 0518).
pub fn year(pack: &Path) -> Result<i64, String> {
    let (m, path) = read_manifest(pack)?;
    year_of(&m).ok_or_else(|| format!("{}: no year", path.display()))
}

/// The tools that shaped the pack's bytes (ADR 0861): `tippecanoe --version`'s line, the GEOS
/// version the build linked (`null` without the `geos` feature or when no tool ran), and the
/// Ceteris and rustc versions of this binary.
pub fn tools(tippecanoe: Option<&str>, geos: Option<&str>) -> Json {
    let text = |t: Option<&str>| t.map_or(Json::Null, Json::from);
    Json::Fields(vec![
        ("ceteris".to_owned(), Json::from(env!("CARGO_PKG_VERSION"))),
        ("geos".to_owned(), text(geos)),
        (
            "rustc".to_owned(),
            Json::from(env!("CETERIS_RUSTC_VERSION")),
        ),
        ("tippecanoe".to_owned(), text(tippecanoe)),
    ])
}

/// The GEOS version this binary links, `None` without the `geos` feature.
pub fn linked_geos() -> Option<String> {
    #[cfg(feature = "geos")]
    {
        geos::version().ok()
    }
    #[cfg(not(feature = "geos"))]
    {
        None
    }
}

/// Each written Arrow table among `tables` (paths in `dir`) with an imputation flag column: its
/// rows and the rows each flag marks, in schema order (ADR 0862). Computed from the written
/// files, so it cannot drift from them.
pub fn imputation<'a>(
    dir: &Path,
    tables: impl IntoIterator<Item = &'a String>,
) -> Result<Json, String> {
    let int = |n: u64| i64::try_from(n).map(Json::Int).map_err(|e| e.to_string());
    let mut out = Vec::new();
    for t in tables {
        if !t.ends_with(".arrow") {
            continue;
        }
        let (rows, flags) = crate::table::flag_counts(&dir.join(t))?;
        if flags.is_empty() {
            continue;
        }
        let flags = flags
            .into_iter()
            .map(|(c, n)| Ok((c, int(n)?)))
            .collect::<Result<_, String>>()?;
        out.push((
            t.clone(),
            Json::Fields(vec![
                ("rows".to_owned(), int(rows)?),
                ("flags".to_owned(), Json::Fields(flags)),
            ]),
        ));
    }
    Ok(Json::Fields(out))
}

/// The sources a pack records: every opened file's and those typed into its config ([`crate::econ::TYPED`]).
pub fn econ_sources(opened: &[Entry]) -> BTreeSet<String> {
    let mut used: BTreeSet<String> = opened.iter().map(|e| e.source.clone()).collect();
    used.extend(crate::econ::TYPED.map(|(_, source)| source.to_owned()));
    used
}

/// The manifest of a pack whose econ tables are about to be rebuilt in place (`pack build
/// --econ-only`), read and checked before the build touches a table: its format is this build's,
/// and each recorded file of its world sources (the lineage of its other tables) is pinned in
/// `entries` with the same digest, since the world tables it keeps were read from those files.
/// Its configuration has a year, every source record names its source, file and digest, and no
/// staged manifest is left over.
pub struct EconRefresh {
    path: std::path::PathBuf,
    config: Json,
    tables: BTreeMap<String, String>,
    stats: Vec<(String, Json)>,
    world: BTreeSet<String>,
    kept: Vec<Entry>,
    /// The `tippecanoe` and GEOS versions that built the world tables it keeps.
    world_tools: (Option<String>, Option<String>),
}

impl EconRefresh {
    pub fn read(pack: &Path, entries: &[Entry]) -> Result<Self, String> {
        let path = pack.join("manifest.json");
        let fail = |what: &str| format!("{}: {what}", path.display());
        let text = std::fs::read_to_string(&path).map_err(|e| fail(&e.to_string()))?;
        let Json::Fields(fields) = crate::json::parse_ordered(&text).map_err(|e| fail(&e))? else {
            return Err(fail("not an object"));
        };
        let field = |key: &str| fields.iter().find(|(k, _)| k == key).map(|(_, v)| v);
        if field("pack_format").map(Json::text).as_deref() != Some(PACK_FORMAT) {
            return Err(fail(&format!(
                "pack format is not {PACK_FORMAT}; rebuild the whole pack"
            )));
        }
        let config = field("config").ok_or_else(|| fail("no config"))?.clone();
        if year_of(&config).is_none() {
            return Err(fail("config: no year"));
        }
        let Some(Json::Fields(tables)) = field("tables") else {
            return Err(fail("no tables"));
        };
        let tables = tables
            .iter()
            .map(|(t, d)| match d {
                Json::Str(d) => Ok((t.clone(), d.clone())),
                _ => Err(fail(&format!("{t}: no digest"))),
            })
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        let Some(Json::Fields(stats)) = field("stats") else {
            return Err(fail("no stats"));
        };
        if !stats.iter().any(|(k, _)| k == "econ") {
            return Err(fail("no econ stats"));
        }
        let Some(Json::List(recorded)) = field("sources") else {
            return Err(fail("no sources"));
        };
        let text_of = |v: &Json, key: &str| match v {
            Json::Fields(f) => f.iter().find_map(|(k, v)| match v {
                Json::Str(s) if k == key => Some(s.clone()),
                _ => None,
            }),
            _ => None,
        };
        let Some(Json::Fields(lineage)) = field("lineage") else {
            return Err(fail("no lineage"));
        };
        let mut world_sources = BTreeSet::new();
        for (table, sources) in lineage {
            if crate::econ::build::is_table(table) {
                continue;
            }
            let Json::List(sources) = sources else {
                return Err(fail(&format!("lineage of {table}: not a list")));
            };
            for s in sources {
                let Json::Str(s) = s else {
                    return Err(fail(&format!("lineage of {table}: not a source name")));
                };
                world_sources.insert(s.clone());
            }
        }
        let unlined = tables
            .keys()
            .find(|t| !crate::econ::build::is_table(t) && !lineage.iter().any(|(k, _)| k == *t));
        if let Some(t) = unlined {
            return Err(fail(&format!(
                "lineage: no entry for {t}; rebuild the whole pack"
            )));
        }
        if world_sources.is_empty() {
            return Err(fail("lineage: no world sources; rebuild the whole pack"));
        }
        let world = |source: &str| world_sources.contains(source);
        let recorded = recorded
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let key = |key: &str| {
                    text_of(r, key).ok_or_else(|| fail(&format!("sources[{i}]: no {key}")))
                };
                Ok((key("source")?, key("name")?, key("sha256")?))
            })
            .collect::<Result<Vec<_>, String>>()?;
        let before: BTreeSet<(String, String, String)> =
            recorded.into_iter().filter(|(s, _, _)| world(s)).collect();
        let changed: Vec<&str> = before
            .iter()
            .filter(|(source, name, sha)| {
                !entries.iter().any(|e| {
                    &e.source == source && &e.name == name && e.sha256.as_ref() == Some(sha)
                })
            })
            .map(|(_, name, _)| name.as_str())
            .collect();
        if !changed.is_empty() {
            return Err(fail(&format!(
                "the world tables were built from other source files than the cache pins ({}); \
                 rebuild the whole pack",
                changed.join(", ")
            )));
        }
        let part = staging(&path);
        if part.symlink_metadata().is_ok() {
            return Err(format!(
                "{}: left by an earlier build; remove it",
                part.display()
            ));
        }
        let kept = entries
            .iter()
            .filter(|e| before.iter().any(|(_, name, _)| name == &e.name))
            .cloned()
            .collect();
        let tool = |name: &str| match field("tools") {
            Some(Json::Fields(t)) => t.iter().find_map(|(k, v)| match v {
                Json::Str(s) if k == name => Some(s.clone()),
                _ => None,
            }),
            _ => None,
        };
        let world_tools = (tool("tippecanoe"), tool("geos"));
        Ok(Self {
            path,
            config,
            tables,
            stats: stats.clone(),
            world: world_sources,
            kept,
            world_tools,
        })
    }

    /// Writes the manifest with the rebuilt econ tables' digests (`econ`, by path), the files the
    /// world tables were read from and the files the econ build opened (`opened`), the lineage
    /// with the econ tables' own sources (`econ_lineage`),
    /// the tools (the world's `tippecanoe` and GEOS, this binary's Ceteris and rustc), the
    /// imputation counts of the pack's tables as they now are on disk, and the econ stats; the configuration, the other tables and the other stats stay as the
    /// full build wrote them. The new text goes to a fresh `manifest.json.part` first, never
    /// through a file already there.
    pub fn write(
        self,
        opened: &[Entry],
        econ: &BTreeMap<String, String>,
        econ_lineage: &BTreeMap<String, BTreeSet<String>>,
        econ_stats: Json,
    ) -> Result<(), String> {
        let mut tables = self.tables;
        tables.extend(econ.iter().map(|(t, d)| (t.clone(), d.clone())));
        let entries: Vec<Entry> = self
            .kept
            .iter()
            .chain(opened)
            .map(|e| (e.name.clone(), e.clone()))
            .collect::<BTreeMap<_, _>>()
            .into_values()
            .collect();
        let entries = &entries[..];
        let lineage = lineage(
            tables.keys(),
            &self.world,
            econ_lineage,
            &econ_sources(entries),
        )?;
        let mut stats = self.stats;
        if let Some((_, v)) = stats.iter_mut().find(|(k, _)| k == "econ") {
            *v = econ_stats;
        }
        let dir = self.path.parent().ok_or("manifest without a directory")?;
        let extra = Extra {
            tools: tools(self.world_tools.0.as_deref(), self.world_tools.1.as_deref()),
            imputation: imputation(dir, tables.keys())?,
        };
        let text = assemble(
            self.config,
            entries,
            &tables,
            &lineage,
            extra,
            Json::Fields(stats),
        )?
        .pretty()
            + "\n";
        let part = staging(&self.path);
        let at = |e: std::io::Error| format!("{}: {e}", part.display());
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&part)
            .map_err(at)?;
        let written = std::io::Write::write_all(&mut file, text.as_bytes()).map_err(at);
        drop(file);
        let written = written.and_then(|()| {
            std::fs::rename(&part, &self.path).map_err(|e| format!("{}: {e}", self.path.display()))
        });
        if written.is_err() {
            let _ = std::fs::remove_file(&part);
        }
        written
    }
}

/// Where a manifest is staged before it replaces `manifest`.
fn staging(manifest: &Path) -> std::path::PathBuf {
    let mut part = manifest.to_owned().into_os_string();
    part.push(".part");
    part.into()
}

fn assemble(
    config: Json,
    sources: &[Entry],
    tables: &BTreeMap<String, String>,
    lineage: &BTreeMap<String, Vec<String>>,
    extra: Extra,
    stats: Json,
) -> Result<Json, String> {
    let year = field(&config, "year")
        .cloned()
        .ok_or("pack.toml: no year")?;
    let format: i64 = PACK_FORMAT.parse().map_err(|_| "pack format")?;
    let mut sources: Vec<&Entry> = sources.iter().collect();
    sources.sort_by(|a, b| a.name.cmp(&b.name));
    let sources = sources
        .into_iter()
        .map(|e| {
            let sha256 = e
                .sha256
                .as_deref()
                .ok_or_else(|| format!("{}: no sha256", e.name))?;
            Ok(Json::Fields(vec![
                ("source".to_owned(), Json::from(&e.source)),
                ("name".to_owned(), Json::from(&e.name)),
                ("sha256".to_owned(), Json::from(sha256)),
            ]))
        })
        .collect::<Result<_, String>>()?;
    Ok(Json::Fields(vec![
        ("pack_format".to_owned(), Json::Int(format)),
        ("year".to_owned(), year),
        ("config".to_owned(), config),
        ("sources".to_owned(), Json::List(sources)),
        ("tables".to_owned(), Json::object(tables.iter())),
        (
            "lineage".to_owned(),
            Json::Fields(
                lineage
                    .iter()
                    .map(|(t, s)| (t.clone(), Json::list(s.iter())))
                    .collect(),
            ),
        ),
        ("tools".to_owned(), extra.tools),
        ("imputation".to_owned(), extra.imputation),
        ("stats".to_owned(), stats),
    ]))
}

/// The pack's identity (RFC 0383): SHA-256, in hex, of the domain line `ceteris-pack-hash 1`,
/// the pack format and each written file's path and SHA-256 from `manifest.json`, in path order.
/// Equal tables give equal hashes whatever the build stats, sources or machine.
pub fn pack_hash(pack: &Path) -> Result<String, String> {
    let path = pack.join("manifest.json");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let json: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let format = json["pack_format"]
        .as_i64()
        .ok_or_else(|| format!("{}: no pack_format", path.display()))?;
    let tables = json["tables"]
        .as_object()
        .filter(|t| !t.is_empty())
        .ok_or_else(|| format!("{}: no tables", path.display()))?;
    let mut hasher = Sha256::new();
    hasher.update(format!("ceteris-pack-hash 1\npack_format={format}\n"));
    for (file, sha) in tables.iter().collect::<BTreeMap<_, _>>() {
        let sha = sha
            .as_str()
            .ok_or_else(|| format!("{}: {file}: no hash", path.display()))?;
        hasher.update(format!("{file} {sha}\n"));
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_is_written_as_json_dumps_writes_tomllib_s_dict() {
        let text = "year = 2000\nzeta = 1.5\nalpha = \"é\"\nbig = 250_000\n\
                    list = [1, 2.0, -0.0, 1e300, inf]\n[sub]\nb = true\na = [ \"x\" ]\n\
                    [[rows]]\nk = 1\n[[rows]]\nk = 2\n";
        // json.dumps(tomllib.loads(text), indent=2)
        let want = "{\n  \"year\": 2000,\n  \"zeta\": 1.5,\n  \"alpha\": \"\\u00e9\",\n  \
                    \"big\": 250000,\n  \"list\": [\n    1,\n    2.0,\n    -0.0,\n    1e+300,\n    \
                    Infinity\n  ],\n  \"sub\": {\n    \"b\": true,\n    \"a\": [\n      \"x\"\n    \
                    ]\n  },\n  \"rows\": [\n    {\n      \"k\": 1\n    },\n    {\n      \"k\": 2\n    \
                    }\n  ]\n}";
        assert_eq!(toml_json(text).unwrap().pretty(), want);
        assert!(toml_json("when = 2000-01-01").is_err());
    }

    #[test]
    fn a_table_a_dotted_header_creates_comes_where_that_header_is() {
        let text = "z = 1\n[a.b]\nx = 1\n[c]\nw = 1\n[a]\ny = 2\n";
        // json.dumps(tomllib.loads(text))
        let want = r#"{"z":1,"a":{"b":{"x":1},"y":2},"c":{"w":1}}"#;
        assert_eq!(toml_json(text).unwrap().text(), want);
    }

    #[test]
    fn the_manifest_is_build_py_s() {
        let entry = |source: &str, name: &str, sha256: Option<&str>| Entry {
            source: source.to_owned(),
            name: name.to_owned(),
            sha256: sha256.map(str::to_owned),
            bytes: None,
            url: "u".to_owned(),
            mirror: None,
            optional: false,
            manual: false,
        };
        let sources = [
            entry("natural-earth", "b.zip", Some("ab")),
            entry("x", "geoboundaries/A-ADM2.geojson", Some("cd")),
        ];
        let tables: BTreeMap<String, String> = [
            ("web/provinces.json", "03"),
            ("cells.arrow", "01"),
            ("web/map.pmtiles:countries", "02"),
        ]
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .into();
        let stats = Json::Fields(vec![
            ("ports".to_owned(), Json::Int(3)),
            (
                "fills".to_owned(),
                Json::Fields(vec![(
                    "provinces".to_owned(),
                    Json::Fields(vec![
                        ("vertices".to_owned(), Json::Int(5)),
                        ("triangles".to_owned(), Json::Int(4)),
                    ]),
                )]),
            ),
            ("share".to_owned(), Json::Float(0.0302)),
        ]);
        let lineage: BTreeMap<String, Vec<String>> = [
            ("cells.arrow", vec!["natural-earth"]),
            ("econ_io.arrow", vec!["natural-earth", "x"]),
        ]
        .map(|(k, v)| (k.to_owned(), v.into_iter().map(str::to_owned).collect()))
        .into();
        let config = "year = 2000\nland_res = 4\n";
        let extra = || Extra {
            tools: Json::Fields(vec![("tippecanoe".to_owned(), Json::from("t 2"))]),
            imputation: Json::Fields(vec![(
                "cells.arrow".to_owned(),
                Json::Fields(vec![
                    ("rows".to_owned(), Json::Int(2)),
                    (
                        "flags".to_owned(),
                        Json::Fields(vec![("imputed".to_owned(), Json::Int(1))]),
                    ),
                ]),
            )]),
        };
        // json.dumps(manifest, indent=2) + "\n".
        let want = "{\n  \"pack_format\": 4,\n  \"year\": 2000,\n  \"config\": {\n    \"year\": 2000,\n    \
                    \"land_res\": 4\n  },\n  \"sources\": [\n    {\n      \"source\": \"natural-earth\",\n      \
                    \"name\": \"b.zip\",\n      \"sha256\": \"ab\"\n    },\n    {\n      \"source\": \"x\",\n      \
                    \"name\": \"geoboundaries/A-ADM2.geojson\",\n      \"sha256\": \"cd\"\n    }\n  ],\n  \
                    \"tables\": {\n    \"cells.arrow\": \"01\",\n    \"web/map.pmtiles:countries\": \"02\",\n    \
                    \"web/provinces.json\": \"03\"\n  },\n  \"lineage\": {\n    \"cells.arrow\": [\n      \"natural-earth\"\n    ],\n    \"econ_io.arrow\": [\n      \"natural-earth\",\n      \"x\"\n    ]\n  },\n  \"tools\": {\n    \"tippecanoe\": \"t 2\"\n  },\n  \
                    \"imputation\": {\n    \"cells.arrow\": {\n      \"rows\": 2,\n      \"flags\": {\n        \
                    \"imputed\": 1\n      }\n    }\n  },\n  \"stats\": {\n    \"ports\": 3,\n    \"fills\": {\n      \
                    \"provinces\": {\n        \"vertices\": 5,\n        \"triangles\": 4\n      }\n    },\n    \
                    \"share\": 0.0302\n  }\n}\n";
        let got = manifest(config, &sources, &tables, &lineage, extra(), stats.clone())
            .unwrap()
            .pretty()
            + "\n";
        assert_eq!(got, want);
        let unpinned = [entry("x", "y", None)];
        assert!(manifest(config, &unpinned, &tables, &lineage, extra(), stats).is_err());
    }

    /// The sources a fixture world opened.
    const WORLD: [&str; 6] = [
        "etopo-2022",
        "geoboundaries",
        "natural-earth",
        "natural-earth-admin1",
        "ourairports",
        "usgs-mrds",
    ];

    fn world_sources() -> BTreeSet<String> {
        WORLD.iter().map(|&s| s.to_owned()).collect()
    }

    /// The econ build's lineage of `econ_io.arrow`, from every one of `sources`.
    fn econ_lineage(sources: &BTreeSet<String>) -> BTreeMap<String, BTreeSet<String>> {
        [("econ_io.arrow".to_owned(), sources.clone())].into()
    }

    /// A source typed into the config is opened by no file, yet every table that names it gets its lineage (the full build
    /// of 28 December stopped here on Wurgler's table).
    #[test]
    fn sources_typed_into_the_config_are_recorded() {
        let sources = econ_sources(&world());
        let tables = crate::econ::TYPED.map(|(t, _)| t.to_owned());
        let of = |t: &String| crate::econ::typed_sources(t).collect::<BTreeSet<_>>();
        let econ = tables.iter().map(|t| (t.clone(), of(t))).collect();
        let lineage = lineage(&tables, &world_sources(), &econ, &sources).unwrap();
        for (t, source) in crate::econ::TYPED {
            assert!(lineage[t].contains(&source.to_owned()), "{t}: {source}");
        }
    }

    #[test]
    fn econ_tables_derive_from_the_world_and_their_own_sources_and_the_rest_from_the_world() {
        let mut sources = world_sources();
        sources.extend(["baci", "faostat"].map(str::to_owned));
        let econ: BTreeMap<String, BTreeSet<String>> = [
            ("econ_io.arrow", "baci"),
            ("econ_supply_shocks.arrow", "faostat"),
        ]
        .map(|(t, s)| (t.to_owned(), [s.to_owned()].into()))
        .into();
        let tables = [
            "provinces.arrow",
            "web/map.pmtiles:countries",
            "econ_io.arrow",
            "econ_supply_shocks.arrow",
        ]
        .map(str::to_owned);
        let l = lineage(&tables, &world_sources(), &econ, &sources).unwrap();
        assert_eq!(l["provinces.arrow"], WORLD);
        assert_eq!(l["web/map.pmtiles:countries"], WORLD);
        assert!(l["econ_io.arrow"].contains(&"baci".to_owned()));
        assert_eq!(l["econ_io.arrow"].len(), WORLD.len() + 1);
        assert!(l["econ_supply_shocks.arrow"].contains(&"faostat".to_owned()));
        assert_eq!(l["econ_supply_shocks.arrow"].len(), WORLD.len() + 1);
        for unrecorded in ["usgs-mrds", "faostat"] {
            let mut sources = sources.clone();
            sources.remove(unrecorded);
            let err = lineage(&tables, &world_sources(), &econ, &sources).unwrap_err();
            assert!(err.contains(unrecorded), "{err}");
        }
        let none = BTreeMap::new();
        let err = lineage(&tables, &world_sources(), &none, &sources).unwrap_err();
        assert!(err.contains("econ_io.arrow"), "{err}");
    }

    #[test]
    fn the_pack_hash_covers_the_format_and_every_table_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let write = |body: &str| std::fs::write(dir.path().join("manifest.json"), body).unwrap();
        let hash = || pack_hash(dir.path()).unwrap();
        write(
            r#"{"pack_format": 3, "year": 2000, "stats": {"s": 1}, "tables": {"b.arrow": "22", "a.arrow": "11"}}"#,
        );
        let base = hash();
        assert_eq!(base.len(), 64);
        write(
            r#"{"pack_format": 3, "year": 2000, "stats": {"s": 9}, "sources": [], "tables": {"a.arrow": "11", "b.arrow": "22"}}"#,
        );
        assert_eq!(hash(), base, "stats, sources and key order do not enter it");
        write(r#"{"pack_format": 3, "tables": {"a.arrow": "11", "b.arrow": "23"}}"#);
        assert_ne!(hash(), base);
        write(r#"{"pack_format": 4, "tables": {"a.arrow": "11", "b.arrow": "22"}}"#);
        assert_ne!(hash(), base);
        write(r#"{"pack_format": 3, "tables": {}}"#);
        assert!(pack_hash(dir.path()).is_err());
    }

    fn pinned(source: &str) -> Entry {
        Entry {
            source: source.to_owned(),
            name: format!("{source}.zip"),
            sha256: Some(format!("{source}-sha")),
            bytes: Some(1),
            url: String::new(),
            mirror: None,
            optional: false,
            manual: false,
        }
    }

    /// A table of one boolean column.
    fn flagged(dir: &Path, table: &str, column: &str, values: &[bool]) {
        let a: arrow_array::ArrayRef =
            std::sync::Arc::new(arrow_array::BooleanArray::from(values.to_vec()));
        let batch = crate::table::batch(vec![(column.to_owned(), a)]).unwrap();
        crate::table::write(&dir.join(table), &batch, &Default::default()).unwrap();
    }

    #[test]
    fn imputation_counts_each_flag_column_from_the_written_table() {
        let dir = tempfile::tempdir().unwrap();
        flagged(dir.path(), "a.arrow", "gdp_imputed", &[true, true, false]);
        flagged(dir.path(), "b.arrow", "gdp", &[true]);
        let tables = ["a.arrow", "b.arrow", "web/x.json"].map(str::to_owned);
        let got = imputation(dir.path(), &tables).unwrap().text();
        assert_eq!(got, r#"{"a.arrow":{"rows":3,"flags":{"gdp_imputed":2}}}"#);
        assert!(imputation(dir.path(), &["c.arrow".to_owned()]).is_err());
    }

    #[test]
    fn tools_name_this_binary_and_the_tools_given() {
        let t = tools(Some("tippecanoe v2.0"), None).text();
        assert!(t.contains(r#""geos":null"#), "{t}");
        assert!(t.contains(r#""tippecanoe":"tippecanoe v2.0""#), "{t}");
        assert!(t.contains(env!("CARGO_PKG_VERSION")), "{t}");
        assert!(t.contains("rustc "), "{t}");
    }

    /// A manifest as the full build writes it, with `entries` and the econ table's digest `econ`.
    fn full_build(dir: &Path, entries: &[Entry], econ: &str) -> String {
        let tables: BTreeMap<String, String> = [
            ("cells.arrow", "01"),
            ("econ_io.arrow", econ),
            ("web/map.pmtiles:countries", "02"),
        ]
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .into();
        let stats = Json::Fields(vec![
            ("cells".to_owned(), Json::Int(7)),
            ("share".to_owned(), Json::Float(0.1)),
            ("tiny".to_owned(), Json::Float(1e-300)),
            ("zero".to_owned(), Json::Float(-0.0)),
            ("name".to_owned(), Json::from("Côte d'Ivoire \"x\"")),
            (
                "econ".to_owned(),
                Json::object([("gateways", Json::Int(4))]),
            ),
            ("after".to_owned(), Json::Int(1)),
        ]);
        let lineage = {
            let sources = econ_sources(entries);
            let econ = econ_lineage(&sources);
            lineage(tables.keys(), &world_sources(), &econ, &sources).unwrap()
        };
        let config = "year = 2000\nzeta = 1.5\nland_res = 4\n";
        flagged(dir, "cells.arrow", "imputed", &[true, false, true]);
        flagged(dir, "econ_io.arrow", "share_estimated", &[false]);
        let extra = Extra {
            tools: tools(Some("tippecanoe v2.0"), None),
            imputation: imputation(dir, tables.keys()).unwrap(),
        };
        let text = manifest(config, entries, &tables, &lineage, extra, stats)
            .unwrap()
            .pretty()
            + "\n";
        std::fs::write(dir.join("manifest.json"), &text).unwrap();
        text
    }

    fn world() -> Vec<Entry> {
        WORLD.iter().map(|s| pinned(s)).collect()
    }

    #[test]
    fn an_unchanged_econ_rebuild_writes_the_manifest_back_byte_for_byte() {
        let dir = tempfile::tempdir().unwrap();
        let before = full_build(dir.path(), &world(), "aa");
        let econ = [("econ_io.arrow".to_owned(), "aa".to_owned())].into();
        let stats = Json::object([("gateways", Json::Int(4))]);
        EconRefresh::read(dir.path(), &world())
            .unwrap()
            .write(
                &world(),
                &econ,
                &econ_lineage(&econ_sources(&world())),
                stats,
            )
            .unwrap();
        let after = std::fs::read_to_string(dir.path().join("manifest.json")).unwrap();
        assert_eq!(after, before);
        assert!(!dir.path().join("manifest.json.part").exists());
    }

    #[test]
    fn an_econ_rebuild_takes_its_tables_sources_lineage_and_stats() {
        let dir = tempfile::tempdir().unwrap();
        full_build(dir.path(), &world(), "aa");
        let hash = pack_hash(dir.path()).unwrap();
        let mut entries = world();
        entries.push(pinned("wpp"));
        let econ = [("econ_io.arrow".to_owned(), "bb".to_owned())].into();
        let stats = Json::object([("gateways", Json::Int(5))]);
        EconRefresh::read(dir.path(), &entries)
            .unwrap()
            .write(
                &entries,
                &econ,
                &econ_lineage(&econ_sources(&entries)),
                stats,
            )
            .unwrap();
        let rebuilt = tempfile::tempdir().unwrap();
        let want = full_build(rebuilt.path(), &entries, "bb")
            .replace("\"gateways\": 4", "\"gateways\": 5");
        let got = std::fs::read_to_string(dir.path().join("manifest.json")).unwrap();
        assert_eq!(
            got, want,
            "as a full build with the new econ tables writes it"
        );
        assert_ne!(pack_hash(dir.path()).unwrap(), hash);
        let lineage = crate::sources::lineage_sources(dir.path()).unwrap();
        assert!(lineage.contains("wpp"));
    }

    #[test]
    fn an_econ_rebuild_refuses_a_pack_of_another_format() {
        let dir = tempfile::tempdir().unwrap();
        let text = full_build(dir.path(), &world(), "aa");
        let other = text.replacen("\"pack_format\": 4", "\"pack_format\": 3", 1);
        assert_ne!(other, text);
        std::fs::write(dir.path().join("manifest.json"), &other).unwrap();
        let err = EconRefresh::read(dir.path(), &world()).err().unwrap();
        assert!(err.contains("rebuild the whole pack"), "{err}");
        let kept = std::fs::read_to_string(dir.path().join("manifest.json")).unwrap();
        assert_eq!(kept, other);
    }

    #[test]
    fn an_econ_rebuild_refuses_a_pack_whose_world_files_changed() {
        let dir = tempfile::tempdir().unwrap();
        full_build(dir.path(), &world(), "aa");
        let mut entries = world();
        entries[1].sha256 = Some("new-sha".to_owned());
        let err = EconRefresh::read(dir.path(), &entries).err().unwrap();
        assert!(
            err.contains("other source files than the cache pins"),
            "{err}"
        );
        assert!(err.contains(&entries[1].name), "{err}");
        let mut entries = world();
        let gone = entries.remove(2);
        let err = EconRefresh::read(dir.path(), &entries).err().unwrap();
        assert!(err.contains(&gone.name), "{err}");
        // a pinned world file the world never opened changes nothing it read
        let mut entries = world();
        entries.push(Entry {
            name: "geoboundaries/X-ADM1.geojson".to_owned(),
            ..pinned("geoboundaries")
        });
        assert!(EconRefresh::read(dir.path(), &entries).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn the_manifest_is_never_written_through_a_file_at_its_staging_path() {
        let dir = tempfile::tempdir().unwrap();
        let before = full_build(dir.path(), &world(), "aa");
        let outside = tempfile::tempdir().unwrap();
        let target = outside.path().join("victim");
        std::fs::write(&target, "kept").unwrap();
        let refresh = EconRefresh::read(dir.path(), &world()).unwrap();
        std::os::unix::fs::symlink(&target, dir.path().join("manifest.json.part")).unwrap();
        let econ = [("econ_io.arrow".to_owned(), "bb".to_owned())].into();
        let err = refresh
            .write(&world(), &econ, &econ_lineage(&world_sources()), Json::Null)
            .unwrap_err();
        assert!(err.contains("manifest.json.part"), "{err}");
        assert!(
            dir.path()
                .join("manifest.json.part")
                .symlink_metadata()
                .is_ok()
        );
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "kept");
        let kept = std::fs::read_to_string(dir.path().join("manifest.json")).unwrap();
        assert_eq!(kept, before);
    }

    #[test]
    fn an_econ_rebuild_refuses_a_staged_manifest_left_by_an_earlier_build() {
        let dir = tempfile::tempdir().unwrap();
        full_build(dir.path(), &world(), "aa");
        let part = dir.path().join("manifest.json.part");
        std::fs::write(&part, "half").unwrap();
        let err = EconRefresh::read(dir.path(), &world()).err().unwrap();
        assert!(err.contains("manifest.json.part"), "{err}");
        assert_eq!(std::fs::read_to_string(&part).unwrap(), "half");
    }

    #[test]
    fn an_econ_rebuild_refuses_a_manifest_without_world_lineage() {
        let dir = tempfile::tempdir().unwrap();
        let text = full_build(dir.path(), &world(), "aa");
        let start = text.find("\"lineage\": {").unwrap();
        let end = start + text[start..].find("\n  },\n").unwrap() + 4;
        let other = format!("{}\"lineage\": {{}}{}", &text[..start], &text[end..]);
        std::fs::write(dir.path().join("manifest.json"), &other).unwrap();
        let err = EconRefresh::read(dir.path(), &world()).err().unwrap();
        assert!(err.contains("rebuild the whole pack"), "{err}");
    }

    #[test]
    fn an_econ_rebuild_refuses_a_manifest_without_a_config_year() {
        let dir = tempfile::tempdir().unwrap();
        let text = full_build(dir.path(), &world(), "aa");
        let other = text.replacen("\"year\": 2000,\n    \"zeta\"", "\"zeta\"", 1);
        assert_ne!(other, text);
        std::fs::write(dir.path().join("manifest.json"), &other).unwrap();
        let err = EconRefresh::read(dir.path(), &world()).err().unwrap();
        assert!(err.contains("config: no year"), "{err}");
    }

    #[test]
    fn an_econ_rebuild_refuses_a_source_record_without_a_name_or_digest() {
        let dir = tempfile::tempdir().unwrap();
        let text = full_build(dir.path(), &world(), "aa");
        for (from, to, key) in [
            ("\"name\": \"etopo-2022.zip\"", "\"name\": 1", "name"),
            (
                "\"sha256\": \"etopo-2022-sha\"",
                "\"digest\": \"x\"",
                "sha256",
            ),
            (
                "\"source\": \"etopo-2022\"",
                "\"from\": \"etopo-2022\"",
                "source",
            ),
        ] {
            let other = text.replacen(from, to, 1);
            assert_ne!(other, text, "{from}");
            std::fs::write(dir.path().join("manifest.json"), &other).unwrap();
            let err = EconRefresh::read(dir.path(), &world()).err().unwrap();
            assert!(err.contains(&format!("no {key}")), "{err}");
        }
    }

    #[test]
    fn a_failed_manifest_rename_removes_its_staging_file() {
        let dir = tempfile::tempdir().unwrap();
        full_build(dir.path(), &world(), "aa");
        let refresh = EconRefresh::read(dir.path(), &world()).unwrap();
        let manifest = dir.path().join("manifest.json");
        std::fs::remove_file(&manifest).unwrap();
        std::fs::create_dir(&manifest).unwrap();
        std::fs::write(manifest.join("kept"), "x").unwrap();
        let econ = [("econ_io.arrow".to_owned(), "bb".to_owned())].into();
        let err = refresh
            .write(&world(), &econ, &econ_lineage(&world_sources()), Json::Null)
            .unwrap_err();
        assert!(err.contains("manifest.json"), "{err}");
        assert!(!dir.path().join("manifest.json.part").exists());
    }
}
