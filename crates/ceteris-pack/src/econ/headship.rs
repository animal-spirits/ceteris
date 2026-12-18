//! Headship rates by country, age band and sex of the origin's population tables (RFC 0483 D6,
//! ADR 0721): households by age and sex of the reference person from UN Demographic Yearbook
//! table 50, of the census nearest the origin within five years of it (1995 to 2005 for 2000),
//! over WPP population of that year; a
//! country without one takes the population-weighted rates of the nearest group of WPP's
//! location tree that has one. The reading of the table's age and size groups, the choice among
//! a country's records and the fallback order are RFC 0497; a record with only both-sex rows
//! is RFC 0501; a record with only all-ages households is RFC 0503.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use arrow_array::{ArrayRef, BooleanArray, Float64Array, UInt8Array, UInt32Array};
use toml::{Table, Value};

use crate::read::WINDOW;
use crate::read::dyb::{Group, Row, Sex};
use crate::read::wpp::{BANDS, BySexBand, PopulationYears};

pub const TABLE: &str = "econ_headship.arrow";
/// DYB names that differ from WPP's and the areas WPP has no rows for.
pub const CONFIG: &str = include_str!("../../config/dyb_names.toml");
/// The census years read for the origin `year`: 1995 to 2005 for 2000 (ADR 0721).
pub fn years(year: i64) -> std::ops::RangeInclusive<i64> {
    year - WINDOW..=year + WINDOW
}
/// Bands below 15 have no heads (ADR 0721).
pub const FIRST_BAND: usize = 3;
/// The age the model's open band starts at.
const OPEN_AGE: u32 = 100;
/// Where an open group counts as ending when partitions are compared: above any age or size.
const OPEN_END: u32 = 1000;
/// An open or wide age group from this age on is not counted as coarse: most tables close at
/// 65 or later.
const WIDE_BELOW: u32 = 65;
/// The level of a row built from every country with a record.
pub const WORLD_LEVEL: u8 = u8::MAX;

/// A group `[lo, hi)` of ages or sizes (`hi` None when open) and its households.
pub type Span = (u32, Option<u32>, f64);
/// Rates by sex (0 male, 1 female) and band.
pub type Rates = [[f64; BANDS]; 2];

/// Lower case with single spaces: how names are compared.
fn normal(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// The name rules of `dyb_names.toml`, keyed by normalised DYB name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Names {
    /// ISO code of a DYB name WPP spells differently.
    pub alias: BTreeMap<String, String>,
    /// DYB areas with no WPP rows.
    pub skip: BTreeSet<String>,
}

pub fn parse_names(text: &str) -> Result<Names, String> {
    let table: Table = text.parse().map_err(|e| format!("dyb_names.toml: {e}"))?;
    let mut names = Names::default();
    for (name, code) in table
        .get("alias")
        .and_then(Value::as_table)
        .ok_or("dyb_names.toml: no [alias] table")?
    {
        let code = code
            .as_str()
            .filter(|c| c.len() == 3 && c.bytes().all(|b| b.is_ascii_uppercase()))
            .ok_or_else(|| format!("dyb_names.toml: alias {name} is not an ISO code"))?;
        names.alias.insert(normal(name), code.to_owned());
    }
    for name in table
        .get("skip")
        .and_then(Value::as_array)
        .ok_or("dyb_names.toml: no skip list")?
    {
        let name = name.as_str().ok_or("dyb_names.toml: skip holds text")?;
        names.skip.insert(normal(name));
    }
    Ok(names)
}

/// The disjoint groups of `spans` that cover the most, the finer set on a tie (an open group
/// counts as reaching past any closed one), ascending. A table may list "65 +" beside "65 - 69"
/// to "100 +", or "4 persons and over" beside "4 persons" to "6 persons and over".
pub fn partition(spans: &[Span]) -> Vec<Span> {
    let mut sorted = spans.to_vec();
    sorted.sort_by(|a, b| {
        (a.0, a.1.unwrap_or(u32::MAX))
            .cmp(&(b.0, b.1.unwrap_or(u32::MAX)))
            .then(a.2.total_cmp(&b.2))
    });
    let n = sorted.len();
    // best chain starting at i: (covered, groups, next)
    let mut best: Vec<(u32, usize, Option<usize>)> = vec![(0, 0, None); n];
    for i in (0..n).rev() {
        let (lo, hi, _) = sorted[i];
        let width = hi.unwrap_or(OPEN_END).saturating_sub(lo);
        let mut tail = (0, 0, None);
        if let Some(hi) = hi {
            for j in i + 1..n {
                if sorted[j].0 >= hi && (best[j].0, best[j].1) > (tail.0, tail.1) {
                    tail = (best[j].0, best[j].1, Some(j));
                }
            }
        }
        best[i] = (width + tail.0, 1 + tail.1, tail.2);
    }
    let mut at = (0..n).fold(None, |top: Option<usize>, i| match top {
        Some(t) if (best[t].0, best[t].1) >= (best[i].0, best[i].1) => Some(t),
        _ => Some(i),
    });
    let mut out = Vec::new();
    while let Some(i) = at {
        out.push(sorted[i]);
        at = best[i].2;
    }
    out
}

/// Households over contiguous age groups from 15 up, ascending, households of unknown age
/// spread in proportion.
#[derive(Debug, Clone, PartialEq)]
pub enum Heads {
    /// By sex of the reference person (0 male, 1 female).
    BySex([Vec<Span>; 2]),
    /// Reference persons of both sexes: the record has no rows by sex (RFC 0501).
    Pooled(Vec<Span>),
    /// Households of all ages only: the record has no age groups from 15 up (RFC 0503).
    AllAges(AllAges),
}

/// The all-ages households of a record without age groups from 15 up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AllAges {
    /// By sex of the reference person (0 male, 1 female).
    BySex([f64; 2]),
    /// Reference persons of both sexes.
    Pooled(f64),
}

impl Heads {
    fn spans(&self) -> impl Iterator<Item = &Span> {
        match self {
            Heads::BySex(s) => s.as_slice(),
            Heads::Pooled(s) => std::slice::from_ref(s),
            Heads::AllAges(_) => &[],
        }
        .iter()
        .flatten()
    }

    fn total(&self) -> f64 {
        match self {
            Heads::AllAges(AllAges::BySex([m, f])) => m + f,
            Heads::AllAges(AllAges::Pooled(t)) => *t,
            _ => self.spans().map(|s| s.2).sum(),
        }
    }

    /// The order kinds of record are preferred in: by age and sex, by age, all ages by sex, all
    /// ages (ADRs 0768, 0773).
    fn kind(&self) -> u8 {
        match self {
            Heads::BySex(_) => 0,
            Heads::Pooled(_) => 1,
            Heads::AllAges(AllAges::BySex(_)) => 2,
            Heads::AllAges(AllAges::Pooled(_)) => 3,
        }
    }
}

/// One record of a country: a year's table from one record type, reliability and source year.
#[derive(Debug, Clone, PartialEq)]
pub struct Series {
    pub year: i64,
    pub record: String,
    pub reliability: String,
    pub source_year: i64,
    pub heads: Heads,
}

const NO_ROWS: &str = "no rows by sex";
const NO_SIZES: &str = "no age group with every household size";
const NO_AGES: &str = "no age groups from 15 up";

/// The households of one sex and age group.
enum Cell {
    /// The "All households" row, else the size groups' best partition with the households of
    /// unknown size.
    Households(f64),
    /// Size groups that do not cover every size from one person to an open top group, and no
    /// "All households" row: the cell's count is not its households (RFC 0505).
    Partial,
    /// Households only of unknown size.
    Empty,
}

fn households(sizes: &BTreeMap<Group, f64>) -> Cell {
    if let Some(total) = sizes.get(&Group::Total) {
        return Cell::Households(*total);
    }
    let spans: Vec<Span> = sizes
        .iter()
        .filter_map(|(g, v)| match g {
            Group::Span(lo, hi) => Some((*lo, *hi, *v)),
            _ => None,
        })
        .collect();
    if spans.is_empty() {
        return Cell::Empty;
    }
    let groups = partition(&spans);
    let every_size = groups.first().is_some_and(|g| g.0 == 1)
        && groups.windows(2).all(|w| w[0].1 == Some(w[1].0))
        && groups.last().is_some_and(|g| g.1.is_none());
    if !every_size {
        return Cell::Partial;
    }
    let known: f64 = groups.iter().map(|s| s.2).sum();
    Cell::Households(known + sizes.get(&Group::Unknown).copied().unwrap_or(0.0))
}

/// One sex's age groups from 15 up: the best partition of `ages`, groups from 100 merged into
/// one, a group that starts below 15 cut to start there (its households are heads of 15 and
/// over), households of unknown age spread in proportion. An error says why the groups cannot
/// give rates.
fn age_spans(ages: &BTreeMap<Group, f64>) -> Result<Vec<Span>, &'static str> {
    let first_age = 5 * FIRST_BAND as u32;
    // coverage is scored on ages from 15, as the groups give rates (D1 A)
    let spans: Vec<Span> = ages
        .iter()
        .filter_map(|(g, v)| match g {
            Group::Span(lo, hi) if hi.is_none_or(|h| h > first_age) => {
                Some(((*lo).max(first_age), *hi, *v))
            }
            _ => None,
        })
        .collect();
    let mut out: Vec<Span> = Vec::new();
    for (lo, hi, v) in partition(&spans) {
        match out.last_mut() {
            Some(last) if lo >= OPEN_AGE && last.0 >= OPEN_AGE => {
                last.1 = hi;
                last.2 += v;
            }
            Some(last) if last.1 != Some(lo) => return Err("a gap between age groups"),
            None if lo > first_age => return Err("no age group from 15"),
            _ => out.push((lo, hi, v)),
        }
    }
    if out.is_empty() {
        return Err(NO_AGES);
    }
    let known: f64 = out.iter().map(|s| s.2).sum();
    let unknown = ages.get(&Group::Unknown).copied().unwrap_or(0.0);
    if known > 0.0 {
        for s in &mut out {
            s.2 *= (known + unknown) / known;
        }
    } else if unknown > 0.0 {
        return Err("households only of unknown age");
    }
    Ok(out)
}

/// Records by DYB country name.
pub type Records = BTreeMap<String, Vec<Series>>;

/// One sex's households: its age groups from 15 up, else its all-ages row where it has no age
/// group from 15 up (RFC 0503).
enum Ages {
    Spans(Vec<Span>),
    All(f64),
}

/// What `series` reads from table 50.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Read {
    /// The usable records of each DYB country name.
    pub records: Records,
    /// Each record that cannot give rates, with the reason.
    pub unusable: Vec<String>,
    /// Each record with groups whose size rows leave out some sizes, and how many (RFC 0505).
    pub partial: Vec<String>,
}

/// The records of table 50's `rows`. A group's size rows count only when they cover every size
/// (RFC 0505). A record with no such rows by sex is read from its both-sex rows (RFC 0501); one
/// with no age groups from 15 up from its all-ages rows (RFC 0503). Two rows for one cell of a
/// record are an error.
pub fn series(rows: &[Row]) -> Result<Read, String> {
    type Key = (String, i64, String, String, i64);
    type Cells = BTreeMap<(Sex, Group), BTreeMap<Group, f64>>;
    let mut records: BTreeMap<Key, Cells> = BTreeMap::new();
    let mut repeated = Vec::new();
    for r in rows {
        let key = (
            r.country.clone(),
            r.year,
            r.record.clone(),
            r.reliability.clone(),
            r.source_year,
        );
        let cell = records.entry(key).or_default().entry((r.sex, r.age));
        if cell.or_default().insert(r.size, r.households).is_some() {
            repeated.push(format!(
                "{} {} {} ({:?}, {:?}, {:?})",
                r.country, r.year, r.record, r.sex, r.age, r.size
            ));
        }
    }
    if !repeated.is_empty() {
        repeated.truncate(10);
        return Err(format!("table 50 repeats a cell: {}", repeated.join("; ")));
    }
    let mut read = Read::default();
    for ((country, year, record, reliability, source_year), cells) in records {
        let partial = cells
            .values()
            .filter(|sizes| matches!(households(sizes), Cell::Partial))
            .count();
        if partial > 0 {
            read.partial.push(format!(
                "{country} {year} ({record}): {partial} of {} groups",
                cells.len()
            ));
        }
        let by_sex = |sex: Sex| -> Result<Ages, &'static str> {
            // only a sex with no rows at all leaves the record to its both-sex rows (RFC 0501)
            if !cells.keys().any(|(s, _)| *s == sex) {
                return Err(NO_ROWS);
            }
            let (mut ages, mut cut, mut cut_age) = (BTreeMap::new(), false, false);
            for ((_, age), sizes) in cells.iter().filter(|((s, _), _)| *s == sex) {
                match households(sizes) {
                    Cell::Households(h) => {
                        ages.insert(*age, h);
                    }
                    Cell::Partial => {
                        cut = true;
                        cut_age |= matches!(age, Group::Span(..));
                    }
                    Cell::Empty => {}
                }
            }
            // a sex whose every group leaves out sizes is read as one with no rows (RFC 0505)
            if ages.is_empty() {
                return Err(if cut {
                    NO_SIZES
                } else {
                    "rows by sex give no households"
                });
            }
            if cut_age && ages.keys().any(|a| matches!(a, Group::Span(..))) {
                return Err("age groups that leave out sizes beside ones with every size");
            }
            match age_spans(&ages) {
                Err(NO_AGES) => ages
                    .get(&Group::Total)
                    .map(|t| Ages::All(*t))
                    .ok_or(NO_AGES),
                spans => spans.map(Ages::Spans),
            }
        };
        let heads = match (by_sex(Sex::Male), by_sex(Sex::Female)) {
            (Err(NO_ROWS | NO_SIZES), Err(NO_ROWS | NO_SIZES)) => {
                by_sex(Sex::Both).map(|both| match both {
                    Ages::Spans(s) => Heads::Pooled(s),
                    Ages::All(t) => Heads::AllAges(AllAges::Pooled(t)),
                })
            }
            (m, f) => m.and_then(|m| match (m, f?) {
                (Ages::Spans(m), Ages::Spans(f)) => Ok(Heads::BySex([m, f])),
                (Ages::All(m), Ages::All(f)) => Ok(Heads::AllAges(AllAges::BySex([m, f]))),
                _ => Err("age groups for one sex, only all ages for the other"),
            }),
        }
        .and_then(|heads| {
            if heads.total() > 0.0 {
                Ok(heads)
            } else {
                Err("no households by age from 15 up")
            }
        });
        match heads {
            Ok(heads) => read.records.entry(country).or_default().push(Series {
                year,
                record,
                reliability,
                source_year,
                heads,
            }),
            Err(why) => read
                .unusable
                .push(format!("{country} {year} ({record}): {why}")),
        }
    }
    Ok(read)
}

/// The order records are preferred in: a census before an estimate before a sample survey,
/// then the year nearest the origin `year` (the earlier on a tie), a final figure before a
/// provisional one, a de facto count before a de jure one (WPP's population is de facto), the later
/// source year.
pub fn rank(s: &Series, year: i64) -> (u8, i64, i64, u8, u8, Reverse<i64>, &str) {
    let has = |text: &str, word: &str| text.to_ascii_lowercase().contains(word);
    let class = if has(&s.record, "census") {
        0
    } else if has(&s.record, "estimate") {
        1
    } else if has(&s.record, "survey") {
        2
    } else {
        3
    };
    let reliability = if has(&s.reliability, "final") {
        0
    } else if has(&s.reliability, "provisional") {
        1
    } else {
        2
    };
    let presence = if has(&s.record, "de facto") {
        0
    } else if has(&s.record, "de jure") {
        1
    } else {
        2
    };
    (
        class,
        (s.year - year).abs(),
        s.year,
        reliability,
        presence,
        Reverse(s.source_year),
        &s.record,
    )
}

/// The share of band `a` (five years wide, the last open from 100) inside `[lo, hi)`, persons
/// spread evenly over a band's ages.
fn share(a: usize, lo: u32, hi: Option<u32>) -> f64 {
    if a == BANDS - 1 {
        return f64::from(u8::from(hi.is_none_or(|h| h > OPEN_AGE)));
    }
    let (b0, b1) = (5 * a as u32, 5 * a as u32 + 5);
    let top = hi.map_or(b1, |h| h.min(b1));
    f64::from(top.saturating_sub(lo.max(b0))) / 5.0
}

/// Each age group's households over `persons` of its ages, that rate at every band inside the
/// group and, for the last group, at every band above it; bands below 15 zero.
fn band_rates(spans: &[Span], persons: &[f64; BANDS]) -> [f64; BANDS] {
    let mut h = [0.0; BANDS];
    for (k, &(lo, hi, households)) in spans.iter().enumerate() {
        let people: f64 = (0..BANDS).map(|a| persons[a] * share(a, lo, hi)).sum();
        let rate = if people > 0.0 {
            households / people
        } else {
            0.0
        };
        let reach = if k + 1 == spans.len() { None } else { hi };
        for (a, cell) in h.iter_mut().enumerate().skip(FIRST_BAND) {
            *cell += rate * share(a, lo, reach);
        }
    }
    h
}

/// `h` clamped to [0, 1], and the number of bands clamped.
fn clamp(mut h: Rates) -> (Rates, usize) {
    let mut clamped = 0;
    for cell in h.iter_mut().flatten() {
        if *cell > 1.0 {
            *cell = 1.0;
            clamped += 1;
        }
    }
    (h, clamped)
}

/// Headship by sex and band of `series` over `persons`, WPP's population of its year: each age
/// group's households over the persons of its ages, that rate at every band inside the group
/// and, for the last group, at every band above it; bands below 15 zero; clamped to [0, 1].
/// A pooled record gives its both-sex rate, over persons of both sexes, to each sex, unclamped:
/// [`split`] clamps once the rate is split. An all-ages record gives zero rates: [`scale`]
/// gives them from a group's pattern. Also the number of bands clamped.
pub fn rates(series: &Series, persons: &BySexBand) -> (Rates, usize) {
    match &series.heads {
        Heads::AllAges(_) => ([[0.0; BANDS]; 2], 0),
        Heads::BySex(spans) => clamp([
            band_rates(&spans[0], &persons[0]),
            band_rates(&spans[1], &persons[1]),
        ]),
        Heads::Pooled(spans) => {
            let both = std::array::from_fn(|a| persons[0][a] + persons[1][a]);
            let h = band_rates(spans, &both);
            ([h, h], 0)
        }
    }
}

/// A both-sex rate `pooled` split by sex in the proportions of `pattern`, rates by sex of a
/// group of economies with records by sex: in each band `h_s = pooled * pattern_s * (P_m + P_f)
/// / (pattern_m P_m + pattern_f P_f)` over `persons` P, so the band keeps its households;
/// `pooled` for both sexes where the pattern gives no heads. Clamped to [0, 1], with the number
/// of bands clamped (RFC 0501).
pub fn split(pooled: &[f64; BANDS], pattern: &Rates, persons: &BySexBand) -> (Rates, usize) {
    let mut h = [[0.0; BANDS]; 2];
    for a in 0..BANDS {
        let people = persons[0][a] + persons[1][a];
        let heads = pattern[0][a] * persons[0][a] + pattern[1][a] * persons[1][a];
        for s in 0..2 {
            h[s][a] = if heads > 0.0 {
                pooled[a] * pattern[s][a] * people / heads
            } else {
                pooled[a]
            };
        }
    }
    clamp(h)
}

/// `pattern`, rates by sex of a group of economies with records by sex, scaled so that its
/// households over `persons` P equal the record's all-ages households `total`: by sex, `h_s =
/// pattern_s * H_s / sum_a pattern_s P_s`; for both sexes, one factor `H / sum_s sum_a
/// pattern_s P_s`; zero for a sex the pattern gives no heads. Clamped to [0, 1], with the number
/// of bands clamped (RFC 0503).
pub fn scale(total: AllAges, pattern: &Rates, persons: &BySexBand) -> (Rates, usize) {
    let heads = |s: usize| -> f64 { (0..BANDS).map(|a| pattern[s][a] * persons[s][a]).sum() };
    let over = |households: f64, heads: f64| {
        if heads > 0.0 { households / heads } else { 0.0 }
    };
    let factor = match total {
        AllAges::BySex([m, f]) => [over(m, heads(0)), over(f, heads(1))],
        AllAges::Pooled(t) => [over(t, heads(0) + heads(1)); 2],
    };
    let mut h = *pattern;
    for (row, k) in h.iter_mut().zip(factor) {
        for cell in row {
            *cell *= k;
        }
    }
    clamp(h)
}

/// One source economy's rates and the record they come from.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub h: Rates,
    pub year: i64,
    pub record: String,
    pub clamped: usize,
    /// The record has an age group that starts below 65 and is wider than five years or open,
    /// so bands inside it share a rate.
    pub wide: bool,
    /// The record has no rows by sex: its rates are split by sex in the pattern of this level
    /// of WPP's tree above it (as `CountryHeadship::level`) (RFC 0501).
    pub split: Option<u8>,
    /// The record has only all-ages households: its rates are the age and sex pattern of this
    /// level of WPP's tree above it, scaled to them (RFC 0503).
    pub scaled: Option<u8>,
}

/// The rates of every economy with a usable record.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Built {
    /// By ISO code.
    pub sources: BTreeMap<String, Source>,
    /// DYB names on the skip list that had rows.
    pub skipped: Vec<String>,
    /// Records that cannot give rates by sex, with the reason.
    pub unusable: Vec<String>,
    /// Records with groups whose size rows leave out some sizes (RFC 0505).
    pub partial: Vec<String>,
}

/// Rates by ISO code from the table's `rows`: each DYB name placed by `names`, else by WPP's
/// location names, its preferred record (`rank`, a record by sex before one without) over
/// WPP's persons of that year. A record without rows by sex is split in the sex pattern of
/// the nearest group above it in WPP's tree that holds a record by sex (RFC 0501); a record
/// with only all-ages households takes that group's pattern scaled to them (RFC 0503). A name
/// neither places nor skips is an error listing every such name. `year` is the origin.
pub fn sources(
    rows: &[Row],
    names: &Names,
    wpp: &PopulationYears,
    year: i64,
) -> Result<Built, String> {
    let wpp_names: BTreeMap<String, &String> =
        wpp.names.iter().map(|(n, c)| (normal(n), c)).collect();
    // every name is placed, whether or not its records give rates (D5)
    let mut placed: BTreeMap<&str, &String> = BTreeMap::new();
    let (mut skipped, mut unplaced) = (Vec::new(), Vec::new());
    for name in rows
        .iter()
        .map(|r| r.country.as_str())
        .collect::<BTreeSet<_>>()
    {
        let key = normal(name);
        match names.alias.get(&key).or(wpp_names.get(&key).copied()) {
            Some(code) => {
                placed.insert(name, code);
            }
            None if names.skip.contains(&key) => skipped.push(name.to_owned()),
            None => unplaced.push(format!("'{name}'")),
        }
    }
    if !unplaced.is_empty() {
        return Err(format!(
            "table 50 names with no WPP location: {}. Add each to config/dyb_names.toml, under \
             [alias] with its ISO code or in skip if WPP has no rows for it",
            unplaced.join(", ")
        ));
    }
    let Read {
        records,
        unusable,
        partial,
    } = series(rows)?;
    let mut by_code: BTreeMap<String, Vec<Series>> = BTreeMap::new();
    for (name, list) in records {
        if let Some(code) = placed.get(name.as_str()) {
            by_code.entry((*code).clone()).or_default().extend(list);
        }
    }
    let mut built = Built {
        skipped,
        unusable,
        partial,
        ..Built::default()
    };
    let mut later = Vec::new();
    for (code, list) in by_code {
        let Some(chosen) = list.iter().min_by_key(|&s| (s.heads.kind(), rank(s, year))) else {
            continue;
        };
        let persons = wpp
            .persons
            .get(&(code.clone(), chosen.year))
            .ok_or_else(|| format!("no WPP {} population for {code}", chosen.year))?;
        let (h, clamped) = rates(chosen, persons);
        let source = Source {
            h,
            year: chosen.year,
            record: chosen.record.clone(),
            clamped,
            wide: chosen
                .heads
                .spans()
                .any(|&(lo, hi, _)| lo < WIDE_BELOW && hi.is_none_or(|h| h - lo > 5)),
            split: None,
            scaled: None,
        };
        match chosen.heads {
            Heads::BySex(_) => {
                built.sources.insert(code, source);
            }
            _ => later.push((code, source, *persons, chosen.heads.clone())),
        }
    }
    if built.sources.is_empty() {
        let span = years(year);
        return Err(format!(
            "table 50 gives no country a usable record by sex in {} to {}",
            span.start(),
            span.end()
        ));
    }
    let by_sex: Vec<String> = built.sources.keys().cloned().collect();
    for (code, mut source, persons, heads) in later {
        let (level, donors) = group(&code, &by_sex, wpp);
        let pattern = mean(&donors, &built, wpp, year);
        let (h, clamped) = match heads {
            Heads::AllAges(total) => {
                source.scaled = Some(level);
                scale(total, &pattern, &persons)
            }
            _ => {
                source.split = Some(level);
                split(&source.h[0], &pattern, &persons)
            }
        };
        source.h = h;
        source.clamped = clamped;
        built.sources.insert(code, source);
    }
    Ok(built)
}

/// The nearest group above `code` in WPP's tree that holds an economy of `pool`, as its level
/// (as `CountryHeadship::level`) and those economies; every economy of `pool` at
/// `WORLD_LEVEL` where none does.
fn group<'a>(code: &str, pool: &'a [String], wpp: &PopulationYears) -> (u8, Vec<&'a String>) {
    let chain = wpp.ancestors.get(code).map_or(&[][..], Vec::as_slice);
    for (i, g) in chain.iter().enumerate() {
        let donors: Vec<&String> = pool
            .iter()
            .filter(|c| wpp.ancestors.get(*c).is_some_and(|a| a.contains(g)))
            .collect();
        if !donors.is_empty() {
            return (u8::try_from(i + 1).unwrap_or(WORLD_LEVEL - 1), donors);
        }
    }
    (WORLD_LEVEL, pool.iter().collect())
}

/// One pack country's rates.
#[derive(Debug, Clone, PartialEq)]
pub struct CountryHeadship {
    pub h: Rates,
    /// The census year, 0 on a fallback row.
    pub year: u32,
    /// 0 its own record; n the n-th group up WPP's tree (1 the subregion, 2 the region);
    /// `WORLD_LEVEL` every country with a record.
    pub level: u8,
}

/// The mean of `codes`' rates weighted by their WPP persons of the origin `year` by sex and band,
/// the plain mean where none has persons.
fn mean(codes: &[&String], built: &Built, wpp: &PopulationYears, year: i64) -> Rates {
    let mut out = [[0.0; BANDS]; 2];
    for s in 0..2 {
        for a in 0..BANDS {
            let (mut weighted, mut people, mut plain) = (0.0, 0.0, 0.0);
            for code in codes {
                let h = built.sources[*code].h[s][a];
                let n = wpp
                    .persons
                    .get(&((*code).clone(), year))
                    .map_or(0.0, |p| p[s][a]);
                weighted += h * n;
                people += n;
                plain += h;
            }
            out[s][a] = if people > 0.0 {
                weighted / people
            } else {
                plain / codes.len() as f64
            };
        }
    }
    out
}

/// One row per pack country, `parts[i]` the source economies whose WPP rows country `i` uses:
/// the population-weighted rates of its parts with a record, else those of the nearest group
/// above its most populous part in WPP's tree that holds a record, else of every record.
/// `year` is the origin, whose WPP persons weigh the rates.
pub fn rows(
    parts: &[Vec<String>],
    built: &Built,
    wpp: &PopulationYears,
    year: i64,
) -> Vec<CountryHeadship> {
    let people = |code: &String| -> f64 {
        wpp.persons
            .get(&(code.clone(), year))
            .map_or(0.0, |p| p.iter().flatten().sum())
    };
    let every: Vec<String> = built.sources.keys().cloned().collect();
    parts
        .iter()
        .map(|own| {
            let found: Vec<&String> = own
                .iter()
                .filter(|p| built.sources.contains_key(*p))
                .collect();
            let largest = |codes: &[&String]| -> Option<String> {
                codes
                    .iter()
                    .copied()
                    .fold(None, |top: Option<&String>, c| match top {
                        Some(t) if people(t) >= people(c) => Some(t),
                        _ => Some(c),
                    })
                    .cloned()
            };
            if let Some(main) = largest(&found) {
                return CountryHeadship {
                    h: mean(&found, built, wpp, year),
                    year: u32::try_from(built.sources[&main].year).unwrap_or(0),
                    level: 0,
                };
            }
            let main = largest(&own.iter().collect::<Vec<_>>()).unwrap_or_default();
            let (level, donors) = group(&main, &every, wpp);
            CountryHeadship {
                h: mean(&donors, built, wpp, year),
                year: 0,
                level,
            }
        })
        .collect()
}

/// `econ_headship.arrow`: per pack country in `econ_countries` order, band 0..20 and sex (0
/// male, 1 female), `h` households per person, `year` of the census (0 on a fallback row) and
/// `fallback`, true where the rates are a group's and not the country's own.
pub fn columns(rows: &[CountryHeadship]) -> Result<Vec<(String, ArrayRef)>, String> {
    let cells = || {
        (0..rows.len()).flat_map(|c| (0..BANDS).flat_map(move |a| (0..2).map(move |s| (c, a, s))))
    };
    let country = |c: usize| u32::try_from(c).map_err(|_| "too many countries for uint32");
    Ok(vec![
        (
            "country".into(),
            Arc::new(
                cells()
                    .map(|(c, ..)| country(c))
                    .collect::<Result<UInt32Array, _>>()?,
            ),
        ),
        (
            "band".into(),
            Arc::new(UInt8Array::from_iter_values(
                cells().map(|(_, a, _)| a as u8),
            )),
        ),
        (
            "sex".into(),
            Arc::new(UInt8Array::from_iter_values(cells().map(|(.., s)| s as u8))),
        ),
        (
            "h".into(),
            Arc::new(
                cells()
                    .map(|(c, a, s)| rows[c].h[s][a])
                    .collect::<Float64Array>(),
            ),
        ),
        (
            "year".into(),
            Arc::new(UInt32Array::from_iter_values(
                cells().map(|(c, ..)| rows[c].year),
            )),
        ),
        (
            "fallback".into(),
            Arc::new(
                cells()
                    .map(|(c, ..)| Some(rows[c].level > 0))
                    .collect::<BooleanArray>(),
            ),
        ),
    ])
}

/// One line: the economies with a record, how many are censuses, how many have age groups below
/// 65 wider than five years or open, which are split by sex in a group's pattern and which are
/// scaled from all-ages households, the pack countries by fallback level, the clamped bands, the
/// range of men's rate at 40 to 44, the skipped areas and unusable records by name, and the
/// records whose groups leave out sizes (RFC 0505).
pub fn report(rows: &[CountryHeadship], built: &Built, year: i64) -> String {
    let level = |pick: &dyn Fn(u8) -> bool| rows.iter().filter(|r| pick(r.level)).count();
    let class = |word: &str| {
        built
            .sources
            .values()
            .filter(|s| s.record.to_ascii_lowercase().contains(word))
            .count()
    };
    let window = years(year);
    let recorded = built.sources.values().map(|s| s.year);
    let wide = built.sources.values().filter(|s| s.wide).count();
    let clamped: usize = built.sources.values().map(|s| s.clamped).sum();
    let named = |level: fn(&Source) -> Option<u8>| -> Vec<String> {
        built
            .sources
            .iter()
            .filter_map(|(code, s)| Some(format!("{code} (level {})", level(s)?)))
            .collect()
    };
    let (split, scaled) = (named(|s| s.split), named(|s| s.scaled));
    let men = rows
        .iter()
        .map(|r| r.h[0][8])
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
            (lo.min(x), hi.max(x))
        });
    format!(
        "headship (DYB table 50 over WPP, {} to {}): {} economies with a record ({} census, \
         years {} to {}, {wide} with age groups wider or open below 65, {} without rows by sex \
         split in a group's pattern: {}, {} with only all-ages households scaled to a group's \
         pattern: {}), {clamped} bands clamped to 1; {} pack countries: {} \
         own, {} subregion, {} region, {} wider; men 40-44 h {:.3} to {:.3}; skipped areas: {}; \
         unusable records ({}): {}; records with groups leaving out sizes ({}): {}",
        window.start(),
        window.end(),
        built.sources.len(),
        class("census"),
        recorded.clone().min().unwrap_or(0),
        recorded.max().unwrap_or(0),
        split.len(),
        split.join(", "),
        scaled.len(),
        scaled.join(", "),
        rows.len(),
        level(&|l| l == 0),
        level(&|l| l == 1),
        level(&|l| l == 2),
        level(&|l| l > 2),
        men.0,
        men.1,
        built.skipped.join(", "),
        built.unusable.len(),
        built.unusable.join("; "),
        built.partial.len(),
        built.partial.join("; ")
    )
}
