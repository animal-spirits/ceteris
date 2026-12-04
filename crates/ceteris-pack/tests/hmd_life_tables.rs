//! HMD (#502, RFC 0425): the held-out P4 demography validation source. Its file is read here
//! only, never by the pack build or calibration; its `validation.toml` entry has `read_by` naming
//! this file. With the file in the cache the readers check each population's period life tables
//! (both sexes, male, female), population on 1 January and births against their own definitions
//! and report the 2000 figures; the comparison with the run follows when the population section
//! is wired, with pass criteria fixed by RFC before the first scored run (#982).

mod common;

use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;

use ceteris_pack::{fetch, sources};

/// The owner's all-statistics download from mortality.org (manual: the site has a login).
const FILE: &str = "hmd_statistics_20261111.zip";
/// Period life tables, 1-year ages by 1-year periods, both sexes, male and female: every
/// population in one table each.
const LIFE_TABLES: [&str; 3] = [
    "lt_both/bltper_1x1/bltper_1x1.txt",
    "lt_male/mltper_1x1/mltper_1x1.txt",
    "lt_female/fltper_1x1/fltper_1x1.txt",
];
/// Population on 1 January by single age and sex.
const POPULATION: &str = "population/Population/Population.txt";
/// Live births a year by sex.
const BIRTHS: &str = "births/Births/Births.txt";
/// The members read, in the order [`members`] returns them.
const READ: [&str; 5] = [
    LIFE_TABLES[0],
    LIFE_TABLES[1],
    LIFE_TABLES[2],
    POPULATION,
    BIRTHS,
];

/// One row of a combined table: the year as printed (a population table marks a territorial
/// change with a year ending in + or -), the age where the table has one (the open interval 110+
/// as 110), and the named columns in the order asked.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    year: String,
    age: Option<u32>,
    v: Vec<f64>,
}

/// The rows of a combined table, by population (its first column): lines before the one whose
/// first field is `PopName` are titles; columns are found by name; a row with a missing value
/// (".") is skipped.
fn columns(text: &str, aged: bool, names: &[&str]) -> Result<BTreeMap<String, Vec<Line>>, String> {
    let mut lines = text.lines().map(str::split_whitespace);
    let header: Vec<&str> = lines
        .by_ref()
        .find_map(|mut f| (f.next() == Some("PopName")).then(|| f.collect()))
        .ok_or("no header line starting with PopName")?;
    let column = |name: &str| {
        header
            .iter()
            .position(|&h| h == name)
            .map(|i| i + 1)
            .ok_or(format!("no column {name}"))
    };
    let year = column("Year")?;
    let age = if aged { Some(column("Age")?) } else { None };
    let cols = names
        .iter()
        .map(|n| column(n))
        .collect::<Result<Vec<_>, _>>()?;
    let mut tables: BTreeMap<String, Vec<Line>> = BTreeMap::new();
    for fields in lines {
        let f: Vec<&str> = fields.collect();
        if f.is_empty() || f.contains(&".") {
            continue;
        }
        let field = |i: usize| f.get(i).copied().ok_or(format!("short row {f:?}"));
        let age = match age {
            Some(i) => {
                let a = field(i)?;
                Some(
                    a.trim_end_matches('+')
                        .parse()
                        .map_err(|_| format!("bad age {a}"))?,
                )
            }
            None => None,
        };
        let v = cols
            .iter()
            .map(|&i| {
                let s = field(i)?;
                s.parse().map_err(|_| format!("bad number {s} in {f:?}"))
            })
            .collect::<Result<Vec<f64>, String>>()?;
        tables.entry(f[0].to_owned()).or_default().push(Line {
            year: field(year)?.to_owned(),
            age,
            v,
        });
    }
    Ok(tables)
}

/// One life-table row: year, age (the open interval 110+ as 110), q(x), l(x), T(x), e(x).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Row {
    year: u32,
    age: u32,
    qx: f64,
    lx: f64,
    tx: f64,
    ex: f64,
}

/// The life tables of a combined table, by population.
fn parse(text: &str) -> Result<BTreeMap<String, Vec<Row>>, String> {
    columns(text, true, &["qx", "lx", "Tx", "ex"])?
        .into_iter()
        .map(|(pop, lines)| {
            let rows = lines
                .into_iter()
                .map(|l| {
                    let year = l.year.parse().map_err(|_| format!("bad year {}", l.year))?;
                    let age = l.age.ok_or("no age")?;
                    let [qx, lx, tx, ex] = l.v[..] else {
                        unreachable!("four columns asked")
                    };
                    Ok(Row {
                        year,
                        age,
                        qx,
                        lx,
                        tx,
                        ex,
                    })
                })
                .collect::<Result<Vec<_>, String>>()?;
            Ok((pop, rows))
        })
        .collect()
}

/// Why a table breaks its own definitions, or None: q(x) in [0, 1], radix l(0) = 100,000, l(x)
/// not rising with age, and e(x) = T(x) / l(x) to the rounding of the printed figures.
fn violation(rows: &[Row]) -> Option<String> {
    let mut by_year: BTreeMap<u32, Vec<&Row>> = BTreeMap::new();
    for r in rows {
        by_year.entry(r.year).or_default().push(r);
    }
    for (year, table) in by_year {
        if table.first().map(|r| (r.age, r.lx)) != Some((0, 100_000.0)) {
            return Some(format!("{year}: does not open at age 0 with l(0) = 100000"));
        }
        for pair in table.windows(2) {
            if pair[1].lx > pair[0].lx {
                return Some(format!("{year}: l({}) rises", pair[1].age));
            }
        }
        for r in &table {
            // e(x) printed to 0.01, T(x) and l(x) to whole persons
            let printed = 0.005 + 0.5 * (1.0 + r.ex) / r.lx;
            if !(0.0..=1.0).contains(&r.qx) || (r.lx > 0.0 && (r.tx / r.lx - r.ex).abs() > printed)
            {
                return Some(format!("{year} age {}: {r:?}", r.age));
            }
        }
    }
    None
}

/// Why a table of counts by sex (columns Female, Male, Total) breaks its own definitions, or
/// None: no count below zero, and Total = Female + Male to the rounding of three figures printed
/// to 0.01.
fn sex_violation(lines: &[Line]) -> Option<String> {
    lines.iter().find_map(|l| {
        let [f, m, t] = l.v[..] else {
            return Some(format!("{} age {:?}: {:?}", l.year, l.age, l.v));
        };
        (f < 0.0 || m < 0.0 || (f + m - t).abs() > 0.015 + 1e-12 * t)
            .then(|| format!("{} age {:?}: {:?}", l.year, l.age, l.v))
    })
}

/// The sum of the count columns of `lines` in `year`, by column.
fn year_total(lines: &[Line], year: &str) -> Option<Vec<f64>> {
    let mut rows = lines.iter().filter(|l| l.year == year).peekable();
    rows.peek()?;
    Some(rows.fold(vec![0.0; 3], |mut s, l| {
        for (s, v) in s.iter_mut().zip(&l.v) {
            *s += v;
        }
        s
    }))
}

const SAMPLE: &str = "Life tables (period 1x1), Total \tLast modified: 11 Nov 2026; Methods Protocol: v6 (2017) \n\n\
PopName    Year          Age         mx       qx    ax      lx      dx      Lx       Tx     ex\n\
AUS        2000           0      0.005263 0.005239  0.13  100000     524   99546  7930000  79.30\n\
AUS        2000           1      0.000300 0.000300  0.50   99476      30   99461  7830454  78.72\n\
AUS        2000         110+     .        .         .         .       .       .        .      .\n\
CHE        2000           0      0.004900 0.004880  0.10  100000     488   99561  7998000  79.98\n";

const POPULATION_SAMPLE: &str = "Population size (1-year age groups) \tLast modified: 11 Nov 2026\n\n\
PopName  Year      Age       Female        Male        Total\n\
AUS      2000        0    123456.00   130000.50    253456.50\n\
AUS      2000      110+       3.20        0.80          4.00\n\
EST      1959-       0     10000.00    10500.00     20500.00\n\
EST      1959+       0     10001.00    10500.00     20501.00\n";

const BIRTHS_SAMPLE: &str = "Births (1x1) \tLast modified: 11 Nov 2026\n\n\
PopName  Year     Female       Male       Total\n\
AUS      2000     121000     128000     249000\n\
CHE      2000      38000      40000      78000\n";

#[test]
fn reader_parses_a_table_and_its_check_names_a_planted_error() {
    let tables = parse(SAMPLE).unwrap();
    assert_eq!(tables.keys().collect::<Vec<_>>(), ["AUS", "CHE"]);
    assert_eq!(tables["CHE"][0].ex, 79.98);
    let rows = tables["AUS"].clone();
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[1].year, rows[1].age, rows[1].lx), (2000, 1, 99_476.0));
    assert_eq!(violation(&rows), None);
    let mut bad = rows.clone();
    bad[1].ex = 80.0;
    assert!(violation(&bad).unwrap().contains("age 1"));
    let mut bad = rows.clone();
    bad[1].lx = 100_001.0;
    assert!(violation(&bad).is_some());
    let mut bad = rows;
    bad[0].qx = 1.5;
    assert!(violation(&bad).is_some());
    assert!(parse("no header\n1 2 3\n").is_err());
    assert_eq!(
        parse("Year Age 110+\n").unwrap_err(),
        "no header line starting with PopName"
    );
}

/// RFC 0425 D1: population on 1 January and births parse by population, keep a territorial
/// change's two years apart, and their check names a planted error.
#[test]
fn counts_by_sex_parse_and_their_check_names_a_planted_error() {
    let sexes = ["Female", "Male", "Total"];
    let pop = columns(POPULATION_SAMPLE, true, &sexes).unwrap();
    assert_eq!(pop.keys().collect::<Vec<_>>(), ["AUS", "EST"]);
    assert_eq!(pop["AUS"][1].age, Some(110));
    let years: Vec<&str> = pop["EST"].iter().map(|l| l.year.as_str()).collect();
    assert_eq!(years, ["1959-", "1959+"]);
    assert_eq!(year_total(&pop["AUS"], "2000").unwrap()[2], 253_460.5);
    assert_eq!(year_total(&pop["AUS"], "2001"), None);
    for lines in pop.values() {
        assert_eq!(sex_violation(lines), None);
    }
    let births = columns(BIRTHS_SAMPLE, false, &sexes).unwrap();
    assert_eq!(births["CHE"][0].age, None);
    assert_eq!(births["CHE"][0].v, [38_000.0, 40_000.0, 78_000.0]);
    assert_eq!(sex_violation(&births["AUS"]), None);
    let mut bad = births["AUS"].clone();
    bad[0].v[2] = 249_001.0;
    assert!(sex_violation(&bad).unwrap().contains("2000"));
    let mut bad = pop["AUS"].clone();
    bad[1].v[1] = -0.8;
    assert!(sex_violation(&bad).is_some());
    assert_eq!(
        columns(BIRTHS_SAMPLE, true, &sexes).unwrap_err(),
        "no column Age"
    );
}

/// The held-out rule of RFC 0314 for HMD: a report-only validation source, absent from the pack
/// build; once its file is listed, only this test reads it. The manifest check holds for the whole
/// repository.
#[test]
fn hmd_never_feeds_calibration() {
    let root = sources::workspace_root();
    assert!(!sources::pack_sources(&root).unwrap().contains("hmd"));
    for e in fetch::validation_entries(&root).unwrap() {
        assert_eq!(e.source == "hmd", e.name == FILE, "{e:?}");
    }
    let problems = sources::problems(&root, None).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    let manifest =
        std::fs::read_to_string(root.join(sources::CONFIG_DIR).join("sources.toml")).unwrap();
    let entry = manifest
        .split("[[source]]")
        .find(|b| b.contains("id = \"hmd\""))
        .unwrap();
    assert!(entry.contains("use = \"validation\"") && entry.contains("holdout = \"R\""));
}

/// The text of each member of [`READ`], in that order, from the cached zip; None without it.
fn members() -> Option<Vec<String>> {
    let path = common::cached(FILE)?;
    let mut zip = zip::ZipArchive::new(File::open(path).unwrap()).unwrap();
    let mut text = vec![None; READ.len()];
    for i in 0..zip.len() {
        let mut member = zip.by_index(i).unwrap();
        let name = member.name().unwrap().into_owned();
        if let Some(k) = READ.iter().position(|&n| n == name) {
            let mut t = String::new();
            member.read_to_string(&mut t).unwrap();
            text[k] = Some(t);
        }
    }
    Some(
        text.into_iter()
            .zip(READ)
            .map(|(t, n)| t.unwrap_or_else(|| panic!("no {n} in {FILE}")))
            .collect(),
    )
}

/// With the file in the cache: every population's period table, both sexes, male and female,
/// parses and keeps its definitions; e0 in 2000 is reported per population and sex.
#[test]
fn cached_life_tables_keep_their_definitions() {
    let Some(text) = members() else {
        return;
    };
    for (name, text) in LIFE_TABLES.iter().zip(&text) {
        let tables = parse(text).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(!tables.is_empty(), "no populations in {name}");
        let mut e0 = Vec::new();
        for (pop, rows) in &tables {
            if let Some(v) = violation(rows) {
                panic!("{name} {pop}: {v}");
            }
            if let Some(r) = rows.iter().find(|r| r.year == 2000 && r.age == 0) {
                e0.push(format!("{pop} {:.2}", r.ex));
            }
        }
        eprintln!(
            "HMD {name} e0 in 2000 ({} of {} populations): {}",
            e0.len(),
            tables.len(),
            e0.join(", ")
        );
    }
}

/// With the file in the cache: population on 1 January and births parse and keep their
/// definitions; the 2000 population, births and sex ratio at birth are reported per population.
#[test]
fn cached_population_and_births_keep_their_definitions() {
    let Some(text) = members() else {
        return;
    };
    let sexes = ["Female", "Male", "Total"];
    let pop = columns(&text[3], true, &sexes).unwrap_or_else(|e| panic!("{POPULATION}: {e}"));
    let births = columns(&text[4], false, &sexes).unwrap_or_else(|e| panic!("{BIRTHS}: {e}"));
    assert!(!pop.is_empty() && !births.is_empty());
    let mut report = Vec::new();
    for (name, table) in [(POPULATION, &pop), (BIRTHS, &births)] {
        for (p, lines) in table {
            if let Some(v) = sex_violation(lines) {
                panic!("{name} {p}: {v}");
            }
        }
    }
    for (p, lines) in &pop {
        let (Some(n), Some(b)) = (
            year_total(lines, "2000"),
            births.get(p).and_then(|l| year_total(l, "2000")),
        ) else {
            continue;
        };
        report.push(format!(
            "{p} pop {:.0} births {:.0} per 1,000 on 1 January {:.2} SRB {:.3}",
            n[2],
            b[2],
            1000.0 * b[2] / n[2],
            b[1] / b[0]
        ));
    }
    eprintln!(
        "HMD 2000 ({} of {} populations): {}",
        report.len(),
        pop.len(),
        report.join("; ")
    );
}
