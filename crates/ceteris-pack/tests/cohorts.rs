//! The 2000 cohort counts (RFC 0483 D2, ADR 0717; RFC 0484, ADRs 0722 and 0724; RFC 0487;
//! RFC 0493).

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use arrow_array::types::{Float64Type, UInt8Type, UInt32Type, UInt64Type};
use ceteris_pack::econ::cohorts::{self, Counts, Totals, apportion};
use ceteris_pack::econ::icio::INSIDE;
use ceteris_pack::read::natural_earth::{ADMIN0, read_codes};
use ceteris_pack::read::people::{COHORT_EDU, CohortCells, WIC, parts, read_wic_cohorts};
use ceteris_pack::read::wpp::{BANDS, BySexBand, POPULATION, POPULATION_JANUARY, read_population};
use ceteris_pack::table;
use common::{cached, pack_table, strings};

/// The origin year of the fixtures and of the 2000 pack.
const ORIGIN: i64 = 2000;

#[test]
fn apportion_keeps_the_total_and_breaks_ties_to_the_earlier_index() {
    assert_eq!(apportion(10, &[1.0, 1.0, 1.0]).unwrap(), vec![4, 3, 3]);
    assert_eq!(apportion(7, &[0.5, 0.25, 0.25]).unwrap(), vec![3, 2, 2]);
    assert_eq!(apportion(5, &[0.0, 2.0]).unwrap(), vec![0, 5]);
    assert_eq!(apportion(0, &[0.0, 0.0]).unwrap(), vec![0, 0]);
    let big = apportion(1_234_567, &[0.1, 0.2, 0.3, 0.4]).unwrap();
    assert_eq!(big.iter().sum::<u64>(), 1_234_567);
    assert!(apportion(3, &[0.0, 0.0]).is_err());
    assert!(apportion(3, &[1.0, -1.0, 2.0]).is_err());
    assert!(apportion(3, &[1.0, f64::NAN]).is_err());
}

/// AAA has about 1,000 persons per sex and band, BBB 400; the structure is 1:1:1:1 except
/// male band 5 and an empty female band 19.
fn sources() -> (BTreeMap<String, CohortCells>, BTreeMap<String, BySexBand>) {
    let mut cells: CohortCells = [[[1.0; COHORT_EDU]; BANDS]; 2];
    cells[1][19] = [0.0; COHORT_EDU];
    cells[0][5] = [0.0, 0.0, 1.0, 3.0];
    let wic = BTreeMap::from([("AAA".to_owned(), cells)]);
    let mut pop = [[1_000.4; BANDS]; 2];
    pop[1][0] = 999.6;
    let wpp = BTreeMap::from([
        ("AAA".to_owned(), pop),
        ("BBB".to_owned(), [[400.0; BANDS]; 2]),
    ]);
    (wic, wpp)
}

/// `code`'s WPP persons as a sovereign with its own rows.
fn totals(wpp: &BTreeMap<String, BySexBand>, code: &str) -> Totals {
    let one = [(code.to_owned(), code.to_owned())];
    cohorts::wpp_totals(&one, |c| vec![c.to_owned()], &[], wpp, &BTreeMap::new()).unwrap()[code]
        .totals
}

#[test]
fn a_territory_without_wpp_rows_shares_its_sovereigns_by_persons() {
    let (_, wpp) = sources();
    let pair = |c: &str, s: &str| (c.to_owned(), s.to_owned());
    let countries = [
        pair("AAA", "AAA"),
        pair("TER", "AAA"),
        pair("ATC", "AAA"),
        pair("BBB", "BBB"),
        pair("NOP", "NOP"),
    ];
    let people = BTreeMap::from([("AAA".to_owned(), 3.0), ("TER".to_owned(), 1.0)]);
    let got = cohorts::wpp_totals(&countries, |c| vec![c.to_owned()], &[], &wpp, &people).unwrap();
    assert_eq!(got["AAA"].totals[0][4], 750);
    assert_eq!(got["TER"].totals[0][4], 250);
    assert_eq!(got["TER"].totals[1][0], 250);
    assert_eq!(got["ATC"].totals, [[0; BANDS]; 2]);
    assert_eq!(
        (got["AAA"].via.as_deref(), got["TER"].via.as_deref()),
        (None, Some("AAA"))
    );
    // No one with people on BBB's rows: BBB keeps them all; NOP has neither rows nor people.
    assert_eq!(got["BBB"].totals, [[400; BANDS]; 2]);
    assert_eq!(
        (got["NOP"].totals, got["NOP"].via.clone()),
        ([[0; BANDS]; 2], None)
    );
    let mut people = people;
    people.insert("NOP".into(), 5.0);
    let err =
        cohorts::wpp_totals(&countries, |c| vec![c.to_owned()], &[], &wpp, &people).unwrap_err();
    assert!(err.contains("NOP"), "{err}");
}

#[test]
fn a_country_without_its_or_its_sovereigns_rows_shares_its_hosts() {
    let (_, wpp) = sources();
    let pair = |c: &str, s: &str| (c.to_owned(), s.to_owned());
    let countries = [
        pair("AAA", "AAA"),
        pair("INS", "INS"),
        pair("BBB", "BBB"),
        pair("TER", "BBB"),
    ];
    // TER has a sovereign with rows, which comes before its host.
    let inside = [("INS", "AAA"), ("TER", "AAA")];
    let people = BTreeMap::from([
        ("AAA".to_owned(), 3.0),
        ("INS".to_owned(), 1.0),
        ("BBB".to_owned(), 1.0),
        ("TER".to_owned(), 1.0),
    ]);
    let got =
        cohorts::wpp_totals(&countries, |c| vec![c.to_owned()], &inside, &wpp, &people).unwrap();
    assert_eq!(got["INS"].totals[0][4], 250);
    assert_eq!(got["AAA"].totals[0][4], 750);
    assert_eq!(
        (got["INS"].via.as_deref(), got["TER"].via.as_deref()),
        (Some("AAA"), Some("BBB"))
    );
    assert_eq!(got["TER"].totals[0][4], 200);
    let err =
        cohorts::wpp_totals(&countries, |c| vec![c.to_owned()], &[], &wpp, &people).unwrap_err();
    assert!(err.contains("INS"), "{err}");
}

/// Data test: on the fetched reconstruction and WPP rows, both sexes are read and every country
/// of the built pack with people has WPP persons (the build stopped on CYN and SOL before RFC
/// 0493); its cohorts are the persons of 1 January (RFC 0594). Skips without the cache or a pack
/// with econ tables.
#[test]
fn the_real_inputs_cover_every_pack_country() {
    let (Some(wic), Some(population), Some(admin0), Some(countries), Some(provinces), Some(econ)) = (
        cached(WIC),
        cached(POPULATION_JANUARY),
        cached(ADMIN0),
        pack_table("countries.arrow"),
        pack_table("provinces.arrow"),
        pack_table("econ_provinces.arrow"),
    ) else {
        return;
    };
    let (iso, m49) = read_codes(&admin0).unwrap();
    let m49_to_iso: BTreeMap<i64, String> = m49.into_iter().map(|(i, m)| (m, i)).collect();
    let cohorts = read_wic_cohorts(&wic, 2000, &m49_to_iso).unwrap();
    assert!(cohorts.len() > 150, "{}", cohorts.len());
    let sex_total =
        |s: usize| -> f64 { cohorts.values().flat_map(|c| c[s].iter().flatten()).sum() };
    let (male, female) = (sex_total(0), sex_total(1));
    assert!((0.95..1.05).contains(&(male / female)), "{male} {female}");

    let pairs: Vec<(String, String)> = strings(&countries, "code")
        .into_iter()
        .zip(strings(&countries, "sovereign"))
        .collect();
    let mut persons: BTreeMap<String, f64> = BTreeMap::new();
    let population_of = table::values::<Float64Type>(&econ, "population").unwrap();
    for (c, p) in strings(&provinces, "country")
        .into_iter()
        .zip(population_of)
    {
        *persons.entry(c).or_default() += p;
    }
    let wpp = read_population(&population, ORIGIN).unwrap();
    let got = cohorts::wpp_totals(&pairs, |c| parts(c, &iso), &INSIDE, &wpp, &persons).unwrap();
    assert_eq!(got.len(), pairs.len());
    for (territory, host) in INSIDE {
        if let Some(w) = got.get(territory) {
            assert!(w.via.is_some(), "{territory} on {host}");
        }
    }

    let Some(built) = pack_table(cohorts::TABLE) else {
        return;
    };
    let country = strings(&provinces, "country");
    let mut sums: BTreeMap<&str, Totals> = BTreeMap::new();
    let column = |name: &str| table::values::<UInt8Type>(&built, name).unwrap();
    for (((p, a), s), n) in table::values::<UInt32Type>(&built, "province")
        .unwrap()
        .into_iter()
        .zip(column("band"))
        .zip(column("sex"))
        .zip(table::values::<UInt64Type>(&built, "persons").unwrap())
    {
        sums.entry(&country[p as usize]).or_default()[s as usize][a as usize] += n;
    }
    for (code, sum) in sums {
        assert_eq!(sum, got[code].totals, "{code}");
    }
}

#[test]
fn a_country_matches_rounded_wpp_by_sex_and_band() {
    let (wic, wpp) = sources();
    let c = cohorts::country(&["AAA".into()], &wic, &totals(&wpp, "AAA"), || {
        panic!("no donor")
    })
    .unwrap();
    assert_eq!(c.donor, None);
    for s in 0..2 {
        for a in 0..BANDS {
            assert_eq!(c.counts[s][a].iter().sum::<u64>(), 1_000, "{s} {a}");
        }
    }
    // Bands below 15 carry no education split.
    assert_eq!(c.counts[0][2], [1_000, 0, 0, 0]);
    assert_eq!(c.counts[0][3], [250, 250, 250, 250]);
    assert_eq!(c.counts[0][5], [0, 0, 250, 750]);
    // An empty band takes the band below's weights.
    assert_eq!(c.counts[1][19], [250, 250, 250, 250]);
}

#[test]
fn a_country_outside_the_reconstruction_takes_its_donors_structure() {
    let (wic, wpp) = sources();
    let bbb = totals(&wpp, "BBB");
    let c = cohorts::country(&["BBB".into()], &wic, &bbb, || Ok("AAA".into())).unwrap();
    assert_eq!(c.donor.as_deref(), Some("AAA"));
    assert_eq!(c.counts[0][5], [0, 0, 100, 300]);
    assert_eq!(c.counts[0][20], [100, 100, 100, 100]);
    let err = cohorts::country(&["BBB".into()], &wic, &bbb, || Ok("ZZZ".into())).unwrap_err();
    assert!(err.contains("ZZZ"), "{err}");
    let err = cohorts::country(&["BBB".into()], &wic, &bbb, || Err("no donor".into()));
    assert_eq!(err.unwrap_err(), "no donor");
}

#[test]
fn provinces_split_each_country_cell_exactly() {
    let (wic, wpp) = sources();
    let a = cohorts::country(&["AAA".into()], &wic, &totals(&wpp, "AAA"), || panic!()).unwrap();
    let by_country = BTreeMap::from([("AAA".to_owned(), a.clone())]);
    let country = vec!["AAA".to_owned(), "AAA".to_owned()];
    // Province 0 has all the tertiary persons and a quarter of the rest.
    let pops = [[10.0, 10.0, 0.0], [30.0, 30.0, 20.0]];
    let out = cohorts::provinces(&country, &pops, &by_country).unwrap();
    let sum = |p: usize| out[p].iter().flatten().flatten().copied();
    let total: Vec<u64> = sum(0).zip(sum(1)).map(|(x, y)| x + y).collect();
    assert_eq!(
        total,
        a.counts
            .iter()
            .flatten()
            .flatten()
            .copied()
            .collect::<Vec<_>>()
    );
    // Children by persons (20 against 80), tertiary only where the pops have it.
    assert_eq!((out[0][0][0][0], out[1][0][0][0]), (200, 800));
    assert_eq!((out[0][0][5][3], out[1][0][5][3]), (0, 750));
    assert_eq!((out[0][0][5][2], out[1][0][5][2]), (63, 187));
    assert!(cohorts::provinces(&["BBB".into()], &pops[..1], &by_country).is_err());
    // A country with no persons in its provinces splits evenly.
    let out = cohorts::provinces(&country, &[[0.0; 3]; 2], &by_country).unwrap();
    assert_eq!((out[0][0][0][0], out[1][0][0][0]), (500, 500));
    assert_eq!((out[0][0][5][3], out[1][0][5][3]), (375, 375));
    // Invalid weights are rejected, not split evenly.
    let nan = [[f64::NAN, 0.0, 0.0], [0.0; 3]];
    assert!(cohorts::provinces(&country, &nan, &by_country).is_err());
    let negative = [[-1.0, 0.0, 0.0], [0.0; 3]];
    assert!(cohorts::provinces(&country, &negative, &by_country).is_err());
    // A negative weight in a level that sums to zero or less does not fall back to persons.
    let hidden = [[-1.0, 2.0, 0.0], [0.0; 3]];
    let err = cohorts::provinces(&country, &hidden, &by_country).unwrap_err();
    assert!(err.starts_with("AAA: pops weights"), "{err}");
}

#[test]
fn columns_are_province_band_sex_education_major() {
    let mut counts: Counts = [[[0; COHORT_EDU]; BANDS]; 2];
    counts[1][2][3] = 7;
    let cols = cohorts::columns(&[counts, counts]).unwrap();
    let names: Vec<&str> = cols.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["province", "band", "sex", "edu", "persons"]);
    assert!(
        cols.iter()
            .all(|(_, c)| c.len() == 2 * BANDS * 2 * COHORT_EDU)
    );
    let persons = cols[4]
        .1
        .as_any()
        .downcast_ref::<arrow_array::UInt64Array>()
        .unwrap();
    let cell = (2 * 2 + 1) * COHORT_EDU + 3;
    assert_eq!(persons.value(cell), 7);
    assert_eq!(persons.value(BANDS * 2 * COHORT_EDU + cell), 7);
    assert_eq!(persons.iter().flatten().sum::<u64>(), 14);
}

fn gz(dir: &Path, name: &str, lines: &[String]) -> PathBuf {
    let path = dir.join(name);
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut gz, lines.join("\n").as_bytes()).unwrap();
    fs::write(&path, gz.finish().unwrap()).unwrap();
    path
}

fn wpp_rows(iso: &str, year: i64, ages: impl Iterator<Item = i64>) -> Vec<String> {
    ages.map(|a| format!("1,4,,{iso},{year},{a},{a},1.5,2.25"))
        .collect()
}

#[test]
fn wpp_population_by_band_in_persons() {
    let dir = tempfile::tempdir().unwrap();
    let header = "SortOrder,LocID,Notes,ISO3_code,Time,AgeGrp,AgeGrpStart,PopMale,PopFemale";
    let mut lines = vec![header.to_owned()];
    lines.extend(wpp_rows("AFG", 2000, (0..=100).step_by(5)));
    lines.extend(wpp_rows("AFG", 2001, (0..=100).step_by(5)));
    lines.extend(wpp_rows("", 2000, (0..=100).step_by(5)));
    let got = read_population(&gz(dir.path(), POPULATION, &lines), ORIGIN).unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got["AFG"][0], [1_500.0; BANDS]);
    assert_eq!(got["AFG"][1], [2_250.0; BANDS]);

    let short = [header.to_owned()]
        .into_iter()
        .chain(wpp_rows("AFG", 2000, (0..=95).step_by(5)))
        .collect::<Vec<_>>();
    let err = read_population(&gz(dir.path(), POPULATION, &short), ORIGIN).unwrap_err();
    assert!(err.contains("no age 100"), "{err}");
    let odd = [header.to_owned()]
        .into_iter()
        .chain(wpp_rows("AFG", 2000, [3].into_iter()))
        .collect::<Vec<_>>();
    assert!(read_population(&gz(dir.path(), POPULATION, &odd), ORIGIN).is_err());
    for bad in ["nan", "-1.0", "inf"] {
        let mut rows = [header.to_owned()]
            .into_iter()
            .chain(wpp_rows("AFG", 2000, (0..=100).step_by(5)))
            .collect::<Vec<_>>();
        rows[4] = format!("1,4,,AFG,2000,15,15,1.5,{bad}");
        let err = read_population(&gz(dir.path(), POPULATION, &rows), ORIGIN).unwrap_err();
        assert!(err.contains("AFG age 15"), "{bad}: {err}");
    }
}

fn wic(dir: &Path, rows: &[&str]) -> PathBuf {
    let path = dir.join("wic.csv");
    let text = std::iter::once("Time,region,agest,sex,edu,pop")
        .chain(rows.iter().copied())
        .collect::<Vec<_>>()
        .join("\n");
    fs::write(&path, text).unwrap();
    path
}

#[test]
fn wic_cohorts_by_sex_band_and_level() {
    let dir = tempfile::tempdir().unwrap();
    let m49 = BTreeMap::from([(4, "AFG".to_owned())]);
    let path = wic(
        dir.path(),
        &[
            "2000,reg4,10,m,e3,5",
            "2000,reg4,15,m,e1,1",
            "2000,reg4,15,m,e2,2",
            "2000,reg4,15,m,e3,3",
            "2000,reg4,15,f,e6,4",
            "2000,reg4,15,f,total,99",
            "2000,reg4,15,Both,e6,99",
            "2000,reg4,100,f,e4,6",
            "2000,reg4,105,f,e5,7",
            "1995,reg4,15,m,e1,99",
            "2000,reg900,15,m,e1,99",
        ],
    );
    let got = read_wic_cohorts(&path, 2000, &m49).unwrap();
    assert_eq!(got.len(), 1);
    let c = got["AFG"];
    assert_eq!(c[0][2], [5.0, 0.0, 0.0, 0.0]);
    assert_eq!(c[0][3], [1.0, 5.0, 0.0, 0.0]);
    assert_eq!(c[1][3], [0.0, 0.0, 0.0, 4.0]);
    assert_eq!(c[1][20], [0.0, 0.0, 13.0, 0.0]);

    let bad = wic(dir.path(), &["2000,reg4,15,X,e1,1"]);
    assert!(read_wic_cohorts(&bad, 2000, &m49).is_err());
    let bad = wic(dir.path(), &["2000,reg4,15,Male,e1,1"]);
    assert!(read_wic_cohorts(&bad, 2000, &m49).is_err());
    let bad = wic(dir.path(), &["2000,reg4,15,m,e9,1"]);
    assert!(read_wic_cohorts(&bad, 2000, &m49).is_err());
}
