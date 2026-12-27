//! UN Demographic Yearbook table 50 and the headship rates built from it (RFC 0483 D6, ADR
//! 0721; RFC 0497; RFC 0501; RFC 0503).

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use arrow_array::{Array, BooleanArray, Float64Array, UInt8Array, UInt32Array};
use ceteris_pack::econ::headship::{
    self, AllAges, Built, CONFIG, CountryHeadship, FIRST_BAND, Heads, Names, Series, Span,
    WORLD_LEVEL,
};
use ceteris_pack::fetch::{self, Entry};
use ceteris_pack::read::dyb::{self, COLUMNS, Group, Row, Sex, TABLE50};
use ceteris_pack::read::natural_earth::{ADMIN0, read_codes};
use ceteris_pack::read::people::parts;
use ceteris_pack::read::wpp::{BANDS, POPULATION, PopulationYears, read_population_years};
use common::{cached, pack_table, strings};
use proptest::prelude::*;

/// The origin year of the fixtures and of the 2000 pack.
const ORIGIN: i64 = 2000;

const DE_JURE: &str = "Census - de jure - complete tabulation";
const DE_FACTO: &str = "Census - de facto - complete tabulation";
const FINAL: &str = "Final figure, complete";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/dyb_table50_fixture.csv")
}

fn fixture_rows() -> Vec<Row> {
    dyb::read_table50(&fixture(), headship::years(ORIGIN)).unwrap()
}

/// 1,000 persons per sex and band in every country and year, Betaland 3,000 in 2000. Alphaland,
/// Betaland and Deltaland share subregion 10, Gammaland and Etaland are in 20, all in region 1;
/// the United Kingdom and Epsilon are in region 2; Zeta has no rows.
fn wpp() -> PopulationYears {
    let mut out = PopulationYears::default();
    for (name, code, chain) in [
        ("Alphaland", "ALP", [10, 1, 900]),
        ("Betaland", "BET", [10, 1, 900]),
        ("Gammaland", "GAM", [20, 1, 900]),
        ("Deltaland", "DEL", [10, 1, 900]),
        ("United Kingdom", "GBR", [30, 2, 900]),
        ("Epsilon", "EPS", [40, 2, 900]),
        ("Etaland", "ETA", [20, 1, 900]),
    ] {
        out.names.insert(name.into(), code.into());
        out.ancestors.insert(code.into(), chain.to_vec());
        for year in headship::years(ORIGIN) {
            let n = if code == "BET" && year == 2000 {
                3000.0
            } else {
                1000.0
            };
            out.persons.insert((code.into(), year), [[n; BANDS]; 2]);
        }
    }
    out
}

fn names() -> Names {
    headship::parse_names(CONFIG).unwrap()
}

fn built() -> Built {
    headship::sources(&fixture_rows(), &names(), &wpp(), ORIGIN).unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-12
}

fn write_csv(dir: &Path, header: &str, lines: &[&str]) -> PathBuf {
    let path = dir.join(TABLE50);
    let text: String = std::iter::once(header)
        .chain(lines.iter().copied())
        .map(|l| format!("{l}\n"))
        .collect();
    fs::write(&path, text).unwrap();
    path
}

#[test]
fn age_and_size_labels_parse_in_every_scheme() {
    for (label, want) in [
        ("Total", Group::Total),
        ("Unknown", Group::Unknown),
        ("15 - 19", Group::Span(15, Some(20))),
        ("15-24", Group::Span(15, Some(25))),
        ("0 - 14", Group::Span(0, Some(15))),
        ("65 +", Group::Span(65, None)),
        ("100+", Group::Span(100, None)),
        ("85 and over", Group::Span(85, None)),
        ("Under 20", Group::Span(0, Some(20))),
        ("Less than 15 years", Group::Span(0, Some(15))),
        ("17", Group::Span(17, Some(18))),
        (" 25 - 34 years ", Group::Span(25, Some(35))),
    ] {
        assert_eq!(dyb::age(label), Some(want), "{label}");
    }
    for bad in ["", "15 - ", "old", "19 - 15", "15 - 19 x"] {
        assert_eq!(dyb::age(bad), None, "{bad}");
    }
    for (label, want) in [
        ("All households", Group::Total),
        ("Total", Group::Total),
        ("Unknown size", Group::Unknown),
        ("1 person", Group::Span(1, Some(2))),
        ("2 persons", Group::Span(2, Some(3))),
        ("6 persons and over", Group::Span(6, None)),
        ("4 persons and over", Group::Span(4, None)),
        ("10+", Group::Span(10, None)),
    ] {
        assert_eq!(dyb::size(label), Some(want), "{label}");
    }
    for bad in ["", "0 persons", "many", "2 rooms"] {
        assert_eq!(dyb::size(bad), None, "{bad}");
    }
}

#[test]
fn a_label_whose_end_does_not_fit_is_rejected() {
    assert_eq!(dyb::age("4294967295"), None);
    assert_eq!(dyb::age("15 - 4294967295"), None);
    assert_eq!(dyb::size("4294967295 persons"), None);
    assert_eq!(dyb::age("15 - 19"), Some(Group::Span(15, Some(20))));
}

#[test]
fn the_reader_keeps_total_area_rows_of_the_window() {
    let rows = fixture_rows();
    // 57 rows: one urban row and two of 2011 are left out
    assert_eq!(rows.len(), 54);
    assert!(
        rows.iter()
            .all(|r| headship::years(ORIGIN).contains(&r.year))
    );
    let first = &rows[0];
    assert_eq!(
        (first.country.as_str(), first.year, first.age, first.sex),
        ("Alphaland", 2000, Group::Total, Sex::Both)
    );
    assert_eq!((first.size, first.households), (Group::Total, 13247.0));
    assert_eq!(
        (first.record.as_str(), first.reliability.as_str()),
        (DE_JURE, FINAL)
    );
    assert_eq!(first.source_year, 2003);
    let sizes: Vec<Group> = rows
        .iter()
        .filter(|r| r.country == "Betaland" && r.year == 1999 && r.sex == Sex::Male)
        .map(|r| r.size)
        .collect();
    assert!(sizes.contains(&Group::Span(5, None)) && sizes.contains(&Group::Unknown));
}

#[test]
fn the_reader_names_a_missing_column_unknown_labels_and_bad_values() {
    let dir = tempfile::tempdir().unwrap();
    let header = COLUMNS.map(|c| format!("\"{c}\"")).join(",");
    let row = |age: &str, sex: &str, size: &str, value: &str| {
        format!(
            "\"X\",\"2000\",\"Total\",\"{age}\",\"{sex}\",\"{size}\",\"{DE_JURE}\",\"{FINAL}\",\"2003\",\"{value}\",\"\""
        )
    };
    let short = header.replace(",\"Reliability\"", "");
    let err = dyb::read_table50(&write_csv(dir.path(), &short, &[]), headship::years(ORIGIN))
        .unwrap_err();
    assert!(err.contains("no column Reliability"), "{err}");

    let lines = [
        row("15 - 19", "Male", "All households", "5"),
        row("young", "Male", "All households", "5"),
        row("15 - 19", "Other", "2 rooms", "5"),
    ];
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    let err = dyb::read_table50(
        &write_csv(dir.path(), &header, &lines),
        headship::years(ORIGIN),
    )
    .unwrap_err();
    for part in ["age 'young'", "sex 'Other'", "household size '2 rooms'"] {
        assert!(err.contains(part), "{err}");
    }

    for value in ["-3", "many", ""] {
        let line = row("15 - 19", "Male", "All households", value);
        let err = dyb::read_table50(
            &write_csv(dir.path(), &header, &[&line]),
            headship::years(ORIGIN),
        )
        .unwrap_err();
        assert!(err.contains("row 2") || err.contains("float"), "{err}");
    }
    // a label outside the window is not read, so it cannot stop the build
    let old = row("young", "Male", "All households", "5").replace("\"2000\"", "\"2015\"");
    let rows = dyb::read_table50(
        &write_csv(dir.path(), &header, &[&old]),
        headship::years(ORIGIN),
    )
    .unwrap();
    assert!(rows.is_empty());
}

#[test]
fn the_pin_check_names_a_missing_file_and_a_different_one() {
    let dir = tempfile::tempdir().unwrap();
    let (sha256, bytes) = fetch::digest(&fixture()).unwrap();
    let entry = |sha256: &str, bytes: u64| Entry {
        source: "un-dyb".into(),
        name: TABLE50.into(),
        sha256: Some(sha256.into()),
        bytes: Some(bytes),
        url: "https://example.org/table50".into(),
        mirror: None,
        optional: false,
        manual: true,
    };
    let pinned = [entry(&sha256, bytes)];
    let err = dyb::verified(&pinned, &ceteris_pack::cache::Cache::fixture(dir.path())).unwrap_err();
    for part in [
        "not in the cache",
        "econ_headship",
        "scrape_undata_dyb50.py",
        &sha256,
    ] {
        assert!(err.contains(part), "{err}");
    }
    fs::copy(fixture(), dir.path().join(TABLE50)).unwrap();
    assert_eq!(
        dyb::verified(&pinned, &ceteris_pack::cache::Cache::fixture(dir.path())).unwrap(),
        dir.path().join(TABLE50)
    );
    let other = "0".repeat(64);
    let err = dyb::verified(
        &[entry(&other, bytes)],
        &ceteris_pack::cache::Cache::fixture(dir.path()),
    )
    .unwrap_err();
    assert!(
        err.contains("not the pinned file") && err.contains(&sha256) && err.contains(&other),
        "{err}"
    );
    let err = dyb::verified(
        &[entry(&sha256, bytes + 1)],
        &ceteris_pack::cache::Cache::fixture(dir.path()),
    )
    .unwrap_err();
    assert!(err.contains("not the pinned file"), "{err}");
    let err = dyb::verified(&[], &ceteris_pack::cache::Cache::fixture(dir.path())).unwrap_err();
    assert!(err.contains("no entry"), "{err}");
}

/// The committed `fetch.toml` pins the table as a manual `un-dyb` entry.
#[test]
fn fetch_toml_pins_the_table() {
    let entries = fetch::entries(&ceteris_pack::sources::workspace_root()).unwrap();
    let e = entries.iter().find(|e| e.name == TABLE50).unwrap();
    assert_eq!((e.source.as_str(), e.manual), ("un-dyb", true));
    assert!(e.sha256.is_some() && e.bytes.is_some());
}

#[test]
fn the_partition_takes_the_finest_cover() {
    let s = |lo, hi, v| -> Span { (lo, hi, v) };
    // "65 +" beside its five-year groups, a wide group beside finer ones
    let ages = [
        s(15, Some(25), 9.0),
        s(15, Some(20), 1.0),
        s(20, Some(25), 2.0),
        s(25, Some(65), 3.0),
        s(65, None, 9.0),
        s(65, Some(75), 4.0),
        s(75, None, 5.0),
    ];
    let got: Vec<f64> = headship::partition(&ages).iter().map(|x| x.2).collect();
    assert_eq!(got, [1.0, 2.0, 3.0, 4.0, 5.0]);
    // "4 persons and over" covers more than "5 persons and over" with no "4 persons"
    let sizes = [
        s(1, Some(2), 1.0),
        s(2, Some(3), 1.0),
        s(3, Some(4), 1.0),
        s(4, None, 7.0),
        s(5, None, 2.0),
    ];
    let got = headship::partition(&sizes);
    assert_eq!(got.last(), Some(&s(4, None, 7.0)));
    assert_eq!(got.len(), 4);
    // a wide group wins where the finer ones leave a hole
    let holed = [s(15, Some(20), 1.0), s(15, Some(25), 5.0), s(25, None, 2.0)];
    let got: Vec<f64> = headship::partition(&holed).iter().map(|x| x.2).collect();
    assert_eq!(got, [5.0, 2.0]);
    assert!(headship::partition(&[]).is_empty());
}

#[test]
fn records_without_both_sexes_or_with_a_gap_are_unusable_and_named() {
    let headship::Read {
        records: by_name,
        unusable: notes,
        ..
    } = headship::series(&fixture_rows()).unwrap();
    assert!(!by_name.contains_key("Deltaland"));
    assert!(
        notes
            .iter()
            .any(|n| n.contains("Deltaland 2003") && n.contains("no rows by sex")),
        "{notes:?}"
    );
    let row = |age: Group, sex: Sex| Row {
        country: "Gap".into(),
        year: 2000,
        age,
        sex,
        size: Group::Total,
        record: DE_JURE.into(),
        reliability: FINAL.into(),
        source_year: 2003,
        households: 5.0,
    };
    let mut rows = Vec::new();
    for sex in [Sex::Male, Sex::Female] {
        rows.push(row(Group::Span(15, Some(25)), sex));
        rows.push(row(Group::Span(35, None), sex));
    }
    let headship::Read {
        records: by_name,
        unusable: notes,
        ..
    } = headship::series(&rows).unwrap();
    assert!(by_name.is_empty());
    assert!(notes[0].contains("gap"), "{notes:?}");
    // the same cell twice is an error
    rows.push(row(Group::Span(15, Some(25)), Sex::Male));
    let err = headship::series(&rows).unwrap_err();
    assert!(
        err.contains("repeats a cell") && err.contains("Gap 2000"),
        "{err}"
    );
}

fn record(country: &str, groups: &[(Group, [f64; 2])]) -> Vec<Row> {
    let mut rows = Vec::new();
    for (age, counts) in groups {
        for (sex, households) in [Sex::Male, Sex::Female].into_iter().zip(counts) {
            rows.push(Row {
                country: country.into(),
                year: 2000,
                age: *age,
                sex,
                size: Group::Total,
                record: DE_JURE.into(),
                reliability: FINAL.into(),
                source_year: 2003,
                households: *households,
            });
        }
    }
    rows
}

#[test]
fn coverage_counts_ages_from_15_so_finer_groups_beat_a_group_from_under_15() {
    let rows = record(
        "Clip",
        &[
            (Group::Span(0, Some(25)), [1000.0; 2]),
            (Group::Span(15, Some(20)), [100.0; 2]),
            (Group::Span(20, Some(25)), [200.0; 2]),
            (Group::Span(25, None), [5000.0; 2]),
        ],
    );
    let headship::Read {
        records: by_name,
        unusable: notes,
        ..
    } = headship::series(&rows).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    let want = vec![
        (15, Some(20), 100.0),
        (20, Some(25), 200.0),
        (25, None, 5000.0),
    ];
    assert_eq!(by_name["Clip"][0].heads, Heads::BySex([want.clone(), want]));
}

#[test]
fn a_record_starting_above_15_is_unusable_and_named() {
    let rows = record(
        "Late",
        &[
            (Group::Span(25, Some(30)), [100.0; 2]),
            (Group::Span(30, None), [900.0; 2]),
        ],
    );
    let headship::Read {
        records: by_name,
        unusable: notes,
        ..
    } = headship::series(&rows).unwrap();
    assert!(by_name.is_empty());
    assert!(
        notes[0].contains("Late 2000") && notes[0].contains("no age group from 15"),
        "{notes:?}"
    );
}

#[test]
fn a_measured_zero_for_one_sex_is_kept_and_a_record_of_zeros_is_not() {
    let rows = record("Zero", &[(Group::Span(15, None), [9000.0, 0.0])]);
    let headship::Read {
        records: by_name,
        unusable: notes,
        ..
    } = headship::series(&rows).unwrap();
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(
        by_name["Zero"][0].heads,
        Heads::BySex([vec![(15, None, 9000.0)], vec![(15, None, 0.0)]])
    );
    let rows = record("Nil", &[(Group::Span(15, None), [0.0, 0.0])]);
    let headship::Read {
        records: by_name,
        unusable: notes,
        ..
    } = headship::series(&rows).unwrap();
    assert!(by_name.is_empty());
    assert!(notes[0].contains("no households"), "{notes:?}");
}

#[test]
fn a_name_with_only_unusable_records_is_still_placed() {
    let mut rows = fixture_rows();
    for r in &mut rows {
        if r.country == "Deltaland" {
            r.country = "Nowhere".into();
        }
    }
    let err = headship::sources(&rows, &names(), &wpp(), ORIGIN).unwrap_err();
    assert!(err.contains("'Nowhere'"), "{err}");
}

#[test]
fn five_year_groups_an_open_group_and_unknown_ages_give_band_rates() {
    let b = built();
    let alp = &b.sources["ALP"];
    assert_eq!(
        (alp.year, alp.record.as_str(), alp.clamped),
        (2000, DE_JURE, 0)
    );
    // men: 50, 200 and 400 households over 1,000 persons, then 9,000 over the 15 bands from 30;
    // the "15 - 24" group and the size rows beside "All households" are not counted twice
    let men = [0.05, 0.2, 0.4];
    for (a, want) in men.iter().enumerate() {
        assert!(close(alp.h[0][FIRST_BAND + a], *want), "{:?}", alp.h[0]);
    }
    assert!(alp.h[0][6..].iter().all(|h| close(*h, 0.6)));
    // women: 327 households of unknown age spread over 3,270, a factor 1.1
    let women = [0.022, 0.11, 0.165];
    for (a, want) in women.iter().enumerate() {
        assert!(close(alp.h[1][FIRST_BAND + a], *want), "{:?}", alp.h[1]);
    }
    assert!(alp.h[1][6..].iter().all(|h| close(*h, 0.22)));
    for s in 0..2 {
        assert_eq!(alp.h[s][..FIRST_BAND], [0.0; FIRST_BAND]);
    }
}

#[test]
fn ten_year_groups_take_one_rate_and_sizes_sum_without_a_total_row() {
    let b = built();
    let bet = &b.sources["BET"];
    // 1999 and 2001 are equally near 2000: the earlier year
    assert_eq!((bet.year, bet.record.as_str()), (1999, DE_FACTO));
    // ten-year groups are counted as coarse, as is Alphaland's "30 +"; the United Kingdom's
    // last group starts at 75 and its "25 - 64" is coarse
    assert!(bet.wide && b.sources["ALP"].wide && b.sources["GBR"].wide);
    // 15 to 24: sizes 1, 2, 3 and "4 persons and over" (300) with 10 of unknown size, "5
    // persons and over" inside the open group, over 2,000 men
    assert!(close(bet.h[0][3], 0.155) && close(bet.h[0][4], 0.155));
    assert!(close(bet.h[0][5], 0.4) && close(bet.h[0][6], 0.4));
    assert!(bet.h[0][7..].iter().all(|h| close(*h, 8000.0 / 14000.0)));
    assert!(close(bet.h[1][4], 0.05) && close(bet.h[1][5], 0.1));
    assert!(bet.h[1][7..].iter().all(|h| close(*h, 0.2)));
}

#[test]
fn a_final_census_comes_before_a_provisional_one_and_a_survey() {
    let b = built();
    let gam = &b.sources["GAM"];
    // the 2000 sample survey is nearer but is not a census; the 2002 provisional record loses
    assert_eq!((gam.year, gam.record.as_str()), (2002, DE_JURE));
    assert!(gam.h[0][FIRST_BAND..].iter().all(|h| close(*h, 0.5)));
    assert!(gam.h[1][FIRST_BAND..].iter().all(|h| close(*h, 0.2)));

    let series = |record: &str, reliability: &str, year, source_year| Series {
        year,
        record: record.into(),
        reliability: reliability.into(),
        source_year,
        heads: Heads::BySex([Vec::new(), Vec::new()]),
    };
    let order = [
        series(DE_FACTO, FINAL, 2000, 2003),
        series(DE_JURE, FINAL, 2000, 2005),
        series(DE_JURE, FINAL, 2000, 2003),
        series(DE_JURE, "Provisional figure", 2000, 2003),
        series(DE_JURE, FINAL, 1999, 2003),
        series(DE_JURE, FINAL, 2001, 2003),
        series(DE_JURE, FINAL, 1995, 2003),
        series("Estimate - de jure", FINAL, 2000, 2003),
        series("Sample survey - de jure", FINAL, 2000, 2003),
    ];
    for pair in order.windows(2) {
        assert!(
            headship::rank(&pair[0], ORIGIN) < headship::rank(&pair[1], ORIGIN),
            "{pair:?}"
        );
    }
}

#[test]
fn a_record_without_rows_by_sex_is_split_in_its_subregions_pattern() {
    let headship::Read {
        records: by_name, ..
    } = headship::series(&fixture_rows()).unwrap();
    assert_eq!(
        by_name["Etaland"][0].heads,
        Heads::Pooled(vec![(15, Some(30), 900.0), (30, None, 6000.0)])
    );
    let b = built();
    let (eta, gam) = (&b.sources["ETA"], &b.sources["GAM"]);
    assert_eq!((eta.year, eta.split, eta.clamped), (2000, Some(1), 0));
    // 900 households over 6,000 persons of 15 to 29, 6,000 over 30,000 from 30; Gammaland, the
    // only record by sex in subregion 20, has men 0.5 and women 0.2, so with 1,000 persons of
    // each sex a band's men take 0.5 * 2,000 / 700 of the both-sex rate and women 0.2 * 2,000
    // / 700
    for (a, pooled) in [(3, 0.15), (5, 0.15), (6, 0.2), (20, 0.2)] {
        assert!(close(eta.h[0][a], pooled * 10.0 / 7.0), "{:?}", eta.h[0]);
        assert!(close(eta.h[1][a], pooled * 4.0 / 7.0), "{:?}", eta.h[1]);
        // the band keeps its households
        assert!(close((eta.h[0][a] + eta.h[1][a]) * 1000.0, pooled * 2000.0));
    }
    assert_eq!(eta.h[0][..FIRST_BAND], [0.0; FIRST_BAND]);
    // Gammaland's 2001 census has no rows by sex: its 2002 census by sex is used, nearer or not
    assert_eq!((gam.year, gam.split), (2002, None));
    // records by sex give no split
    assert!(b.sources.values().filter(|s| s.split.is_some()).count() == 1);
}

#[test]
fn a_split_keeps_each_bands_households_and_is_clamped() {
    let pooled = [0.5; BANDS];
    let mut pattern = [[0.0; BANDS]; 2];
    pattern[0][3] = 0.6;
    pattern[1][3] = 0.2;
    pattern[0][4] = 0.9;
    let persons = [[1000.0; BANDS], [3000.0; BANDS]];
    let (h, clamped) = headship::split(&pooled, &pattern, &persons);
    // band 3: 0.5 * 4,000 households over 0.6 * 1,000 + 0.2 * 3,000 weighted heads
    assert!(close(h[0][3], 0.5 * 0.6 * 4000.0 / 1200.0));
    assert!(close(h[1][3], 0.5 * 0.2 * 4000.0 / 1200.0));
    assert!(close(h[0][3] * 1000.0 + h[1][3] * 3000.0, 2000.0));
    // band 4: only men are heads in the pattern; 2,000 households over 1,000 men clamp to 1
    assert_eq!((h[0][4], h[1][4], clamped), (1.0, 0.0, 1));
    // a band where the pattern has no heads keeps the both-sex rate for each sex
    assert_eq!((h[0][10], h[1][10]), (0.5, 0.5));
}

/// A pooled rate above 1 is split before it is clamped, so the sex the pattern puts below the
/// mean keeps its share (RFC 0501 D1; #1431 review).
#[test]
fn a_pooled_rate_is_clamped_after_the_split_not_before() {
    let series = Series {
        year: 2000,
        record: DE_JURE.into(),
        reliability: FINAL.into(),
        source_year: 2003,
        heads: Heads::Pooled(vec![(15, None, 2400.0 * (BANDS - FIRST_BAND) as f64)]),
    };
    let persons = [[1000.0; BANDS]; 2];
    let (h, clamped) = headship::rates(&series, &persons);
    assert_eq!(clamped, 0);
    assert!(close(h[0][3], 1.2) && close(h[1][3], 1.2), "{h:?}");
    let pattern = [[0.6; BANDS], [0.2; BANDS]];
    let (s, clamped) = headship::split(&h[0], &pattern, &persons);
    // men 1.2 * 0.6 * 2,000 / 800 = 1.8, clamped; women 1.2 * 0.2 * 2,000 / 800 = 0.6
    assert_eq!(s[0][3], 1.0);
    assert!(close(s[1][3], 0.6), "{:?}", s[1]);
    assert_eq!(clamped, BANDS - FIRST_BAND);
    // a pattern with no heads gives each sex the pooled rate, clamped in both
    let (s, clamped) = headship::split(&h[0], &[[0.0; BANDS]; 2], &persons);
    assert_eq!((s[0][3], s[1][3]), (1.0, 1.0));
    assert_eq!(clamped, 2 * (BANDS - FIRST_BAND));
}

/// Epsilon's rows of `year`: households by sex of the reference person and age group.
fn epsilon(year: i64, cells: &[(Group, Sex, f64)]) -> Vec<Row> {
    cells
        .iter()
        .map(|&(age, sex, households)| Row {
            country: "Epsilon".into(),
            year,
            age,
            sex,
            size: Group::Total,
            record: DE_JURE.into(),
            reliability: FINAL.into(),
            source_year: year + 3,
            households,
        })
        .collect()
}

/// A record with only all-ages households takes the age and sex pattern of its nearest group
/// with records by sex, scaled to them: by sex where it has rows by sex, else one factor for
/// both (RFC 0503).
#[test]
fn a_record_of_all_ages_takes_its_groups_pattern_scaled_to_its_households() {
    let by_sex = [
        (Group::Total, Sex::Both, 4000.0),
        (Group::Total, Sex::Male, 3000.0),
        (Group::Total, Sex::Female, 1000.0),
    ];
    for (cells, want) in [
        (&by_sex[..], AllAges::BySex([3000.0, 1000.0])),
        (&by_sex[..1], AllAges::Pooled(4000.0)),
    ] {
        let mut rows = fixture_rows();
        rows.extend(epsilon(2000, cells));
        let headship::Read {
            records: by_name, ..
        } = headship::series(&rows).unwrap();
        assert_eq!(by_name["Epsilon"][0].heads, Heads::AllAges(want));
        let b = headship::sources(&rows, &names(), &wpp(), ORIGIN).unwrap();
        let (eps, gbr) = (&b.sources["EPS"], &b.sources["GBR"]);
        // subregion 40 has no record by sex; region 2 has the United Kingdom's alone
        assert_eq!((eps.year, eps.scaled, eps.split), (2000, Some(2), None));
        let heads = |s: usize| eps.h[s].iter().sum::<f64>() * 1000.0;
        let factor = |s: usize| eps.h[s][8] / gbr.h[s][8];
        for s in 0..2 {
            for a in 0..BANDS {
                assert!(close(eps.h[s][a], gbr.h[s][a] * factor(s)), "{s} {a}");
            }
        }
        match want {
            AllAges::BySex([m, f]) => {
                assert!(close(heads(0), m) && close(heads(1), f));
            }
            AllAges::Pooled(t) => {
                assert!(close(heads(0) + heads(1), t));
                assert!(close(factor(0), factor(1)));
            }
        }
        assert!(b.sources.values().filter(|s| s.scaled.is_some()).count() == 1);
        let line = headship::report(&[], &b, 2000);
        assert!(
            line.contains(
                "1 with only all-ages households scaled to a group's pattern: EPS (level 2)"
            ),
            "{line}"
        );
    }
}

/// A record with households by age comes before one with only all-ages households, nearer
/// 2000 or not; ages for one sex and only all ages for the other are unusable (RFC 0503).
#[test]
fn a_record_by_age_comes_before_one_of_all_ages() {
    let mut rows = fixture_rows();
    rows.extend(epsilon(2000, &[(Group::Total, Sex::Both, 4000.0)]));
    rows.extend(epsilon(2004, &[(Group::Span(15, None), Sex::Both, 4000.0)]));
    let b = headship::sources(&rows, &names(), &wpp(), ORIGIN).unwrap();
    assert_eq!(
        (
            b.sources["EPS"].year,
            b.sources["EPS"].split,
            b.sources["EPS"].scaled
        ),
        (2004, Some(2), None)
    );
    let rows = epsilon(
        2000,
        &[
            (Group::Span(15, None), Sex::Male, 3000.0),
            (Group::Total, Sex::Female, 1000.0),
        ],
    );
    let headship::Read {
        records: by_name,
        unusable: notes,
        ..
    } = headship::series(&rows).unwrap();
    assert!(by_name.is_empty());
    assert!(
        notes[0].contains("only all ages for the other"),
        "{notes:?}"
    );
}

#[test]
fn scaling_keeps_the_households_gives_zero_where_the_pattern_has_none_and_clamps() {
    let mut pattern = [[0.0; BANDS]; 2];
    pattern[0][3] = 0.2;
    pattern[0][4] = 0.6;
    let persons = [[1000.0; BANDS], [3000.0; BANDS]];
    let (h, clamped) = headship::scale(AllAges::BySex([400.0, 900.0]), &pattern, &persons);
    // men: 400 households over 800 weighted heads; women: no heads in the pattern
    assert!(close(h[0][3], 0.1) && close(h[0][4], 0.3), "{:?}", h[0]);
    assert_eq!((h[1], clamped), ([0.0; BANDS], 0));
    let (h, clamped) = headship::scale(AllAges::Pooled(1600.0), &pattern, &persons);
    // 1,600 over 800: men 0.4 and 1.2, clamped
    assert!(close(h[0][3], 0.4), "{:?}", h[0]);
    assert_eq!((h[0][4], clamped), (1.0, 1));
}

/// A record with rows by sex that give no households is unusable; only a record with no rows
/// by sex at all is read from its both-sex rows (RFC 0501; #1431 review).
#[test]
fn rows_by_sex_without_households_do_not_fall_back_to_both_sexes() {
    let row = |sex: Sex, size: Group| Row {
        country: "Thetaland".into(),
        year: 2000,
        age: Group::Span(15, None),
        sex,
        size,
        record: DE_JURE.into(),
        reliability: FINAL.into(),
        source_year: 2003,
        households: 5.0,
    };
    let rows = vec![
        row(Sex::Male, Group::Unknown),
        row(Sex::Female, Group::Total),
        row(Sex::Both, Group::Total),
    ];
    let headship::Read {
        records: by_name,
        unusable: notes,
        ..
    } = headship::series(&rows).unwrap();
    assert!(!by_name.contains_key("Thetaland"), "{by_name:?}");
    assert!(
        notes
            .iter()
            .any(|n| n.contains("Thetaland") && n.contains("rows by sex give no households")),
        "{notes:?}"
    );
}

#[test]
fn a_group_from_under_15_starts_at_15_and_the_last_group_reaches_the_open_band() {
    let b = built();
    // "United Kingdom of Great Britain and Northern Ireland" is placed by its alias
    let gbr = &b.sources["GBR"];
    assert_eq!(gbr.year, 2001);
    // "Under 25": 300 households, all of 15 to 24, over 2,000 men
    assert!(close(gbr.h[0][3], 0.15) && close(gbr.h[0][4], 0.15));
    assert!(gbr.h[0][5..13].iter().all(|h| close(*h, 0.5)));
    assert!(close(gbr.h[0][13], 0.6) && close(gbr.h[0][14], 0.6));
    // "75 - 84" is the last group: its rate holds from 75 to the open band
    assert!(gbr.h[0][15..].iter().all(|h| close(*h, 0.65)));
    assert!(close(gbr.h[1][3], 0.075) && close(gbr.h[1][20], 0.325));
    assert_eq!(b.skipped, ["Åland Islands"]);
}

#[test]
fn rates_above_one_are_clamped_and_counted() {
    let series = Series {
        year: 2000,
        record: DE_JURE.into(),
        reliability: FINAL.into(),
        source_year: 2003,
        heads: Heads::BySex([
            vec![(15, Some(20), 2500.0), (20, None, 100.0)],
            vec![(15, None, 0.0)],
        ]),
    };
    let mut persons = [[1000.0; BANDS]; 2];
    persons[1] = [0.0; BANDS];
    let (h, clamped) = headship::rates(&series, &persons);
    assert_eq!((h[0][3], clamped), (1.0, 1));
    // no persons: no rate
    assert_eq!(h[1], [0.0; BANDS]);
}

#[test]
fn a_name_placed_nowhere_stops_the_build_by_name() {
    let mut rows = fixture_rows();
    for r in &mut rows {
        if r.country == "Gammaland" {
            r.country = "Nowhere".into();
        }
    }
    let err = headship::sources(&rows, &names(), &wpp(), ORIGIN).unwrap_err();
    assert!(
        err.contains("'Nowhere'") && err.contains("dyb_names.toml"),
        "{err}"
    );
    // names compare in lower case with single spaces
    for r in &mut rows {
        if r.country == "Nowhere" {
            r.country = "  GAMMALAND ".into();
        }
    }
    assert!(
        headship::sources(&rows, &names(), &wpp(), ORIGIN)
            .unwrap()
            .sources
            .contains_key("GAM")
    );
    // a census year WPP has no persons for is an error
    let mut thin = wpp();
    thin.persons.remove(&("GAM".to_owned(), 2002));
    let err = headship::sources(&fixture_rows(), &names(), &thin, ORIGIN).unwrap_err();
    assert!(err.contains("no WPP 2002 population for GAM"), "{err}");
}

#[test]
fn the_names_config_parses_and_rejects_a_bad_alias() {
    let n = names();
    assert_eq!(
        n.alias["united kingdom of great britain and northern ireland"],
        "GBR"
    );
    assert!(n.skip.contains("åland islands"));
    assert!(n.alias.values().all(|c| c.len() == 3));
    let err = headship::parse_names("skip = []\n[alias]\n\"X\" = \"xx\"\n").unwrap_err();
    assert!(err.contains("alias X"), "{err}");
    assert!(headship::parse_names("[alias]\n").is_err());
}

fn pack_rows() -> (Vec<CountryHeadship>, Built) {
    let b = built();
    let own = |codes: &[&str]| codes.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>();
    let parts = [
        own(&["ALP"]),
        own(&["DEL"]),
        own(&["EPS"]),
        own(&["ZET"]),
        own(&["DEL", "GAM"]),
        own(&["ALP", "BET"]),
    ];
    (headship::rows(&parts, &b, &wpp(), ORIGIN), b)
}

#[test]
fn a_country_without_a_record_takes_its_subregion_then_region_then_every_record() {
    let (rows, b) = pack_rows();
    let (alp, bet, gam, gbr) = (
        &b.sources["ALP"],
        &b.sources["BET"],
        &b.sources["GAM"],
        &b.sources["GBR"],
    );
    assert_eq!((rows[0].level, rows[0].year), (0, 2000));
    assert_eq!(rows[0].h, alp.h);
    // Deltaland: Alphaland and Betaland share its subregion, weighted 1,000 to 3,000 persons
    assert_eq!((rows[1].level, rows[1].year), (1, 0));
    for s in 0..2 {
        for a in 0..BANDS {
            let want = (alp.h[s][a] * 1000.0 + bet.h[s][a] * 3000.0) / 4000.0;
            assert!(close(rows[1].h[s][a], want));
        }
    }
    assert!(close(rows[1].h[0][3], 0.12875));
    // Epsilon: no record in its subregion; the United Kingdom is in its region
    assert_eq!((rows[2].level, rows[2].year), (2, 0));
    assert_eq!(rows[2].h, gbr.h);
    // Zeta has no WPP rows: every record, by persons
    assert_eq!(rows[3].level, WORLD_LEVEL);
    let eta = &b.sources["ETA"];
    let want = (alp.h[0][8] + 3.0 * bet.h[0][8] + gam.h[0][8] + gbr.h[0][8] + eta.h[0][8]) / 7.0;
    assert!(close(rows[3].h[0][8], want));
    // a merged country: the part with a record; two parts with records, by persons, the year
    // of the more populous
    assert_eq!((rows[4].level, rows[4].year), (0, 2002));
    assert_eq!(rows[4].h, gam.h);
    assert_eq!((rows[5].level, rows[5].year), (0, 1999));
    assert!(close(rows[5].h[0][3], 0.12875));
}

#[test]
fn the_table_has_one_row_per_country_band_and_sex() {
    let (rows, b) = pack_rows();
    let cols = headship::columns(&rows).unwrap();
    let names: Vec<&str> = cols.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["country", "band", "sex", "h", "year", "fallback"]);
    let col = |i: usize| cols[i].1.as_any();
    let country = col(0).downcast_ref::<UInt32Array>().unwrap();
    let band = col(1).downcast_ref::<UInt8Array>().unwrap();
    let sex = col(2).downcast_ref::<UInt8Array>().unwrap();
    let h = col(3).downcast_ref::<Float64Array>().unwrap();
    let year = col(4).downcast_ref::<UInt32Array>().unwrap();
    let fallback = col(5).downcast_ref::<BooleanArray>().unwrap();
    assert_eq!(country.len(), rows.len() * BANDS * 2);
    assert!(
        cols.iter()
            .all(|(_, c)| c.len() == country.len() && c.null_count() == 0)
    );
    // Deltaland (country 1), band 3, female
    let i = BANDS * 2 + 3 * 2 + 1;
    assert_eq!((country.value(i), band.value(i), sex.value(i)), (1, 3, 1));
    assert_eq!(h.value(i), rows[1].h[1][3]);
    assert_eq!((year.value(i), fallback.value(i)), (0, true));
    assert_eq!((year.value(0), fallback.value(0)), (2000, false));
    let line = headship::report(&rows, &b, 2000);
    for part in [
        "5 economies with a record (5 census, years 1999 to 2002, 5 with age groups wider or open below 65",
        "1 without rows by sex split in a group's pattern: ETA (level 1), 0 with only all-ages \
         households scaled to a group's pattern: )",
        "6 pack countries: 3 own, 1 subregion, 1 region, 1 wider",
        "skipped areas: Åland Islands",
        "unusable records (1): Deltaland 2003",
    ] {
        assert!(line.contains(part), "{line}");
    }
}

#[test]
fn population_of_several_years_comes_with_names_and_the_tree() {
    let dir = tempfile::tempdir().unwrap();
    let header = "SortOrder,LocID,Notes,ISO3_code,ISO2_code,SDMX_code,LocTypeID,LocTypeName,ParentID,Location,VarID,Variant,Time,MidPeriod,AgeGrp,AgeGrpStart,AgeGrpSpan,PopMale,PopFemale,PopTotal";
    let mut lines = vec![format!("\u{feff}{header}")];
    let mut add = |loc: i64, iso: &str, parent: &str, name: &str, year: i64| {
        for a in 0..BANDS {
            lines.push(format!(
                "1,{loc},,{iso},,,4,X,{parent},{name},2,Medium,{year},{year}.5,g,{},5,1.5,2.5,4",
                5 * a
            ));
        }
    };
    add(900, "", "0", "World", 2000);
    add(904, "", "900", "Region", 2000);
    add(931, "", "904", "Subregion", 2000);
    add(76, "BRA", "931", "Brazil", 1996);
    add(76, "BRA", "931", "Brazil", 2000);
    add(76, "BRA", "931", "Brazil", 2010);
    let path = dir.path().join(POPULATION);
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut gz, lines.join("\n").as_bytes()).unwrap();
    fs::write(&path, gz.finish().unwrap()).unwrap();
    let got = read_population_years(&path, headship::years(ORIGIN)).unwrap();
    let keys: Vec<(&str, i64)> = got.persons.keys().map(|(c, y)| (c.as_str(), *y)).collect();
    assert_eq!(keys, [("BRA", 1996), ("BRA", 2000)]);
    assert_eq!(got.persons[&("BRA".to_owned(), 1996)][1][20], 2500.0);
    assert_eq!(got.names["Brazil"], "BRA");
    assert_eq!(got.ancestors["BRA"], [931, 904, 900, 0]);
    // a missing column is named
    let short = lines.join("\n").replace(",ParentID,", ",Parent,");
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut gz, short.as_bytes()).unwrap();
    fs::write(&path, gz.finish().unwrap()).unwrap();
    let err = read_population_years(&path, headship::years(ORIGIN)).unwrap_err();
    assert!(err.contains("no column ParentID"), "{err}");
}

proptest! {
    /// Any set of groups: the partition is disjoint and ascending, and no single group covers
    /// more than it does.
    #[test]
    fn the_partition_is_disjoint_and_covers_at_least_any_group(
        raw in prop::collection::vec((0u32..20, 1u32..8, any::<bool>()), 0..12)
    ) {
        let spans: Vec<Span> = raw
            .iter()
            .map(|&(lo, w, open)| (5 * lo, (!open).then_some(5 * lo + 5 * w), 1.0))
            .collect();
        let got = headship::partition(&spans);
        for pair in got.windows(2) {
            prop_assert!(pair[0].1.is_some_and(|hi| hi <= pair[1].0));
        }
        let width = |s: &Span| s.1.unwrap_or(1000) - s.0;
        let covered: u32 = got.iter().map(width).sum();
        prop_assert!(spans.iter().all(|s| width(s) <= covered));
        prop_assert_eq!(got.is_empty(), spans.is_empty());
    }

    /// Any households over any persons: every rate is in [0, 1] and bands below 15 are zero.
    #[test]
    fn rates_stay_in_the_unit_interval(
        households in prop::collection::vec(0.0f64..5000.0, 4),
        persons in prop::collection::vec(0.0f64..3000.0, BANDS),
    ) {
        let spans = vec![
            (15, Some(25), households[0]),
            (25, Some(45), households[1]),
            (45, Some(65), households[2]),
            (65, None, households[3]),
        ];
        let series = Series {
            year: 2000,
            record: DE_JURE.into(),
            reliability: FINAL.into(),
            source_year: 2003,
            heads: Heads::BySex([spans.clone(), spans]),
        };
        let mut cells = [[0.0; BANDS]; 2];
        cells[0].copy_from_slice(&persons);
        cells[1].copy_from_slice(&persons);
        let (h, _) = headship::rates(&series, &cells);
        for sex in &h {
            prop_assert!(sex[..FIRST_BAND].iter().all(|x| *x == 0.0));
            prop_assert!(sex.iter().all(|x| (0.0..=1.0).contains(x)));
        }
    }
}

/// Data test on the pinned table and WPP in the fetch cache (the owner's machine): the file is
/// the pinned one, every name is placed or skipped, at least 50 economies have a record in 1995
/// to 2005 (the issue counts 64 countries with a record there), and every pack country gets
/// rates in [0, 1] that are zero below 15 and above 0.2 for men aged 40 to 44. Skips without the
/// cache or a built pack.
#[test]
fn the_real_table_gives_every_pack_country_rates() {
    let (Some(table), Some(population), Some(admin0), Some(countries)) = (
        cached(TABLE50),
        cached(POPULATION),
        cached(ADMIN0),
        pack_table("countries.arrow"),
    ) else {
        return;
    };
    let cache = table.parent().unwrap();
    let entries = fetch::entries(&ceteris_pack::sources::workspace_root()).unwrap();
    dyb::verified(&entries, &ceteris_pack::cache::Cache::new(cache, &entries)).unwrap();
    let wpp = read_population_years(&population, headship::years(ORIGIN)).unwrap();
    let rows = dyb::read_table50(&table, headship::years(ORIGIN)).unwrap();
    let built = headship::sources(&rows, &names(), &wpp, ORIGIN).unwrap();
    assert!(built.sources.len() >= 50, "{}", built.sources.len());
    let (iso, _) = read_codes(&admin0).unwrap();
    let codes = strings(&countries, "code");
    let own: Vec<Vec<String>> = codes.iter().map(|c| parts(c, &iso)).collect();
    let got = headship::rows(&own, &built, &wpp, ORIGIN);
    eprintln!("{}", headship::report(&got, &built, 2000));
    assert_eq!(got.len(), codes.len());
    let by_code: BTreeMap<&String, &CountryHeadship> = codes.iter().zip(&got).collect();
    for (code, r) in &by_code {
        for s in 0..2 {
            assert!(r.h[s][..FIRST_BAND].iter().all(|x| *x == 0.0), "{code}");
            assert!(r.h[s].iter().all(|x| (0.0..=1.0).contains(x)), "{code}");
        }
        assert!(r.h[0][8] > 0.2, "{code}: men 40-44 {}", r.h[0][8]);
    }
    // Brazil has a record in 1998 to 2002 (#949)
    let brazil = by_code[&"BRA".to_owned()];
    assert_eq!(brazil.level, 0);
    assert!((1998..=2002).contains(&brazil.year), "{}", brazil.year);
}

/// Iotaland's rows of 1999: households by age group, sex and household size.
fn iota(cells: &[(Group, Sex, Group, f64)]) -> Vec<Row> {
    cells
        .iter()
        .map(|&(age, sex, size, households)| Row {
            country: "Iotaland".into(),
            year: 1999,
            age,
            sex,
            size,
            record: DE_JURE.into(),
            reliability: FINAL.into(),
            source_year: 2009,
            households,
        })
        .collect()
}

/// A group's size rows count only when they cover every size from one person to an open top
/// group: a record whose groups by age hold only one-person households, as Belarus 1999, is
/// read from its all-ages households and listed (RFC 0505).
#[test]
fn size_rows_that_leave_out_sizes_are_not_a_groups_households() {
    let one = Group::Span(1, Some(2));
    let mut cells = vec![
        (Group::Total, Sex::Both, one, 300.0),
        (Group::Total, Sex::Both, Group::Span(2, Some(3)), 400.0),
        (Group::Total, Sex::Both, Group::Span(3, None), 500.0),
    ];
    for sex in [Sex::Male, Sex::Female, Sex::Both] {
        if sex != Sex::Both {
            cells.push((Group::Total, sex, one, 150.0));
        }
        cells.push((Group::Span(15, Some(40)), sex, one, 100.0));
        cells.push((Group::Span(40, None), sex, one, 50.0));
    }
    let read = headship::series(&iota(&cells)).unwrap();
    assert_eq!(
        read.records["Iotaland"][0].heads,
        Heads::AllAges(AllAges::Pooled(1200.0))
    );
    assert!(read.unusable.is_empty(), "{:?}", read.unusable);
    assert_eq!(
        read.partial,
        ["Iotaland 1999 (Census - de jure - complete tabulation): 8 of 9 groups"]
    );
    // a gap between sizes, or no open top group, leaves out sizes too; such groups beside a
    // group with every size make the record unusable
    let full = |age: Group, sex: Sex, sizes: &[(u32, Option<u32>)]| {
        sizes
            .iter()
            .map(move |&(lo, hi)| (age, sex, Group::Span(lo, hi), 10.0))
            .collect::<Vec<_>>()
    };
    let mut cells = Vec::new();
    for sex in [Sex::Male, Sex::Female] {
        cells.extend(full(
            Group::Span(15, Some(30)),
            sex,
            &[(1, Some(2)), (2, None)],
        ));
        cells.extend(full(
            Group::Span(30, Some(50)),
            sex,
            &[(1, Some(2)), (3, None)],
        ));
        cells.extend(full(
            Group::Span(50, None),
            sex,
            &[(1, Some(2)), (2, Some(3))],
        ));
    }
    let read = headship::series(&iota(&cells)).unwrap();
    assert!(read.records.is_empty());
    assert!(
        read.unusable[0].contains("beside ones with every size"),
        "{:?}",
        read.unusable
    );
    assert!(
        read.partial[0].ends_with("4 of 6 groups"),
        "{:?}",
        read.partial
    );
    // groups by sex that all leave out sizes, beside complete both-sex groups by age
    let mut cells = full(Group::Span(15, None), Sex::Male, &[(1, Some(2))]);
    cells.extend(full(Group::Span(15, None), Sex::Female, &[(1, Some(2))]));
    cells.extend(full(
        Group::Span(15, None),
        Sex::Both,
        &[(1, Some(2)), (2, None)],
    ));
    let read = headship::series(&iota(&cells)).unwrap();
    assert_eq!(
        read.records["Iotaland"][0].heads,
        Heads::Pooled(vec![(15, None, 20.0)])
    );
}
