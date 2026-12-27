//! UN Demographic Yearbook table 50 from UNdata (`un-dyb`, RFC 0492, ADR 0741): households by
//! age and sex of the reference person and by size of household, one row per country, year,
//! age group, sex, size, record type and reliability. The file is the owner's scrape of the
//! record view, pinned in `fetch.toml` as a manual entry.

use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

use csv::StringRecord;

use super::{Csv, cell, err, float, int};
use crate::fetch;

pub const TABLE50: &str = "UNdata_DYB_table50_households.csv";
/// The file is 11.6 MB; a revision several times larger is refused.
const MAX_BYTES: u64 = 256 * 1024 * 1024;
/// The eleven columns, in the file's order.
pub const COLUMNS: [&str; 11] = [
    "Country or Area",
    "Year",
    "Area",
    "Age of head of household or other reference member",
    "Sex of reference person",
    "Household size",
    "Record Type",
    "Reliability",
    "Source Year",
    "Value",
    "Value Footnotes",
];

/// An age or size group of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// Every age, or all households.
    Total,
    /// Age or size not stated.
    Unknown,
    /// `[lo, hi)` in years or persons; `hi` is None for an open group ("65 +", "6 persons and
    /// over").
    Span(u32, Option<u32>),
}

/// The sex of the reference person.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sex {
    Both,
    Male,
    Female,
}

/// One row of the table.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub country: String,
    pub year: i64,
    pub age: Group,
    pub sex: Sex,
    pub size: Group,
    pub record: String,
    pub reliability: String,
    pub source_year: i64,
    /// Households.
    pub households: f64,
}

/// The leading integer of `text` and what follows it.
fn leading(text: &str) -> Option<(u32, &str)> {
    let end = text
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(text.len());
    Some((text[..end].parse().ok()?, text[end..].trim()))
}

fn open_ended(rest: &str) -> bool {
    matches!(
        rest.to_ascii_lowercase().as_str(),
        "+" | "and over" | "and more" | "or more" | "and above"
    )
}

/// An age label: "Total", "Unknown", "15 - 19", "15-19", "65 +", "85 and over", "Under 20",
/// "Less than 15", a single year "17", each with or without "years". None for any other text.
pub fn age(label: &str) -> Option<Group> {
    let lower = label.trim().to_ascii_lowercase();
    let t = lower
        .trim_end_matches("years")
        .trim_end_matches("year")
        .trim();
    match t {
        "total" | "all ages" => return Some(Group::Total),
        "unknown" | "not stated" | "unknown age" => return Some(Group::Unknown),
        _ => {}
    }
    for prefix in ["under", "less than"] {
        if let Some(rest) = t.strip_prefix(prefix) {
            let (hi, tail) = leading(rest.trim())?;
            return (tail.is_empty() && hi > 0).then_some(Group::Span(0, Some(hi)));
        }
    }
    let (lo, rest) = leading(t)?;
    if rest.is_empty() {
        return Some(Group::Span(lo, Some(lo.checked_add(1)?)));
    }
    if open_ended(rest) {
        return Some(Group::Span(lo, None));
    }
    let rest = rest
        .strip_prefix('-')
        .or_else(|| rest.strip_prefix('\u{2013}'))
        .or_else(|| rest.strip_prefix("to"))?
        .trim();
    let (hi, tail) = leading(rest)?;
    (tail.is_empty() && hi >= lo).then_some(Group::Span(lo, Some(hi.checked_add(1)?)))
}

/// A household-size label: "All households" or "Total", "Unknown size" or "Unknown",
/// "1 person", "2 persons", "6 persons and over", "4+". None for any other text.
pub fn size(label: &str) -> Option<Group> {
    let lower = label.trim().to_ascii_lowercase();
    match lower.as_str() {
        "total" | "all households" => return Some(Group::Total),
        "unknown" | "unknown size" | "not stated" => return Some(Group::Unknown),
        _ => {}
    }
    let (n, rest) = leading(&lower)?;
    if n == 0 {
        return None;
    }
    let rest = rest
        .strip_prefix("persons")
        .or_else(|| rest.strip_prefix("person"))
        .unwrap_or(rest)
        .trim();
    if rest.is_empty() {
        Some(Group::Span(n, Some(n.checked_add(1)?)))
    } else if open_ended(rest) {
        Some(Group::Span(n, None))
    } else {
        None
    }
}

fn sex(label: &str) -> Option<Sex> {
    match label.trim().to_ascii_lowercase().as_str() {
        "total" | "both sexes" => Some(Sex::Both),
        "male" => Some(Sex::Male),
        "female" => Some(Sex::Female),
        _ => None,
    }
}

/// The rows of the years `years` whose `Area` is "Total". A missing column, an age, sex or size
/// label the parsers do not know, or a value that is not a finite non-negative number is an
/// error naming it; unknown labels are listed together.
pub fn read_table50(path: &Path, years: std::ops::RangeInclusive<i64>) -> Result<Vec<Row>, String> {
    let file = File::open(path).map_err(|e| err(path, e))?;
    let mut csv = Csv::new_bounded(BufReader::new(file), path, MAX_BYTES)?;
    let [
        country,
        year,
        area,
        age_c,
        sex_c,
        size_c,
        record,
        reliability,
        source,
        value,
        _,
    ] = {
        let mut cols = [0; COLUMNS.len()];
        for (c, name) in cols.iter_mut().zip(COLUMNS) {
            *c = csv.col(name)?;
        }
        cols
    };
    let origin = path.display().to_string();
    let mut out = Vec::new();
    let mut unknown: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut row = StringRecord::new();
    let mut line = 1usize;
    while csv.next(&mut row)? {
        line += 1;
        let y = int(cell(&row, year), &origin).map_err(|e| format!("{e} (row {line})"))?;
        if !years.contains(&y) || !cell(&row, area).trim().eq_ignore_ascii_case("total") {
            continue;
        }
        let labels = (
            age(cell(&row, age_c)),
            sex(cell(&row, sex_c)),
            size(cell(&row, size_c)),
        );
        let (Some(a), Some(s), Some(z)) = labels else {
            for (bad, kind, col) in [
                (labels.0.is_none(), "age", age_c),
                (labels.1.is_none(), "sex", sex_c),
                (labels.2.is_none(), "household size", size_c),
            ] {
                if bad {
                    unknown.insert(format!("{kind} '{}'", cell(&row, col)));
                }
            }
            continue;
        };
        let households =
            float(cell(&row, value), &origin).map_err(|e| format!("{e} (row {line})"))?;
        if !households.is_finite() || households < 0.0 {
            return Err(format!("{origin}: row {line}: {households} households"));
        }
        // A blank source year sorts last among revisions.
        let source_year = int(cell(&row, source), &origin).unwrap_or(0);
        out.push(Row {
            country: cell(&row, country).trim().to_owned(),
            year: y,
            age: a,
            sex: s,
            size: z,
            record: cell(&row, record).trim().to_owned(),
            reliability: cell(&row, reliability).trim().to_owned(),
            source_year,
            households,
        });
    }
    if !unknown.is_empty() {
        return Err(format!(
            "{origin}: labels the reader does not know: {}",
            unknown.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
    Ok(out)
}

/// The cached table, checked against its pin in `entries` (`fetch.toml`): an error that says how
/// to get the file when it is absent, and one that gives both digests when it is another file.
pub fn verified(entries: &[fetch::Entry], cache: &crate::cache::Cache) -> Result<PathBuf, String> {
    let entry = entries
        .iter()
        .find(|e| e.name == TABLE50)
        .ok_or_else(|| format!("fetch.toml has no entry for {TABLE50}"))?;
    let (Some(sha256), Some(bytes)) = (&entry.sha256, entry.bytes) else {
        return Err(format!("{TABLE50}: the fetch.toml entry has no pin"));
    };
    let path = cache.open(TABLE50)?;
    if !path.exists() {
        return Err(format!(
            "{}: the headship table (econ_headship) needs UN Demographic Yearbook table 50 and \
             the file is not in the cache. It is a manual entry of fetch.toml ({bytes} bytes, \
             sha256 {sha256}): copy the pinned file there, or scrape it again with `python3 \
             scripts/scrape_undata_dyb50.py {}` from {}",
            path.display(),
            path.display(),
            entry.url
        ));
    }
    let (got, size) = fetch::digest(&path).map_err(|e| err(&path, e))?;
    if &got != sha256 || size != bytes {
        return Err(format!(
            "{}: not the pinned file: sha256 {got} ({size} bytes), fetch.toml pins {sha256} \
             ({bytes} bytes). UNdata may have revised table 50: review the new file before \
             pinning it (RFC 0492)",
            path.display()
        ));
    }
    Ok(path)
}
