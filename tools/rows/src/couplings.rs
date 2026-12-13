//! The coupling register, `specs/COUPLINGS.md` (ADR 0080): every name in a row's Read in column
//! is a function or module of the workspace, and every name in its Test column a test that is
//! not ignored. A row whose Test cell opens with **gap** or **inert** names no test and cites the
//! issue that holds it.

use regex::Regex;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::read;

pub const COUPLINGS: &str = "specs/COUPLINGS.md";
const HEAD: &str = "| # | From → to | Pathway | State | Read in | Switch | Test |";
const CODE_DIRS: &[&str] = &["crates", "tools"];
const READ_IN: usize = 4;
const TEST: usize = 6;
const COLUMNS: usize = 7;

/// What the workspace holds under a name.
#[derive(Debug, Default)]
pub struct Code {
    /// Functions and modules.
    names: BTreeSet<String>,
    /// Test functions with no `#[ignore]`.
    tests: BTreeSet<String>,
}

static FN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:pub(?:\([^)]*\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+(\w+)")
        .unwrap()
});
static MOD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*(?:pub(?:\([^)]*\))?\s+)?mod\s+(\w+)").unwrap());
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"`([^`]+)`").unwrap());
static ISSUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"#\d+").unwrap());

impl Code {
    /// Adds the functions, modules and tests of one source file.
    pub fn add(&mut self, text: &str) {
        let (mut test, mut ignored) = (false, false);
        for line in text.lines() {
            let t = line.trim_start();
            if t.starts_with("#[test]") {
                test = true;
            } else if t.starts_with("#[ignore") {
                ignored = true;
            } else if let Some(c) = FN.captures(line) {
                let name = c[1].to_string();
                if test && !ignored {
                    self.tests.insert(name.clone());
                }
                self.names.insert(name);
                (test, ignored) = (false, false);
            } else if let Some(c) = MOD.captures(line) {
                self.names.insert(c[1].to_string());
            } else if !(t.is_empty() || t.starts_with("//") || t.starts_with("#[")) {
                (test, ignored) = (false, false);
            }
        }
    }

    fn has(&self, name: &str) -> bool {
        match name.strip_suffix('*') {
            Some(prefix) => self.names.iter().any(|n| n.starts_with(prefix)),
            None => self.names.contains(name),
        }
    }
}

/// The function a register name points at: its last path segment, without call parentheses.
fn target(name: &str) -> &str {
    let last = name.rsplit("::").next().unwrap_or(name);
    last.trim_end_matches("()")
}

/// The register's rows, as (row label, cells), from the table under [`HEAD`].
fn rows(text: &str) -> Option<Vec<(String, Vec<String>)>> {
    let mut lines = text.lines().skip_while(|l| l.trim() != HEAD);
    lines.next()?;
    Some(
        lines
            .skip(1)
            .take_while(|l| l.starts_with('|'))
            .map(|l| {
                let cells: Vec<String> = l
                    .trim()
                    .trim_matches('|')
                    .split('|')
                    .map(|c| c.trim().to_string())
                    .collect();
                (cells.first().cloned().unwrap_or_default(), cells)
            })
            .collect(),
    )
}

/// Problems with the register `text` against `code`.
pub fn check(text: &str, code: &Code) -> Vec<String> {
    let Some(rows) = rows(text) else {
        return vec![format!("{COUPLINGS}: no register table (header `{HEAD}`)")];
    };
    let mut errors = Vec::new();
    for (label, cells) in rows {
        let at = format!("{COUPLINGS} row {label}");
        if cells.len() != COLUMNS {
            errors.push(format!("{at}: {} cells, not {COLUMNS}", cells.len()));
            continue;
        }
        for c in NAME.captures_iter(&cells[READ_IN]) {
            if !code.has(target(&c[1])) {
                errors.push(format!("{at}: `{}` is no function or module", &c[1]));
            }
        }
        let tested = &cells[TEST];
        if tested.starts_with("**gap**") || tested.starts_with("**inert**") {
            if !ISSUE.is_match(tested) {
                errors.push(format!("{at}: a gap or inert row cites its issue"));
            }
            continue;
        }
        let names: Vec<&str> = NAME
            .captures_iter(tested)
            .map(|c| c.get(1).map_or("", |m| m.as_str()))
            .collect();
        if names.is_empty() {
            errors.push(format!("{at}: names no test and is not marked **gap**"));
        }
        for n in names {
            if !code.tests.contains(target(n)) {
                errors.push(format!("{at}: `{n}` is no test, or is ignored"));
            }
        }
    }
    errors
}

fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(read) = fs::read_dir(dir) else { return };
    let mut items: Vec<_> = read
        .flatten()
        .map(|e| (e.path(), e.file_type().is_ok_and(|t| t.is_dir())))
        .collect();
    items.sort();
    for (p, is_dir) in items {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if is_dir {
            if !name.starts_with("target") && !name.starts_with('.') {
                rs_files(&p, out);
            }
        } else if name.ends_with(".rs") {
            out.push(p);
        }
    }
}

/// [`check`] on the repository at `root`.
pub fn check_repo(root: &Path) -> Result<Vec<String>, String> {
    let text = read(root, COUPLINGS)?;
    let mut files = Vec::new();
    for d in CODE_DIRS {
        rs_files(&root.join(d), &mut files);
    }
    let mut code = Code::default();
    for p in &files {
        code.add(&fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?);
        if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
            code.names.insert(stem.to_string());
        }
    }
    Ok(check(&text, &code))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "\
pub fn step_with() {}
pub(crate) fn dispatch_gather() {}
mod wagegrid;
#[cfg(test)]
mod tests {
    /// A test.
    #[test]
    fn runs() {}
    #[test]
    #[ignore = \"slow\"]
    fn skipped() {}
    fn helper() {}
}
";

    fn code() -> Code {
        let mut c = Code::default();
        c.add(SRC);
        c
    }

    fn table(rows: &str) -> String {
        format!("# Register\n\n{HEAD}\n|---|---|---|---|---|---|---|\n{rows}\n\nAfter.\n")
    }

    #[test]
    fn sources_give_functions_modules_and_live_tests() {
        let c = code();
        for n in ["step_with", "dispatch_gather", "wagegrid", "runs", "helper"] {
            assert!(c.has(n), "{n}");
        }
        assert!(c.has("dispatch_*"));
        assert_eq!(c.tests, BTreeSet::from(["runs".to_string()]));
    }

    #[test]
    fn a_tested_row_passes_and_broken_names_fail() {
        let ok = table(
            "| 1 | a → b | domino | x | `pop::step_with`, `dispatch_*` | on | `runs` (x.rs) |",
        );
        assert!(check(&ok, &code()).is_empty(), "{:?}", check(&ok, &code()));
        let bad = table(
            "| 2 | a → b | domino | x | `missing` | on | `skipped`; `helper` |\n\
             | 3 | a → b | domino | x | `wagegrid` split | on | no test |",
        );
        let e = check(&bad, &code());
        assert_eq!(e.len(), 4, "{e:?}");
        assert!(e[0].contains("row 2") && e[0].contains("`missing`"));
        assert!(e[1].contains("`skipped`") && e[2].contains("`helper`"));
        assert!(e[3].contains("row 3") && e[3].contains("not marked"));
    }

    #[test]
    fn gap_and_inert_rows_cite_an_issue() {
        let t = table(
            "| 4 | a → b | domino | x | `runs` | on | **gap**: `skipped` waits (#12) |\n\
             | 5 | a → b | domino | x | `runs` | on | **inert**: no class wage |",
        );
        let e = check(&t, &code());
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(e[0].contains("row 5"));
    }

    #[test]
    fn a_missing_table_or_short_row_is_reported() {
        assert_eq!(check("no table", &code()).len(), 1);
        let e = check(&table("| 6 | a → b | x |"), &code());
        assert!(e[0].contains("3 cells"), "{e:?}");
    }
}
