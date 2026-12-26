//! The WPP 2024 abridged life tables and the 2000 mortality tables (RFC 0547, ADRs 0895 to
//! 0898; RFC 0483's ADR 0723; RFC 0489's fallbacks).

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use ceteris_pack::econ::cohorts::Country;
use ceteris_pack::econ::mortality::{self, CountryMortality, E15_GAP};
use ceteris_pack::read::wpp::{
    BANDS, EDGES, INDICATORS, Infant, InfantRows, LIFE_TABLE, LifeTables, Table,
    read_crude_death_rates, read_infant_rows, read_life_tables, read_rates,
};
use common::cached;

/// The origin year of the fixtures and of the 2000 pack.
const ORIGIN: i64 = 2000;

const HEADER: &str = "SortOrder,LocID,Notes,ISO3_code,ISO2_code,SDMX_code,LocTypeID,LocTypeName,ParentID,Location,VarID,Variant,Time,MidPeriod,SexID,Sex,AgeGrp,AgeGrpStart,AgeGrpSpan,mx,qx,px,lx,dx,Lx,Sx,Tx,ex,ax";

/// Rows of one location's table: ages 0, 1, 5, ..., 100 with lx falling by `step` per edge,
/// mx of `0.001 i` at edge i (0.5 at age 1) and Lx of 1000 at ages 0 and 1.
fn rows(loc: i64, iso: &str, year: i64, sex: i64, step: f64) -> Vec<String> {
    let ages = std::iter::once(0)
        .chain(std::iter::once(1))
        .chain((1..=20).map(|i| 5 * i));
    ages.map(|a| {
        let i = if a == 1 { 0.5 } else { f64::from(a) / 5.0 };
        let lx = 100_000.0 - step * i;
        let ex = 70.0 - 3.0 * i + f64::from(sex as u8);
        let mx = 0.001 * i;
        let big_lx = if a <= 1 { 1000.0 } else { 5.0 * lx };
        format!(
            "1,{loc},,{iso},,,4,Country/Area,1,X,2,Medium,{year},{year}.5,{sex},S,{a},{a},5,{mx},0,0,{lx},0,{big_lx},0,0,{ex},0"
        )
    })
    .collect()
}

fn write(dir: &Path, name: &str, header: &str, lines: &[String]) -> PathBuf {
    let path = dir.join(name);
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

/// l and e at the edges, m of each band from them; band 0-4 joins the rows of ages 0 and 1:
/// its deaths `l_0 - l_5` over `L_0 + L_1`.
#[test]
fn life_tables_of_2000_by_sex_join_ages_0_and_1_and_skip_aggregates() {
    let dir = tempfile::tempdir().unwrap();
    let got = read_life_tables(&write(dir.path(), LIFE_TABLE, HEADER, &sample()), ORIGIN).unwrap();
    let world = got.world.unwrap();
    assert_eq!(got.countries.keys().collect::<Vec<_>>(), ["AFG"]);
    assert_eq!(world[0].l[0], 1.0);
    assert_eq!(world[0].l[2], 0.98);
    assert_eq!(world[1].l[20], 0.6);
    assert_eq!(world[1].e[20], 12.0);
    assert!((world[1].m[7] - 0.007).abs() < 1e-15);
    // (1 - 0.98) / (0.01 + 0.01) for the men, whose lx falls by 1000 an edge
    assert!((world[0].m[0] - 0.5).abs() < 1e-12, "{}", world[0].m[0]);
    assert_eq!(got.countries["AFG"][0].e[3], 62.0);
}

/// The rows of ages 0 and 1 by location and sex, radix 1, the World's apart and aggregates
/// aside; a location without its row of age 1 fails the read (RFC 0556).
#[test]
fn infant_rows_of_2000_by_country_and_sex() {
    let dir = tempfile::tempdir().unwrap();
    let path = write(dir.path(), LIFE_TABLE, HEADER, &sample());
    let got = read_infant_rows(&path, ORIGIN).unwrap();
    assert_eq!(got.countries.keys().collect::<Vec<_>>(), ["AFG"]);
    // the men's lx falls by 1000 an edge, so by 500 at age 1; the women's by twice that
    for rows in [got.countries["AFG"], got.world.unwrap()] {
        for (s, l1) in [(0, 0.995), (1, 0.99)] {
            let want = Infant {
                m0: 0.0,
                l1,
                big_l0: 0.01,
                m1: 0.0005,
                big_l1: 0.01,
            };
            let row = rows[s];
            for (g, w) in [
                (row.m0, want.m0),
                (row.l1, want.l1),
                (row.big_l0, want.big_l0),
                (row.m1, want.m1),
                (row.big_l1, want.big_l1),
            ] {
                assert!((g - w).abs() < 1e-15, "sex {s}: {row:?} against {want:?}");
            }
        }
    }
    let mut lines = sample();
    lines.retain(|l| !(l.starts_with("1,4,") && l.contains(",2000,2000.5,2,S,1,")));
    let e = read_infant_rows(&write(dir.path(), LIFE_TABLE, HEADER, &lines), ORIGIN).unwrap_err();
    assert!(e.ends_with("AFG sex 1 has no age 1 in 2000"), "{e}");
}

/// WPP's births of 2000 in thousands by ISO code, aggregates aside; a negative count is refused.
#[test]
fn births_of_2000_by_country() {
    let dir = tempfile::tempdir().unwrap();
    let header = "SortOrder,LocID,Notes,ISO3_code,ISO2_code,SDMX_code,LocTypeID,LocTypeName,ParentID,Location,VarID,Variant,Time,Births";
    let line = |loc: i64, iso: &str, year: i64, b: &str| {
        format!("1,{loc},,{iso},,,4,X,1,X,2,Medium,{year},{b}")
    };
    let lines = [
        line(900, "", 2000, "130000"),
        line(4, "AFG", 1999, "900.5"),
        line(4, "AFG", 2000, "925.25"),
    ];
    let got = read_rates(
        &write(dir.path(), INDICATORS, header, &lines),
        ORIGIN,
        "Births",
    )
    .unwrap();
    assert_eq!(got, BTreeMap::from([("AFG".into(), 925.25)]));
    let bad = [line(4, "AFG", 2000, "-1")];
    assert!(
        read_rates(
            &write(dir.path(), INDICATORS, header, &bad),
            ORIGIN,
            "Births"
        )
        .is_err()
    );
}

#[test]
fn a_missing_column_or_age_fails_the_read() {
    let dir = tempfile::tempdir().unwrap();
    let e = read_life_tables(
        &write(
            dir.path(),
            LIFE_TABLE,
            "LocID,ISO3_code,Time,SexID,AgeGrpStart,lx,mx,Lx",
            &[],
        ),
        ORIGIN,
    )
    .unwrap_err();
    assert!(e.ends_with("no column ex"), "{e}");

    let mut lines = sample();
    lines.retain(|l| !(l.starts_with("1,4,") && l.contains(",2000,2000.5,2,S,85,")));
    let e = read_life_tables(&write(dir.path(), LIFE_TABLE, HEADER, &lines), ORIGIN).unwrap_err();
    assert!(e.ends_with("AFG sex 1 has no age 85 in 2000"), "{e}");

    let mut lines = sample();
    lines.retain(|l| !(l.starts_with("1,4,") && l.contains(",2000,2000.5,1,S,1,")));
    let e = read_life_tables(&write(dir.path(), LIFE_TABLE, HEADER, &lines), ORIGIN).unwrap_err();
    assert!(e.ends_with("AFG sex 0 has no age 1 in 2000"), "{e}");
}

/// The World's tables are the fallback line; a table that does not fall from 1 is refused.
#[test]
fn the_world_table_is_checked() {
    let dir = tempfile::tempdir().unwrap();
    let got = read_life_tables(&write(dir.path(), LIFE_TABLE, HEADER, &sample()), ORIGIN).unwrap();
    assert!(mortality::world(&got).is_ok());
    let mut bad = got;
    bad.world.as_mut().unwrap()[1].l[7] = 0.99;
    assert!(mortality::world(&bad).is_err());
    bad.world = None;
    assert!(mortality::world(&bad).unwrap_err().contains("no World"));
}

/// The crude death rates of the indicators, by ISO code, aggregates aside.
#[test]
fn crude_death_rates_of_2000_by_country() {
    let dir = tempfile::tempdir().unwrap();
    let header = "SortOrder,LocID,Notes,ISO3_code,ISO2_code,SDMX_code,LocTypeID,LocTypeName,ParentID,Location,VarID,Variant,Time,CDR";
    let line = |loc: i64, iso: &str, year: i64, cdr: &str| {
        format!("1,{loc},,{iso},,,4,X,1,X,2,Medium,{year},{cdr}")
    };
    let lines = [
        line(900, "", 2000, "8.5"),
        line(4, "AFG", 1999, "13.0"),
        line(4, "AFG", 2000, "12.5"),
        line(752, "SWE", 2000, "10.53"),
    ];
    let got =
        read_crude_death_rates(&write(dir.path(), INDICATORS, header, &lines), ORIGIN).unwrap();
    assert_eq!(
        got,
        BTreeMap::from([("AFG".into(), 12.5), ("SWE".into(), 10.53)])
    );
    let bad = [line(4, "AFG", 2000, "-1")];
    assert!(read_crude_death_rates(&write(dir.path(), INDICATORS, header, &bad), ORIGIN).is_err());
}

#[test]
fn wpp_2000_has_a_world_table_and_every_country() {
    let Some(path) = cached(LIFE_TABLE) else {
        return;
    };
    let got = read_life_tables(&path, ORIGIN).unwrap();
    let world = mortality::world(&got).unwrap();
    // WPP 2024: World e0 in 2000 near 64 for men and 69 for women.
    assert!((60.0..68.0).contains(&world[0].e[0]), "{world:?}");
    assert!((65.0..73.0).contains(&world[1].e[0]), "{world:?}");
    assert!(got.countries.len() >= 230, "{}", got.countries.len());
    for (code, t) in &got.countries {
        mortality::valid(code, t).unwrap();
    }
}

/// A Gompertz-Makeham table on the edges with its band rates: `scale` multiplies the senescent
/// hazard, `young` adds a constant one; e is a placeholder but for e at 100.
fn gompertz(scale: f64, young: f64, e100: f64) -> Table {
    let cumulative = |x: f64| young * x + scale * 0.00005 * (libm::exp(0.09 * x) - 1.0) / 0.09;
    let mut l = [1.0; EDGES];
    let mut m = [0.0; EDGES];
    for i in 0..EDGES {
        let x = 5.0 * i as f64;
        l[i] = libm::exp(-cumulative(x) - if i > 0 { 0.02 } else { 0.0 });
        m[i] = (cumulative(x + 5.0) - cumulative(x)) / 5.0;
    }
    m[0] += 0.02 / 5.0;
    m[EDGES - 1] = 1.0 / e100;
    let mut e = [50.0; EDGES];
    e[EDGES - 1] = e100;
    Table { l, e, m }
}

/// Cohorts with more schooling in the young: education e's share falls with age above 15 for
/// e > 0; a few more women; bands below 15 at education 0.
fn cohorts(scale: u64) -> Country {
    let mut counts = [[[0u64; 4]; BANDS]; 2];
    for (s, sex) in counts.iter_mut().enumerate() {
        for (a, band) in sex.iter_mut().enumerate() {
            let n = scale * (1000 - 40 * a as u64) + 30 * s as u64;
            if a < mortality::AGE_15 {
                *band = [n, 0, 0, 0];
            } else {
                let old = (a - mortality::AGE_15) as u64;
                *band = [
                    n / 10 + 20 * old,
                    n / 3,
                    n / 3,
                    n / 4 - 10 * old.min(n / 40),
                ];
            }
        }
    }
    Country {
        counts,
        donor: None,
    }
}

fn national() -> [Table; 2] {
    [gompertz(1.2, 0.0008, 1.8), gompertz(0.7, 0.0005, 2.2)]
}

/// Rows of ages 0 and 1 for `tables`, by sex: 60 percent of band 0-4's deaths in the first
/// year, deaths at 0.3 years on average in age 0 and mid-interval from 1 to 5.
fn infant_of(tables: &[Table; 2]) -> [Infant; 2] {
    std::array::from_fn(|s| {
        let l5 = tables[s].l[1];
        let l1 = 1.0 - 0.6 * (1.0 - l5);
        let (big_l0, big_l1) = (0.3 + 0.7 * l1, 2.0 * (l1 + l5));
        Infant {
            m0: (1.0 - l1) / big_l0,
            l1,
            big_l0,
            m1: (l1 - l5) / big_l1,
            big_l1,
        }
    })
}

/// [`mortality::country`] on `tables` with their rows of ages 0 and 1 and 1000 births.
fn built(
    tables: &[Table; 2],
    c: &Country,
) -> Result<(CountryMortality, mortality::Checked), String> {
    mortality::country(tables, &infant_of(tables), 1000.0, c)
}

/// ADRs 0895, 0896 and 0898 on a synthetic country: beta 1 and national alpha 0, the standard
/// is the national table to 15; on the cohorts every band and sex dies at the national table's
/// monthly risk within 1e-9 (bands 0 to 2 at alpha 0, the rest on the education mix), the e15
/// gaps are 0, 1, 3, 5 within 1e-9 years, the levels are a fixed point within 1e-10 and fall
/// with education, e100 is the table's, and the kernel's death rates are the
/// table's m within a hundredth.
#[test]
fn a_country_on_its_own_table_reproduces_its_band_risks_and_gaps() {
    let (t, c) = (national(), cohorts(3));
    let (row, checked) = built(&t, &c).unwrap();
    assert_eq!((row.beta, row.alpha), (1.0, 0.0));
    assert_eq!(row.alpha_edu[0], 0.0);
    assert!(
        row.alpha_edu.windows(2).all(|p| p[1] < p[0]),
        "{:?}",
        row.alpha_edu
    );
    assert_eq!(row.e100, [1.8, 2.2]);
    assert_eq!(row.e, [t[0].e, t[1].e]);
    for (s, table) in t.iter().enumerate() {
        assert_eq!(
            row.standard[s][..=mortality::AGE_15],
            table.l[..=mortality::AGE_15]
        );
        // the reference differs from the national table above 15: the education mix is not
        // education 0
        assert!(row.standard[s][10] != table.l[10]);
        assert!(row.standard[s].windows(2).all(|p| p[1] <= p[0]));
        for a in 0..EDGES {
            let q = mortality::mix_risk(&row, &c, s, a).unwrap();
            let want = mortality::national_risk(&table.l, table.e[EDGES - 1], a);
            assert!(
                (q / want - 1.0).abs() <= 1e-9,
                "sex {s} band {a}: {q} against {want}"
            );
        }
    }
    assert!(checked.risk <= mortality::RISK_TOLERANCE);
    assert!(checked.e15 <= mortality::E15_TOLERANCE);
    assert!(checked.rounds >= 1);
    // e15 by education, sexes weighted by the adults
    let w = mortality::adult_weights(&c).unwrap();
    let e15 = |alpha: f64| -> f64 {
        (0..2)
            .map(|s| {
                w[s] * mortality::e15(
                    &mortality::survivors(alpha, 1.0, &row.standard[s]),
                    row.e100[s],
                )
            })
            .sum()
    };
    for (e, (&alpha, want)) in row.alpha_edu.iter().zip(E15_GAP).enumerate().skip(1) {
        let gap = e15(alpha) - e15(0.0);
        assert!((gap - want).abs() <= 1e-9, "education {e}: {gap}");
    }
    // a fixed point: the levels on the final reference are the row's within 1e-10
    let again = mortality::levels(&row.standard, row.e100, w).unwrap();
    for e in 0..4 {
        assert!((again[e] - row.alpha_edu[e]).abs() <= 1e-10, "{again:?}");
    }
    // the kernel's rates sit on the table's m but for the spread of the levels' hazards about
    // the mix; a wrong rate factor shows (ADR 0958)
    let rows = infant_of(&t);
    assert_eq!(row.rate_gap, mortality::rate_gap(&row, &t, &rows, &c));
    assert!(
        row.rate_gap > 0.0 && row.rate_gap < 0.01,
        "{}",
        row.rate_gap
    );
    let mut wrong = row.clone();
    wrong.life.factor[1][9] *= 2.0;
    let gap = mortality::rate_gap(&wrong, &t, &rows, &c);
    assert!((gap - 1.0).abs() < 0.02, "{gap}");
}

/// A band without persons of one sex takes the education mix of the nearest band below it, so
/// the reference is defined there; the check counts only bands with persons.
#[test]
fn an_empty_band_takes_the_mix_below_it() {
    let t = national();
    let mut c = cohorts(2);
    c.counts[0][19] = [0; 4];
    c.counts[1][17] = [0; 4];
    let shares = mortality::shares(&c);
    assert_eq!(shares[0][19], shares[0][18]);
    assert_eq!(shares[1][17], shares[1][16]);
    let (row, _) = built(&t, &c).unwrap();
    assert!(mortality::mix_risk(&row, &c, 0, 19).is_none());
    let q = mortality::mix_risk(&row, &c, 0, 18).unwrap();
    let want = mortality::national_risk(&t[0].l, 1.8, 18);
    assert!((q / want - 1.0).abs() <= 1e-9);
}

/// ADR 0898: rows that break an identity are refused, naming it.
#[test]
fn a_row_off_the_national_risk_or_the_gaps_fails_the_check() {
    let (t, c) = (national(), cohorts(3));
    let (row, _) = built(&t, &c).unwrap();
    let l = [t[0].l, t[1].l];
    assert!(mortality::check(&row, &l, &c).is_ok());
    let mut off = row.clone();
    off.alpha_edu[2] += 1e-6;
    let err = mortality::check(&off, &l, &c).unwrap_err();
    assert!(
        err.contains("ADR 0898") && err.contains("relative gap"),
        "{err}"
    );
    let mut off = row;
    off.standard[1][12] *= 1.0 - 1e-6;
    assert!(mortality::check(&off, &l, &c).is_err());
}

/// The levels of education 1 to 3 hold the gaps on any reference, and an e15 out of reach is
/// an error.
#[test]
fn levels_hold_the_gaps_on_a_reference() {
    let t = national();
    let reference = [t[0].l, t[1].l];
    let w = [0.48, 0.52];
    let a = mortality::levels(&reference, [1.8, 2.2], w).unwrap();
    assert_eq!(a[0], 0.0);
    assert!(a.windows(2).all(|p| p[1] < p[0]));
    // a table where nobody reaches 20 has no level 5 years of e15 above it at alpha 20
    let mut short = reference;
    for sex in &mut short {
        sex[4..].fill(1e-300);
    }
    assert!(mortality::levels(&short, [0.1, 0.1], w).is_err());
}

/// e15 of a table with no deaths after 15 is 85 years plus e100.
#[test]
fn e15_counts_person_years_to_the_open_band() {
    assert_eq!(mortality::e15(&[1.0; EDGES], 3.0), 88.0);
}

/// Two parts for the split-country tests: Serbia on [`national`], Montenegro on a higher
/// mortality, each with its rows of ages 0 and 1; men 3 persons a band against 1 (3 in band 45-49), women 3 against 1 (22 in band
/// 0-4, none in the open band).
fn two_parts() -> (LifeTables, InfantRows, BTreeMap<String, [[f64; BANDS]; 2]>) {
    // band 0-4's rate from the rows of ages 0 and 1, as `read_life_tables` sets it (ADR 0897)
    let with_rows = |mut t: [Table; 2]| {
        let rows = infant_of(&t);
        for (t, r) in t.iter_mut().zip(rows) {
            t.m[0] = (1.0 - t.l[1]) / (r.big_l0 + r.big_l1);
            // e from the part's own l and m, so each part is a life table
            let mut lived = t.l[EDGES - 1] * t.e[EDGES - 1];
            for b in (0..EDGES - 1).rev() {
                lived += (t.l[b] - t.l[b + 1]) / t.m[b];
                t.e[b] = lived / t.l[b];
            }
        }
        t
    };
    let own = with_rows(national());
    let other = with_rows([gompertz(2.0, 0.001, 1.5), gompertz(1.5, 0.0008, 1.9)]);
    let rows = InfantRows {
        world: None,
        countries: [
            ("SRB".to_owned(), infant_of(&own)),
            ("MNE".to_owned(), infant_of(&other)),
        ]
        .into_iter()
        .collect(),
    };
    let tables = LifeTables {
        world: None,
        countries: [("SRB".to_owned(), own), ("MNE".to_owned(), other)]
            .into_iter()
            .collect(),
    };
    let mut mne = [[1.0; BANDS]; 2];
    mne[0][9] = 3.0;
    mne[1][0] = 22.0;
    let mut srb = [[3.0; BANDS]; 2];
    srb[1][BANDS - 1] = 0.0;
    mne[1][BANDS - 1] = 0.0;
    let population = [("SRB".to_owned(), srb), ("MNE".to_owned(), mne)]
        .into_iter()
        .collect();
    (tables, rows, population)
}

/// ADR 0913's table before RFC 0564, the oracle of what the fix changes: l and e averaged by
/// each part's persons of the sex (l_0 kept at 1), m by its persons of the sex and band.
fn averaged(parts: &[&[Table; 2]], population: &[&[[f64; BANDS]; 2]]) -> [Table; 2] {
    std::array::from_fn(|s| {
        let total: f64 = population.iter().map(|p| p[s].iter().sum::<f64>()).sum();
        let mut o = Table {
            l: [0.0; EDGES],
            e: [0.0; EDGES],
            m: [0.0; EDGES],
        };
        for (t, p) in parts.iter().zip(population) {
            let w = p[s].iter().sum::<f64>() / total;
            for i in 0..EDGES {
                o.l[i] += w * t[s].l[i];
                o.e[i] += w * t[s].e[i];
            }
        }
        o.l[0] = 1.0;
        for i in 0..EDGES {
            let band: f64 = population.iter().map(|p| p[s][i]).sum();
            o.m[i] = if band > 0.0 {
                parts
                    .iter()
                    .zip(population)
                    .map(|(t, p)| p[s][i] * t[s].m[i])
                    .sum::<f64>()
                    / band
            } else {
                parts
                    .iter()
                    .zip(population)
                    .map(|(t, p)| p[s].iter().sum::<f64>() / total * t[s].m[i])
                    .sum()
            };
        }
        o
    })
}

/// ADR 0923's e0 of the [`mortality::life`] flows of `table` and `infant`: each kernel group
/// dies at its table rate (the rate factor times the hazard) and leaves at its exit rate, the
/// open group at `1 / e100`.
fn stationary_e0(table: &Table, infant: &Infant, life: &mortality::Life, s: usize) -> f64 {
    let (mut l, mut e) = (1.0, 0.0);
    for g in 0..mortality::GROUPS {
        let m = match g {
            0 => infant.m0,
            1 => infant.m1,
            _ => table.m[g - 1],
        };
        let x = life.exit[s][g];
        e += l / (m + x);
        l *= x / (m + x);
    }
    e + l * table.e[EDGES - 1]
}

/// RFC 0564, ADRs 0941 and 0944: a split country's table is the life table of its parts' pooled
/// rates. Its e0 is the e0 of its own l and m and of its kernel flows, which ADR 0913's
/// averaging misses; its m above band 0-4 is the persons-weighted mean as before; each band's q
/// is Preston et al.'s with the deaths-weighted a; band 0-4 keeps the parts' deaths.
#[test]
fn a_split_country_table_is_the_life_table_of_its_pooled_rates() {
    let (tables, rows, population) = two_parts();
    let parts = ["SRB".to_owned(), "MNE".to_owned()];
    let (got, infant) = mortality::country_tables(&parts, &tables, &rows, &population).unwrap();
    let (srb, mne) = (&tables.countries["SRB"], &tables.countries["MNE"]);
    let (p_srb, p_mne) = (&population["SRB"], &population["MNE"]);
    let before = averaged(&[srb, mne], &[p_srb, p_mne]);
    let life = mortality::life(&got, &infant, 0.0).unwrap();
    for s in 0..2 {
        let t = &got[s];
        assert_eq!(t.l[0], 1.0);
        let implied = mortality::implied_e0(t);
        assert!(
            (t.e[0] - implied).abs() < 1e-9,
            "sex {s}: {} against {implied}",
            t.e[0]
        );
        let kernel = stationary_e0(t, &infant[s], &life, s);
        assert!(
            (t.e[0] - kernel).abs() < 1e-9,
            "sex {s}: {} against {kernel}",
            t.e[0]
        );
        // the averaging of ADR 0913 is not a life table: the same check fails on it
        let gap = before[s].e[0] - mortality::implied_e0(&before[s]);
        assert!(gap.abs() > 1e-3, "sex {s}: ADR 0913's table is {gap} off");
        assert_eq!(t.e[EDGES - 1], 1.0 / t.m[EDGES - 1]);
        for b in 1..EDGES {
            assert_eq!(
                t.m[b].to_bits(),
                before[s].m[b].to_bits(),
                "sex {s} band {b}"
            );
        }
        // Preston et al. (2001): q = n m / (1 + (n - a) m), a the parts' deaths-weighted a
        for b in 1..EDGES - 1 {
            let (mut deaths, mut weighted) = (0.0, 0.0);
            for (part, p) in [(srb, p_srb), (mne, p_mne)] {
                let (l, m) = (&part[s].l, part[s].m[b]);
                let d = l[b] - l[b + 1];
                let a = 1.0 / m - 5.0 * l[b + 1] / d;
                let w = if population.values().map(|p| p[s][b]).sum::<f64>() > 0.0 {
                    p[s][b]
                } else {
                    p[s].iter().sum()
                };
                deaths += w * m;
                weighted += w * m * a;
            }
            let (m, a) = (t.m[b], weighted / deaths);
            let q = 5.0 * m / (1.0 + (5.0 - a) * m);
            let got_q = 1.0 - t.l[b + 1] / t.l[b];
            assert!(
                (got_q / q - 1.0).abs() < 1e-12,
                "sex {s} band {b}: {got_q} against {q}"
            );
        }
        // band 0-4: the parts' deaths over persons, at ages 0 and 1-4 split by L_0 : L_1-4
        let (mut exposure_0, mut exposure_1, mut deaths, mut persons) = (0.0, 0.0, 0.0, 0.0);
        for code in ["SRB", "MNE"] {
            let (r, p, part) = (
                rows.countries[code][s],
                population[code][s][0],
                &tables.countries[code],
            );
            let young = r.big_l0 + r.big_l1;
            exposure_0 += p * r.big_l0 / young;
            exposure_1 += p * r.big_l1 / young;
            deaths += p * part[s].m[0];
            persons += p;
        }
        let pooled = (exposure_0 * infant[s].m0 + exposure_1 * infant[s].m1) / persons;
        assert!((pooled / (deaths / persons) - 1.0).abs() < 1e-12, "sex {s}");
        assert_eq!(
            t.m[0],
            (1.0 - t.l[1]) / (infant[s].big_l0 + infant[s].big_l1)
        );
    }
    assert!(mortality::valid("the split country", &got).is_ok());
    let none = ["XXX".to_owned()];
    assert!(mortality::country_tables(&none, &tables, &rows, &population).is_err());
}

/// RFC 0564, ADR 0943: a country with one part keeps its part's l, e and rows of ages 0 and 1
/// bit for bit, and its m through the persons-weighted expression it had (`P m / P`), so its row
/// is as built before; a split country of which only one part has persons is that part.
#[test]
fn an_unsplit_country_keeps_its_table_bit_for_bit() {
    let (tables, rows, mut population) = two_parts();
    let srb = tables.countries["SRB"].clone();
    // persons chosen so that P m / P is not m in some bands
    let mut p = [[0.0; BANDS]; 2];
    for (s, sex) in p.iter_mut().enumerate() {
        for (i, x) in sex.iter_mut().enumerate() {
            *x = 1234.567 + 89.123 * i as f64 + 7.77 * s as f64;
        }
    }
    population.insert("SRB".to_owned(), p);
    let check = |parts: &[String], population: &BTreeMap<String, [[f64; BANDS]; 2]>| {
        let (got, infant) = mortality::country_tables(parts, &tables, &rows, population).unwrap();
        assert_eq!(infant, rows.countries["SRB"]);
        for s in 0..2 {
            assert_eq!(got[s].l.map(f64::to_bits), srb[s].l.map(f64::to_bits));
            assert_eq!(got[s].e.map(f64::to_bits), srb[s].e.map(f64::to_bits));
            for (i, (&p, &m)) in p[s].iter().zip(&srb[s].m).enumerate() {
                let before = (p * m) / p;
                assert_eq!(got[s].m[i].to_bits(), before.to_bits(), "sex {s} band {i}");
            }
        }
    };
    check(&["SRB".to_owned()], &population);
    population.remove("MNE");
    check(&["SRB".to_owned(), "MNE".to_owned()], &population);
}

/// ADRs 0734, 0735: a country without adults takes the row of the country whose WPP rows it
/// uses, standard included, else the World line; a built country keeps its own.
#[test]
fn a_country_without_adults_takes_its_rows_country_row_else_the_world_line() {
    let world = [gompertz(3.0, 0.004, 2.0), gompertz(2.5, 0.003, 2.4)];
    let mut counts = [[[0u64; 4]; BANDS]; 2];
    counts[0][1] = [5, 0, 0, 0];
    let children = Country {
        counts,
        donor: None,
    };
    assert!(!mortality::has_adults(&children));
    assert!(built(&national(), &children).is_err());
    counts[1][4] = [0, 1, 0, 0];
    assert!(mortality::has_adults(&Country {
        counts,
        donor: None,
    }));

    let line = mortality::world_row(&world, &infant_of(&world)).unwrap();
    assert_eq!(
        (line.beta, line.alpha, line.alpha_edu),
        (1.0, 0.0, [0.0; 4])
    );
    assert_eq!(line.e100, [2.0, 2.4]);
    assert_eq!(line.standard, [world[0].l, world[1].l]);
    // one level at the table's own hazards: the rates are its m (ADR 0958)
    assert!(line.rate_gap < 1e-9, "{}", line.rate_gap);

    let (aus, _) = built(&national(), &cohorts(1)).unwrap();
    let built: BTreeMap<String, CountryMortality> =
        [("AUS".to_owned(), aus.clone())].into_iter().collect();
    let codes = ["AUS", "ATC", "HMD"].map(str::to_owned);
    let via = |c: &str| if c == "ATC" { "AUS" } else { c }.to_owned();
    let got = mortality::rows(&codes, via, &built, &line);
    assert_eq!(got, [aus.clone(), aus, line]);
}

/// The two tables' columns: the standard keyed by country, sex and age; the country rows with
/// `rate_gap` in place of the fit residual (ADRs 0897, 0958).
#[test]
fn the_tables_are_keyed_by_country() {
    let (row, _) = built(&national(), &cohorts(2)).unwrap();
    let rows = [
        row.clone(),
        mortality::world_row(&national(), &infant_of(&national())).unwrap(),
    ];
    let cols = mortality::columns(&rows);
    let names: Vec<&str> = cols.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["country", "sex", "age", "l", "e"]);
    assert!(cols.iter().all(|(_, c)| c.len() == 2 * 2 * EDGES));
    let cols = mortality::country_columns(&rows);
    let names: Vec<&str> = cols.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(
        names[..10],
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
            "rate_gap"
        ]
    );
    // RFC 0556: by sex the 21 factors and exits, then the rows of ages 0 and 1; then births
    let mut life = Vec::new();
    for sex in ["male", "female"] {
        life.extend((0..=EDGES).map(|g| format!("m_over_h_{sex}_{g}")));
        life.extend((0..EDGES).map(|g| format!("exit_{sex}_{g}")));
        life.extend(["m0", "l1", "big_l0", "m1", "big_l1"].map(|n| format!("{n}_{sex}")));
    }
    life.push("births".to_owned());
    assert_eq!(
        names[10..],
        life.iter().map(String::as_str).collect::<Vec<_>>()[..]
    );
    assert!(cols.iter().all(|(_, c)| c.len() == 2));
    let checked = BTreeMap::from([(
        "AUT".to_owned(),
        mortality::Checked {
            risk: 1e-12,
            e15: 1e-13,
            rounds: 7,
        },
    )]);
    let report = mortality::country_report(
        &["AUT".to_owned(), "ATA".to_owned()],
        |c: &str| c.to_owned(),
        &rows,
        &checked,
    );
    assert!(report.contains("1 on their own WPP rows"), "{report}");
    assert!(report.contains("1 on the World line"), "{report}");
    assert!(report.contains("at most 7 rounds"), "{report}");
}

/// RFC 0556 (ADRs 0917, 0918): each group's factor times the hazard of its band's monthly risk
/// is the table's death rate (age 0 and ages 1 to 4 at their rows' `m_0` and `m_{1-4}`), and
/// its exit rate is `l_{x+n} / L_x` with `L_x = d_x / m_x`; a table with a band without deaths
/// is refused.
#[test]
fn the_life_flows_are_the_tables_rates_and_exits() {
    let t = national();
    let infant = infant_of(&t);
    let life = mortality::life(&t, &infant, 500.0).unwrap();
    assert_eq!((life.infant, life.births), (infant, 500.0));
    for s in 0..2 {
        let (l, m, e100) = (&t[s].l, &t[s].m, t[s].e[EDGES - 1]);
        assert_eq!(life.factor[s][mortality::GROUPS], 1.0, "the open group");
        for g in 0..mortality::GROUPS {
            let band = g.saturating_sub(1);
            let rate = life.factor[s][g] * mortality::hazard(l, e100, band);
            let want = match g {
                0 => infant[s].m0,
                1 => infant[s].m1,
                _ => m[band],
            };
            assert!((rate / want - 1.0).abs() < 1e-14, "sex {s} group {g}");
            let exit = match g {
                0 => infant[s].l1 / infant[s].big_l0,
                1 => l[1] / infant[s].big_l1,
                _ => l[band + 1] * m[band] / (l[band] - l[band + 1]),
            };
            assert!(
                (life.exit[s][g] / exit - 1.0).abs() < 1e-14,
                "sex {s} group {g}"
            );
        }
        // the hazard is the kernel's: -12 ln(1 - q) of the band's monthly risk
        let q = mortality::national_risk(l, e100, 7);
        assert_eq!(mortality::hazard(l, e100, 7), -12.0 * libm::log1p(-q));
        assert_eq!(mortality::hazard(l, e100, EDGES - 1), 1.0 / e100);
    }
    // a band with a death rate but equal survivorship at both edges is not a life table
    let mut flat = t.clone();
    flat[1].l[9] = flat[1].l[8];
    assert!(mortality::life(&flat, &infant, 500.0).is_err());
    assert!(mortality::life(&t, &infant, -1.0).is_err());
    let mut bad = infant;
    bad[0].big_l0 = 0.0;
    assert!(mortality::life(&t, &bad, 500.0).is_err());
}

/// RFC 0564, ADR 0942: a split country's rows of ages 0 and 1 are the life table of the parts'
/// rates at ages 0 and 1 to 4 pooled over band 0-4's persons split by each part's `L_0 :
/// L_{1-4}`, and the table's `l_5` is theirs.
#[test]
fn a_split_country_combines_its_parts_infant_rows() {
    let (tables, rows, population) = two_parts();
    let parts = ["SRB".to_owned(), "MNE".to_owned()];
    let (got, infant) = mortality::country_tables(&parts, &tables, &rows, &population).unwrap();
    for s in 0..2 {
        let (mut e0, mut e1) = ([0.0; 2], [0.0; 2]);
        let (mut d0, mut d1, mut x0, mut x1) = (0.0, 0.0, 0.0, 0.0);
        for (k, code) in ["SRB", "MNE"].into_iter().enumerate() {
            let (r, p) = (rows.countries[code][s], population[code][s][0]);
            let l5 = tables.countries[code][s].l[1];
            e0[k] = p * r.big_l0 / (r.big_l0 + r.big_l1);
            e1[k] = p * r.big_l1 / (r.big_l0 + r.big_l1);
            d0 += e0[k] * r.m0;
            d1 += e1[k] * r.m1;
            x0 += e0[k] * r.l1 / r.big_l0;
            x1 += e1[k] * l5 / r.big_l1;
        }
        let (m0, x0) = (d0 / (e0[0] + e0[1]), x0 / (e0[0] + e0[1]));
        let (m1, x1) = (d1 / (e1[0] + e1[1]), x1 / (e1[0] + e1[1]));
        let r = infant[s];
        let close = |a: f64, b: f64| (a / b - 1.0).abs() < 1e-12;
        assert!(close(r.m0, m0) && close(r.m1, m1), "sex {s}: {r:?}");
        assert!(close(r.big_l0, 1.0 / (m0 + x0)), "sex {s}");
        assert!(close(r.l1, x0 / (m0 + x0)), "sex {s}");
        assert!(close(r.big_l1, r.l1 / (m1 + x1)), "sex {s}");
        assert!(close(got[s].l[1], r.big_l1 * x1), "sex {s}");
        // one life table: the rows' deaths are the table's band 0-4 deaths
        let deaths = r.m0 * r.big_l0 + r.m1 * r.big_l1;
        assert!(close(deaths, 1.0 - got[s].l[1]), "sex {s}");
    }
    assert!(mortality::life(&got, &infant, 500.0).is_ok());
}

/// ADR 0919: a country takes the births of its WPP rows in proportion to its persons aged 0 to
/// 4 among the rows', all of them alone on its rows, and none from rows without such persons.
#[test]
fn a_country_shares_its_rows_births_by_its_young() {
    assert_eq!(mortality::births_share(900.0, 300.0, 300.0), 900.0);
    assert_eq!(mortality::births_share(900.0, 100.0, 300.0), 300.0);
    assert_eq!(mortality::births_share(900.0, 0.0, 0.0), 0.0);
}

/// RFC 0556 review: a group without deaths (m zero, equal survivorship at both edges) has rate
/// factor 1, so its cells die at their zero hazard, and lives `n l_x`, so its exit rate is
/// `1 / n`: a year for age 0, four for ages 1 to 4, five for a band.
#[test]
fn a_group_without_deaths_has_factor_one_and_leaves_at_one_over_its_years() {
    let mut t = national();
    // band 5-9 of the women and band 0-4 of the men lose nobody
    t[1].l[2] = t[1].l[1];
    t[1].m[1] = 0.0;
    t[0].l[1] = 1.0;
    for a in 2..EDGES {
        t[0].l[a] = t[0].l[a].min(1.0);
    }
    t[0].m[0] = 0.0;
    let mut infant = infant_of(&t);
    infant[0] = Infant {
        m0: 0.0,
        l1: 1.0,
        big_l0: 1.0,
        m1: 0.0,
        big_l1: 4.0,
    };
    let life = mortality::life(&t, &infant, 0.0).unwrap();
    assert_eq!(mortality::hazard(&t[1].l, t[1].e[EDGES - 1], 1), 0.0);
    assert_eq!((life.factor[1][2], life.exit[1][2]), (1.0, 0.2));
    assert_eq!((life.factor[0][0], life.exit[0][0]), (1.0, 1.0));
    assert_eq!((life.factor[0][1], life.exit[0][1]), (1.0, 0.25));
    // the neighbours keep the table's
    let years = (t[1].l[2] - t[1].l[3]) / t[1].m[2];
    assert!((life.exit[1][3] - t[1].l[3] / years).abs() < 1e-15);
}
