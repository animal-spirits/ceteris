//! The switch register, `specs/SWITCHES.md` (ADRs 0354, 0784, 0785): every setting a run can change
//! that turns a mechanism on or off or picks between model variants, generated from the code's
//! switch surfaces ([`SURFACES`]), with its owning ADR and its ruling. A switch that is off by
//! default carries a dated issue: an open issue in a phase milestone with a due date, written as
//! the issue and the milestone's code and due date. `cargo run -p ceteris-rows -- switches`
//! rewrites the generated columns (switch, file, default) and keeps the ruled ones; `check` fails
//! a register that is stale against the code and a row without a valid ruling, so a new switch
//! fails CI until it is ruled.

use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use crate::couplings::{code_only, rs_files};
use crate::{Id, fmt_id, parse_ids, read};

pub const SWITCHES: &str = "specs/SWITCHES.md";
const HEAD: &str = "| Switch | Defined in | Default | ADR | Ruling | Issue | Due | Notes |";
const COLUMNS: usize = 8;
const GENERATED: usize = 3;
const ADR: usize = 3;
const RULING: usize = 4;
const ISSUE: usize = 5;
const DUE: usize = 6;
const NOTES: usize = 7;
/// The rulings of law 9b (ADR 0785): a dated issue, deletion by a dated issue, on by default
/// (the switch became the default), or an instrument (a nesting or attribution tool a CI run
/// exercises, never meant to be the default).
pub const RULINGS: &[&str] = &["dated", "delete", "on", "instrument"];
/// Code defaults that read as on. An `on` ruling needs one: the check cannot tell whether any
/// other default (a number, an array, an enum variant) is the switch's off position.
const ON: &[&str] = &["true", "On", "on"];
/// Where the enums a switch field may have as its type are declared.
const ENUM_DIRS: &[&str] = &["crates"];

/// Where the code declares switches.
pub enum Surface {
    /// The fields of a parameter struct whose type is `bool`, `Option<..>` or an enum of the
    /// workspace, or whose doc comment names a Section 17.2 code (`S12`); named `prefix.field`,
    /// with the default its line in the struct's `impl Default`.
    Fields {
        file: &'static str,
        ty: &'static str,
        prefix: &'static str,
    },
    /// The string arms of the first `match` in a function, a constant's value for a constant
    /// arm: the section targets, named `prefix.arm`, off unless a run switches them on or
    /// the file's `ON_BY_DEFAULT` names them.
    Arms {
        file: &'static str,
        func: &'static str,
        prefix: &'static str,
    },
    /// A mode enum, named `name`, its default the `#[default]` variant.
    Mode {
        file: &'static str,
        ty: &'static str,
        name: &'static str,
    },
}

/// The switch surfaces of the workspace.
pub const SURFACES: &[Surface] = &[
    Surface::Fields {
        file: "crates/ceteris-econ/src/params.rs",
        ty: "EconParams",
        prefix: "econ",
    },
    Surface::Fields {
        file: "crates/ceteris-trade/src/params.rs",
        ty: "TradeParams",
        prefix: "trade",
    },
    Surface::Fields {
        file: "crates/ceteris-geo/src/graph.rs",
        ty: "TransportParams",
        prefix: "transport",
    },
    Surface::Arms {
        file: "crates/ceteris-econ/src/sections.rs",
        func: "switch",
        prefix: "section",
    },
    Surface::Mode {
        file: "crates/ceteris-calibrate/src/lib.rs",
        ty: "StorageMode",
        name: "calibrate.storage",
    },
];

/// One switch found in the code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Switch {
    pub name: String,
    pub file: String,
    pub default: String,
}

static S_CODE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bS\d{2}\b").unwrap());
static FIELD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:pub(?:\([^)]*\))?\s+)?(\w+)\s*:\s*(.+?)\s*,?$").unwrap());
static PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(?:::)?(?:\w+::)*").unwrap());
static ENUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\benum\s+(\w+)").unwrap());
static STR_PAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^"(\w+)"$"#).unwrap());
static CONST_PAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Z][A-Z0-9_]*$").unwrap());
static VARIANT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\w+)\s*[,({]?").unwrap());
static ISSUE_CELL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#\d+$").unwrap());
static DUE_CELL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(P\d+[a-z]?|R) \d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])$").unwrap()
});

/// A source line: brace depth at its start and at its end (code only), and its raw text.
struct Line<'a> {
    start: usize,
    end: usize,
    raw: &'a str,
    code: String,
}

impl Line<'_> {
    /// The raw text without a trailing line comment, string literals kept.
    fn text(&self) -> &str {
        self.raw.get(..self.code.len()).unwrap_or(self.raw)
    }
}

fn lines(text: &str) -> Vec<Line<'_>> {
    let code = code_only(text);
    let mut depth = 0usize;
    let mut out = Vec::new();
    for (raw, c) in text.lines().zip(code.lines()) {
        let start = depth;
        for ch in c.chars() {
            match ch {
                '{' => depth += 1,
                '}' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
        out.push(Line {
            start,
            end: depth,
            raw,
            code: c.to_string(),
        });
    }
    out
}

/// The lines of the first block whose opening line (code only) matches `open`, after that
/// line, with their depth relative to the opening line, the closing line included.
fn block<'a>(ls: &'a [Line<'a>], open: &Regex) -> Option<Vec<(usize, &'a Line<'a>)>> {
    let i = ls
        .iter()
        .position(|l| open.is_match(&l.code) && l.end > l.start)?;
    let d = ls[i].start;
    let mut out = Vec::new();
    for l in &ls[i + 1..] {
        out.push((l.start - d, l));
        if l.end <= d {
            break;
        }
    }
    Some(out)
}

fn word(name: &str) -> String {
    regex::escape(name)
}

/// The switch fields of struct `ty` in `text`, as (field, default). Every field must sit on
/// one line (`name: Type,`), so none escapes the scan unread.
fn fields(text: &str, ty: &str, enums: &BTreeSet<String>) -> Result<Vec<(String, String)>, String> {
    let ls = lines(text);
    let open = Regex::new(&format!(r"\bstruct\s+{}\b", word(ty))).unwrap();
    let body = block(&ls, &open).ok_or_else(|| format!("no struct {ty}"))?;
    let defaults = Regex::new(&format!(r"\bimpl\s+Default\s+for\s+{}\b", word(ty))).unwrap();
    let defaults = block(&ls, &defaults).ok_or_else(|| format!("no `impl Default for {ty}`"))?;
    let mut out = Vec::new();
    let mut doc = String::new();
    for (depth, l) in body {
        if depth != 1 {
            continue;
        }
        if let Some(d) = l.raw.trim().strip_prefix("///") {
            doc.push_str(d);
            doc.push(' ');
            continue;
        }
        let t = l.code.trim();
        if t.is_empty() || t == "}" {
            continue;
        }
        if t.starts_with("#[") && t.ends_with(']') {
            continue;
        }
        let c = FIELD
            .captures(t)
            .ok_or_else(|| format!("{ty}: cannot read `{t}`; write each field on one line"))?;
        let (name, kind) = (&c[1], PATH.replace(&c[2], ""));
        let switch = kind == "bool"
            || kind.starts_with("Option<")
            || enums.contains(kind.as_ref())
            || S_CODE.is_match(&doc);
        if switch {
            let line = Regex::new(&format!(r"^{}\s*:\s*(.+?)\s*,?$", word(name))).unwrap();
            let default = defaults
                .iter()
                .find_map(|(_, d)| line.captures(d.text().trim()).map(|c| c[1].to_string()))
                .ok_or_else(|| format!("no one-line default for {ty}::{name}"))?;
            out.push((name.to_string(), default));
        }
        doc.clear();
    }
    Ok(out)
}

/// The strings of the constant `ON_BY_DEFAULT` of `text`, none where it has no such constant.
fn on_by_default(text: &str) -> Result<BTreeSet<String>, String> {
    let Some(at) = text.find("const ON_BY_DEFAULT:") else {
        return Ok(BTreeSet::new());
    };
    let list = text[at..]
        .split_once('=')
        .and_then(|(_, rest)| rest.split_once(';'))
        .ok_or("ON_BY_DEFAULT is no list")?;
    Ok(list
        .0
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_string)
        .collect())
}

/// The string targets of the first `match` in function `func` of `text`: each string or
/// string-constant alternative of each arm. Any other pattern but `_` is an error, so no
/// target escapes the scan unread.
fn arms(text: &str, func: &str) -> Result<Vec<String>, String> {
    let ls = lines(text);
    let open = Regex::new(&format!(r"\bfn\s+{}\b", word(func))).unwrap();
    let i = ls
        .iter()
        .position(|l| open.is_match(&l.code))
        .ok_or_else(|| format!("no fn {func}"))?;
    let m = ls[i..]
        .iter()
        .position(|l| {
            let c = l.code.trim();
            c.starts_with("match ") && c.ends_with('{')
        })
        .map(|j| i + j)
        .ok_or_else(|| format!("no match in fn {func}"))?;
    let d = ls[m].start;
    let mut out = Vec::new();
    // A pattern may run over several lines: lines at arm depth after an arm ends are pattern
    // text until the `=>`.
    let (mut pattern, mut at_arm) = (String::new(), true);
    for l in &ls[m + 1..] {
        let code = l.code.trim();
        if l.start == d + 1 && at_arm && !code.is_empty() {
            let Some(at) = l.code.find("=>") else {
                pattern.push_str(l.text());
                pattern.push(' ');
                continue;
            };
            pattern.push_str(&l.text()[..at]);
            for p in std::mem::take(&mut pattern)
                .split('|')
                .map(str::trim)
                .filter(|p| !p.is_empty())
            {
                if p == "_" {
                    continue;
                }
                if let Some(c) = STR_PAT.captures(p) {
                    out.push(c[1].to_string());
                    continue;
                }
                if !CONST_PAT.is_match(p) {
                    return Err(format!("arm pattern `{p}` of fn {func} is no string"));
                }
                let def = Regex::new(&format!(
                    r#"\bconst\s+{}\s*:\s*&(?:'static\s+)?str\s*=\s*"(\w+)"\s*;"#,
                    word(p)
                ))
                .unwrap();
                let v = def
                    .captures(text)
                    .ok_or_else(|| format!("arm {p} of fn {func} is no string constant"))?;
                out.push(v[1].to_string());
            }
        }
        if l.end == d + 1 && !code.is_empty() {
            at_arm = code.ends_with(',') || code.ends_with('}');
        }
        if l.end <= d {
            break;
        }
    }
    Ok(out)
}

/// The `#[default]` variant of enum `ty` in `text`.
fn mode_default(text: &str, ty: &str) -> Result<String, String> {
    let ls = lines(text);
    let open = Regex::new(&format!(r"\benum\s+{}\b", word(ty))).unwrap();
    let body = block(&ls, &open).ok_or_else(|| format!("no enum {ty}"))?;
    let mut marked = false;
    for (depth, l) in body {
        let t = l.raw.trim();
        if depth != 1 || t.starts_with("///") {
            continue;
        }
        if t == "#[default]" {
            marked = true;
        } else if marked && let Some(c) = VARIANT.captures(t) {
            return Ok(c[1].to_string());
        }
    }
    Err(format!("enum {ty} has no #[default] variant"))
}

/// The enum names declared under `dirs` of `root`.
fn enums(root: &Path) -> Result<BTreeSet<String>, String> {
    let mut files = Vec::new();
    for d in ENUM_DIRS {
        rs_files(&root.join(d), &mut files);
    }
    let mut out = BTreeSet::new();
    for p in files {
        let text = fs::read_to_string(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        for c in ENUM.captures_iter(&code_only(&text)) {
            out.insert(c[1].to_string());
        }
    }
    Ok(out)
}

/// The switches of `surfaces`, read through `source` (a repo path to its text), with a message
/// for each surface that cannot be read.
pub fn scan(
    surfaces: &[Surface],
    source: impl Fn(&str) -> Result<String, String>,
    enums: &BTreeSet<String>,
) -> (Vec<Switch>, Vec<String>) {
    let (mut out, mut errors) = (Vec::new(), Vec::new());
    for s in surfaces {
        let (file, found) = match s {
            Surface::Fields { file, ty, prefix } => (
                file,
                source(file).and_then(|t| fields(&t, ty, enums)).map(|v| {
                    v.into_iter()
                        .map(|(f, d)| (format!("{prefix}.{f}"), d))
                        .collect::<Vec<_>>()
                }),
            ),
            Surface::Arms { file, func, prefix } => (
                file,
                source(file).and_then(|t| {
                    let on = on_by_default(&t)?;
                    let default = |a: &String| if on.contains(a) { "on" } else { "off" };
                    Ok((arms(&t, func)?.into_iter())
                        .map(|a| (format!("{prefix}.{a}"), default(&a).to_string()))
                        .collect())
                }),
            ),
            Surface::Mode { file, ty, name } => (
                file,
                source(file)
                    .and_then(|t| mode_default(&t, ty))
                    .map(|d| vec![(name.to_string(), d)]),
            ),
        };
        match found {
            Ok(v) => out.extend(v.into_iter().map(|(name, default)| Switch {
                name,
                file: file.to_string(),
                default,
            })),
            Err(e) => errors.push(format!("{SWITCHES}: switch surface {file}: {e}")),
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    (out, errors)
}

fn cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|c| c.trim().to_string())
        .collect()
}

fn unquote(cell: &str) -> &str {
    cell.trim_matches('`')
}

/// The register `text` split at its table: the text through the header and separator, the
/// rows, and the text after.
fn split(text: &str) -> Option<(String, Vec<Vec<String>>, String)> {
    let mut before = String::new();
    let mut ls = text.split_inclusive('\n');
    for l in ls.by_ref() {
        before.push_str(l);
        if l.trim() == HEAD {
            break;
        }
    }
    if !before.lines().any(|l| l.trim() == HEAD) {
        return None;
    }
    before.push_str(ls.next()?);
    let mut rows = Vec::new();
    let mut after = String::new();
    for l in ls {
        if after.is_empty() && l.trim_start().starts_with('|') {
            rows.push(cells(l));
        } else {
            after.push_str(l);
        }
    }
    Some((before, rows, after))
}

/// The register `text` with its rows regenerated from `switches`: the generated cells from the
/// code, the ruled cells kept by switch name, empty for a new switch; rows of switches the code
/// no longer has are dropped.
pub fn render(text: &str, switches: &[Switch]) -> Result<String, String> {
    let (before, rows, after) =
        split(text).ok_or_else(|| format!("{SWITCHES}: no register table (header `{HEAD}`)"))?;
    let kept: BTreeMap<String, Vec<String>> = rows
        .into_iter()
        .filter(|r| r.len() == COLUMNS)
        .map(|r| (unquote(&r[0]).to_string(), r[GENERATED..].to_vec()))
        .collect();
    let mut out = before;
    for s in switches {
        for v in [&s.name, &s.file, &s.default] {
            if v.contains('|') || v.contains('`') {
                return Err(format!("{SWITCHES}: `{}` cannot go in a cell", v));
            }
        }
        let ruled = kept
            .get(&s.name)
            .cloned()
            .unwrap_or_else(|| vec![String::new(); COLUMNS - GENERATED]);
        let mut row = vec![
            format!("`{}`", s.name),
            format!("`{}`", s.file),
            format!("`{}`", s.default),
        ];
        row.extend(ruled);
        let cells: Vec<String> = row
            .iter()
            .map(|c| {
                if c.is_empty() {
                    " ".into()
                } else {
                    format!(" {c} ")
                }
            })
            .collect();
        out.push_str(&format!("|{}|\n", cells.join("|")));
    }
    out.push_str(&after);
    Ok(out)
}

fn check_ruling(at: &str, row: &[String], registered: &BTreeMap<Id, usize>) -> Vec<String> {
    let mut errors = Vec::new();
    let adr = &row[ADR];
    match adr
        .strip_prefix("ADRs ")
        .or_else(|| adr.strip_prefix("ADR "))
        .map(|ids| parse_ids(&ids.replace(" and ", ", ")))
    {
        Some(Ok(ids)) if !ids.is_empty() => {
            for id in ids {
                if !registered.contains_key(&id) {
                    errors.push(format!("{at}: ADR {} is not registered", fmt_id(id)));
                }
            }
        }
        _ => errors.push(format!("{at}: ADR cell `{adr}` names no owning ADR")),
    }
    let (ruling, issue, due) = (row[RULING].as_str(), row[ISSUE].as_str(), row[DUE].as_str());
    match ruling {
        "dated" | "delete" => {
            if !ISSUE_CELL.is_match(issue) {
                errors.push(format!("{at}: a {ruling} ruling cites one issue (`#N`)"));
            }
            if !DUE_CELL.is_match(due) {
                errors.push(format!(
                    "{at}: a {ruling} ruling gives its milestone and due date (`P9 2026-12-30`)"
                ));
            }
        }
        "on" | "instrument" => {
            if !(issue == "-" || ISSUE_CELL.is_match(issue)) || due != "-" {
                errors.push(format!(
                    "{at}: an {ruling} ruling has `-` or one issue, and no due date"
                ));
            }
            let default = unquote(&row[2]);
            if ruling == "on" && !(ON.contains(&default) || default.starts_with("Some(")) {
                errors.push(format!(
                    "{at}: ruled on, but its default `{default}` does not read as on \
                     ({}, `Some(..)`)",
                    ON.join(", ")
                ));
            }
            if ruling == "instrument" && row[NOTES].is_empty() {
                errors.push(format!("{at}: an instrument names the run that uses it"));
            }
        }
        "" => errors.push(format!(
            "{at}: no ruling; give it one of {} (ADR 0785)",
            RULINGS.join(", ")
        )),
        other => errors.push(format!(
            "{at}: ruling `{other}` is not one of {}",
            RULINGS.join(", ")
        )),
    }
    errors
}

/// Problems with the register `text` against the code's `switches`; `registered` holds the
/// registered ADR ids.
pub fn check(text: &str, switches: &[Switch], registered: &BTreeMap<Id, usize>) -> Vec<String> {
    let Some((_, rows, _)) = split(text) else {
        return vec![format!("{SWITCHES}: no register table (header `{HEAD}`)")];
    };
    let mut errors = Vec::new();
    let code: BTreeMap<&str, &Switch> = switches.iter().map(|s| (s.name.as_str(), s)).collect();
    let mut seen = BTreeSet::new();
    let mut stale = false;
    for row in &rows {
        let name = unquote(row.first().map_or("", String::as_str)).to_string();
        let at = format!("{SWITCHES} row `{name}`");
        if row.len() != COLUMNS {
            errors.push(format!("{at}: {} cells, not {COLUMNS}", row.len()));
            continue;
        }
        if !seen.insert(name.clone()) {
            errors.push(format!("{at}: listed twice"));
            continue;
        }
        match code.get(name.as_str()) {
            None => {
                stale = true;
                errors.push(format!("{at}: no such switch in the code"));
            }
            Some(s) => {
                for (cell, want, what) in
                    [(&row[1], &s.file, "file"), (&row[2], &s.default, "default")]
                {
                    if unquote(cell) != want {
                        stale = true;
                        errors.push(format!(
                            "{at}: {what} `{}`, the code says `{want}`",
                            unquote(cell)
                        ));
                    }
                }
            }
        }
        errors.extend(check_ruling(&at, row, registered));
    }
    for s in switches {
        if !seen.contains(&s.name) {
            stale = true;
            errors.push(format!(
                "{SWITCHES}: switch `{}` ({}) has no row; give it a ruling (ADR 0785)",
                s.name, s.file
            ));
        }
    }
    match render(text, switches) {
        Ok(fresh) if stale || fresh != text => errors.push(format!(
            "{SWITCHES} is stale: run `cargo run -p ceteris-rows -- switches`"
        )),
        Ok(_) => {}
        Err(e) => errors.push(e),
    }
    errors
}

fn code_switches(root: &Path) -> Result<(Vec<Switch>, Vec<String>), String> {
    let enums = enums(root)?;
    Ok(scan(SURFACES, |f| read(root, f), &enums))
}

/// [`check`] on the repository at `root`.
pub fn check_repo(root: &Path, registered: &BTreeMap<Id, usize>) -> Result<Vec<String>, String> {
    let (switches, mut errors) = code_switches(root)?;
    errors.extend(check(&read(root, SWITCHES)?, &switches, registered));
    Ok(errors)
}

/// Regenerates the register at `root`; true when it changed.
pub fn render_in_place(root: &Path) -> Result<bool, String> {
    let (switches, errors) = code_switches(root)?;
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    let text = read(root, SWITCHES)?;
    let fresh = render(&text, &switches)?;
    if fresh == text {
        return Ok(false);
    }
    fs::write(root.join(SWITCHES), fresh).map_err(|e| format!("{SWITCHES}: {e}"))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PARAMS: &str = "\
pub enum Mode {
    A,
    B,
}

pub struct Params {
    /// P01 a rate.
    pub rate: f64,
    /// A flag.
    pub flag: bool,
    pub mode: Mode,
    pub extra: Option<Vec<f64>>,
    /// S12 sourcing inertia, rho per class.
    pub rho: [f64; 5],
    /// Not a switch: a nested parameter block.
    pub nested: Nested,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            rate: 0.5,
            flag: false,
            mode: Mode::A,
            extra: None,
            rho: [1.0; 5],
            nested: Nested::default(),
        }
    }
}
";

    const SECTIONS: &str = "\
pub const ON_BY_DEFAULT: [&str; 1] = [\"re_storage\"];

pub fn switch(w: &mut W, target: &str, value: f64) -> Result<(), E> {
    let on = match value {
        0.0 => false,
        _ => true,
    };
    match name {
        \"monetary\" => {
            match on {
                \"inner\" => {}
            }
            Ok(())
        }
        // \"commented\" => {}
        RE => Ok(()),
        _ => Err(unknown()),
    }
}

pub const RE: &str = \"re_storage\";
";

    const MODE: &str = "\
#[derive(Default)]
pub enum Storage {
    #[default]
    Off,
    /// On.
    On,
}
";

    fn enums() -> BTreeSet<String> {
        ["Mode".to_string()].into()
    }

    fn surfaces() -> Vec<Surface> {
        vec![
            Surface::Fields {
                file: "params.rs",
                ty: "Params",
                prefix: "p",
            },
            Surface::Arms {
                file: "sections.rs",
                func: "switch",
                prefix: "section",
            },
            Surface::Mode {
                file: "lib.rs",
                ty: "Storage",
                name: "calibrate.storage",
            },
        ]
    }

    fn source(f: &str) -> Result<String, String> {
        Ok(match f {
            "params.rs" => PARAMS,
            "sections.rs" => SECTIONS,
            "lib.rs" => MODE,
            _ => return Err(format!("no file {f}")),
        }
        .to_string())
    }

    fn found() -> Vec<Switch> {
        let (s, e) = scan(&surfaces(), source, &enums());
        assert!(e.is_empty(), "{e:?}");
        s
    }

    #[test]
    fn scan_reads_fields_arms_and_modes() {
        let got: Vec<(String, String)> = found().into_iter().map(|s| (s.name, s.default)).collect();
        let want = [
            ("calibrate.storage", "Off"),
            ("p.extra", "None"),
            ("p.flag", "false"),
            ("p.mode", "Mode::A"),
            ("p.rho", "[1.0; 5]"),
            ("section.monetary", "off"),
            ("section.re_storage", "on"),
        ];
        assert_eq!(
            got,
            want.map(|(a, b)| (a.to_string(), b.to_string())).to_vec()
        );
    }

    #[test]
    fn a_missing_surface_or_default_is_reported() {
        let (_, e) = scan(&surfaces(), |_| Err("gone".into()), &enums());
        assert_eq!(e.len(), 3);
        let no_default = PARAMS.replace("            flag: false,\n", "");
        let (_, e) = scan(&surfaces()[..1], |_| Ok(no_default.clone()), &enums());
        assert_eq!(e.len(), 1, "{e:?}");
        assert!(e[0].contains("Params::flag"));
    }

    fn registered() -> BTreeMap<Id, usize> {
        [(91, 0), (354, 0), (580, 0)].into()
    }

    fn register(rows: &[&str]) -> String {
        let mut t = format!("# Switches\n\n{HEAD}\n|---|---|---|---|---|---|---|---|\n");
        for r in rows {
            t.push_str(r);
            t.push('\n');
        }
        t.push_str("\nAfter the table.\n");
        t
    }

    const GOOD: &[&str] = &[
        "| `calibrate.storage` | `lib.rs` | `Off` | ADR 0091 | dated | #1138 | P9 2026-12-30 | |",
        "| `p.extra` | `params.rs` | `None` | ADR 0091 | delete | #1 | P5a 2026-12-22 | |",
        "| `p.flag` | `params.rs` | `false` | ADR 0354 | instrument | - | - | nesting runs |",
        "| `p.mode` | `params.rs` | `Mode::A` | ADRs 0091 and 0354 | dated | #5 | P9 2026-12-30 | |",
        "| `p.rho` | `params.rs` | `[1.0; 5]` | ADR 0580 | dated | #2 | P5b 2026-12-23 | |",
        "| `section.monetary` | `sections.rs` | `off` | ADR 0354 | dated | #3 | R 2027-01-03 | |",
        "| `section.re_storage` | `sections.rs` | `on` | ADR 0091 | dated | #4 | P9 2026-12-30 | |",
    ];

    #[test]
    fn a_ruled_fresh_register_passes_and_renders_unchanged() {
        let text = register(GOOD);
        assert!(check(&text, &found(), &registered()).is_empty());
        assert_eq!(render(&text, &found()).unwrap(), text);
    }

    #[test]
    fn a_new_switch_has_no_row_until_ruled() {
        let text = register(&GOOD[..6]);
        let errors = check(&text, &found(), &registered());
        assert!(
            errors
                .iter()
                .any(|e| e.contains("`section.re_storage`") && e.contains("no row"))
        );
        assert!(errors.iter().any(|e| e.contains("stale")));
        let fresh = render(&text, &found()).unwrap();
        let errors = check(&fresh, &found(), &registered());
        assert_eq!(errors.len(), 2, "{errors:?}");
        assert!(errors.iter().any(|e| e.contains("names no owning ADR")));
        assert!(errors.iter().any(|e| e.contains("no ruling")));
        assert!(fresh.ends_with("\nAfter the table.\n"));
    }

    #[test]
    fn a_wrong_default_or_dropped_switch_is_stale() {
        let mut rows = GOOD.to_vec();
        rows[2] =
            "| `p.flag` | `params.rs` | `true` | ADR 0354 | instrument | - | - | nesting runs |";
        rows.push("| `p.gone` | `params.rs` | `0` | ADR 0354 | on | - | - | |");
        let errors = check(&register(&rows), &found(), &registered());
        assert!(
            errors
                .iter()
                .any(|e| e.contains("`p.flag`") && e.contains("the code says `false`"))
        );
        assert!(
            errors
                .iter()
                .any(|e| e.contains("`p.gone`") && e.contains("no such switch"))
        );
        assert!(errors.iter().any(|e| e.contains("stale")));
    }

    #[test]
    fn rulings_are_checked() {
        let mut rows = GOOD.to_vec();
        rows[0] = "| `calibrate.storage` | `lib.rs` | `Off` | ADR 0999 | dated | 1138 | P9 | |";
        rows[1] = "| `p.extra` | `params.rs` | `None` | ADR 0091 | on | - | - | |";
        rows[2] = "| `p.flag` | `params.rs` | `false` | ADR 0354 | instrument | - | - | |";
        rows[3] = "| `p.mode` | `params.rs` | `Mode::A` | ADR 0091 | maybe | - | - | |";
        let errors = check(&register(&rows), &found(), &registered());
        for want in [
            "ADR 0999 is not registered",
            "cites one issue",
            "milestone and due date",
            "`None` does not read as on",
            "names the run that uses it",
            "ruling `maybe`",
        ] {
            assert!(
                errors.iter().any(|e| e.contains(want)),
                "{want}: {errors:?}"
            );
        }
        assert_eq!(errors.len(), 6, "{errors:?}");
    }

    #[test]
    fn on_needs_a_default_that_reads_as_on() {
        let row = |default: &str| -> Vec<String> {
            ["`x`", "`f.rs`", default, "ADR 0354", "on", "-", "-", ""]
                .map(String::from)
                .to_vec()
        };
        for on in ["`true`", "`On`", "`Some(2)`"] {
            assert!(
                check_ruling("x", &row(on), &registered()).is_empty(),
                "{on}"
            );
        }
        for off in ["`false`", "`[1.0; 5]`", "`Mode::A`", "`0.0`"] {
            let e = check_ruling("x", &row(off), &registered());
            assert_eq!(e.len(), 1, "{off}: {e:?}");
            assert!(e[0].contains("does not read as on"));
        }
    }

    #[test]
    fn fields_with_comments_or_paths_are_read() {
        let text = "\
pub struct Q {
    pub noted: bool, // why
    pub opt: std::option::Option<u8>,
    pub mode: crate::m::Mode,
    pub rate: f64
}
impl Default for Q {
    fn default() -> Self {
        Self {
            noted: true, // on
            opt: None,
            mode: crate::m::Mode::B,
            rate: 0.1,
        }
    }
}
";
        let got = fields(text, "Q", &enums()).unwrap();
        let want = [
            ("noted", "true"),
            ("opt", "None"),
            ("mode", "crate::m::Mode::B"),
        ];
        assert_eq!(
            got,
            want.map(|(a, b)| (a.to_string(), b.to_string())).to_vec()
        );
    }

    #[test]
    fn a_field_over_two_lines_is_an_error() {
        let text = PARAMS.replace("pub flag: bool,", "pub flag:\n        bool,");
        let e = fields(&text, "Params", &enums()).unwrap_err();
        assert!(e.contains("cannot read `pub flag:`"), "{e}");
    }

    #[test]
    fn every_alternative_of_an_arm_is_a_target() {
        let text = SECTIONS.replace("\"monetary\" =>", "\"monetary\" | \"fx\" =>");
        assert_eq!(
            arms(&text, "switch").unwrap(),
            ["monetary", "fx", "re_storage"]
        );
        let text = SECTIONS.replace("\"monetary\" =>", "\"monetary\"\n        | \"fx\" =>");
        assert_eq!(
            arms(&text, "switch").unwrap(),
            ["monetary", "fx", "re_storage"]
        );
        let text = SECTIONS.replace("RE =>", "s if s.is_empty() =>");
        let e = arms(&text, "switch").unwrap_err();
        assert!(e.contains("`s if s.is_empty()`"), "{e}");
    }

    #[test]
    fn a_register_without_its_table_is_an_error() {
        assert_eq!(check("# Switches\n", &found(), &registered()).len(), 1);
    }
}
