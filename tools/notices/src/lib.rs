//! Third-party notices for a release (ADR 0217, #790): every crate a shipped binary links, with
//! its licence expression and the licence and notice files its package carries, generated from
//! `cargo metadata`, never typed. Identical texts are printed once.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub licence: String,
    pub repository: String,
    /// `(file name, text)` of each licence or notice file in the package root.
    pub files: Vec<(String, String)>,
}

const PREFIXES: [&str; 6] = [
    "LICENSE",
    "LICENCE",
    "COPYING",
    "NOTICE",
    "UNLICENSE",
    "COPYRIGHT",
];

/// The registry packages reachable from the workspace members of one `cargo metadata` document
/// through normal (linked) dependencies on any target; build and dev dependencies are not
/// shipped. Licence files are read beside each package's manifest.
pub fn packages(metadata: &Value) -> Result<Vec<Package>, String> {
    let by_id: BTreeMap<&str, &Value> = metadata["packages"]
        .as_array()
        .ok_or("metadata: no packages")?
        .iter()
        .filter_map(|p| Some((p["id"].as_str()?, p)))
        .collect();
    let nodes: BTreeMap<&str, &Value> = metadata["resolve"]["nodes"]
        .as_array()
        .ok_or("metadata: no resolve graph")?
        .iter()
        .filter_map(|n| Some((n["id"].as_str()?, n)))
        .collect();
    let mut seen = BTreeSet::new();
    let mut stack: Vec<&str> = metadata["workspace_members"]
        .as_array()
        .ok_or("metadata: no workspace members")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    while let Some(id) = stack.pop() {
        if !seen.insert(id) {
            continue;
        }
        let Some(node) = nodes.get(id) else { continue };
        for dep in node["deps"].as_array().into_iter().flatten() {
            let linked = dep["dep_kinds"]
                .as_array()
                .into_iter()
                .flatten()
                .any(|k| k["kind"].is_null());
            if let (true, Some(pkg)) = (linked, dep["pkg"].as_str()) {
                stack.push(pkg);
            }
        }
    }
    let mut out = Vec::new();
    for id in seen {
        let p = by_id
            .get(id)
            .ok_or_else(|| format!("metadata: unknown package {id}"))?;
        if p["source"].is_null() {
            continue;
        }
        let s = |k: &str| p[k].as_str().unwrap_or("").to_string();
        let dir = Path::new(p["manifest_path"].as_str().unwrap_or(""))
            .parent()
            .ok_or_else(|| format!("{id}: no manifest path"))?;
        out.push(Package {
            name: s("name"),
            version: s("version"),
            licence: p["license"]
                .as_str()
                .or(p["license_file"].as_str())
                .unwrap_or("unstated")
                .to_string(),
            repository: s("repository"),
            files: licence_files(dir)?,
        });
    }
    out.sort();
    Ok(out)
}

fn licence_files(dir: &Path) -> Result<Vec<(String, String)>, String> {
    let mut files = Vec::new();
    for e in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let e = e.map_err(|e| e.to_string())?;
        let name = e.file_name().to_string_lossy().into_owned();
        let upper = name.to_uppercase();
        if e.path().is_file() && PREFIXES.iter().any(|p| upper.starts_with(p)) {
            let bytes = fs::read(e.path()).map_err(|err| format!("{name}: {err}"))?;
            files.push((name, String::from_utf8_lossy(&bytes).into_owned()));
        }
    }
    files.sort();
    Ok(files)
}

/// Standard texts for packages that ship no licence file, in the order the project prefers when
/// a package offers a choice (Slint's royalty-free licence is the one the project uses).
pub const TEXTS: [(&str, &str); 4] = [
    ("MIT", include_str!("../texts/MIT.txt")),
    ("Apache-2.0", include_str!("../texts/Apache-2.0.txt")),
    ("BSL-1.0", include_str!("../texts/BSL-1.0.txt")),
    (
        "LicenseRef-Slint-Royalty-free-2.0",
        include_str!("../texts/LicenseRef-Slint-Royalty-free-2.0.md"),
    ),
];

/// The licences whose standard texts cover `expr`: every id of an `AND`, the first preferred id
/// of an `OR` (or of cargo's older `A/B`); `None` when a text is missing or the expression mixes
/// the two.
pub fn standard(expr: &str) -> Option<Vec<&'static str>> {
    if expr.contains(" AND ") && (expr.contains(" OR ") || expr.contains('/')) {
        return None;
    }
    let ids = |e: &str| -> Vec<String> {
        e.split(|c: char| c.is_whitespace() || "()/".contains(c))
            .filter(|t| !t.is_empty() && !["OR", "AND", "WITH"].contains(t))
            .map(str::to_owned)
            .collect()
    };
    if expr.contains(" AND ") {
        ids(expr)
            .iter()
            .map(|id| TEXTS.iter().find(|(t, _)| t == id).map(|(t, _)| *t))
            .collect()
    } else {
        let offered = ids(expr);
        TEXTS
            .iter()
            .find(|(t, _)| offered.iter().any(|o| o == t))
            .map(|(t, _)| vec![*t])
    }
}

/// The notices file: a header, `extra` texts (fonts and the like), one line per package, each
/// distinct licence text once with the packages that carry it, and a standard text for the
/// packages that ship none. Fails when such a package's licence has no standard text here.
pub fn render(packages: &[Package], extra: &[(String, String)]) -> Result<String, String> {
    let mut s = String::from(
        "Third-party software in Ceteris Paribus\n\n\
         Generated by tools/notices from cargo metadata at release time; do not edit. Each \
         package keeps its own licence. Where a package offers a choice of licences, the \
         project uses a permissive one, except Slint (slint, i-slint-*), which it uses under \
         the Slint Royalty-free Desktop, Mobile and Web Applications Licence 2.0 (ADRs 0088, \
         0217); the About screen carries AboutSlint.\n",
    );
    for (label, text) in extra {
        let _ = write!(s, "\n==== {label}\n\n{}\n", text.trim_end());
    }
    let _ = writeln!(s, "\n==== Packages ({})\n", packages.len());
    for p in packages {
        let _ = writeln!(
            s,
            "{} {}: {} {}",
            p.name, p.version, p.licence, p.repository
        );
    }
    let mut texts: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for p in packages {
        for (file, text) in &p.files {
            texts
                .entry(text.trim())
                .or_default()
                .push(format!("{} {} ({file})", p.name, p.version));
        }
    }
    let mut bare: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for p in packages.iter().filter(|p| p.files.is_empty()) {
        let ids = standard(&p.licence).ok_or_else(|| {
            format!(
                "{} {} ships no licence file and {} has no standard text in tools/notices/texts",
                p.name, p.version, p.licence
            )
        })?;
        for id in ids {
            bare.entry(id)
                .or_default()
                .push(format!("{} {}", p.name, p.version));
        }
    }
    let mut texts: Vec<(Vec<String>, &str)> = texts.into_iter().map(|(t, w)| (w, t)).collect();
    texts.sort();
    for (who, text) in texts {
        let _ = write!(s, "\n==== {}\n\n{text}\n", who.join(", "));
    }
    for (id, who) in bare {
        let text = TEXTS.iter().find(|(t, _)| *t == id).map_or("", |(_, x)| x);
        let _ = write!(
            s,
            "\n==== {id}, standard text (the copyright holders are each package's authors): {}\n\n{}\n",
            who.join(", "),
            text.trim()
        );
    }
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn metadata(root: &Path) -> Value {
        let pkg = |name: &str, dir: &str, source: Value| {
            let d = root.join(dir);
            fs::create_dir_all(&d).unwrap();
            json!({
                "id": name, "name": name, "version": "1.0.0", "license": "MIT",
                "repository": format!("https://example.org/{name}"), "source": source,
                "manifest_path": d.join("Cargo.toml"),
            })
        };
        let reg = json!("registry+https://github.com/rust-lang/crates.io-index");
        let packages = json!([
            pkg("app", "app", Value::Null),
            pkg("linked", "linked", reg.clone()),
            pkg("twin", "twin", reg.clone()),
            pkg("builder", "builder", reg.clone()),
            pkg("tester", "tester", reg),
        ]);
        fs::write(root.join("linked/LICENSE-MIT"), "MIT text\n").unwrap();
        fs::write(root.join("twin/LICENSE"), "MIT text").unwrap();
        fs::write(root.join("builder/LICENSE"), "build only").unwrap();
        let dep = |pkg: &str, kind: Value| json!({"pkg": pkg, "dep_kinds": [{"kind": kind}]});
        json!({
            "packages": packages,
            "workspace_members": ["app"],
            "resolve": {"nodes": [
                {"id": "app", "deps": [
                    dep("linked", Value::Null), dep("builder", json!("build")),
                    dep("tester", json!("dev")),
                ]},
                {"id": "linked", "deps": [dep("twin", Value::Null)]},
                {"id": "twin", "deps": []},
                {"id": "builder", "deps": []},
                {"id": "tester", "deps": []},
            ]},
        })
    }

    #[test]
    fn only_linked_registry_packages_are_listed() {
        let dir = tempfile::tempdir().unwrap();
        let names: Vec<String> = packages(&metadata(dir.path()))
            .unwrap()
            .into_iter()
            .map(|p| p.name)
            .collect();
        assert_eq!(names, ["linked", "twin"]);
    }

    #[test]
    fn identical_texts_print_once_with_every_package_that_carries_them() {
        let dir = tempfile::tempdir().unwrap();
        let out = render(
            &packages(&metadata(dir.path())).unwrap(),
            &[("Font".into(), "OFL".into())],
        )
        .unwrap();
        assert_eq!(out.matches("MIT text").count(), 1);
        assert!(out.contains("linked 1.0.0 (LICENSE-MIT), twin 1.0.0 (LICENSE)"));
        assert!(out.contains("==== Font\n\nOFL"));
        assert!(!out.contains("build only"));
    }

    #[test]
    fn a_package_without_files_gets_its_preferred_standard_text() {
        assert_eq!(standard("Zlib OR Apache-2.0 OR MIT"), Some(vec!["MIT"]));
        assert_eq!(standard("Apache-2.0/MIT"), Some(vec!["MIT"]));
        assert_eq!(
            standard("GPL-3.0-only OR LicenseRef-Slint-Royalty-free-2.0"),
            Some(vec!["LicenseRef-Slint-Royalty-free-2.0"])
        );
        assert_eq!(standard("(MIT OR Apache-2.0) AND BSL-1.0"), None);
        assert_eq!(
            standard("Apache-2.0 AND BSL-1.0"),
            Some(vec!["Apache-2.0", "BSL-1.0"])
        );
        assert_eq!(standard("Zlib"), None);
        let bare = Package {
            name: "bare".into(),
            version: "1.0.0".into(),
            licence: "Zlib".into(),
            repository: String::new(),
            files: Vec::new(),
        };
        assert!(render(&[bare], &[]).unwrap_err().contains("bare 1.0.0"));
    }
}
