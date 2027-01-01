#![allow(clippy::disallowed_methods)] // tests are not hashed; libm is required only on simulation paths
//! The goods mapping, BACI weights and the theta classes, on hand-made inputs and, when the
//! cache is present, on the 2000 sources.

mod common;

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;

use arrow_array::cast::AsArray;
use arrow_array::types::Float64Type;
use ceteris_pack::econ::build::{BACI, HS_KEY};
use ceteris_pack::econ::goods::{FIFTY, Goods, Group, Industry, TEN};
use ceteris_pack::econ::theta::{
    CALIENDO_PARRO, CLASS_SPREAD, REPLICATION, REV3_OF_CPA, by_good, caliendo_parro_by_good,
    caliendo_parro_with_value, class_means, classes, harmonic_mean, model_class_means,
    model_classes, sector_theta, sector_values,
};
use ceteris_pack::numeric::pairwise_sum;
use ceteris_pack::read::baci::{baci_values, read_hs_cpa};
use ceteris_pack::sources;
use common::{approx, cached, hs_key, write_zip};

/// The origin year of the fixtures and of the 2000 pack.
const ORIGIN: i64 = 2000;

/// ICIO 2025 edition, 50 industries (ReadMe_ICIO_small.xlsx, "Areas and Economic Activities").
const ICIO_2025: [&str; 50] = [
    "A01", "A02", "A03", "B05", "B06", "B07", "B08", "B09", "C10T12", "C13T15", "C16", "C17_18",
    "C19", "C20", "C21", "C22", "C23", "C24A", "C24B", "C25", "C26", "C27", "C28", "C29", "C301",
    "C302T309", "C31T33", "D", "E", "F", "G", "H49", "H50", "H51", "H52", "H53", "I", "J58T60",
    "J61", "J62_63", "K", "L", "M", "N", "O", "P", "Q", "R", "S", "T",
];

fn good(code: &str) -> Option<usize> {
    match TEN.of_industry(code)? {
        Industry::Good(g) => Some(g),
        Industry::Split => None,
    }
}

#[test]
fn icio_2025_has_fifty_industries() {
    let mut codes = ICIO_2025.to_vec();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), 50);
}

/// ADRs 0271 and 0273: a good for each industry, in the order of ICIO but for mining services, the first of the local goods.
#[test]
fn fifty_goods_are_the_industries() {
    let made: Vec<&str> = FIFTY.list.iter().map(|g| g.industries[0]).collect();
    let (traded, local) = made.split_at(FIFTY.traded);
    let mut order: Vec<&str> = traded.to_vec();
    order.insert(7, local[0]);
    order.extend(&local[1..]);
    assert_eq!(order, ICIO_2025);
    assert_eq!((local[0], FIFTY.traded), ("B09", 26));
    assert!(FIFTY.list.iter().all(|g| g.industries.len() == 1));
    for (g, code) in made.iter().enumerate() {
        assert_eq!(FIFTY.of_industry(code), Some(Industry::Good(g)));
        let ten = TEN
            .list
            .iter()
            .find(|t| t.industries.contains(code))
            .unwrap();
        let of = &FIFTY.list[g];
        // refined fuels are made by factories, and shared a good with what is pumped
        let group = if *code == "C19" {
            Group::Manufacturing
        } else {
            ten.group
        };
        assert_eq!(of.group, group, "{code}");
        let coverage = if *code == "B09" { 0.0 } else { ten.coverage };
        assert_eq!(of.coverage, coverage, "{code}");
    }
    assert_eq!(FIFTY.of_industry("B05_06"), Some(Industry::Split));
    assert_eq!(FIFTY.of_industry("C24"), None);
    let mut names: Vec<&str> = FIFTY.list.iter().map(|g| g.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), 50);
}

/// Every HS line of the key falls in one traded good, and each traded good has lines.
#[test]
fn every_traded_good_of_the_fifty_has_a_division() {
    let divisions = (1..=99).map(|d| format!("{d:02}"));
    let mut of: Vec<usize> = divisions.flat_map(|d| FIFTY.of_division(&d)).collect();
    of.sort_unstable();
    of.dedup();
    assert_eq!(of, (0..50).collect::<Vec<_>>());
    for (code, industry) in [
        ("A01", "A01"),
        ("C24A", "C24A"),
        ("C24B", "C24B"),
        ("C301", "C301"),
        ("C302_309", "C302T309"),
        ("C303", "C302T309"),
        ("C325", "C31T33"),
    ] {
        let good = FIFTY.of_cpa(code).map(|g| FIFTY.list[g].industries[0]);
        assert_eq!(good, Some(industry), "{code}");
    }
}

#[test]
fn every_icio_industry_is_mapped_once() {
    assert!(
        ICIO_2025
            .iter()
            .all(|c| good(c).is_some_and(|g| g < TEN.len()))
    );
    let goods: std::collections::BTreeSet<usize> =
        ICIO_2025.iter().filter_map(|c| good(c)).collect();
    assert_eq!(goods, (0..TEN.len()).collect());
}

#[test]
fn icio_map_follows_the_spec_table() {
    let services: Vec<&str> = ICIO_2025
        .iter()
        .copied()
        .filter(|c| "GHIJKLMNOPQRST".contains(&c[..1]))
        .collect();
    let expected: [(usize, Vec<&str>); 10] = [
        (0, vec!["A01", "A02", "A03"]),
        (1, vec!["B06", "B09", "C19"]),
        (2, vec!["B05", "B07", "B08"]),
        (3, vec!["C10T12"]),
        (4, vec!["C13T15", "C16", "C17_18", "C31T33"]),
        (5, vec!["C20", "C21", "C22", "C23", "C24A", "C24B", "C25"]),
        (6, vec!["C26", "C27", "C28", "C29", "C301", "C302T309"]),
        (7, vec!["D", "E"]),
        (8, vec!["F"]),
        (9, services),
    ];
    for (g, codes) in expected {
        for code in codes {
            assert_eq!(good(code), Some(g), "{code}");
        }
    }
}

#[test]
fn c19_is_in_good_1() {
    assert_eq!(good("C19"), Some(1));
    assert_eq!(TEN.of_division("19"), [1]);
    assert_eq!(TEN.of_cpa("C19"), Some(1));
    assert_eq!(TEN.list[1].name, "Crude oil, gas and refined fuels");
    assert_eq!(TEN.list[5].name, "Chemicals and metals");
}

#[test]
fn older_edition_names_map_to_the_same_goods() {
    assert_eq!(good("A01_02"), Some(0));
    assert_eq!(good("B07_08"), Some(2));
    assert_eq!(good("C24"), Some(5));
    assert_eq!(good("C30"), Some(6));
}

#[test]
fn combined_coal_oil_gas_is_a_split_marker() {
    assert_eq!(TEN.of_industry("B05_06"), Some(Industry::Split));
    assert_eq!(TEN.of_industry("nonsense"), None);
}

#[test]
fn traded_and_local_goods() {
    assert_eq!(TEN.traded, 7);
    assert_eq!(TEN.len(), TEN.len());
}

#[test]
fn division_to_good_covers_isic_goods_divisions() {
    assert_eq!(TEN.of_division("01"), [0]);
    assert_eq!(TEN.of_division("05"), [2]);
    assert_eq!(TEN.of_division("06"), [1]);
    assert_eq!(TEN.of_division("24"), [5]);
    assert_eq!(TEN.of_division("30"), [6]);
    assert_eq!(TEN.of_division("35"), [7]);
    assert_eq!(TEN.of_division("45"), [9]);
    assert_eq!(TEN.of_division("99"), [9]);
    assert_eq!(TEN.of_division("04"), [0; 0]);
    assert_eq!(TEN.of_division("100"), [0; 0]);
}

#[test]
fn cpa_codes_map_to_goods_through_their_division() {
    assert_eq!(TEN.of_cpa("A01"), Some(0));
    assert_eq!(TEN.of_cpa("B05"), Some(2));
    assert_eq!(TEN.of_cpa("B06"), Some(1));
    assert_eq!(TEN.of_cpa("B072"), Some(2));
    assert_eq!(TEN.of_cpa("C24A"), Some(5));
    assert_eq!(TEN.of_cpa("C254"), Some(5));
    assert_eq!(TEN.of_cpa("C302_309"), Some(6));
    assert_eq!(TEN.of_cpa("C262"), Some(6));
    assert_eq!(TEN.of_cpa("C32X325"), Some(4));
    assert_eq!(TEN.of_cpa("C325"), Some(4));
    assert_eq!(TEN.of_cpa("D35"), Some(7));
    assert_eq!(TEN.of_cpa("E38"), Some(7));
    assert_eq!(TEN.of_cpa("J58"), Some(9));
    assert_eq!(TEN.of_cpa("R90"), Some(9));
    assert_eq!(TEN.of_cpa("_X"), None);
    assert_eq!(TEN.of_cpa("C"), None);
}

fn names(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

#[test]
fn hs_goods_put_each_line_in_one_good() {
    let key = names(&[
        ("270111", "B05"),
        ("270900", "B06"),
        ("270120", "C19"),
        ("999999", "_X"),
    ]);
    let got: Vec<(&str, usize)> = TEN.hs(&key).into_iter().collect();
    assert_eq!(got, [("270111", 2), ("270120", 1), ("270900", 1)]);
}

#[test]
fn gold_and_books_take_the_adapted_goods() {
    let dir = tempfile::tempdir().unwrap();
    let lines = [
        ("710812", "B072"),
        ("710813", "C24B"),
        ("490199", "J58"),
        ("852410", "J59_60"),
        ("271600", "D35"),
        ("970110", "R90"),
    ];
    let key = read_hs_cpa(&hs_key(&dir.path().join("key.xlsx"), &lines)).unwrap();
    let got = TEN.hs(&key);
    assert_eq!(got["710812"], 5);
    assert_eq!(got["490199"], 4);
    assert_eq!(got["852410"], 4);
    assert_eq!(got["271600"], 7);
    assert_eq!(got["970110"], 9);
}

fn baci(path: &Path, rows: &[&str]) -> std::path::PathBuf {
    let y2000 = format!("t,i,j,k,v,q\n{}\n", rows.join("\n"));
    write_zip(
        path,
        &[
            ("BACI_HS92_Y2000_V202601.csv", &y2000),
            (
                "BACI_HS92_Y2001_V202601.csv",
                "t,i,j,k,v,q\n2001,1,2,10121,1,999\n2001,1,2,440310,1000,1\n",
            ),
        ],
    )
}

#[test]
fn weights_from_baci_pins_tonnes_per_usd() {
    let dir = tempfile::tempdir().unwrap();
    // One HS line per traded good: hs6 to the CPA 2.1 activity in divisions 01, 06, 05, 10, 13,
    // 20 and 26.
    let lines = [
        ("010121", "A01"),
        ("270900", "B06"),
        ("270112", "B05"),
        ("020110", "C10"),
        ("520100", "C13"),
        ("290110", "C20"),
        ("850110", "C261"),
    ];
    // BACI v is thousands of USD, q is tonnes; k carries no leading zero. t,i,j,k,v,q.
    let rows = [
        "2000,1,2,10121,2,3",  // good 0: 3 t for 2000 USD
        "2000,1,3,10121,3,1",  // good 0: 1 t for 3000 USD
        "2000,2,3,10121,100,", // good 0: no q, out of numerator and denominator
        "2000,1,2,10121,0.5,", // good 0: no q, fractional value
        "2000,1,2,270900,8,2",
        "2000,1,2,270112,4,40",
        "2000,1,2,20110,5,10",
        "2000,1,2,520100,10,1",
        "2000,1,2,290110,20,4",
        "2000,1,2,850110,50,1",
        "2000,1,2,999999,7,7", // absent from the key
    ];
    let w = TEN
        .weights(
            &baci(&dir.path().join("baci.zip"), &rows),
            &hs_key(&dir.path().join("key.xlsx"), &lines),
            ORIGIN,
        )
        .unwrap();
    // tonnes / (v x 1000): the 100 and 0.5 kUSD rows without q must not enter the denominator.
    let expected = [
        4.0 / 5000.0,
        2.0 / 8000.0,
        40.0 / 4000.0,
        10.0 / 5000.0,
        1.0 / 10000.0,
        4.0 / 20000.0,
        1.0 / 50000.0,
    ];
    for (g, want) in expected.into_iter().enumerate() {
        assert!(approx(w[g], want, 1e-12), "good {g}: {} vs {want}", w[g]);
    }
    assert!(w[7..].iter().all(|x| *x == 0.0));
}

/// Divisions of ISIC Rev 3 codes of Table A.1 ("1-5", "36 -37", "351 - 359") as two-digit
/// divisions present in Rev 3.
fn isic_divisions(span: &str) -> Vec<String> {
    let (lo, hi) = span.split_once('-').unwrap_or((span, span));
    let two = |t: &str| -> u32 {
        format!("{:0>2}", &t.trim()[..t.trim().len().min(2)])
            .parse()
            .unwrap()
    };
    (two(lo)..=two(hi))
        .filter(|d| matches!(d, 1 | 2 | 5 | 10..=37))
        .map(|d| format!("{d:02}"))
        .collect()
}

#[test]
fn caliendo_parro_values_are_transcribed() {
    let adr = std::fs::read_to_string(
        sources::workspace_root().join("rfcs/0023-trade-elasticity-classes.md"),
    )
    .unwrap();
    assert!(adr.contains("Table 1") && adr.contains("p. 18") && adr.contains("99% sample"));
    let rows: Vec<(String, Vec<String>, f64, f64)> = adr
        .lines()
        .filter_map(|line| {
            let cells: Vec<&str> = line
                .strip_prefix("| ")?
                .strip_suffix(" |")?
                .split(" | ")
                .collect();
            let [n, name, span, theta, se] = cells[..] else {
                return None;
            };
            n.chars().all(|c| c.is_ascii_digit()).then_some(())?;
            let se = se.strip_prefix('(')?.strip_suffix(')')?;
            Some((
                name.to_owned(),
                isic_divisions(span),
                theta.parse().ok()?,
                se.parse().ok()?,
            ))
        })
        .collect();
    assert_eq!(rows.len(), 20);
    for (row, sector) in rows.iter().zip(CALIENDO_PARRO) {
        assert_eq!(row.0, sector.name);
        assert_eq!(row.1, sector.divisions, "{}", sector.name);
        assert_eq!((row.2, row.3), (sector.theta, sector.se), "{}", sector.name);
    }
    let thetas: Vec<f64> = rows.iter().map(|r| r.2).collect();
    assert_eq!(thetas.iter().copied().fold(f64::INFINITY, f64::min), 0.39);
    assert_eq!(thetas.iter().copied().fold(0.0, f64::max), 64.85);
}

#[test]
fn theta_by_good_is_weighted_by_trade() {
    let dir = tempfile::tempdir().unwrap();
    // Two light-manufacturing lines (Textile 8.10, Wood 11.50) and one food line (2.62); one line
    // out of the key.
    let lines = [("520100", "C13"), ("440310", "C16"), ("020110", "C10")];
    let rows = [
        "2000,1,2,520100,1,", // no q: still weighs by value
        "2000,1,3,520100,2,5",
        "2000,1,2,440310,1,2",
        "2000,1,2,20110,4,1",
        "2000,1,2,999999,100,1",
    ];
    let t = caliendo_parro_by_good(
        &TEN,
        &baci(&dir.path().join("baci.zip"), &rows),
        &hs_key(&dir.path().join("key.xlsx"), &lines),
        ORIGIN,
    )
    .unwrap();
    assert!(approx(t[4], 4.0 / (3.0 / 8.10 + 1.0 / 11.50), 1e-12));
    assert!(approx(t[3], 2.62, 1e-12));
    for g in [0, 1, 2, 5, 6, 7, 8, 9] {
        assert_eq!(t[g], 0.0, "good {g}");
    }
}

#[test]
fn classes_follow_the_rule() {
    // Sorted 2, 2.9 | 4, 5.9 | 8, 9, 11: the only split into 3 within a factor 1.5.
    let t = [2.0, 4.0, 5.9, 2.9, 8.0, 9.0, 11.0];
    let v = [1.0, 1.0, 3.0, 1.0, 1.0, 1.0, 2.0];
    let (of, ct) = classes(&t, &v).unwrap();
    assert_eq!(of, [0, 1, 1, 0, 2, 2, 2]);
    let want = [
        2.0 / (1.0 / 2.0 + 1.0 / 2.9),
        4.0 / (1.0 / 4.0 + 3.0 / 5.9),
        4.0 / (1.0 / 8.0 + 1.0 / 9.0 + 2.0 / 11.0),
    ];
    for (got, want) in ct.iter().zip(want) {
        assert!(approx(*got, want, 1e-12));
    }
    for c in 0..ct.len() {
        let members: Vec<f64> = t
            .iter()
            .zip(&of)
            .filter(|(_, o)| usize::from(**o) == c)
            .map(|(x, _)| *x)
            .collect();
        let (lo, hi) = (
            members.iter().copied().fold(f64::INFINITY, f64::min),
            members.iter().copied().fold(0.0, f64::max),
        );
        assert!(hi / lo <= CLASS_SPREAD);
    }
    // Fewer distinct values still give 3 classes, the split with the smallest largest spread.
    let (of, _) = classes(&[2.0, 2.0, 2.0, 2.0, 3.0, 3.0, 3.0], &[1.0; 7]).unwrap();
    assert_eq!(of, [0, 1, 1, 1, 2, 2, 2]); // the first such split in order
    // A spread of exactly 1.5 is inside the bound.
    let (of, _) = classes(&[1.0, 1.5, 3.0, 4.5, 9.0, 13.5, 13.5], &[1.0; 7]).unwrap();
    assert_eq!(of, [0, 0, 1, 1, 2, 2, 2]);
    // Up to seven classes (ADR 0274).
    let far = [1.0, 2.0, 4.0, 8.0, 16.0, 32.0, 64.0, 128.0];
    let (of, _) = classes(&far[..7], &[1.0; 7]).unwrap();
    assert_eq!(of, [0, 1, 2, 3, 4, 5, 6]);
    let err = classes(&far, &[1.0; 8]).unwrap_err();
    assert!(err.contains("7 classes"), "{err}");
}

/// RFC 0355 D1 (ADR 0408): coal and other mining (good 2) leaves the class the ADR 0023 rule
/// puts it in with fuels; classes stay ordered by theta and fuels keep the joint class theta.
#[test]
fn good_2_takes_its_own_class() {
    let t = [9.11, 17.64, 13.53, 2.62, 7.46, 3.00, 4.14];
    let v = [1.0; 7];
    let (of, ct) = model_classes(TEN.coal(), &t, &v).unwrap();
    assert_eq!(of, [2, 4, 3, 0, 2, 0, 1]);
    assert_eq!(ct.len(), 5);
    assert_eq!(ct[3], 13.53);
    assert_eq!(ct[4], harmonic_mean(&t[1..3], &v[1..3]));
    assert!(ct.is_sorted(), "{ct:?}");
    // a good 2 above the class it leaves would break the order
    let mut high = t;
    high[2] = 20.0;
    let err = model_classes(TEN.coal(), &high, &v).unwrap_err();
    assert!(err.contains("ordered"), "{err}");
}

/// H2 prior band of each class (ADR 0023, Prior band and Amendment 2026-10-29), a check of the
/// class thetas, not built into the pack: its theta is the harmonic mean H of the sector thetas
/// (replication vector) weighted by the class's trade value per sector (the weights of
/// `classes`), and its standard error that of H for independent sector estimates by the delta
/// method, H^2 sqrt(sum_s w_s^2 se_s^2 / theta_s^4). The s.e. are the printed column's
/// (Caliendo and Parro 2015, Table 1): for Auto and Other Transport, which the replication vector
/// sets to 8.22 with no s.e. of its own, the printed estimate's s.e. goes with 8.22. `values` is
/// `sector_values` of the traded goods, `of` their classes. Returns each class's theta and
/// standard error; the band is theta +/- 2 se.
fn class_bands(values: &[[f64; 20]], of: &[u8]) -> (Vec<f64>, Vec<f64>) {
    let thetas: [f64; 20] = std::array::from_fn(sector_theta);
    let n = usize::from(of.iter().copied().max().unwrap_or(0)) + 1;
    let mut classes = vec![[0.0; 20]; n];
    for (row, &c) in values.iter().zip(of) {
        for (s, x) in classes[usize::from(c)].iter_mut().zip(row) {
            *s += x;
        }
    }
    classes
        .iter()
        .map(|v| {
            let total = pairwise_sum(v);
            let h = harmonic_mean(&thetas, v);
            let var = v
                .iter()
                .zip(&thetas)
                .zip(&CALIENDO_PARRO)
                .map(|((v, t), s)| {
                    let d = v / total * s.se / (t * t);
                    d * d
                })
                .fold(0.0, |acc, x| acc + x);
            (h, h * h * var.sqrt())
        })
        .unzip()
}

#[test]
fn class_bands_weight_the_sector_estimates() {
    // One class holding two goods: sectors 0 and 1 (Agriculture 9.11, Mining 13.53) weighted 1:3.
    let mut a = [0.0; 20];
    let mut b = [0.0; 20];
    (a[0], b[1]) = (1.0, 3.0);
    let (centre, se) = class_bands(&[a, b], &[0, 0]);
    let (w0, w1) = (0.25, 0.75);
    let h = 1.0 / (w0 / 9.11 + w1 / 13.53);
    assert!(approx(centre[0], h, 1e-12));
    // delta method: dH/dtheta_s = H^2 w_s / theta_s^2
    let var = (w0 * 2.01 / (9.11 * 9.11)).powi(2) + (w1 * 3.67 / (13.53 * 13.53)).powi(2);
    assert!(approx(se[0], h * h * f64::sqrt(var), 1e-12));
    let (arithmetic, harmonic) = class_means(&[a, b], &[0, 0]);
    assert!(approx(arithmetic[0], w0 * 9.11 + w1 * 13.53, 1e-12));
    assert_eq!(harmonic, centre);
}

#[test]
fn class_theta_is_harmonic() {
    // A two-line toy class: theta 2 and 8 with trade weights 1 and 3.
    let (theta, weight) = ([2.0, 8.0], [1.0, 3.0]);
    let want = 1.0 / (0.25 / 2.0 + 0.75 / 8.0);
    assert!(approx(harmonic_mean(&theta, &weight), want, 1e-15));
    let (of, ct) = classes(&[2.0, 2.2, 5.0, 8.0, 8.5, 20.0, 21.0], &[1.0; 7]).unwrap();
    assert_eq!(of, [0, 0, 1, 2, 2, 3, 3]);
    assert!(approx(
        ct[2],
        harmonic_mean(&[8.0, 8.5], &[1.0, 1.0]),
        1e-15
    ));
    // A zero weight leaves its theta out, even a theta of 0.
    assert_eq!(harmonic_mean(&[0.0, 4.0], &[0.0, 2.0]), 4.0);
}

/// First-order welfare of a two-line class under a non-uniform cost shock that lowers every
/// line's domestic share by the same log amount: lines are Eaton-Kortum markets with domestic
/// share lambda_l = 1 / (1 + tau_l^-theta_l), welfare lambda_l^(-1/theta_l), and Cobb-Douglas
/// weights w_l across lines. A class model reads its domestic share's change and its theta; it
/// matches the lines at the harmonic mean and not at the arithmetic one.
#[test]
fn welfare_first_order_at_harmonic_theta() {
    let theta = [2.0, 8.0];
    let w = [0.5, 0.5];
    let tau = [1.6, 1.25];
    let lambda = |t: f64, th: f64| 1.0 / (1.0 + t.powf(-th));
    let d = -1e-6;
    let mut line = 0.0;
    let (mut before, mut after) = (0.0, 0.0);
    for l in 0..2 {
        let l0 = lambda(tau[l], theta[l]);
        let l1 = l0 * f64::exp(d);
        // the shock that takes the line's share from l0 to l1
        let tau1 = (1.0 / l1 - 1.0).powf(-1.0 / theta[l]);
        assert!(approx(lambda(tau1, theta[l]), l1, 1e-12));
        line += w[l] * (-(l1.ln() - l0.ln()) / theta[l]);
        before += w[l] * l0;
        after += w[l] * l1;
    }
    let d_class = after.ln() - before.ln();
    let class = |th: f64| -d_class / th;
    let harmonic = harmonic_mean(&theta, &w);
    let arithmetic = w[0] * theta[0] + w[1] * theta[1];
    assert!(
        approx(class(harmonic), line, 1e-6),
        "{} vs {line}",
        class(harmonic)
    );
    assert!((class(arithmetic) / line - 1.0).abs() > 0.3);
}

#[test]
fn replication_vector_replaces_auto_and_other_transport() {
    for (s, sector) in CALIENDO_PARRO.iter().enumerate() {
        let want = match sector.name {
            "Auto" | "Other Transport" => 8.22,
            _ => sector.theta,
        };
        assert_eq!(sector_theta(s), want, "{}", sector.name);
    }
    assert_eq!(REPLICATION.len(), 2);
}

#[test]
fn every_traded_activity_of_the_key_has_a_sector_estimate() {
    let Some(key) = key() else { return };
    let traded: std::collections::BTreeSet<&String> = key
        .values()
        .filter(|c| TEN.of_cpa(c).is_some_and(|g| g < TEN.traded))
        .collect();
    let known: std::collections::BTreeSet<&str> = REV3_OF_CPA.iter().map(|(c, _)| *c).collect();
    assert!(traded.iter().all(|c| known.contains(c.as_str())));
    let divisions: std::collections::BTreeSet<&str> = CALIENDO_PARRO
        .iter()
        .flat_map(|s| s.divisions.iter().copied())
        .collect();
    assert!(REV3_OF_CPA.iter().all(|(_, d)| divisions.contains(d)));
    // Coal, crude oil and natural gas sit wholly in their goods.
    let lines = TEN.hs(key);
    assert_eq!(lines["270112"], 2);
    assert_eq!(lines["270900"], 1);
    assert_eq!(lines["271121"], 1);
}

// Tests below need the downloaded BACI and key; CI is data-free.

fn key() -> Option<&'static BTreeMap<String, String>> {
    static KEY: OnceLock<Option<BTreeMap<String, String>>> = OnceLock::new();
    KEY.get_or_init(|| Some(read_hs_cpa(&cached(HS_KEY)?).unwrap()))
        .as_ref()
}

fn weights() -> Option<Vec<f64>> {
    static W: OnceLock<Option<Vec<f64>>> = OnceLock::new();
    W.get_or_init(|| {
        Some(
            TEN.weights(&cached(BACI)?, &cached(HS_KEY)?, ORIGIN)
                .unwrap(),
        )
    })
    .clone()
}

fn cp() -> Option<(Vec<f64>, Vec<f64>)> {
    static CP: OnceLock<Option<(Vec<f64>, Vec<f64>)>> = OnceLock::new();
    CP.get_or_init(|| {
        Some(caliendo_parro_with_value(&TEN, &cached(BACI)?, &cached(HS_KEY)?, ORIGIN).unwrap())
    })
    .clone()
}

#[test]
fn key_lines_ascend_so_sums_run_in_the_python_order() {
    let Some(path) = cached(HS_KEY) else { return };
    let mut lines = Vec::new();
    for r in ceteris_pack::read::xlsx::sheet(&path, ceteris_pack::read::baci::KEY_SHEET).unwrap() {
        if r["HS-version"].number() == Some(0.0) {
            lines.push(r["HS-code"].to_text());
        }
    }
    assert!(lines.len() > 5000);
    assert!(lines.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn weights_are_positive_for_traded_goods() {
    let Some(w) = weights() else { return };
    // Tonnes per USD: a dropped or doubled x1000 moves every weight by 1000x, out of this band.
    assert!(
        w[..7]
            .iter()
            .all(|x| x.is_finite() && *x > 1e-5 && *x < 1e-1)
    );
}

#[test]
fn local_goods_weigh_nothing() {
    let Some(w) = weights() else { return };
    assert!(w[7..].iter().all(|x| *x == 0.0));
}

#[test]
fn bulk_is_heavier_than_machinery() {
    let Some(w) = weights() else { return };
    assert!(w[2] > 10.0 * w[6]);
}

#[test]
fn caliendo_parro_by_good_from_baci() {
    let Some((t, v)) = cp() else { return };
    let want = [9.11, 17.64, 13.53, 2.62, 7.46, 3.00, 4.14, 0.0, 0.0, 0.0];
    for (g, w) in want.into_iter().enumerate() {
        assert!((t[g] - w).abs() <= 0.005, "good {g}: {} vs {w}", t[g]);
    }
    assert!(v[..7].iter().all(|x| *x > 1e11) && v[7..].iter().all(|x| *x == 0.0));
    let (of, ct) = model_classes(TEN.coal(), &t[..7], &v[..7]).unwrap();
    assert_eq!(of, [2, 4, 3, 0, 2, 0, 1]);
    assert_eq!(ct.len(), 5);
    for (got, want) in ct.iter().zip([2.91, 4.14, 7.68, 13.53, 16.91]) {
        assert!((got - want).abs() <= 0.005, "{got} vs {want}");
    }
    // three classes cannot hold: food and machinery alone are more than 1.5 apart
    assert!(t[6] / t[3] > CLASS_SPREAD);
}

/// The fixture's goods table as exported from `TradeParams::default()`.
fn fixture_goods() -> Option<(Vec<f64>, Vec<f64>, Vec<bool>)> {
    let path = sources::workspace_root().join("tests/golden/p2-fixture/goods.arrow");
    if !path.exists() {
        eprintln!("skipping: no export in {}", path.parent()?.display());
        return None;
    }
    let reader =
        arrow_ipc::reader::FileReader::try_new(std::fs::File::open(path).unwrap(), None).unwrap();
    let (mut theta, mut class, mut traded) = (Vec::new(), Vec::new(), Vec::new());
    for batch in reader {
        let batch = batch.unwrap();
        let floats = |name: &str| {
            let a = arrow_cast::cast(
                batch.column_by_name(name).unwrap(),
                &arrow_schema::DataType::Float64,
            )
            .unwrap();
            a.as_primitive::<Float64Type>().values().to_vec()
        };
        theta.extend(floats("theta"));
        class.extend(floats("theta_class"));
        traded.extend(
            batch
                .column_by_name("traded")
                .unwrap()
                .as_boolean()
                .iter()
                .flatten(),
        );
    }
    Some((theta, class, traded))
}

#[test]
fn fixture_theta_follows_the_classes() {
    let Some((t, of, traded)) = fixture_goods() else {
        return;
    };
    for g in (0..t.len()).filter(|g| !traded[*g]) {
        assert_eq!((t[g], of[g]), (0.0, 0.0));
    }
    let used: Vec<f64> = {
        let mut u: Vec<f64> = (0..t.len()).filter(|g| traded[*g]).map(|g| of[g]).collect();
        u.sort_by(f64::total_cmp);
        u.dedup();
        u
    };
    assert!((3..=5).contains(&used.len()));
    assert!(used.iter().enumerate().all(|(i, c)| *c == i as f64));
    let thetas: Vec<f64> = used
        .iter()
        .map(|c| {
            let members: Vec<f64> = (0..t.len())
                .filter(|g| traded[*g] && of[*g] == *c)
                .map(|g| t[g])
                .collect();
            assert!(members.iter().all(|x| *x == members[0]));
            members[0]
        })
        .collect();
    assert!(thetas.is_sorted());
}

#[test]
fn fixture_theta_defaults_follow_the_estimator() {
    let (Some((t, v)), Some((ft, fof, _))) = (cp(), fixture_goods()) else {
        return;
    };
    let (of, ct) = model_classes(TEN.coal(), &t[..7], &v[..7]).unwrap();
    for g in 0..TEN.len() {
        // theta_2 is the fitted value (ADR 0409), not the pack's literature one
        let (want_class, want_theta) = if g == 2 {
            (f64::from(of[g]), 9.27) // `ceteris_trade::params::GOOD2_THETA`
        } else if g < 7 {
            (f64::from(of[g]), ct[usize::from(of[g])])
        } else {
            (0.0, 0.0)
        };
        assert_eq!(fof[g], want_class, "class of good {g}");
        assert!((ft[g] - want_theta).abs() <= 0.005, "theta of good {g}");
    }
}

#[test]
fn h2_prior_bands_follow_the_standard_errors() {
    let (Some(key), Some(baci_path)) = (key(), cached(BACI)) else {
        return;
    };
    let lines = TEN.hs(key);
    let value = baci_values(&baci_path, ORIGIN).unwrap();
    let (t, v) = by_good(TEN.len(), key, &lines, &value);
    let (of, ct) = classes(&t[..7], &v[..7]).unwrap();
    let (centre, se) = class_bands(&sector_values(TEN.len(), key, &lines, &value)[..7], &of);
    for (c, w) in centre.iter().zip(&ct) {
        assert!(approx(*c, *w, 1e-12));
    }
    for (got, want) in se.iter().zip([0.948, 4.058, 0.870, 4.294]) {
        assert!((got - want).abs() <= 5e-4, "{got} vs {want}");
    }
    let (arithmetic, harmonic) =
        class_means(&sector_values(TEN.len(), key, &lines, &value)[..7], &of);
    assert_eq!(harmonic, centre);
    for (got, want) in arithmetic.iter().zip([3.23, 7.20, 9.15, 26.51]) {
        assert!((got - want).abs() <= 0.005, "{got} vs {want}");
    }
    // the model's five classes: good 2 carries its own means, fuels the joint class's
    let values = sector_values(TEN.len(), key, &lines, &value);
    let (five, arithmetic, harmonic) =
        model_class_means(TEN.coal(), &values[..7], &t[..7], &v[..7]).unwrap();
    assert_eq!(five, [2, 4, 3, 0, 2, 0, 1]);
    for (got, want) in harmonic.iter().zip([2.91, 4.14, 7.68, 13.53, 16.91]) {
        assert!((got - want).abs() <= 0.005, "{got} vs {want}");
    }
    for (got, want) in arithmetic.iter().zip([3.23, 7.20, 9.15, 13.53, 26.51]) {
        assert!((got - want).abs() <= 0.005, "{got} vs {want}");
    }
}

/// A built pack says by its number of goods which list it has.
#[test]
fn the_number_of_goods_names_the_list() {
    for list in [&TEN, &FIFTY] {
        assert!(std::ptr::eq(Goods::of_count(list.len()).unwrap(), list));
    }
    assert!(Goods::of_count(11).is_err());
}
