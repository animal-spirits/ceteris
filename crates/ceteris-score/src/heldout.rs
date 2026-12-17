//! Opening a validation file (RFC 0314): the source must be `use = "validation"` in
//! `sources.toml` and the file listed in `validation.toml` with a pinned sha256; an H source also
//! needs its `prereg.toml` entry for that sha256; the cached file must match the digest.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use ceteris_pack::fetch;
use ceteris_pack::sources::CONFIG_DIR;
use toml::{Table, Value};

/// The held-out class of a validation source: H is independent of every calibration source, R
/// shares an upstream with one and is never cited as an independent pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    H,
    R,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prereg {
    pub metric: String,
    pub tolerance: String,
}

/// A validation file the register allows the scorer to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub source: String,
    pub name: String,
    /// None for a validation source outside the held-out register.
    pub class: Option<Class>,
    pub sha256: String,
    /// Required for H; R and unclassified sources have none.
    pub prereg: Option<Prereg>,
}

impl Target {
    /// Only an H score counts as an independent pass (protocol rule 5).
    pub fn independent(&self) -> bool {
        self.class == Some(Class::H)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    Config(String),
    UnknownSource(String),
    NotValidation {
        source: String,
        usage: String,
    },
    UnknownFile {
        source: String,
        name: String,
    },
    Unpinned {
        source: String,
        name: String,
    },
    NotPreregistered {
        source: String,
        name: String,
    },
    NotFetched(PathBuf),
    Digest {
        name: String,
        pinned: String,
        found: String,
    },
    /// The file opened but its reader failed.
    Read(String),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(m) | Self::Read(m) => f.write_str(m),
            Self::UnknownSource(s) => write!(f, "{s}: not in sources.toml"),
            Self::NotValidation { source, usage } => {
                write!(f, "{source}: use is '{usage}', not validation")
            }
            Self::UnknownFile { source, name } => {
                write!(f, "{source}: {name} is not in validation.toml")
            }
            Self::Unpinned { source, name } => write!(f, "{source}: {name} has no sha256"),
            Self::NotPreregistered { source, name } => {
                write!(
                    f,
                    "{source}: {name} is held out (H) and prereg.toml has no entry for its sha256"
                )
            }
            Self::NotFetched(p) => write!(f, "{} is not in the cache", p.display()),
            Self::Digest {
                name,
                pinned,
                found,
            } => {
                write!(f, "{name}: sha256 {found}, pinned {pinned}")
            }
        }
    }
}

fn tables(table: &Table, key: &str) -> Vec<Table> {
    table
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table)
        .cloned()
        .collect()
}

fn text<'a>(table: &'a Table, key: &str) -> Option<&'a str> {
    table.get(key).and_then(Value::as_str)
}

fn read(path: &Path) -> Result<Table, Refusal> {
    let body = fs::read_to_string(path)
        .map_err(|e| Refusal::Config(format!("{}: {e}", path.display())))?;
    body.parse()
        .map_err(|e| Refusal::Config(format!("{}: {e}", path.display())))
}

/// `sources.toml`, `validation.toml` and `prereg.toml` of a workspace.
pub struct Register {
    sources: BTreeMap<String, Table>,
    files: Vec<Table>,
    prereg: Vec<Table>,
}

impl Register {
    pub fn load(root: &Path) -> Result<Self, Refusal> {
        let config = root.join(CONFIG_DIR);
        let sources = tables(&read(&config.join("sources.toml"))?, "source")
            .into_iter()
            .filter_map(|s| Some((text(&s, "id")?.to_owned(), s)))
            .collect();
        let files = tables(&read(&config.join("validation.toml"))?, "file");
        let prereg_path = config.join("prereg.toml");
        let prereg = if prereg_path.exists() {
            tables(&read(&prereg_path)?, "entry")
        } else {
            Vec::new()
        };
        Ok(Self {
            sources,
            files,
            prereg,
        })
    }

    /// The register's answer for one file, without touching the cache.
    pub fn target(&self, source: &str, name: &str) -> Result<Target, Refusal> {
        let entry = self
            .sources
            .get(source)
            .ok_or_else(|| Refusal::UnknownSource(source.to_owned()))?;
        let usage = text(entry, "use").unwrap_or("None");
        if usage != "validation" {
            return Err(Refusal::NotValidation {
                source: source.to_owned(),
                usage: usage.to_owned(),
            });
        }
        let file = self
            .files
            .iter()
            .find(|f| text(f, "source") == Some(source) && text(f, "name") == Some(name))
            .ok_or_else(|| Refusal::UnknownFile {
                source: source.to_owned(),
                name: name.to_owned(),
            })?;
        let sha256 = text(file, "sha256")
            .filter(|s| !s.is_empty())
            .ok_or_else(|| Refusal::Unpinned {
                source: source.to_owned(),
                name: name.to_owned(),
            })?
            .to_owned();
        let class = match text(entry, "holdout") {
            Some("H") => Some(Class::H),
            Some("R") => Some(Class::R),
            _ => None,
        };
        let prereg = self
            .prereg
            .iter()
            .find(|e| {
                text(e, "source") == Some(source) && text(e, "target_sha256") == Some(&sha256)
            })
            .map(|e| Prereg {
                metric: text(e, "metric").unwrap_or_default().to_owned(),
                tolerance: text(e, "tolerance").unwrap_or_default().to_owned(),
            });
        if class == Some(Class::H) && prereg.is_none() {
            return Err(Refusal::NotPreregistered {
                source: source.to_owned(),
                name: name.to_owned(),
            });
        }
        Ok(Target {
            source: source.to_owned(),
            name: name.to_owned(),
            class,
            prereg,
            sha256,
        })
    }
}

/// The cached file of `target`, once its digest matches the pinned sha256.
pub fn open(target: &Target, cache: &Path) -> Result<PathBuf, Refusal> {
    let path = cache.join(&target.name);
    if !path.exists() {
        return Err(Refusal::NotFetched(path));
    }
    let (found, _) =
        fetch::digest(&path).map_err(|e| Refusal::Config(format!("{}: {e}", path.display())))?;
    if found != target.sha256 {
        return Err(Refusal::Digest {
            name: target.name.clone(),
            pinned: target.sha256.clone(),
            found,
        });
    }
    Ok(path)
}
