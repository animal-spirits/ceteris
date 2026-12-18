//! The WPP 2024 abridged life tables and the mortality standard of 2000 (RFC 0483, ADR 0718).

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use ceteris_pack::econ::mortality;
use ceteris_pack::read::wpp::{EDGES, LIFE_TABLE, read_life_tables};
use common::cached;

/// The origin year of the fixtures and of the 2000 pack.
const ORIGIN: i64 = 2000;

const HEADER: &str = "SortOrder,LocID,Notes,ISO3_code,ISO2_code,SDMX_code,LocTypeID,LocTypeName,ParentID,Location,VarID,Variant,Time,MidPeriod,SexID,Sex,AgeGrp,AgeGrpStart,AgeGrpSpan,mx,qx,px,lx,dx,Lx,Sx,Tx,ex,ax";

/// Rows of one location's table: ages 0, 1, 5, ..., 100 with lx falling by `step` per edge.
fn rows(loc: i64, iso: &str, year: i64, sex: i64, step: f64) -> Vec<String> {
    let ages = std::iter::once(0)
        .chain(std::iter::once(1))
        .chain((1..=20).map(|i| 5 * i));
    ages.map(|a| {
        let i = if a == 1 { 0.5 } else { f64::from(a) / 5.0 };
        let lx = 100_000.0 - step * i;
        let ex = 70.0 - 3.0 * i + f64::from(sex as u8);
        format!(
            "1,{loc},,{iso},,,4,Country/Area,1,X,2,Medium,{year},{year}.5,{sex},S,{a},{a},5,0,0,0,{lx},0,0,0,0,{ex},0"
        )
    })
    .collect()
}

fn write(dir: &Path, lines: &[String]) -> PathBuf {
    let path = dir.join(LIFE_TABLE);
    let text = std::iter::once(format!("\u{feff}{HEADER}"))
        .chain(lines.iter().cloned())
        .collect::<Vec<_>>()
        .join("\n");
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut gz, text.as_bytes()).unwrap();
    fs::write(&path, gz.finish().unwrap()).unwrap();
    path
}

fn sample() -> Vec<String> {
    let mut lines = Vec::new();
    for (loc, iso) in [(900, ""), (4, "AFG")] {
        for sex in [1, 2, 3] {
            for year in [1999, 2000] {
                lines.extend(rows(loc, iso, year, sex, 1000.0 * sex as f64));
            }
        }
    }
    // an aggregate with no ISO code
    lines.extend(rows(5500, "", 2000, 1, 10.0));
    lines
}

#[test]
fn life_tables_of_2000_by_sex_skip_age_1_and_aggregates() {
    let dir = tempfile::tempdir().unwrap();
    let got = read_life_tables(&write(dir.path(), &sample()), ORIGIN).unwrap();
    let world = got.world.unwrap();
    assert_eq!(got.countries.keys().collect::<Vec<_>>(), ["AFG"]);
    assert_eq!(world[0].l[0], 1.0);
    assert_eq!(world[0].l[2], 0.98);
    assert_eq!(world[1].l[20], 0.6);
    assert_eq!(world[1].e[20], 12.0);
    assert_eq!(got.countries["AFG"][0].e[3], 62.0);
}

#[test]
fn a_missing_column_or_age_fails_the_read() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(LIFE_TABLE);
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    std::io::Write::write_all(&mut gz, b"LocID,ISO3_code,Time,SexID,AgeGrpStart,lx\n").unwrap();
    fs::write(&path, gz.finish().unwrap()).unwrap();
    let e = read_life_tables(&path, ORIGIN).unwrap_err();
    assert!(e.ends_with("no column ex"), "{e}");

    let mut lines = sample();
    lines.retain(|l| !(l.starts_with("1,4,") && l.contains(",2000,2000.5,2,S,85,")));
    let e = read_life_tables(&write(dir.path(), &lines), ORIGIN).unwrap_err();
    assert!(e.ends_with("AFG sex 1 has no age 85 in 2000"), "{e}");
}

#[test]
fn the_standard_is_the_world_table_row_by_sex_and_age() {
    let dir = tempfile::tempdir().unwrap();
    let got = read_life_tables(&write(dir.path(), &sample()), ORIGIN).unwrap();
    let standard = mortality::standard(&got).unwrap();
    let cols = mortality::columns(standard);
    let names: Vec<&str> = cols.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["sex", "age", "l", "e"]);
    assert!(cols.iter().all(|(_, c)| c.len() == 2 * EDGES));
    let mut bad = got;
    bad.world.as_mut().unwrap()[1].l[7] = 0.99;
    assert!(mortality::standard(&bad).is_err());
    bad.world = None;
    assert!(mortality::standard(&bad).unwrap_err().contains("no World"));
}

#[test]
fn wpp_2000_has_a_world_table_and_every_country() {
    let Some(path) = cached(LIFE_TABLE) else {
        return;
    };
    let got = read_life_tables(&path, ORIGIN).unwrap();
    let standard = mortality::standard(&got).unwrap();
    // WPP 2024: World e0 in 2000 near 64 for men and 69 for women.
    assert!((60.0..68.0).contains(&standard[0].e[0]), "{standard:?}");
    assert!((65.0..73.0).contains(&standard[1].e[0]), "{standard:?}");
    assert!(got.countries.len() >= 230, "{}", got.countries.len());
}

/// A smooth Gompertz-like table on the edges; e is a placeholder but for e at 100.
fn gompertz(scale: f64, e100: f64) -> ceteris_pack::read::wpp::Table {
    let mut l = [1.0; EDGES];
    for (i, v) in l.iter_mut().enumerate().skip(1) {
        let x = 5.0 * i as f64;
        *v = libm::exp(-scale * 0.0003 * (libm::exp(0.085 * x) - 1.0) - 0.02);
    }
    let mut e = [50.0; EDGES];
    e[EDGES - 1] = e100;
    ceteris_pack::read::wpp::Table { l, e }
}

/// Tables made at a known level and slope on the standard fit back exactly, both sexes pooled.
#[test]
fn a_brass_table_fits_back_to_its_level_and_slope() {
    let st = [gompertz(1.0, 2.0), gompertz(0.7, 2.4)];
    let made = st.clone().map(|s| ceteris_pack::read::wpp::Table {
        l: mortality::survivors(-0.4, 1.1, &s),
        e: s.e,
    });
    let f = mortality::fit(&made, &st);
    assert!((f.alpha + 0.4).abs() < 1e-12, "{f:?}");
    assert!((f.beta - 1.1).abs() < 1e-12, "{f:?}");
    assert!(f.residual < 1e-12);
}

/// e15 of a table with no deaths after 15 is 85 years plus e100.
#[test]
fn e15_counts_person_years_to_the_open_band() {
    assert_eq!(mortality::e15(&[1.0; EDGES], 3.0), 88.0);
}

/// The levels give the gaps of 0, 1, 3, 5 years and the education-weighted mean e15 is the
/// national one; higher education has the lower alpha.
#[test]
fn education_levels_hold_the_gaps_and_the_national_mean() {
    let st = [gompertz(1.0, 2.0), gompertz(0.7, 2.4)];
    let f = mortality::Fit {
        alpha: 0.1,
        beta: 1.0,
        residual: 0.0,
    };
    let (e100, w, edu) = ([2.0, 2.4], [0.48, 0.52], [0.3, 0.4, 0.2, 0.1]);
    let at = |a: f64| -> f64 {
        (0..2)
            .map(|s| w[s] * mortality::e15(&mortality::survivors(a, f.beta, &st[s]), e100[s]))
            .sum()
    };
    let national = at(f.alpha);
    let a = mortality::education_levels(f, &st, e100, w, edu, national).unwrap();
    let e: Vec<f64> = a.iter().map(|&x| at(x)).collect();
    for k in 1..4 {
        assert!((e[k] - e[0] - mortality::E15_GAP[k]).abs() < 1e-9, "{e:?}");
    }
    let mean: f64 = e.iter().zip(edu).map(|(x, w)| x * w).sum();
    assert!((mean - national).abs() < 1e-9);
    assert!(a.windows(2).all(|p| p[1] < p[0]));
    assert!(mortality::education_levels(f, &st, e100, w, edu, 500.0).is_err());
}

/// A country's row: its own WPP e100 by sex, levels from its adults' education, and a split
/// country's tables averaged by its parts' population.
#[test]
fn a_country_row_comes_from_its_tables_and_cohorts() {
    use ceteris_pack::econ::cohorts::Country;
    use ceteris_pack::read::wpp::{BANDS, LifeTables};
    let st = [gompertz(1.0, 2.0), gompertz(0.7, 2.4)];
    let own = [gompertz(1.3, 1.8), gompertz(0.9, 2.2)];
    let mut counts = [[[0u64; 4]; BANDS]; 2];
    for sex in &mut counts {
        sex[1] = [100, 0, 0, 0];
        for band in &mut sex[3..] {
            *band = [40, 30, 20, 10];
        }
    }
    let country = Country {
        counts,
        donor: None,
    };
    let m = mortality::country(&own, &st, &country).unwrap();
    assert_eq!(m.e100, [1.8, 2.2]);
    assert!(m.alpha_edu.windows(2).all(|p| p[1] < p[0]));
    let cols = mortality::country_columns(&[m.clone(), m]);
    let names: Vec<&str> = cols.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names,
        [
            "country",
            "beta",
            "alpha",
            "alpha_edu0",
            "alpha_edu1",
            "alpha_edu2",
            "alpha_edu3",
            "e100_male",
            "e100_female",
            "residual"
        ]
    );
    assert!(cols.iter().all(|(_, c)| c.len() == 2));

    let tables = LifeTables {
        world: None,
        countries: [
            ("SRB".to_owned(), own.clone()),
            ("MNE".to_owned(), st.clone()),
        ]
        .into_iter()
        .collect(),
    };
    let pop = |n: f64| [[n; BANDS]; 2];
    let population = [("SRB".to_owned(), pop(3.0)), ("MNE".to_owned(), pop(1.0))]
        .into_iter()
        .collect();
    let parts = ["SRB".to_owned(), "MNE".to_owned()];
    let got = mortality::country_tables(&parts, &tables, &population).unwrap();
    assert!((got[0].l[10] - (0.75 * own[0].l[10] + 0.25 * st[0].l[10])).abs() < 1e-15);
    assert!(mortality::country_tables(&["XXX".to_owned()], &tables, &population).is_err());
}

/// ADRs 0734, 0735: a country without adults takes the row of the country whose WPP rows it
/// uses, else the standard's line; a fitted country keeps its own.
#[test]
fn a_country_without_adults_takes_its_rows_country_row_else_the_standard() {
    use ceteris_pack::econ::cohorts::Country;
    use ceteris_pack::read::wpp::BANDS;
    use std::collections::BTreeMap;
    let st = [gompertz(1.0, 2.0), gompertz(0.7, 2.4)];
    let mut counts = [[[0u64; 4]; BANDS]; 2];
    counts[0][1] = [5, 0, 0, 0];
    let children = Country {
        counts,
        donor: None,
    };
    assert!(!mortality::has_adults(&children));
    assert!(mortality::country(&st, &st, &children).is_err());
    counts[1][4] = [0, 1, 0, 0];
    assert!(mortality::has_adults(&Country {
        counts,
        donor: None,
    }));

    let standard = mortality::standard_row(&st);
    assert_eq!(standard.fit.beta, 1.0);
    assert_eq!(standard.fit.alpha, 0.0);
    assert_eq!(standard.alpha_edu, [0.0; 4]);
    assert_eq!(standard.e100, [2.0, 2.4]);

    let aus = mortality::CountryMortality {
        fit: mortality::Fit {
            alpha: -0.3,
            beta: 0.9,
            residual: 0.01,
        },
        alpha_edu: [0.1, 0.0, -0.2, -0.4],
        e100: [2.1, 2.5],
    };
    let fitted: BTreeMap<String, _> = [("AUS".to_owned(), aus.clone())].into_iter().collect();
    let codes = ["AUS", "ATC", "HMD"].map(str::to_owned);
    let via = |c: &str| if c == "ATC" { "AUS" } else { c }.to_owned();
    let got = mortality::rows(&codes, via, &fitted, &st);
    assert_eq!(got, [aus.clone(), aus, standard]);
}
