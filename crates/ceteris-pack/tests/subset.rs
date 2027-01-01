//! `pack subset` on a synthetic pack: countries A, B, C and D; A and B are kept.

use std::path::Path;
use std::sync::Arc;

use arrow_array::{
    ArrayRef, BooleanArray, Float64Array, StringArray, UInt8Array, UInt16Array, UInt32Array,
    UInt64Array,
};
use ceteris_pack::subset::{Config, Table, read, schema, subset};
use ceteris_pack::table;

const NONE: u32 = u32::MAX;

fn f(v: &[f64]) -> ArrayRef {
    Arc::new(Float64Array::from(v.to_vec()))
}
fn u(v: &[u32]) -> ArrayRef {
    Arc::new(UInt32Array::from(v.to_vec()))
}
fn b(v: &[u8]) -> ArrayRef {
    Arc::new(UInt8Array::from(v.to_vec()))
}
fn s(v: &[&str]) -> ArrayRef {
    Arc::new(StringArray::from(v.to_vec()))
}
fn flags(v: &[bool]) -> ArrayRef {
    Arc::new(BooleanArray::from(v.to_vec()))
}

fn put(dir: &Path, name: &str, cols: Vec<(&str, ArrayRef)>) {
    let batch = table::batch(cols.into_iter().map(|(n, a)| (n.to_owned(), a)).collect()).unwrap();
    table::write(&dir.join(name), &batch, &Default::default()).unwrap();
}

/// The pack provinces with cohort rows: A0, B0, C0 and D0 (A1 has none).
const COHORT_PROVINCES: [u32; 4] = [0, 2, 3, 4];
/// Each country's rate_gap.
const RATE_GAP: [f64; 4] = [0.01, 0.02, 0.04, 0.03];

/// Persons of a cohort cell (province, band, sex, education); bands below 15 at education 0.
fn persons((p, a, s, e): (u32, u8, u8, u8)) -> u64 {
    if a < 3 && e > 0 {
        0
    } else {
        u64::from(10 * (p + 1)) + u64::from(a) + u64::from(s) + 2 * u64::from(e)
    }
}

/// Country c's survivorship of sex s on the 21 edges, Gompertz-like.
fn survivorship(c: usize, s: usize) -> [f64; 21] {
    std::array::from_fn(|i| {
        let x = 5.0 * i as f64;
        let k = 2e-4 * (1.0 + 0.3 * c as f64) * (1.0 + 0.2 * s as f64);
        libm::exp(-k * (libm::exp(0.085 * x) - 1.0) / 0.085)
    })
}

/// Country c's level by education.
fn levels(c: usize) -> [f64; 4] {
    [0.0, -0.1, -0.3 - 0.05 * c as f64, -0.5]
}

/// Country c's life-table flows, rows of ages 0 and 1 and births (RFC 0556).
fn input_life(c: usize) -> ceteris_pack::econ::mortality::Life {
    let k = c as f64;
    ceteris_pack::econ::mortality::Life {
        factor: std::array::from_fn(|s| {
            std::array::from_fn(|g| {
                if g == 21 {
                    1.0
                } else {
                    1.0 + 0.01 * (k + g as f64) + 0.002 * s as f64
                }
            })
        }),
        exit: std::array::from_fn(|s| {
            std::array::from_fn(|g| 0.2 + 0.001 * g as f64 + 0.01 * k + 0.003 * s as f64)
        }),
        infant: std::array::from_fn(|s| ceteris_pack::read::wpp::Infant {
            m0: 0.05 + 0.01 * k + 0.002 * s as f64,
            l1: 0.95 - 0.01 * k,
            big_l0: 0.97 - 0.01 * k,
            m1: 0.005 + 0.001 * k,
            big_l1: 3.8 - 0.02 * k,
        }),
        births: 10.0 + 3.0 * k,
    }
}

/// The life columns of `econ_mortality` for `life`, one entry per country.
fn life_columns(life: &[ceteris_pack::econ::mortality::Life]) -> Vec<(String, ArrayRef)> {
    let per = |g: &dyn Fn(&ceteris_pack::econ::mortality::Life) -> f64| {
        f(&life.iter().map(g).collect::<Vec<_>>())
    };
    let mut cols = Vec::new();
    for (s, sex) in ["male", "female"].iter().enumerate() {
        for g in 0..22 {
            cols.push((format!("m_over_h_{sex}_{g}"), per(&|l| l.factor[s][g])));
        }
        for g in 0..21 {
            cols.push((format!("exit_{sex}_{g}"), per(&|l| l.exit[s][g])));
        }
        cols.push((format!("m0_{sex}"), per(&|l| l.infant[s].m0)));
        cols.push((format!("l1_{sex}"), per(&|l| l.infant[s].l1)));
        cols.push((format!("big_l0_{sex}"), per(&|l| l.infant[s].big_l0)));
        cols.push((format!("m1_{sex}"), per(&|l| l.infant[s].m1)));
        cols.push((format!("big_l1_{sex}"), per(&|l| l.infant[s].big_l1)));
    }
    cols.push(("births".to_owned(), per(&|l| l.births)));
    cols
}

/// `econ_mortality_standard` and `econ_mortality` of countries A to D (RFC 0547, RFC 0556).
fn mortality_tables(dir: &Path) {
    let keys: Vec<(usize, usize, usize)> = (0..4)
        .flat_map(|c| (0..2).flat_map(move |s| (0..21).map(move |i| (c, s, i))))
        .collect();
    put(
        dir,
        "econ_mortality_standard.arrow",
        vec![
            (
                "country",
                u(&keys.iter().map(|k| k.0 as u32).collect::<Vec<_>>()),
            ),
            (
                "sex",
                b(&keys.iter().map(|k| k.1 as u8).collect::<Vec<_>>()),
            ),
            (
                "age",
                b(&keys.iter().map(|k| 5 * k.2 as u8).collect::<Vec<_>>()),
            ),
            (
                "l",
                f(&keys
                    .iter()
                    .map(|&(c, s, i)| survivorship(c, s)[i])
                    .collect::<Vec<_>>()),
            ),
            (
                "e",
                f(&keys
                    .iter()
                    .map(|&(_, _, i)| 72.0 - 3.5 * i as f64)
                    .collect::<Vec<_>>()),
            ),
        ],
    );
    let per = |g: &dyn Fn(usize) -> f64| f(&(0..4).map(g).collect::<Vec<_>>());
    let mut cols: Vec<(String, ArrayRef)> = vec![
        ("country".into(), u(&[0, 1, 2, 3])),
        ("beta".into(), per(&|_| 1.0)),
        ("alpha".into(), per(&|_| 0.0)),
        ("alpha_edu0".into(), per(&|c| levels(c)[0])),
        ("alpha_edu1".into(), per(&|c| levels(c)[1])),
        ("alpha_edu2".into(), per(&|c| levels(c)[2])),
        ("alpha_edu3".into(), per(&|c| levels(c)[3])),
        ("e100_male".into(), per(&|c| 1.8 + 0.1 * c as f64)),
        ("e100_female".into(), per(&|c| 2.2 + 0.1 * c as f64)),
        ("rate_gap".into(), per(&|c| RATE_GAP[c])),
    ];
    cols.extend(life_columns(&(0..4).map(input_life).collect::<Vec<_>>()));
    put(
        dir,
        "econ_mortality.arrow",
        cols.iter().map(|(n, a)| (n.as_str(), a.clone())).collect(),
    );
}

/// `econ_cohorts` of the provinces with cohort rows, every cell with `cell_persons` of it.
fn cohort_table(dir: &Path, cell_persons: &dyn Fn((u32, u8, u8, u8)) -> u64) {
    let cells: Vec<(u32, u8, u8, u8)> = COHORT_PROVINCES
        .iter()
        .flat_map(|&p| {
            (0..21u8)
                .flat_map(move |a| (0..2u8).flat_map(move |s| (0..4u8).map(move |e| (p, a, s, e))))
        })
        .collect();
    put(
        dir,
        "econ_cohorts.arrow",
        vec![
            (
                "province",
                u(&cells.iter().map(|c| c.0).collect::<Vec<_>>()),
            ),
            ("band", b(&cells.iter().map(|c| c.1).collect::<Vec<_>>())),
            ("sex", b(&cells.iter().map(|c| c.2).collect::<Vec<_>>())),
            ("edu", b(&cells.iter().map(|c| c.3).collect::<Vec<_>>())),
            (
                "persons",
                Arc::new(UInt64Array::from(
                    cells.iter().map(|&c| cell_persons(c)).collect::<Vec<_>>(),
                )),
            ),
        ],
    );
}

/// Countries A B C D (indices 0..4); provinces A0 A1 B0 C0 D0; nodes: one per province, then a
/// sea node; edges chain them.
fn pack(dir: &Path) {
    put(
        dir,
        "provinces.arrow",
        vec![
            ("id", s(&["a0", "a1", "b0", "c0", "d0"])),
            ("country", s(&["A", "A", "B", "C", "D"])),
            ("lon", f(&[0.0, 1.0, 2.0, 10.0, 20.0])),
            ("lat", f(&[0.0, 0.0, 0.0, 0.0, 0.0])),
        ],
    );
    put(
        dir,
        "countries.arrow",
        vec![
            ("code", s(&["A", "B", "C", "D"])),
            ("name", s(&["a", "b", "c", "d"])),
            ("sovereign", s(&["A", "B", "C", "D"])),
            ("sovereign_name", s(&["a", "b", "c", "d"])),
            ("colour", b(&[0, 1, 2, 3])),
        ],
    );
    put(
        dir,
        "cells.arrow",
        vec![("cell", u(&[1, 2, 3, 4])), ("province", u(&[0, 2, 3, 4]))],
    );
    put(dir, "counties.arrow", vec![("province", u(&[1, 4, NONE]))]);
    put(
        dir,
        "nodes.arrow",
        vec![
            ("kind", b(&[0, 0, 0, 0, 0, 4])),
            ("province", u(&[0, 1, 2, 3, 4, NONE])),
            ("lon", f(&[0.0, 1.0, 2.0, 10.0, 20.0, 15.0])),
            ("lat", f(&[0.0, 0.0, 0.0, 0.0, 0.0, 1.0])),
            ("label", s(&["n0", "n1", "n2", "n3", "n4", "sea"])),
            ("sea_zone", u(&[NONE, NONE, NONE, NONE, NONE, 0])),
        ],
    );
    put(
        dir,
        "edges.arrow",
        vec![
            ("a", u(&[0, 1, 2, 3, 5])),
            ("b", u(&[1, 2, 3, 4, 2])),
            ("mode", b(&[0, 0, 0, 0, 2])),
            ("length_km", f(&[1.0; 5])),
            ("tri_m", f(&[0.0; 5])),
            ("chokepoint", b(&[0; 5])),
        ],
    );
    put(dir, "sea_zones.arrow", vec![("h3", s(&["z"]))]);
    put(dir, "chokepoints.arrow", vec![("name", s(&["c"]))]);
    put(dir, "econ_goods.arrow", vec![("name", s(&["g"]))]);
    put(dir, "econ_supply_shocks.arrow", vec![("good", b(&[0]))]);
    mortality_tables(dir);
    put(
        dir,
        "econ_countries.arrow",
        vec![
            ("code", s(&["A", "B", "C", "D"])),
            ("gdp", f(&[10.0, 20.0, 30.0, 10.0])),
            ("fd_0", f(&[0.5, 0.5, 0.2, 0.6])),
            ("owner_0", f(&[0.0, 0.1, 0.2, 0.3])),
            ("owner_1", f(&[0.1, 0.0, 0.2, 0.3])),
            ("owner_2", f(&[0.1, 0.1, 0.0, 0.1])),
            ("owner_3", f(&[0.2, 0.2, 0.2, 0.0])),
            ("x_imputed", flags(&[false, false, true, false])),
            ("x_source", s(&["a", "b", "c", "d"])),
        ],
    );
    put(
        dir,
        "econ_io.arrow",
        vec![
            ("country", u(&[0, 1, 2, 3])),
            ("input", b(&[0; 4])),
            ("good", b(&[0; 4])),
            ("a", f(&[0.1, 0.2, 0.3, 0.5])),
        ],
    );
    put(
        dir,
        "econ_provinces.arrow",
        vec![
            ("population", f(&[1.0, 2.0, 3.0, 4.0, 5.0])),
            ("va_0", f(&[1.0, 2.0, 3.0, 4.0, 12.0])),
        ],
    );
    put(
        dir,
        "econ_pops.arrow",
        vec![
            ("province", u(&[0, 2, 3, 4])),
            ("edu", b(&[0; 4])),
            ("population", f(&[1.0, 3.0, 4.0, 5.0])),
        ],
    );
    cohort_table(dir, &persons);
    let (mut imp, mut exp, mut grp, mut rate, mut agr, mut imputed) =
        (vec![], vec![], vec![], vec![], vec![], vec![]);
    for i in 0..4u32 {
        for j in 0..4u32 {
            imp.push(i);
            exp.push(j);
            grp.push(0u8);
            rate.push(f64::from(i * 4 + j));
            agr.push(i == 3);
            imputed.push(false);
        }
    }
    put(
        dir,
        "econ_tariffs.arrow",
        vec![
            ("importer", u(&imp)),
            ("exporter", u(&exp)),
            ("group", b(&grp)),
            ("rate", f(&rate)),
            ("agreement", flags(&agr)),
            ("imputed", flags(&imputed)),
        ],
    );
    put(
        dir,
        "gateways.arrow",
        vec![
            ("node", u(&[1, 3, 4])),
            ("country", u(&[0, 2, 3])),
            ("kind", b(&[0, 0, 0])),
            ("mass", f(&[1.0, 2.0, 3.0])),
        ],
    );
    put(
        dir,
        "econ_home_shares.arrow",
        vec![
            ("country", u(&[0, 1, 2, 3])),
            ("good", b(&[0; 4])),
            ("home_share", f(&[0.9, 0.8, 0.5, f64::NAN])),
            ("absorption", f(&[1.0, 2.0, 3.0, f64::NAN])),
            ("icio", flags(&[true, true, true, false])),
        ],
    );
    // use by origin among the ICIO countries A, B and C: each one's use from itself is its home
    // share of its absorption above
    let (buyer, origin): (Vec<u32>, Vec<u32>) = (0..9).map(|k| (k / 3, k % 3)).unzip();
    put(
        dir,
        "econ_use_by_origin.arrow",
        vec![
            ("country", u(&buyer)),
            ("origin", u(&origin)),
            ("good", b(&[0; 9])),
            ("use", f(&[0.9, 0.06, 0.04, 0.1, 1.6, 0.3, 0.6, 0.3, 1.5])),
        ],
    );
    put(
        dir,
        "econ_fertility.arrow",
        vec![
            ("country", u(&[0, 0, 1, 1, 2, 2, 3, 3])),
            ("edu", b(&[0, 1, 0, 1, 0, 1, 0, 1])),
            ("tfr", f(&[2.0, 1.5, 3.0, 2.5, 6.0, 4.0, 2.0, 1.0])),
            ("mu", f(&[27.0, 29.0, 28.0, 30.0, 26.0, 28.0, 30.0, 32.0])),
            ("tfr_estimated", flags(&[false, true].repeat(4))),
        ],
    );
    put(
        dir,
        "econ_progression.arrow",
        vec![
            ("country", u(&[0, 0, 1, 1, 2, 2, 3, 3])),
            ("sex", b(&[0, 1, 0, 1, 0, 1, 0, 1])),
            ("band", b(&[2; 8])),
            ("rho_1", f(&[0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.9, 0.2])),
            (
                "rate_1",
                f(&[0.01, 0.02, 0.03, 0.04, 0.05, 0.06, 0.09, 0.02]),
            ),
        ],
    );
    put(
        dir,
        "econ_headship.arrow",
        vec![
            ("country", u(&[0, 0, 1, 1, 2, 2, 3, 3])),
            ("band", b(&[8; 8])),
            ("sex", b(&[0, 1, 0, 1, 0, 1, 0, 1])),
            ("h", f(&[0.8, 0.2, 0.7, 0.3, 0.9, 0.1, 0.5, 0.3])),
            ("year", u(&[2000, 2000, 0, 0, 2001, 2001, 0, 0])),
            (
                "fallback",
                flags(&[false, false, true, true, false, false, true, true]),
            ),
        ],
    );
    let dates = |v: &[Option<&str>]| -> ArrayRef { Arc::new(StringArray::from(v.to_vec())) };
    put(
        dir,
        "econ_currencies.arrow",
        vec![
            ("country", s(&["A", "A", "B", "C", "D"])),
            ("currency", s(&["AAA", "EUR", "EUR", "CCC", "DDD"])),
            ("from", dates(&[None, Some("2002-01-01"), None, None, None])),
            ("to", dates(&[Some("2002-01-01"), None, None, None, None])),
        ],
    );
    monetary(dir, Some("EUR"));
    std::fs::write(
        dir.join("manifest.json"),
        r#"{"pack_format":4,"year":2000,"sources":[
            {"source":"baci","name":"b.zip","sha256":"1"},
            {"source":"epr-v1","name":"e.zip","sha256":"2"},
            {"source":"epr-v1","name":"e2.zip","sha256":"5"},
            {"source":"exiobase-3","name":"x.zip","sha256":"3"},
            {"source":"faostat","name":"f.zip","sha256":"4"}],
            "lineage":{"provinces.arrow":["baci","epr-v1"],"econ_io.arrow":["baci","exiobase-3"],
            "econ_countries.arrow":["baci"],"econ_supply_shocks.arrow":["baci","faostat"]}}"#,
    )
    .unwrap();
}

/// `econ_monetary` with AAA pegged to `aaa_anchor`, EUR and CCC on HLW's euro-area and US starts
/// and DDD on their mean.
fn monetary(dir: &Path, aaa_anchor: Option<&str>) {
    let text = |v: &[Option<&str>]| -> ArrayRef { Arc::new(StringArray::from(v.to_vec())) };
    put(
        dir,
        "econ_monetary.arrow",
        vec![
            ("currency", s(&["AAA", "EUR", "CCC", "DDD"])),
            ("regime", s(&["peg", "float", "float", "float"])),
            ("anchor", text(&[aaa_anchor, None, None, None])),
            ("irr_class", b(&[1, 4, 4, 4])),
            ("regime_source", s(&["band", "none", "none", "none"])),
            ("r_star", f(&[0.025, 0.02, 0.03, 0.025])),
            ("g", f(&[0.022, 0.018, 0.031, 0.022])),
            ("r_star_source", s(&["mean", "ea", "us", "mean"])),
            ("pi_star", f(&[0.03, 0.02, 0.02, 0.02])),
            ("pi_star_source", s(&["t", "t", "t", "t"])),
            ("a_pi", f(&[0.9, 0.5, 0.5, 0.5])),
            ("a_y", f(&[0.3, 0.5, 0.5, 0.5])),
            ("slopes_source", s(&["e", "e", "e", "e"])),
            ("inflation", f(&[0.05, 0.017, 0.027, 0.4])),
            ("reserves", f(&[0.12, 0.06, 0.0, 0.2])),
            (
                "reserves_source",
                text(&[Some("wb"), Some("wb"), None, Some("wb")]),
            ),
        ],
    );
}

const CONFIG: &str = r#"
countries = ["A", "B"]
row = "ROW"
cap_mb = 25
exclude_sources = ["epr*", "exiobase*"]
[rules.econ_countries]
code = "const:ROW"
gdp = "sum"
fd_0 = "mean"
"owner_*" = "mean"
"*_imputed" = "any"
"*_source" = "first"
__country = "key"
[rules.provinces]
id = "const:ROW-0"
country = "const:ROW"
lon = "mean"
lat = "mean"
[rules.econ_provinces]
population = "sum"
va_0 = "sum"
[rules.econ_pops]
province = "key"
edu = "key"
population = "sum"
[rules.econ_cohorts]
province = "key"
band = "key"
sex = "key"
edu = "key"
persons = "sum"
[rules.econ_io]
country = "key"
input = "key"
good = "key"
a = "mean"
[rules.econ_tariffs]
importer = "key"
exporter = "key"
group = "key"
rate = "mean"
agreement = "any"
imputed = "any"
[rules.econ_home_shares]
country = "key"
good = "key"
home_share = "mean"
absorption = "sum"
icio = "any"
[rules.econ_use_by_origin]
country = "key"
origin = "key"
good = "key"
use = "sum"
[rules.econ_fertility]
country = "key"
edu = "key"
tfr = "mean_by:women"
mu = "mean_by:births"
tfr_estimated = "any"
women = "sum"
births = "sum"
[rules.econ_progression]
country = "key"
sex = "key"
band = "key"
rho_1 = "mean_by:from_1"
rate_1 = "mean_by:from_1"
"from_*" = "sum"
[rules.econ_headship]
country = "key"
band = "key"
sex = "key"
h = "mean_by:persons"
persons = "sum"
year = "const:0"
fallback = "any"
[rules.econ_currencies]
country = "key"
currency = "const:ROW"
from = "const:"
to = "const:"
"#;

fn run(dir: &Path, config: &str) -> (Config, std::path::PathBuf, ceteris_pack::subset::Report) {
    let input = dir.join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    let out = dir.join("out");
    let cfg = Config::parse(config).unwrap();
    let report = subset(&input, &cfg, &out).unwrap();
    (cfg, out, report)
}

fn col_f(t: &Table, name: &str) -> Vec<f64> {
    let i = t.names.iter().position(|n| n == name).unwrap();
    match &t.cols[i] {
        ceteris_pack::subset::Col::F(v) => v.clone(),
        _ => panic!("{name}"),
    }
}

#[test]
fn geography_is_filtered_and_renumbered() {
    let dir = tempfile::tempdir().unwrap();
    let (_, out, report) = run(dir.path(), CONFIG);
    assert_eq!((report.provinces, report.countries), (4, 3));
    let t = |n: &str| read(&out.join(n)).unwrap();
    assert_eq!(t("provinces.arrow").rows(), 4);
    assert_eq!(t("countries.arrow").rows(), 3);
    // cells of province 0, 2 survive as 0, 2 -> new 0, 2
    assert_eq!(t("cells.arrow").rows(), 2);
    // nodes 0, 1, 2 and the sea node survive, plus the rest of world's province and port nodes;
    // edges 0-1, 1-2 and sea-2 survive, plus the port access and sea edges
    assert_eq!(t("nodes.arrow").rows(), 6);
    assert_eq!(t("edges.arrow").rows(), 5);
    assert_eq!(t("econ_provinces.arrow").rows(), 4);
    assert_eq!(t("econ_pops.arrow").rows(), 3);
    // the cells of A0 and B0, then the rest of world's, one per (band, sex, education)
    let cohorts = t("econ_cohorts.arrow");
    assert_eq!(cohorts.rows(), 3 * 21 * 2 * 4);
    let total: u64 = COHORT_PROVINCES
        .iter()
        .flat_map(|&p| {
            (0..21u8)
                .flat_map(move |a| (0..2u8).flat_map(move |s| (0..4u8).map(move |e| (p, a, s, e))))
        })
        .map(persons)
        .sum();
    let at = cohorts.names.iter().position(|n| n == "persons").unwrap();
    match &cohorts.cols[at] {
        ceteris_pack::subset::Col::U64(v) => assert_eq!(v.iter().sum::<u64>(), total),
        _ => panic!("persons"),
    }
    // gateway of country A at node 1, and the rest of world's at its port
    assert_eq!(t("gateways.arrow").rows(), 2);
}

#[test]
fn dropped_countries_aggregate_by_rule() {
    let dir = tempfile::tempdir().unwrap();
    let (_, out, _) = run(dir.path(), CONFIG);
    let c = read(&out.join("econ_countries.arrow")).unwrap();
    assert_eq!(c.rows(), 3);
    assert_eq!(col_f(&c, "gdp"), vec![10.0, 20.0, 40.0]); // sum
    let fd = col_f(&c, "fd_0");
    assert!((fd[2] - (0.2 * 30.0 + 0.6 * 10.0) / 40.0).abs() < 1e-12); // gdp-weighted
    // owners: kept owners keep their column, dropped owners (C, D) sum into ROW's column
    let owner_row = col_f(&c, "owner_2");
    assert!((owner_row[0] - 0.3).abs() < 1e-12); // host A: 0.1 + 0.2
    let io = read(&out.join("econ_io.arrow")).unwrap();
    assert!((col_f(&io, "a")[2] - (0.3 * 30.0 + 0.5 * 10.0) / 40.0).abs() < 1e-12);
    let tar = read(&out.join("econ_tariffs.arrow")).unwrap();
    assert_eq!(tar.rows(), 9);
    let hs = read(&out.join("econ_home_shares.arrow")).unwrap();
    assert_eq!(col_f(&hs, "absorption")[2], 3.0); // NaN skipped
    assert_eq!(col_f(&hs, "home_share")[2], 0.5);
    // fertility keeps its education key: the rest of world has one row per level
    let fert = read(&out.join("econ_fertility.arrow")).unwrap();
    assert_eq!(fert.rows(), 6);
    let (tfr, mu) = (col_f(&fert, "tfr"), col_f(&fert, "mu"));
    assert_eq!(&tfr[..4], &[2.0, 1.5, 3.0, 2.5]);
    // C (province 3) and D (4) by their women from 15 to 49 at the level, and the mean age by their births
    let mean = |x: [f64; 2], w: [f64; 2]| (x[0] * w[0] + x[1] * w[1]) / (w[0] + w[1]);
    let women = |e: u8| [3, 4].map(|p| (3..10).map(|a| persons((p, a, 1, e)) as f64).sum::<f64>());
    let near = |x: f64, y: f64| assert!((x - y).abs() < 1e-12, "{x} {y}");
    let ([w0, w1], rates) = ([women(0), women(1)], [[6.0, 2.0], [4.0, 1.0]]);
    near(tfr[4], mean(rates[0], w0));
    near(tfr[5], mean(rates[1], w1));
    near(mu[4], mean([26.0, 30.0], [6.0 * w0[0], 2.0 * w0[1]]));
    near(mu[5], mean([28.0, 32.0], [4.0 * w1[0], w1[1]]));
    assert_eq!(fert.names.len(), 5, "the weights are left out");
    // kept countries keep their rows; the rest of world's are weighted by their persons of the sex and band
    let p = read(&out.join("econ_progression.arrow")).unwrap();
    assert_eq!(p.rows(), 6);
    let (rho, rate) = (col_f(&p, "rho_1"), col_f(&p, "rate_1"));
    assert_eq!(&rho[..4], &[0.1, 0.2, 0.3, 0.4]);
    let of =
        |s: u8, a: u8| [3, 4].map(|p| (0..4).map(|e| persons((p, a, s, e)) as f64).sum::<f64>());
    near(rho[4], mean([0.5, 0.9], of(0, 2)));
    near(rho[5], mean([0.6, 0.2], of(1, 2)));
    near(rate[5], mean([0.06, 0.02], of(1, 2)));
    // headship: kept countries keep their rows, year and flag; the rest of world's rate is
    // weighted by their persons of the band and sex, with no census year and the flag of any member
    let hs = read(&out.join("econ_headship.arrow")).unwrap();
    assert_eq!(hs.rows(), 6);
    let h = col_f(&hs, "h");
    assert_eq!(&h[..4], &[0.8, 0.2, 0.7, 0.3]);
    near(h[4], mean([0.9, 0.5], of(0, 8)));
    near(h[5], mean([0.1, 0.3], of(1, 8)));
    assert_eq!(col_u(&hs, "year"), [2000, 2000, 0, 0, 0, 0]);
    let fallback = hs.names.iter().position(|n| n == "fallback").unwrap();
    assert_eq!(
        hs.cols[fallback],
        ceteris_pack::subset::Col::B(vec![false, false, true, true, true, true])
    );
}

/// The home share tables of an ICIO grid of three countries, B (kept), C and D (both merged into
/// the rest of world), over two goods; A is outside ICIO. Use of good 0 by origin, million USD:
///
/// | buyer | from B | from C | from D | elsewhere | absorption | home share |
/// |-------|--------|--------|--------|-----------|------------|------------|
/// | B     | 6      | 3      | 1      | 0         | 10         | 0.6        |
/// | C     | 2      | 5      | 3      | 0         | 10         | 0.5        |
/// | D     | 4      | 6      | 8      | 2         | 20         | 0.4        |
///
/// "Elsewhere" is an ICIO economy that is no pack country: in D's absorption, in no row. Good 1
/// is used by B alone (1 from itself, 3 from C).
fn three_country_grid(dir: &Path, d_from_d: f64) {
    let nan = f64::NAN;
    put(
        dir,
        "econ_home_shares.arrow",
        vec![
            ("country", u(&[0, 0, 1, 1, 2, 2, 3, 3])),
            ("good", b(&[0, 1, 0, 1, 0, 1, 0, 1])),
            ("home_share", f(&[nan, nan, 0.6, 0.25, 0.5, nan, 0.4, nan])),
            (
                "absorption",
                f(&[nan, nan, 10.0, 4.0, 10.0, 0.0, 20.0, 0.0]),
            ),
            (
                "icio",
                flags(&[false, false, true, true, true, true, true, true]),
            ),
        ],
    );
    let good_0 = [[6.0, 3.0, 1.0], [2.0, 5.0, 3.0], [4.0, 6.0, d_from_d]];
    let good_1 = [[1.0, 3.0, 0.0], [0.0; 3], [0.0; 3]];
    let (mut buyer, mut origin, mut good, mut value) = (vec![], vec![], vec![], vec![]);
    for c in 0..3 {
        for o in 0..3 {
            for (g, table) in [good_0, good_1].iter().enumerate() {
                buyer.push(c as u32 + 1);
                origin.push(o as u32 + 1);
                good.push(g as u8);
                value.push(table[c][o]);
            }
        }
    }
    put(
        dir,
        "econ_use_by_origin.arrow",
        vec![
            ("country", u(&buyer)),
            ("origin", u(&origin)),
            ("good", b(&good)),
            ("use", f(&value)),
        ],
    );
}

fn consolidated() -> String {
    CONFIG.replace("home_share = \"mean\"", "home_share = \"consolidated\"")
}

/// RFC 0490 D2 (ADR 0737): the rest of world is one country on the ICIO grid. Its home share is
/// its members' use from origins among its members over their total use, so trade between C and
/// D is home use: (5 + 3 + 6 + 8) / (10 + 20) = 22/30 for good 0, where the GDP-weighted mean of
/// the members' own shares is (0.5 x 30 + 0.4 x 10) / 40 = 0.475. The kept country B keeps its
/// share, a good the members do not use has none, and the subset's `econ_use_by_origin` is the
/// grid with C and D summed.
#[test]
fn rest_of_world_home_share_is_the_consolidated_icio_share() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    three_country_grid(&input, 8.0);
    let out = dir.path().join("out");
    subset(&input, &Config::parse(&consolidated()).unwrap(), &out).unwrap();

    let hs = read(&out.join("econ_home_shares.arrow")).unwrap();
    // country-major, two goods: A (outside ICIO), B, then the rest of world
    assert_eq!(col_u(&hs, "country"), [0, 0, 1, 1, 2, 2]);
    let (share, absorption) = (col_f(&hs, "home_share"), col_f(&hs, "absorption"));
    assert!(share[0].is_nan() && share[1].is_nan());
    assert_eq!((share[2], share[3]), (0.6, 0.25));
    assert_eq!(share[4], 22.0 / 30.0);
    assert!(share[5].is_nan(), "{share:?}");
    assert_eq!(absorption[2..], [10.0, 4.0, 30.0, 0.0]);

    let by = read(&out.join("econ_use_by_origin.arrow")).unwrap();
    assert_eq!(col_u(&by, "country"), [1, 1, 1, 1, 2, 2, 2, 2]);
    assert_eq!(col_u(&by, "origin"), [1, 1, 2, 2, 1, 1, 2, 2]);
    // B from B, B from the rest of world, the rest of world from B, and from itself; goods 0, 1
    assert_eq!(col_f(&by, "use"), [6.0, 1.0, 4.0, 3.0, 6.0, 0.0, 22.0, 0.0]);

    // the rule is the config's: under `mean` the same pack gives the members' weighted mean
    let mean = dir.path().join("mean");
    subset(&input, &Config::parse(CONFIG).unwrap(), &mean).unwrap();
    let hs = read(&mean.join("econ_home_shares.arrow")).unwrap();
    assert_eq!(col_f(&hs, "home_share")[4], 0.475);
}

/// The consolidated share is a ratio of the members' totals: a mean of their absorption or of
/// their use is refused, not divided into a share above 1.
#[test]
fn the_consolidated_share_needs_summed_totals() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    three_country_grid(&input, 8.0);
    for (from, to) in [
        ("absorption = \"sum\"", "absorption = \"mean\""),
        ("use = \"sum\"", "use = \"mean\""),
    ] {
        let config = consolidated().replacen(from, to, 1);
        assert_ne!(config, consolidated(), "{from}");
        let err = subset(
            &input,
            &Config::parse(&config).unwrap(),
            &dir.path().join("out"),
        )
        .unwrap_err();
        assert!(err.contains("needs the rule \"sum\""), "{err}");
    }
}

/// The subset reads `econ_use_by_origin` beside `econ_home_shares` and refuses a pack where they
/// disagree or the table is missing: a consolidated share from another build's use would be a
/// silent wrong target.
#[test]
fn use_by_origin_must_agree_with_the_home_shares() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    let config = Config::parse(&consolidated()).unwrap();
    // D's use from itself is 9 of 20, its home share says 0.4
    three_country_grid(&input, 9.0);
    let err = subset(&input, &config, &dir.path().join("o1")).unwrap_err();
    assert!(
        err.contains("econ_use_by_origin") && err.contains("home share"),
        "{err}"
    );
    std::fs::remove_file(input.join("econ_use_by_origin.arrow")).unwrap();
    let err = subset(&input, &config, &dir.path().join("o2")).unwrap_err();
    assert!(err.contains("econ_use_by_origin.arrow"), "{err}");
    // the rule fits the home share alone
    three_country_grid(&input, 8.0);
    let elsewhere = consolidated().replace("fd_0 = \"mean\"", "fd_0 = \"consolidated\"");
    let err = subset(
        &input,
        &Config::parse(&elsewhere).unwrap(),
        &dir.path().join("o3"),
    )
    .unwrap_err();
    assert!(err.contains("fd_0"), "{err}");
}

fn col_s(t: &Table, name: &str) -> Vec<Option<String>> {
    match &t.cols[t.names.iter().position(|n| n == name).unwrap()] {
        ceteris_pack::subset::Col::S(v) => v.clone(),
        _ => panic!("{name}"),
    }
}

/// Kept countries keep their currency periods; the rest of world gets one currency of its own
/// with open dates (ADR 0525), and a rule that is not a constant is refused.
#[test]
fn currencies_keep_periods_and_give_the_rest_of_world_its_own() {
    let dir = tempfile::tempdir().unwrap();
    let (_, out, _) = run(dir.path(), CONFIG);
    let c = read(&out.join("econ_currencies.arrow")).unwrap();
    let some = |v: &[Option<&str>]| v.iter().map(|x| x.map(str::to_owned)).collect::<Vec<_>>();
    assert_eq!(
        col_s(&c, "country"),
        some(&[Some("A"), Some("A"), Some("B"), Some("ROW")])
    );
    assert_eq!(
        col_s(&c, "currency"),
        some(&[Some("AAA"), Some("EUR"), Some("EUR"), Some("ROW")])
    );
    assert_eq!(
        col_s(&c, "from"),
        some(&[None, Some("2002-01-01"), None, None])
    );
    assert_eq!(
        col_s(&c, "to"),
        some(&[Some("2002-01-01"), None, None, None])
    );
    let input = dir.path().join("in");
    let first = CONFIG.replace("currency = \"const:ROW\"", "currency = \"first\"");
    let err = subset(
        &input,
        &Config::parse(&first).unwrap(),
        &dir.path().join("o"),
    )
    .unwrap_err();
    assert!(err.contains("econ_currencies"), "{err}");
}

/// The subset keeps the banks of the currencies its countries hold on 2000-01-01 and adds the
/// rest of world's, floating on Taylor (1993) from the uncovered start; a kept currency pegged
/// to a dropped one is refused (ADR 0682).
#[test]
fn monetary_keeps_held_currencies_and_adds_the_rest_of_worlds() {
    let dir = tempfile::tempdir().unwrap();
    let (cfg, out, _) = run(dir.path(), CONFIG);
    let m = read(&out.join("econ_monetary.arrow")).unwrap();
    let some = |v: &[Option<&str>]| v.iter().map(|x| x.map(str::to_owned)).collect::<Vec<_>>();
    assert_eq!(
        col_s(&m, "currency"),
        some(&[Some("AAA"), Some("EUR"), Some("ROW")])
    );
    assert_eq!(col_s(&m, "anchor"), some(&[Some("EUR"), None, None]));
    assert_eq!(col_f(&m, "r_star"), vec![0.025, 0.02, 0.025]);
    assert_eq!(col_f(&m, "g"), vec![0.022, 0.018, 0.022]);
    assert_eq!(col_f(&m, "pi_star")[2], 0.02);
    assert_eq!(col_f(&m, "reserves"), vec![0.12, 0.06, 0.0]);
    assert_eq!(
        col_s(&m, "reserves_source"),
        some(&[Some("wb"), Some("wb"), None])
    );
    assert_eq!((col_f(&m, "a_pi")[2], col_f(&m, "a_y")[2]), (0.5, 0.5));
    let input = dir.path().join("in");
    monetary(&input, Some("DDD"));
    let err = subset(&input, &cfg, &dir.path().join("o")).unwrap_err();
    assert!(err.contains("AAA pegs to DDD"), "{err}");
}

#[test]
fn subset_is_deterministic() {
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let (_, out_a, ra) = run(a.path(), CONFIG);
    let (_, out_b, rb) = run(b.path(), CONFIG);
    assert_eq!(ra.tables, rb.tables);
    assert_eq!(
        std::fs::read(out_a.join("manifest.json")).unwrap(),
        std::fs::read(out_b.join("manifest.json")).unwrap()
    );
}

/// The counties are built from share-alike files (#1764): a cut has no such table and takes the one
/// of an earlier cut away.
#[test]
fn the_counties_are_left_out() {
    let dir = tempfile::tempdir().unwrap();
    let out = dir.path().join("out");
    std::fs::create_dir_all(&out).unwrap();
    std::fs::write(out.join("counties.arrow"), "an earlier cut").unwrap();
    let (_, out, report) = run(dir.path(), CONFIG);
    assert!(dir.path().join("in/counties.arrow").exists());
    assert!(!out.join("counties.arrow").exists());
    assert!(!report.tables.contains_key("counties.arrow"));
    let ci = Config::parse(include_str!("../config/subset_ci.toml")).unwrap();
    assert!(ci.exclude_sources.iter().any(|s| s == "geoboundaries"));
}

#[test]
fn manifest_excludes_share_alike_and_validation_sources() {
    let dir = tempfile::tempdir().unwrap();
    let (_, out, _) = run(dir.path(), CONFIG);
    let m: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(out.join("manifest.json")).unwrap()).unwrap();
    let kept: Vec<&str> = m["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["source"].as_str().unwrap())
        .collect();
    assert_eq!(kept, ["baci", "faostat"]);
    assert_eq!(
        m["excluded_sources"],
        serde_json::json!(["epr-v1", "exiobase-3"])
    );
    // every table keeps its lineage less the excluded sources; the members of the rest of world
    // take the countries table's, whose columns they are (RFC 0568)
    let lineage = m["lineage"].as_object().unwrap();
    let tables = m["tables"].as_object().unwrap();
    assert_eq!(
        lineage.keys().collect::<Vec<_>>(),
        tables.keys().collect::<Vec<_>>()
    );
    for t in ["econ_io.arrow", "econ_countries.arrow", "row_members.arrow"] {
        assert_eq!(lineage[t], serde_json::json!(["baci"]), "{t}");
    }
    assert_eq!(
        lineage["econ_supply_shocks.arrow"],
        serde_json::json!(["baci", "faostat"])
    );
}

#[test]
fn missing_rule_and_cap_are_errors() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    let no_rule = CONFIG.replace("fd_0 = \"mean\"\n", "");
    let err = subset(
        &input,
        &Config::parse(&no_rule).unwrap(),
        &dir.path().join("o1"),
    )
    .unwrap_err();
    assert!(err.contains("fd_0"), "{err}");
    let (_, missing) = schema(&input, &Config::parse(&no_rule).unwrap()).unwrap();
    assert_eq!(missing, ["econ_countries.arrow.fd_0"]);
    let tiny = CONFIG.replace("cap_mb = 25", "cap_mb = 0");
    let err = subset(
        &input,
        &Config::parse(&tiny).unwrap(),
        &dir.path().join("o2"),
    )
    .unwrap_err();
    assert!(err.contains("cap"), "{err}");
}

#[test]
fn calibrated_pack_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    put(&input, "epsilon.arrow", vec![("x", f(&[1.0]))]);
    let err = subset(
        &input,
        &Config::parse(CONFIG).unwrap(),
        &dir.path().join("o"),
    )
    .unwrap_err();
    assert!(err.contains("epsilon.arrow"), "{err}");
}

fn col_u(t: &Table, name: &str) -> Vec<u32> {
    let i = t.names.iter().position(|n| n == name).unwrap();
    match &t.cols[i] {
        ceteris_pack::subset::Col::U32(v) => v.clone(),
        _ => panic!("{name}"),
    }
}

#[test]
fn rest_of_world_is_one_pseudo_province_with_a_port() {
    let dir = tempfile::tempdir().unwrap();
    let (_, out, _) = run(dir.path(), CONFIG);
    let t = |n: &str| read(&out.join(n)).unwrap();
    // C and D's provinces sum into province 3; value added weights the centroid (3 : 12 on lon
    // 10 and 20), lat 0
    let e = t("econ_provinces.arrow");
    assert_eq!(col_f(&e, "population")[3], 9.0);
    assert_eq!(col_f(&e, "va_0")[3], 16.0);
    let p = t("provinces.arrow");
    let lon = col_f(&p, "lon")[3];
    assert!((10.0..20.0).contains(&lon) && lon > 15.0, "{lon}");
    assert_eq!(col_f(&p, "lat")[3], 0.0);
    // province node 3 (after the kept provinces), the old sea node at 4, the port last
    let n = t("nodes.arrow");
    assert_eq!(col_u(&n, "province")[3], 3);
    assert_eq!(col_u(&n, "province")[5], 3);
    let ed = t("edges.arrow");
    assert_eq!(col_u(&ed, "a")[3..], [3, 4]);
    assert_eq!(col_u(&ed, "b")[3..], [5, 5]);
    let g = t("gateways.arrow");
    assert_eq!(col_u(&g, "node")[1], 5);
    assert_eq!(col_u(&g, "country")[1], 2);
    assert_eq!(col_f(&g, "mass")[1], 1.0);
    assert_eq!(col_f(&t("econ_pops.arrow"), "population")[2], 9.0);
}

#[test]
fn row_members_lists_the_absorbed_countries_with_their_gdp() {
    let dir = tempfile::tempdir().unwrap();
    let (_, out, _) = run(dir.path(), CONFIG);
    let m = read(&out.join("row_members.arrow")).unwrap();
    let i = m.names.iter().position(|n| n == "code").unwrap();
    match &m.cols[i] {
        ceteris_pack::subset::Col::S(v) => {
            assert_eq!(v, &[Some("C".to_owned()), Some("D".to_owned())])
        }
        _ => panic!("code"),
    }
    assert_eq!(col_f(&m, "gdp"), vec![30.0, 10.0]);
}

/// A null in a text column (`price_level_basis` of a non-PWT economy) is read as null; a null
/// elsewhere is still refused.
#[test]
fn text_nulls_are_kept_and_other_nulls_refused() {
    let dir = tempfile::tempdir().unwrap();
    let text: ArrayRef = Arc::new(StringArray::from(vec![Some("icp"), None]));
    put(dir.path(), "t.arrow", vec![("basis", text)]);
    let t = read(&dir.path().join("t.arrow")).unwrap();
    match &t.cols[0] {
        ceteris_pack::subset::Col::S(v) => assert_eq!(v, &[Some("icp".to_owned()), None]),
        _ => panic!("basis"),
    }
    let number: ArrayRef = Arc::new(Float64Array::from(vec![Some(1.0), None]));
    put(dir.path(), "n.arrow", vec![("x", number)]);
    assert!(
        read(&dir.path().join("n.arrow"))
            .unwrap_err()
            .ends_with("null value")
    );
}

#[test]
fn repeated_country_codes_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    put(
        &input,
        "econ_countries.arrow",
        vec![
            ("code", s(&["A", "B", "C", "C"])),
            ("gdp", f(&[10.0, 20.0, 30.0, 10.0])),
            ("fd_0", f(&[0.5, 0.5, 0.2, 0.6])),
            ("owner_0", f(&[0.0, 0.1, 0.2, 0.3])),
            ("x_imputed", flags(&[false, false, true, false])),
            ("x_source", s(&["a", "b", "c", "d"])),
        ],
    );
    let err = subset(
        &input,
        &Config::parse(CONFIG).unwrap(),
        &dir.path().join("o"),
    )
    .unwrap_err();
    assert_eq!(err, "country C appears twice in econ_countries");
}

/// The country rows of the subset's `econ_mortality_standard` and `econ_mortality`.
fn mortality_rows(out: &Path) -> Vec<ceteris_pack::econ::mortality::CountryMortality> {
    let st = read(&out.join("econ_mortality_standard.arrow")).unwrap();
    let m = read(&out.join("econ_mortality.arrow")).unwrap();
    let (l, e) = (col_f(&st, "l"), col_f(&st, "e"));
    (0..m.rows())
        .map(|c| {
            let at = |v: &[f64], s: usize| -> [f64; 21] {
                std::array::from_fn(|i| v[(c * 2 + s) * 21 + i])
            };
            ceteris_pack::econ::mortality::CountryMortality {
                standard: [at(&l, 0), at(&l, 1)],
                e: [at(&e, 0), at(&e, 1)],
                beta: col_f(&m, "beta")[c],
                alpha: col_f(&m, "alpha")[c],
                alpha_edu: std::array::from_fn(|k| col_f(&m, &format!("alpha_edu{k}"))[c]),
                e100: [col_f(&m, "e100_male")[c], col_f(&m, "e100_female")[c]],
                rate_gap: col_f(&m, "rate_gap")[c],
                life: ceteris_pack::econ::mortality::Life {
                    factor: std::array::from_fn(|s| {
                        std::array::from_fn(|g| col_f(&m, &format!("m_over_h_{}_{g}", SEX[s]))[c])
                    }),
                    exit: std::array::from_fn(|s| {
                        std::array::from_fn(|g| col_f(&m, &format!("exit_{}_{g}", SEX[s]))[c])
                    }),
                    infant: std::array::from_fn(|s| {
                        let v = |name: &str| col_f(&m, &format!("{name}_{}", SEX[s]))[c];
                        ceteris_pack::read::wpp::Infant {
                            m0: v("m0"),
                            l1: v("l1"),
                            big_l0: v("big_l0"),
                            m1: v("m1"),
                            big_l1: v("big_l1"),
                        }
                    }),
                    births: col_f(&m, "births")[c],
                },
            }
        })
        .collect()
}

/// The sexes as the life columns spell them.
const SEX: [&str; 2] = ["male", "female"];

/// Country c's input rows of `econ_mortality_standard` and `econ_mortality`.
fn input_mortality(c: usize) -> ceteris_pack::econ::mortality::CountryMortality {
    ceteris_pack::econ::mortality::CountryMortality {
        standard: [survivorship(c, 0), survivorship(c, 1)],
        e: [std::array::from_fn(|i| 72.0 - 3.5 * i as f64); 2],
        beta: 1.0,
        alpha: 0.0,
        alpha_edu: levels(c),
        e100: [1.8 + 0.1 * c as f64, 2.2 + 0.1 * c as f64],
        rate_gap: RATE_GAP[c],
        life: input_life(c),
    }
}

/// The summed cohorts of `provinces`, every cell with `cell_persons` of it.
fn cohorts_of(
    provinces: &[u32],
    cell_persons: &dyn Fn((u32, u8, u8, u8)) -> u64,
) -> ceteris_pack::econ::cohorts::Country {
    let mut c = ceteris_pack::econ::cohorts::Country {
        counts: [[[0; 4]; 21]; 2],
        donor: None,
    };
    for &p in provinces {
        for a in 0..21u8 {
            for s in 0..2u8 {
                for e in 0..4u8 {
                    c.counts[s as usize][a as usize][e as usize] += cell_persons((p, a, s, e));
                }
            }
        }
    }
    c
}

/// RFC 0547 D3 (ADR 0897): kept countries keep their mortality rows; the rest of world's are
/// built by the builder's functions from its members' summed cohorts and person-weighted
/// national risks, so in every band and sex its monthly deaths on its cohorts are C's and D's
/// on theirs. Its rate gap is the largest of its members' (a bound), its slope 1 and national
/// level 0, and its own identities hold (ADR 0898).
#[test]
fn rest_of_world_mortality_keeps_its_members_deaths() {
    use ceteris_pack::econ::cohorts::Country;
    use ceteris_pack::econ::mortality::{self, CountryMortality};
    let dir = tempfile::tempdir().unwrap();
    let (_, out, _) = run(dir.path(), CONFIG);
    let st = read(&out.join("econ_mortality_standard.arrow")).unwrap();
    assert_eq!(st.rows(), 3 * 2 * 21);
    assert_eq!(col_u(&st, "country")[2 * 21 * 2], 2);
    let rows = mortality_rows(&out);
    assert_eq!(rows.len(), 3);
    let input = input_mortality;
    assert_eq!(rows[0], input(0));
    assert_eq!(rows[1], input(1));
    let row = &rows[2];
    assert_eq!((row.beta, row.alpha, row.alpha_edu[0]), (1.0, 0.0, 0.0));
    assert_eq!(row.rate_gap, 0.04);
    let cohorts = |provinces: &[u32]| cohorts_of(provinces, &persons);
    let (members, row_cohorts) = ([(2, cohorts(&[3])), (3, cohorts(&[4]))], cohorts(&[3, 4]));
    let deaths = |m: &CountryMortality, c: &Country, s: usize, a: usize| -> f64 {
        let n: u64 = c.counts[s][a].iter().sum();
        n as f64 * mortality::mix_risk(m, c, s, a).unwrap()
    };
    for s in 0..2 {
        for a in 0..21 {
            let want: f64 = members
                .iter()
                .map(|(k, c)| deaths(&input(*k), c, s, a))
                .sum();
            let got = deaths(row, &row_cohorts, s, a);
            assert!(
                (got / want - 1.0).abs() < 1e-9,
                "sex {s} band {a}: {got} against {want}"
            );
        }
    }
    let national = std::array::from_fn(|s| {
        let mut l = [1.0; 21];
        for a in 0..20 {
            let n: u64 = row_cohorts.counts[s][a].iter().sum();
            let q = members
                .iter()
                .map(|(k, c)| deaths(&input(*k), c, s, a))
                .sum::<f64>()
                / n as f64;
            l[a + 1] = l[a] * libm::pow(1.0 - q, 60.0);
        }
        l
    });
    mortality::check(row, &national, &row_cohorts).unwrap();

    // RFC 0556: births summed, and by sex and kernel age group the rest of world's deaths and
    // exits on its persons (age 0 the births times L_0 of each sex, as the run starts) are its
    // members' on theirs
    assert_eq!(row.life.births, input(2).life.births + input(3).life.births);
    let share = [105.0 / 205.0, 100.0 / 205.0];
    let group = |m: &CountryMortality, c: &Country, s: usize, g: usize| -> f64 {
        let band = |b: usize| c.counts[s][b].iter().sum::<u64>() as f64;
        let age_0 = (share[s] * m.life.births * m.life.infant[s].big_l0).min(band(0));
        match g {
            0 => age_0,
            1 => band(0) - age_0,
            _ => band(g - 1),
        }
    };
    let rate = |m: &CountryMortality, c: &Country, s: usize, g: usize| -> f64 {
        let q = mortality::mix_risk(m, c, s, g.saturating_sub(1)).unwrap();
        m.life.factor[s][g] * -12.0 * libm::log1p(-q)
    };
    for s in 0..2 {
        for g in 0..22 {
            let exit = |m: &CountryMortality| if g < 21 { m.life.exit[s][g] } else { 0.0 };
            let (mut deaths, mut exits) = (0.0, 0.0);
            for (k, c) in &members {
                let m = input(*k);
                deaths += group(&m, c, s, g) * rate(&m, c, s, g);
                exits += group(&m, c, s, g) * exit(&m);
            }
            let n = group(row, &row_cohorts, s, g);
            let (d, x) = (n * rate(row, &row_cohorts, s, g), n * exit(row));
            assert!(
                (d / deaths - 1.0).abs() < 1e-8,
                "sex {s} group {g}: deaths {d} against {deaths}"
            );
            assert!(
                (x - exits).abs() <= 1e-12 * exits,
                "sex {s} group {g}: exits {x} against {exits}"
            );
        }
    }
}

/// A pack whose `econ_mortality` predates RFC 0556 (no life-table columns) is refused by name:
/// the rest of world's flows cannot be built from it.
#[test]
fn a_mortality_table_without_life_columns_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    let per = |x: f64| f(&[x; 4]);
    put(
        &input,
        "econ_mortality.arrow",
        vec![
            ("country", u(&[0, 1, 2, 3])),
            ("beta", per(1.0)),
            ("alpha", per(0.0)),
            ("alpha_edu0", per(0.0)),
            ("alpha_edu1", per(-0.1)),
            ("alpha_edu2", per(-0.3)),
            ("alpha_edu3", per(-0.5)),
            ("e100_male", per(1.8)),
            ("e100_female", per(2.2)),
            ("rate_gap", per(0.01)),
        ],
    );
    let err = subset(
        &input,
        &Config::parse(CONFIG).unwrap(),
        &dir.path().join("o"),
    )
    .unwrap_err();
    assert!(err.contains("predates RFC 0556"), "{err}");
}

/// A band and sex where the rest of world has no persons (sex 1 at 90-94 and sex 0 at 100 and
/// over, in every province) builds: its risk there is each member's risk at the education shares
/// the builder gives an empty band, weighted by the member's persons of that sex over all bands,
/// and every populated band still keeps its members' deaths.
#[test]
fn rest_of_world_mortality_takes_a_band_without_persons() {
    use ceteris_pack::econ::cohorts::Country;
    use ceteris_pack::econ::mortality::{self, CountryMortality};
    const EMPTY: [(u8, u8); 2] = [(1, 18), (0, 20)];
    let cell = |(p, a, s, e): (u32, u8, u8, u8)| {
        if EMPTY.contains(&(s, a)) {
            0
        } else {
            persons((p, a, s, e))
        }
    };
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    cohort_table(&input, &cell);
    let out = dir.path().join("out");
    subset(&input, &Config::parse(CONFIG).unwrap(), &out).unwrap();
    let rows = mortality_rows(&out);
    assert_eq!(rows.len(), 3);
    let row = &rows[2];
    let members = [(2, cohorts_of(&[3], &cell)), (3, cohorts_of(&[4], &cell))];
    let row_cohorts = cohorts_of(&[3, 4], &cell);
    let row_shares = mortality::shares(&row_cohorts);
    for &(s, a) in &EMPTY {
        let (s, a) = (s as usize, a as usize);
        assert_eq!(row_cohorts.counts[s][a], [0; 4]);
        let (mut sum, mut weight) = (0.0, 0.0);
        for (k, c) in &members {
            let w = c.counts[s].iter().flatten().sum::<u64>() as f64;
            let shares = mortality::shares(c);
            sum += w * mortality::shares_risk(&input_mortality(*k), &shares[s][a], s, a);
            weight += w;
        }
        let want = sum / weight;
        let got = mortality::shares_risk(row, &row_shares[s][a], s, a);
        assert!(
            (got / want - 1.0).abs() < 1e-9,
            "empty sex {s} band {a}: {got} against {want}"
        );
    }
    let deaths = |m: &CountryMortality, c: &Country, s: usize, a: usize| -> f64 {
        let n: u64 = c.counts[s][a].iter().sum();
        mortality::mix_risk(m, c, s, a).map_or(0.0, |q| n as f64 * q)
    };
    for s in 0..2 {
        for a in 0..21 {
            if EMPTY.contains(&(s as u8, a as u8)) {
                continue;
            }
            let want: f64 = members
                .iter()
                .map(|(k, c)| deaths(&input_mortality(*k), c, s, a))
                .sum();
            let got = deaths(row, &row_cohorts, s, a);
            assert!(
                (got / want - 1.0).abs() < 1e-9,
                "sex {s} band {a}: {got} against {want}"
            );
        }
    }
}

/// A pack whose `econ_mortality_standard` predates RFC 0547 (keyed by sex and age only) is
/// refused by name: the rest of world cannot be built from it.
#[test]
fn a_standard_without_the_country_key_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    put(
        &input,
        "econ_mortality_standard.arrow",
        vec![("sex", b(&[0])), ("age", b(&[0])), ("l", f(&[1.0]))],
    );
    let err = subset(
        &input,
        &Config::parse(CONFIG).unwrap(),
        &dir.path().join("o"),
    )
    .unwrap_err();
    assert!(err.contains("predates RFC 0547"), "{err}");
}

/// Public finances (ADRs 0891, 0893, 0904) by the CI configuration's own rules: C and D, of GDP
/// 30 and 10, make the rest of world.
#[test]
fn rest_of_world_finances_weigh_each_rate_by_what_it_prices() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    let text = include_str!("../config/subset_ci.toml");
    let from = text.find("[rules.econ_revenue]").unwrap();
    let to = text.find("[rules.econ_io]").unwrap();
    let config = Config::parse(&format!("{CONFIG}{}", &text[from..to])).unwrap();

    // two instruments, VAT (2) and corporate (3), for each country
    let keys: Vec<(u32, u8)> = (0..4).flat_map(|c| [(c, 2), (c, 3)]).collect();
    let by = |v: [[f64; 2]; 4]| f(&v.concat());
    let on = |v: [[bool; 2]; 4]| flags(&v.concat());
    let none = [[false; 2]; 4];
    let years: ArrayRef = Arc::new(UInt16Array::from(vec![2000; 8]));
    let revenue = |published: [[bool; 2]; 4]| {
        vec![
            ("country", u(&keys.iter().map(|k| k.0).collect::<Vec<_>>())),
            (
                "instrument",
                b(&keys.iter().map(|k| k.1).collect::<Vec<_>>()),
            ),
            (
                "revenue",
                by([[0.1, 0.02], [0.2, 0.03], [0.08, 0.04], [0.04, 0.02]]),
            ),
            (
                "unrated_revenue",
                by([[0.0; 2], [0.0; 2], [0.01, 0.0], [0.005, 0.0]]),
            ),
            (
                "statutory_rate",
                by([[0.2, 0.3], [0.2, 0.3], [0.16, 0.35], [0.0, 0.25]]),
            ),
            ("rate_published", on(published)),
            ("informality", by([[0.1; 2], [0.2; 2], [0.3; 2], [0.5; 2]])),
            ("year", years.clone()),
            ("revenue_imputed", on(none)),
            ("revenue_split", on(none)),
            ("informality_imputed", on(none)),
        ]
    };
    let mut published = [[true; 2]; 4];
    published[3][0] = false;
    put(&input, "econ_revenue.arrow", revenue(published));
    let zero = flags(&[false; 4]);
    put(
        &input,
        "econ_fiscal.arrow",
        vec![
            ("country", u(&[0, 1, 2, 3])),
            ("debt", f(&[0.5, 0.6, 0.2, 1.0])),
            ("primary_balance", f(&[0.0, 0.0, 0.01, -0.03])),
            ("other_revenue", f(&[0.1; 4])),
            ("interest_rate", f(&[0.05, 0.05, 0.04, 0.12])),
            ("debt_missing", zero.clone()),
            ("primary_balance_imputed", zero.clone()),
            ("other_revenue_imputed", flags(&[false, false, false, true])),
            ("interest_net", zero.clone()),
            ("interest_imputed", zero.clone()),
            ("fiscal_year_single", zero),
        ],
    );
    let years: ArrayRef = Arc::new(UInt16Array::from(vec![2000; 4]));
    put(
        &input,
        "econ_spending.arrow",
        vec![
            ("country", u(&[0, 1, 2, 3])),
            ("category", b(&[0; 4])),
            ("spending", f(&[0.1, 0.1, 0.2, 0.4])),
            ("year", years),
            ("cofog", flags(&[true, true, true, false])),
            ("spending_imputed", flags(&[false; 4])),
        ],
    );
    let out = dir.path().join("out");
    subset(&input, &config, &out).unwrap();
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-12, "{a}, expected {b}");
    let r = read(&out.join("econ_revenue.arrow")).unwrap();
    assert_eq!(r.rows(), 6);
    let (rate, unrated) = (col_f(&r, "statutory_rate"), col_f(&r, "unrated_revenue"));
    near(col_f(&r, "revenue")[4], 0.07);
    // D has no VAT rate: C's prices the combination, and D's receipts are unrated
    near(rate[4], 0.16);
    near(unrated[4], (0.01 * 30.0 + 0.04 * 10.0) / 40.0);
    near(rate[5], (0.35 * 30.0 + 0.25 * 10.0) / 40.0);
    near(unrated[5], 0.0);
    let fiscal = read(&out.join("econ_fiscal.arrow")).unwrap();
    near(col_f(&fiscal, "debt")[2], 0.4);
    // debts of 6 at 4% and 10 at 12%
    near(col_f(&fiscal, "interest_rate")[2], 0.09);
    let spending = read(&out.join("econ_spending.arrow")).unwrap();
    near(col_f(&spending, "spending")[2], 0.25);

    // no member with a VAT rate: none for the combination, and its own unrated part
    published[2][0] = false;
    put(&input, "econ_revenue.arrow", revenue(published));
    subset(&input, &config, &out).unwrap();
    let r = read(&out.join("econ_revenue.arrow")).unwrap();
    near(col_f(&r, "statutory_rate")[4], 0.0);
    near(
        col_f(&r, "unrated_revenue")[4],
        (0.01 * 30.0 + 0.005 * 10.0) / 40.0,
    );
}

/// Migrants (ADR 0988): persons add up over the rest of world's members, and those between two
/// members are not abroad.
#[test]
fn rest_of_world_migrants_leave_out_moves_between_its_members() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    let text = include_str!("../config/subset_ci.toml");
    let from = text.find("[rules.econ_migrants]").unwrap();
    let to = text.find("# Persons by settlement class").unwrap();
    let config = Config::parse(&format!("{CONFIG}{}", &text[from..to])).unwrap();
    // within A, A to B, A to C, A to D, C to B, C to D, within D, D to B
    put(
        &input,
        "econ_migrants.arrow",
        vec![
            ("origin", u(&[0, 0, 0, 0, 2, 2, 3, 3])),
            ("destination", u(&[0, 1, 2, 3, 1, 3, 3, 1])),
            ("stock", f(&[0.0, 1.0, 2.0, 4.0, 8.0, 16.0, 0.0, 32.0])),
            ("flow", f(&[7.0, 0.1, 0.2, 0.4, 0.8, 1.6, 9.0, 3.2])),
            (
                "flow_imputed",
                flags(&[false, false, false, true, false, false, true, false]),
            ),
        ],
    );
    let out = dir.path().join("out");
    subset(&input, &config, &out).unwrap();
    let m = read(&out.join("econ_migrants.arrow")).unwrap();
    assert_eq!(
        (col_u(&m, "origin"), col_u(&m, "destination")),
        (vec![0, 0, 0, 2], vec![0, 1, 2, 1])
    );
    assert_eq!(col_f(&m, "stock"), [0.0, 1.0, 6.0, 40.0]);
    assert_eq!(col_f(&m, "flow"), [7.0, 0.1, 0.2 + 0.4, 0.8 + 3.2]);
}

/// Settlement classes (ADR 0995): kept provinces keep their rows, and the rest of world's one
/// province holds its members' persons by class.
#[test]
fn the_rest_of_world_adds_its_members_settlement_classes() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("in");
    std::fs::create_dir_all(&input).unwrap();
    pack(&input);
    let text = include_str!("../config/subset_ci.toml");
    let from = text.find("[rules.econ_settlement]").unwrap();
    let to = text.find("[rules.econ_io]").unwrap();
    let config = Config::parse(&format!("{CONFIG}{}", &text[from..to])).unwrap();
    // provinces A0, A1, B0, C0 and D0 by rural, town and city
    let persons: Vec<f64> = (1..=15).map(f64::from).collect();
    let before: Vec<f64> = persons.iter().map(|n| 2.0 * n).collect();
    let province: Vec<u32> = (0..15).map(|i| i / 3).collect();
    let class: Vec<u8> = (0..15).map(|i| i % 3).collect();
    put(
        &input,
        "econ_settlement.arrow",
        vec![
            ("province", u(&province)),
            ("class", b(&class)),
            ("persons", f(&persons)),
            ("persons_before", f(&before)),
        ],
    );
    let out = dir.path().join("out");
    subset(&input, &config, &out).unwrap();
    let t = read(&out.join("econ_settlement.arrow")).unwrap();
    assert_eq!(
        col_u(&t, "province"),
        (0..12).map(|i| i / 3).collect::<Vec<u32>>()
    );
    let got = col_f(&t, "persons");
    assert_eq!(got[..9], persons[..9]);
    assert_eq!(got[9..], [10.0 + 13.0, 11.0 + 14.0, 12.0 + 15.0]);
    assert_eq!(col_f(&t, "persons_before")[9..], [46.0, 50.0, 54.0]);
}
