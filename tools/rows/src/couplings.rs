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
    /// Adds the functions, modules and tests of one source file. String and comment contents are
    /// read as blank ([`code_only`]), so a fixture or a doc example declares nothing.
    pub fn add(&mut self, text: &str) {
        let (mut test, mut ignored) = (false, false);
        for line in code_only(text).lines() {
            let (attrs, rest) = attributes(line);
            test |= attrs.contains(&"#[test]");
            ignored |= attrs.iter().any(|a| a.starts_with("#[ignore"));
            if let Some(c) = FN.captures(rest) {
                let name = c[1].to_string();
                if test && !ignored {
                    self.tests.insert(name.clone());
                }
                self.names.insert(name);
                (test, ignored) = (false, false);
            } else if let Some(c) = MOD.captures(rest) {
                self.names.insert(c[1].to_string());
            } else if !rest.trim().is_empty() {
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

/// The outer attributes that open `line`, and the rest of the line after them.
fn attributes(line: &str) -> (Vec<&str>, &str) {
    let mut attrs = Vec::new();
    let mut rest = line.trim_start();
    while rest.starts_with("#[") {
        let mut depth = 0;
        let Some(end) = rest.char_indices().find_map(|(i, ch)| {
            match ch {
                '[' => depth += 1,
                ']' => depth -= 1,
                _ => {}
            }
            (depth == 0 && ch == ']').then_some(i)
        }) else {
            break;
        };
        attrs.push(&rest[..=end]);
        rest = rest[end + 1..].trim_start();
    }
    (attrs, rest)
}

/// `text` with the contents of comments and string and char literals blanked, line breaks
/// kept, so only code is matched. Handles nested block comments, escapes and raw strings.
pub(crate) fn code_only(text: &str) -> String {
    let b = text.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    let blank = |out: &mut Vec<u8>, c: u8| out.push(if c == b'\n' { c } else { b' ' });
    while i < b.len() {
        let c = b[i];
        if c == b'/' && b.get(i + 1) == Some(&b'/') {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if c == b'/' && b.get(i + 1) == Some(&b'*') {
            let mut depth = 0;
            while i < b.len() {
                if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
                    depth += 1;
                    i += 2;
                } else if b[i] == b'*' && b.get(i + 1) == Some(&b'/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    blank(&mut out, b[i]);
                    i += 1;
                }
            }
        } else if c == b'r' && matches!(b.get(i + 1), Some(b'"' | b'#')) && raw_start(b, i) {
            let hashes = b[i + 1..].iter().take_while(|&&h| h == b'#').count();
            if b.get(i + 1 + hashes) != Some(&b'"') {
                out.push(c);
                i += 1;
                continue;
            }
            out.push(b'"');
            i += 2 + hashes;
            while i < b.len() {
                if b[i] == b'"'
                    && b[i + 1..]
                        .iter()
                        .take(hashes)
                        .filter(|&&h| h == b'#')
                        .count()
                        == hashes
                {
                    i += 1 + hashes;
                    break;
                }
                blank(&mut out, b[i]);
                i += 1;
            }
            out.push(b'"');
        } else if c == b'"' {
            out.push(c);
            i += 1;
            while i < b.len() && b[i] != b'"' {
                if b[i] == b'\\' {
                    blank(&mut out, b[i]);
                    i += 1;
                }
                if i < b.len() {
                    blank(&mut out, b[i]);
                    i += 1;
                }
            }
            out.push(b'"');
            i += 1;
        } else if c == b'\'' && char_literal(b, i) {
            out.push(c);
            i += 1;
            while i < b.len() && b[i] != b'\'' {
                if b[i] == b'\\' {
                    i += 1;
                }
                i += 1;
            }
            out.push(b'\'');
            i += 1;
        } else {
            out.push(c);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn ident_before(b: &[u8], i: usize) -> bool {
    i > 0 && (b[i - 1].is_ascii_alphanumeric() || b[i - 1] == b'_')
}

/// Whether the `r` at `i` starts a raw string: alone, or after a `b` or `c` prefix.
fn raw_start(b: &[u8], i: usize) -> bool {
    !ident_before(b, i) || (matches!(b[i - 1], b'b' | b'c') && !ident_before(b, i - 1))
}

/// Whether the quote at `i` opens a char literal rather than a lifetime or label.
fn char_literal(b: &[u8], i: usize) -> bool {
    match b.get(i + 1) {
        Some(b'\\') => true,
        Some(&lead) => {
            let width = match lead {
                0xF0.. => 4,
                0xE0.. => 3,
                0xC0.. => 2,
                _ => 1,
            };
            b.get(i + 1 + width) == Some(&b'\'')
        }
        None => false,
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
            .take_while(|l| l.trim_start().starts_with('|'))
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

pub(crate) fn rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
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

    #[test]
    fn a_test_ignored_on_its_own_line_is_not_live() {
        let mut c = Code::default();
        c.add("#[test] #[ignore = \"slow\"]\nfn parked() {}\n#[test] fn inline() {}\n");
        assert!(c.has("parked") && c.has("inline"));
        assert_eq!(c.tests, BTreeSet::from(["inline".to_string()]));
    }

    #[test]
    fn strings_and_comments_declare_nothing() {
        let mut c = Code::default();
        c.add(concat!(
            "const S: &str = \"\\\npub fn in_string() {}\n\";\n",
            "const R: &str = r#\"\nfn in_raw() {}\n\"#;\n",
            "/* fn in_block() {}\n /* nested */ fn still_in() {} */\n",
            "// fn in_line() {}\n",
            "fn real<'a>(x: &'a str) -> char { let _ = x; '\"' }\n",
            "fn after() {}\n",
        ));
        assert_eq!(
            c.names,
            BTreeSet::from(["after".to_string(), "real".to_string()])
        );
    }

    #[test]
    fn raw_byte_and_c_strings_end_where_rust_ends_them() {
        let mut c = Code::default();
        c.add(concat!(
            "const B: &[u8] = br#\"\"\"#;\nfn real() {}\n",
            "const C: &core::ffi::CStr = cr#\"\nfn in_c() {}\n\"#;\nfn after() {}\n",
            "fn bar(r: &str) -> &str { r }\n",
        ));
        assert_eq!(
            c.names,
            BTreeSet::from(["after".into(), "bar".into(), "real".into()])
        );
    }

    #[test]
    fn an_indented_row_is_still_read() {
        let t = table(
            "| 7 | a → b | domino | x | `runs` | on | `runs` |\n  | 8 | a → b | domino | x | `gone` | on | `runs` |",
        );
        let e = check(&t, &code());
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(e[0].contains("row 8"));
    }
}
