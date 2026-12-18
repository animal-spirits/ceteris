//! The WPP 2024 fertility indicators and the 2000 fertility by education (RFC 0483, ADR 0719).

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use arrow_array::{Array, BooleanArray, UInt8Array, UInt32Array};
use ceteris_pack::econ::cohorts::Country;
use ceteris_pack::econ::fertility::{self, Fertility, MU_OFFSET};
use ceteris_pack::read::wpp::{BANDS, Births, INDICATORS, Indicators, read_indicators};
use common::cached;

/// The origin year of the fixtures and of the 2000 pack.
const ORIGIN: i64 = 2000;

const HEADER: &str = "SortOrder,LocID,Notes,ISO3_code,ISO2_code,SDMX_code,LocTypeID,LocTypeName,ParentID,Location,VarID,Variant,Time,TPopulation1Jan,Births,TFR,NRR,MAC,SRB";

fn line(loc: i64, iso: &str, kind: &str, year: i64, tfr: &str, mac: &str) -> String {
    format!("1,{loc},,{iso},,,4,{kind},1,X,2,Medium,{year},10,5,{tfr},1.1,{mac},105")
}

fn write(dir: &Path, header: &str, lines: &[String]) -> PathBuf {
    let path = dir.join(INDICATORS);
    let text = std::iter::once(format!("\u{feff}{header}"))
        .chain(lines.iter().cloned())
        .collect::<Vec<_>>()
        .join("\n");
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut gz, text.as_bytes()).unwrap();
    fs::write(&path, gz.finish().unwrap()).unwrap();
    path
}

fn sample() -> Vec<String> {
    vec![
        line(900, "", "World", 1999, "2.9", "27.5"),
        line(900, "", "World", 2000, "2.7", "27.8"),
        line(4, "AFG", "Country/Area", 1999, "7.6", "29.0"),
        line(4, "AFG", "Country/Area", 2000, "7.5", "29.1"),
        line(392, "JPN", "Country/Area", 2000, "1.37", "29.6"),
        // an aggregate with no ISO code
        line(903, "", "Region", 2000, "5.1", "29.9"),
    ]
}

#[test]
fn indicators_of_2000_by_country_skip_other_years_and_aggregates() {
    let dir = tempfile::tempdir().unwrap();
    let got = read_indicators(&write(dir.path(), HEADER, &sample()), ORIGIN).unwrap();
    assert_eq!(
        got.world,
        Some(Births {
            tfr: 2.7,
            mac: 27.8
        })
    );
    assert_eq!(got.countries.keys().collect::<Vec<_>>(), ["AFG", "JPN"]);
    assert_eq!(
        got.countries["AFG"],
        Births {
            tfr: 7.5,
            mac: 29.1
        }
    );
}

#[test]
fn a_missing_column_or_a_bad_or_repeated_row_fails_the_read() {
    let dir = tempfile::tempdir().unwrap();
    let short = HEADER.replace(",MAC", ",Mac");
    let e = read_indicators(&write(dir.path(), &short, &sample()), ORIGIN).unwrap_err();
    assert!(e.ends_with("no column MAC"), "{e}");

    let mut twice = sample();
    twice.push(line(392, "JPN", "Country/Area", 2000, "1.4", "29.0"));
    let e = read_indicators(&write(dir.path(), HEADER, &twice), ORIGIN).unwrap_err();
    assert!(e.ends_with("JPN repeated in 2000"), "{e}");

    for (tfr, mac) in [("", "29.0"), ("0", "29.0"), ("1.4", "-1"), ("1.4", "x")] {
        let mut bad = sample();
        bad.push(line(76, "BRA", "Country/Area", 2000, tfr, mac));
        assert!(
            read_indicators(&write(dir.path(), HEADER, &bad), ORIGIN).is_err(),
            "{tfr:?} {mac:?}"
        );
    }
}

#[test]
fn wpp_2000_has_a_world_row_and_every_country() {
    let Some(path) = cached(INDICATORS) else {
        return;
    };
    let got = read_indicators(&path, ORIGIN).unwrap();
    // WPP 2024: World TFR in 2000 near 2.7, mean age at childbearing near 28.
    let world = got.world.unwrap();
    assert!((2.3..3.2).contains(&world.tfr), "{world:?}");
    assert!((26.0..30.0).contains(&world.mac), "{world:?}");
    assert!(got.countries.len() >= 230, "{}", got.countries.len());
}

/// w is 0.12 up to a TFR of 1.68, 1 from 3, linear between.
#[test]
fn ratios_narrow_at_low_fertility() {
    assert_eq!(
        fertility::ratios(1.2),
        [1.0 + 0.85 * 0.12, 1.0 + 0.5 * 0.12, 1.0, 1.0]
    );
    assert_eq!(fertility::ratios(1.68), fertility::ratios(0.5));
    assert_eq!(fertility::ratios(2.25), [1.425, 1.25, 1.0, 1.0]);
    assert_eq!(fertility::ratios(3.0), [1.85, 1.5, 1.0, 1.0]);
    assert_eq!(fertility::ratios(7.5), fertility::ratios(3.0));
}

/// RFC 0483's test: the mean TFR over women and the mean age over their births equal WPP's
/// within 1e-12 relative; the ratios to secondary and the offsets hold.
#[test]
fn a_row_recentres_on_the_national_tfr_and_mean_age() {
    for (tfr, mac, women) in [
        (7.5, 29.1, [700_001, 200_003, 90_000, 9_996]),
        (2.25, 27.3, [10, 20, 30, 40]),
        (1.37, 29.6, [0, 3, 500, 497]),
        (4.0, 28.0, [5, 0, 0, 0]),
    ] {
        let got = fertility::row(Births { tfr, mac }, women).unwrap();
        let total = women.iter().sum::<u64>() as f64;
        let w = women.map(|n| n as f64 / total);
        let mean: f64 = (0..4).map(|e| w[e] * got.tfr[e]).sum();
        assert!((mean / tfr - 1.0).abs() < 1e-12, "{got:?}");
        let births: f64 = (0..4).map(|e| w[e] * got.tfr[e]).sum();
        let age: f64 = (0..4).map(|e| w[e] * got.tfr[e] * got.mu[e]).sum();
        assert!((age / births / mac - 1.0).abs() < 1e-12, "{got:?}");
        let r = fertility::ratios(tfr);
        for e in 0..4 {
            assert!((got.tfr[e] / got.tfr[2] - r[e]).abs() < 1e-12, "{got:?}");
            assert!(
                (got.mu[e] - got.mu[2] - MU_OFFSET[e]).abs() < 1e-12,
                "{got:?}"
            );
        }
    }
    assert_eq!(MU_OFFSET, [-2.0, -1.0, 0.0, 1.5]);
    let b = Births {
        tfr: 2.0,
        mac: 28.0,
    };
    let e = fertility::row(b, [0; 4]).unwrap_err();
    assert_eq!(e, "no women aged 15 to 49");
    for (tfr, mac) in [
        (0.0, 28.0),
        (f64::NAN, 28.0),
        (2.0, 0.0),
        (2.0, f64::INFINITY),
    ] {
        assert!(fertility::row(Births { tfr, mac }, [1; 4]).is_err());
    }
}

/// A country's weights are its women in bands 15-19 to 45-49: men and other ages do not count.
#[test]
fn a_country_weighs_by_its_women_aged_15_to_49() {
    let mut counts = [[[0u64; 4]; BANDS]; 2];
    counts[0] = [[1_000, 0, 0, 0]; BANDS];
    counts[1][2] = [900, 0, 0, 0];
    counts[1][10] = [0, 0, 0, 900];
    for band in &mut counts[1][3..10] {
        *band = [1, 2, 3, 4];
    }
    let country = Country {
        counts,
        donor: None,
    };
    assert_eq!(fertility::women(&country), [7, 14, 21, 28]);
    let b = Births {
        tfr: 2.5,
        mac: 28.0,
    };
    assert_eq!(
        fertility::country(b, &country).unwrap(),
        fertility::row(b, [7, 14, 21, 28]).unwrap()
    );
    counts[1] = [[0; 4]; BANDS];
    let men = Country {
        counts,
        donor: None,
    };
    assert!(fertility::country(b, &men).is_err());
}

/// A pack country of one WPP economy takes its row as it is; a merged one the mean TFR over its
/// parts' women aged 15 to 49 and the mean age over their births.
#[test]
fn a_merged_country_averages_its_parts() {
    let (srb, mne) = (
        Births {
            tfr: 1.6,
            mac: 26.0,
        },
        Births {
            tfr: 2.0,
            mac: 27.0,
        },
    );
    let indicators = Indicators {
        world: None,
        countries: BTreeMap::from([("SRB".to_owned(), srb), ("MNE".to_owned(), mne)]),
    };
    let pop = |women: f64| {
        let mut p = [[50.0; BANDS]; 2];
        for band in &mut p[1][3..10] {
            *band = women;
        }
        p
    };
    let population = BTreeMap::from([("SRB".to_owned(), pop(3.0)), ("MNE".to_owned(), pop(1.0))]);
    let one = fertility::country_births(&["MNE".to_owned()], &indicators, &BTreeMap::new());
    assert_eq!(one.unwrap(), mne);
    let parts = ["SRB".to_owned(), "MNE".to_owned(), "KOS".to_owned()];
    let got = fertility::country_births(&parts, &indicators, &population).unwrap();
    assert!(
        (got.tfr - (0.75 * 1.6 + 0.25 * 2.0)).abs() < 1e-12,
        "{got:?}"
    );
    let mac = (0.75 * 1.6 * 26.0 + 0.25 * 2.0 * 27.0) / (0.75 * 1.6 + 0.25 * 2.0);
    assert!((got.mac - mac).abs() < 1e-12, "{got:?}");
    assert!(fertility::country_births(&["XXX".to_owned()], &indicators, &population).is_err());
    let no_population = BTreeMap::from([("SRB".to_owned(), pop(3.0))]);
    assert!(fertility::country_births(&parts, &indicators, &no_population).is_err());
}

/// A country without women aged 15 to 49 takes the row of the country whose WPP rows it uses,
/// else the World's; the table has one row per country and education with the estimate flags.
#[test]
fn rows_fall_back_and_columns_follow_country_then_education() {
    let aus = Fertility {
        tfr: [2.0, 1.9, 1.7, 1.7],
        mu: [27.0, 28.0, 29.0, 30.5],
    };
    let world = Fertility {
        tfr: [4.0, 3.2, 2.2, 2.2],
        mu: [26.0, 27.0, 28.0, 29.5],
    };
    let built = BTreeMap::from([("AUS".to_owned(), aus)]);
    let codes = ["AUS", "ATC", "HMD"].map(str::to_owned);
    let via = |c: &str| if c == "ATC" { "AUS" } else { c }.to_owned();
    let rows = fertility::rows(&codes, via, &built, world);
    assert_eq!(rows, [aus, aus, world]);

    let cols = fertility::columns(&rows).unwrap();
    let names: Vec<&str> = cols.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "country",
            "edu",
            "tfr",
            "mu",
            "tfr_estimated",
            "mu_estimated"
        ]
    );
    assert!(cols.iter().all(|(_, c)| c.len() == 12));
    let country = cols[0].1.as_any().downcast_ref::<UInt32Array>().unwrap();
    let edu = cols[1].1.as_any().downcast_ref::<UInt8Array>().unwrap();
    assert_eq!(country.values()[8..], [2, 2, 2, 2]);
    assert_eq!(edu.values()[4..8], [0, 1, 2, 3]);
    let flag = |i: usize| -> Vec<bool> {
        let a = cols[i].1.as_any().downcast_ref::<BooleanArray>().unwrap();
        (0..4).map(|j| a.value(j)).collect()
    };
    assert_eq!(flag(4), [false, false, false, true]);
    assert_eq!(flag(5), [true; 4]);
    let report = fertility::report(&codes, &rows, &built);
    assert!(report.ends_with("2 without women aged 15 to 49 on another row: ATC, HMD"));
}
