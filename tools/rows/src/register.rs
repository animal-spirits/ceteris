//! The degrees-of-freedom register, spec 17.1: every P code has a row or is listed as having
//! none, every row has a kind, a dof and a scope, and the free behavioural dof in 1.0 stay
//! within the count line's ceiling (RFC 0387).

use regex::Regex;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

use crate::{SPEC_DIR, md_files, read};

pub const REGISTER: &str = "spec/17-degrees-of-freedom-register.md";
pub const KINDS: &[&str] = &["free", "literature", "data", "numerical", "scenario"];
pub const SCOPES: &[&str] = &["1.0", "1.1", "1.x", "2.0", "held"];
/// The scope the cap binds.
pub const CAPPED: &str = "1.0";
const COLUMNS: usize = 9;
const END: &str = "### 17.2";
const WITHOUT: &str = "**Codes without a row.**";

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub code: String,
    pub number: u32,
    pub module: String,
    pub kind: String,
    pub dof: u32,
    pub scope: String,
}

static ROW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\|\s*P(\d+)[a-z]?\s*\|").unwrap());
static MENTION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bP(\d{2,3})[a-z]?\b").unwrap());
static LISTED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\bP(\d+)(?:\s+to\s+P(\d+))?\b").unwrap());
static COUNT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"Free behavioural degrees of freedom in 1\.0: (\d+) \(cap (\d+), ceiling (\d+)\)")
        .unwrap()
});

/// Table cells, splitting on `|` but not on an escaped `\|`.
fn cells(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cell = String::new();
    let mut escaped = false;
    for ch in line.trim().chars() {
        if ch == '|' && !escaped {
            out.push(cell.trim().to_string());
            cell.clear();
        } else {
            cell.push(ch);
        }
        escaped = ch == '\\';
    }
    out.push(cell.trim().to_string());
    // The leading and trailing pipes leave an empty first and last cell.
    out.into_iter()
        .skip(1)
        .collect::<Vec<_>>()
        .split_last()
        .map(|(_, rest)| rest.to_vec())
        .unwrap_or_default()
}

/// The rows of 17.1, with a message for each malformed row.
pub fn parse(text: &str) -> (Vec<Param>, Vec<String>) {
    let mut params = Vec::new();
    let mut errors = Vec::new();
    for (ln, line) in text
        .lines()
        .enumerate()
        .take_while(|(_, l)| !l.starts_with(END))
    {
        let Some(c) = ROW.captures(line) else {
            continue;
        };
        let at = format!("{REGISTER}:{}", ln + 1);
        let cs = cells(line);
        if cs.len() != COLUMNS {
            errors.push(format!("{at}: {} cells, want {COLUMNS}", cs.len()));
            continue;
        }
        let (kind, scope) = (cs[6].clone(), cs[8].clone());
        if !KINDS.contains(&kind.as_str()) {
            errors.push(format!("{at}: kind {kind:?} is not one of {KINDS:?}"));
        }
        if !SCOPES.contains(&scope.as_str()) {
            errors.push(format!("{at}: scope {scope:?} is not one of {SCOPES:?}"));
        }
        let Ok(dof) = cs[7].parse::<u32>() else {
            errors.push(format!("{at}: dof {:?} is not a count", cs[7]));
            continue;
        };
        if (kind == "free") != (dof > 0) {
            errors.push(format!(
                "{at}: a free row has dof 1 or more, any other row 0"
            ));
        }
        params.push(Param {
            code: cs[0].clone(),
            number: c[1].parse().unwrap(),
            module: cs[2].clone(),
            kind,
            dof,
            scope,
        });
    }
    (params, errors)
}

/// Most codes the line of codes without a row may list, ranges included.
pub const MAX_WITHOUT: usize = 10_000;

/// Codes the register lists as having no row ("P60 to P63, P65").
pub fn without(text: &str) -> Result<BTreeSet<u32>, String> {
    let Some(line) = text.lines().find(|l| l.starts_with(WITHOUT)) else {
        return Ok(BTreeSet::new());
    };
    let too_many = || format!("{REGISTER}: {WITHOUT} lists more than {MAX_WITHOUT} codes");
    let number = |s: &str| {
        s.parse::<u32>()
            .map_err(|_| format!("{REGISTER}: {WITHOUT} names P{s}, past any code"))
    };
    let mut out = BTreeSet::new();
    for c in LISTED.captures_iter(line) {
        let a = number(&c[1])?;
        let b = c.get(2).map_or(Ok(a), |m| number(m.as_str()))?;
        if a <= b && u64::from(b - a) + 1 > (MAX_WITHOUT - out.len()) as u64 {
            return Err(too_many());
        }
        out.extend(a..=b);
    }
    Ok(out)
}

/// Code numbers of two or more digits mentioned in `text` (phases are P0 to P10, unpadded).
pub fn mentions(text: &str, into: &mut BTreeSet<u32>) {
    into.extend(
        MENTION
            .captures_iter(text)
            .map(|c| c[1].parse::<u32>().unwrap()),
    );
}

pub fn free_dof(params: &[Param], scope: &str) -> u32 {
    params
        .iter()
        .filter(|p| p.kind == "free" && p.scope == scope)
        .map(|p| p.dof)
        .sum()
}

/// Free dof by scope.
pub fn totals(params: &[Param]) -> BTreeMap<&str, u32> {
    SCOPES.iter().map(|s| (*s, free_dof(params, s))).collect()
}

pub fn check(text: &str, mentioned: &BTreeSet<u32>) -> Vec<String> {
    let (params, mut errors) = parse(text);
    let rows: BTreeSet<u32> = params.iter().map(|p| p.number).collect();
    let none = without(text).unwrap_or_else(|e| {
        errors.push(e);
        BTreeSet::new()
    });
    for n in rows.intersection(&none) {
        errors.push(format!(
            "{REGISTER}: P{n:02} has a row and is listed without one"
        ));
    }
    for n in mentioned.difference(&rows).filter(|n| !none.contains(n)) {
        errors.push(format!(
            "{REGISTER}: P{n:02} is used in the spec but has no row in 17.1 and is not listed under {WITHOUT}"
        ));
    }
    let count = free_dof(&params, CAPPED);
    match COUNT.captures(text) {
        None => errors.push(format!(
            "{REGISTER}: no count line ({COUNT:?})",
            COUNT = COUNT.as_str()
        )),
        Some(c) => {
            let [stated, cap, ceiling] = [1, 2, 3].map(|i| c[i].parse::<u32>().unwrap());
            if stated != count {
                errors.push(format!(
                    "{REGISTER}: the count line says {stated}, the table sums to {count}"
                ));
            }
            if count > ceiling {
                errors.push(format!(
                    "{REGISTER}: {count} free dof in 1.0 exceed the ceiling {ceiling} (cap {cap})"
                ));
            }
            if ceiling < cap || (count <= cap && ceiling != cap) {
                errors.push(format!(
                    "{REGISTER}: the ceiling {ceiling} is the cap {cap} once the count is within it, and never below it"
                ));
            }
        }
    }
    errors
}

pub fn check_repo(root: &Path) -> Result<Vec<String>, String> {
    let mut mentioned = BTreeSet::new();
    for f in md_files(root, SPEC_DIR) {
        mentions(&read(root, &f)?, &mut mentioned);
    }
    Ok(check(&read(root, REGISTER)?, &mentioned))
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "| ID | Parameter | Module | Prior | Id | Class | Kind | dof | Scope |\n";

    fn doc(rows: &str, count: &str) -> String {
        format!(
            "{HEAD}{rows}\n{WITHOUT} P60 to P62 and P65.\n\nFree behavioural degrees of freedom in 1.0: {count}.\n\n{END} Switches\n| P99 | not a row |"
        )
    }

    const ROWS: &str = "| P01 | theta | Trade | 5 classes | PPML | Literature | literature | 0 | 1.0 |\n\
| P02 | cover | Markets | 1 \\| 6 | volatility | Free | free | 10 | 1.0 |\n\
| P03a | kappa | Markets | 0.05 | volatility | Free | free | 1 | 1.0 |\n\
| P23 | contest | Politics | 1 | outcomes | Free | free | 4 | 2.0 |";

    fn mentioned(text: &str) -> BTreeSet<u32> {
        let mut m = BTreeSet::new();
        mentions(text, &mut m);
        m
    }

    #[test]
    fn rows_parse_with_escaped_pipes() {
        let (p, e) = parse(&doc(ROWS, "11 (cap 60, ceiling 60)"));
        assert!(e.is_empty(), "{e:?}");
        assert_eq!(p.len(), 4, "17.2 is not read");
        assert_eq!(p[1].dof, 10);
        assert_eq!(p[2].code, "P03a");
        assert_eq!(free_dof(&p, "1.0"), 11);
        assert_eq!(totals(&p)["2.0"], 4);
        assert_eq!(
            without(&doc(ROWS, "")).unwrap(),
            BTreeSet::from([60, 61, 62, 65])
        );
    }

    #[test]
    fn an_oversized_list_of_codes_without_a_row_is_an_error() {
        let huge = format!("{HEAD}{ROWS}\n{WITHOUT} P1 to P4294967295.\n");
        assert!(without(&huge).unwrap_err().contains("more than"));
        let past = format!("{HEAD}{ROWS}\n{WITHOUT} P99999999999.\n");
        assert!(without(&past).is_err());
        assert!(
            check(&huge, &BTreeSet::new())
                .iter()
                .any(|e| e.contains("more than"))
        );
    }

    #[test]
    fn a_consistent_register_passes() {
        let text = doc(ROWS, "11 (cap 60, ceiling 60)");
        assert!(check(&text, &mentioned("P01 P02 P60 phase P5 P10")).len() == 1);
        assert!(check(&text, &mentioned("P01 P02 P60 P65 phase P5")).is_empty());
    }

    #[test]
    fn unlisted_codes_and_bad_cells_fail() {
        let text = doc(ROWS, "11 (cap 60, ceiling 60)");
        let e = check(&text, &mentioned("P01 P77"));
        assert_eq!(e.len(), 1);
        assert!(e[0].contains("P77"));
        let bad = doc(
            "| P01 | a | b | c | d | e | guess | 0 | 1.0 |\n| P02 | a | b | c | d | e | free | 0 | 3.0 |\n| P04 | a | b | c | d | e | data | 2 | 1.0 |\n| P05 | short |",
            "0 (cap 60, ceiling 60)",
        );
        let e = check(&bad, &BTreeSet::new());
        assert_eq!(e.len(), 5, "{e:?}");
        let both = doc(
            &format!("{ROWS}\n| P60 | a | b | c | d | e | data | 0 | 1.0 |"),
            "11 (cap 60, ceiling 60)",
        );
        assert_eq!(check(&both, &BTreeSet::new()).len(), 1);
    }

    #[test]
    fn the_count_line_binds() {
        let m = BTreeSet::new();
        assert!(
            !check(&doc(ROWS, "12 (cap 60, ceiling 60)"), &m).is_empty(),
            "stale count"
        );
        assert!(
            !check(&doc(ROWS, "11 (cap 10, ceiling 10)"), &m).is_empty(),
            "above the ceiling"
        );
        assert!(
            check(&doc(ROWS, "11 (cap 10, ceiling 11)"), &m).is_empty(),
            "within a ceiling above the cap"
        );
        assert!(
            !check(&doc(ROWS, "11 (cap 60, ceiling 70)"), &m).is_empty(),
            "ceiling left above a met cap"
        );
        assert!(
            !check(&doc(ROWS, "11 (cap 10, ceiling 9)"), &m).is_empty(),
            "ceiling below the cap"
        );
        assert!(!check(&doc(ROWS, "no line"), &m).is_empty());
    }
}
